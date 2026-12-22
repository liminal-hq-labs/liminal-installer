// The first stage: a setup that carries a modern program and a classic one runs the one this machine can.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A Windows `web`, `winui3` or `canvas` target's `setup.exe` is this program with up to two packs appended and a
//! `LISETUP2` trailer (`li_retro::chooser`, D232). Before anything else the program looks for that
//! trailer in its own file. With none it is the plain classic `SETUP.EXE` and nothing here changes what it
//! does. With one it decides, from the Windows version, the architecture, WebView2, high contrast (which
//! the canvas runner does not draw) and the switches
//! `/CLASSIC` and `/MODERN`, whether to unpack the modern program into a temporary folder, start it
//! with the same arguments, wait and return its exit code, or to run the classic flow from the pack
//! it already carries. A modern program that ends with exit code 4 (its window could not start) falls
//! back to classic too. When WebView2 is the only thing missing, the target's `webview2` setting (a byte of the
//! trailer) says what happens: the classic setup (`fallback`), Microsoft's Evergreen bootstrapper, fetched with the
//! system's `curl.exe` and run silently while a small window says so (`bootstrap`), or a message and a failing exit
//! (`require`). Only Windows 10 1809 and later, 64-bit, get that far; anything older chooses as it always did.
//!
//! Elevation (D233): the stub's manifest follows the modern target's scope, so a per-user setup never
//! asks for it. The classic flow and the uninstaller it leaves write to Program Files, so on Windows
//! Vista and later, when the process is not elevated, they start themselves again with the `runas` verb
//! and wait (`/ELEVATED` marks the second run). Windows 95 to XP have no such prompt and need nothing.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use core::ffi::c_void;
use core::ptr::{null, null_mut};

use li_lpk::{Reader, SinkError, Source, SourceError};
use li_retro::app::words_of;
use li_retro::chooser::{
	After, Choice, EXIT_NO_WINDOW, Machine, RUN, Switch, TRAILER_LEN, Trailer, Why, after_bootstrap, after_modern, decide,
};

use crate::look;
use crate::platform::exe_path;
use crate::shell;
use crate::sys::*;
use crate::text::{ansi, utf8};

/// What `main` does next.
pub enum Front {
	/// Carry on as the plain `SETUP.EXE`, with these arguments (the first stage's own switches taken out).
	Plain(String),
	/// The work is done; this is the exit code.
	Done(i32),
	/// Run the classic flow from the pack at `base` in this file, with these arguments.
	Classic { base: u32, len: u32, args: String },
}

const ERROR_CANCELLED: i32 = 1223;
/// Microsoft's Evergreen bootstrapper, as `prereq.webview2 downloadBootstrapper` fetches it. The environment variable
/// `LISETUP_WEBVIEW2_URL` replaces it (any URL `curl` reads, such as a `file:///` one), so tests need no network.
const BOOTSTRAPPER_URL: &str = "https://go.microsoft.com/fwlink/p/?LinkId=2124703";
const WAIT_MS: u32 = 50;
const CLIENT_HKLM: &str = "SOFTWARE\\WOW6432Node\\Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
const CLIENT_HKCU: &str = "SOFTWARE\\Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";

fn quote(w: &str) -> String {
	if w.is_empty() || w.contains(' ') {
		format!("\"{w}\"")
	} else {
		w.to_string()
	}
}

/// A file read at `base` for `len` bytes, as an `li_lpk` volume.
struct Range {
	file: Handle,
	base: u64,
	len: u64,
}

impl Source for Range {
	fn open_volume(&mut self, volume: u16) -> Result<(), SourceError> {
		if volume == 1 { Ok(()) } else { Err(SourceError::NoVolume) }
	}

	fn read_at(&mut self, offset: u32, buf: &mut [u8]) -> Result<(), SourceError> {
		if u64::from(offset) + buf.len() as u64 > self.len {
			return Err(SourceError::Eof);
		}
		read_exact_at(self.file, self.base + u64::from(offset), buf).map_err(|_| SourceError::Io)
	}
}

/// Reads `buf.len()` bytes at a position that may be past 4 GB.
fn read_exact_at(file: Handle, at: u64, buf: &mut [u8]) -> Result<(), ()> {
	// SAFETY: a seek and a read on a file this program opened, into the caller's buffer.
	unsafe {
		let mut high = (at >> 32) as i32;
		if SetFilePointer(file, at as u32 as i32, &mut high, FILE_BEGIN) == INVALID_SET_FILE_POINTER && GetLastError() != 0 {
			return Err(());
		}
		let mut done = 0usize;
		while done < buf.len() {
			let mut n = 0u32;
			if ReadFile(
				file,
				buf.as_mut_ptr().add(done),
				(buf.len() - done) as u32,
				&mut n,
				null_mut(),
			) == 0 || n == 0
			{
				return Err(());
			}
			done += n as usize;
		}
	}
	Ok(())
}

fn open_read(path: &str) -> Option<(Handle, u64)> {
	let p = ansi(path);
	// SAFETY: a file open on a NUL-ended path, then its size.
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
			return None;
		}
		let mut high = 0u32;
		let low = GetFileSize(h, &mut high);
		Some((h, (u64::from(high) << 32) | u64::from(low)))
	}
}

/// The trailer at the end of the program's own file, and the file open for reading.
fn own_trailer() -> Option<(Handle, Trailer)> {
	let (file, len) = open_read(&exe_path())?;
	let found = (|| {
		let at = len.checked_sub(TRAILER_LEN as u64)?;
		let mut tail = [0u8; TRAILER_LEN];
		read_exact_at(file, at, &mut tail).ok()?;
		Trailer::parse(&tail, len)
	})();
	match found {
		Some(t) => Some((file, t)),
		None => {
			// SAFETY: closes the handle opened above.
			unsafe { CloseHandle(file) };
			None
		}
	}
}

/// A function in a system DLL, or `None`.
fn find(dll: &[u8], name: &[u8]) -> Option<*const c_void> {
	// SAFETY: both names are NUL-ended; the module is loaded if it is not already.
	unsafe {
		let module = LoadLibraryA(dll.as_ptr());
		if module.is_null() {
			return None;
		}
		let p = GetProcAddress(module, name.as_ptr());
		(!p.is_null()).then_some(p)
	}
}

/// What this machine is. `RtlGetVersion` and `GetNativeSystemInfo` are looked up, never imported: Windows 95
/// has neither, and a Windows NT 4 has only the first.
fn machine() -> Machine {
	// SAFETY: plain query of the version word.
	let nt = unsafe { GetVersion() } & 0x8000_0000 == 0;
	let mut build = 0u32;
	if nt && let Some(p) = find(b"ntdll.dll\0", b"RtlGetVersion\0") {
		// SAFETY: `RtlGetVersion` fills an `OSVERSIONINFOW`; its size is the first DWORD and the build number the fourth.
		unsafe {
			let f: unsafe extern "system" fn(*mut u8) -> i32 = core::mem::transmute(p);
			let mut info = [0u8; 276];
			info[..4].copy_from_slice(&276u32.to_le_bytes());
			if f(info.as_mut_ptr()) == 0 {
				build = u32::from_le_bytes([info[12], info[13], info[14], info[15]]);
			}
		}
	}
	let mut x64 = false;
	if nt && let Some(p) = find(b"kernel32.dll\0", b"GetNativeSystemInfo\0") {
		// SAFETY: `GetNativeSystemInfo` fills a `SYSTEM_INFO`, whose first word is the processor architecture
		// (9 is x64, 12 is ARM64, which runs x64 programs in emulation).
		unsafe {
			let f: unsafe extern "system" fn(*mut u8) = core::mem::transmute(p);
			let mut info = [0u8; 64];
			f(info.as_mut_ptr());
			x64 = matches!(u16::from_le_bytes([info[0], info[1]]), 9 | 12);
		}
	}
	Machine {
		nt,
		build,
		x64,
		webview2: webview2_present(),
		high_contrast: high_contrast_on(),
	}
}

/// Whether Windows' high contrast is on. Windows 95 has the query; where it fails, the answer is no.
fn high_contrast_on() -> bool {
	const SPI_GETHIGHCONTRAST: u32 = 0x42;
	const HCF_HIGHCONTRASTON: u32 = 1;
	/// `HIGHCONTRASTA` for a 32-bit program.
	#[repr(C)]
	struct HighContrast {
		size: u32,
		flags: u32,
		scheme: *mut u8,
	}
	let size = core::mem::size_of::<HighContrast>() as u32;
	let mut info = HighContrast {
		size,
		flags: 0,
		scheme: null_mut(),
	};
	// SAFETY: the query fills the structure whose size is passed.
	let ok = unsafe { SystemParametersInfoA(SPI_GETHIGHCONTRAST, size, (&raw mut info).cast(), 0) };
	ok != 0 && info.flags & HCF_HIGHCONTRASTON != 0
}

/// SPEC §15's rule: `pv` of the Evergreen client key, in `HKLM\SOFTWARE\WOW6432Node` and then `HKCU`, is a version
/// other than empty or `0.0.0.0`.
fn webview2_present() -> bool {
	[(HKEY_LOCAL_MACHINE, CLIENT_HKLM), (HKEY_CURRENT_USER, CLIENT_HKCU)]
		.iter()
		.any(|(root, sub)| shell::registry_string(*root, sub, "pv").is_some_and(|v| !v.is_empty() && v != "0.0.0.0"))
}

/// Whether this process has an elevated token. Anywhere that cannot say, the answer is yes: asking again would
/// not help.
fn is_elevated() -> bool {
	if !look::vista_plus() {
		return true;
	}
	let (Some(current), Some(open), Some(info)) = (
		find(b"kernel32.dll\0", b"GetCurrentProcess\0"),
		find(b"advapi32.dll\0", b"OpenProcessToken\0"),
		find(b"advapi32.dll\0", b"GetTokenInformation\0"),
	) else {
		return true;
	};
	// SAFETY: the three functions have these signatures; `TokenElevation` (20) writes a DWORD.
	unsafe {
		let current: unsafe extern "system" fn() -> Handle = core::mem::transmute(current);
		let open: unsafe extern "system" fn(Handle, u32, *mut Handle) -> i32 = core::mem::transmute(open);
		let info: unsafe extern "system" fn(Handle, u32, *mut u32, u32, *mut u32) -> i32 = core::mem::transmute(info);
		let mut token = NULL;
		if open(current(), 8, &mut token) == 0 {
			return true;
		}
		let (mut elevated, mut got) = (1u32, 0u32);
		let ok = info(token, 20, &mut elevated, 4, &mut got) != 0;
		CloseHandle(token);
		!ok || elevated != 0
	}
}

/// `SHELLEXECUTEINFOA` for a 32-bit program.
#[repr(C)]
struct ExecInfo {
	size: u32,
	mask: u32,
	window: Handle,
	verb: *const u8,
	file: *const u8,
	parameters: *const u8,
	directory: *const u8,
	show: i32,
	instance: Handle,
	id_list: *mut c_void,
	class: *const u8,
	class_key: Handle,
	hot_key: u32,
	icon: Handle,
	process: Handle,
}

/// Runs this program again with the `runas` verb, waits, and returns its exit code (or 1223 when the person
/// declines the prompt).
fn relaunch_elevated(args: &str) -> i32 {
	let Some(p) = find(b"shell32.dll\0", b"ShellExecuteExA\0") else {
		return ERROR_CANCELLED;
	};
	let (file, params) = (ansi(&exe_path()), ansi(&format!("/ELEVATED {args}")));
	// SAFETY: `ShellExecuteExA` takes this structure (SEE_MASK_NOCLOSEPROCESS is 0x40); strings outlive the call.
	unsafe {
		let f: unsafe extern "system" fn(*mut ExecInfo) -> i32 = core::mem::transmute(p);
		let mut info = ExecInfo {
			size: core::mem::size_of::<ExecInfo>() as u32,
			mask: 0x40,
			window: NULL,
			verb: b"runas\0".as_ptr(),
			file: file.as_ptr(),
			parameters: params.as_ptr(),
			directory: null(),
			show: SW_SHOW,
			instance: NULL,
			id_list: null_mut(),
			class: null(),
			class_key: NULL,
			hot_key: 0,
			icon: NULL,
			process: NULL,
		};
		if f(&mut info) == 0 || info.process.is_null() {
			return ERROR_CANCELLED;
		}
		WaitForSingleObject(info.process, INFINITE);
		let mut code = 0u32;
		GetExitCodeProcess(info.process, &mut code);
		CloseHandle(info.process);
		code as i32
	}
}

/// Says `text` in a message box, or, for a test that named a `/DUMP` file, writes it there as `message: text`.
fn message(text: &str, dump: Option<&str>) {
	if let Some(path) = dump {
		let (p, line) = (ansi(path), format!("message: {text}\r\n"));
		// SAFETY: creates the file, writes the line and closes it.
		unsafe {
			let h = CreateFileA(
				p.as_ptr(),
				GENERIC_WRITE,
				0,
				null(),
				CREATE_ALWAYS,
				FILE_ATTRIBUTE_NORMAL,
				NULL,
			);
			if h != INVALID_HANDLE_VALUE {
				let mut n = 0u32;
				WriteFile(h, line.as_ptr(), line.len() as u32, &mut n, null_mut());
				CloseHandle(h);
			}
		}
		return;
	}
	let t = ansi(text);
	// SAFETY: a message box with NUL-ended text.
	unsafe { MessageBoxA(NULL, t.as_ptr(), b"Setup\0".as_ptr(), MB_OK | MB_ICONERROR) };
}

fn why_text(why: Why) -> &'static str {
	match why {
		Why::OldWindows => "This setup needs Windows 10 (1809) or later.",
		Why::Not64Bit => "This setup needs 64-bit Windows.",
		Why::NoWebView2 => {
			"This setup needs Microsoft Edge WebView2. Install it from https://go.microsoft.com/fwlink/p/?LinkId=2124703 and run Setup again."
		}
		Why::WebView2Required => {
			"This setup requires Microsoft Edge WebView2, which is not installed on this computer. Install it from https://go.microsoft.com/fwlink/p/?LinkId=2124703 and run Setup again."
		}
		Why::WebView2NotInstalled => {
			"Setup could not install Microsoft Edge WebView2, which it needs. Install it from https://go.microsoft.com/fwlink/p/?LinkId=2124703 and run Setup again."
		}
		Why::NoClassic | Why::NoModern => "This setup has no version to run.",
	}
}

/// The unpacked program's files and folders, so they can be removed again.
struct Staged {
	dir: String,
	/// The program to start, by the name it was unpacked under.
	run: String,
	/// Everything made below `dir`, in the order it was made.
	made: Vec<String>,
}

impl Staged {
	fn remove(&self) {
		for path in self.made.iter().rev().chain(core::iter::once(&self.dir)) {
			let p = ansi(path);
			// SAFETY: file and directory calls on a NUL-ended path; a program that has only just ended can hold its
			// file for a moment, so a file is tried again. Whichever of the two the path is, the other call fails.
			unsafe {
				SetFileAttributesA(p.as_ptr(), FILE_ATTRIBUTE_NORMAL);
				for _ in 0..40 {
					if DeleteFileA(p.as_ptr()) != 0 || GetLastError() != ERROR_SHARING_VIOLATION {
						break;
					}
					Sleep(100);
				}
				RemoveDirectoryA(p.as_ptr());
			}
		}
	}
}

fn make_dir(path: &str) {
	let p = ansi(path);
	// SAFETY: a directory call on a NUL-ended path; one that is already there is as good.
	unsafe { CreateDirectoryA(p.as_ptr(), null()) };
}

/// The modern pack in the file, open and with its directory read.
struct ModernPack {
	src: Range,
	reader: Reader,
	dir: Vec<u8>,
}

impl ModernPack {
	fn open(file: Handle, at: li_retro::chooser::Located) -> Option<ModernPack> {
		let mut src = Range {
			file,
			base: at.offset,
			len: at.len,
		};
		let mut reader = Reader::open(&mut src).ok()?;
		let mut dir = vec![0u8; reader.directory_len()];
		reader.read_directory(&mut src, &mut dir).ok()?;
		Some(ModernPack { src, reader, dir })
	}

	/// Unpacks every file under a new folder in the temporary folder.
	fn unpack(&mut self) -> Option<Staged> {
		let mut tmp = [0u8; 300];
		// SAFETY: the buffer is as long as the length passed.
		let n = unsafe { GetTempPathA(tmp.len() as u32, tmp.as_mut_ptr()) } as usize;
		let base = utf8(&tmp[..n]);
		// SAFETY: reads the tick count.
		let tick = unsafe { GetTickCount() };
		let mut tries = 0u32;
		let dir = loop {
			let dir = format!(
				"{}\\liminal-setup-{:X}",
				base.trim_end_matches('\\'),
				tick.wrapping_add(tries)
			);
			let p = ansi(&dir);
			// SAFETY: a directory call on a NUL-ended path; it fails when the folder is already there.
			if unsafe { CreateDirectoryA(p.as_ptr(), null()) } != 0 {
				break dir;
			}
			tries += 1;
			if tries > 20 {
				return None;
			}
		};
		let mut staged = Staged {
			dir,
			run: String::new(),
			made: Vec::new(),
		};
		if self.unpack_into(&mut staged).is_none() {
			staged.remove();
			return None;
		}
		Some(staged)
	}

	fn unpack_into(&mut self, staged: &mut Staged) -> Option<()> {
		let bytes = self.dir.clone();
		let listing = self.reader.directory(&bytes).ok()?;
		let mut window = vec![0u8; 1 << li_lpk::MAX_CHUNK_LOG2];
		for e in listing.entries() {
			let e = e.ok()?;
			let name = utf8(e.name()).replace('/', "\\");
			if e.short_name.eq_ignore_ascii_case(RUN) {
				staged.run = name.clone();
			}
			for (i, _) in name.match_indices('\\') {
				let parent = format!("{}\\{}", staged.dir, &name[..i]);
				make_dir(&parent);
				staged.made.push(parent);
			}
			let target = format!("{}\\{name}", staged.dir);
			if e.is_dir() {
				make_dir(&target);
				staged.made.push(target);
				continue;
			}
			let p = ansi(&target);
			// SAFETY: creates the file, which is written below and closed.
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
				return None;
			}
			staged.made.push(target);
			let result = self.reader.extract(&mut self.src, &e, &mut window, &mut |d: &[u8]| {
				let mut n = 0u32;
				// SAFETY: writes the piece the reader decoded to the file opened above. A short write is a full disk.
				if unsafe { WriteFile(h, d.as_ptr(), d.len() as u32, &mut n, null_mut()) } == 0 || n as usize != d.len() {
					return Err(SinkError);
				}
				Ok(())
			});
			// SAFETY: closes the file opened above.
			unsafe { CloseHandle(h) };
			result.ok()?;
		}
		Some(())
	}
}

/// Starts `<dir>\<run>` with `args`, waits and returns its exit code, or `None` when it could not start.
fn run_program(dir: &str, run: &str, args: &str) -> Option<u32> {
	let exe = format!("{dir}\\{run}");
	let mut command = ansi(&if args.is_empty() {
		format!("\"{exe}\"")
	} else {
		format!("\"{exe}\" {args}")
	});
	let (app, cwd) = (ansi(&exe), ansi(dir));
	// SAFETY: starts a process on NUL-ended strings and waits for it; the handles are closed.
	unsafe {
		let si = core::mem::zeroed::<StartupInfoA>();
		let si = StartupInfoA {
			cb: core::mem::size_of::<StartupInfoA>() as u32,
			..si
		};
		let mut pi = core::mem::zeroed::<ProcessInformation>();
		if CreateProcessA(
			app.as_ptr(),
			command.as_mut_ptr(),
			null(),
			null(),
			0,
			0,
			null(),
			cwd.as_ptr(),
			&si,
			&mut pi,
		) == 0
		{
			return None;
		}
		CloseHandle(pi.thread);
		WaitForSingleObject(pi.process, INFINITE);
		let mut code = 0u32;
		GetExitCodeProcess(pi.process, &mut code);
		CloseHandle(pi.process);
		Some(code)
	}
}

/// A small window with one line of text, so a wait that has no window of its own is not silent.
struct Notice(Handle);

impl Notice {
	fn show(text: &str) -> Notice {
		const WS_POPUP: u32 = 0x8000_0000;
		const WS_BORDER: u32 = 0x0080_0000;
		const SS_CENTER_IMAGE: u32 = 0x0201; // SS_CENTER, with the text in the middle of the height.
		const WS_EX_TOPMOST: u32 = 8;
		let (w, h) = (420, 72);
		let t = ansi(text);
		// SAFETY: a window of the built-in STATIC class, centred on the screen, then given the system's dialog font.
		unsafe {
			let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
			let hwnd = CreateWindowExA(
				WS_EX_TOPMOST,
				b"STATIC\0".as_ptr(),
				t.as_ptr(),
				WS_POPUP | WS_BORDER | WS_VISIBLE | SS_CENTER_IMAGE,
				(sw - w) / 2,
				(sh - h) / 2,
				w,
				h,
				NULL,
				NULL,
				NULL,
				null(),
			);
			if !hwnd.is_null() {
				SendMessageA(hwnd, WM_SETFONT, GetStockObject(DEFAULT_GUI_FONT) as usize, 1);
				UpdateWindow(hwnd);
			}
			Notice(hwnd)
		}
	}

	/// Answers the window's own messages for a moment.
	fn pump(&self) {
		// SAFETY: drains this thread's queue.
		unsafe {
			let mut msg = core::mem::zeroed::<Msg>();
			while PeekMessageA(&mut msg, NULL, 0, 0, PM_REMOVE) != 0 {
				TranslateMessage(&msg);
				DispatchMessageA(&msg);
			}
		}
	}
}

impl Drop for Notice {
	fn drop(&mut self) {
		if !self.0.is_null() {
			// SAFETY: destroys the window made above.
			unsafe { DestroyWindow(self.0) };
		}
	}
}

/// Starts `command` (its first word is the program, by full path) with no console window, waits while the notice stays
/// painted and returns its exit code, or `None` when it could not start.
fn run_hidden(command: &str, notice: &Notice) -> Option<u32> {
	const CREATE_NO_WINDOW: u32 = 0x0800_0000;
	let mut line = ansi(command);
	// SAFETY: starts a process on a NUL-ended command line; the handles are closed.
	unsafe {
		let si = StartupInfoA {
			cb: core::mem::size_of::<StartupInfoA>() as u32,
			..core::mem::zeroed::<StartupInfoA>()
		};
		let mut pi = core::mem::zeroed::<ProcessInformation>();
		if CreateProcessA(
			null(),
			line.as_mut_ptr(),
			null(),
			null(),
			0,
			CREATE_NO_WINDOW,
			null(),
			null(),
			&si,
			&mut pi,
		) == 0
		{
			return None;
		}
		CloseHandle(pi.thread);
		while WaitForSingleObject(pi.process, WAIT_MS) == WAIT_TIMEOUT {
			notice.pump();
		}
		let mut code = 0u32;
		GetExitCodeProcess(pi.process, &mut code);
		CloseHandle(pi.process);
		Some(code)
	}
}

/// Fetches Microsoft's bootstrapper to the temporary folder and runs it silently. Whether WebView2 is there now is for
/// the caller to ask again (`webview2_present`): the bootstrapper's own exit code is not trusted either way.
fn install_webview2() {
	let (mut tmp, mut sys_dir) = ([0u8; 300], [0u8; 300]);
	// SAFETY: the buffers are as long as the lengths passed.
	let (tn, sn) = unsafe {
		(
			GetTempPathA(tmp.len() as u32, tmp.as_mut_ptr()) as usize,
			GetSystemDirectoryA(sys_dir.as_mut_ptr(), sys_dir.len() as u32) as usize,
		)
	};
	if tn == 0 || tn >= tmp.len() || sn == 0 || sn >= sys_dir.len() {
		return;
	}
	// SAFETY: reads the tick count.
	let file = format!(
		"{}\\liminal-webview2-{:X}.exe",
		utf8(&tmp[..tn]).trim_end_matches('\\'),
		unsafe { GetTickCount() }
	);
	let url = webview2_url();
	let notice = Notice::show("Setup is getting Microsoft Edge WebView2. This can take a minute.");
	let curl = format!(
		"\"{}\\curl.exe\" --fail --location --silent --max-time 600 --output {} {}",
		utf8(&sys_dir[..sn]),
		quote(&file),
		quote(&url)
	);
	if run_hidden(&curl, &notice) == Some(0) {
		run_hidden(&format!("{} /silent /install", quote(&file)), &notice);
	}
	let p = ansi(&file);
	// SAFETY: removes the file fetched above, if it is there.
	unsafe { DeleteFileA(p.as_ptr()) };
}

/// `LISETUP_WEBVIEW2_URL`, else Microsoft's address.
fn webview2_url() -> String {
	let mut buf = [0u8; 512];
	// SAFETY: the buffer is as long as the length passed.
	let n = unsafe { GetEnvironmentVariableA(b"LISETUP_WEBVIEW2_URL\0".as_ptr(), buf.as_mut_ptr(), buf.len() as u32) } as usize;
	if n > 0 && n < buf.len() {
		utf8(&buf[..n])
	} else {
		BOOTSTRAPPER_URL.to_string()
	}
}

/// The command tail with the first stage's own switches taken out.
struct Tail {
	switch: Switch,
	elevated: bool,
	uninstall: bool,
	copy: bool,
	/// The file `/DUMP` names: a test reads what the first stage would have said in a message box from it.
	dump: Option<String>,
	rest: String,
}

fn split(args: &str) -> Tail {
	let mut t = Tail {
		switch: Switch::None,
		elevated: false,
		uninstall: false,
		copy: false,
		dump: None,
		rest: String::new(),
	};
	let words = words_of(args);
	for (i, w) in words.iter().enumerate() {
		let w = w.clone();
		if i > 0 && words[i - 1].eq_ignore_ascii_case("/DUMP") {
			t.dump = Some(w.clone());
		}
		if w.eq_ignore_ascii_case("/CLASSIC") {
			t.switch = Switch::Classic;
		} else if w.eq_ignore_ascii_case("/MODERN") {
			t.switch = Switch::Modern;
		} else if w.eq_ignore_ascii_case("/ELEVATED") {
			t.elevated = true;
		} else {
			t.uninstall |= w.eq_ignore_ascii_case("/U") || w.eq_ignore_ascii_case("-U");
			t.copy |= w.eq_ignore_ascii_case("/X");
			if !t.rest.is_empty() {
				t.rest.push(' ');
			}
			t.rest.push_str(&quote(&w));
		}
	}
	t
}

/// The first stage. `args` is the command tail.
pub fn front(args: &str) -> Front {
	let tail = split(args);
	// An uninstaller left by a one-file setup is its stub, which does not ask for administrator rights on its own;
	// the copy it starts in the temporary folder (`/X`) inherits them.
	if tail.uninstall && !tail.copy && !tail.elevated && !is_elevated() {
		return Front::Done(relaunch_elevated(&tail.rest));
	}
	let Some((file, trailer)) = own_trailer() else {
		return Front::Plain(tail.rest);
	};
	let offer = trailer.offer();
	let mut choice = decide(&machine(), &offer, tail.switch);
	if choice == Choice::Bootstrap {
		install_webview2();
		choice = after_bootstrap(webview2_present(), &offer);
	}
	let done = |code: i32| {
		// SAFETY: closes the file opened by `own_trailer`.
		unsafe { CloseHandle(file) };
		Front::Done(code)
	};
	let classic = || -> Front {
		let Some(at) = trailer.classic else { return Front::Done(1) };
		if !tail.elevated && !is_elevated() {
			return Front::Done(relaunch_elevated(&format!("/CLASSIC {}", tail.rest)));
		}
		Front::Classic {
			base: at.offset as u32,
			len: at.len as u32,
			args: tail.rest.clone(),
		}
	};
	match choice {
		Choice::Message(why) => {
			message(why_text(why), tail.dump.as_deref());
			done(1)
		}
		// `after_bootstrap` never answers with it.
		Choice::Bootstrap => done(1),
		Choice::Classic => {
			let front = classic();
			if !matches!(front, Front::Classic { .. }) {
				return match front {
					Front::Done(code) => done(code),
					other => other,
				};
			}
			// SAFETY: the classic flow reads the file again by its own handle.
			unsafe { CloseHandle(file) };
			front
		}
		Choice::Modern => {
			let Some(staged) = trailer
				.modern
				.and_then(|at| ModernPack::open(file, at))
				.and_then(|mut p| p.unpack())
			else {
				message(
					"Setup could not unpack its files into the temporary folder.",
					tail.dump.as_deref(),
				);
				return done(1);
			};
			let code = run_program(&staged.dir, &staged.run, &tail.rest);
			staged.remove();
			let code = code.unwrap_or(EXIT_NO_WINDOW);
			match after_modern(code, tail.switch, offer.classic) {
				After::Exit(code) => done(code as i32),
				After::RunClassic => {
					let front = classic();
					// SAFETY: the file is no longer needed here.
					unsafe { CloseHandle(file) };
					front
				}
			}
		}
	}
}

/// The size of the program before its packs, so the uninstaller copies the stub and nothing more.
pub fn stub_len() -> Option<u64> {
	let (file, trailer) = own_trailer()?;
	// SAFETY: closes the file opened by `own_trailer`.
	unsafe { CloseHandle(file) };
	Some(trailer.stub_len())
}
