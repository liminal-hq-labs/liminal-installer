// The real machine's Windows half: the registry, elevation, shell links and known folders.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Everything here goes through the `windows` crate and is compiled only on Windows.
//!
//! **Registry keys** are the engine's own form: `HKLM\SOFTWARE\Vendor\Product`. A hive is `HKLM`
//! or `HKCU` (or the long `HKEY_LOCAL_MACHINE` and `HKEY_CURRENT_USER`). Keys are opened in the
//! 64-bit view, so `HKLM\SOFTWARE\WOW6432Node\...` names the 32-bit view's data literally, which
//! is how Microsoft documents the WebView2 key. A hive written `HKLM32` or `HKCU32` opens the
//! 32-bit view of the path after it, the same data a 32-bit program sees at `HKLM\SOFTWARE\...`.
//!
//! **Values** are text. A value written as `dword:xxxxxxxx` is a `REG_DWORD` (the form
//! `registry.rs` uses), anything else a `REG_SZ`, and a `REG_DWORD` is read back as
//! `dword:xxxxxxxx`, so a value the engine overwrote can be put back as it was.

use std::ffi::OsString;
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use windows::Win32::Foundation::{
	CloseHandle, ERROR_ACCESS_DENIED, ERROR_CANCELLED, ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA,
	ERROR_PATH_NOT_FOUND, ERROR_SUCCESS, HANDLE, WAIT_OBJECT_0, WIN32_ERROR,
};
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{
	CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
	CoTaskMemFree, CoUninitialize, IPersistFile, STGM_READ,
};
use windows::Win32::System::Registry::{
	HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, KEY_SET_VALUE, KEY_WOW64_32KEY,
	KEY_WOW64_64KEY, REG_DWORD, REG_EXPAND_SZ, REG_OPTION_NON_VOLATILE, REG_SAM_FLAGS, REG_SZ,
	REG_VALUE_TYPE, RegCloseKey, RegCreateKeyExW, RegDeleteKeyExW, RegDeleteValueW, RegOpenKeyExW,
	RegQueryInfoKeyW, RegQueryValueExW, RegSetValueExW,
};
use windows::Win32::System::Threading::{
	GetCurrentProcess, GetExitCodeProcess, INFINITE, OpenProcessToken, WaitForSingleObject,
};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{
	FOLDERID_CommonPrograms, FOLDERID_CommonStartup, FOLDERID_Desktop, FOLDERID_LocalAppData,
	FOLDERID_ProgramData, FOLDERID_Programs, FOLDERID_PublicDesktop, FOLDERID_Startup,
	FOLDERID_System, FOLDERID_Windows, IShellLinkW, KF_FLAG_DEFAULT, SEE_MASK_NOCLOSEPROCESS,
	SHELLEXECUTEINFOW, SHGetKnownFolderPath, ShellExecuteExW, ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW, SW_SHOWNORMAL};
use windows::core::{GUID, HSTRING, Interface, PCWSTR};

use crate::machine::Dirs;

fn wide(text: &str) -> Vec<u16> {
	text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn os_error(code: WIN32_ERROR, what: &str) -> io::Error {
	let err = io::Error::from_raw_os_error(code.0 as i32);
	if code == ERROR_ACCESS_DENIED {
		io::Error::new(
			io::ErrorKind::PermissionDenied,
			format!("{what}: access denied; this needs an elevated (administrator) process"),
		)
	} else {
		io::Error::new(err.kind(), format!("{what}: {err}"))
	}
}

/// A message box with an OK button, for what has to be said before there is a window.
pub fn show_message(title: &str, text: &str) {
	let (title, text) = (wide(title), wide(text));
	// SAFETY: both strings end in a zero and live until the call returns.
	unsafe {
		MessageBoxW(
			None,
			PCWSTR(text.as_ptr()),
			PCWSTR(title.as_ptr()),
			MB_OK | MB_ICONERROR,
		);
	}
}

// --- The registry ---

/// A registry key: the hive, the view it is opened in, and the path below the hive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyPath {
	hive: HKEY,
	view: REG_SAM_FLAGS,
	sub: String,
}

impl KeyPath {
	/// `HKLM\SOFTWARE\X`, `HKCU\Software\X`, `HKLM32\SOFTWARE\X` and the long hive names.
	pub fn parse(key: &str) -> Option<KeyPath> {
		let key = key.trim_matches('\\');
		let (hive_name, sub) = key.split_once('\\').unwrap_or((key, ""));
		let (hive, view) = match hive_name.to_ascii_uppercase().as_str() {
			"HKLM" | "HKEY_LOCAL_MACHINE" => (HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY),
			"HKCU" | "HKEY_CURRENT_USER" => (HKEY_CURRENT_USER, KEY_WOW64_64KEY),
			"HKLM32" => (HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY),
			"HKCU32" => (HKEY_CURRENT_USER, KEY_WOW64_32KEY),
			_ => return None,
		};
		Some(KeyPath {
			hive,
			view,
			sub: sub.to_owned(),
		})
	}

	fn open(&self, access: REG_SAM_FLAGS) -> Result<HKEY, WIN32_ERROR> {
		let mut handle = HKEY::default();
		let sub = HSTRING::from(self.sub.as_str());
		let code = unsafe {
			RegOpenKeyExW(
				self.hive,
				&sub,
				Some(0),
				REG_SAM_FLAGS(access.0 | self.view.0),
				&mut handle,
			)
		};
		if code == ERROR_SUCCESS {
			Ok(handle)
		} else {
			Err(code)
		}
	}

	fn create(&self) -> Result<HKEY, WIN32_ERROR> {
		let mut handle = HKEY::default();
		let sub = HSTRING::from(self.sub.as_str());
		let code = unsafe {
			RegCreateKeyExW(
				self.hive,
				&sub,
				None,
				PCWSTR::null(),
				REG_OPTION_NON_VOLATILE,
				REG_SAM_FLAGS(KEY_SET_VALUE.0 | KEY_QUERY_VALUE.0 | self.view.0),
				None,
				&mut handle,
				None,
			)
		};
		if code == ERROR_SUCCESS {
			Ok(handle)
		} else {
			Err(code)
		}
	}

	/// The key one level up, or `None` at the hive.
	fn parent(&self) -> Option<KeyPath> {
		let (parent, _) = self.sub.rsplit_once('\\')?;
		Some(KeyPath {
			hive: self.hive,
			view: self.view,
			sub: parent.to_owned(),
		})
	}

	fn depth(&self) -> usize {
		self.sub.split('\\').filter(|p| !p.is_empty()).count()
	}
}

/// Closes a key when it goes out of scope.
struct Open(HKEY);

impl Drop for Open {
	fn drop(&mut self) {
		unsafe {
			let _ = RegCloseKey(self.0);
		}
	}
}

/// Reads one value as text: `REG_SZ` and `REG_EXPAND_SZ` as they are stored, `REG_DWORD` as
/// `dword:xxxxxxxx`. `None` when the key or value is missing or of another type.
pub fn read_value(key: &KeyPath, name: &str) -> Option<String> {
	let handle = Open(key.open(KEY_QUERY_VALUE).ok()?);
	let value_name = HSTRING::from(name);
	let mut kind = REG_VALUE_TYPE(0);
	let mut size = 0u32;
	let code = unsafe {
		RegQueryValueExW(
			handle.0,
			&value_name,
			None,
			Some(&mut kind),
			None,
			Some(&mut size),
		)
	};
	if code != ERROR_SUCCESS && code != ERROR_MORE_DATA {
		return None;
	}
	let mut data = vec![0u8; size as usize + 2];
	let code = unsafe {
		RegQueryValueExW(
			handle.0,
			&value_name,
			None,
			Some(&mut kind),
			Some(data.as_mut_ptr()),
			Some(&mut size),
		)
	};
	if code != ERROR_SUCCESS {
		return None;
	}
	data.truncate(size as usize);
	match kind {
		REG_SZ | REG_EXPAND_SZ => {
			let units: Vec<u16> = data
				.as_chunks::<2>()
				.0
				.iter()
				.map(|c| u16::from_le_bytes(*c))
				.take_while(|&u| u != 0)
				.collect();
			Some(String::from_utf16_lossy(&units))
		}
		REG_DWORD if data.len() >= 4 => Some(format!(
			"dword:{:08x}",
			u32::from_le_bytes([data[0], data[1], data[2], data[3]])
		)),
		_ => None,
	}
}

/// The `REG_DWORD` a `dword:xxxxxxxx` text names.
fn parse_dword(text: &str) -> Option<u32> {
	let digits = text.strip_prefix("dword:")?;
	(digits.len() == 8).then(|| u32::from_str_radix(digits, 16).ok())?
}

/// Writes one value, creating the key and its parents, as `REG_DWORD` for `dword:xxxxxxxx` and as
/// `REG_SZ` otherwise.
pub fn write_value(key: &KeyPath, name: &str, text: &str) -> io::Result<()> {
	let what = format!("{}\\{}", key.sub, name);
	let handle = Open(key.create().map_err(|c| os_error(c, &what))?);
	let value_name = HSTRING::from(name);
	let code = if let Some(number) = parse_dword(text) {
		let bytes = number.to_le_bytes();
		unsafe { RegSetValueExW(handle.0, &value_name, None, REG_DWORD, Some(&bytes)) }
	} else {
		let bytes: Vec<u8> = wide(text).iter().flat_map(|u| u.to_le_bytes()).collect();
		unsafe { RegSetValueExW(handle.0, &value_name, None, REG_SZ, Some(&bytes)) }
	};
	if code == ERROR_SUCCESS {
		Ok(())
	} else {
		Err(os_error(code, &what))
	}
}

/// Deletes one value (a missing one is not an error), then removes the key and each parent that
/// is left with no values and no subkeys, so an uninstall leaves no empty publisher key behind.
/// A key directly below a hive (`Software`) and `Software\Classes` are never removed.
pub fn delete_value(key: &KeyPath, name: &str) -> io::Result<()> {
	let what = format!("{}\\{}", key.sub, name);
	let handle = match key.open(REG_SAM_FLAGS(KEY_SET_VALUE.0 | KEY_QUERY_VALUE.0)) {
		Ok(h) => Open(h),
		Err(code) if code == ERROR_FILE_NOT_FOUND || code == ERROR_PATH_NOT_FOUND => return Ok(()),
		Err(code) => return Err(os_error(code, &what)),
	};
	let value_name = HSTRING::from(name);
	let code = unsafe { RegDeleteValueW(handle.0, &value_name) };
	if code != ERROR_SUCCESS && code != ERROR_FILE_NOT_FOUND {
		return Err(os_error(code, &what));
	}
	drop(handle);
	prune(key);
	Ok(())
}

fn is_empty(key: &KeyPath) -> bool {
	let Ok(handle) = key.open(KEY_QUERY_VALUE) else {
		return false;
	};
	let handle = Open(handle);
	let (mut subkeys, mut values) = (0u32, 0u32);
	let code = unsafe {
		RegQueryInfoKeyW(
			handle.0,
			None,
			None,
			None,
			Some(&mut subkeys),
			None,
			None,
			Some(&mut values),
			None,
			None,
			None,
			None,
		)
	};
	code == ERROR_SUCCESS && subkeys == 0 && values == 0
}

/// Whether `key` exists.
pub fn key_exists(key: &KeyPath) -> bool {
	key.open(KEY_QUERY_VALUE).map(|h| drop(Open(h))).is_ok()
}

/// A key that may be removed once empty: anything below `Software` and its like, except
/// `Software\Classes`, which Windows expects to exist.
fn prunable(key: &KeyPath) -> bool {
	key.depth() > 1 && !key.sub.eq_ignore_ascii_case(r"Software\Classes")
}

fn prune(key: &KeyPath) {
	let mut current = key.clone();
	while prunable(&current) && is_empty(&current) {
		let sub = HSTRING::from(current.sub.as_str());
		let code = unsafe { RegDeleteKeyExW(current.hive, &sub, current.view.0, None) };
		if code != ERROR_SUCCESS {
			break;
		}
		match current.parent() {
			Some(parent) => current = parent,
			None => break,
		}
	}
}

// --- Elevation ---

/// Whether this process runs with an elevated token (an administrator who has approved UAC, or
/// the built-in administrator with UAC off).
pub fn is_elevated() -> bool {
	unsafe {
		let mut token = HANDLE::default();
		if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
			return false;
		}
		let mut elevation = TOKEN_ELEVATION::default();
		let mut returned = 0u32;
		let ok = GetTokenInformation(
			token,
			TokenElevation,
			Some(&mut elevation as *mut TOKEN_ELEVATION as *mut _),
			size_of::<TOKEN_ELEVATION>() as u32,
			&mut returned,
		)
		.is_ok();
		let _ = CloseHandle(token);
		ok && elevation.TokenIsElevated != 0
	}
}

/// An NSIS setup reads `/D=<directory>` as the rest of its command line and does not accept
/// quotes around it, even when the path holds spaces.
fn is_nsis_directory(arg: &std::ffi::OsStr) -> bool {
	arg.to_string_lossy().starts_with("/D=")
}

/// A command for `program` with `args`, quoted the way Windows expects except for NSIS's `/D=`.
pub fn command(program: &Path, args: &[String]) -> std::process::Command {
	use std::os::windows::process::CommandExt;
	let mut command = std::process::Command::new(program);
	for arg in args {
		if is_nsis_directory(std::ffi::OsStr::new(arg)) {
			command.raw_arg(arg);
		} else {
			command.arg(arg);
		}
	}
	command
}

/// Quotes one argument for a Windows command line.
fn quote_arg(arg: &std::ffi::OsStr) -> Vec<u16> {
	let units: Vec<u16> = arg.encode_wide().collect();
	if is_nsis_directory(arg) {
		return units;
	}
	let plain = !units.is_empty()
		&& !units
			.iter()
			.any(|&u| u == b' ' as u16 || u == b'\t' as u16 || u == b'"' as u16);
	if plain {
		return units;
	}
	let mut out = vec![b'"' as u16];
	let mut backslashes = 0usize;
	for &unit in &units {
		if unit == b'\\' as u16 {
			backslashes += 1;
			continue;
		}
		if unit == b'"' as u16 {
			out.extend(std::iter::repeat_n(b'\\' as u16, backslashes * 2 + 1));
		} else {
			out.extend(std::iter::repeat_n(b'\\' as u16, backslashes));
		}
		backslashes = 0;
		out.push(unit);
	}
	out.extend(std::iter::repeat_n(b'\\' as u16, backslashes * 2));
	out.push(b'"' as u16);
	out
}

/// Runs `program` with `args` through `ShellExecuteEx` and the `runas` verb, which raises the
/// elevation prompt, and waits for it. Returns its exit code. A prompt the person declines is
/// `PermissionDenied`.
pub fn run_elevated(program: &Path, args: &[OsString]) -> io::Result<i32> {
	let mut line: Vec<u16> = Vec::new();
	for (i, arg) in args.iter().enumerate() {
		if i > 0 {
			line.push(b' ' as u16);
		}
		line.extend(quote_arg(arg));
	}
	line.push(0);
	let file: Vec<u16> = program
		.as_os_str()
		.encode_wide()
		.chain(std::iter::once(0))
		.collect();
	let verb = wide("runas");
	let mut info = SHELLEXECUTEINFOW {
		cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
		fMask: SEE_MASK_NOCLOSEPROCESS,
		lpVerb: PCWSTR(verb.as_ptr()),
		lpFile: PCWSTR(file.as_ptr()),
		lpParameters: PCWSTR(line.as_ptr()),
		nShow: SW_SHOWNORMAL.0,
		..Default::default()
	};
	if let Err(e) = unsafe { ShellExecuteExW(&mut info) } {
		let cancelled = e.code() == ERROR_CANCELLED.to_hresult();
		return Err(if cancelled {
			io::Error::new(
				io::ErrorKind::PermissionDenied,
				"the elevation prompt was declined",
			)
		} else {
			io::Error::other(format!(
				"could not start {} elevated: {e}",
				program.display()
			))
		});
	}
	let process = info.hProcess;
	if process.is_invalid() {
		return Err(io::Error::other("the elevated process has no handle"));
	}
	let waited = unsafe { WaitForSingleObject(process, INFINITE) };
	let mut code = 0u32;
	let got = unsafe { GetExitCodeProcess(process, &mut code) };
	unsafe {
		let _ = CloseHandle(process);
	}
	if waited != WAIT_OBJECT_0 || got.is_err() {
		return Err(io::Error::other(
			"could not read the elevated process's exit code",
		));
	}
	Ok(code as i32)
}

// --- Shell links ---

/// Keeps COM initialised on this thread for the length of a call.
struct Com {
	uninitialise: bool,
}

impl Com {
	fn start() -> Com {
		// `S_OK` and `S_FALSE` both need a matching `CoUninitialize`; a thread already set up as
		// multithreaded (`RPC_E_CHANGED_MODE`) is left as it is.
		let result = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
		Com {
			uninitialise: result.is_ok(),
		}
	}
}

impl Drop for Com {
	fn drop(&mut self) {
		if self.uninitialise {
			unsafe { CoUninitialize() };
		}
	}
}

fn com_err(what: &str, e: windows::core::Error) -> io::Error {
	io::Error::other(format!("{what}: {e}"))
}

/// Writes a `.lnk` file to `target` with `args`, the target's folder as the working directory and
/// `app_id` as its AppUserModelID (so the taskbar, the Start menu and notifications treat it as
/// the same app as the running program).
pub fn write_link(
	file: &Path,
	target: &Path,
	args: Option<&str>,
	app_id: Option<&str>,
) -> io::Result<()> {
	let _com = Com::start();
	let target_text = target.to_string_lossy().replace('/', "\\");
	unsafe {
		let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
			.map_err(|e| com_err("creating a shell link", e))?;
		link.SetPath(&HSTRING::from(target_text.as_str()))
			.map_err(|e| com_err("setting the shortcut's target", e))?;
		if let Some(dir) = Path::new(&target_text).parent() {
			let _ = link.SetWorkingDirectory(&HSTRING::from(dir.to_string_lossy().as_ref()));
		}
		if let Some(args) = args.filter(|a| !a.is_empty()) {
			link.SetArguments(&HSTRING::from(args))
				.map_err(|e| com_err("setting the shortcut's arguments", e))?;
		}
		if let Some(id) = app_id.filter(|i| !i.is_empty()) {
			let store: IPropertyStore = link
				.cast()
				.map_err(|e| com_err("opening the shortcut's property store", e))?;
			store
				.SetValue(&PKEY_AppUserModel_ID, &PROPVARIANT::from(id))
				.map_err(|e| com_err("setting the AppUserModelID", e))?;
			store
				.Commit()
				.map_err(|e| com_err("saving the AppUserModelID", e))?;
		}
		let persist: IPersistFile = link.cast().map_err(|e| com_err("saving the shortcut", e))?;
		persist
			.Save(&HSTRING::from(file.to_string_lossy().as_ref()), true)
			.map_err(|e| com_err("saving the shortcut", e))
	}
}

/// What a `.lnk` file holds: its target, its arguments and its AppUserModelID.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkInfo {
	pub target: String,
	pub args: String,
	pub app_id: Option<String>,
}

/// Reads a `.lnk` back, for tests and the verification runs.
pub fn read_link(file: &Path) -> io::Result<LinkInfo> {
	let _com = Com::start();
	unsafe {
		let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
			.map_err(|e| com_err("creating a shell link", e))?;
		let persist: IPersistFile = link.cast().map_err(|e| com_err("loading a shortcut", e))?;
		persist
			.Load(&HSTRING::from(file.to_string_lossy().as_ref()), STGM_READ)
			.map_err(|e| com_err("loading the shortcut", e))?;
		let mut path = [0u16; 1024];
		link.GetPath(&mut path, std::ptr::null_mut(), 0)
			.map_err(|e| com_err("reading the shortcut's target", e))?;
		let mut args = [0u16; 1024];
		link.GetArguments(&mut args)
			.map_err(|e| com_err("reading the shortcut's arguments", e))?;
		let store: IPropertyStore = link
			.cast()
			.map_err(|e| com_err("opening the shortcut's property store", e))?;
		let value = store
			.GetValue(&PKEY_AppUserModel_ID)
			.map_err(|e| com_err("reading the AppUserModelID", e))?;
		let id = value.to_string();
		let text = |units: &[u16]| {
			let end = units.iter().position(|&u| u == 0).unwrap_or(units.len());
			String::from_utf16_lossy(&units[..end])
		};
		Ok(LinkInfo {
			target: text(&path),
			args: text(&args),
			app_id: (!id.is_empty()).then_some(id),
		})
	}
}

// --- Folders and disks ---

pub(crate) fn known_folder(id: &GUID) -> Option<PathBuf> {
	unsafe {
		let raw = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
		let units = std::slice::from_raw_parts(raw.0, raw.len());
		let path = PathBuf::from(OsString::from_wide(units));
		CoTaskMemFree(Some(raw.0 as *const _));
		Some(path)
	}
}

/// The directories behind the placeholders. A person's own folders for a user scope; the shared
/// Start menu, desktop and Startup folders for a machine scope.
pub fn dirs(machine_scope: bool) -> Option<Dirs> {
	let local = known_folder(&FOLDERID_LocalAppData)?;
	let program_data = known_folder(&FOLDERID_ProgramData)?;
	let (start_menu, desktop, startup) = if machine_scope {
		(
			known_folder(&FOLDERID_CommonPrograms)?,
			known_folder(&FOLDERID_PublicDesktop)?,
			known_folder(&FOLDERID_CommonStartup)?,
		)
	} else {
		(
			known_folder(&FOLDERID_Programs)?,
			known_folder(&FOLDERID_Desktop)?,
			known_folder(&FOLDERID_Startup)?,
		)
	};
	Some(Dirs {
		user_data: local,
		system_data: program_data,
		start_menu,
		desktop,
		startup,
		temp: std::env::temp_dir(),
		windows: known_folder(&FOLDERID_Windows),
		system: known_folder(&FOLDERID_System),
	})
}

/// Bytes free to the person on the volume holding `path`.
pub fn free_space(path: &Path) -> u64 {
	let mut probe = path;
	while !probe.exists() {
		match probe.parent() {
			Some(p) => probe = p,
			None => return u64::MAX,
		}
	}
	let wide_path: Vec<u16> = probe
		.as_os_str()
		.encode_wide()
		.chain(std::iter::once(0))
		.collect();
	let mut available = 0u64;
	let ok = unsafe {
		GetDiskFreeSpaceExW(PCWSTR(wide_path.as_ptr()), Some(&mut available), None, None)
	};
	if ok.is_ok() { available } else { u64::MAX }
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn key_paths_name_a_hive_a_view_and_a_subkey() {
		let key = KeyPath::parse(r"HKLM\SOFTWARE\WOW6432Node\Vendor\App").unwrap();
		assert_eq!(key.hive, HKEY_LOCAL_MACHINE);
		assert_eq!(key.view, KEY_WOW64_64KEY);
		assert_eq!(key.sub, r"SOFTWARE\WOW6432Node\Vendor\App");
		let key = KeyPath::parse(r"hkcu32\Software\Vendor").unwrap();
		assert_eq!(key.hive, HKEY_CURRENT_USER);
		assert_eq!(key.view, KEY_WOW64_32KEY);
		assert!(KeyPath::parse(r"HKXX\Software").is_none());
	}

	#[test]
	fn dwords_are_eight_hex_digits() {
		assert_eq!(parse_dword("dword:00000001"), Some(1));
		assert_eq!(parse_dword("dword:1"), None);
		assert_eq!(parse_dword("1"), None);
	}

	#[test]
	fn arguments_are_quoted_for_a_command_line() {
		let q = |s: &str| String::from_utf16_lossy(&quote_arg(std::ffi::OsStr::new(s)));
		assert_eq!(q("plain"), "plain");
		assert_eq!(q("two words"), "\"two words\"");
		assert_eq!(q(r"C:\a b\"), r#""C:\a b\\""#);
		assert_eq!(q(r#"say "hi""#), r#""say \"hi\"""#);
		assert_eq!(q(""), "\"\"");
		assert_eq!(
			q(r"/D=C:\Program Files\Plume Notes"),
			r"/D=C:\Program Files\Plume Notes"
		);
	}
}
