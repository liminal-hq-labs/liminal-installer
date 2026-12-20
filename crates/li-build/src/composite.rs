// The one-file `setup.exe` of a Windows `web` target: the Win32 first stage with its packs appended.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! ```text
//! SETUP.EXE (stamped stub) | SETUP.LPK (classic, when a fallback is set) | stored .LPK { RUN.EXE, payload.lip, manifest.json } | LISETUP2 trailer
//! ```
//!
//! The layout and the trailer are `li_retro::chooser`'s, read by the stub (`win32/setup/src/chooser.rs`)
//! at run time (D232). The classic pack is the fallback target's own `SETUP.LPK`, and the modern pack
//! holds the web runner with the payload beside it, so the project's files are carried twice (D240).
//! The stub is stamped with the product's icons, Version tab and a manifest whose execution level
//! follows the modern target's scope (D233), and the x64 runner itself is not stamped (D234).

use std::path::Path;

use li_model::Scope;
use li_package::{PackageError, PackageInfo};
use li_retro::chooser::{Located, MODERN_FLOOR_BUILD, RUN, Runtime, Trailer};
use li_stamp::ExecutionLevel;

use crate::build::{BuildError, BuildRequest, BuiltArtefact};
use crate::dos::{self, Flavour};
use crate::identity;
use crate::progress::{Cancel, Phase, Progress};

fn other(m: impl Into<String>) -> BuildError {
	BuildError::Other(m.into())
}

/// The files a composite is made of.
pub struct Parts<'a> {
	/// The Win32 `SETUP.EXE`, stamped or not.
	pub stub: &'a [u8],
	/// The fallback's `SETUP.LPK`, when the target has one.
	pub classic: Option<&'a [u8]>,
	/// The program to start, as its file name and bytes.
	pub run: (&'a str, &'a [u8]),
	/// The other files the program reads, by name.
	pub files: Vec<(&'a str, &'a [u8])>,
	pub runtime: Runtime,
}

/// The stored pack of the modern program's files: `RUN.EXE` (named by its long name) first.
fn modern_pack(parts: &Parts) -> Result<Vec<u8>, String> {
	use li_lpk::writer::{FileSpec, Options, pack};
	let mut specs = Vec::new();
	let mut run = FileSpec::new(
		String::from_utf8_lossy(RUN).into_owned(),
		parts.run.1.to_vec(),
	);
	run.long_name = parts.run.0.to_owned();
	specs.push(run);
	for (i, (name, bytes)) in parts.files.iter().enumerate() {
		let ext = name.rsplit_once('.').map_or("", |(_, e)| e);
		let mut f = FileSpec::new(
			format!(
				"FILE{i:04}.{}",
				ext.chars().take(3).collect::<String>().to_ascii_uppercase()
			),
			bytes.to_vec(),
		);
		f.long_name = (*name).to_owned();
		specs.push(f);
	}
	// Level 0 stores every chunk: the payload is compressed already, and the stub copies it back out.
	let opts = Options {
		level: 0,
		..Options::default()
	};
	let packed = pack(&specs, &opts).map_err(|e| e.to_string())?;
	match packed.volumes.as_slice() {
		[volume] => Ok(volume.clone()),
		_ => Err("the modern pack came out in more than one volume".to_owned()),
	}
}

/// The composite file's bytes.
pub fn compose(parts: &Parts) -> Result<Vec<u8>, String> {
	let modern = modern_pack(parts)?;
	let mut out = Vec::with_capacity(
		parts.stub.len() + parts.classic.map_or(0, <[u8]>::len) + modern.len() + 48,
	);
	out.extend_from_slice(parts.stub);
	let classic = parts.classic.map(|bytes| {
		let at = Located {
			offset: out.len() as u64,
			len: bytes.len() as u64,
		};
		out.extend_from_slice(bytes);
		at
	});
	let modern_at = Located {
		offset: out.len() as u64,
		len: modern.len() as u64,
	};
	out.extend_from_slice(&modern);
	let trailer = Trailer {
		classic,
		modern: Some(modern_at),
		runtime: parts.runtime,
		floor: MODERN_FLOOR_BUILD,
	};
	out.extend_from_slice(&trailer.to_bytes());
	Ok(out)
}

/// What the stub's manifest asks for: administrator rights only when the modern target installs for the machine;
/// otherwise the runner and the classic path ask when they need to (D233).
pub fn execution_level(scope: Scope) -> ExecutionLevel {
	if scope == Scope::Machine {
		ExecutionLevel::RequireAdministrator
	} else {
		ExecutionLevel::AsInvoker
	}
}

/// Writes `<slug>-<version>-setup.exe` into the build's output folder from the runner, the payload and the manifest the
/// `web` bundle was made from.
pub fn build(
	req: &BuildRequest,
	runner: &Path,
	lip: &[u8],
	manifest: &[u8],
	progress: &dyn Progress,
	cancel: &Cancel,
) -> Result<Vec<BuiltArtefact>, BuildError> {
	cancel.check()?;
	progress.phase(Phase::Runtime, "SETUP.EXE");
	let stub = dos::runtime(req, Flavour::Win32, cancel)?
		.ok_or_else(|| other("no Win32 runtime was found for the first stage"))?;
	let info = PackageInfo::from_project(
		&req.project.installer,
		&req.project.components,
		req.target,
		&req.version,
		&req.project.dir,
	)?;
	let mut notes: Vec<String> = Vec::new();

	// The classic pack, from the fallback target.
	let fallback = match req.target.fallback.as_deref() {
		None => None,
		Some(name) => Some(
			req.project
				.installer
				.targets
				.iter()
				.find(|t| t.full_id() == name)
				.ok_or_else(|| {
					other(format!("fallback `{name}` is not a target of this project"))
				})?,
		),
	};
	let classic = match fallback {
		None => None,
		Some(f) => {
			if dos::flavour_for(f) != Some(Flavour::Win32) {
				return Err(other(format!(
					"fallback `{}` is not a classic Windows setup (`windows-x86:win32-classic`), so the first stage cannot run it",
					f.full_id()
				)));
			}
			progress.phase(Phase::Compile, &f.id);
			let compiled = li_retro_build::compile_win32(req.project, &f.id, &req.version)
				.map_err(|e| other(e.to_string()))?;
			notes.extend(compiled.warnings.iter().cloned());
			Some(compiled.lpk().map_err(|e| other(e.to_string()))?)
		}
	};

	// The stub's identity is the fallback's, or the project's own classic one when there is none.
	let identity_target = fallback
		.cloned()
		.unwrap_or_else(|| li_model::Target::new("windows-x86", "win32-classic"));
	let id = identity::for_target(req.project, &identity_target, &req.version);
	if let Some(error) = id.errors.first() {
		return Err(other(format!("{}: {}", error.code, error.message)));
	}
	notes.extend(
		id.warnings
			.iter()
			.map(|n| format!("{}: {}", n.code, n.message)),
	);
	let stub = match id.win32_stamp() {
		Some(mut stamp) => {
			stamp.manifest = Some(execution_level(info.scope));
			match li_stamp::pe::stamp(&stub, &stamp) {
				Ok(stamped) => stamped.bytes,
				Err(e) => {
					notes.push(format!(
						"win32-runtime-not-stamped: the first stage was carried as it is, with no icon or Version tab ({e})"
					));
					stub
				}
			}
		}
		None => stub,
	};

	cancel.check()?;
	progress.phase(Phase::Write, "setup.exe");
	let runner_bytes = std::fs::read(runner).map_err(|e| PackageError::io(runner, e))?;
	let runner_name = crate::web::runner_name(&req.target.id);
	let parts = Parts {
		stub: &stub,
		classic: classic.as_deref(),
		run: (runner_name, &runner_bytes),
		files: vec![("payload.lip", lip), ("manifest.json", manifest)],
		runtime: Runtime::Web,
	};
	let file = compose(&parts).map_err(other)?;
	let out = req
		.out_dir
		.join(format!("{}-{}-setup.exe", info.slug(), req.version));
	std::fs::write(&out, &file).map_err(|e| PackageError::io(&out, e))?;

	let mut built = vec![BuiltArtefact {
		kind: "setup-exe".to_owned(),
		path: Some(out),
		note: Some(format!(
			"one file: the Win32 first stage ({} bytes), {}the web runner and the payload; {} bytes",
			stub.len(),
			classic.as_ref().map_or_else(
				|| "no classic fallback, ".to_owned(),
				|c| format!("the classic setup ({} bytes), ", c.len())
			),
			file.len()
		)),
	}];
	built.extend(notes.into_iter().map(|n| BuiltArtefact {
		kind: "warning".to_owned(),
		path: None,
		note: Some(n),
	}));
	Ok(built)
}

#[cfg(test)]
mod tests {
	use super::*;
	use li_lpk::host::{FileRange, unpack_from};
	use li_retro::chooser::TRAILER_LEN;

	fn parts<'a>(classic: Option<&'a [u8]>) -> Parts<'a> {
		Parts {
			stub: b"MZ-stub",
			classic,
			run: ("liminal-runner.exe", b"MZ-runner"),
			files: vec![("payload.lip", b"payload"), ("manifest.json", b"{}")],
			runtime: Runtime::Web,
		}
	}

	#[test]
	fn the_layout_is_the_stub_the_classic_pack_the_modern_pack_and_the_trailer() {
		let classic = b"classic-pack-bytes";
		let file = compose(&parts(Some(classic))).unwrap();
		let tail = &file[file.len() - TRAILER_LEN..];
		let t = Trailer::parse(tail, file.len() as u64).expect("a trailer");
		assert_eq!(t.stub_len(), 7);
		assert_eq!(&file[..7], b"MZ-stub");
		let c = t.classic.unwrap();
		assert_eq!(c.offset, 7);
		assert_eq!(&file[7..7 + c.len as usize], classic);
		let m = t.modern.unwrap();
		assert_eq!(m.offset, c.offset + c.len);
		assert_eq!(m.offset + m.len + TRAILER_LEN as u64, file.len() as u64);
		assert_eq!((t.runtime, t.floor), (Runtime::Web, MODERN_FLOOR_BUILD));
	}

	#[test]
	fn the_modern_pack_unpacks_to_the_runner_and_its_files_by_their_names() {
		let dir = tempfile::tempdir().unwrap();
		let exe = dir.path().join("setup.exe");
		let file = compose(&parts(None)).unwrap();
		std::fs::write(&exe, &file).unwrap();
		let t = Trailer::parse(&file[file.len() - TRAILER_LEN..], file.len() as u64).unwrap();
		assert!(t.classic.is_none(), "no fallback, no classic pack");
		assert_eq!(t.stub_len(), 7);
		let m = t.modern.unwrap();
		let out = dir.path().join("out");
		let mut src = FileRange::open(&exe, m.offset, m.len).unwrap();
		unpack_from(&mut src, Some(&out), false).unwrap();
		assert_eq!(
			std::fs::read(out.join("liminal-runner.exe")).unwrap(),
			b"MZ-runner"
		);
		assert_eq!(std::fs::read(out.join("payload.lip")).unwrap(), b"payload");
		assert_eq!(std::fs::read(out.join("manifest.json")).unwrap(), b"{}");
	}

	#[test]
	fn the_run_entry_is_found_by_its_short_name() {
		let file = compose(&parts(None)).unwrap();
		let t = Trailer::parse(&file[file.len() - TRAILER_LEN..], file.len() as u64).unwrap();
		let m = t.modern.unwrap();
		let pack = &file[m.offset as usize..(m.offset + m.len) as usize];
		let volumes = [pack];
		let mut src = li_lpk::SliceSource::new(&volumes);
		let mut reader = li_lpk::Reader::open(&mut src).unwrap();
		let mut bytes = vec![0u8; reader.directory_len()];
		let dir = reader.read_directory(&mut src, &mut bytes).unwrap();
		let run = dir.find(RUN).unwrap().expect("RUN.EXE");
		assert_eq!(run.long_name, b"liminal-runner.exe");
	}

	#[test]
	fn the_level_follows_the_scope() {
		assert_eq!(execution_level(Scope::User), ExecutionLevel::AsInvoker);
		assert_eq!(execution_level(Scope::Ask), ExecutionLevel::AsInvoker);
		assert_eq!(
			execution_level(Scope::Machine),
			ExecutionLevel::RequireAdministrator
		);
	}
}
