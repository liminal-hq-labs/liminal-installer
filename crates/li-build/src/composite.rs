// The one-file `setup.exe` of a Windows target: the Win32 first stage with its packs appended.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! ```text
//! SETUP.EXE (stamped stub) | SETUP.LPK (classic, when a fallback is set) | .LPK { RUN.EXE, payload.lip, manifest.json } | LISETUP2 trailer
//! ```
//!
//! The layout and the trailer are `li_retro::chooser`'s, read by the stub (`win32/setup/src/chooser.rs`)
//! at run time (D232). The classic pack is the fallback target's own `SETUP.LPK`, and the modern pack
//! holds the web runner with the payload beside it (stored, since the payload is compressed already), or
//! the WinUI 3 shell's folder with its subfolders (deflated, `crate::winui`), or the canvas runner and
//! what it reads (deflated, `crate::canvas`), so the project's files are carried twice (D240).
//! The stub is stamped with the product's icons, Version tab and a manifest whose execution level
//! follows the modern target's scope (D233), and the x64 runner itself is not stamped (D234).

use std::path::Path;

use li_model::Scope;
use li_package::{PackageError, PackageInfo};
use li_retro::chooser::{
	CANVAS_FLOOR_BUILD, Located, MODERN_FLOOR_BUILD, RUN, Runtime, Trailer, Webview2,
};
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
	/// The other files the program reads, by name; a `/` in a name is a folder.
	pub files: Vec<(&'a str, &'a [u8])>,
	pub runtime: Runtime,
	/// What the first stage does when WebView2 is missing (`[target.window] webview2`).
	pub webview2: Webview2,
	/// Whether the pack deflates its chunks. The web runner's files are compressed already; the
	/// WinUI 3 shell's folder and the canvas runner are not.
	pub deflate: bool,
}

/// The pack's short path for a long one: each folder is `D0001`, `D0002`…, and a file is `FILE0000.EXT`, so every
/// part is a legal 8.3 name whatever the long name is.
fn short_path(
	long: &str,
	index: usize,
	folders: &mut std::collections::BTreeMap<String, String>,
) -> String {
	let (dir, file) = long.rsplit_once('/').unwrap_or(("", long));
	let ext: String = file
		.rsplit_once('.')
		.map_or("", |(_, e)| e)
		.chars()
		.filter(char::is_ascii_alphanumeric)
		.take(3)
		.collect::<String>()
		.to_ascii_uppercase();
	let leaf = if ext.is_empty() {
		format!("FILE{index:04}")
	} else {
		format!("FILE{index:04}.{ext}")
	};
	let mut short = String::new();
	let mut so_far = String::new();
	for part in dir.split('/').filter(|p| !p.is_empty()) {
		if !so_far.is_empty() {
			so_far.push('/');
		}
		so_far.push_str(part);
		let next = folders.len() + 1;
		let name = folders
			.entry(so_far.clone())
			.or_insert_with(|| format!("D{next:04}"))
			.clone();
		short.push_str(&name);
		short.push('/');
	}
	short + &leaf
}

/// The pack of the modern program's files: `RUN.EXE` (named by its long name) first.
fn modern_pack(parts: &Parts) -> Result<Vec<u8>, String> {
	use li_lpk::writer::FileSpec;
	let mut run = FileSpec::new(
		String::from_utf8_lossy(RUN).into_owned(),
		parts.run.1.to_vec(),
	);
	run.long_name = parts.run.0.to_owned();
	pack_files(Some(run), &parts.files, parts.deflate)
}

/// One volume holding `first`, when there is one, and `files` under legal short names.
fn pack_files(
	first: Option<li_lpk::writer::FileSpec>,
	files: &[(&str, &[u8])],
	deflate: bool,
) -> Result<Vec<u8>, String> {
	use li_lpk::writer::{FileSpec, Options, pack};
	let mut specs: Vec<FileSpec> = first.into_iter().collect();
	let mut folders = std::collections::BTreeMap::new();
	for (i, (name, bytes)) in files.iter().enumerate() {
		let mut f = FileSpec::new(short_path(name, i, &mut folders), bytes.to_vec());
		f.long_name = (*name).to_owned();
		specs.push(f);
	}
	// Level 0 stores every chunk: a payload is compressed already, and the stub copies it back out.
	let opts = if deflate {
		Options::default()
	} else {
		Options {
			level: 0,
			..Options::default()
		}
	};
	let packed = pack(&specs, &opts).map_err(|e| e.to_string())?;
	match packed.volumes.as_slice() {
		[volume] => Ok(volume.clone()),
		_ => Err("the modern pack came out in more than one volume".to_owned()),
	}
}

/// `runner` with `files` appended under a `LISETUP1` trailer (`li_runner::appended`): the one-file
/// setup with no first stage, which any program built on `li-runner` unpacks and reads.
pub fn append_to_runner(
	runner: &[u8],
	files: &[(&str, &[u8])],
	deflate: bool,
) -> Result<Vec<u8>, String> {
	let pack = pack_files(None, files, deflate)?;
	let mut out = Vec::with_capacity(runner.len() + pack.len() + li_runner::appended::TRAILER_LEN);
	out.extend_from_slice(runner);
	out.extend_from_slice(&pack);
	out.extend_from_slice(&li_runner::appended::trailer(
		runner.len() as u64,
		pack.len() as u64,
	));
	Ok(out)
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
		webview2: parts.webview2,
		floor: match parts.runtime {
			Runtime::Canvas => CANVAS_FLOOR_BUILD,
			Runtime::Web | Runtime::WinUi => MODERN_FLOOR_BUILD,
		},
	};
	out.extend_from_slice(&trailer.to_bytes());
	Ok(out)
}

/// The `[target.window] webview2` setting as the first stage reads it. Only the web runner needs
/// WebView2, so a WinUI 3 target writes the default.
fn webview2_for(req: &BuildRequest, has_fallback: bool, runtime: Runtime) -> Webview2 {
	use li_model::Webview2Policy;
	if runtime != Runtime::Web {
		return Webview2::Fallback;
	}
	let window = req.target.window.unwrap_or_default();
	match window.webview2_for(has_fallback) {
		Webview2Policy::Fallback => Webview2::Fallback,
		Webview2Policy::Bootstrap => Webview2::Bootstrap,
		Webview2Policy::Require => Webview2::Require,
	}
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

/// The program a composite starts, as a build hands it over.
pub struct Modern<'a> {
	/// The program to start, as its file name and bytes.
	pub run: (&'a str, &'a [u8]),
	/// The files it reads, by name.
	pub files: Vec<(&'a str, &'a [u8])>,
	pub runtime: Runtime,
	pub deflate: bool,
	/// What the note calls it: "the web runner and the payload".
	pub label: &'a str,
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
	let runner_bytes = std::fs::read(runner).map_err(|e| PackageError::io(runner, e))?;
	let runner_name = crate::web::runner_name(&req.target.id);
	let modern = Modern {
		run: (runner_name, &runner_bytes),
		files: vec![("payload.lip", lip), ("manifest.json", manifest)],
		runtime: Runtime::Web,
		deflate: false,
		label: "the web runner and the payload",
	};
	build_with(req, &modern, progress, cancel)
}

/// Writes the composite for any modern program: the first stage, the classic fallback if the target has one, and
/// `modern`.
pub fn build_with(
	req: &BuildRequest,
	modern: &Modern,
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
	let parts = Parts {
		stub: &stub,
		classic: classic.as_deref(),
		run: modern.run,
		files: modern.files.clone(),
		runtime: modern.runtime,
		webview2: webview2_for(req, classic.is_some(), modern.runtime),
		deflate: modern.deflate,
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
			"one file: the Win32 first stage ({} bytes), {}{}; {} bytes",
			stub.len(),
			classic.as_ref().map_or_else(
				|| "no classic fallback, ".to_owned(),
				|c| format!("the classic setup ({} bytes), ", c.len())
			),
			modern.label,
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
			webview2: Webview2::Fallback,
			deflate: false,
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
	fn a_folder_tree_is_packed_with_legal_short_names_and_unpacks_to_its_long_ones() {
		let dir = tempfile::tempdir().unwrap();
		let exe = dir.path().join("setup.exe");
		let big = vec![42u8; 100_000];
		let p = Parts {
			files: vec![
				("Microsoft.UI.Xaml/Assets/NoiseAsset256x256.png", &big[..]),
				("Microsoft.UI.Xaml/Themes/generic.xbf", b"xbf"),
				("li_setup.dll", b"dll"),
				("payload.lip", b"lip"),
			],
			deflate: true,
			runtime: Runtime::WinUi,
			..parts(None)
		};
		let file = compose(&p).unwrap();
		std::fs::write(&exe, &file).unwrap();
		let t = Trailer::parse(&file[file.len() - TRAILER_LEN..], file.len() as u64).unwrap();
		assert_eq!(t.runtime, Runtime::WinUi);
		let m = t.modern.unwrap();
		// Deflated: 100 KB of one byte is a few hundred.
		assert!(m.len < 2_000, "{} bytes", m.len);
		let out = dir.path().join("out");
		let mut src = FileRange::open(&exe, m.offset, m.len).unwrap();
		unpack_from(&mut src, Some(&out), false).unwrap();
		assert_eq!(
			std::fs::read(out.join("Microsoft.UI.Xaml/Assets/NoiseAsset256x256.png")).unwrap(),
			big
		);
		assert_eq!(
			std::fs::read(out.join("Microsoft.UI.Xaml/Themes/generic.xbf")).unwrap(),
			b"xbf"
		);
		assert_eq!(std::fs::read(out.join("li_setup.dll")).unwrap(), b"dll");
	}

	#[test]
	fn short_paths_are_8_3_per_part_and_a_folder_keeps_one_name() {
		let mut folders = std::collections::BTreeMap::new();
		assert_eq!(short_path("payload.lip", 0, &mut folders), "FILE0000.LIP");
		assert_eq!(
			short_path("a.b/c d/x.json", 1, &mut folders),
			"D0001/D0002/FILE0001.JSO"
		);
		assert_eq!(short_path("a.b/y", 2, &mut folders), "D0001/FILE0002");
		assert_eq!(
			short_path("a.b/c d/z.q-x", 3, &mut folders),
			"D0001/D0002/FILE0003.QX"
		);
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
