// The list of a person's copies of a product, so that one copy's uninstall knows of the others.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use super::{Withheld, guard, plain};

/// Where the person's copies are listed: a fixed place in their profile, which no variable
/// moves, so two installs cannot keep two lists.
#[derive(Debug, Clone)]
pub struct Copies {
	pub(super) home: PathBuf,
	pub(super) folder: Option<PathBuf>,
}

impl Copies {
	/// The list of the person running this. It asks less than [`Profile::detect`]: a copy is
	/// noted even where the known folders cannot be read.
	pub fn detect() -> Result<Copies, Withheld> {
		let (home, state) = own_places()?;
		Ok(Copies {
			home,
			folder: state.map(|s| s.join("liminal/copies")),
		})
	}

	/// Where the lists are, to name it to a person.
	pub fn folder(&self) -> Option<&Path> {
		self.folder.as_deref()
	}

	/// A file name for any product id; `None` when there is no state folder or the name would
	/// be too long.
	fn list(&self, product: &str) -> Option<PathBuf> {
		let mut name = String::new();
		for byte in product.bytes() {
			if byte.is_ascii_alphanumeric()
				|| b"-_".contains(&byte)
				|| byte == b'.' && !name.is_empty()
			{
				name.push(char::from(byte));
			} else {
				name.push_str(&format!("%{byte:02x}"));
			}
		}
		let folder = self.folder.as_ref()?;
		(!name.is_empty() && name.len() <= 200).then(|| folder.join(name))
	}
}

/// The home and where the list's folder goes, for the person running this.
#[cfg(unix)]
pub(super) fn own_places() -> Result<(PathBuf, Option<PathBuf>), Withheld> {
	use std::os::unix::fs::MetadataExt;

	let user = rustix::process::geteuid();
	if user.is_root() || std::env::var_os("SUDO_USER").is_some() {
		return Err(Withheld::Privileged);
	}
	let home = std::env::var_os("HOME")
		.map(PathBuf::from)
		.filter(|p| p.is_absolute())
		.ok_or(Withheld::NoHome)?;
	guard(&home)?;
	let meta = fs::metadata(&home).map_err(|_| Withheld::NoHome)?;
	if meta.uid() != user.as_raw() {
		return Err(Withheld::Privileged);
	}
	let state = home.join(".local/state");
	Ok((home, Some(state)))
}

#[cfg(windows)]
pub(super) fn own_places() -> Result<(PathBuf, Option<PathBuf>), Withheld> {
	use windows::Win32::UI::Shell::{FOLDERID_LocalAppData, FOLDERID_Profile};

	use crate::real_windows::known_folder;

	// An elevated run may be another person's: whose folders it would see is not certain.
	if crate::real_windows::is_elevated() {
		return Err(Withheld::Privileged);
	}
	let home = known_folder(&FOLDERID_Profile).ok_or(Withheld::NoHome)?;
	guard(&home)?;
	Ok((home, known_folder(&FOLDERID_LocalAppData)))
}

/// The text a folder is listed as: where the part of it that is there leads, and the rest as
/// written, so it reads the same before the folder is made and after it is gone.
pub fn listed_as(install_dir: &Path) -> Option<String> {
	let path = install_dir
		.ancestors()
		.find_map(|there| {
			let real = plain(&fs::canonicalize(there).ok()?);
			let rest = install_dir.strip_prefix(there).ok()?;
			Some(if rest.as_os_str().is_empty() {
				real
			} else {
				real.join(rest)
			})
		})
		.unwrap_or_else(|| install_dir.to_owned());
	path.to_str()
		.filter(|p| !p.contains(['\n', '\r']))
		.map(str::to_owned)
}

/// Written where a list was found damaged: a copy nobody can name, so none is ever the only
/// one while the line stands.
const UNKNOWN_COPY: &str = "?";

/// The lines of a list as it was last written whole, or `None` for one that is empty, cut short
/// or not text.
fn whole(bytes: Vec<u8>) -> Option<String> {
	String::from_utf8(bytes)
		.ok()
		.filter(|text| text.ends_with('\n'))
}

/// How long a run waits for another to be done with a list.
const LOCK_WAIT: Duration = Duration::from_secs(5);

/// Holds the list against every other run until dropped. The system lets go of it when its
/// process ends, however that happens, so a dead one blocks nobody. The empty file stays:
/// removing it would let two runs hold two locks.
fn lock(list: &Path) -> io::Result<fs::File> {
	if let Some(parent) = list.parent() {
		fs::create_dir_all(parent)?;
	}
	let mut beside = list.as_os_str().to_owned();
	beside.push("~lock");
	let file = fs::OpenOptions::new()
		.write(true)
		.create(true)
		.truncate(false)
		.open(beside)?;
	let from = Instant::now();
	loop {
		match file.try_lock() {
			Ok(()) => return Ok(file),
			Err(fs::TryLockError::WouldBlock) if from.elapsed() < LOCK_WAIT => {
				thread::sleep(Duration::from_millis(20));
			}
			Err(fs::TryLockError::WouldBlock) => return Err(io::ErrorKind::TimedOut.into()),
			Err(fs::TryLockError::Error(e)) => return Err(e),
		}
	}
}

/// Writes a new file beside the list and renames it over, so the list is the old one or the new
/// one and never a part of either.
fn write_list(list: &Path, text: &str) -> io::Result<()> {
	use std::io::Write;

	// `~` is in no list's name, and the lock is held, so this name is this run's alone.
	let mut beside = list.as_os_str().to_owned();
	beside.push("~");
	let mut file = fs::File::create(&beside)?;
	file.write_all(text.as_bytes())?;
	file.sync_all()?;
	drop(file);
	fs::rename(&beside, list)
}

/// Notes that `product` is going to `install_dir`, before anything is put there, so that an
/// uninstall of another copy knows of it. Returns whether the line is new.
pub fn note_copy(copies: &Copies, product: &str, install_dir: &Path) -> io::Result<bool> {
	if guard(&copies.home).is_err() {
		return Ok(false);
	}
	let unfit = |why| io::Error::new(io::ErrorKind::Unsupported, why);
	let list = copies
		.list(product)
		.ok_or_else(|| unfit("no list can be kept"))?;
	let dir = listed_as(install_dir).ok_or_else(|| unfit("the folder cannot be listed"))?;
	let _held = lock(&list)?;
	let old = match fs::read(&list) {
		Ok(bytes) => whole(bytes).unwrap_or_else(|| format!("{UNKNOWN_COPY}\n")),
		Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
		Err(e) => return Err(e),
	};
	if old.lines().any(|line| line == dir) {
		return Ok(false);
	}
	write_list(&list, &format!("{old}{dir}\n"))?;
	Ok(true)
}

/// Takes a removed copy, as [`listed_as`] names it, off the list, and the list away with the
/// last one. Its lock file stays. A damaged list is left as it is.
pub fn forget_copy(copies: &Copies, product: &str, listed: &str) -> io::Result<()> {
	if guard(&copies.home).is_err() {
		return Ok(());
	}
	let Some(list) = copies.list(product) else {
		return Ok(());
	};
	// No list, nothing to take off, and no folders to make for a lock.
	if !list.try_exists()? {
		return Ok(());
	}
	let _held = lock(&list)?;
	let old = match fs::read(&list) {
		Ok(bytes) => whole(bytes),
		Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
		Err(e) => return Err(e),
	};
	let Some(old) = old else {
		return Ok(());
	};
	let left: String = old
		.lines()
		.filter(|line| *line != listed)
		.map(|line| format!("{line}\n"))
		.collect();
	if !left.is_empty() {
		return write_list(&list, &left);
	}
	fs::remove_file(&list)
}

/// Whether the list shows `install_dir` to be the person's only copy of `product`. Every other
/// line counts, unless its folder now holds another product: a copy on a disk that is not
/// plugged in and a receipt that cannot be understood may both be a copy.
pub fn alone(copies: &Copies, product: &str, install_dir: &Path) -> Result<(), Withheld> {
	guard(&copies.home)?;
	let list = copies.list(product).ok_or(Withheld::NoRecord)?;
	if !matches!(list.try_exists(), Ok(true)) {
		return Err(Withheld::NoRecord);
	}
	let _held = lock(&list).map_err(|_| Withheld::NoRecord)?;
	let list = fs::read(list)
		.ok()
		.and_then(whole)
		.ok_or(Withheld::NoRecord)?;
	let here = listed_as(install_dir).ok_or(Withheld::NoRecord)?;
	if !list.lines().any(|line| line == here) {
		return Err(Withheld::NoRecord);
	}
	for dir in list.lines().filter(|line| *line != here) {
		let dir = Path::new(dir);
		if !dir.is_absolute() {
			return Err(Withheld::NoRecord);
		}
		let elsewhere = fs::read(dir.join(li_model::Receipt::PATH))
			.ok()
			.and_then(|bytes| serde_json::from_slice::<li_model::Receipt>(&bytes).ok())
			.is_some_and(|receipt| receipt.product != product);
		if !elsewhere {
			return Err(Withheld::OtherCopy(dir.to_owned()));
		}
	}
	Ok(())
}

#[cfg(all(test, unix))]
mod tests {
	use std::path::PathBuf;

	use super::super::TEST_HOME_MARKER;
	use super::*;

	/// A made-up home and a folder for one copy in it.
	struct Home {
		dir: tempfile::TempDir,
		install: PathBuf,
	}

	fn home() -> Home {
		let dir = tempfile::tempdir().unwrap();
		fs::write(dir.path().join(TEST_HOME_MARKER), "").unwrap();
		let install = dir.path().canonicalize().unwrap().join("game");
		Home { dir, install }
	}

	impl Home {
		fn path(&self, below: &str) -> PathBuf {
			self.dir.path().canonicalize().unwrap().join(below)
		}

		fn copies(&self) -> Copies {
			Copies {
				home: self.path(""),
				folder: Some(self.path(".local/state/liminal/copies")),
			}
		}
	}

	fn write(path: &std::path::Path, text: &str) {
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(path, text).unwrap();
	}

	#[test]
	fn a_list_of_copies_that_leaves_any_doubt_withholds() {
		let h = home();
		let other = h.path("other");
		write(
			&other.join(li_model::Receipt::PATH),
			r#"{ "version": 1, "product": "a game", "installed": "1", "scope": "user",
				"target": "t", "components": [], "operations": [] }"#,
		);
		fs::create_dir_all(&h.install).unwrap();
		let copies = h.copies();
		let ask = || alone(&copies, "a game", &h.install);
		assert_eq!(ask(), Err(Withheld::NoRecord), "no list");
		note_copy(&copies, "a game", &other).unwrap();
		assert_eq!(ask(), Err(Withheld::NoRecord), "this copy not on it");
		note_copy(&copies, "a game", &h.install).unwrap();
		let counted = Err(Withheld::OtherCopy(other.clone()));
		assert_eq!(ask(), counted);
		fs::write(other.join(li_model::Receipt::PATH), "{ \"version\": 2 }").unwrap();
		assert_eq!(ask(), counted, "a receipt from another time");

		let list = copies.list("a game").unwrap();
		let good = fs::read(&list).unwrap();
		for damaged in [&good[..good.len() - 3], b"", b"/caf\xe9\n"] {
			fs::write(&list, damaged).unwrap();
			assert_eq!(ask(), Err(Withheld::NoRecord), "{damaged:?}");
			// The next install does not make the list look complete.
			note_copy(&copies, "a game", &h.install).unwrap();
			assert_eq!(ask(), Err(Withheld::NoRecord), "{damaged:?}");
		}

		fs::write(&list, good).unwrap();
		forget_copy(&copies, "a game", &listed_as(&other).unwrap()).unwrap();
		assert_eq!(ask(), Ok(()));
		forget_copy(&copies, "a game", &listed_as(&h.install).unwrap()).unwrap();
		assert!(!list.exists());
	}

	#[test]
	fn two_setups_at_once_both_end_up_on_the_list() {
		let h = home();
		let copies = h.copies();
		for round in 0..200u64 {
			let product = format!("game{round}");
			let gate = std::sync::Barrier::new(2);
			let dirs = [h.path("one"), h.path("two")];
			std::thread::scope(|s| {
				for (dir, late) in dirs.iter().zip([0, round % 40 * 25]) {
					let (copies, product, gate) = (&copies, &product, &gate);
					s.spawn(move || {
						gate.wait();
						std::thread::sleep(std::time::Duration::from_micros(late));
						note_copy(copies, product, dir).unwrap();
					});
				}
			});
			let list = fs::read_to_string(copies.list(&product).unwrap()).unwrap();
			assert_eq!(list.lines().count(), 2, "round {round}: {list:?}");
		}
	}

	#[test]
	fn a_list_another_run_holds_is_not_sure_until_it_lets_go() {
		let h = home();
		let copies = h.copies();
		fs::create_dir_all(&h.install).unwrap();
		note_copy(&copies, "a game", &h.install).unwrap();
		let mut held = copies.list("a game").unwrap().into_os_string();
		held.push("~lock");
		let held = fs::OpenOptions::new()
			.write(true)
			.create(true)
			.truncate(false)
			.open(held)
			.unwrap();
		held.lock().unwrap();
		assert_eq!(
			alone(&copies, "a game", &h.install),
			Err(Withheld::NoRecord)
		);
		assert!(note_copy(&copies, "a game", &h.path("other")).is_err());
		// A process that dies lets go the same way, and its file is in nobody's way.
		drop(held);
		assert_eq!(alone(&copies, "a game", &h.install), Ok(()));
	}
}
