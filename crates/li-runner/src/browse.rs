// What a folder chooser's answer stands for: the folder picked plus the product's own folder.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The rule behind Browse in the web runner, the WinUI 3 shell and the canvas window. A folder typed
//! by hand is used as typed and never goes through here. The classic Win32 setup applies the same
//! rule in `li_retro::gui::with_product_folder`, which is `no_std` and has only Windows paths.

use std::path::{Path, PathBuf};

/// The install folder a chooser's answer stands for: the folder picked plus the product's own folder
/// name (the last part of the default install folder), so a pick of `Apps` does not spill the
/// product's files into it. A pick that already ends with that name is kept (any case on Windows),
/// and so is any pick when the default folder has no name, such as a drive's root.
pub fn with_product_folder(picked: PathBuf, default_dir: &str) -> PathBuf {
	let Some(name) = Path::new(default_dir).file_name() else {
		return picked;
	};
	let same = picked.file_name().is_some_and(|last| {
		if cfg!(windows) {
			last.eq_ignore_ascii_case(name)
		} else {
			last == name
		}
	});
	if same { picked } else { picked.join(name) }
}

#[cfg(test)]
mod tests {
	use super::*;

	fn add(picked: &Path, default_dir: &Path) -> PathBuf {
		with_product_folder(picked.to_path_buf(), &default_dir.to_string_lossy())
	}

	#[test]
	fn the_product_folder_is_added_once() {
		let default = Path::new("opt").join("Fizz");
		let games = Path::new("srv").join("games");
		assert_eq!(add(&games, &default), games.join("Fizz"));
		assert_eq!(add(&games.join("Fizz"), &default), games.join("Fizz"));
		// A trailing separator does not hide the name.
		let trailing = games.join("Fizz").join("");
		assert_eq!(add(&trailing, &default), games.join("Fizz"));
	}

	#[test]
	fn a_default_with_no_name_adds_nothing() {
		let games = Path::new("srv").join("games");
		assert_eq!(add(&games, Path::new("")), games);
		assert_eq!(add(&games, Path::new("/")), games);
	}

	#[cfg(not(windows))]
	#[test]
	fn names_differ_by_case_outside_windows() {
		assert_eq!(
			with_product_folder("/srv/fizz".into(), "/opt/Fizz"),
			PathBuf::from("/srv/fizz/Fizz")
		);
	}

	#[cfg(windows)]
	#[test]
	fn windows_drives_and_any_case() {
		const DEFAULT: &str = r"C:\Program Files\Lieutenant Fizz";
		let add = |picked: &str| with_product_folder(picked.into(), DEFAULT);
		assert_eq!(add(r"D:\"), PathBuf::from(r"D:\Lieutenant Fizz"));
		assert_eq!(add(r"D:\Games"), PathBuf::from(r"D:\Games\Lieutenant Fizz"));
		assert_eq!(
			add(r"D:\Games\lieutenant fizz"),
			PathBuf::from(r"D:\Games\lieutenant fizz")
		);
	}
}
