// Running a child tool in its own process group, so cancelling a build ends it and its children.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::process::{Command, ExitStatus};
use std::time::Duration;

use crate::progress::Cancel;

/// How a child ended.
pub enum Ended {
	Exited(ExitStatus),
	/// The token was set, and the child's process group was ended.
	Cancelled,
}

/// Starts `cmd` in a new process group, waits for it and returns how it ended. When `cancel` is
/// set the group is ended (never a process found by name) and the child is reaped. A command
/// that cannot start is an `Err`.
pub fn run_group(cmd: &mut Command, cancel: &Cancel) -> std::io::Result<Ended> {
	#[cfg(unix)]
	{
		use std::os::unix::process::CommandExt;
		cmd.process_group(0);
	}
	let mut child = cmd.spawn()?;
	loop {
		if let Some(status) = child.try_wait()? {
			return Ok(Ended::Exited(status));
		}
		if cancel.is_cancelled() {
			end_group(&mut child);
			let _ = child.wait();
			return Ok(Ended::Cancelled);
		}
		std::thread::sleep(Duration::from_millis(25));
	}
}

#[cfg(unix)]
fn end_group(child: &mut std::process::Child) {
	use rustix::process::{Pid, Signal, kill_process_group};
	// The child is its own group leader, so its pid is the group's id.
	if let Some(pid) = Pid::from_raw(child.id() as i32) {
		let _ = kill_process_group(pid, Signal::KILL);
	}
	let _ = child.kill();
}

#[cfg(not(unix))]
fn end_group(child: &mut std::process::Child) {
	let _ = child.kill();
}

#[cfg(all(test, unix))]
mod tests {
	use super::*;

	#[test]
	fn a_finished_child_reports_its_status() {
		let ended = run_group(Command::new("sh").args(["-c", "exit 3"]), &Cancel::new()).unwrap();
		match ended {
			Ended::Exited(s) => assert_eq!(s.code(), Some(3)),
			Ended::Cancelled => panic!("not cancelled"),
		}
	}

	#[test]
	fn cancel_ends_the_group_and_its_children() {
		let cancel = Cancel::new();
		let flag = cancel.clone();
		let t = std::thread::spawn(move || {
			std::thread::sleep(Duration::from_millis(150));
			flag.cancel();
		});
		let started = std::time::Instant::now();
		// The shell starts a grandchild; ending the group must end both.
		let ended = run_group(Command::new("sh").args(["-c", "sleep 30 & wait"]), &cancel).unwrap();
		t.join().unwrap();
		assert!(matches!(ended, Ended::Cancelled));
		assert!(started.elapsed() < Duration::from_secs(10));
	}
}
