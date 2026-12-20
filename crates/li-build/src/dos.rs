// `liminst build -t dos-x86`: compiles the project, finds or builds the runtime, writes the DOS outputs.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The same code builds a `windows-x86` target with the `win32-classic` renderer (`win32/`,
//! `--win32-runtime`, `LIMINST_WIN32_RUNTIME`): `SETUP.EXE` is then the Win32 runtime and the
//! outputs are `win32/` beside the others, a zip and a floppy image.
//!
//! A `tui-retro` target has these outputs:
//!
//! | Output | Is |
//! |---|---|
//! | `files` (always) | `dos/` beside the other outputs: `SETUP.EXE`, `SETUP.LPK` and `README.TXT` as they run |
//! | `zip` | those three files in a zip |
//! | `floppy-1440` | those three files on a FAT12 1.44 MB image, or a clear note when they do not fit (disk spanning is not supported) |
//!
//! `SETUP.EXE` is the runtime (`dos/` in this repository). It comes from `--dos-runtime`, the
//! `LIMINST_DOS_RUNTIME` variable, a `dos/dist/SETUP.EXE` found by walking up from the current
//! folder, or a build with `dos/build.sh` when the DOS tools are present.

use std::path::Path;

use li_package::PackageError;
use li_package::dos::{DosImageError, floppy_1440, zip};

use crate::build::{BuildError, BuildRequest, BuiltArtefact};
use crate::identity::{self, InstallerIdentity};
use crate::progress::{Cancel, Phase, Progress};
use crate::runtimes::{self, RuntimeHints};

/// Which runtime a target is built for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flavour {
	Dos,
	Win32,
	Win16,
}

/// The retro runtime a target is built for: DOS for `tui-retro`, Windows 3.1 for `win16`, and
/// Win32 for a `win32-classic` target of `windows-x86`. Any other target is built as a native
/// package.
pub fn flavour_for(target: &li_model::Target) -> Option<Flavour> {
	match target.renderer.as_str() {
		"win32-classic" if target.id == "windows-x86" => Some(Flavour::Win32),
		"win16" => Some(Flavour::Win16),
		"tui-retro" => Some(Flavour::Dos),
		_ => None,
	}
}

impl From<li_retro_build::Flavour> for Flavour {
	fn from(f: li_retro_build::Flavour) -> Flavour {
		match f {
			li_retro_build::Flavour::Dos => Flavour::Dos,
			li_retro_build::Flavour::Win32 => Flavour::Win32,
			li_retro_build::Flavour::Win16 => Flavour::Win16,
		}
	}
}

impl Flavour {
	pub(crate) fn folder(self) -> &'static str {
		match self {
			Flavour::Dos => "dos",
			Flavour::Win32 => "win32",
			Flavour::Win16 => "win16",
		}
	}
	pub(crate) fn label(self) -> &'static str {
		match self {
			Flavour::Dos => "DOS",
			Flavour::Win32 => "Win32",
			Flavour::Win16 => "Windows 3.1",
		}
	}
}

fn other(m: impl Into<String>) -> BuildError {
	BuildError::Other(m.into())
}

/// The runtime to carry, found as [`crate::runtimes::find`] does. The Windows 3.1 runtime is
/// optional: with none found the outputs say so and the floppy image is refused.
pub(crate) fn runtime(
	req: &BuildRequest,
	flavour: Flavour,
	cancel: &Cancel,
) -> Result<Option<Vec<u8>>, BuildError> {
	let named = match flavour {
		Flavour::Dos => &req.dos_runtime,
		Flavour::Win32 => &req.win32_runtime,
		Flavour::Win16 => &req.win16_runtime,
	};
	let hints = RuntimeHints {
		named: named.clone(),
		search_from: RuntimeHints::from_environment(&req.project.root),
		allow_build: req.allow_runtime_build,
		cancel: cancel.clone(),
	};
	match runtimes::find(flavour, &hints) {
		Ok(found) => Ok(Some(found.bytes)),
		Err(BuildError::RuntimeMissing(_)) if flavour == Flavour::Win16 => Ok(None),
		Err(e) => Err(e),
	}
}

/// Writes the product's identity into the runtime: the Win32 resource section, or the Windows
/// 3.1 icon images. A runtime that cannot be stamped is carried as it is, with a note in
/// `notes`; the returned text says what happened, for the build's files note.
fn stamp_runtime(
	identity: &InstallerIdentity,
	flavour: Flavour,
	bytes: Vec<u8>,
	notes: &mut Vec<String>,
) -> (Vec<u8>, String) {
	let unstamped = |bytes: Vec<u8>| {
		let note = format!("{} bytes, not stamped", bytes.len());
		(bytes, note)
	};
	match flavour {
		Flavour::Dos => {
			let note = format!("{} bytes", bytes.len());
			(bytes, note)
		}
		Flavour::Win32 => {
			let Some(stamp) = identity.win32_stamp() else {
				return unstamped(bytes);
			};
			match li_stamp::pe::stamp(&bytes, &stamp) {
				Ok(stamped) => {
					let note = format!(
						"{} bytes, stamped with the icons, Version tab and manifest",
						stamped.bytes.len()
					);
					if stamped.rsrc_len > li_stamp::DEFAULT_RSRC_BUDGET {
						notes.push(format!(
							"resources-over-budget: the resource section is {} bytes, over the {}-byte default; a smaller icon set keeps SETUP.EXE and the floppy small",
							stamped.rsrc_len,
							li_stamp::DEFAULT_RSRC_BUDGET
						));
					}
					(stamped.bytes, note)
				}
				Err(e) => {
					notes.push(format!(
						"win32-runtime-not-stamped: the Win32 runtime was carried as it is, with no icon or Version tab ({e})"
					));
					unstamped(bytes)
				}
			}
		}
		Flavour::Win16 => {
			let groups = identity.win16_groups();
			match li_stamp::ne::stamp_icon_groups(&bytes, &groups) {
				Ok(stamped) => {
					let note = format!("{} bytes, icons stamped", stamped.len());
					(stamped, note)
				}
				Err(li_stamp::Error::NoSuchResource { .. }) => {
					notes.push(
						"win16-runtime-has-no-icon: the Windows 3.1 runtime has no placeholder icons to replace, so it was carried unstamped (see docs/retro-win16.md)".into(),
					);
					unstamped(bytes)
				}
				Err(e) => {
					notes.push(format!(
						"win16-runtime-not-stamped: the Windows 3.1 runtime was carried as it is, with its own icons ({e})"
					));
					unstamped(bytes)
				}
			}
		}
	}
}

fn readme(name: &str, version: &str, flavour: Flavour) -> String {
	if flavour == Flavour::Win16 {
		return format!(
			"{name} {version}\r\n\r\nTo install, choose File, Run in Program Manager and run SETUP from this disk or folder.\r\nTo remove it, run SETUP /U.\r\n\r\nSETUP needs Windows 3.1 or 3.11 in 386 Enhanced mode.\r\nKeep SETUP.EXE and SETUP.LPK together.\r\n"
		);
	}
	if flavour == Flavour::Win32 {
		return format!(
			"{name} {version}\r\n\r\nTo install, run SETUP.EXE from this disk or folder.\r\nTo remove it, use Add/Remove Programs, or run SETUP.EXE /U.\r\n\r\nSETUP needs Windows 95 or later (a Pentium or better). Keep SETUP.EXE and SETUP.LPK together.\r\n"
		);
	}
	format!(
		"{name} {version}\r\n\r\nTo install, run SETUP from this disk or folder.\r\nTo remove it, run SETUP /U.\r\n\r\nSETUP needs a 386 or later, DOS 5 or later and 2 MB of extended memory.\r\nKeep SETUP.EXE and SETUP.LPK together.\r\n"
	)
}

pub fn slug(req: &BuildRequest) -> String {
	slug_of(&req.project.installer.product.id)
}

/// The last part of a product id: the name outputs are filed under.
pub fn slug_of(id: &str) -> String {
	id.rsplit('.').next().unwrap_or(id).to_owned()
}

/// Builds the outputs of a `tui-retro` target.
pub fn build(
	req: &BuildRequest,
	outputs: &[String],
	dir: &Path,
	progress: &dyn Progress,
	cancel: &Cancel,
) -> Result<Vec<BuiltArtefact>, BuildError> {
	build_for(req, outputs, dir, Flavour::Dos, progress, cancel)
}

/// Builds the outputs of a `tui-retro` (DOS) or `win32-classic` (Win32) target.
pub fn build_for(
	req: &BuildRequest,
	outputs: &[String],
	dir: &Path,
	flavour: Flavour,
	progress: &dyn Progress,
	cancel: &Cancel,
) -> Result<Vec<BuiltArtefact>, BuildError> {
	cancel.check()?;
	progress.phase(Phase::Compile, &req.target.id);
	let compiled = match flavour {
		Flavour::Dos => li_retro_build::compile(req.project, &req.target.id, &req.version),
		Flavour::Win32 => li_retro_build::compile_win32(req.project, &req.target.id, &req.version),
		Flavour::Win16 => li_retro_build::compile_win16(req.project, &req.target.id, &req.version),
	}
	.map_err(|e| other(e.to_string()))?;
	let dat = compiled.lpk().map_err(|e| other(e.to_string()))?;
	let pack_len = dat.len();
	cancel.check()?;
	progress.phase(Phase::Runtime, "SETUP.EXE");
	let exe = runtime(req, flavour, cancel)?;
	if flavour == Flavour::Win16 && exe.is_none() && outputs.iter().any(|o| o == "floppy-1440") {
		return Err(other(
			"the floppy-1440 output needs the Windows 3.1 runtime, and none was found: build it with retro/win16/build.sh and pass --win16-runtime PATH (or set LIMINST_WIN16_RUNTIME)",
		));
	}
	let readme = readme(&req.project.installer.product.name, &req.version, flavour).into_bytes();
	let identity = identity::for_target(req.project, req.target, &req.version);
	if let Some(error) = identity.errors.first() {
		return Err(other(format!("{}: {}", error.code, error.message)));
	}
	let mut notes: Vec<String> = identity
		.warnings
		.iter()
		.map(|n| format!("{}: {}", n.code, n.message))
		.collect();
	let mut exe_note = None;
	let exe = exe.map(|bytes| {
		let (bytes, note) = stamp_runtime(&identity, flavour, bytes, &mut notes);
		exe_note = Some(note);
		bytes
	});
	let mut files = Vec::new();
	if let Some(exe) = exe {
		files.push(("SETUP.EXE".to_owned(), exe));
	}
	files.push(("SETUP.LPK".to_owned(), dat));
	files.push(("README.TXT".to_owned(), readme));
	cancel.check()?;
	progress.phase(Phase::Write, flavour.folder());
	let has_exe = files.iter().any(|(n, _)| n == "SETUP.EXE");
	let loose = dir.join(flavour.folder());
	std::fs::create_dir_all(&loose).map_err(|e| PackageError::io(&loose, e))?;
	for (n, d) in &files {
		let p = loose.join(n);
		std::fs::write(&p, d).map_err(|e| PackageError::io(&p, e))?;
	}
	let mut built = vec![BuiltArtefact {
		kind: "files".into(),
		path: Some(loose),
		note: Some(format!(
			"{}SETUP.LPK and README.TXT (Setup's own readme, not the product's); {} bytes installed from a {}-byte pack",
			exe_note
				.map(|n| format!("SETUP.EXE ({n}), "))
				.unwrap_or_default(),
			compiled.install_bytes(),
			pack_len
		)),
	}];
	if flavour == Flavour::Win16 && !has_exe {
		built.push(BuiltArtefact {
			kind: "warning".into(),
			path: None,
			note: Some(
				"no Windows 3.1 SETUP.EXE: build it with retro/win16/build.sh (see docs/retro-win16.md) and pass --win16-runtime PATH to carry it".into(),
			),
		});
	}
	for note in notes {
		built.push(BuiltArtefact {
			kind: "warning".into(),
			path: None,
			note: Some(note),
		});
	}
	for w in &compiled.warnings {
		built.push(BuiltArtefact {
			kind: "warning".into(),
			path: None,
			note: Some(w.clone()),
		});
	}
	let base = format!("{}-{}-{}", slug(req), req.version, req.target.id);
	for name in outputs {
		cancel.check()?;
		progress.phase(Phase::Package, name);
		match name.as_str() {
			"zip" => {
				let out = dir.join(format!("{base}.zip"));
				std::fs::write(&out, zip(&files)).map_err(|e| PackageError::io(&out, e))?;
				built.push(BuiltArtefact {
					kind: "zip".into(),
					path: Some(out),
					note: None,
				});
			}
			"floppy-1440" => {
				let label: String = slug(req)
					.chars()
					.filter(char::is_ascii_alphanumeric)
					.collect();
				match floppy_1440(&label, &files) {
					Ok(img) => {
						let out = dir.join(format!("{base}-1440.img"));
						std::fs::write(&out, img).map_err(|e| PackageError::io(&out, e))?;
						built.push(BuiltArtefact {
							kind: "floppy-1440".into(),
							path: Some(out),
							note: None,
						});
					}
					Err(e @ DosImageError::DoesNotFit { .. }) => built.push(BuiltArtefact {
						kind: "floppy-1440".into(),
						path: None,
						note: Some(format!("not built: {e}")),
					}),
					Err(e) => return Err(other(e.to_string())),
				}
			}
			"files" => {}
			other_name => built.push(BuiltArtefact {
				kind: other_name.to_owned(),
				path: None,
				note: Some(format!(
					"`{other_name}` is not an output of a {} target (use zip or floppy-1440); skipped",
					flavour.label()
				)),
			}),
		}
	}
	Ok(built)
}
