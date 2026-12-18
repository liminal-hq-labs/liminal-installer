// The runner's own files inside an install: `{install}/.liminal/runner/`.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::path::{Path, PathBuf};

use li_model::Feed;
use li_pack::VerifyingKey;

use crate::{RunnerError, RunnerResult};

pub const RUNNER_DIR: &str = ".liminal/runner";
pub const BINARY: &str = "liminal-engine";
pub const PAYLOAD: &str = "payload.lip";
pub const FEED_KEY: &str = "feed.pub";
pub const FEED_SEEN: &str = "feed-seen.json";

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

/// The file name a runner keeps in the stash: its own, so the web runner stays `liminal-runner`.
fn exe_name(exe: &Path) -> std::ffi::OsString {
	exe.file_name()
		.map_or_else(|| BINARY.into(), ToOwned::to_owned)
}

/// Copies a program, leaving off a pack appended to it: the copy kept in an install is the runner
/// alone.
fn copy_program(exe: &Path, dest: &Path) -> RunnerResult<()> {
	use std::io::{Read, Write};
	let Some(located) = crate::appended::locate(exe) else {
		std::fs::copy(exe, dest).map_err(|e| io(dest, e))?;
		return Ok(());
	};
	let src = std::fs::File::open(exe).map_err(|e| io(exe, e))?;
	let mut out = std::fs::File::create(dest).map_err(|e| io(dest, e))?;
	std::io::copy(&mut src.take(located.offset), &mut out).map_err(|e| io(dest, e))?;
	out.flush().map_err(|e| io(dest, e))
}

/// Copies this binary into the stash and writes the `.lip` and the pinned key beside it.
pub fn save(install_dir: &Path, lip: &[u8], key: Option<&VerifyingKey>) -> RunnerResult<()> {
	let d = dir(install_dir);
	std::fs::create_dir_all(&d).map_err(|e| io(&d, e))?;
	let exe = std::env::current_exe().map_err(|e| RunnerError::new(e.to_string()))?;
	let dest = d.join(exe_name(&exe));
	if std::fs::canonicalize(&exe).ok() != std::fs::canonicalize(&dest).ok() {
		copy_program(&exe, &dest)?;
		#[cfg(unix)]
		{
			use std::os::unix::fs::PermissionsExt;
			std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(0o755))
				.map_err(|e| io(&dest, e))?;
		}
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
	let _ = std::fs::remove_file(from.join("engine").join(name));
	let _ = std::fs::remove_dir(from.join("engine"));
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
