// The removal of folders already judged, by handle, never through a link or a mount.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::fs;
use std::path::{Path, PathBuf};

use li_model::DataFolder;

use super::judge::{Found, Profile, survey};

/// Something that could not be removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stayed {
	pub path: PathBuf,
	pub why: String,
}

/// What a removal did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
	/// The folders are gone, but for what is listed.
	Removed { stayed: Vec<Stayed> },
	/// What would have been removed is no longer what was shown, so nothing was.
	Changed,
	/// Something could not be judged before the first removal, so nothing was removed.
	Unsure(String),
}

/// Removes what `shown` lists, when it is still exactly what a survey finds. Nothing is tried
/// twice: what cannot be removed is reported and stays.
pub fn remove(
	profile: &Profile,
	declared: &[DataFolder],
	install_dir: &Path,
	shown: &[Found],
) -> Outcome {
	remove_watched(profile, declared, install_dir, shown, &mut |_| {})
}

/// [`remove`], calling `before` with each folder about to be entered, so a test can change the
/// tree between the listing and the removal.
pub(super) fn remove_watched(
	profile: &Profile,
	declared: &[DataFolder],
	install_dir: &Path,
	shown: &[Found],
	before: &mut dyn FnMut(&Path),
) -> Outcome {
	let paths = |list: &[Found]| list.iter().map(|f| f.path.clone()).collect::<Vec<_>>();
	match survey(profile, declared, install_dir) {
		Ok(now) if paths(&now) == paths(shown) => {}
		_ => return Outcome::Changed,
	}
	let mut stayed = Vec::new();
	let Ok(home) = fs::canonicalize(&profile.home) else {
		return Outcome::Changed;
	};
	let there: Vec<&Path> = shown
		.iter()
		.map(|found| found.path.as_path())
		.filter(|path| fs::symlink_metadata(path).is_ok())
		.collect();
	match sys::remove_trees(&home, &there, &mut stayed, before) {
		Ok(()) => Outcome::Removed { stayed },
		Err(why) => Outcome::Unsure(why),
	}
}

#[cfg(unix)]
mod sys {
	//! Removal by folder handle: every step is taken from the folder already open, never by
	//! looking a whole path up again, so a folder swapped for a link leads nowhere.

	use std::ffi::OsStr;
	use std::os::unix::ffi::OsStrExt;
	use std::path::{Path, PathBuf};

	use rustix::fd::{AsFd, OwnedFd};
	use rustix::fs::{AtFlags, Dir, FileType, Mode, OFlags, openat, statat, unlinkat};
	use rustix::io::Errno;

	use super::Stayed;
	use crate::userdata::judge::{DEPTH, mounted::mounts};

	fn open(parent: impl AsFd, name: &OsStr) -> rustix::io::Result<OwnedFd> {
		openat(
			parent,
			name,
			OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
			Mode::empty(),
		)
	}

	fn stays(stayed: &mut Vec<Stayed>, path: &Path, why: impl ToString) {
		stayed.push(Stayed {
			path: path.to_owned(),
			why: why.to_string(),
		});
	}

	/// Opens every folder that is to go, and only when all of them opened removes any. One
	/// folder may lie inside another and be gone with it.
	pub(super) fn remove_trees(
		home: &Path,
		paths: &[&Path],
		stayed: &mut Vec<Stayed>,
		before: &mut dyn FnMut(&Path),
	) -> Result<(), String> {
		let mounts = mounts().ok_or("which disks are mounted could not be read")?;
		let mut trees = Vec::new();
		for path in paths {
			let unsure = |why: &dyn std::fmt::Display| format!("{}: {why}", path.display());
			let (Ok(below), Some(name)) = (path.strip_prefix(home), path.file_name()) else {
				return Err(unsure(&"not inside the home folder"));
			};
			let open_parent = || -> rustix::io::Result<OwnedFd> {
				let mut at = rustix::fs::open(
					home,
					OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
					Mode::empty(),
				)?;
				for part in below.parent().into_iter().flat_map(Path::components) {
					at = open(&at, part.as_os_str())?;
				}
				Ok(at)
			};
			let parent = open_parent().map_err(|e| unsure(&e))?;
			open(&parent, name).map_err(|e| unsure(&e))?;
			let device = rustix::fs::fstat(&parent).map_err(|e| unsure(&e))?.st_dev;
			trees.push((parent, name, path, device));
		}
		for (parent, name, path, device) in trees {
			before(path);
			let walk = Walk {
				device: Some(device),
				mounts: mounts.clone(),
				depth: 0,
			};
			entry(&parent, name, path, &walk, stayed, before);
		}
		Ok(())
	}

	/// What holds for a whole walk, and how far down it is.
	struct Walk {
		device: Option<u64>,
		mounts: Vec<PathBuf>,
		depth: usize,
	}

	fn entry(
		parent: &OwnedFd,
		name: &OsStr,
		path: &Path,
		walk: &Walk,
		stayed: &mut Vec<Stayed>,
		before: &mut dyn FnMut(&Path),
	) {
		let meta = match statat(parent, name, AtFlags::SYMLINK_NOFOLLOW) {
			Ok(meta) => meta,
			Err(Errno::NOENT) => return,
			Err(e) => return stays(stayed, path, e),
		};
		let kind = FileType::from_raw_mode(meta.st_mode);
		if walk.mounts.iter().any(|m| m == path) || Some(meta.st_dev) != walk.device {
			return stays(stayed, path, "another disk is mounted here");
		}
		if kind != FileType::Directory {
			if kind == FileType::RegularFile && meta.st_mode & 0o200 == 0 {
				return stays(stayed, path, "read-only");
			}
			// A link is removed as the link it is.
			if let Err(e) = unlinkat(parent, name, AtFlags::empty()) {
				stays(stayed, path, e);
			}
			return;
		}
		if walk.depth > DEPTH {
			return stays(stayed, path, "folders lie too deeply in it");
		}
		let below = Walk {
			device: walk.device,
			mounts: walk.mounts.clone(),
			depth: walk.depth + 1,
		};
		before(path);
		let folder = match open(parent, name) {
			Ok(folder) => folder,
			Err(e) => return stays(stayed, path, e),
		};
		let names: Vec<_> = match Dir::read_from(&folder) {
			Ok(entries) => entries
				.filter_map(Result::ok)
				.map(|e| e.file_name().to_bytes().to_vec())
				.filter(|n| n != b"." && n != b"..")
				.collect(),
			Err(e) => return stays(stayed, path, e),
		};
		let already = stayed.len();
		for child in names {
			let child = OsStr::from_bytes(&child);
			entry(&folder, child, &path.join(child), &below, stayed, before);
		}
		match unlinkat(parent, name, AtFlags::REMOVEDIR) {
			Ok(()) => {}
			// Said already, by what is still in it.
			Err(Errno::NOTEMPTY) if stayed.len() > already => {}
			Err(e) => stays(stayed, path, e),
		}
	}
}

#[cfg(not(unix))]
mod sys {
	//! Nothing is removed here: see [`super::removes_on`].

	use std::path::Path;

	use super::Stayed;

	pub(super) fn remove_trees(
		_home: &Path,
		_paths: &[&Path],
		_stayed: &mut Vec<Stayed>,
		_before: &mut dyn FnMut(&Path),
	) -> Result<(), String> {
		Err("deleting them is not offered on this system".to_owned())
	}
}
