// A failed run in words for the person at the screen.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Each message says what happened, what is still as it was and what to do now. The engine's own
//! words follow on a line of their own where they are the only thing that says which file or why.

use std::io::ErrorKind;

use li_engine::EngineError;

const UNDONE: &str = "Every change was undone, so everything is as it was.";
const UNTOUCHED: &str = "Nothing was changed.";

/// A number of bytes as sizes are read: whole megabytes, or gigabytes with one decimal. `up`
/// rounds up, for what is needed; what is there rounds down, so the two never look enough.
pub fn size(bytes: u64, up: bool) -> String {
	const MB: u64 = 1 << 20;
	const GB: u64 = 1 << 30;
	let round = |unit: u64| {
		if up {
			bytes.div_ceil(unit)
		} else {
			bytes / unit
		}
	};
	if bytes >= GB {
		let tenths = if up {
			(u128::from(bytes) * 10).div_ceil(u128::from(GB))
		} else {
			u128::from(bytes) * 10 / u128::from(GB)
		};
		format!("{}.{} GB", tenths / 10, tenths % 10)
	} else {
		format!("{} MB", round(MB))
	}
}

fn in_use(product: &str, state: &str, path: &std::path::Path) -> String {
	format!(
		"{product} is still running, or another program has one of its files open. {state} Close it and try again.\nFile: {}",
		path.display()
	)
}

/// What to show when `error` stopped a run of `product`.
pub fn failure(error: &EngineError, product: &str) -> String {
	match error {
		EngineError::InUse { path, .. } => in_use(product, UNTOUCHED, path),
		EngineError::InsufficientSpace { need, have } => format!(
			"There is not enough free space: {} are needed and {} are free. {UNTOUCHED} Free some space and try again.",
			size(*need, true),
			size(*have, false)
		),
		EngineError::RolledBack(cause) => match &**cause {
			EngineError::InUse { path, .. } => in_use(product, UNDONE, path),
			EngineError::Io { source, .. } if source.kind() == ErrorKind::StorageFull => {
				format!("The disk is full. {UNDONE} Free some space and try again.\n{cause}")
			}
			_ => format!("Something went wrong. {UNDONE} You can try again.\n{cause}"),
		},
		EngineError::RollbackFailed { cause, rollback } => format!(
			"Something went wrong and not every change could be undone, so {product} may not work as it is. Close {product} and other programs, then try again: what was left over is put right first.\n{cause}; {}",
			rollback.join("; ")
		),
		other => other.to_string(),
	}
}

#[cfg(test)]
mod tests {
	use std::io;
	use std::path::PathBuf;

	use super::*;

	#[test]
	fn sizes_read_as_sizes() {
		assert_eq!(size(1, true), "1 MB");
		assert_eq!(size(240 << 20, false), "240 MB");
		assert_eq!(size(3 << 29, true), "1.5 GB");
		// What is needed and what is there, a byte apart, do not read the same way round.
		assert_eq!(size((2 << 30) + 1, true), "2.1 GB");
		assert_eq!(size((2 << 30) - 1, false), "1.9 GB");
		assert!(size(u64::MAX, true).ends_with(" GB"));
	}

	fn held() -> EngineError {
		EngineError::InUse {
			path: PathBuf::from("game.exe"),
			source: io::Error::other("sharing violation"),
		}
	}

	#[test]
	fn says_that_nothing_changed_only_when_nothing_did() {
		let before = failure(&held(), "Sample");
		assert!(
			before.contains("Nothing was changed. Close it and try again."),
			"{before}"
		);
		let after = failure(&EngineError::RolledBack(Box::new(held())), "Sample");
		assert!(
			after.contains(UNDONE) && !after.contains(UNTOUCHED),
			"{after}"
		);
		let failed = failure(
			&EngineError::RollbackFailed {
				cause: Box::new(held()),
				rollback: vec!["game.exe: denied".into()],
			},
			"Sample",
		);
		assert!(
			!failed.contains(UNDONE) && !failed.contains(UNTOUCHED),
			"{failed}"
		);
		assert!(failed.contains("game.exe: denied"), "{failed}");
		let other = failure(&EngineError::Other("odd".into()), "Sample");
		assert_eq!(other, "odd");
	}

	#[test]
	fn space_is_given_in_sizes() {
		let text = failure(
			&EngineError::InsufficientSpace {
				need: 300 << 20,
				have: 10 << 20,
			},
			"Sample",
		);
		assert!(
			text.contains("300 MB are needed and 10 MB are free"),
			"{text}"
		);
	}
}
