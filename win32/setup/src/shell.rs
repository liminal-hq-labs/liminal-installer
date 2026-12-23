// The shell: special folders, the registry, shortcut files and the folder picker.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Start menu shortcuts are `.lnk` files written through `IShellLink` and `IPersistFile` (COM, from
//! `ole32`, which Windows 95 has). The vtables are called by hand: there is no `windows` crate here and
//! no C runtime. See D65 for why this and not Program Manager DDE or writing the `.lnk` format.

use alloc::string::{String, ToString};
use core::ffi::c_void;
use core::ptr::{null, null_mut};

use li_retro::platform::ArpExtra;

use crate::sys::*;
use crate::text::{ansi, utf8, wide};

const CLSID_SHELL_LINK: Guid = Guid {
	d1: 0x0002_1401,
	d2: 0,
	d3: 0,
	d4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46],
};
const IID_ISHELL_LINK_A: Guid = Guid {
	d1: 0x0002_14EE,
	d2: 0,
	d3: 0,
	d4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46],
};
const IID_IPERSIST_FILE: Guid = Guid {
	d1: 0x0000_010B,
	d2: 0,
	d3: 0,
	d4: [0xC0, 0, 0, 0, 0, 0, 0, 0x46],
};

type Method = *const c_void;

/// The `n`th entry of a COM object's vtable.
///
/// # Safety
/// `obj` must be a live COM interface pointer with at least `n + 1` methods.
unsafe fn method(obj: *mut c_void, n: usize) -> Method {
	let vtbl = *(obj as *const *const Method);
	*vtbl.add(n)
}

unsafe fn release(obj: *mut c_void) {
	let f: unsafe extern "system" fn(*mut c_void) -> u32 = core::mem::transmute(method(obj, 2));
	f(obj);
}

/// Writes `lnk`, a shortcut to `target` with the command line `args` that starts in `work_dir`, showing the
/// icon at `icon.1` of the file `icon.0` when one is given. Returns the COM error code on failure.
pub fn make_shortcut(
	lnk: &str,
	target: &str,
	args: &str,
	work_dir: &str,
	description: &str,
	icon: Option<(&str, u32)>,
) -> Result<(), u32> {
	// SAFETY: standard IShellLink use. Every interface pointer is checked, used within its vtable's
	// signatures and released.
	unsafe {
		CoInitialize(null());
		let mut link: *mut c_void = null_mut();
		let hr = CoCreateInstance(
			&CLSID_SHELL_LINK,
			null_mut(),
			CLSCTX_INPROC_SERVER,
			&IID_ISHELL_LINK_A,
			&mut link,
		);
		if hr < 0 || link.is_null() {
			CoUninitialize();
			return Err(hr as u32);
		}
		let result = (|| {
			let (t, w, d) = (ansi(target), ansi(work_dir), ansi(description));
			type SetStr = unsafe extern "system" fn(*mut c_void, *const u8) -> i32;
			let set_path: SetStr = core::mem::transmute(method(link, 20));
			let set_dir: SetStr = core::mem::transmute(method(link, 9));
			let set_desc: SetStr = core::mem::transmute(method(link, 7));
			let hr = set_path(link, t.as_ptr());
			if hr < 0 {
				return Err(hr as u32);
			}
			set_dir(link, w.as_ptr());
			set_desc(link, d.as_ptr());
			if !args.is_empty() {
				let a = ansi(args);
				let set_args: SetStr = core::mem::transmute(method(link, 11));
				set_args(link, a.as_ptr());
			}
			if let Some((path, index)) = icon {
				let i = ansi(path);
				let set_icon: unsafe extern "system" fn(*mut c_void, *const u8, i32) -> i32 =
					core::mem::transmute(method(link, 17));
				set_icon(link, i.as_ptr(), index as i32);
			}
			let mut file: *mut c_void = null_mut();
			let query: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32 =
				core::mem::transmute(method(link, 0));
			let hr = query(link, &IID_IPERSIST_FILE, &mut file);
			if hr < 0 || file.is_null() {
				return Err(hr as u32);
			}
			let save: unsafe extern "system" fn(*mut c_void, *const u16, i32) -> i32 = core::mem::transmute(method(file, 6));
			let name = wide(lnk);
			let hr = save(file, name.as_ptr(), 1);
			release(file);
			if hr < 0 { Err(hr as u32) } else { Ok(()) }
		})();
		release(link);
		CoUninitialize();
		result
	}
}

/// The path of a special folder such as the Programs folder of the Start menu.
pub fn special_folder(csidl: i32) -> Option<String> {
	let mut buf = [0u8; 300];
	// SAFETY: the shell fills the buffer (at least 260 bytes) and returns an id list to free.
	unsafe {
		let mut pidl: *mut c_void = null_mut();
		if SHGetSpecialFolderLocation(NULL, csidl, &mut pidl) != 0 || pidl.is_null() {
			return None;
		}
		let ok = SHGetPathFromIDListA(pidl, buf.as_mut_ptr()) != 0;
		CoTaskMemFree(pidl);
		ok.then(|| utf8(&buf).trim_end_matches('\\').into())
	}
}

/// A string value, or `None`.
pub fn registry_string(root: usize, sub: &str, name: &str) -> Option<String> {
	let (s, n) = (ansi(sub), ansi(name));
	let mut buf = [0u8; 300];
	// SAFETY: registry calls on NUL-ended names and a local buffer.
	unsafe {
		let mut key = 0usize;
		if RegOpenKeyExA(root, s.as_ptr(), 0, KEY_READ, &mut key) != 0 {
			return None;
		}
		let (mut kind, mut len) = (0u32, buf.len() as u32);
		let ok = RegQueryValueExA(key, n.as_ptr(), null_mut(), &mut kind, buf.as_mut_ptr(), &mut len) == 0 && kind == REG_SZ;
		RegCloseKey(key);
		ok.then(|| utf8(&buf[..(len as usize).min(buf.len())]))
	}
}

const UNINSTALL: &str = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\";

/// Today's date on this machine as `YYYYMMDD`.
pub fn local_date() -> String {
	let mut t = SystemTime::default();
	// SAFETY: fills the structure it is given.
	unsafe { GetLocalTime(&mut t) };
	// year * 10000 + month * 100 + day is the eight digits.
	(u32::from(t.year) * 10000 + u32::from(t.month) * 100 + u32::from(t.day)).to_string()
}

/// Writes the text value `name`, unless it is empty.
unsafe fn set_text(key: usize, name: &str, value: &str) {
	if !value.is_empty() {
		let (n, v) = (ansi(name), ansi(value));
		RegSetValueExA(key, n.as_ptr(), 0, REG_SZ, v.as_ptr(), v.len() as u32);
	}
}

/// Writes the number `name` as a `REG_DWORD`.
unsafe fn set_number(key: usize, name: &str, value: u32) {
	let n = ansi(name);
	RegSetValueExA(key, n.as_ptr(), 0, REG_DWORD, value.to_le_bytes().as_ptr(), 4);
}

/// Adds the product to Add/Remove Programs under `HKEY_LOCAL_MACHINE`, or under the current user when
/// the machine key is closed to this account. `extra` is what Windows 2000 and later show beside the name.
/// The key is deleted first, so nothing another setup of the product wrote there (a modern install's
/// `QuietUninstallString`) is left beside this entry.
pub fn register_uninstall(key: &str, values: &[(&str, &str)], extra: Option<&ArpExtra<'_>>) -> Result<(), i32> {
	let sub = ansi(&alloc::format!("{UNINSTALL}{key}"));
	let mut last = 0;
	for root in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
		// SAFETY: registry calls on NUL-ended names and values.
		unsafe {
			RegDeleteKeyA(root, sub.as_ptr());
			let mut k = 0usize;
			let mut disp = 0u32;
			let r = RegCreateKeyExA(root, sub.as_ptr(), 0, null(), 0, KEY_ALL_ACCESS, null(), &mut k, &mut disp);
			if r != 0 {
				last = r;
				continue;
			}
			for (name, value) in values {
				set_text(k, name, value);
			}
			if let Some(e) = extra {
				set_text(k, "DisplayIcon", e.icon);
				set_text(k, "InstallDate", e.date);
				set_text(k, "URLInfoAbout", e.homepage);
				set_text(k, "HelpLink", e.support);
				set_text(k, "Readme", e.readme);
				set_number(k, "EstimatedSize", e.size_kib);
				set_number(k, "NoModify", 1);
				set_number(k, "NoRepair", 1);
			}
			RegCloseKey(k);
			return Ok(());
		}
	}
	Err(last)
}

/// Removes the entry from both places it may have been written, leaving one that another setup of the
/// product has written since (its `UninstallString` names another program than `UNINST.EXE`).
pub fn unregister_uninstall(key: &str) {
	let path = alloc::format!("{UNINSTALL}{key}");
	let sub = ansi(&path);
	for root in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
		if registry_string(root, &path, "UninstallString").is_some_and(|c| !li_retro::platform::is_retro_uninstall(&c)) {
			continue;
		}
		// SAFETY: a registry call on a NUL-ended name.
		unsafe { RegDeleteKeyA(root, sub.as_ptr()) };
	}
}

/// The places a file type is written, in the order tried: the merged classes root, which a
/// machine-wide install can write, then the current user's own classes (Windows 2000 and later),
/// which an account without that right can.
const CLASS_ROOTS: [(usize, &str); 2] = [(HKEY_CLASSES_ROOT, ""), (HKEY_CURRENT_USER, "Software\\Classes\\")];

/// Sets the default value of `sub` below `root`, making the key.
fn set_default(root: usize, sub: &str, value: &str) -> Result<(), i32> {
	let (s, v) = (ansi(sub), ansi(value));
	// SAFETY: registry calls on NUL-ended names and values.
	unsafe {
		let mut k = 0usize;
		let mut disp = 0u32;
		let r = RegCreateKeyExA(root, s.as_ptr(), 0, null(), 0, KEY_ALL_ACCESS, null(), &mut k, &mut disp);
		if r != 0 {
			return Err(r);
		}
		let r = RegSetValueExA(k, b"\0".as_ptr(), 0, REG_SZ, v.as_ptr(), v.len() as u32);
		RegCloseKey(k);
		if r == 0 { Ok(()) } else { Err(r) }
	}
}

/// Whether the key `sub` exists below `root`.
fn key_exists(root: usize, sub: &str) -> bool {
	let s = ansi(sub);
	// SAFETY: a registry open on a NUL-ended name.
	unsafe {
		let mut k = 0usize;
		let found = RegOpenKeyExA(root, s.as_ptr(), 0, KEY_READ, &mut k) == 0;
		if found {
			RegCloseKey(k);
		}
		found
	}
}

/// Tells Explorer that associations changed, so icons and verbs are read again.
fn notify_associations() {
	// SAFETY: the event takes no items.
	unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, null(), null()) };
}

/// Makes `exe` the owner of `.ext`: the type `prog_id` with its name, its icon (the program's first)
/// and its `open` command, then the extension pointing at it. Returns what the extension named
/// before: `None` when it had no key, `Some("")` when it had a key and no default. `Content Type`
/// and the old type's own keys are left as they were.
pub fn register_file_type(ext: &str, prog_id: &str, name: &str, exe: &str) -> Result<Option<String>, i32> {
	let dot = alloc::format!(".{ext}");
	let previous = if key_exists(HKEY_CLASSES_ROOT, &dot) {
		Some(registry_string(HKEY_CLASSES_ROOT, &dot, "").unwrap_or_default())
	} else {
		None
	};
	let command = alloc::format!("\"{exe}\" \"%1\"");
	let icon = alloc::format!("{exe},0");
	let mut last = 0;
	for (root, prefix) in CLASS_ROOTS {
		let at = |rest: &str| alloc::format!("{prefix}{rest}");
		let done = set_default(root, &at(prog_id), name)
			.and_then(|_| set_default(root, &at(&alloc::format!("{prog_id}\\DefaultIcon")), &icon))
			.and_then(|_| set_default(root, &at(&alloc::format!("{prog_id}\\shell\\open\\command")), &command))
			.and_then(|_| set_default(root, &at(&dot), prog_id));
		match done {
			Ok(()) => {
				notify_associations();
				return Ok(previous);
			}
			Err(e) => last = e,
		}
	}
	Err(last)
}

/// Takes the file type back: `previous` becomes the extension's owner again only while it still
/// names `prog_id`, and with no previous the extension's key goes. The type's own keys go either
/// way, deepest first because Windows NT's `RegDeleteKey` does not remove a key that has subkeys.
pub fn unregister_file_type(ext: &str, prog_id: &str, previous: Option<&str>) {
	let dot = alloc::format!(".{ext}");
	let ours = registry_string(HKEY_CLASSES_ROOT, &dot, "").is_some_and(|c| c.eq_ignore_ascii_case(prog_id));
	if ours && let Some(p) = previous {
		// The first place that takes it: a second write would leave a stray copy of the key.
		for (root, prefix) in CLASS_ROOTS {
			if set_default(root, &alloc::format!("{prefix}{dot}"), p).is_ok() {
				break;
			}
		}
	}
	for (root, prefix) in CLASS_ROOTS {
		let at = |rest: &str| ansi(&alloc::format!("{prefix}{rest}"));
		if ours && previous.is_none() {
			// SAFETY: a registry call on a NUL-ended name.
			unsafe { RegDeleteKeyA(root, at(&dot).as_ptr()) };
		}
		for rest in ["\\shell\\open\\command", "\\shell\\open", "\\shell", "\\DefaultIcon", ""] {
			// SAFETY: a registry call on a NUL-ended name.
			unsafe { RegDeleteKeyA(root, at(&alloc::format!("{prog_id}{rest}")).as_ptr()) };
		}
	}
	notify_associations();
}

/// The folder picker (`SHBrowseForFolder`): the chosen path, or `None` when cancelled.
pub fn browse_folder(owner: Handle, title: &str) -> Option<String> {
	let t = ansi(title);
	let mut name = [0u8; 300];
	let mut path = [0u8; 300];
	let mut info = BrowseInfoA {
		owner,
		root: null(),
		display_name: name.as_mut_ptr(),
		title: t.as_ptr(),
		flags: BIF_RETURNONLYFSDIRS,
		callback: null(),
		lparam: 0,
		image: 0,
	};
	// SAFETY: the shell fills the buffers (at least 260 bytes) and returns an id list to free.
	unsafe {
		let pidl = SHBrowseForFolderA(&mut info);
		if pidl.is_null() {
			return None;
		}
		let ok = SHGetPathFromIDListA(pidl, path.as_mut_ptr()) != 0;
		CoTaskMemFree(pidl);
		ok.then(|| utf8(&path))
	}
}
