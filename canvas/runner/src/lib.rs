// The canvas runner: the command line, then a window over the flow session, a headless run or a picture of one page.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! `liminal-canvas` runs the same lifecycle commands as `liminal-runner` and draws them with
//! Lintel. It holds no installer logic: [`li_render_web::Session`] runs the flow,
//! `li-canvas-view` draws each page, and this crate is what is left.
//!
//! - [`cli`] reads the command line.
//! - [`app`] is the window's model: the session's events in, the person's answers out.
//! - [`window`] opens the window and carries out what the app asks of the desktop.
//! - [`headless`] and [`shot`] run with no window.
//! - [`sidecar`] reads the files a setup carries beside the program.

pub mod app;
pub mod cli;
pub mod headless;
pub mod ico;
pub mod screens;
pub mod shot;
pub mod sidecar;
pub mod window;
pub mod words;

use std::process::ExitCode;

/// The exit code when the window cannot be made or shown. The first stage of a one-file setup reads
/// it as "run the classic setup instead".
pub const EXIT_NO_WINDOW: u8 = 4;

/// The name the program keeps itself under when it was started from a one-file setup.
const KEPT_NAME: &str = if cfg!(windows) {
	"liminal-canvas.exe"
} else {
	"liminal-canvas"
};

/// Runs the program for the process's own command line and returns its exit code.
pub fn run() -> ExitCode {
	#[cfg(windows)]
	lintel_shell::windows::console::attach_parent_console();
	let cli = match cli::parse(std::env::args_os()) {
		Ok(cli) => cli,
		Err(error) => {
			let code = if error.use_stderr() { 2 } else { 0 };
			let _ = error.print();
			return ExitCode::from(code);
		}
	};
	if cli.probe {
		return window::probe();
	}
	// A one-file setup with no first stage reaches here on any 64-bit Windows that can load it.
	let quiet = cli.web.runner.headless || cli.shot.is_some();
	if let Some(code) = li_runner::floor::refuse_old_windows(quiet) {
		return code;
	}
	li_runner::stash::keep_appended_as(KEPT_NAME);
	// An uninstall started from the copy an install keeps runs from a temporary copy, so the folder
	// it came from can be removed.
	if let Some(code) = li_runner::rerun_uninstall_from_temp(&cli.web.runner) {
		return code;
	}
	if cli.shot.is_some() {
		shot::run(cli)
	} else if cli.web.runner.headless {
		headless::run(cli)
	} else {
		window::run(cli)
	}
}
