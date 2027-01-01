// The runner's own files inside an install: `{install}/.liminal/runner/`.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use li_model::Feed;
use li_pack::VerifyingKey;

use crate::{RunnerError, RunnerResult};

pub const RUNNER_DIR: &str = ".liminal/runner";
pub const BINARY: &str = "liminal-engine";
pub const PAYLOAD: &str = "payload.lip";
pub const FEED_KEY: &str = "feed.pub";
pub const FEED_SEEN: &str = "feed-seen.json";

/// The folder a `.run` extracts its programs into.
const BOOTSTRAP_DIR: &str = "engine";

/// What a `.run` with a window holds in [`BOOTSTRAP_DIR`] (`li-build`'s `canvas_linux`): the script that picks
/// the window or the terminal, both programs and what the window reads. All of them are kept, so
/// the installed copy starts the same way the `.run` did.
const WINDOW_SET: [&str; 7] = [
	"liminal-setup",
	"liminal-canvas",
	BINARY,
	"NOTICE.txt",
	"theme-light.json",
	"theme-dark.json",
	"setup.ico",
];

/// Whether `folder` is the programs of a `.run` with a window.
fn holds_window_set(folder: &Path) -> bool {
	folder.file_name().is_some_and(|n| n == BOOTSTRAP_DIR)
		&& WINDOW_SET[..3].iter().all(|n| folder.join(n).is_file())
}

/// Copies the rest of a window set from `from` into `to`, keeping each file's mode. `skip` is the
/// running program, which is copied already.
fn copy_window_set(from: &Path, to: &Path, skip: &std::ffi::OsStr) -> RunnerResult<()> {
	for name in WINDOW_SET {
		let source = from.join(name);
		if skip == name || !source.is_file() {
			continue;
		}
		let dest = to.join(name);
		make_writable(&dest).map_err(|e| io(&dest, e))?;
		std::fs::copy(&source, &dest).map_err(|e| io(&dest, e))?;
		make_writable(&dest).map_err(|e| io(&dest, e))?;
	}
	Ok(())
}

fn io(path: &Path, e: std::io::Error) -> RunnerError {
	RunnerError::new(format!("{}: {e}", path.display()))
}

/// Where the runner keeps its files for an install.
pub fn dir(install_dir: &Path) -> PathBuf {
	install_dir.join(RUNNER_DIR)
}

/// The install directory this binary belongs to, when it runs from the stash.
pub fn install_dir_of_current_exe() -> Option<PathBuf> {
	let exe = std::env::current_exe().ok()?;
	let runner = exe.parent()?;
	let liminal = runner.parent()?;
	if runner.file_name()? == "runner" && liminal.file_name()? == ".liminal" {
		Some(liminal.parent()?.to_path_buf())
	} else {
		None
	}
}

pub fn write(install_dir: &Path, name: &str, bytes: &[u8]) -> RunnerResult<()> {
	let d = dir(install_dir);
	std::fs::create_dir_all(&d).map_err(|e| io(&d, e))?;
	let p = d.join(name);
	std::fs::write(&p, bytes).map_err(|e| io(&p, e))
}

pub fn read(install_dir: &Path, name: &str) -> RunnerResult<Vec<u8>> {
	let p = dir(install_dir).join(name);
	std::fs::read(&p).map_err(|e| io(&p, e))
}

pub fn read_optional(install_dir: &Path, name: &str) -> Option<Vec<u8>> {
	std::fs::read(dir(install_dir).join(name)).ok()
}

/// The feed key pinned when the product was installed.
pub fn pinned_key(install_dir: &Path) -> RunnerResult<Option<VerifyingKey>> {
	match read_optional(install_dir, FEED_KEY) {
		Some(b) => Ok(Some(li_pack::parse_public_key(&String::from_utf8_lossy(
			&b,
		))?)),
		None => Ok(None),
	}
}

/// The last feed that verified, for the rollback check.
pub fn last_feed(install_dir: &Path) -> Option<Feed> {
	serde_json::from_slice(&read_optional(install_dir, FEED_SEEN)?).ok()
}

/// The name a program with an appended pack keeps itself under.
static KEPT_AS: OnceLock<&'static str> = OnceLock::new();

/// Names the program kept from a one-file setup. Such a file is called whatever the download was
/// called, which changes with each version, so the copy in an install takes the runner's own name.
pub fn keep_appended_as(name: &'static str) {
	let _ = KEPT_AS.set(name);
}

/// The file name a runner keeps in the stash: its own, so the web runner stays `liminal-runner`,
/// or `kept_as` when a pack is appended to it.
fn name_in_stash(exe: &Path, kept_as: Option<&str>) -> OsString {
	if let Some(name) = kept_as
		&& crate::appended::locate(exe).is_some()
	{
		return name.into();
	}
	exe.file_name()
		.map_or_else(|| BINARY.into(), ToOwned::to_owned)
}

fn exe_name(exe: &Path) -> OsString {
	name_in_stash(exe, KEPT_AS.get().copied())
}

/// The program [`save`] keeps in an install, as a placeholder path (`{install}/.liminal/runner/liminal-canvas.exe`):
/// this one, under the name [`save`] gives it. A Windows install names it in its Installed apps entry.
pub fn kept_program() -> String {
	let name = std::env::current_exe()
		.ok()
		.map_or_else(|| BINARY.into(), |e| exe_name(&e));
	format!("{{install}}/{RUNNER_DIR}/{}", name.to_string_lossy())
}

/// Lets the owner write the file at `path` again; a file that is not there is left alone. A copy
/// carries its source's read-only attribute (Windows) or mode (unix), and a setup run from a CD or a
/// read-only ISO is read-only, so its copy would be too, and the next copy over it fails with access
/// denied (Windows error 5). Copies into an install or the temporary folder go through this.
pub fn make_writable(path: &Path) -> std::io::Result<()> {
	let Ok(meta) = std::fs::metadata(path) else {
		return Ok(());
	};
	let mut perms = meta.permissions();
	if !perms.readonly() {
		return Ok(());
	}
	#[cfg(unix)]
	{
		use std::os::unix::fs::PermissionsExt;
		perms.set_mode(perms.mode() | 0o200);
	}
	// On Windows this clears only the read-only attribute: there is no world-writable mode to fear.
	#[cfg(not(unix))]
	#[allow(clippy::permissions_set_readonly_false)]
	perms.set_readonly(false);
	std::fs::set_permissions(path, perms)
}

/// Copies a program, leaving off a pack appended to it: the copy kept in an install is the runner
/// alone. A read-only copy from an earlier install is replaced, and the new copy is writable.
fn copy_program(exe: &Path, dest: &Path) -> RunnerResult<()> {
	use std::io::{Read, Write};
	make_writable(dest).map_err(|e| io(dest, e))?;
	match crate::appended::locate(exe) {
		None => {
			std::fs::copy(exe, dest).map_err(|e| io(dest, e))?;
		}
		Some(located) => {
			let src = std::fs::File::open(exe).map_err(|e| io(exe, e))?;
			let mut out = std::fs::File::create(dest).map_err(|e| io(dest, e))?;
			std::io::copy(&mut src.take(located.offset), &mut out).map_err(|e| io(dest, e))?;
			out.flush().map_err(|e| io(dest, e))?;
		}
	}
	make_writable(dest).map_err(|e| io(dest, e))
}

/// Copies this binary into the stash and writes the `.lip` and the pinned key beside it.
pub fn save(install_dir: &Path, lip: &[u8], key: Option<&VerifyingKey>) -> RunnerResult<()> {
	let exe = std::env::current_exe().map_err(|e| RunnerError::new(e.to_string()))?;
	save_program(&exe, &exe_name(&exe), install_dir, lip, key)
}

/// [`save`] for the program at `exe`, kept as `name`.
fn save_program(
	exe: &Path,
	name: &std::ffi::OsStr,
	install_dir: &Path,
	lip: &[u8],
	key: Option<&VerifyingKey>,
) -> RunnerResult<()> {
	let d = dir(install_dir);
	std::fs::create_dir_all(&d).map_err(|e| io(&d, e))?;
	let dest = d.join(name);
	if std::fs::canonicalize(exe).ok() != std::fs::canonicalize(&dest).ok() {
		copy_program(exe, &dest)?;
		#[cfg(unix)]
		{
			use std::os::unix::fs::PermissionsExt;
			std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(0o755))
				.map_err(|e| io(&dest, e))?;
		}
	}
	if let Some(folder) = exe.parent().filter(|f| holds_window_set(f)) {
		copy_window_set(folder, &d, name)?;
	}
	write(install_dir, PAYLOAD, lip)?;
	if let Some(k) = key {
		write(
			install_dir,
			FEED_KEY,
			format!("{}\n", li_pack::public_key_hex(k)).as_bytes(),
		)?;
	}
	Ok(())
}

/// Removes the files the stub extracted (`engine/` and `payload.lip` under `from`), now that
/// the runner has its own copies, and `from` itself when it is empty and not the install.
pub fn clean_bootstrap(from: &Path, install_dir: &Path) {
	let name = std::env::current_exe()
		.ok()
		.map_or_else(|| BINARY.into(), |e| exe_name(&e));
	// Only what the `.run` stub extracted goes: a folder with no `engine/` is a bundle someone keeps.
	if !from.join("engine").join(&name).is_file() {
		return;
	}
	let programs = from.join(BOOTSTRAP_DIR);
	if holds_window_set(&programs) {
		for file in WINDOW_SET {
			let _ = std::fs::remove_file(programs.join(file));
		}
	}
	let _ = std::fs::remove_file(programs.join(name));
	let _ = std::fs::remove_dir(programs);
	let _ = std::fs::remove_file(from.join(PAYLOAD));
	if from != install_dir {
		let _ = std::fs::remove_dir(from);
	}
}

/// Removes the stash, then the receipt's directory and the install directory if they are empty.
pub fn remove(install_dir: &Path) {
	let _ = std::fs::remove_dir_all(dir(install_dir));
	let _ = std::fs::remove_dir(install_dir.join(".liminal"));
	let _ = std::fs::remove_dir(install_dir);
}

/// [`remove`] for a process that is the temporary copy of the runner: the stash holds the program
/// that started this one, which is still running on Windows, so a helper removes the stash, the
/// install's own folders when empty and this copy's folder a few seconds after both have exited.
/// Elsewhere nothing is locked and it is [`remove`].
pub fn remove_after_exit(install_dir: &Path) {
	#[cfg(windows)]
	{
		use std::os::windows::process::CommandExt;
		const DETACHED_PROCESS: u32 = 0x0000_0008;
		const CREATE_NO_WINDOW: u32 = 0x0800_0000;
		let copy = std::env::current_exe()
			.ok()
			.and_then(|e| e.parent().map(Path::to_path_buf));
		let mut line = format!(
			"\"ping -n 4 127.0.0.1 >nul & rmdir /s /q \"{}\" & rmdir \"{}\" & rmdir \"{}\"",
			dir(install_dir).display(),
			install_dir.join(".liminal").display(),
			install_dir.display(),
		);
		if let Some(copy) = copy {
			line.push_str(&format!(" & rmdir /s /q \"{}\"", copy.display()));
		}
		line.push('"');
		let _ = std::process::Command::new("cmd")
			.raw_arg("/C")
			.raw_arg(line)
			.creation_flags(DETACHED_PROCESS | CREATE_NO_WINDOW)
			.spawn();
	}
	#[cfg(not(windows))]
	{
		remove(install_dir);
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	/// A setup run from a CD is read-only, and so is the copy an older runner kept: the copy over it
	/// works and leaves a writable file (Windows error 5 on the second install before).
	#[cfg(unix)]
	#[test]
	fn a_read_only_program_is_copied_over_a_read_only_copy() {
		use std::os::unix::fs::PermissionsExt;
		let scratch = tempfile::tempdir().unwrap();
		let exe = scratch.path().join("setup.exe");
		let dest = scratch.path().join("liminal-engine");
		std::fs::write(&exe, b"runner, second build").unwrap();
		std::fs::write(&dest, b"runner, first build").unwrap();
		for p in [&exe, &dest] {
			std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o555)).unwrap();
		}
		copy_program(&exe, &dest).unwrap();
		assert_eq!(std::fs::read(&dest).unwrap(), b"runner, second build");
		assert!(!std::fs::metadata(&dest).unwrap().permissions().readonly());
		copy_program(&exe, &dest).unwrap();
	}

	#[test]
	fn a_window_set_is_kept_whole_and_cleared_from_where_it_was_extracted() {
		let scratch = tempfile::tempdir().unwrap();
		let from = scratch.path().join("prefix");
		let programs = from.join(BOOTSTRAP_DIR);
		std::fs::create_dir_all(&programs).unwrap();
		for name in ["liminal-setup", "liminal-canvas", BINARY, "NOTICE.txt"] {
			std::fs::write(programs.join(name), name).unwrap();
		}
		assert!(holds_window_set(&programs));
		let kept = scratch.path().join("kept");
		std::fs::create_dir_all(&kept).unwrap();
		copy_window_set(&programs, &kept, std::ffi::OsStr::new("liminal-canvas")).unwrap();
		assert!(kept.join("liminal-setup").is_file() && kept.join(BINARY).is_file());
		assert!(kept.join("NOTICE.txt").is_file() && !kept.join("liminal-canvas").is_file());
		std::fs::remove_file(programs.join("liminal-setup")).unwrap();
		assert!(!holds_window_set(&programs), "a plain engine folder");
	}

	#[test]
	fn the_kept_program_is_this_one_in_the_runner_folder() {
		let exe = std::env::current_exe().unwrap();
		let name = exe.file_name().unwrap().to_string_lossy();
		assert_eq!(
			kept_program(),
			format!("{{install}}/.liminal/runner/{name}")
		);
	}

	/// A one-file setup run over an install that already keeps the runner: the download's name is
	/// not used, so the runner is replaced and no second program is left behind.
	#[test]
	fn a_one_file_setup_replaces_the_runner_an_install_keeps() {
		let scratch = tempfile::tempdir().unwrap();
		let install = scratch.path().join("install");
		write(&install, "liminal-canvas.exe", b"the older runner").unwrap();
		write(&install, PAYLOAD, b"older").unwrap();
		let exe = scratch.path().join("fizz-1.0.1-setup.exe");
		let file = crate::appended::append(b"MZ-the-newer-runner", b"lip", b"{}").unwrap();
		std::fs::write(&exe, file).unwrap();

		let name = name_in_stash(&exe, Some("liminal-canvas.exe"));
		save_program(&exe, &name, &install, b"newer", None).unwrap();

		let mut kept: Vec<_> = std::fs::read_dir(dir(&install))
			.unwrap()
			.map(|entry| entry.unwrap().file_name())
			.collect();
		kept.sort();
		assert_eq!(kept, ["liminal-canvas.exe", PAYLOAD]);
		assert_eq!(
			read(&install, "liminal-canvas.exe").unwrap(),
			b"MZ-the-newer-runner"
		);
	}

	#[test]
	fn a_program_with_no_pack_keeps_its_own_name() {
		let scratch = tempfile::tempdir().unwrap();
		let exe = scratch.path().join("liminal-runner.exe");
		std::fs::write(&exe, b"MZ").unwrap();
		assert_eq!(
			name_in_stash(&exe, Some("liminal-canvas.exe")),
			"liminal-runner.exe"
		);
	}

	#[test]
	fn making_a_missing_file_writable_is_a_no_op() {
		let scratch = tempfile::tempdir().unwrap();
		make_writable(&scratch.path().join("absent")).unwrap();
	}
}
