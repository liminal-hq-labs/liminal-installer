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

/// The environment variable that names the WinUI 3 shell's folder.
pub const WINUI_SHELL_ENV: &str = "LIMINST_WINUI_SHELL";
/// The shell program, at the top of its folder.
pub const WINUI_SHELL_EXE: &str = "LiminalSetup.exe";
/// The engine library the shell calls, beside it.
pub const WINUI_SHELL_DLL: &str = "li_setup.dll";

/// The WinUI 3 shell's folder, read: every file below it, by its `/` path.
#[derive(Debug, Clone)]
pub struct ShellFolder {
	/// `(path below the folder with `/` between parts, file on disk)`, in name order.
	pub files: Vec<(String, PathBuf)>,
	pub bytes: u64,
}

/// Reads the shell's folder. The files a setup program brings itself (`payload.lip`, `manifest.json`, an `.ico`
/// at the top level, which are what a smoke test or a person leaves there) are not part of the shell and are left out.
pub fn scan_winui_shell(dir: &Path) -> Result<ShellFolder, String> {
	fn walk(
		root: &Path,
		dir: &Path,
		out: &mut Vec<(String, PathBuf)>,
		bytes: &mut u64,
	) -> Result<(), String> {
		let mut entries: Vec<_> = std::fs::read_dir(dir)
			.map_err(|e| format!("cannot read {}: {e}", dir.display()))?
			.collect::<Result<_, _>>()
			.map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
		entries.sort_by_key(std::fs::DirEntry::file_name);
		for entry in entries {
			let path = entry.path();
			let kind = entry
				.file_type()
				.map_err(|e| format!("cannot read {}: {e}", path.display()))?;
			if kind.is_dir() {
				walk(root, &path, out, bytes)?;
			} else if kind.is_file() {
				let rel = path
					.strip_prefix(root)
					.map_err(|e| e.to_string())?
					.components()
					.map(|c| c.as_os_str().to_string_lossy().into_owned())
					.collect::<Vec<_>>();
				let top = rel.len() == 1;
				let name = rel.join("/");
				let lower = name.to_ascii_lowercase();
				if top && matches!(lower.as_str(), "payload.lip" | "manifest.json")
					|| top && lower.ends_with(".ico")
				{
					continue;
				}
				*bytes += entry
					.metadata()
					.map_err(|e| format!("cannot read {}: {e}", path.display()))?
					.len();
				out.push((name, path));
			}
		}
		Ok(())
	}
	let mut files = Vec::new();
	let mut bytes = 0u64;
	walk(dir, dir, &mut files, &mut bytes)?;
	for needed in [WINUI_SHELL_EXE, WINUI_SHELL_DLL] {
		if !files.iter().any(|(n, _)| n == needed) {
			return Err(format!(
				"{} is not the WinUI 3 shell's folder: it has no {needed} (build one with winui/tools/publish.ps1 or unzip liminal-winui-shell-win-x64.zip)",
				dir.display()
			));
		}
	}
	Ok(ShellFolder { files, bytes })
}

/// A WinUI 3 shell folder found by [`find_winui_shell`].
#[derive(Debug, Clone)]
pub struct ShellFound {
	pub path: PathBuf,
	pub source: RuntimeSource,
	/// Names this build of the shell: the SHA-256 of its file names and sizes.
	pub build_id: String,
	/// Every file's size added up.
	pub bytes: u64,
	pub files: u32,
}

fn shell_found(
	path: PathBuf,
	source: RuntimeSource,
	named: bool,
) -> Result<ShellFound, BuildError> {
	let folder = scan_winui_shell(&path).map_err(|e| {
		if named {
			other(format!("the WinUI 3 shell: {e}"))
		} else {
			other(e)
		}
	})?;
	let listing: String = folder
		.files
		.iter()
		.map(|(name, file)| {
			let len = std::fs::metadata(file).map_or(0, |m| m.len());
			format!("{name}:{len}\n")
		})
		.collect();
	Ok(ShellFound {
		build_id: sha256_hex(listing.as_bytes()),
		path,
		source,
		bytes: folder.bytes,
		files: folder.files.len() as u32,
	})
}

/// Finds the WinUI 3 shell's folder, in the order of [`find`]: the path named, `LIMINST_WINUI_SHELL`, then this
/// repository's own publish folder (`winui/out/shell`). Nothing here builds it: the shell is C# and builds on
/// Windows (`winui/tools/publish.ps1`, or the `liminal-winui-shell-win-x64` artefact of the `WinUI shell` job).
pub fn find_winui_shell(hints: &RuntimeHints) -> Result<ShellFound, BuildError> {
	if let Some(p) = hints.named.clone() {
		return shell_found(p, RuntimeSource::Named, true);
	}
	if let Some(p) = std::env::var_os(WINUI_SHELL_ENV).map(PathBuf::from) {
		return shell_found(p, RuntimeSource::Environment, true);
	}
	for start in &hints.search_from {
		if let Some(dir) = start
			.ancestors()
			.map(|d| d.join("winui/out/shell"))
			.find(|d| d.join(WINUI_SHELL_EXE).is_file())
		{
			return shell_found(dir, RuntimeSource::Checkout, false);
		}
	}
	Err(BuildError::RuntimeMissing(format!(
		"no WinUI 3 shell: pass --winui-shell PATH to its folder, set {WINUI_SHELL_ENV}, or publish one with winui/tools/publish.ps1 (it builds on Windows; the `WinUI shell` CI job's artefact is the same folder, zipped)"
	)))
}

/// The environment variable that names the canvas runner. Set but empty, it means there is none, and a
/// checkout's build is not looked for.
pub const CANVAS_RUNNER_ENV: &str = "LIMINST_CANVAS_RUNNER";
/// The canvas runner's file name on Windows.
pub const CANVAS_RUNNER_EXE: &str = "liminal-canvas.exe";
/// Where a checkout's release build of the Windows runner is, from the repository's root.
const CANVAS_CHECKOUT: &str = "canvas/target/x86_64-pc-windows-msvc/release";

/// Finds the Windows canvas runner, in the order of [`find`]: the path named (`--canvas-runner`, or a
/// Preferences entry), `LIMINST_CANVAS_RUNNER`, then this repository's own build of it. Nothing here
/// builds it: it needs the MSVC cross-build and Lintel.
pub fn find_canvas_runner(hints: &RuntimeHints) -> Result<RuntimeFound, BuildError> {
	canvas_runner_from(hints, std::env::var_os(CANVAS_RUNNER_ENV))
}

fn canvas_runner_from(
	hints: &RuntimeHints,
	env: Option<std::ffi::OsString>,
) -> Result<RuntimeFound, BuildError> {
	let label = "canvas";
	let missing = || {
		BuildError::RuntimeMissing(format!(
			"no canvas runner: pass --canvas-runner PATH to {CANVAS_RUNNER_EXE}, set {CANVAS_RUNNER_ENV}, or build one in {CANVAS_CHECKOUT}"
		))
	};
	if let Some(p) = hints.named.clone() {
		return found(p, RuntimeSource::Named, label, true);
	}
	match env {
		Some(p) if p.is_empty() => return Err(missing()),
		Some(p) => return found(PathBuf::from(p), RuntimeSource::Environment, label, true),
		None => {}
	}
	hints
		.search_from
		.iter()
		.flat_map(|start| start.ancestors())
		.map(|d| d.join(CANVAS_CHECKOUT).join(CANVAS_RUNNER_EXE))
		.find(|p| p.is_file())
		.map_or_else(
			|| Err(missing()),
			|p| found(p, RuntimeSource::Checkout, label, false),
		)
}

/// The environment variable that names the canvas runner built for this machine, which draws previews
/// and is a Linux target's window. Set but empty, it means there is none.
pub const CANVAS_HOST_RUNNER_ENV: &str = "LIMINST_CANVAS_HOST_RUNNER";
/// Where a checkout's release build of the runner for this machine is, from the repository's root.
const CANVAS_HOST_CHECKOUT: &str = "canvas/target/release";

/// The canvas runner's file name on this machine (`liminal-canvas`, `liminal-canvas.exe` on Windows).
pub fn canvas_host_runner_name() -> String {
	format!("liminal-canvas{}", std::env::consts::EXE_SUFFIX)
}

/// Finds the canvas runner built for this machine, in the order of [`find`]: the path named (a
/// Preferences entry), `LIMINST_CANVAS_HOST_RUNNER`, then this repository's own release build of it.
/// Nothing here builds it.
pub fn find_canvas_host_runner(hints: &RuntimeHints) -> Result<RuntimeFound, BuildError> {
	canvas_host_runner_from(hints, std::env::var_os(CANVAS_HOST_RUNNER_ENV))
}

fn canvas_host_runner_from(
	hints: &RuntimeHints,
	env: Option<std::ffi::OsString>,
) -> Result<RuntimeFound, BuildError> {
	let label = "canvas (this machine's)";
	let name = canvas_host_runner_name();
	let missing = || {
		BuildError::RuntimeMissing(format!(
			"no canvas runner for this machine: name one in Preferences > Runtimes, set {CANVAS_HOST_RUNNER_ENV}, or build one in {CANVAS_HOST_CHECKOUT} (`cargo build --release -p liminal-canvas` in canvas/)"
		))
	};
	if let Some(p) = hints.named.clone() {
		return found(p, RuntimeSource::Named, label, true);
	}
	match env {
		Some(p) if p.is_empty() => return Err(missing()),
		Some(p) => return found(PathBuf::from(p), RuntimeSource::Environment, label, true),
		None => {}
	}
	hints
		.search_from
		.iter()
		.flat_map(|start| start.ancestors())
		.map(|d| d.join(CANVAS_HOST_CHECKOUT).join(&name))
		.find(|p| p.is_file())
		.map_or_else(
			|| Err(missing()),
			|p| found(p, RuntimeSource::Checkout, label, false),
		)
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

	fn stage_shell(root: &Path) {
		std::fs::create_dir_all(root.join("Microsoft.UI.Xaml/Assets")).unwrap();
		std::fs::write(root.join(WINUI_SHELL_EXE), b"MZ-shell").unwrap();
		std::fs::write(root.join(WINUI_SHELL_DLL), b"MZ-dll").unwrap();
		std::fs::write(root.join("Microsoft.UI.Xaml/Assets/a.bin"), b"asset").unwrap();
		// What a smoke test leaves behind is not the shell's.
		std::fs::write(root.join("payload.lip"), b"lip").unwrap();
		std::fs::write(root.join("old.ico"), b"ico").unwrap();
	}

	#[test]
	fn a_shell_folder_is_read_with_its_subfolders_and_not_what_a_run_left_in_it() {
		let tmp = tempfile::tempdir().unwrap();
		stage_shell(tmp.path());
		let folder = scan_winui_shell(tmp.path()).unwrap();
		let names: Vec<&str> = folder.files.iter().map(|(n, _)| n.as_str()).collect();
		assert_eq!(
			names,
			[
				"LiminalSetup.exe",
				"Microsoft.UI.Xaml/Assets/a.bin",
				"li_setup.dll"
			]
		);
		assert_eq!(folder.bytes, 5 + 6 + 8);
	}

	#[test]
	fn a_folder_without_the_shell_or_its_library_says_what_is_missing() {
		let tmp = tempfile::tempdir().unwrap();
		std::fs::write(tmp.path().join(WINUI_SHELL_EXE), b"MZ").unwrap();
		let e = scan_winui_shell(tmp.path()).unwrap_err();
		assert!(
			e.contains("li_setup.dll") && e.contains("publish.ps1"),
			"{e}"
		);
	}

	#[test]
	fn a_named_shell_is_found_and_measured_and_a_missing_one_names_the_ways() {
		let tmp = tempfile::tempdir().unwrap();
		stage_shell(tmp.path());
		let mut h = hints(&tmp.path().join("elsewhere"));
		h.named = Some(tmp.path().to_path_buf());
		let found = find_winui_shell(&h).unwrap();
		assert_eq!(
			(found.source, found.files, found.bytes),
			(RuntimeSource::Named, 3, 19)
		);
		assert_eq!(found.build_id.len(), 64);
		h.named = Some(tmp.path().join("nope"));
		assert!(
			find_winui_shell(&h)
				.unwrap_err()
				.to_string()
				.contains("the WinUI 3 shell")
		);
		if std::env::var_os(WINUI_SHELL_ENV).is_some() {
			return;
		}
		let e = find_winui_shell(&hints(&tmp.path().join("empty"))).unwrap_err();
		assert!(matches!(e, BuildError::RuntimeMissing(_)));
		let text = e.to_string();
		assert!(
			text.contains("--winui-shell") && text.contains(WINUI_SHELL_ENV),
			"{text}"
		);
	}

	#[test]
	fn a_checkout_s_publish_folder_is_found_by_walking_up() {
		if std::env::var_os(WINUI_SHELL_ENV).is_some() {
			return;
		}
		let tmp = tempfile::tempdir().unwrap();
		stage_shell(&tmp.path().join("winui/out/shell"));
		let found = find_winui_shell(&hints(&tmp.path().join("a/b"))).unwrap();
		assert_eq!(found.source, RuntimeSource::Checkout);
	}

	#[test]
	fn the_canvas_runner_is_named_then_the_environments_then_the_checkouts() {
		let tmp = tempfile::tempdir().unwrap();
		let dir = tmp.path().join(CANVAS_CHECKOUT);
		std::fs::create_dir_all(&dir).unwrap();
		std::fs::write(dir.join(CANVAS_RUNNER_EXE), b"MZ-checkout").unwrap();
		let other = tmp.path().join("other.exe");
		std::fs::write(&other, b"MZ-other").unwrap();
		let mut h = hints(&tmp.path().join("deeper/still"));
		let f = canvas_runner_from(&h, None).unwrap();
		assert_eq!(f.source, RuntimeSource::Checkout);
		assert_eq!(f.bytes, b"MZ-checkout");
		let f = canvas_runner_from(&h, Some(other.clone().into())).unwrap();
		assert_eq!(f.source, RuntimeSource::Environment);
		// Set but empty: there is none, whatever the checkout holds.
		let e = canvas_runner_from(&h, Some("".into())).unwrap_err();
		assert!(matches!(e, BuildError::RuntimeMissing(_)), "{e}");
		h.named = Some(other);
		let f = canvas_runner_from(&h, Some("".into())).unwrap();
		assert_eq!(f.source, RuntimeSource::Named);
		h.named = Some(tmp.path().join("nope.exe"));
		let e = canvas_runner_from(&h, None).unwrap_err().to_string();
		assert!(e.starts_with("cannot read the canvas runtime"), "{e}");
	}

	#[test]
	fn a_missing_canvas_runner_names_the_ways_to_supply_one() {
		let tmp = tempfile::tempdir().unwrap();
		let e = canvas_runner_from(&hints(tmp.path()), None)
			.unwrap_err()
			.to_string();
		assert!(
			e.contains("--canvas-runner") && e.contains(CANVAS_RUNNER_ENV),
			"{e}"
		);
	}

	#[test]
	fn the_host_canvas_runner_is_named_then_the_environments_then_the_release_build() {
		let tmp = tempfile::tempdir().unwrap();
		let dir = tmp.path().join(CANVAS_HOST_CHECKOUT);
		std::fs::create_dir_all(&dir).unwrap();
		std::fs::write(dir.join(canvas_host_runner_name()), b"ELF-checkout").unwrap();
		// The Windows build beside it is not this machine's program.
		std::fs::create_dir_all(tmp.path().join(CANVAS_CHECKOUT)).unwrap();
		std::fs::write(
			tmp.path().join(CANVAS_CHECKOUT).join(CANVAS_RUNNER_EXE),
			b"MZ",
		)
		.unwrap();
		let other = tmp.path().join("other");
		std::fs::write(&other, b"ELF-other").unwrap();
		let mut h = hints(&tmp.path().join("a/b"));
		let f = canvas_host_runner_from(&h, None).unwrap();
		assert_eq!(
			(f.source, f.bytes.as_slice()),
			(RuntimeSource::Checkout, &b"ELF-checkout"[..])
		);
		let f = canvas_host_runner_from(&h, Some(other.clone().into())).unwrap();
		assert_eq!(f.source, RuntimeSource::Environment);
		let e = canvas_host_runner_from(&h, Some("".into())).unwrap_err();
		assert!(matches!(e, BuildError::RuntimeMissing(_)), "{e}");
		assert!(e.to_string().contains(CANVAS_HOST_RUNNER_ENV), "{e}");
		h.named = Some(other);
		let f = canvas_host_runner_from(&h, Some("".into())).unwrap();
		assert_eq!(f.source, RuntimeSource::Named);
	}
}
