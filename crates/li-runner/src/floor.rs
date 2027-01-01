// The oldest Windows the windowed runner runs on, and what it says to an older one.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A setup with a first stage is turned away there. A one-file setup that is the runner itself has
//! nothing in front of it, so the runner asks.

use std::process::ExitCode;

/// Windows 10 1809.
pub const MIN_WINDOWS_BUILD: u32 = 17_763;

/// What the person is told.
pub const NEEDS_WINDOWS: &str = "This setup needs Windows 10 (1809) or later.";

/// Whether `build`, as the registry writes it, is older than [`MIN_WINDOWS_BUILD`]. A build that is
/// missing or is not a number is let through: the run then fails or succeeds on its own.
pub fn too_old(build: Option<&str>) -> bool {
	build
		.and_then(|b| b.trim().parse::<u32>().ok())
		.is_some_and(|b| b < MIN_WINDOWS_BUILD)
}

/// On a Windows that is too old, says so and gives the exit code. `quiet` leaves out the message
/// box, for a run nobody watches. Elsewhere it is always `None`.
pub fn refuse_old_windows(quiet: bool) -> Option<ExitCode> {
	#[cfg(windows)]
	{
		use li_engine::{Machine, real::RealMachine};
		let build = RealMachine::from_environment().registry_value(
			r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion",
			"CurrentBuildNumber",
		);
		if too_old(build.as_deref()) {
			eprintln!("{NEEDS_WINDOWS}");
			if !quiet {
				li_engine::real_windows::show_message("Setup", NEEDS_WINDOWS);
			}
			return Some(ExitCode::FAILURE);
		}
	}
	#[cfg(not(windows))]
	let _ = quiet;
	None
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn builds_before_1809_are_too_old() {
		for old in ["7601", "9600", "14393", "16299", "17134", "17762"] {
			assert!(too_old(Some(old)), "{old}");
		}
		for new in ["17763", "19045", "22631", "26100", " 17763 "] {
			assert!(!too_old(Some(new)), "{new}");
		}
		assert!(!too_old(None));
		assert!(!too_old(Some("unknown")));
	}
}
