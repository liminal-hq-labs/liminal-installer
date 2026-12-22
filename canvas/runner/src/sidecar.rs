// The files a setup carries for the program: its icon, the theme's colour overrides and the notices.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A one-file setup carries `setup.ico`, `theme-light.json`, `theme-dark.json` and `NOTICE.txt`
//! (`li-build`'s canvas pack). The composite unpacks them beside the program; the raw setup keeps
//! them in the pack appended to the program. An install keeps them with its copy of the program in
//! `.liminal/runner/`, so a repair or an uninstall looks the same. None is required.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use li_canvas_view::{Overrides, ThemeFile};
use li_runner::{appended, stash};

/// The files carried into an install.
pub const FILES: [&str; 4] = [
	"setup.ico",
	"theme-light.json",
	"theme-dark.json",
	"NOTICE.txt",
];

/// What was found, held in memory: the folders a setup runs from do not outlive it.
#[derive(Clone, Debug, Default)]
pub struct Sidecars(BTreeMap<&'static str, Vec<u8>>);

impl Sidecars {
	/// Each file from the first place that has it: beside the program, in the pack appended to it,
	/// then the install's kept runner (a temporary uninstall copy has only the program).
	pub fn load(install_dir: Option<&Path>) -> Sidecars {
		let exe = std::env::current_exe().ok();
		let mut out = Sidecars::default();
		if let Some(folder) = exe.as_deref().and_then(Path::parent) {
			out.read_from(folder);
		}
		if let Some(exe) = &exe {
			out.read_appended(exe);
		}
		if let Some(dir) = install_dir {
			out.read_from(&stash::dir(dir));
		}
		out
	}

	fn read_from(&mut self, folder: &Path) {
		for name in FILES {
			if !self.0.contains_key(name)
				&& let Ok(bytes) = std::fs::read(folder.join(name))
			{
				self.0.insert(name, bytes);
			}
		}
	}

	/// The raw one-file setup: the pack is read into a folder that goes again at once, so nothing is
	/// left behind however the run ends.
	fn read_appended(&mut self, exe: &Path) {
		let Some(located) = appended::locate(exe) else {
			return;
		};
		let read = tempfile::tempdir()
			.map_err(|error| error.to_string())
			.and_then(|dir| {
				appended::unpack(exe, located, dir.path()).map_err(|error| error.to_string())?;
				self.read_from(dir.path());
				Ok(())
			});
		if let Err(error) = read {
			eprintln!("liminal-canvas: {error}");
		}
	}

	/// The theme's override files. A file that cannot be read as one is left out, with a line on
	/// standard error: setup still opens.
	pub fn overrides(&self) -> Overrides {
		let read = |name: &str| {
			ThemeFile::parse(self.0.get(name)?)
				.map_err(|error| eprintln!("liminal-canvas: {name}: {error}"))
				.ok()
		};
		Overrides {
			light: read("theme-light.json"),
			dark: read("theme-dark.json"),
		}
	}

	/// The product's icon, if the setup carries one that can be read.
	pub fn icon(&self) -> Option<crate::ico::Image> {
		crate::ico::decode(self.0.get("setup.ico")?)
	}

	/// Writes what was found into `install_dir`'s kept runner, when the install has one.
	pub fn keep(&self, install_dir: &Path) {
		let dest: PathBuf = stash::dir(install_dir);
		if !dest.is_dir() {
			return;
		}
		for (name, bytes) in &self.0 {
			let to = dest.join(name);
			if std::fs::read(&to).is_ok_and(|held| held == *bytes) {
				continue;
			}
			let _ = stash::make_writable(&to);
			if let Err(error) = std::fs::write(&to, bytes) {
				eprintln!("liminal-canvas: {}: {error}", to.display());
			}
		}
	}
}
