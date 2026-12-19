// What a build reports while it runs, and the token that stops it.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;

use crate::build::BuildError;

/// The stage of a build a [`Progress`] report is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum Phase {
	/// The checks that a build refuses on.
	Check,
	/// Compiling the project for a retro runtime.
	Compile,
	/// Packing the payload.
	Pack,
	/// Finding or building the runtime's `SETUP.EXE` or the web runner.
	Runtime,
	/// Writing files.
	Write,
	/// Making one output: a package, a zip, a floppy image.
	Package,
}

impl Phase {
	/// The stage's name as a log line starts with it.
	pub fn name(self) -> &'static str {
		match self {
			Phase::Check => "check",
			Phase::Compile => "compile",
			Phase::Pack => "pack",
			Phase::Runtime => "runtime",
			Phase::Write => "write",
			Phase::Package => "package",
		}
	}
}

/// Receives what a build is doing. A caller that does not care passes [`NoProgress`]. The
/// methods take `&self` so one reporter can be shared with a worker thread.
pub trait Progress: Send + Sync {
	/// A stage began. `item` names what it is working on (an output, a file), or is empty.
	fn phase(&self, phase: Phase, item: &str);
	/// Bytes done and, where known, the total, for the current item.
	fn bytes(&self, _done: u64, _total: Option<u64>) {}
	/// A line for the log.
	fn log(&self, _line: &str) {}
}

/// A [`Progress`] that ignores everything.
pub struct NoProgress;

impl Progress for NoProgress {
	fn phase(&self, _phase: Phase, _item: &str) {}
}

/// A token that stops a build. Clones share one flag: a build checks it between phases and
/// between files, and ends the process group of a child tool when it is set.
#[derive(Debug, Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
	pub fn new() -> Cancel {
		Cancel::default()
	}

	pub fn cancel(&self) {
		self.0.store(true, Ordering::SeqCst);
	}

	pub fn is_cancelled(&self) -> bool {
		self.0.load(Ordering::SeqCst)
	}

	/// `Err(BuildError::Cancelled)` once the token is set.
	pub fn check(&self) -> Result<(), BuildError> {
		if self.is_cancelled() {
			Err(BuildError::Cancelled)
		} else {
			Ok(())
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn clones_share_the_flag() {
		let a = Cancel::new();
		let b = a.clone();
		assert!(b.check().is_ok());
		a.cancel();
		assert!(matches!(b.check(), Err(BuildError::Cancelled)));
	}
}
