// The uninstall's box for settings and saved games, in a window and in a silent run.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Every run here has a made-up home with the marker a test build insists on, in a process whose
//! environment names nothing else.

#![cfg(unix)]

use std::os::unix::fs::{MetadataExt, chown};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};

use li_engine::userdata::TEST_HOME_MARKER;
use li_engine::{Project, bundle::bundle_project, pack_payload};
use li_render_web::cli::parse_args;
use li_render_web::{PageAnswer, PageKind, RunEvent, Session};

const PLAY: &str = "LI_TEST_PLAY_DATA";
const NOBODY: u32 = 65534;

/// Runs `body` in a child of this test whose home is a new folder holding the marker.
fn at_home(name: &str, body: fn(&Path)) {
	if let Some(root) = std::env::var_os(PLAY) {
		return body(Path::new(&root));
	}
	let scratch = tempfile::tempdir().unwrap();
	let home = scratch.path().join("home");
	std::fs::create_dir_all(&home).unwrap();
	std::fs::create_dir_all(scratch.path().join("tmp")).unwrap();
	std::fs::write(home.join(TEST_HOME_MARKER), "").unwrap();
	let mut program = std::env::current_exe().unwrap();
	// Nothing is deleted with root rights, and a build container may run these as root: the
	// run is then handed to an ordinary user, with its own copy of this program.
	let root = std::fs::metadata(scratch.path()).unwrap().uid() == 0;
	if root {
		let copy = scratch.path().join("tests");
		std::fs::copy(&program, &copy).unwrap();
		program = copy;
		for path in [
			scratch.path(),
			&home,
			&home.join(TEST_HOME_MARKER),
			&scratch.path().join("tmp"),
			&program,
		] {
			chown(path, Some(NOBODY), Some(NOBODY)).unwrap();
		}
	}
	let mut child = std::process::Command::new(program);
	if root {
		child.uid(NOBODY).gid(NOBODY);
	}
	let status = child
		.args(["--exact", name])
		.env_clear()
		.env("PATH", "/usr/bin:/bin")
		.env(PLAY, scratch.path())
		.env("HOME", &home)
		.env("XDG_CONFIG_HOME", home.join(".config"))
		.env("XDG_DATA_HOME", home.join(".local/share"))
		.env("XDG_STATE_HOME", home.join(".local/state"))
		.env("TMPDIR", scratch.path().join("tmp"))
		.status()
		.unwrap();
	assert!(status.success());
}

/// The package of a project that names two folders of the person's.
fn package(root: &Path) -> PathBuf {
	made(root, "installer", "1.0.0", &|_, t| t)
}

fn made(
	root: &Path,
	name: &str,
	version: &str,
	change: &dyn Fn(&str, String) -> String,
) -> PathBuf {
	let dir = root.join(name);
	let write = |name: &str, text: &str| {
		let path = dir.join(name);
		std::fs::create_dir_all(path.parent().unwrap()).unwrap();
		std::fs::write(path, change(name, text.replace("1.0.0", version))).unwrap();
	};
	write(
		"installer.toml",
		r#"[product]
id = "hq.liminal.box-sample"
name = "Box Sample"
publisher = "Liminal HQ"
version = "1.0.0"

[defaults]
scope = "user"

[[uninstall.data]]
name = "Settings"
path = "{config}/box-sample"

[[uninstall.data]]
name = "Saved games"
path = "{state}/box-sample"

[[target]]
id = "linux-x86_64"
renderer = "web"
outputs = ["run"]
"#,
	);
	write(
		"components.toml",
		r#"[[component]]
id = "app"
name = "Box Sample"
required = true
files = [{ from = "dist/*", to = "{install}/" }]
"#,
	);
	write(
		"flows/install.flow.json",
		r#"{ "version": 1, "id": "install", "steps": [
			{ "id": "copying", "type": "commit", "next": "done" },
			{ "id": "done", "type": "finish" }
		] }"#,
	);
	write(
		"flows/uninstall.flow.json",
		r#"{ "version": 1, "id": "uninstall", "steps": [
			{ "id": "confirm", "type": "page", "layout": "confirm", "next": "removing" },
			{ "id": "removing", "type": "commit", "next": "removed" },
			{ "id": "removed", "type": "finish", "layout": "removed" }
		] }"#,
	);
	write(
		"layouts/confirm.layout.json",
		r#"{ "version": 1, "id": "confirm", "root": { "kind": "window", "children": [
			{ "kind": "checklist", "bind": "uninstall.data" }
		] } }"#,
	);
	write(
		"layouts/removed.layout.json",
		r#"{ "version": 1, "id": "removed", "root": { "kind": "window", "children": [
			{ "kind": "text", "props": { "text": "Box Sample was removed." } }
		] } }"#,
	);
	write("dist/sample", "a program");
	write(
		"scripts/x.lua",
		"-- capabilities: ui\nfunction detect(page)\n\tpage.fields[\"uninstall.data\"] = { \"remove\" }\nend\n",
	);
	let project = Project::load_installer_dir(&dir).unwrap();
	let plain = pack_payload(&project, "linux-x86_64").unwrap();
	let lip = root.join(format!("{name}.lip"));
	std::fs::write(
		&lip,
		bundle_project(&project, &plain, "linux-x86_64", version, None).unwrap(),
	)
	.unwrap();
	lip
}

/// What one run showed: its pages as text, and why it failed.
struct Seen {
	pages: Vec<String>,
	failed: Option<String>,
}

/// Runs a command, ticking the box when `tick` and leaving the confirming page with `action`.
fn run(args: &[&str], tick: bool, action: &str) -> Seen {
	let args = std::iter::once("liminal-runner").chain(args.iter().copied());
	let session = Session::spawn(
		parse_args(args.map(Into::into).collect::<Vec<std::ffi::OsString>>())
			.unwrap()
			.runner,
	);
	let mut seen = Seen {
		pages: Vec::new(),
		failed: None,
	};
	while let Some(event) = session.recv() {
		match event {
			RunEvent::Page { page } if page.kind != PageKind::Commit => {
				seen.pages
					.push(serde_json::to_string(&page.layout).unwrap());
				let mut state = page.state;
				if tick && page.step == "confirm" {
					state.insert("uninstall.data".into(), serde_json::json!(["remove"]));
				}
				let action = if page.step == "confirm" {
					action
				} else {
					"next"
				};
				session.answer(PageAnswer {
					action: action.into(),
					state,
				});
			}
			RunEvent::Failed { message } => seen.failed = Some(message),
			_ => {}
		}
	}
	let _ = session.finish();
	seen
}

fn home() -> PathBuf {
	PathBuf::from(std::env::var_os("HOME").unwrap())
}

/// The two named folders and one that is somebody else's.
fn files() -> [PathBuf; 3] {
	[
		home().join(".config/box-sample/options.ini"),
		home().join(".local/state/box-sample/slot1.sav"),
		home().join(".config/another/keep"),
	]
}

fn play() {
	for file in files() {
		std::fs::create_dir_all(file.parent().unwrap()).unwrap();
		std::fs::write(file, "mine").unwrap();
	}
}

fn there() -> [bool; 3] {
	files().map(|f| f.is_file())
}

fn install(root: &Path, lip: &Path, name: &str) -> String {
	let dir = root.join(name).to_str().unwrap().to_owned();
	let seen = run(
		&[
			"install",
			"--headless",
			"--install-dir",
			&dir,
			"--lip",
			lip.to_str().unwrap(),
		],
		false,
		"next",
	);
	assert_eq!(seen.failed, None);
	dir
}

fn window(dir: &str, tick: bool, action: &str) -> Seen {
	run(&["uninstall", "--install-dir", dir], tick, action)
}

fn silent(dir: &str, extra: &[&str]) -> Seen {
	let mut args = vec!["uninstall", "--headless", "--install-dir", dir];
	args.extend_from_slice(extra);
	run(&args, false, "next")
}

fn installed(dir: &str) -> bool {
	Path::new(dir).join("sample").exists()
}

#[test]
fn the_box_is_there_off_and_deletes_only_when_it_is_ticked() {
	at_home(
		"the_box_is_there_off_and_deletes_only_when_it_is_ticked",
		|root| {
			let lip = package(root);
			play();

			let dir = install(root, &lip, "kept");
			let seen = window(&dir, false, "next");
			assert_eq!(seen.failed, None);
			let confirm = &seen.pages[0];
			assert!(confirm.contains("This cannot be undone."), "{confirm}");
			assert!(confirm.contains(".config/box-sample"), "{confirm}");
			assert!(confirm.contains(".local/state/box-sample"), "{confirm}");
			assert!(!installed(&dir));
			assert_eq!(there(), [true, true, true]);

			let dir = install(root, &lip, "cancelled");
			window(&dir, true, "cancel");
			assert!(installed(&dir));
			assert_eq!(there(), [true, true, true]);

			let seen = window(&dir, true, "next");
			assert_eq!(seen.failed, None);
			assert_eq!(there(), [false, false, true]);
			assert!(!home().join(".config/box-sample").exists());
			assert!(
				seen.pages
					.last()
					.unwrap()
					.contains("saved games were deleted")
			);
		},
	);
}

#[test]
fn a_silent_run_deletes_only_when_the_switch_says_so() {
	at_home(
		"a_silent_run_deletes_only_when_the_switch_says_so",
		|root| {
			let lip = package(root);
			play();

			let dir = install(root, &lip, "plain");
			assert_eq!(silent(&dir, &[]).failed, None);
			assert_eq!(there(), [true, true, true]);

			let dir = install(root, &lip, "asked");
			let refused = silent(&dir, &["--answer", "uninstall.data=[\"remove\"]"]);
			assert!(refused.failed.unwrap().contains("--remove-data"));
			assert!(installed(&dir));
			assert!(
				parse_args(
					["liminal-runner", "uninstall", "--remove-data"]
						.map(std::ffi::OsString::from)
						.to_vec()
				)
				.is_err(),
				"the switch needs --headless"
			);

			assert_eq!(silent(&dir, &["--remove-data"]).failed, None);
			assert!(!installed(&dir));
			assert_eq!(there(), [false, false, true]);
		},
	);
}

#[test]
fn a_second_copy_a_link_and_an_unmarked_home_each_take_the_box_away() {
	at_home(
		"a_second_copy_a_link_and_an_unmarked_home_each_take_the_box_away",
		|root| {
			let lip = package(root);
			play();
			let first = install(root, &lip, "first");
			let second = install(root, &lip, "second");

			let refused = silent(&first, &["--remove-data"]).failed.unwrap();
			assert!(refused.contains("another copy"), "{refused}");
			assert!(installed(&first));
			assert_eq!(silent(&second, &[]).failed, None);

			// A settings folder that is a link to somewhere else.
			let settings = home().join(".config/box-sample");
			let moved = root.join("elsewhere");
			std::fs::rename(&settings, &moved).unwrap();
			std::os::unix::fs::symlink(&moved, &settings).unwrap();
			let refused = silent(&first, &["--remove-data"]).failed.unwrap();
			assert!(refused.contains("is a link"), "{refused}");
			std::fs::remove_file(&settings).unwrap();
			std::fs::rename(&moved, &settings).unwrap();

			let marker = home().join(TEST_HOME_MARKER);
			std::fs::remove_file(&marker).unwrap();
			let refused = silent(&first, &["--remove-data"]).failed.unwrap();
			assert!(refused.contains("test build"), "{refused}");
			std::fs::write(&marker, "").unwrap();

			assert!(installed(&first));
			assert_eq!(there(), [true, true, true]);
			assert_eq!(silent(&first, &["--remove-data"]).failed, None);
			assert_eq!(there(), [false, false, true]);
		},
	);
}

#[test]
fn a_copy_that_was_not_listed_is_listed_once_it_is_changed() {
	at_home(
		"a_copy_that_was_not_listed_is_listed_once_it_is_changed",
		|root| {
			let lip = package(root);
			play();
			let old = install(root, &lip, "old");
			// As a copy from before the list was kept.
			std::fs::remove_file(home().join(".local/state/liminal/copies/hq.liminal.box-sample"))
				.unwrap();
			let changed = run(
				&["modify", "--headless", "--install-dir", &old],
				false,
				"next",
			);
			assert_eq!(changed.failed, None);
			let new = install(root, &lip, "new");

			let refused = silent(&new, &["--remove-data"]).failed.unwrap();
			assert!(refused.contains("another copy"), "{refused}");
			assert_eq!(there(), [true, true, true]);
		},
	);
}

#[test]
fn a_folder_added_to_the_receipt_alone_is_not_deleted() {
	at_home(
		"a_folder_added_to_the_receipt_alone_is_not_deleted",
		|root| {
			let lip = package(root);
			play();
			let dir = install(root, &lip, "edited");
			let path = Path::new(&dir).join(".liminal/receipt.json");
			let mut receipt: serde_json::Value =
				serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
			receipt["data"]
				.as_array_mut()
				.unwrap()
				.push(serde_json::json!({ "name": "Other", "path": "{config}/another" }));
			std::fs::write(&path, serde_json::to_vec(&receipt).unwrap()).unwrap();

			assert_eq!(silent(&dir, &["--remove-data"]).failed, None);
			assert_eq!(there(), [false, false, true]);
		},
	);
}

fn two_pages(second: &'static str) -> impl Fn(&str, String) -> String {
	move |name, text| {
		match name {
		"flows/uninstall.flow.json" => r#"{ "version": 1, "id": "uninstall", "steps": [
			{ "id": "confirm", "type": "page", "layout": "confirm", "next": "sure" },
			{ "id": "sure", "type": "page", "layout": "removed", "on_enter": "scripts/x.lua#detect", "next": "removing" },
			{ "id": "removing", "type": "commit", "next": "removed" },
			{ "id": "removed", "type": "finish" }
		] }"#.into(),
		"layouts/removed.layout.json" => second.into(),
		_ => text,
	}
	}
}

#[test]
fn a_script_cannot_tick_the_box_on_a_second_page() {
	at_home("a_script_cannot_tick_the_box_on_a_second_page", |root| {
		let lip = made(
			root,
			"p",
			"1.0.0",
			&two_pages(
				r#"{ "version": 1, "id": "removed", "root": { "kind": "window", "children": [
			{ "kind": "checklist", "bind": "uninstall.data" } ] } }"#,
			),
		);
		play();
		let dir = install(root, &lip, "a");
		let seen = window(&dir, false, "next");
		assert_eq!(seen.failed, None);
		assert_eq!(there(), [true, true, true]);
	});
}

#[test]
fn a_box_only_another_renderer_draws_does_not_count() {
	at_home("a_box_only_another_renderer_draws_does_not_count", |root| {
		let lip = made(
			root,
			"p",
			"1.0.0",
			&two_pages(
				r#"{ "version": 1, "id": "removed", "root": { "kind": "window", "children": [
			{ "kind": "text", "props": { "text": "Sure?" }, "overrides": { "win16": { "kind": "stack", "children": [ { "kind": "checklist", "bind": "uninstall.data" } ] } } } ] } }"#,
			),
		);
		play();
		let dir = install(root, &lip, "a");
		let seen = window(&dir, false, "next");
		assert_eq!(seen.failed, None);
		assert!(!seen.pages[1].contains("uninstall.data"));
		assert_eq!(there(), [true, true, true]);
	});
}

#[test]
fn a_copy_that_was_updated_is_known() {
	at_home("a_copy_that_was_updated_is_known", |root| {
		// 1.0.0 is from before the product named its folders.
		let old = made(root, "old", "1.0.0", &|name, text| {
			if name == "installer.toml" {
				let a = text.find("[[uninstall.data]]").unwrap();
				let b = text.find("[[target]]").unwrap();
				format!("{}{}", &text[..a], &text[b..])
			} else {
				text
			}
		});
		let new = made(root, "new", "1.1.0", &|_, t| t);
		play();
		let first = install(root, &old, "first");
		let bytes = std::fs::read(&new).unwrap();
		let feed: li_model::Feed = serde_json::from_value(serde_json::json!({
			"version": 1, "publisher": "Liminal HQ", "timestamp": "2026-12-30T00:00:00Z",
			"products": [{ "id": "hq.liminal.box-sample", "name": "Box Sample", "channels": { "stable": "1.1.0" },
				"releases": [{ "version": "1.1.0", "artefacts": [{ "target": "linux-x86_64", "kind": "payload",
					"url": new.to_str().unwrap(), "size": bytes.len(), "sha256": li_pack::sha256_hex(&bytes) }] }] }]
		})).unwrap();
		let (secret, public) = li_pack::generate_keypair().unwrap();
		let (json, sig) = li_pack::sign_feed(&feed, &secret).unwrap();
		std::fs::write(root.join("feed.json"), json).unwrap();
		std::fs::write(root.join("feed.json.sig"), sig).unwrap();
		li_pack::write_public_key(&root.join("feed.pub"), &public).unwrap();
		let seen = run(
			&[
				"update",
				"--headless",
				"--install-dir",
				&first,
				"--feed",
				root.join("feed.json").to_str().unwrap(),
				"--feed-key",
				root.join("feed.pub").to_str().unwrap(),
			],
			false,
			"next",
		);
		assert_eq!(seen.failed, None);
		let receipt =
			std::fs::read_to_string(Path::new(&first).join(".liminal/receipt.json")).unwrap();
		assert!(
			receipt.contains("1.1.0") && receipt.contains("{config}/box-sample"),
			"{receipt}"
		);
		let second = install(root, &new, "second");
		let failed = silent(&second, &["--remove-data"]).failed;
		assert!(installed(&first));
		assert!(failed.unwrap().contains("another copy"));
		assert_eq!(there(), [true, true, true]);
	});
}

#[test]
fn a_product_whose_id_has_a_space_knows_its_other_copy() {
	at_home(
		"a_product_whose_id_has_a_space_knows_its_other_copy",
		|root| {
			let lip = made(root, "p", "1.0.0", &|_, t| {
				t.replace("hq.liminal.box-sample", "Box Sample")
			});
			play();
			let _first = install(root, &lip, "first");
			let second = install(root, &lip, "second");
			silent(&second, &["--remove-data"]);
			assert_eq!(there(), [true, true, true]);
		},
	);
}

#[test]
fn the_list_goes_with_the_last_uninstall() {
	at_home("the_list_goes_with_the_last_uninstall", |root| {
		let lip = package(root);
		play();
		let dir = install(root, &lip, "a");
		assert_eq!(silent(&dir, &["--remove-data"]).failed, None);
		let copies = home().join(".local/state/liminal/copies");
		let left: Vec<_> = std::fs::read_dir(copies)
			.unwrap()
			.map(|entry| entry.unwrap().file_name())
			.collect();
		assert_eq!(left, ["hq.liminal.box-sample~lock"]);
	});
}

#[test]
fn the_second_copy_counts_when_its_disk_is_away() {
	at_home("the_second_copy_counts_when_its_disk_is_away", |root| {
		let lip = package(root);
		play();
		std::fs::create_dir(root.join("usb")).unwrap();
		install(root, &lip, "usb/first");
		let second = install(root, &lip, "second");
		std::fs::rename(root.join("usb"), root.join("unplugged")).unwrap();
		silent(&second, &["--remove-data"]);
		assert_eq!(there(), [true, true, true]);
	});
}

#[test]
fn the_box_as_an_override_still_has_the_runners_words() {
	at_home(
		"the_box_as_an_override_still_has_the_runners_words",
		|root| {
			let lip = made(root, "p", "1.0.0", &|name, t| {
				if name == "layouts/confirm.layout.json" {
					r#"{ "version": 1, "id": "confirm", "root": { "kind": "window", "children": [
			{ "kind": "text", "props": { "text": "Bye" }, "overrides": { "web": { "kind": "checklist", "bind": "uninstall.data",
				"props": { "label": "Options", "items": [{ "id": "remove", "label": "Tidy the desktop" }] } } } } ] } }"#.into()
				} else {
					t
				}
			});
			play();
			let dir = install(root, &lip, "a");
			let seen = window(&dir, true, "next");
			assert!(seen.pages[0].contains("This cannot be undone."));
			assert!(!seen.pages[0].contains("Tidy the desktop"));
		},
	);
}

/// The first copy's line is lost, then a second copy is installed and removed with the switch.
#[test]
fn a_list_cut_to_nothing_is_not_read_as_no_other_copy() {
	at_home(
		"a_list_cut_to_nothing_is_not_read_as_no_other_copy",
		|root| {
			let lip = package(root);
			play();
			let first = install(root, &lip, "first");
			let list = home().join(".local/state/liminal/copies/hq.liminal.box-sample");
			std::fs::write(list, "").unwrap();
			let second = install(root, &lip, "second");

			assert!(silent(&second, &["--remove-data"]).failed.is_some());
			assert!(installed(&first));
			assert_eq!(there(), [true, true, true]);
		},
	);
}

#[test]
fn a_copy_that_cannot_be_noted_is_not_installed() {
	at_home("a_copy_that_cannot_be_noted_is_not_installed", |root| {
		let lip = package(root);
		play();
		// A file where the folder of the list goes.
		std::fs::write(home().join(".local/state/liminal"), "").unwrap();
		let first = root.join("first").to_str().unwrap().to_owned();
		let lip = lip.to_str().unwrap();
		let seen = run(
			&[
				"install",
				"--headless",
				"--install-dir",
				&first,
				"--lip",
				lip,
			],
			false,
			"next",
		);
		assert!(seen.failed.unwrap().contains("could not write its list"));
		assert!(!installed(&first));
	});
}

#[test]
fn the_state_variable_does_not_move_the_list() {
	at_home("the_state_variable_does_not_move_the_list", |root| {
		let lip = package(root);
		play();
		let first = install(root, &lip, "first");
		// SAFETY: the process runs this one test and no other thread reads the environment now.
		unsafe { std::env::set_var("XDG_STATE_HOME", home().join(".state")) };
		let second = install(root, &lip, "second");

		assert!(silent(&second, &["--remove-data"]).failed.is_some());
		assert!(installed(&first));
		assert_eq!(there(), [true, true, true]);
	});
}

#[test]
fn documents_are_seen_though_another_line_of_the_list_is_not_utf8() {
	at_home(
		"documents_are_seen_though_another_line_of_the_list_is_not_utf8",
		|root| {
			let lip = package(root);
			play();
			let thesis = home().join(".local/state/box-sample/papers/thesis.txt");
			std::fs::create_dir_all(thesis.parent().unwrap()).unwrap();
			std::fs::write(&thesis, "mine").unwrap();
			std::fs::write(
			home().join(".config/user-dirs.dirs"),
			b"XDG_DOCUMENTS_DIR=\"$HOME/.local/state/box-sample/papers\"\nXDG_MUSIC_DIR=\"$HOME/caf\xe9\"\n",
		)
		.unwrap();
			let dir = install(root, &lip, "a");

			assert!(silent(&dir, &["--remove-data"]).failed.is_some());
			assert!(thesis.is_file());
		},
	);
}

#[test]
fn the_desktops_list_is_read_where_the_desktop_wrote_it() {
	at_home(
		"the_desktops_list_is_read_where_the_desktop_wrote_it",
		|root| {
			let lip = package(root);
			play();
			let thesis = home().join(".local/state/box-sample/papers/thesis.txt");
			std::fs::create_dir_all(thesis.parent().unwrap()).unwrap();
			std::fs::write(&thesis, "mine").unwrap();
			std::fs::write(
				home().join(".config/user-dirs.dirs"),
				"XDG_DOCUMENTS_DIR=\"$HOME/.local/state/box-sample/papers\"\n",
			)
			.unwrap();
			// SAFETY: the process runs this one test and no other thread reads the environment now.
			unsafe { std::env::set_var("XDG_CONFIG_HOME", home().join(".conf")) };
			let dir = install(root, &lip, "a");

			assert!(silent(&dir, &["--remove-data"]).failed.is_some());
			assert!(thesis.is_file());
		},
	);
}
