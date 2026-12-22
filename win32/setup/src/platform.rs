// The Windows machine: files, drives, the registry, the Start menu and the window, behind li-retro's `Platform`.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use core::ptr::{null, null_mut};

use li_retro::gui::Gui;
use li_retro::platform::{ArpExtra, Key, ProgramExit, Shell};
use li_retro::ui::Cells;
use li_retro::{Error, Platform};

use crate::gui::Wizard;
use crate::shell;
use crate::sys::*;
use crate::text::{ansi, utf8};

pub struct Win32 {
	/// `SETUP.LPK`, open for reading.
	data: Handle,
	data_len: u32,
	/// Where the pack starts in the file, for a pack carried inside the program itself.
	data_base: u32,
	/// Where the compiled project is kept for an uninstall run from the install folder.
	pub kept: Option<String>,
	pub wizard: Wizard,
	/// The files opened for writing, by the handle the runtime was given.
	files: Vec<Handle>,
	disk_free_ex: Option<DiskFreeEx>,
}

type DiskFreeEx = unsafe extern "system" fn(*const u8, *mut u64, *mut u64, *mut u64) -> i32;

fn io(what: &str, path: &str) -> Error {
	// SAFETY: reads the thread's last error.
	let code = unsafe { GetLastError() };
	Error::Io(format!("{what} {path} (Windows error {code})"))
}

/// The folder the program runs from, with a trailing backslash.
pub fn exe_dir() -> String {
	let mut buf = [0u8; 300];
	// SAFETY: the buffer is as long as the length passed.
	let n = unsafe { GetModuleFileNameA(NULL, buf.as_mut_ptr(), buf.len() as u32) } as usize;
	let path = utf8(&buf[..n]);
	match path.rfind('\\') {
		Some(i) => path[..=i].to_string(),
		None => String::new(),
	}
}

/// The path of the program itself.
pub fn exe_path() -> String {
	let mut buf = [0u8; 300];
	// SAFETY: the buffer is as long as the length passed.
	let n = unsafe { GetModuleFileNameA(NULL, buf.as_mut_ptr(), buf.len() as u32) } as usize;
	utf8(&buf[..n])
}

/// A folder Windows names (`GetWindowsDirectoryA` or `GetSystemDirectoryA`), without a trailing backslash.
fn known_dir(get: unsafe extern "system" fn(*mut u8, u32) -> u32) -> Option<String> {
	let mut buf = [0u8; 300];
	// SAFETY: the buffer is as long as the length passed.
	let n = unsafe { get(buf.as_mut_ptr(), buf.len() as u32) } as usize;
	if n == 0 || n >= buf.len() {
		return None;
	}
	Some(utf8(&buf[..n]).trim_end_matches('\\').to_string())
}

fn read_whole(path: &str) -> Result<Vec<u8>, Error> {
	let p = ansi(path);
	// SAFETY: plain file calls on a path and buffers owned here.
	unsafe {
		let h = CreateFileA(
			p.as_ptr(),
			GENERIC_READ,
			FILE_SHARE_READ,
			null(),
			OPEN_EXISTING,
			FILE_ATTRIBUTE_NORMAL,
			NULL,
		);
		if h == INVALID_HANDLE_VALUE {
			return Err(io("cannot open", path));
		}
		let len = GetFileSize(h, null_mut());
		let mut out = vec![0u8; len as usize];
		let mut done = 0usize;
		while done < out.len() {
			let mut n = 0u32;
			let want = (out.len() - done).min(1 << 20) as u32;
			if ReadFile(h, out.as_mut_ptr().add(done), want, &mut n, null_mut()) == 0 || n == 0 {
				CloseHandle(h);
				return Err(io("cannot read", path));
			}
			done += n as usize;
		}
		CloseHandle(h);
		Ok(out)
	}
}

/// Copies `from` over `to` and leaves the copy writable. `CopyFile` carries the source's attributes, and a setup run from a CD
/// (or a read-only ISO, as on a ReactOS or Windows test machine) is read-only, so its copy would be too, and the next `CopyFile`
/// over that copy fails with error 5. A read-only file already at `to`, from an earlier install, is made writable first. On failure
/// the thread's last error is `CopyFile`'s.
pub fn copy_writable(from: &str, to: &str) -> bool {
	let (a, b) = (ansi(from), ansi(to));
	// SAFETY: attribute and copy calls on NUL-ended paths.
	unsafe {
		clear_read_only(&b);
		if CopyFileA(a.as_ptr(), b.as_ptr(), 0) == 0 {
			return false;
		}
		clear_read_only(&b);
	}
	true
}

/// Takes the read-only attribute off the file at `path` (NUL-ended), keeping its other attributes; a file that is not there is left alone.
fn clear_read_only(path: &[u8]) {
	// SAFETY: attribute calls on a NUL-ended path.
	unsafe {
		let a = GetFileAttributesA(path.as_ptr());
		if a != INVALID_FILE_ATTRIBUTES && a & FILE_ATTRIBUTE_READONLY != 0 {
			let rest = a & !FILE_ATTRIBUTE_READONLY;
			SetFileAttributesA(path.as_ptr(), if rest == 0 { FILE_ATTRIBUTE_NORMAL } else { rest });
		}
	}
}

/// Cuts the file at `path` to its first `len` bytes.
fn cut_to(path: &str, len: u64) -> Result<(), ()> {
	let p = ansi(path);
	// SAFETY: opens the file, moves its end and sets it there.
	unsafe {
		SetFileAttributesA(p.as_ptr(), FILE_ATTRIBUTE_NORMAL);
		let h = CreateFileA(
			p.as_ptr(),
			GENERIC_WRITE,
			0,
			null(),
			OPEN_EXISTING,
			FILE_ATTRIBUTE_NORMAL,
			NULL,
		);
		if h == INVALID_HANDLE_VALUE {
			return Err(());
		}
		let mut high = (len >> 32) as i32;
		let moved =
			SetFilePointer(h, len as u32 as i32, &mut high, FILE_BEGIN) != INVALID_SET_FILE_POINTER || GetLastError() == 0;
		let ok = moved && SetEndOfFile(h) != 0;
		CloseHandle(h);
		if ok { Ok(()) } else { Err(()) }
	}
}

impl Win32 {
	/// The install folder, when this is the temporary copy that does an uninstall (`kept` is the
	/// `UNINST.DAT` beside the first `UNINST.EXE`).
	fn kept_folder(&self) -> Option<&str> {
		let kept = self.kept.as_deref()?;
		Some(
			kept.get(..kept.len().checked_sub("UNINST.DAT".len())?)?
				.trim_end_matches('\\'),
		)
	}

	/// Whether `path` is the first `UNINST.EXE`, which is still running while the copy works and so
	/// cannot be deleted by it. The program that started the copy removes it, and the folder, after
	/// it has ended (`/CLEAN` in `main`).
	fn left_to_the_uninstaller(&self, path: &str) -> bool {
		self.kept_folder().is_some_and(|d| {
			path.len() == d.len() + "\\UNINST.EXE".len()
				&& path.get(..d.len()).is_some_and(|head| head.eq_ignore_ascii_case(d))
				&& path[d.len()..].eq_ignore_ascii_case("\\UNINST.EXE")
		})
	}

	/// Opens `SETUP.LPK` beside the program, or the file named by `pack`.
	pub fn open(pack: Option<&str>, wizard: Wizard) -> Win32 {
		let path = match pack {
			Some(p) => p.to_string(),
			None => format!("{}SETUP.LPK", exe_dir()),
		};
		let p = ansi(&path);
		// SAFETY: a file open on a NUL-ended path; the handle is kept until the process ends.
		let (data, data_len) = unsafe {
			let h = CreateFileA(
				p.as_ptr(),
				GENERIC_READ,
				FILE_SHARE_READ,
				null(),
				OPEN_EXISTING,
				FILE_ATTRIBUTE_NORMAL,
				NULL,
			);
			if h == INVALID_HANDLE_VALUE {
				(NULL, 0)
			} else {
				(h, GetFileSize(h, null_mut()))
			}
		};
		// GetDiskFreeSpaceEx is not in the first Windows 95, so it is looked up.
		// SAFETY: a symbol looked up by name in kernel32, called with the signature it has.
		let disk_free_ex = unsafe {
			let k = GetModuleHandleA(b"kernel32.dll\0".as_ptr());
			let f = GetProcAddress(k, b"GetDiskFreeSpaceExA\0".as_ptr());
			if f.is_null() {
				None
			} else {
				Some(core::mem::transmute::<*const core::ffi::c_void, DiskFreeEx>(f))
			}
		};
		Win32 {
			data,
			data_len,
			data_base: 0,
			kept: None,
			wizard,
			files: Vec::new(),
			disk_free_ex,
		}
	}

	/// Opens the pack that lies at `base` for `len` bytes inside `path`, as in a one-file setup.
	pub fn open_range(path: &str, base: u32, len: u32, wizard: Wizard) -> Win32 {
		let mut w = Win32::open(Some(path), wizard);
		w.data_base = base;
		w.data_len = len;
		w
	}

	/// Whether the compiled project is kept beside the program, which is what the installed uninstaller finds.
	pub fn uninstall_project_exists(&mut self) -> bool {
		let p = ansi(&format!("{}UNINST.DAT", exe_dir()));
		// SAFETY: an attribute query on a NUL-ended path.
		unsafe { GetFileAttributesA(p.as_ptr()) != INVALID_FILE_ATTRIBUTES }
	}
}

impl Platform for Win32 {
	fn present(&mut self, _cells: &Cells) {}

	fn cursor(&mut self, _at: Option<(u8, u8)>) {}

	fn poll_key(&mut self) -> Option<Key> {
		None
	}

	fn cancel_requested(&mut self) -> bool {
		false
	}

	fn wait_key(&mut self, ms: u32) -> Option<Key> {
		// SAFETY: sleeps the thread.
		unsafe { Sleep(ms.min(50)) };
		None
	}

	fn millis(&mut self) -> u32 {
		// SAFETY: reads the tick count.
		unsafe { GetTickCount() }
	}

	fn getenv(&self, name: &str) -> Option<String> {
		let n = ansi(name);
		let mut buf = [0u8; 512];
		// SAFETY: the buffer is as long as the length passed.
		let len = unsafe { GetEnvironmentVariableA(n.as_ptr(), buf.as_mut_ptr(), buf.len() as u32) } as usize;
		(len > 0 && len < buf.len()).then(|| utf8(&buf[..len]))
	}

	fn free_space(&mut self, path: &str) -> Option<u64> {
		let b = path.as_bytes();
		if b.len() < 2 || b[1] != b':' || !b[0].is_ascii_alphabetic() {
			return None;
		}
		let root = [b[0], b':', b'\\', 0];
		// SAFETY: out-parameters are locals; the function pointer has the signature of GetDiskFreeSpaceExA.
		unsafe {
			let old = SetErrorMode(SEM_FAILCRITICALERRORS);
			let mut r = None;
			if let Some(f) = self.disk_free_ex {
				let (mut free, mut total, mut total_free) = (0u64, 0u64, 0u64);
				if f(root.as_ptr(), &mut free, &mut total, &mut total_free) != 0 {
					r = Some(free);
				}
			} else {
				let (mut spc, mut bps, mut free, mut total) = (0u32, 0u32, 0u32, 0u32);
				if GetDiskFreeSpaceA(root.as_ptr(), &mut spc, &mut bps, &mut free, &mut total) != 0 {
					r = Some(u64::from(spc) * u64::from(bps) * u64::from(free));
				}
			}
			SetErrorMode(old);
			r
		}
	}

	fn mkdir(&mut self, path: &str) -> Result<bool, Error> {
		let p = ansi(path);
		// SAFETY: a directory call on a NUL-ended path.
		unsafe {
			if CreateDirectoryA(p.as_ptr(), null()) != 0 {
				return Ok(true);
			}
			if GetLastError() == ERROR_ALREADY_EXISTS {
				return Ok(false);
			}
		}
		Err(io("cannot create the folder", path))
	}

	fn is_dir(&mut self, path: &str) -> bool {
		let p = ansi(path);
		// SAFETY: an attribute query on a NUL-ended path.
		let a = unsafe { GetFileAttributesA(p.as_ptr()) };
		a != INVALID_FILE_ATTRIBUTES && a & FILE_ATTRIBUTE_DIRECTORY != 0
	}

	fn exists(&mut self, path: &str) -> bool {
		let p = ansi(path);
		// SAFETY: an attribute query on a NUL-ended path.
		let a = unsafe { GetFileAttributesA(p.as_ptr()) };
		a != INVALID_FILE_ATTRIBUTES && a & FILE_ATTRIBUTE_DIRECTORY == 0
	}

	fn create(&mut self, path: &str) -> Result<u32, Error> {
		let p = ansi(path);
		// SAFETY: a file create on a NUL-ended path.
		let h = unsafe {
			CreateFileA(
				p.as_ptr(),
				GENERIC_WRITE,
				0,
				null(),
				CREATE_ALWAYS,
				FILE_ATTRIBUTE_NORMAL,
				NULL,
			)
		};
		if h == INVALID_HANDLE_VALUE {
			return Err(io("cannot create", path));
		}
		// Handles are small integers to the runtime: an index into the open files.
		let slot = match self.files.iter().position(|f| f.is_null()) {
			Some(i) => {
				self.files[i] = h;
				i
			}
			None => {
				self.files.push(h);
				self.files.len() - 1
			}
		};
		Ok(slot as u32)
	}

	fn write(&mut self, handle: u32, data: &[u8]) -> Result<(), Error> {
		let h = *self
			.files
			.get(handle as usize)
			.ok_or_else(|| Error::Io("bad file handle".to_string()))?;
		let mut left = data;
		while !left.is_empty() {
			let mut n = 0u32;
			let chunk = left.len().min(1 << 20);
			// SAFETY: the buffer holds at least `chunk` bytes.
			let ok = unsafe { WriteFile(h, left.as_ptr(), chunk as u32, &mut n, null_mut()) };
			if ok == 0 || n == 0 {
				return Err(io("cannot write", "the file (is the disk full?)"));
			}
			left = &left[n as usize..];
		}
		Ok(())
	}

	fn close(&mut self, handle: u32) -> Result<(), Error> {
		let slot = self
			.files
			.get_mut(handle as usize)
			.ok_or_else(|| Error::Io("bad file handle".to_string()))?;
		let h = core::mem::replace(slot, NULL);
		// SAFETY: closes a handle this runtime opened.
		unsafe { CloseHandle(h) };
		Ok(())
	}

	fn read_file(&mut self, path: &str) -> Result<Vec<u8>, Error> {
		read_whole(path)
	}

	fn remove_file(&mut self, path: &str) -> Result<(), Error> {
		if self.left_to_the_uninstaller(path) {
			return Ok(());
		}
		let p = ansi(path);
		// SAFETY: file calls on a NUL-ended path. A program that has only just exited can still hold its
		// own file for a moment, so a sharing violation is retried.
		unsafe {
			SetFileAttributesA(p.as_ptr(), FILE_ATTRIBUTE_NORMAL);
			for _ in 0..40 {
				if DeleteFileA(p.as_ptr()) != 0 {
					return Ok(());
				}
				match GetLastError() {
					ERROR_SHARING_VIOLATION | ERROR_ACCESS_DENIED => Sleep(100),
					_ => break,
				}
			}
		}
		Err(io("cannot remove", path))
	}

	fn remove_dir(&mut self, path: &str) -> Result<(), Error> {
		if self
			.kept_folder()
			.is_some_and(|d| d.eq_ignore_ascii_case(path.trim_end_matches('\\')))
		{
			return Ok(());
		}
		let p = ansi(path);
		// SAFETY: a directory call on a NUL-ended path.
		if unsafe { RemoveDirectoryA(p.as_ptr()) } != 0 {
			Ok(())
		} else {
			Err(io("cannot remove the folder", path))
		}
	}

	fn data_len(&mut self) -> u32 {
		self.data_len
	}

	fn data_read(&mut self, offset: u32, buf: &mut [u8]) -> Result<usize, Error> {
		if self.data.is_null() {
			return Err(Error::Io("SETUP.LPK was not found beside SETUP.EXE".to_string()));
		}
		let mut n = 0u32;
		// SAFETY: a read into the caller's buffer from the pack's handle.
		unsafe {
			if SetFilePointer(self.data, offset.wrapping_add(self.data_base) as i32, null_mut(), FILE_BEGIN)
				== INVALID_SET_FILE_POINTER
			{
				return Err(Error::Io("cannot seek in SETUP.LPK".to_string()));
			}
			if ReadFile(self.data, buf.as_mut_ptr(), buf.len() as u32, &mut n, null_mut()) == 0 {
				return Err(Error::Io("cannot read SETUP.LPK".to_string()));
			}
		}
		Ok(n as usize)
	}

	fn port_in(&mut self, _port: u16) -> u8 {
		0xff
	}

	fn port_out(&mut self, _port: u16, _value: u8) {}

	fn report(&mut self, text: &str) {
		if !self.wizard.dump.is_null() {
			self.wizard.log(&format!("report: {}\n", text.trim_end()));
			return;
		}
		let t = ansi(text.trim_end());
		// SAFETY: a message box with NUL-ended text.
		unsafe { MessageBoxA(NULL, t.as_ptr(), b"Setup\0".as_ptr(), MB_OK | MB_ICONINFORMATION) };
	}

	fn notice(&mut self, text: &str) {
		self.wizard.log(&format!("notice: {text}\n"));
	}

	fn gui(&mut self) -> Option<&mut dyn Gui> {
		Some(&mut self.wizard)
	}

	fn shell(&mut self) -> Option<&mut dyn Shell> {
		Some(self)
	}
}

impl Shell for Win32 {
	fn start_menu_programs(&mut self) -> Option<String> {
		shell::special_folder(CSIDL_PROGRAMS)
	}

	fn program_files(&mut self) -> Option<String> {
		shell::registry_string(
			HKEY_LOCAL_MACHINE,
			"SOFTWARE\\Microsoft\\Windows\\CurrentVersion",
			"ProgramFilesDir",
		)
	}

	fn windows_dir(&mut self) -> Option<String> {
		known_dir(GetWindowsDirectoryA)
	}

	fn system_dir(&mut self) -> Option<String> {
		known_dir(GetSystemDirectoryA)
	}

	fn copy_file(&mut self, from: &str, to: &str) -> Result<(), Error> {
		if !copy_writable(from, to) {
			// SAFETY: reads the thread's last error.
			let code = unsafe { GetLastError() };
			return Err(Error::Io(format!("cannot copy {from} to {to} (Windows error {code})")));
		}
		Ok(())
	}

	fn make_shortcut(&mut self, lnk: &str, target: &str, work_dir: &str, description: &str) -> Result<(), Error> {
		self.make_shortcut_args(lnk, target, "", work_dir, description, None)
	}

	fn startup_folder(&mut self) -> Option<String> {
		shell::special_folder(CSIDL_STARTUP)
	}

	fn make_shortcut_args(
		&mut self,
		lnk: &str,
		target: &str,
		args: &str,
		work_dir: &str,
		description: &str,
		icon: Option<(&str, u32)>,
	) -> Result<(), Error> {
		shell::make_shortcut(lnk, target, args, work_dir, description, icon)
			.map_err(|c| Error::Io(format!("cannot write the shortcut {lnk} (COM error {c:08X})")))
	}

	fn install_date(&mut self) -> String {
		shell::local_date()
	}

	fn run_program(&mut self, program: &str, args: &str, wait_ms: u32) -> Result<ProgramExit, Error> {
		let mut cmd = ansi(&if args.is_empty() {
			format!("\"{program}\"")
		} else {
			format!("\"{program}\" {args}")
		});
		let dir = ansi(program.rsplit_once('\\').map_or("", |(d, _)| d));
		// SAFETY: process calls on NUL-ended strings and local structures; both handles are closed.
		unsafe {
			let si = core::mem::zeroed::<StartupInfoA>();
			let si = StartupInfoA {
				cb: core::mem::size_of::<StartupInfoA>() as u32,
				..si
			};
			let mut pi = core::mem::zeroed::<ProcessInformation>();
			// No application name, so Windows finds the program from the command line (a batch file
			// is run by the command interpreter, as a person typing it would).
			let started = CreateProcessA(
				null(),
				cmd.as_mut_ptr(),
				null(),
				null(),
				0,
				0,
				null(),
				if dir.len() > 1 { dir.as_ptr() } else { null() },
				&si,
				&mut pi,
			) != 0;
			if !started {
				let code = GetLastError();
				return Err(Error::Io(format!("cannot start {program} (Windows error {code})")));
			}
			CloseHandle(pi.thread);
			if wait_ms == 0 {
				CloseHandle(pi.process);
				return Ok(ProgramExit::Started);
			}
			let waited = WaitForSingleObject(pi.process, wait_ms);
			let mut code = 0u32;
			let got = waited != WAIT_TIMEOUT && GetExitCodeProcess(pi.process, &mut code) != 0;
			CloseHandle(pi.process);
			Ok(if waited == WAIT_TIMEOUT {
				ProgramExit::TimedOut
			} else if got {
				ProgramExit::Exited(code)
			} else {
				return Err(Error::Io(format!("cannot read how {program} ended")));
			})
		}
	}

	fn delete_at_restart(&mut self, path: &str) -> bool {
		let p = ansi(path);
		// SAFETY: file calls on NUL-ended paths and local buffers.
		unsafe {
			// Windows NT, 2000, XP and later (and ReactOS): the session manager's list.
			if MoveFileExA(p.as_ptr(), null(), MOVEFILE_DELAY_UNTIL_REBOOT) != 0 {
				return true;
			}
			// Windows 95, 98 and Me have the function and not the flag: WININIT.INI is read at the next start.
			if GetVersion() & 0x8000_0000 == 0 {
				return false;
			}
			let mut short = [0u8; 300];
			let n = GetShortPathNameA(p.as_ptr(), short.as_mut_ptr(), short.len() as u32) as usize;
			if n == 0 || n >= short.len() {
				return false;
			}
			let Some(windows) = known_dir(GetWindowsDirectoryA) else {
				return false;
			};
			let ini = format!("{windows}\\WININIT.INI");
			let old = read_whole(&ini)
				.map(|b| String::from_utf8_lossy(&b).into_owned())
				.unwrap_or_default();
			let text = li_retro::install::wininit_rename(&old, &utf8(&short[..n]));
			let Ok(h) = self.create(&ini) else {
				return false;
			};
			let written = self.write(h, text.as_bytes());
			let _ = self.close(h);
			written.is_ok()
		}
	}

	fn file_types(&self) -> bool {
		true
	}

	fn register_file_type(&mut self, ext: &str, prog_id: &str, name: &str, exe: &str) -> Result<Option<String>, Error> {
		shell::register_file_type(ext, prog_id, name, exe)
			.map_err(|c| Error::Io(format!("cannot register the .{ext} file type (registry error {c})")))
	}

	fn unregister_file_type(&mut self, ext: &str, prog_id: &str, _exe: &str, previous: Option<&str>) {
		shell::unregister_file_type(ext, prog_id, previous);
	}

	fn register_uninstall(&mut self, key: &str, values: &[(&str, &str)]) -> Result<(), Error> {
		shell::register_uninstall(key, values, None)
			.map_err(|c| Error::Io(format!("cannot write the uninstall entry (registry error {c})")))
	}

	fn register_uninstall_full(&mut self, key: &str, values: &[(&str, &str)], extra: &ArpExtra<'_>) -> Result<(), Error> {
		shell::register_uninstall(key, values, Some(extra))
			.map_err(|c| Error::Io(format!("cannot write the uninstall entry (registry error {c})")))
	}

	fn unregister_uninstall(&mut self, key: &str) {
		shell::unregister_uninstall(key);
	}

	fn install_uninstaller(&mut self, dir: &str, project: &[u8]) -> Result<Vec<String>, Error> {
		if !copy_writable(&exe_path(), &format!("{dir}\\UNINST.EXE")) {
			return Err(io("cannot copy the uninstaller to", dir));
		}
		// A one-file setup keeps only its stub: the packs after it are not the uninstaller's.
		if let Some(len) = crate::chooser::stub_len() {
			cut_to(&format!("{dir}\\UNINST.EXE"), len).map_err(|()| io("cannot shorten the uninstaller in", dir))?;
		}
		let dat = format!("{dir}\\UNINST.DAT");
		let h = self.create(&dat)?;
		let w = self.write(h, project);
		let c = self.close(h);
		w?;
		c?;
		Ok(vec!["UNINST.EXE".to_string(), "UNINST.DAT".to_string()])
	}

	fn uninstall_project(&mut self) -> Option<Vec<u8>> {
		let path = self.kept.clone().unwrap_or_else(|| format!("{}UNINST.DAT", exe_dir()));
		read_whole(&path).ok()
	}
}
