// Where a named folder lies for this person, and whether it is one that may be offered.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use li_model::DataFolder;

use super::list::{Copies, own_places};
use super::{Refusal, Withheld, guard, plain};

/// Folders that many programs share, whichever root they are under.
const SHARED: &[&str] = &[
	"microsoft",
	"packages",
	"programs",
	"temp",
	"autostart",
	"applications",
	"systemd",
	"fonts",
	"icons",
	"trash",
	"keyrings",
	"flatpak",
	"steam",
	"mime",
	"dconf",
	"gtk-2.0",
	"gtk-3.0",
	"gtk-4.0",
	"liminal",
];

/// How many folders inside one another are walked. A product's settings are a few deep, and a
/// walk without an end would run out of stack after the program is gone.
pub(super) const DEPTH: usize = 64;

/// The usual settings folders. They are nobody's alone, wherever the variables point.
const BASES: &[&str] = &[
	".cache",
	".config",
	".local",
	".local/share",
	".local/state",
	"AppData",
	"AppData/Local",
	"AppData/LocalLow",
	"AppData/Roaming",
];

/// Which of the person's folders a path starts in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Root {
	/// `%APPDATA%` or `$XDG_CONFIG_HOME`.
	Config,
	/// `%LOCALAPPDATA%` or `$XDG_DATA_HOME`.
	Local,
	/// `%LOCALAPPDATA%` or `$XDG_STATE_HOME`.
	State,
}

/// The person's own folders, read once.
#[derive(Debug, Clone)]
pub struct Profile {
	/// The home or profile folder as the system names it.
	pub home: PathBuf,
	/// Where each root lies; `None` when it cannot be trusted.
	pub config: Option<PathBuf>,
	pub local: Option<PathBuf>,
	pub state: Option<PathBuf>,
	/// Documents, Desktop, Downloads and the other folders that are nobody's alone.
	pub known: Vec<PathBuf>,
}

/// A folder that is there, as the confirming page lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
	pub name: String,
	pub path: PathBuf,
	/// The size of the files in it; links are not followed.
	pub bytes: u64,
}

/// The folders a `user-dirs.dirs` names, or `None` when a line of it cannot be understood.
/// Read as bytes: a folder's name need not be text.
#[cfg(unix)]
pub(super) fn user_dirs(home: &Path, text: &[u8]) -> Option<Vec<PathBuf>> {
	use std::ffi::OsStr;
	use std::os::unix::ffi::OsStrExt;

	let mut folders = Vec::new();
	for line in text.split(|b| *b == b'\n') {
		let line = line.trim_ascii();
		if line.is_empty() || line.starts_with(b"#") {
			continue;
		}
		let equals = line.iter().position(|b| *b == b'=')?;
		let (key, value) = (&line[..equals], &line[equals + 1..]);
		if !key.starts_with(b"XDG_") {
			return None;
		}
		let mut quoted = value
			.strip_prefix(b"\"")?
			.strip_suffix(b"\"")?
			.iter()
			.copied();
		let mut value = Vec::new();
		while let Some(byte) = quoted.next() {
			value.push(if byte == b'\\' { quoted.next()? } else { byte });
		}
		let path = |bytes: &[u8]| PathBuf::from(OsStr::from_bytes(bytes));
		match value.strip_prefix(b"$HOME") {
			// The home itself stands for "none".
			Some(b"" | b"/") => {}
			Some(below) => folders.push(home.join(path(below.strip_prefix(b"/")?))),
			None if value.starts_with(b"/") => folders.push(path(&value)),
			None => return None,
		}
	}
	Some(folders)
}

/// Splits `{root}/name/name` and refuses anything else.
pub fn parse(path: &str) -> Result<(Root, Vec<&str>), Refusal> {
	let mut parts = path.split('/');
	let root = match parts.next() {
		Some("{config}") => Root::Config,
		Some("{local}") => Root::Local,
		Some("{state}") => Root::State,
		_ => return Err(Refusal::Path),
	};
	let parts: Vec<&str> = parts.collect();
	let plain = |p: &&str| {
		!p.is_empty()
			&& !p.ends_with(['.', ' '])
			&& !p.contains(|c: char| c.is_control() || "\\:*?\"<>|{}".contains(c))
	};
	// A trailing dot covers "." and "..".
	if parts.is_empty() || !parts.iter().all(plain) {
		return Err(Refusal::Path);
	}
	if SHARED.contains(&parts[0].to_ascii_lowercase().as_str()) {
		return Err(Refusal::Shared);
	}
	// `MICROS~1` is another name Windows gives a folder, so what it names cannot be told.
	let short = |p: &&str| {
		p.split_once('~')
			.is_some_and(|(_, after)| after.starts_with(|c: char| c.is_ascii_digit()))
	};
	if parts.iter().any(short) {
		return Err(Refusal::Path);
	}
	Ok((root, parts))
}

/// Whether `path` is `folder` or lies inside it.
pub(super) fn within(path: &Path, folder: &Path) -> bool {
	path.starts_with(folder)
}

pub(super) fn is_link(meta: &fs::Metadata) -> bool {
	meta.file_type().is_symlink()
}

impl Profile {
	/// The profile of the person running this on Linux and other XDG systems.
	#[cfg(unix)]
	pub fn detect() -> Result<Profile, Withheld> {
		let (home, _) = own_places()?;
		// Unset has a defined meaning; set and empty or relative is not to be guessed at.
		let root = |variable: &str, usual: &str| match std::env::var_os(variable) {
			None => Some(home.join(usual)),
			Some(value) => Some(PathBuf::from(value)).filter(|p| p.is_absolute()),
		};
		let config = root("XDG_CONFIG_HOME", ".config");
		let mut known: Vec<PathBuf> = [
			"Desktop",
			"Documents",
			"Downloads",
			"Music",
			"Pictures",
			"Public",
			"Templates",
			"Videos",
		]
		.iter()
		.map(|d| home.join(d))
		.collect();
		// The names a desktop in another language gave them. The desktop wrote its list where
		// its settings folder was, which a shell can set to something else, so both places are
		// read. No file is an answer; one that cannot be found or read in full is not.
		let set = config.as_ref().ok_or(Withheld::Folders)?;
		let set = set.join("user-dirs.dirs");
		let usual = home.join(".config/user-dirs.dirs");
		let other = (usual != set).then_some(usual);
		for file in [Some(set), other].into_iter().flatten() {
			match fs::read(file) {
				Ok(text) => known.extend(user_dirs(&home, &text).ok_or(Withheld::Folders)?),
				Err(e) if e.kind() == io::ErrorKind::NotFound => {}
				Err(_) => return Err(Withheld::Folders),
			}
		}
		Ok(Profile {
			local: root("XDG_DATA_HOME", ".local/share"),
			state: root("XDG_STATE_HOME", ".local/state"),
			config,
			known,
			home,
		})
	}

	/// Where the roots lie for the person running this on Windows, to say where folders are.
	#[cfg(windows)]
	pub fn detect() -> Result<Profile, Withheld> {
		use windows::Win32::UI::Shell::FOLDERID_RoamingAppData;

		use crate::real_windows::known_folder;

		let (home, local) = own_places()?;
		Ok(Profile {
			config: known_folder(&FOLDERID_RoamingAppData),
			state: local.clone(),
			local,
			known: Vec::new(),
			home,
		})
	}

	fn root(&self, root: Root) -> Option<&Path> {
		match root {
			Root::Config => self.config.as_deref(),
			Root::Local => self.local.as_deref(),
			Root::State => self.state.as_deref(),
		}
	}
}

impl Copies {
	/// The list beside a profile already read.
	pub fn of(profile: &Profile) -> Copies {
		let state = if cfg!(windows) {
			profile.state.clone()
		} else {
			Some(profile.home.join(".local/state"))
		};
		Copies {
			home: profile.home.clone(),
			folder: state.map(|s| s.join("liminal/copies")),
		}
	}
}

/// Where one entry really lies, `None` when it is not there.
fn locate(
	profile: &Profile,
	home: &Path,
	install_dir: &Path,
	folder: &DataFolder,
) -> Result<Option<PathBuf>, Refusal> {
	let (root, parts) = parse(&folder.path)?;
	let root = profile.root(root).ok_or(Refusal::NoRoot)?;
	// The root has to be written as something inside the profile: a share, another drive or
	// another person's folder is not.
	let below = root
		.strip_prefix(&profile.home)
		.or_else(|_| root.strip_prefix(home))
		.map_err(|_| Refusal::Outside)?;
	if !below
		.components()
		.all(|c| matches!(c, Component::Normal(_)))
	{
		return Err(Refusal::Outside);
	}
	let path = parts.iter().fold(home.join(below), |p, part| p.join(part));

	// A folder that holds what others keep things in is not one product's.
	let resolved = |p: &Path| match p.strip_prefix(&profile.home) {
		Ok(below) => home.join(below),
		Err(_) => p.to_owned(),
	};
	let roots = [&profile.config, &profile.local, &profile.state];
	// Each as written and as where it leads: Documents may be a link into the named folder.
	let both = |p: &PathBuf| {
		[
			Some(resolved(p)),
			fs::canonicalize(p).ok().map(|c| plain(&c)),
		]
	};
	let known: Vec<PathBuf> = profile.known.iter().flat_map(both).flatten().collect();
	// A settings variable that names the home or a known folder makes every folder there look
	// like settings. A known folder that is the home stands for "none".
	let root = resolved(root);
	if root == home
		|| known.iter().any(|k| *k != home && within(&root, k))
		|| roots
			.into_iter()
			.flatten()
			.flat_map(both)
			.flatten()
			.chain(known.iter().cloned())
			.any(|k| within(&k, &path))
		|| BASES.iter().any(|b| within(&home.join(b), &path))
	{
		return Err(Refusal::Known);
	}
	let install = fs::canonicalize(install_dir).unwrap_or_else(|_| resolved(install_dir));
	// An install folder that is gone already is compared as it was written.
	for install in [install, resolved(install_dir)] {
		if within(&path, &install) || within(&install, &path) {
			return Err(Refusal::Install);
		}
	}

	let mut at = home.to_owned();
	let inside = path.strip_prefix(home).map_err(|_| Refusal::Outside)?;
	for part in inside.components() {
		at.push(part);
		match fs::symlink_metadata(&at) {
			Ok(meta) if is_link(&meta) => return Err(Refusal::Link),
			Ok(meta) if !meta.is_dir() => return Err(Refusal::NotAFolder),
			Ok(_) => {}
			Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
			Err(_) => return Err(Refusal::Unreadable),
		}
	}
	Ok(Some(path))
}

/// The size of the files under `path`, or `None` when folders lie in it too deeply. What
/// cannot be read counts for nothing; it stays at the removal and is named then.
fn size(path: &Path, depth: usize) -> Option<u64> {
	if depth > DEPTH {
		return None;
	}
	let Ok(entries) = fs::read_dir(path) else {
		return Some(0);
	};
	let mut bytes = 0;
	for entry in entries.flatten() {
		bytes += match fs::symlink_metadata(entry.path()) {
			Ok(meta) if is_link(&meta) => 0,
			Ok(meta) if meta.is_dir() => size(&entry.path(), depth + 1)?,
			Ok(meta) => meta.len(),
			Err(_) => 0,
		};
	}
	Some(bytes)
}

/// The entries that the kept project and the receipt both name, text for text: either can drop
/// an entry and neither alone can add one.
pub fn agreed(project: &[DataFolder], receipt: &[DataFolder]) -> Vec<DataFolder> {
	project
		.iter()
		.filter(|entry| receipt.contains(entry))
		.cloned()
		.collect()
}

/// Whether folders are ever removed on a system. Only where it has been tried: elsewhere the
/// uninstall says where they are and leaves them.
pub fn removes_on(os: &str) -> bool {
	os == "linux"
}

/// The named folders that are there, for a page that only says where they are.
pub fn places(profile: &Profile, declared: &[DataFolder]) -> Vec<(String, PathBuf)> {
	declared
		.iter()
		.filter_map(|folder| {
			let (root, parts) = parse(&folder.path).ok()?;
			let path = parts
				.iter()
				.fold(profile.root(root)?.to_owned(), |p, part| p.join(part));
			path.is_dir().then(|| (folder.name.clone(), path))
		})
		.collect()
}

/// The folders of `declared` that are there, or why none may be removed.
pub fn survey(
	profile: &Profile,
	declared: &[DataFolder],
	install_dir: &Path,
) -> Result<Vec<Found>, Withheld> {
	guard(&profile.home)?;
	let home = fs::canonicalize(&profile.home).map_err(|_| Withheld::NoHome)?;
	let home = plain(&home);
	if !mounted::can_see_mounts() {
		return Err(Withheld::Mounts);
	}
	let mut found = Vec::new();
	for folder in declared {
		let refused = |why| Withheld::Refused {
			path: folder.path.clone(),
			why,
		};
		if let Some(path) = locate(profile, &home, install_dir, folder).map_err(refused)? {
			let bytes = size(&path, 0).ok_or_else(|| refused(Refusal::Deep))?;
			found.push(Found {
				name: folder.name.clone(),
				bytes,
				path,
			});
		}
	}
	Ok(found)
}

/// What is mounted where.
#[cfg(unix)]
pub(super) mod mounted {
	use std::ffi::OsStr;
	use std::os::unix::ffi::OsStrExt;
	use std::path::PathBuf;

	/// Where something is mounted, or `None` when the table cannot be read in full: a bind
	/// mount need not change the device number, so there is no other way to see one. Names are
	/// bytes, and the table writes a space, a tab, a line break and a backslash in octal.
	pub(in super::super) fn parse_mounts(table: &[u8]) -> Option<Vec<PathBuf>> {
		table
			.split(|b| *b == b'\n')
			.filter(|line| !line.is_empty())
			.map(|line| {
				let written = line.split(|b| *b == b' ').nth(4)?;
				let mut name = Vec::new();
				let mut rest = written.iter().copied();
				while let Some(byte) = rest.next() {
					if byte != b'\\' {
						name.push(byte);
						continue;
					}
					let mut value = 0u32;
					for _ in 0..3 {
						let digit = rest.next().filter(|d| (b'0'..=b'7').contains(d))?;
						value = value * 8 + u32::from(digit - b'0');
					}
					name.push(u8::try_from(value).ok()?);
				}
				Some(PathBuf::from(OsStr::from_bytes(&name)))
			})
			.collect()
	}

	pub(in super::super) fn mounts() -> Option<Vec<PathBuf>> {
		parse_mounts(&std::fs::read("/proc/self/mountinfo").ok()?).filter(|m| !m.is_empty())
	}

	pub(in super::super) fn can_see_mounts() -> bool {
		mounts().is_some()
	}
}

#[cfg(not(unix))]
pub(super) mod mounted {
	pub(in super::super) fn can_see_mounts() -> bool {
		false
	}
}
