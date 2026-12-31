// Tests of what may be offered and what a removal takes.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use li_model::DataFolder;

use super::judge::{mounted, user_dirs};
use super::remove::remove_watched;
use super::*;

/// A made-up home with a settings folder, a saves folder and things that must stay.
struct Home {
	dir: tempfile::TempDir,
	profile: Profile,
	install: PathBuf,
}

fn write(path: &Path, text: &str) {
	fs::create_dir_all(path.parent().unwrap()).unwrap();
	fs::write(path, text).unwrap();
}

fn declared(paths: &[&str]) -> Vec<DataFolder> {
	paths
		.iter()
		.map(|p| DataFolder {
			name: "Data".into(),
			path: (*p).into(),
		})
		.collect()
}

fn home() -> Home {
	let dir = tempfile::tempdir().unwrap();
	let h = fs::canonicalize(dir.path()).unwrap();
	write(&h.join(TEST_HOME_MARKER), "");
	write(&h.join(".config/game/settings.toml"), "volume = 3");
	write(&h.join(".local/state/game/saves/été 🎮.sav"), "level 9");
	write(&h.join(".config/other/keep"), "keep");
	write(&h.join("Documents/letter.txt"), "keep");
	let profile = Profile {
		config: Some(h.join(".config")),
		local: Some(h.join(".local/share")),
		state: Some(h.join(".local/state")),
		known: vec![h.join("Documents"), h.join("Desktop")],
		home: h.clone(),
	};
	Home {
		install: h.join(".local/share/games/game"),
		dir,
		profile,
	}
}

impl Home {
	/// Permissions do not hold root back, so a test that shuts a folder shows nothing then.
	fn is_roots(&self) -> bool {
		use std::os::unix::fs::MetadataExt;

		fs::metadata(&self.profile.home).unwrap().uid() == 0
	}

	fn path(&self, below: &str) -> PathBuf {
		self.profile.home.join(below)
	}

	fn survey(&self, paths: &[&str]) -> Result<Vec<Found>, Withheld> {
		survey(&self.profile, &declared(paths), &self.install)
	}

	/// Every file, folder and link below the home, with what a file holds.
	fn tree(&self) -> BTreeMap<PathBuf, String> {
		fn walk(at: &Path, out: &mut BTreeMap<PathBuf, String>) {
			for e in fs::read_dir(at).unwrap().flatten() {
				let meta = fs::symlink_metadata(e.path()).unwrap();
				let what = if meta.is_symlink() {
					format!("-> {}", fs::read_link(e.path()).unwrap().display())
				} else if meta.is_dir() {
					walk(&e.path(), out);
					String::new()
				} else {
					fs::read_to_string(e.path()).unwrap_or_default()
				};
				out.insert(e.path(), what);
			}
		}
		let mut out = BTreeMap::new();
		walk(self.dir.path(), &mut out);
		out
	}
}

const BOTH: &[&str] = &["{config}/game", "{state}/game"];

fn why(result: Result<Vec<Found>, Withheld>) -> Refusal {
	match result {
		Err(Withheld::Refused { why, .. }) => why,
		other => panic!("not refused: {other:?}"),
	}
}

#[test]
fn the_table_of_mounts_is_read_in_full_or_not_at_all() {
	let table =
		b"36 35 98:0 / /a\\012b rw - ext3 d rw\n37 35 98:0 / /caf\xe9\\040x rw - ext3 d rw\n";
	let names = mounted::parse_mounts(table).unwrap();
	assert_eq!(
		names
			.iter()
			.map(|p| p.as_os_str().as_encoded_bytes())
			.collect::<Vec<_>>(),
		[b"/a\nb".as_slice(), b"/caf\xe9 x"]
	);
	assert_eq!(mounted::parse_mounts(b"36 35 98:0 /\n"), None);
	assert_eq!(mounted::parse_mounts(b"36 35 98:0 / /a\\0 rw\n"), None);
}

#[test]
fn the_list_of_known_folders_is_read_in_full_or_not_at_all() {
	let home = Path::new("/h");
	let good = b"# said by the desktop\nXDG_DOCUMENTS_DIR=\"$HOME/Dokumente\"\nXDG_MUSIC_DIR=\"/m/caf\xe9\"\nXDG_DESKTOP_DIR=\"$HOME/\"\n";
	let folders = user_dirs(home, good).unwrap();
	assert_eq!(folders.len(), 2);
	assert_eq!(folders[0], Path::new("/h/Dokumente"));
	for bad in [
		&b"XDG_MUSIC_DIR=music\n"[..],
		b"XDG_MUSIC_DIR=\"music\"\n",
		b"XDG_MUSIC_DIR=\"$HOMEmusic\"\n",
		b"XDG_MUSIC_DIR\n",
		b"other=\"/x\"\n",
	] {
		assert_eq!(user_dirs(home, bad), None, "{bad:?}");
	}
}

#[test]
fn a_known_folder_that_is_a_link_into_the_folder_is_not_emptied() {
	let h = home();
	write(&h.path(".local/state/game/papers/thesis.txt"), "mine");
	fs::remove_dir_all(h.path("Documents")).unwrap();
	symlink(h.path(".local/state/game/papers"), h.path("Documents")).unwrap();
	assert_eq!(why(h.survey(&["{state}/game"])), Refusal::Known);
}

#[test]
fn a_settings_variable_that_names_the_home_or_documents_offers_nothing() {
	let mut h = home();
	write(&h.path("game/src/main.rs"), "my own source");
	write(&h.path("Documents/game/notes.txt"), "mine");
	for root in [h.profile.home.clone(), h.path("Documents")] {
		h.profile.config = Some(root);
		assert_eq!(why(h.survey(&["{config}/game"])), Refusal::Known);
	}
}

#[test]
fn folders_of_everybody_and_short_names_are_not_a_products() {
	let accepted: Vec<_> = [
		"{local}/Trash",
		"{local}/keyrings",
		"{config}/dconf",
		"{local}/flatpak",
		"{local}/Steam",
		"{state}/liminal",
		"{config}/MICROS~1",
		"{config}/gtk-3.0",
		"{local}/mime",
	]
	.into_iter()
	.filter(|p| parse(p).is_ok())
	.collect();
	assert!(accepted.is_empty(), "accepted: {accepted:?}");
}

#[test]
fn a_tree_too_deep_to_walk_is_not_offered_at_all() {
	let h = home();
	let deep = (0..200).fold(h.path(".config/game"), |p, _| p.join("d"));
	write(&deep.join("save"), "level 1");
	assert!(matches!(
		h.survey(&["{config}/game"]),
		Err(Withheld::Refused { .. })
	));
	assert!(deep.join("save").is_file());
}

#[test]
fn no_folder_goes_when_one_of_them_cannot_be_opened() {
	let h = home();
	if h.is_roots() {
		return;
	}
	let saves = h.path(".local/state/game");
	fs::set_permissions(&saves, fs::Permissions::from_mode(0o000)).unwrap();
	let shown = h.survey(BOTH).unwrap();
	let outcome = remove(&h.profile, &declared(BOTH), &h.install, &shown);
	fs::set_permissions(&saves, fs::Permissions::from_mode(0o755)).unwrap();
	assert!(
		h.path(".config/game/settings.toml").is_file(),
		"{outcome:?}"
	);
}

#[test]
fn folders_are_removed_on_linux_and_nowhere_else() {
	assert!(removes_on("linux"));
	for os in ["windows", "macos", "freebsd"] {
		assert!(!removes_on(os), "{os}");
	}
}

#[test]
fn a_system_without_removal_is_told_where_the_folders_are() {
	let h = home();
	let there = places(
		&h.profile,
		&declared(&["{config}/game", "{config}/nothing"]),
	);
	assert_eq!(there.len(), 1, "{there:?}");
	assert_eq!(there[0].1, h.path(".config/game"));
}

#[test]
fn the_named_folders_go_and_nothing_else() {
	let h = home();
	let shown = h.survey(BOTH).unwrap();
	assert_eq!(shown.len(), 2);
	assert_eq!(shown[0].bytes, "volume = 3".len() as u64);
	let mut expected = h.tree();
	expected.retain(|p, _| {
		!p.starts_with(h.path(".config/game")) && !p.starts_with(h.path(".local/state/game"))
	});
	let out = remove(&h.profile, &declared(BOTH), &h.install, &shown);
	assert_eq!(out, Outcome::Removed { stayed: vec![] });
	assert_eq!(h.tree(), expected);
}

#[test]
fn a_home_without_the_marker_is_left_alone() {
	let h = home();
	let shown = h.survey(BOTH).unwrap();
	fs::remove_file(h.path(TEST_HOME_MARKER)).unwrap();
	let before = h.tree();
	assert_eq!(h.survey(BOTH), Err(Withheld::NotATestHome));
	let out = remove(&h.profile, &declared(BOTH), &h.install, &shown);
	assert_eq!(out, Outcome::Changed);
	assert_eq!(h.tree(), before);
}

#[test]
fn only_a_root_and_plain_names_are_a_path() {
	for text in [
		"",
		"{config}",
		"{config}/",
		"{config}/..",
		"{config}/a/../..",
		"{config}/./a",
		"{config}//a",
		"{config}/a\\b",
		"{config}/C:",
		"{config}/a.",
		"{config}/a ",
		"{config}/*",
		"{config}/{state}",
		"{install}/a",
		"{home}/a",
		"/etc",
		"~/a",
		r"\\server\share\a",
	] {
		assert_eq!(parse(text), Err(Refusal::Path), "{text}");
	}
	for text in [
		"{config}/Microsoft",
		"{local}/Programs/x",
		"{config}/autostart",
	] {
		assert_eq!(parse(text), Err(Refusal::Shared), "{text}");
	}
	assert!(parse("{local}/Vendor/Game Name é").is_ok());
}

#[test]
fn one_refused_folder_withholds_them_all() {
	let h = home();
	let result = h.survey(&["{config}/game", "{config}/.."]);
	assert_eq!(why(result), Refusal::Path);
}

#[test]
fn a_root_that_is_not_in_the_profile_is_refused() {
	let mut h = home();
	let outside = tempfile::tempdir().unwrap();
	write(&outside.path().join("game/theirs"), "keep");
	for root in [
		outside.path().to_owned(),
		PathBuf::from("/"),
		PathBuf::from("//server/share/AppData"),
		h.path("../x"),
	] {
		h.profile.config = Some(root.clone());
		assert_eq!(why(h.survey(BOTH)), Refusal::Outside, "{}", root.display());
	}
	h.profile.config = None;
	assert_eq!(why(h.survey(BOTH)), Refusal::NoRoot);
	assert!(outside.path().join("game/theirs").is_file());
}

#[test]
fn folders_that_hold_other_things_are_refused() {
	let mut h = home();
	let real_config = h.profile.config.clone();
	// A settings variable that points at the home makes "Documents" a name under it.
	h.profile.config = Some(h.profile.home.clone());
	assert_eq!(why(h.survey(&["{config}/Documents"])), Refusal::Known);
	assert_eq!(why(h.survey(&["{config}/.config"])), Refusal::Known);
	assert_eq!(why(h.survey(&["{config}/.local"])), Refusal::Known);
	h.profile.config = real_config;
	h.install = h.path(".config/game/program");
	assert_eq!(why(h.survey(BOTH)), Refusal::Install);
	h.install = h.path(".config");
	assert_eq!(why(h.survey(BOTH)), Refusal::Install);
}

#[test]
fn a_link_as_the_folder_or_above_it_is_refused() {
	let h = home();
	symlink(h.path("Documents"), h.path(".config/linked")).unwrap();
	assert_eq!(why(h.survey(&["{config}/linked"])), Refusal::Link);
	assert_eq!(why(h.survey(&["{config}/linked/sub"])), Refusal::Link);
	write(&h.path(".config/plain"), "a file");
	assert_eq!(why(h.survey(&["{config}/plain"])), Refusal::NotAFolder);
	assert!(h.path("Documents/letter.txt").is_file());
}

#[test]
fn settings_kept_elsewhere_through_a_link_are_not_offered() {
	// The settings folder itself, then a folder between the home and it.
	for linked in [".config", ".local"] {
		let h = home();
		let kept = h.path("repository");
		fs::rename(h.path(linked), &kept).unwrap();
		symlink(&kept, h.path(linked)).unwrap();
		let before = h.tree();
		assert_eq!(why(h.survey(BOTH)), Refusal::Link, "{linked}");
		assert_eq!(h.tree(), before);
	}
}

#[test]
fn a_link_inside_is_removed_and_not_followed() {
	let h = home();
	symlink(h.path("Documents"), h.path(".config/game/docs")).unwrap();
	symlink(
		h.path("Documents/letter.txt"),
		h.path(".config/game/letter"),
	)
	.unwrap();
	fs::hard_link(h.path(".config/other/keep"), h.path(".config/game/hard")).unwrap();
	let shown = h.survey(&["{config}/game"]).unwrap();
	assert_eq!(shown[0].bytes, ("volume = 3".len() + "keep".len()) as u64);
	let out = remove(
		&h.profile,
		&declared(&["{config}/game"]),
		&h.install,
		&shown,
	);
	assert_eq!(out, Outcome::Removed { stayed: vec![] });
	assert!(!h.path(".config/game").exists());
	assert_eq!(
		fs::read_to_string(h.path("Documents/letter.txt")).unwrap(),
		"keep"
	);
	assert_eq!(
		fs::read_to_string(h.path(".config/other/keep")).unwrap(),
		"keep"
	);
}

#[test]
fn what_is_read_only_stays_and_is_named() {
	let h = home();
	if h.is_roots() {
		return;
	}
	let locked = h.path(".config/game/locked");
	write(&locked, "locked");
	fs::set_permissions(&locked, fs::Permissions::from_mode(0o444)).unwrap();
	let shut = h.path(".config/game/shut");
	write(&shut.join("inside"), "x");
	fs::set_permissions(&shut, fs::Permissions::from_mode(0o555)).unwrap();
	let shown = h.survey(BOTH).unwrap();
	let Outcome::Removed { stayed } = remove(&h.profile, &declared(BOTH), &h.install, &shown)
	else {
		panic!("nothing was removed");
	};
	fs::set_permissions(&shut, fs::Permissions::from_mode(0o755)).unwrap();
	let mut names: Vec<_> = stayed.iter().map(|s| s.path.clone()).collect();
	names.sort();
	assert_eq!(names, [locked.clone(), shut.join("inside")]);
	assert!(locked.is_file() && !h.path(".config/game/settings.toml").exists());
	assert!(!h.path(".local/state/game").exists(), "the others still go");
}

#[test]
fn a_tree_that_changed_after_it_was_shown_is_left_alone() {
	let h = home();
	let shown = h.survey(&["{config}/game", "{config}/later"]).unwrap();
	write(&h.path(".config/later/new"), "new");
	let before = h.tree();
	let all = declared(&["{config}/game", "{config}/later"]);
	assert_eq!(
		remove(&h.profile, &all, &h.install, &shown),
		Outcome::Changed
	);
	assert_eq!(h.tree(), before);

	fs::rename(h.path(".config/game"), h.path(".config/moved")).unwrap();
	symlink(h.path("Documents"), h.path(".config/game")).unwrap();
	let before = h.tree();
	assert_eq!(
		remove(&h.profile, &all, &h.install, &shown),
		Outcome::Changed
	);
	assert_eq!(h.tree(), before);
}

#[test]
fn a_folder_swapped_for_a_link_during_the_removal_leads_nowhere() {
	// Each of the folders a removal enters, swapped just before it is entered.
	for victim in [".config/game", ".config/game/sub", ".config"] {
		let h = home();
		write(&h.path(".config/game/sub/a"), "a");
		write(&h.path("Documents/game/sub/a"), "keep");
		write(&h.path("Documents/a"), "keep");
		let shown = h.survey(&["{config}/game"]).unwrap();
		let target = h.path(victim);
		let trigger = if victim == ".config" {
			h.path(".config/game")
		} else {
			target.clone()
		};
		let mut swapped = false;
		remove_watched(
			&h.profile,
			&declared(&["{config}/game"]),
			&h.install,
			&shown,
			&mut |at| {
				if at == trigger && !swapped {
					swapped = true;
					fs::rename(&target, h.path("aside")).unwrap();
					symlink(h.path("Documents"), &target).unwrap();
				}
			},
		);
		assert!(swapped, "{victim}");
		for kept in [
			"Documents/letter.txt",
			"Documents/game/sub/a",
			"Documents/a",
		] {
			assert!(h.path(kept).is_file(), "{victim}: {kept}");
		}
	}
}
