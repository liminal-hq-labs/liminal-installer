// Finding the runtime's `SETUP.EXE` for a retro or Win32 target, in one place.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! `liminst build`, the Studio's media planner and its real render all need the same file, and
//! each used to look for it its own way. [`find`] looks in this order: the path a person named,
//! the environment variable (`LIMINST_DOS_RUNTIME`, `LIMINST_WIN32_RUNTIME`,
//! `LIMINST_WIN16_RUNTIME`), then this repository's own build of it, found by walking up from
//! each folder in [`RuntimeHints::search_from`]. Only when [`RuntimeHints::allow_build`] is set
//! does a checkout whose runtime is not built run its `build.sh`; the CLI sets it, the Studio
//! does not, and a missing runtime is then an error that names the three ways to supply one.

use std::path::{Path, PathBuf};
use std::process::Command;

use li_pack::sha256_hex;
use serde::Serialize;

use crate::build::BuildError;
use crate::dos::Flavour;
use crate::proc::{Ended, run_group};
use crate::progress::Cancel;

/// Where a found runtime came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum RuntimeSource {
	/// A path the caller named (`--dos-runtime`, a Preferences entry).
	Named,
	/// The runtime's environment variable.
	Environment,
	/// This repository's build of it, already there.
	Checkout,
	/// This repository's build of it, made by `build.sh` just now.
	Built,
}

/// A runtime found by [`find`].
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RuntimeFound {
	pub path: PathBuf,
	pub source: RuntimeSource,
	/// The file's SHA-256, which names this build of the runtime.
	pub build_id: String,
	/// The file itself.
	#[serde(skip)]
	#[cfg_attr(feature = "ts", ts(skip))]
	pub bytes: Vec<u8>,
}

/// What [`find`] is told.
#[derive(Debug, Clone, Default)]
pub struct RuntimeHints {
	/// A path the caller names; it must be readable.
	pub named: Option<PathBuf>,
	/// Folders to walk up from, looking for this repository's runtime folders.
	pub search_from: Vec<PathBuf>,
	/// Whether a checkout whose runtime is not built may run its `build.sh`.
	pub allow_build: bool,
	/// Ends a `build.sh` that is running.
	pub cancel: Cancel,
}

impl RuntimeHints {
	/// The folders `liminst build` searches: the working folder, the project, and the folder of
	/// the running program.
	pub fn from_environment(project_root: &Path) -> Vec<PathBuf> {
		let mut starts = vec![
			std::env::current_dir().unwrap_or_default(),
			project_root.to_path_buf(),
		];
		if let Ok(exe) = std::env::current_exe() {
			starts.extend(exe.parent().map(Path::to_path_buf));
		}
		starts
	}
}

impl Flavour {
	/// The environment variable that names this flavour's runtime.
	pub fn env_var(self) -> &'static str {
		match self {
			Flavour::Dos => "LIMINST_DOS_RUNTIME",
			Flavour::Win32 => "LIMINST_WIN32_RUNTIME",
			Flavour::Win16 => "LIMINST_WIN16_RUNTIME",
		}
	}
}

fn other(message: impl Into<String>) -> BuildError {
	BuildError::Other(message.into())
}

fn found(
	path: PathBuf,
	source: RuntimeSource,
	label: &str,
	named: bool,
) -> Result<RuntimeFound, BuildError> {
	let bytes = std::fs::read(&path).map_err(|e| {
		if named {
			other(format!(
				"cannot read the {label} runtime {}: {e}",
				path.display()
			))
		} else {
			other(format!("{}: {e}", path.display()))
		}
	})?;
	Ok(RuntimeFound {
		build_id: sha256_hex(&bytes),
		path,
		source,
		bytes,
	})
}

/// The runtime's folder (`dos/` or `win32/`) found by walking up from `start`. A folder counts
/// only when it has this repository's layout, a `build.sh` and a `setup/Cargo.toml`, so a
/// product repository's own `dos/build.sh` is never run.
fn find_dos_dir(start: &Path, flavour: Flavour) -> Option<PathBuf> {
	start
		.ancestors()
		.map(|d| d.join(flavour.folder()))
		.find(|d| d.join("build.sh").is_file() && d.join("setup/Cargo.toml").is_file())
}

/// Finds the runtime for `flavour`. `Err(BuildError::RuntimeMissing)` means there is none (the
/// Windows 3.1 runtime is optional, so its caller may carry on); any other error is a runtime
/// that was named or found and could not be read or built.
pub fn find(flavour: Flavour, hints: &RuntimeHints) -> Result<RuntimeFound, BuildError> {
	let label = flavour.label();
	let var = flavour.env_var();
	if let Some(p) = hints.named.clone() {
		return found(p, RuntimeSource::Named, label, true);
	}
	if let Some(p) = std::env::var_os(var).map(PathBuf::from) {
		return found(p, RuntimeSource::Environment, label, true);
	}
	if flavour == Flavour::Win16 {
		for start in &hints.search_from {
			for d in start.ancestors() {
				let p = d.join("retro/win16/out/SETUP.EXE");
				if p.is_file() {
					return found(p, RuntimeSource::Checkout, label, false);
				}
			}
		}
		return Err(BuildError::RuntimeMissing(format!(
			"no {label} runtime: pass --win16-runtime PATH to a prebuilt SETUP.EXE, set {var}, or build retro/win16/build.sh"
		)));
	}
	let folder = flavour.folder();
	for start in &hints.search_from {
		let Some(dir) = find_dos_dir(start, flavour) else {
			continue;
		};
		let setup = dir.join("dist/SETUP.EXE");
		if setup.is_file() {
			return found(setup, RuntimeSource::Checkout, label, false);
		}
		let script = dir.join("build.sh");
		if !hints.allow_build {
			return Err(BuildError::RuntimeMissing(format!(
				"the {label} runtime is not built: build it with `{}`, pass --{folder}-runtime PATH to a prebuilt SETUP.EXE, or set {var}",
				script.display()
			)));
		}
		match run_group(Command::new("bash").arg(&script), &hints.cancel) {
			Ok(Ended::Exited(s)) if s.success() => {}
			Ok(Ended::Cancelled) => return Err(BuildError::Cancelled),
			_ => {
				return Err(other(format!(
					"the {label} runtime is not built and {} could not build it; build it with `{0}/build.sh`, or pass --{1}-runtime PATH to a prebuilt SETUP.EXE",
					script.display(),
					folder
				)));
			}
		}
		return found(setup, RuntimeSource::Built, label, false);
	}
	Err(BuildError::RuntimeMissing(format!(
		"no {label} runtime: pass --{folder}-runtime PATH to a prebuilt SETUP.EXE, set {var}, or run from a checkout that has {folder}/build.sh and {folder}/setup"
	)))
}

#[cfg(test)]
mod tests {
	use super::*;

	fn hints(root: &Path) -> RuntimeHints {
		RuntimeHints {
			search_from: vec![root.to_path_buf()],
			..RuntimeHints::default()
		}
	}

	#[test]
	fn a_named_runtime_is_read_and_given_a_build_id() {
		let tmp = tempfile::tempdir().unwrap();
		let exe = tmp.path().join("SETUP.EXE");
		std::fs::write(&exe, b"MZ").unwrap();
		let mut h = hints(tmp.path());
		h.named = Some(exe.clone());
		let f = find(Flavour::Dos, &h).unwrap();
		assert_eq!(f.path, exe);
		assert_eq!(f.source, RuntimeSource::Named);
		assert_eq!(f.build_id, sha256_hex(b"MZ"));
		h.named = Some(tmp.path().join("nope.exe"));
		let e = find(Flavour::Win32, &h).unwrap_err().to_string();
		assert!(e.starts_with("cannot read the Win32 runtime"), "{e}");
	}

	#[test]
	fn a_missing_runtime_names_the_three_ways_and_runs_nothing() {
		let tmp = tempfile::tempdir().unwrap();
		// A checkout layout whose build.sh would leave a mark if it ran.
		let dos = tmp.path().join("dos");
		std::fs::create_dir_all(dos.join("setup")).unwrap();
		std::fs::write(dos.join("setup/Cargo.toml"), "").unwrap();
		std::fs::write(
			dos.join("build.sh"),
			format!("touch {}/ran\n", tmp.path().display()),
		)
		.unwrap();
		let h = hints(tmp.path());
		if std::env::var_os("LIMINST_DOS_RUNTIME").is_some() {
			return;
		}
		let e = find(Flavour::Dos, &h).unwrap_err();
		assert!(matches!(e, BuildError::RuntimeMissing(_)));
		let text = e.to_string();
		assert!(
			text.contains("build.sh")
				&& text.contains("--dos-runtime")
				&& text.contains("LIMINST_DOS_RUNTIME"),
			"{text}"
		);
		assert!(!tmp.path().join("ran").exists());
	}

	#[test]
	fn no_checkout_is_a_missing_runtime() {
		let tmp = tempfile::tempdir().unwrap();
		if std::env::var_os("LIMINST_WIN32_RUNTIME").is_some() {
			return;
		}
		let e = find(Flavour::Win32, &hints(tmp.path())).unwrap_err();
		assert!(matches!(e, BuildError::RuntimeMissing(_)), "{e}");
	}

	#[test]
	fn a_built_checkout_is_found_without_running_anything() {
		let tmp = tempfile::tempdir().unwrap();
		let dos = tmp.path().join("dos");
		std::fs::create_dir_all(dos.join("setup")).unwrap();
		std::fs::create_dir_all(dos.join("dist")).unwrap();
		std::fs::write(dos.join("setup/Cargo.toml"), "").unwrap();
		std::fs::write(dos.join("build.sh"), "exit 1\n").unwrap();
		std::fs::write(dos.join("dist/SETUP.EXE"), b"MZ").unwrap();
		if std::env::var_os("LIMINST_DOS_RUNTIME").is_some() {
			return;
		}
		// The walk goes up from a folder inside the checkout, and `build.sh` (which fails) is
		// not run because the runtime is already there.
		let mut h = hints(&tmp.path().join("deeper/still"));
		h.allow_build = true;
		let f = find(Flavour::Dos, &h).unwrap();
		assert_eq!(f.source, RuntimeSource::Checkout);
	}
}
