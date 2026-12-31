// The real machine: the local file system, with the platform's own registry and shortcuts on Windows.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use li_model::Scope;
use li_script::ScriptFs;

#[cfg(windows)]
use crate::machine::decode_registry_value;
use crate::machine::{Dirs, Machine, NodeKind};

/// The local machine. Files go through `std::fs`. The registry stand-in is a JSON file,
/// `{user_data}/liminal-installer/registry.json`, deleted when it empties.
///
/// On Windows, a machine made by [`RealMachine::from_environment`] (or its scoped form) uses the
/// real registry for `registry.set` values, writes shortcuts as `.lnk` files with their
/// AppUserModelID, and can ask for elevation. A machine from [`RealMachine::new`] or
/// [`RealMachine::sandboxed`] never touches the system's registry or shell: it is for tests and
/// dry runs against a scratch directory, and behaves the same on every platform.
pub struct RealMachine {
	dirs: Dirs,
	/// Whether this machine is the person's own, and so may use the platform's registry and shell.
	native: bool,
}

/// The registry key and value name inside an engine registry key (`registry:HKLM\...:Name`).
/// `None` for the other kinds of stand-in entry (file types, `PATH` entries and so on).
#[cfg(windows)]
fn registry_value_target(key: &str) -> Option<(&str, &str)> {
	key.strip_prefix("registry:")?.split_once(':')
}

/// The desktop folder a `user-dirs.dirs` names, in the one form xdg-user-dirs writes:
/// `XDG_DESKTOP_DIR="$HOME/Bureau"` or an absolute path. The home folder itself is how a person
/// says there is no such folder, so it is `None`.
fn xdg_desktop(text: &str, home: &Path) -> Option<PathBuf> {
	let value = text
		.lines()
		.filter_map(|l| l.trim().strip_prefix("XDG_DESKTOP_DIR="))
		.next_back()?
		.trim()
		.strip_prefix('"')?
		.strip_suffix('"')?;
	let mut plain = String::new();
	let mut chars = value.chars();
	while let Some(c) = chars.next() {
		plain.push(if c == '\\' { chars.next()? } else { c });
	}
	let dir = match plain.strip_prefix("$HOME") {
		Some(rest) => home.join(rest.strip_prefix('/').unwrap_or(rest)),
		None => PathBuf::from(plain),
	};
	(dir.is_absolute() && dir != home).then_some(dir)
}

impl RealMachine {
	pub fn new(dirs: Dirs) -> Self {
		RealMachine {
			dirs,
			native: false,
		}
	}

	/// User-scope directories from the XDG variables and `HOME`:
	/// `{user_data}` is `$XDG_DATA_HOME` or `~/.local/share`, `{start_menu}` is its `applications`
	/// directory, `{desktop}` is the person's desktop folder as `user-dirs.dirs` names it, else
	/// `~/Desktop`, and `{system_data}` is `/usr/share`.
	///
	/// On Windows the directories are the person's known folders (`%LOCALAPPDATA%`, their Start
	/// menu, desktop and Startup folders, `%ProgramData%`, the Windows and system folders).
	pub fn from_environment() -> Self {
		Self::from_environment_scoped(Scope::User)
	}

	/// The same machine for an install `scope`. Only Windows tells the two apart: a machine scope
	/// puts shortcuts in the shared Start menu, desktop and Startup folders.
	pub fn from_environment_scoped(scope: Scope) -> Self {
		#[cfg(windows)]
		if let Some(dirs) = crate::real_windows::dirs(scope == Scope::Machine) {
			return RealMachine { dirs, native: true };
		}
		#[cfg(not(windows))]
		let _ = scope;
		let home = std::env::var_os("HOME")
			.map(PathBuf::from)
			.unwrap_or_else(|| PathBuf::from("/"));
		let user_data = std::env::var_os("XDG_DATA_HOME")
			.map(PathBuf::from)
			.filter(|p| p.is_absolute())
			.unwrap_or_else(|| home.join(".local/share"));
		let config = std::env::var_os("XDG_CONFIG_HOME")
			.map(PathBuf::from)
			.filter(|p| p.is_absolute())
			.unwrap_or_else(|| home.join(".config"));
		let mut machine = RealMachine::new(Dirs {
			start_menu: user_data.join("applications"),
			desktop: std::fs::read_to_string(config.join("user-dirs.dirs"))
				.ok()
				.and_then(|text| xdg_desktop(&text, &home))
				.unwrap_or_else(|| home.join("Desktop")),
			startup: config.join("autostart"),
			system_data: PathBuf::from("/usr/share"),
			temp: std::env::temp_dir(),
			windows: None,
			system: None,
			user_data,
		});
		machine.native = cfg!(windows);
		machine
	}

	/// Whether this process holds administrator rights that a program it starts would inherit:
	/// an elevated token on Windows, root (directly or through `sudo`) elsewhere.
	pub fn has_admin_rights(&self) -> bool {
		#[cfg(windows)]
		{
			crate::real_windows::is_elevated()
		}
		#[cfg(unix)]
		{
			rustix::process::geteuid().is_root() || std::env::var_os("SUDO_USER").is_some()
		}
		#[cfg(not(any(unix, windows)))]
		{
			false
		}
	}

	/// Whether this process may write machine-wide places (`HKLM`, Program Files, the shared
	/// Start menu). On Windows that is an elevated token. Elsewhere the engine does not ask, so
	/// this is always `true`.
	pub fn is_elevated(&self) -> bool {
		#[cfg(windows)]
		{
			crate::real_windows::is_elevated()
		}
		#[cfg(not(windows))]
		{
			true
		}
	}

	/// Runs this program again with `args` and the Windows `runas` verb (the elevation prompt),
	/// waits for it and returns its exit code. `Ok(None)` when this platform has no such prompt.
	/// A prompt the person declines is a `PermissionDenied` error.
	pub fn relaunch_elevated(&self, args: &[OsString]) -> io::Result<Option<i32>> {
		#[cfg(windows)]
		{
			let program = std::env::current_exe()?;
			crate::real_windows::run_elevated(&program, args).map(Some)
		}
		#[cfg(not(windows))]
		{
			let _ = args;
			Ok(None)
		}
	}

	/// A machine whose directories all live under `root`. Existing directories are created so
	/// that a tree snapshot taken before an install is complete. Meant for tests and dry runs
	/// against a scratch directory.
	pub fn sandboxed(root: &Path) -> io::Result<Self> {
		let dirs = Dirs {
			user_data: root.join("data"),
			system_data: root.join("sysdata"),
			start_menu: root.join("data/applications"),
			desktop: root.join("Desktop"),
			startup: root.join("config/autostart"),
			temp: root.join("tmp"),
			windows: Some(root.join("windows")),
			system: Some(root.join("windows/system")),
		};
		for d in [
			&dirs.user_data,
			&dirs.system_data,
			&dirs.desktop,
			&dirs.startup,
			&dirs.temp,
		] {
			std::fs::create_dir_all(d)?;
		}
		for d in dirs.windows.iter().chain(&dirs.system) {
			std::fs::create_dir_all(d)?;
		}
		Ok(RealMachine::new(dirs))
	}

	fn registry_path(&self) -> PathBuf {
		self.dirs.user_data.join("liminal-installer/registry.json")
	}

	fn load_registry(&self) -> BTreeMap<String, String> {
		std::fs::read(self.registry_path())
			.ok()
			.and_then(|b| serde_json::from_slice(&b).ok())
			.unwrap_or_default()
	}
}

impl Machine for RealMachine {
	fn dirs(&self) -> &Dirs {
		&self.dirs
	}

	fn os(&self) -> &str {
		std::env::consts::OS
	}

	fn arch(&self) -> &str {
		std::env::consts::ARCH
	}

	fn shortcut_extension(&self) -> &str {
		if self.native && cfg!(windows) {
			"lnk"
		} else {
			"desktop"
		}
	}

	fn write_shortcut(
		&mut self,
		file: &Path,
		target: &Path,
		args: Option<&str>,
		app_id: Option<&str>,
	) -> io::Result<bool> {
		#[cfg(windows)]
		if self.native {
			crate::real_windows::write_link(file, target, args, app_id)?;
			return Ok(true);
		}
		let _ = (file, target, args, app_id);
		Ok(false)
	}

	fn kind(&self, path: &Path) -> Option<NodeKind> {
		let meta = std::fs::symlink_metadata(path).ok()?;
		if meta.is_dir() {
			Some(NodeKind::Dir)
		} else {
			Some(NodeKind::File)
		}
	}

	fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
		std::fs::read(path)
	}

	fn list(&self, path: &Path) -> io::Result<Vec<PathBuf>> {
		let mut out = Vec::new();
		for entry in std::fs::read_dir(path)? {
			out.push(entry?.path());
		}
		out.sort();
		Ok(out)
	}

	fn is_executable(&self, path: &Path) -> bool {
		#[cfg(unix)]
		{
			use std::os::unix::fs::PermissionsExt;
			std::fs::metadata(path).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
		}
		#[cfg(not(unix))]
		{
			let _ = path;
			false
		}
	}

	fn in_use(&self, path: &Path, removing: bool) -> Option<io::Error> {
		if !path.is_file() {
			return None;
		}
		// Opened and closed again at once: nothing is truncated and no date changes.
		let held = |options: &mut std::fs::OpenOptions| {
			options.open(path).err().filter(crate::error::in_use)
		};
		let mut writing = std::fs::OpenOptions::new();
		writing.write(true);
		if !removing {
			return held(&mut writing);
		}
		// Elsewhere than Windows a file in use can always be removed.
		#[cfg(windows)]
		{
			use std::os::windows::fs::OpenOptionsExt;
			const DELETE: u32 = 0x0001_0000;
			if let Some(e) = held(std::fs::OpenOptions::new().access_mode(DELETE)) {
				return Some(e);
			}
			// A running program lets itself be opened for removal and then refuses it; it
			// does refuse to be opened for writing.
			let program = path
				.extension()
				.is_some_and(|x| x.eq_ignore_ascii_case("exe") || x.eq_ignore_ascii_case("dll"));
			if program {
				return held(&mut writing);
			}
		}
		None
	}

	fn write(&mut self, path: &Path, data: &[u8], executable: bool) -> io::Result<()> {
		std::fs::write(path, data)?;
		#[cfg(unix)]
		{
			use std::os::unix::fs::PermissionsExt;
			let mode = if executable { 0o755 } else { 0o644 };
			std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))?;
		}
		#[cfg(not(unix))]
		let _ = executable;
		Ok(())
	}

	fn append(&mut self, path: &Path, data: &[u8]) -> io::Result<()> {
		use std::io::Write;
		let mut f = std::fs::OpenOptions::new()
			.create(true)
			.append(true)
			.open(path)?;
		f.write_all(data)
	}

	fn create_dir(&mut self, path: &Path) -> io::Result<()> {
		std::fs::create_dir(path)
	}

	fn remove_file(&mut self, path: &Path) -> io::Result<()> {
		std::fs::remove_file(path)
	}

	fn remove_dir(&mut self, path: &Path) -> io::Result<()> {
		std::fs::remove_dir(path)
	}

	fn free_space(&self, path: &Path) -> u64 {
		#[cfg(windows)]
		{
			crate::real_windows::free_space(path)
		}
		#[cfg(unix)]
		{
			let mut probe = path;
			while !probe.exists() {
				match probe.parent() {
					Some(p) => probe = p,
					None => return u64::MAX,
				}
			}
			match rustix::fs::statvfs(probe) {
				Ok(s) => s.f_bavail.saturating_mul(s.f_frsize),
				Err(_) => u64::MAX,
			}
		}
		#[cfg(not(any(unix, windows)))]
		{
			let _ = path;
			u64::MAX
		}
	}

	fn registry_get(&self, key: &str) -> Option<String> {
		#[cfg(windows)]
		if self.native
			&& let Some((path, name)) = registry_value_target(key)
			&& let Some(path) = crate::real_windows::KeyPath::parse(path)
		{
			return crate::real_windows::read_value(&path, name);
		}
		self.load_registry().get(key).cloned()
	}

	fn registry_set(&mut self, key: &str, value: Option<&str>) -> io::Result<()> {
		#[cfg(windows)]
		if self.native
			&& let Some((path, name)) = registry_value_target(key)
			&& let Some(path) = crate::real_windows::KeyPath::parse(path)
		{
			return match value {
				Some(stored) => {
					crate::real_windows::write_value(&path, name, &decode_registry_value(stored))
				}
				None => crate::real_windows::delete_value(&path, name),
			};
		}
		let mut reg = self.load_registry();
		match value {
			Some(v) => {
				reg.insert(key.to_owned(), v.to_owned());
			}
			None => {
				reg.remove(key);
			}
		}
		let path = self.registry_path();
		if reg.is_empty() {
			match std::fs::remove_file(&path) {
				Ok(()) => {}
				Err(e) if e.kind() == io::ErrorKind::NotFound => {}
				Err(e) => return Err(e),
			}
			// Remove the directory only if it holds nothing else.
			if let Some(dir) = path.parent() {
				let _ = std::fs::remove_dir(dir);
			}
			return Ok(());
		}
		if let Some(dir) = path.parent() {
			std::fs::create_dir_all(dir)?;
		}
		std::fs::write(
			&path,
			serde_json::to_vec_pretty(&reg).map_err(io::Error::other)?,
		)
	}

	fn launch(&mut self, path: &Path, args: &[String]) -> io::Result<()> {
		let mut command = std::process::Command::new(path);
		// A program started from its own folder finds what lies beside it.
		if let Some(folder) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
			command.current_dir(folder);
		}
		command
			.args(args)
			.stdin(std::process::Stdio::null())
			.spawn()
			.map(|_| ())
	}

	fn run(&mut self, program: &Path, args: &[String]) -> io::Result<i32> {
		#[cfg(windows)]
		let mut command = crate::real_windows::command(program, args);
		#[cfg(not(windows))]
		let mut command = std::process::Command::new(program);
		#[cfg(not(windows))]
		command.args(args);
		let started = command.stdin(std::process::Stdio::null()).status();
		match started {
			Ok(status) => Ok(status.code().unwrap_or(-1)),
			// A setup that asks for administrator rights (a Tauri NSIS setup built for `both` or
			// `perMachine`) cannot start with `CreateProcess`: Windows says 740. Start it with the
			// `runas` verb, which raises the elevation prompt, and wait for it.
			#[cfg(windows)]
			Err(e) if self.native && e.raw_os_error() == Some(740) => {
				let argv: Vec<OsString> = args.iter().map(OsString::from).collect();
				crate::real_windows::run_elevated(program, &argv)
			}
			Err(e) => Err(e),
		}
	}

	fn run_for(
		&mut self,
		program: &Path,
		args: &[String],
		wait_ms: u32,
	) -> io::Result<Option<i32>> {
		let mut child = std::process::Command::new(program)
			.args(args)
			.stdin(std::process::Stdio::null())
			.spawn()?;
		let deadline = std::time::Instant::now() + std::time::Duration::from_millis(wait_ms.into());
		loop {
			if let Some(status) = child.try_wait()? {
				return Ok(Some(status.code().unwrap_or(-1)));
			}
			if std::time::Instant::now() >= deadline {
				// Still running: left alone, as the caller asked only to wait this long.
				return Ok(None);
			}
			std::thread::sleep(std::time::Duration::from_millis(20));
		}
	}

	fn script_fs(&self) -> Arc<dyn ScriptFs> {
		Arc::new(StdFs)
	}
}

struct StdFs;

impl ScriptFs for StdFs {
	fn read(&self, path: &str) -> Result<Vec<u8>, String> {
		std::fs::read(path).map_err(|e| format!("{path}: {e}"))
	}

	fn exists(&self, path: &str) -> bool {
		Path::new(path).exists()
	}

	fn list(&self, path: &str) -> Result<Vec<String>, String> {
		let mut names: Vec<String> = std::fs::read_dir(path)
			.map_err(|e| format!("{path}: {e}"))?
			.filter_map(|e| e.ok())
			.map(|e| e.file_name().to_string_lossy().into_owned())
			.collect();
		names.sort();
		Ok(names)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_desktop_is_the_folder_the_person_has() {
		let home = Path::new("/h");
		let of = |text: &str| xdg_desktop(text, home);
		assert_eq!(
			of("# made by xdg-user-dirs-update\nXDG_DESKTOP_DIR=\"$HOME/Bureau\"\n"),
			Some("/h/Bureau".into())
		);
		assert_eq!(
			of("XDG_DESKTOP_DIR=\"/data/My \\\"desk\\\"\"\n"),
			Some("/data/My \"desk\"".into())
		);
		assert_eq!(of("XDG_DESKTOP_DIR=\"$HOME/\"\n"), None, "switched off");
		assert_eq!(of("XDG_DESKTOP_DIR=\"$HOME\"\n"), None);
		assert_eq!(of("XDG_DESKTOP_DIR=\"Desktop\"\n"), None, "not a path");
		assert_eq!(of("XDG_DOWNLOAD_DIR=\"$HOME/Downloads\"\n"), None);
		assert_eq!(of("XDG_DESKTOP_DIR=$HOME/Bureau\n"), None, "not quoted");
	}
}
