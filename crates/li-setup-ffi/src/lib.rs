// A C ABI over the web runner's session: the installer's flows as JSON pages for a native shell.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! `li_setup.dll`: the engine behind the WinUI 3 shell (`winui/`).
//!
//! The shell is a window and nothing else. This library runs the same lifecycle the web runner runs
//! (`li_runner::execute` through [`li_render_web::Session`]: install, update, modify, repair,
//! uninstall, signed feeds, receipts and rollback) and speaks the web runner's wire types as JSON,
//! so both windows get the same page. The flow runs on a thread of its own inside [`li_run`]; the
//! shell calls it from a worker thread, posts each page to its UI thread and answers from there.
//!
//! ```text
//! shell worker thread                         library
//!   li_run(args, callbacks) ───────────────►  starts the session
//!        info(RunInfo) ◄────────────────────  the product, mode and look
//!        page(PageView) ◄───────────────────  a page; the callback blocks for the PageAnswer
//!        progress(ProgressView) ◄───────────  a reading; returns 0 to cancel
//!        message("done", "") ◄──────────────  the run ended
//!   ◄─── exit code ─────────────────────────  0 done, 1 failed, 2 bad arguments, 3 cancelled
//! shell UI thread
//!   li_update(state) ───────────────────────►  which nodes are off now, and the new values
//!   li_browsed(folder) ─────────────────────►  the install folder a picked folder stands for
//!   li_cancel() ────────────────────────────►  cancel the page or the commit
//! ```
//!
//! Every string crossing the boundary is UTF-8, NUL-terminated JSON. Strings the library passes to a
//! callback are valid only during that call. A string a callback returns is the shell's, and the library
//! hands it back through `release` once it has copied it. A string the library returns
//! ([`li_update`], [`li_browsed`]) is released with [`li_free`].
//!
//! One run per process: the shell is a program that runs one setup.

#![allow(clippy::missing_safety_doc)]

use std::ffi::{CStr, CString, c_char, c_void};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use li_render_web::cli::parse_args;
use li_render_web::{PageAnswer, PageKind, RunEvent, RunMode, Session};
use serde_json::{Map, Value};

/// The version of the callback table and the functions below; the shell checks it with
/// [`li_abi_version`].
pub const ABI_VERSION: u32 = 2;

/// Exit codes: the runner's, and 4 for a shell that could not show its window (the shell's, listed
/// here so the table is in one place).
pub const EXIT_DONE: i32 = 0;
pub const EXIT_FAILED: i32 = 1;
pub const EXIT_BAD_ARGUMENTS: i32 = 2;
pub const EXIT_CANCELLED: i32 = 3;
pub const EXIT_NO_WINDOW: i32 = 4;

/// What the shell hands the library. `size` is the size of this table as the shell knows it, so a
/// later version can add members at the end.
#[repr(C)]
pub struct LiCallbacks {
	pub size: u32,
	/// Passed back to every callback.
	pub user: *mut c_void,
	/// The run's first event: a `RunInfo`.
	pub info: Option<extern "C" fn(user: *mut c_void, run_info: *const c_char)>,
	/// A `PageView`. For a page that waits (`kind` of `page` or `finish`) the callback blocks until
	/// the person answers and returns a `PageAnswer`; for a `commit` page it returns null at once.
	pub page: Option<extern "C" fn(user: *mut c_void, page_view: *const c_char) -> *mut c_char>,
	/// A `ProgressView`. Returns 0 to cancel the run, anything else to go on.
	pub progress: Option<extern "C" fn(user: *mut c_void, progress_view: *const c_char) -> i32>,
	/// How the run ended: `done`, `cancelled` or `failed`, and the failure's text (else empty).
	pub message: Option<extern "C" fn(user: *mut c_void, kind: *const c_char, text: *const c_char)>,
	/// Frees a string `page` returned.
	pub release: Option<extern "C" fn(user: *mut c_void, text: *mut c_char)>,
}

/// The run on show, for [`li_update`] and [`li_cancel`] to reach from another thread.
static CURRENT: Mutex<Option<Arc<Session>>> = Mutex::new(None);

fn current() -> Option<Arc<Session>> {
	CURRENT.lock().ok()?.clone()
}

fn c_string(text: &str) -> CString {
	CString::new(text.replace('\0', " ")).unwrap_or_default()
}

fn read<'a>(text: *const c_char) -> Option<&'a str> {
	if text.is_null() {
		return None;
	}
	unsafe { CStr::from_ptr(text) }.to_str().ok()
}

/// The ABI version this library speaks.
#[unsafe(no_mangle)]
pub extern "C" fn li_abi_version() -> u32 {
	ABI_VERSION
}

/// Releases a string this library returned.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn li_free(text: *mut c_char) {
	if !text.is_null() {
		drop(unsafe { CString::from_raw(text) });
	}
}

/// What changed on the page on show when its values became `state_json` (an object of values under
/// the keys the controls bind): a `PageUpdate` with the nodes switched off and the new `{placeholder}`
/// values. Null when no page is on show or the state is not an object. Free the result with [`li_free`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn li_update(state_json: *const c_char) -> *mut c_char {
	let Some(session) = current() else {
		return std::ptr::null_mut();
	};
	let Some(Ok(Value::Object(state))) = read(state_json).map(serde_json::from_str::<Value>) else {
		return std::ptr::null_mut();
	};
	let update = session.update(&state);
	match serde_json::to_string(&update) {
		Ok(json) => c_string(&json).into_raw(),
		Err(_) => std::ptr::null_mut(),
	}
}

/// Cancels the run: a page that is waiting gets a Cancel, and a commit stops at its next operation and
/// rolls back. Safe to call from any thread, and when nothing runs.
#[unsafe(no_mangle)]
pub extern "C" fn li_cancel() {
	if let Some(session) = current() {
		session.cancel();
	}
}

fn code_of(result: &Result<(), li_runner::RunnerError>) -> i32 {
	match result {
		Ok(()) => EXIT_DONE,
		Err(li_runner::RunnerError::Cancelled) => EXIT_CANCELLED,
		Err(li_runner::RunnerError::Failed(_)) => EXIT_FAILED,
	}
}

fn tell(callbacks: &LiCallbacks, kind: &str, text: &str) {
	if let Some(message) = callbacks.message {
		message(
			callbacks.user,
			c_string(kind).as_ptr(),
			c_string(text).as_ptr(),
		);
	}
}

/// The install folder a folder picker's answer `folder` stands for: the folder picked plus the
/// product's own folder (plain UTF-8, not JSON). Null when there is no run or `folder` is not
/// readable. Free the result with [`li_free`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn li_browsed(folder: *const c_char) -> *mut c_char {
	match (current(), read(folder)) {
		(Some(session), Some(folder)) => c_string(&session.browsed(folder)).into_raw(),
		_ => std::ptr::null_mut(),
	}
}

/// Runs one lifecycle command and returns its exit code. `args_json` is a JSON array of the
/// runner's arguments without the program name, such as `["install", "--install-dir", "C:\\Quill"]`
/// (none means `install`); `--headless` runs with no callbacks, answering from `--answer key=value`.
/// Blocks until the run ends, so call it from a worker thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn li_run(args_json: *const c_char, callbacks: *const LiCallbacks) -> i32 {
	let Some(callbacks) = (unsafe { callbacks.as_ref() }) else {
		return EXIT_BAD_ARGUMENTS;
	};
	let args: Vec<String> = match read(args_json).map(serde_json::from_str::<Vec<String>>) {
		None => Vec::new(),
		Some(Ok(args)) => args,
		Some(Err(e)) => {
			tell(
				callbacks,
				"failed",
				&format!("the arguments are not a JSON array of strings: {e}"),
			);
			return EXIT_BAD_ARGUMENTS;
		}
	};
	let argv = std::iter::once("li-setup".to_owned()).chain(args);
	let cli = match parse_args(argv) {
		Ok(cli) => cli,
		Err(e) => {
			tell(callbacks, "failed", &e.to_string());
			return EXIT_BAD_ARGUMENTS;
		}
	};
	// An uninstall from the kept copy runs again from a temporary folder, so the kept shell can be deleted.
	if let Some(code) = li_runner::rerun_uninstall_status(&cli.runner) {
		return code;
	}
	if cli.runner.headless {
		return headless(cli, callbacks);
	}
	let session = Arc::new(Session::spawn(cli.runner));
	if let Ok(mut slot) = CURRENT.lock() {
		*slot = Some(session.clone());
	}
	let mut install_dir: Option<(RunMode, String)> = None;
	while let Some(event) = session.recv() {
		match event {
			RunEvent::Info { info } => {
				install_dir = Some((info.mode, info.install_dir.clone()));
				if let (Some(info_cb), Ok(json)) = (callbacks.info, serde_json::to_string(&info)) {
					info_cb(callbacks.user, c_string(&json).as_ptr());
				}
			}
			RunEvent::Page { page } => {
				let waits = page.kind != PageKind::Commit;
				let json = serde_json::to_string(&page).unwrap_or_default();
				let answer = callbacks
					.page
					.map(|f| f(callbacks.user, c_string(&json).as_ptr()));
				let reply = match answer {
					Some(ptr) if !ptr.is_null() => {
						let text = unsafe { CStr::from_ptr(ptr) }
							.to_string_lossy()
							.into_owned();
						if let Some(release) = callbacks.release {
							release(callbacks.user, ptr);
						}
						Some(text)
					}
					_ => None,
				};
				if waits {
					// No answer, or one the library cannot read, is a Cancel: a flow must not hang.
					let answer = reply
						.and_then(|t| serde_json::from_str::<PageAnswer>(&t).ok())
						.unwrap_or(PageAnswer {
							action: "cancel".into(),
							state: Map::new(),
						});
					session.answer(answer);
				}
			}
			RunEvent::Progress { progress } => {
				let json = serde_json::to_string(&progress).unwrap_or_default();
				let keep_going = callbacks
					.progress
					.is_none_or(|f| f(callbacks.user, c_string(&json).as_ptr()) != 0);
				if !keep_going {
					session.cancel();
				}
			}
			RunEvent::Done => tell(callbacks, "done", ""),
			RunEvent::Cancelled => tell(callbacks, "cancelled", ""),
			RunEvent::Failed { message } => tell(callbacks, "failed", &message),
		}
	}
	let result = session.finish();
	if let Ok(mut slot) = CURRENT.lock() {
		*slot = None;
	}
	if result.is_ok()
		&& let Some((RunMode::Install, dir)) = install_dir
		&& let Ok(exe) = std::env::current_exe()
		&& let Some(shell) = exe.parent()
	{
		let dir = session.install_dir().unwrap_or(dir);
		keep_shell(shell, Path::new(&dir));
	}
	code_of(&result)
}

/// `--headless`: the web runner's headless driver with no window, answering from `--answer`.
fn headless(cli: li_render_web::cli::RunnerCli, callbacks: &LiCallbacks) -> i32 {
	let answers = match li_runner::parse_answers(&cli.runner.answers) {
		Ok(a) => a,
		Err(e) => {
			tell(callbacks, "failed", &e.to_string());
			return EXIT_BAD_ARGUMENTS;
		}
	};
	let events = cli.events;
	let report = li_render_web::run_headless(cli.runner, answers);
	if let Some(path) = &events {
		let lines: Vec<String> = report
			.events
			.iter()
			.filter_map(|e| serde_json::to_string(e).ok())
			.collect();
		if let Err(e) = std::fs::write(path, lines.join("\n") + "\n") {
			tell(callbacks, "failed", &format!("{}: {e}", path.display()));
			return EXIT_FAILED;
		}
	}
	let code = code_of(&report.result);
	// A silent install keeps the shell folder too, or the program its Installed apps entry runs
	// cannot start.
	let installed = report.events.iter().find_map(|e| match e {
		RunEvent::Info { info } if info.mode == RunMode::Install => Some(info.install_dir.clone()),
		_ => None,
	});
	if report.result.is_ok()
		&& let Some(first) = installed
		&& let Ok(exe) = std::env::current_exe()
		&& let Some(shell) = exe.parent()
	{
		let dir = report.install_dir.clone().unwrap_or(first);
		keep_shell(shell, Path::new(&dir));
	}
	match &report.result {
		Ok(()) => tell(callbacks, "done", ""),
		Err(li_runner::RunnerError::Cancelled) => tell(callbacks, "cancelled", ""),
		Err(li_runner::RunnerError::Failed(message)) => tell(callbacks, "failed", message),
	}
	code
}

/// What the shell folder holds that a later command needs: everything but the payload, which the
/// stash keeps on its own, and the staged project, which the payload carries.
const NOT_KEPT: [&str; 3] = ["payload.lip", "manifest.json", "project"];

/// After an install, copies the shell's folder (the program, `li_setup.dll` and the WinUI runtime) into
/// the install's `.liminal/runner/`. The runner keeps its own program there for `update`, `modify`,
/// `repair` and `uninstall`; a WinUI shell cannot start from its program alone. Does nothing when this
/// folder is not a shell folder (no `li_setup.dll`) or is already the stash. Best effort: a failure
/// leaves the install as it is, with the program the runner kept.
pub fn keep_shell(shell: &Path, install_dir: &Path) -> bool {
	let stash = install_dir.join(".liminal").join("runner");
	if !shell.join("li_setup.dll").is_file() || same(shell, &stash) {
		return false;
	}
	// An install folder inside the shell's folder is left out, or the copy would go into itself without end.
	let skip = std::fs::canonicalize(install_dir).ok();
	copy_folder(shell, &stash, true, skip.as_deref()).is_ok()
}

fn same(a: &Path, b: &Path) -> bool {
	match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
		(Ok(a), Ok(b)) => a == b,
		_ => false,
	}
}

/// Copies `from` into `to`, leaving out what [`NOT_KEPT`] names at the top of the shell folder and
/// any file that is already there and the `skip` folder (the install).
fn copy_folder(from: &Path, to: &Path, top: bool, skip: Option<&Path>) -> std::io::Result<()> {
	std::fs::create_dir_all(to)?;
	for entry in std::fs::read_dir(from)? {
		let entry = entry?;
		let name = entry.file_name();
		if top && NOT_KEPT.iter().any(|n| name.eq_ignore_ascii_case(n)) {
			continue;
		}
		let target: PathBuf = to.join(&name);
		if skip.is_some_and(|skip| std::fs::canonicalize(entry.path()).is_ok_and(|p| p == skip)) {
			continue;
		}
		if entry.file_type()?.is_dir() {
			copy_folder(&entry.path(), &target, false, skip)?;
		} else if !target.exists() {
			std::fs::copy(entry.path(), &target)?;
			li_runner::stash::make_writable(&target)?;
		}
	}
	Ok(())
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn keeping_the_shell_copies_a_shell_folder_and_skips_the_payload() {
		let scratch = tempfile::tempdir().unwrap();
		let shell = scratch.path().join("shell");
		std::fs::create_dir_all(shell.join("en-US")).unwrap();
		std::fs::write(shell.join("Setup.exe"), b"exe").unwrap();
		std::fs::write(shell.join("li_setup.dll"), b"dll").unwrap();
		std::fs::write(shell.join("payload.lip"), b"lip").unwrap();
		std::fs::write(shell.join("en-US").join("a.mui"), b"mui").unwrap();
		let install = scratch.path().join("app");
		std::fs::create_dir_all(&install).unwrap();
		assert!(keep_shell(&shell, &install));
		let stash = install.join(".liminal").join("runner");
		assert!(stash.join("li_setup.dll").is_file());
		assert!(stash.join("en-US").join("a.mui").is_file());
		assert!(!stash.join("payload.lip").exists());
	}

	#[test]
	fn a_folder_with_no_dll_is_not_a_shell_and_the_stash_is_not_copied_onto_itself() {
		let scratch = tempfile::tempdir().unwrap();
		let plain = scratch.path().join("plain");
		std::fs::create_dir_all(&plain).unwrap();
		std::fs::write(plain.join("Setup.exe"), b"exe").unwrap();
		assert!(!keep_shell(&plain, &scratch.path().join("app")));
		let stash = scratch.path().join("app").join(".liminal").join("runner");
		std::fs::create_dir_all(&stash).unwrap();
		std::fs::write(stash.join("li_setup.dll"), b"dll").unwrap();
		assert!(!keep_shell(&stash, &scratch.path().join("app")));
	}

	#[test]
	fn an_install_folder_inside_the_shell_folder_is_not_copied_into_itself() {
		let scratch = tempfile::tempdir().unwrap();
		let shell = scratch.path().join("shell");
		std::fs::create_dir_all(&shell).unwrap();
		std::fs::write(shell.join("Setup.exe"), b"exe").unwrap();
		std::fs::write(shell.join("li_setup.dll"), b"dll").unwrap();
		let install = shell.join("app");
		std::fs::create_dir_all(install.join(".liminal")).unwrap();
		std::fs::write(install.join("PRODUCT.EXE"), b"product").unwrap();
		assert!(keep_shell(&shell, &install));
		let stash = install.join(".liminal").join("runner");
		assert!(stash.join("li_setup.dll").is_file());
		assert!(!stash.join("app").exists());
		assert!(!stash.join("Setup.exe").is_dir());
	}

	#[test]
	fn the_abi_version_is_two() {
		assert_eq!(li_abi_version(), 2);
	}
}
