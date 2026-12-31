// The folders a product writes for a person, and their removal at an uninstall that asks for it.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A lost saved game cannot be given back, so every doubt keeps the files: a folder is removed
//! only when its path is plainly one program's own, under the person's own settings folders, and
//! one folder that is not withholds them all. "Cannot tell" is never read as "no".
//!
//! Nothing here reads the environment once a [`Profile`] exists, and nothing is journalled.

use std::path::{Path, PathBuf};

mod judge;
mod list;
mod remove;
#[cfg(all(test, unix))]
mod tests;

pub use judge::*;
pub use list::*;
pub use remove::*;

/// The marker a made-up home carries. A test build looks at no home without it.
pub const TEST_HOME_MARKER: &str = ".liminal-test-home";

/// Why a folder, and with it the whole removal, is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
	/// The text is not a root followed by plain folder names.
	Path,
	/// A folder that many programs share.
	Shared,
	/// The variable or known folder the root comes from is not usable.
	NoRoot,
	/// Outside the person's own profile.
	Outside,
	/// The folder, or one above it inside the profile, is a link or a junction.
	Link,
	/// Something that is not a folder.
	NotAFolder,
	/// It is, or holds, a folder that is not the product's alone: Documents, a settings folder.
	Known,
	/// It holds the install folder or lies inside it.
	Install,
	/// It could not be read, so what it is cannot be told.
	Unreadable,
	/// Folders lie in it too deeply to be walked.
	Deep,
}

/// Why there is nothing to offer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Withheld {
	/// Administrator or root rights, or a home that belongs to someone else.
	Privileged,
	/// There is no usable home or profile.
	NoHome,
	/// Another installed copy of the product is on record for this person, or may still be there.
	OtherCopy(PathBuf),
	/// The list of the person's copies is missing or cannot be read, or lacks this one, so
	/// whether another copy uses the folders cannot be told.
	NoRecord,
	/// Which disks are mounted where could not be read.
	Mounts,
	/// Where Documents and the other known folders are could not be read in full.
	Folders,
	/// A test build was shown a home without [`TEST_HOME_MARKER`].
	NotATestHome,
	/// The named entry is refused.
	Refused { path: String, why: Refusal },
}

/// Stops a test build at any home that was not made up for it.
fn guard(home: &Path) -> Result<(), Withheld> {
	if cfg!(any(test, feature = "test-guard")) && !home.join(TEST_HOME_MARKER).is_file() {
		return Err(Withheld::NotATestHome);
	}
	Ok(())
}

/// Windows writes a canonical path as `\\?\C:\...`; the plain form is what compares.
fn plain(path: &Path) -> PathBuf {
	match path.to_str().and_then(|p| p.strip_prefix(r"\\?\")) {
		Some(plain) if !plain.starts_with("UNC") => PathBuf::from(plain),
		_ => path.to_owned(),
	}
}
