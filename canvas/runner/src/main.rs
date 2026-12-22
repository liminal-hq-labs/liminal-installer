// `liminal-canvas`: the canvas renderer's setup program.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

// A setup started by a double click must not open a console behind its window. A command line that
// starts it still gets its output (`attach_parent_console`).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::process::ExitCode;

fn main() -> ExitCode {
	liminal_canvas::run()
}
