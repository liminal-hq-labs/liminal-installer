// The modern look on Windows Vista and later: DPI, the system font, window polish and the accent colour.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Everything here is resolved at run time with `GetProcAddress` and skipped when the system does not have
//! it, and the whole module stays idle before Windows Vista, so Windows 95 to Me and NT 4 and 2000 draw
//! exactly what they always did. No function in this file is imported by name.

use core::ffi::c_void;
use core::ptr::null_mut;

use crate::sys::*;

/// Scale the layout with the window's DPI.
pub const DPI: u32 = 1;
/// Build the fonts from the system message font.
pub const FONT: u32 = 2;
/// Dark title bar, rounded corners and the Mica backdrop.
pub const DWM: u32 = 4;
/// The side panel takes the system accent colour.
pub const ACCENT: u32 = 8;
pub const ALL: u32 = DPI | FONT | DWM | ACCENT;

/// The first Windows major version where `look = "auto"` turns modern: Windows 10 (owner decision 2). One
/// number to change.
pub const MODERN_FROM: u32 = 10;

/// The parts of the look the project asks for, from its metadata keys 4 (`look`) and 5 (`accent`).
///
/// `classic` or no key is no part at all, so the window is what it always was. `modern` is every part on
/// Windows Vista and later (each part still checks for itself, so it only takes what the system has). `auto`
/// is the same from [`MODERN_FROM`] and nothing below it. `accent` of `theme` leaves the banner in the
/// theme's colour.
pub fn parts_for(look: &str, accent: &str) -> u32 {
	let on = match look {
		"modern" => true,
		"auto" => windows_major().is_some_and(|major| major >= MODERN_FROM),
		_ => false,
	};
	match (on, accent) {
		(false, _) => 0,
		(true, "theme") => ALL & !ACCENT,
		(true, _) => ALL,
	}
}

/// The parts in `parts` by name, for the `/DUMP` file: "none" for no part.
pub fn part_names(parts: u32) -> alloc::string::String {
	let mut names = alloc::string::String::new();
	for (bit, name) in [(DPI, "dpi"), (FONT, "font"), (DWM, "dwm"), (ACCENT, "accent")] {
		if parts & bit != 0 {
			if !names.is_empty() {
				names.push(' ');
			}
			names.push_str(name);
		}
	}
	if names.is_empty() {
		names.push_str("none");
	}
	names
}

/// The running Windows' major version from `RtlGetVersion`, which does not lie about the version the way
/// `GetVersion` does for a program the system thinks is old. `None` before Windows Vista, where the
/// function is never looked for (Windows 95 to Me have no `ntdll`).
pub fn windows_major() -> Option<u32> {
	if !vista_plus() {
		return None;
	}
	// SAFETY: `RtlGetVersion` fills an `OSVERSIONINFOW`; its size is the first DWORD and the major version
	// the second.
	unsafe {
		let p = find(b"ntdll.dll\0", b"RtlGetVersion\0", false)?;
		let f: unsafe extern "system" fn(*mut u8) -> i32 = core::mem::transmute(p);
		let mut info = [0u8; 276];
		info[..4].copy_from_slice(&276u32.to_le_bytes());
		if f(info.as_mut_ptr()) != 0 {
			return None;
		}
		Some(u32::from_le_bytes([info[4], info[5], info[6], info[7]]))
	}
}

/// True on Windows Vista and later (NT 6): the only systems the modern look touches.
pub fn vista_plus() -> bool {
	// SAFETY: plain query of the version word.
	let v = unsafe { GetVersion() };
	v & 0x8000_0000 == 0 && (v & 0xFF) >= 6
}

/// A function in a system DLL, or `None` when the DLL or the function is not there.
///
/// # Safety
/// `dll` and `name` are NUL-ended.
unsafe fn find(dll: &[u8], name: &[u8], load: bool) -> Option<*const c_void> {
	unsafe {
		let mut module = GetModuleHandleA(dll.as_ptr());
		if module.is_null() && load {
			module = LoadLibraryA(dll.as_ptr());
		}
		if module.is_null() {
			return None;
		}
		let p = GetProcAddress(module, name.as_ptr());
		if p.is_null() { None } else { Some(p) }
	}
}

/// The DPI of the window: `GetDpiForWindow` (Windows 10 1607), else the screen's, else 96.
pub fn dpi_of(hwnd: Handle) -> i32 {
	// SAFETY: calls a function resolved by name with its documented signature.
	unsafe {
		if let Some(p) = find(b"user32.dll\0", b"GetDpiForWindow\0", false) {
			let f: unsafe extern "system" fn(Handle) -> u32 = core::mem::transmute(p);
			let d = f(hwnd) as i32;
			if d > 0 {
				return d;
			}
		}
		let dc = GetDC(NULL);
		let d = GetDeviceCaps(dc, LOGPIXELSX);
		ReleaseDC(NULL, dc);
		if d > 0 { d } else { 96 }
	}
}

/// `AdjustWindowRect` for a window at `dpi`: the frame is thicker at 200 percent.
pub fn adjust_rect(r: &mut Rect, style: u32, dpi: i32) {
	// SAFETY: calls a function resolved by name with its documented signature, or the old one.
	unsafe {
		if let Some(p) = find(b"user32.dll\0", b"AdjustWindowRectExForDpi\0", false) {
			let f: unsafe extern "system" fn(*mut Rect, u32, i32, u32, u32) -> i32 = core::mem::transmute(p);
			if f(r, style, 0, 0, dpi as u32) != 0 {
				return;
			}
		}
		AdjustWindowRect(r, style, 0);
	}
}

/// A font in the system's message face (Segoe UI on Windows Vista and later), `pt` points tall at `dpi`.
/// `None` when the system will not say.
pub fn message_font(dpi: i32, pt: i32, weight: i32) -> Option<Handle> {
	// SAFETY: asks for the non-client metrics with the Windows 2000 size, which every later system accepts.
	unsafe {
		let mut buf = [0u8; 344];
		buf[..4].copy_from_slice(&340u32.to_le_bytes());
		if SystemParametersInfoA(SPI_GETNONCLIENTMETRICS, 340, buf.as_mut_ptr() as *mut c_void, 0) == 0 {
			return None;
		}
		// lfMessageFont is the last LOGFONT of the 340 bytes.
		let mut font: LogFontA = core::ptr::read_unaligned(buf.as_ptr().add(340 - 60) as *const LogFontA);
		font.height = -((pt * dpi + 36) / 72);
		font.width = 0;
		font.weight = weight;
		let h = CreateFontIndirectA(&font);
		if h.is_null() { None } else { Some(h) }
	}
}

/// True when the person chose the dark theme for apps (`AppsUseLightTheme` is 0).
pub fn apps_use_dark() -> bool {
	// SAFETY: reads one DWORD from the current user's hive.
	unsafe {
		let mut key = 0usize;
		let path = b"Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\0";
		if RegOpenKeyExA(HKEY_CURRENT_USER, path.as_ptr(), 0, KEY_READ, &mut key) != 0 {
			return false;
		}
		let mut value = 1u32;
		let mut len = 4u32;
		let mut kind = 0u32;
		let ok = RegQueryValueExA(
			key,
			b"AppsUseLightTheme\0".as_ptr(),
			null_mut(),
			&mut kind,
			&mut value as *mut u32 as *mut u8,
			&mut len,
		);
		RegCloseKey(key);
		ok == 0 && kind == REG_DWORD && value == 0
	}
}

fn set_attribute(f: unsafe extern "system" fn(Handle, u32, *const c_void, u32) -> i32, hwnd: Handle, what: u32, value: u32) {
	// SAFETY: a DWORD attribute; a system that does not know it answers with an error, which is ignored.
	unsafe { f(hwnd, what, &value as *const u32 as *const c_void, 4) };
}

/// Dark title bar when the apps theme is dark, the rounded corners and the Mica backdrop of Windows 11. Each
/// attribute that the system does not know is ignored.
pub fn polish_window(hwnd: Handle, dark: bool) {
	// SAFETY: resolves `DwmSetWindowAttribute` by name and calls it with DWORD values.
	unsafe {
		let Some(p) = find(b"dwmapi.dll\0", b"DwmSetWindowAttribute\0", true) else {
			return;
		};
		let f: unsafe extern "system" fn(Handle, u32, *const c_void, u32) -> i32 = core::mem::transmute(p);
		// DWMWA_USE_IMMERSIVE_DARK_MODE: 20, and 19 before Windows 10 20H1.
		set_attribute(f, hwnd, 20, u32::from(dark));
		set_attribute(f, hwnd, 19, u32::from(dark));
		// DWMWA_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND.
		set_attribute(f, hwnd, 33, 2);
		// DWMWA_SYSTEMBACKDROP_TYPE = DWMSBT_MAINWINDOW (Mica).
		set_attribute(f, hwnd, 38, 2);
	}
}

/// The system accent colour as a `COLORREF` and whether it is light, or `None` when there is none.
pub fn accent() -> Option<(u32, bool)> {
	// SAFETY: resolves `DwmGetColorizationColor` by name; it fills a DWORD and a BOOL.
	unsafe {
		let p = find(b"dwmapi.dll\0", b"DwmGetColorizationColor\0", true)?;
		let f: unsafe extern "system" fn(*mut u32, *mut i32) -> i32 = core::mem::transmute(p);
		let (mut argb, mut opaque) = (0u32, 0i32);
		if f(&mut argb, &mut opaque) != 0 {
			return None;
		}
		let (r, g, b) = ((argb >> 16) & 0xFF, (argb >> 8) & 0xFF, argb & 0xFF);
		let light = (r * 299 + g * 587 + b * 114) / 1000 > 160;
		Some((r | (g << 8) | (b << 16), light))
	}
}
