// The one error type: every refusal and every damaged input is a variant, never a panic.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use thiserror::Error;

/// Why a stamp, a parse or a read failed.
///
/// Every input this crate reads (an `.ico`, a PE or an NE file, a resource tree) may be damaged
/// or hostile; each problem is one of these, with the offset or value that showed it where that
/// helps. Nothing in the crate panics on bad input.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum Error {
	/// The input ends before a structure it promises.
	#[error("{what} is cut short: needs {need} bytes at offset {offset}, the file has {len}")]
	Truncated {
		what: &'static str,
		offset: u64,
		need: u64,
		len: u64,
	},
	/// The input is larger than this crate will read.
	#[error("{what} is {len} bytes; the limit is {limit}")]
	TooLarge {
		what: &'static str,
		len: u64,
		limit: u64,
	},

	// --- `.ico` files ---
	/// Not an icon file: the header's reserved or type field is wrong.
	#[error("not an icon file: {0}")]
	NotIcon(&'static str),
	/// An icon file with no images.
	#[error("the icon file has no images")]
	NoImages,
	/// An image in an icon file is malformed or not a kind this crate understands.
	#[error("icon image {index}: {reason}")]
	BadImage { index: usize, reason: &'static str },

	// --- Resource sets and their pieces ---
	/// A string for the version block is unusable.
	#[error("version string {key}: {reason}")]
	BadVersionString {
		key: &'static str,
		reason: &'static str,
	},
	/// A resource set cannot be written: too many entries or too much data.
	#[error("resource set: {0}")]
	BadResourceSet(&'static str),

	// --- PE files ---
	/// Not a PE file: no `MZ` or no `PE\0\0` where the header says.
	#[error("not a PE file: {0}")]
	NotPe(&'static str),
	/// A PE32+ (64-bit) image where only PE32 is read.
	#[error("the file is PE32+ (64-bit), which is not looked into for an icon")]
	Pe32Plus,
	/// A machine that is not supported, or one that does not go with the format of the file.
	#[error("machine {0:#06x} is not one read here: PE32 is read for i386, PE32+ for x86-64")]
	UnsupportedMachine(u16),
	/// A header field is out of range or contradicts another.
	#[error("bad PE header: {0}")]
	BadPeHeader(&'static str),
	/// A section header is out of range or overlaps another section.
	#[error("section {index}: {reason}")]
	BadSection { index: usize, reason: &'static str },
	/// Bytes after the last section's raw data (an overlay); Windows never maps them, and a new
	/// last section would be written over them.
	#[error("{len} bytes of data follow the last section (an overlay)")]
	Overlay { len: u64 },
	/// An Authenticode signature (the security directory is set); stamping would break it.
	#[error("the file is signed; stamping would invalidate the signature")]
	Signed,
	/// No room in the header area for one more section header.
	#[error(
		"no room for another section header (the table ends at {table_end:#x}, the first section's data starts at {limit:#x})"
	)]
	NoHeaderRoom { table_end: u64, limit: u64 },
	/// A resource section that is not the last section, or a resource directory that points
	/// anywhere but the start of the last section.
	#[error("the resources are not in a last `.rsrc` section: {0}")]
	ResourcesNotLast(&'static str),
	/// Another data directory points into the resource section that would be replaced.
	#[error("data directory {0} points into the resource section")]
	DirectoryInResources(usize),

	// --- Resource trees (reading) ---
	/// A resource directory or data entry is malformed.
	#[error("bad resource tree: {0}")]
	BadResourceTree(&'static str),
	/// A version block is malformed.
	#[error("bad version block: {0}")]
	BadVersionBlock(&'static str),

	// --- NE files ---
	/// Not an NE file: no `MZ` or no `NE` where the header says.
	#[error("not an NE file: {0}")]
	NotNe(&'static str),
	/// The NE resource table is malformed.
	#[error("bad NE resource table: {0}")]
	BadNeResources(&'static str),
	/// The NE file has no resource of that type and id.
	#[error("no {kind} resource with id {id}")]
	NoSuchResource { kind: &'static str, id: u16 },
	/// The image in place, or the one replacing it, is not a 32 by 32, 16-colour icon image of
	/// the same length.
	#[error("icon {id}: {reason}")]
	IconSlotMismatch { id: u16, reason: &'static str },
}

/// The crate's result type.
pub type Result<T> = core::result::Result<T, Error>;
