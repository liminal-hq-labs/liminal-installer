// What only a window does: the finish page's "Start" box, and a project's own failure and repair pages.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

#![cfg(unix)]

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use li_engine::{Project, bundle::bundle_project, pack_payload};
use li_render_web::cli::parse_args;
use li_render_web::{PageAnswer, PageKind, RunEvent, Session};

const PLAY: &str = "LI_TEST_PLAY_LAUNCH";
const SCREENS: &str = "LI_TEST_PLAY_SCREENS";

/// A project whose program leaves a file beside itself when it runs.
fn project(at: &Path) -> PathBuf {
	let dir = at.join("installer");
	let write = |name: &str, text: &str| {
		let path = dir.join(name);
		std::fs::create_dir_all(path.parent().unwrap()).unwrap();
		std::fs::write(path, text).unwrap();
	};
	write(
		"installer.toml",
		r#"[product]
id = "hq.liminal.start-sample"
name = "Start Sample"
publisher = "Liminal HQ"
version = "1.0.0"

[defaults]
scope = "user"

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
name = "Start Sample"
required = true
files = [{ from = "dist/*", to = "{install}/" }]
shortcut = [{ name = "Start Sample", target = "{install}/sample", in = "start_menu" }]
"#,
	);
	write(
		"flows/install.flow.json",
		r#"{ "version": 1, "id": "install", "steps": [
			{ "id": "copying", "type": "commit", "next": "done" },
			{ "id": "done", "type": "finish", "layout": "done" }
		] }"#,
	);
	write(
		"layouts/done.layout.json",
		r#"{ "version": 1, "id": "done", "root": { "kind": "window", "children": [
			{ "kind": "checklist", "bind": "finish.launch",
				"props": { "items": [{ "id": "launch", "label": "Start {product.name}" }] } }
		] } }"#,
	);
	write("dist/sample", "#!/bin/sh\necho ran >started\n");
	std::fs::set_permissions(
		dir.join("dist/sample"),
		std::fs::Permissions::from_mode(0o755),
	)
	.unwrap();
	dir
}

/// Installs into `root/name`, ticking the box or not; returns whether the finish page had it.
fn install(root: &Path, lip: &Path, name: &str, headless: bool, tick: bool) -> bool {
	let mut args = vec![
		"liminal-runner".into(),
		"install".into(),
		"--install-dir".into(),
		root.join(name).into_os_string(),
		"--lip".into(),
		lip.as_os_str().to_owned(),
	];
	if headless {
		args.extend([
			"--headless".into(),
			"--answer".into(),
			"finish.launch=[\"launch\"]".into(),
		]);
	}
	let session = Session::spawn(parse_args(args).unwrap().runner);
	let mut offered = false;
	while let Some(event) = session.recv() {
		match event {
			RunEvent::Page { page } if page.kind != PageKind::Commit => {
				offered = serde_json::to_string(&page.layout)
					.unwrap()
					.contains("finish.launch");
				let mut state = page.state;
				if tick {
					state.insert("finish.launch".into(), serde_json::json!(["launch"]));
				}
				session.answer(PageAnswer {
					action: "finish".into(),
					state,
				});
			}
			RunEvent::Failed { message } => panic!("{message}"),
			_ => {}
		}
	}
	session.finish().unwrap();
	offered
}

/// Whether the installed program ran, waiting a little for one that is starting.
fn started(at: &Path, wait: Duration) -> bool {
	let until = Instant::now() + wait;
	while Instant::now() < until {
		if at.join("started").is_file() {
			return true;
		}
		std::thread::sleep(Duration::from_millis(20));
	}
	false
}

#[test]
fn a_ticked_box_starts_the_program_from_its_own_folder() {
	let Some(root) = std::env::var_os(PLAY).map(PathBuf::from) else {
		// The run writes shortcuts under the home folder, so it gets a process of its own.
		let scratch = tempfile::tempdir().unwrap();
		std::fs::create_dir_all(scratch.path().join("home/data")).unwrap();
		std::fs::create_dir_all(scratch.path().join("tmp")).unwrap();
		let status = std::process::Command::new(std::env::current_exe().unwrap())
			.args([
				"--exact",
				"a_ticked_box_starts_the_program_from_its_own_folder",
			])
			.env(PLAY, scratch.path())
			.env("HOME", scratch.path().join("home"))
			.env("XDG_DATA_HOME", scratch.path().join("home/data"))
			.env("TMPDIR", scratch.path().join("tmp"))
			.env_remove("SUDO_USER")
			.status()
			.unwrap();
		assert!(status.success());
		return;
	};
	let project = Project::load_installer_dir(&project(&root)).unwrap();
	let plain = pack_payload(&project, "linux-x86_64").unwrap();
	let lip = root.join("payload.lip");
	std::fs::write(
		&lip,
		bundle_project(&project, &plain, "linux-x86_64", "1.0.0", None).unwrap(),
	)
	.unwrap();
	// A program started with root's rights would keep them, so a run by root offers nothing.
	let root_runs = li_engine::RealMachine::from_environment().has_admin_rights();

	assert_eq!(install(&root, &lip, "ticked", false, true), !root_runs);
	assert_eq!(
		started(&root.join("ticked"), Duration::from_secs(5)),
		!root_runs
	);
	install(&root, &lip, "unticked", false, false);
	assert!(!started(&root.join("unticked"), Duration::from_millis(500)));
	install(&root, &lip, "silent", true, false);
	assert!(!started(&root.join("silent"), Duration::from_millis(500)));
}

#[test]
fn a_failed_run_ends_on_the_projects_own_page_and_a_repair_too() {
	let Some(root) = std::env::var_os(SCREENS).map(PathBuf::from) else {
		let scratch = tempfile::tempdir().unwrap();
		std::fs::create_dir_all(scratch.path().join("home/data")).unwrap();
		std::fs::create_dir_all(scratch.path().join("tmp")).unwrap();
		let status = std::process::Command::new(std::env::current_exe().unwrap())
			.args([
				"--exact",
				"a_failed_run_ends_on_the_projects_own_page_and_a_repair_too",
			])
			.env(SCREENS, scratch.path())
			.env("HOME", scratch.path().join("home"))
			.env("XDG_DATA_HOME", scratch.path().join("home/data"))
			.env("TMPDIR", scratch.path().join("tmp"))
			.status()
			.unwrap();
		assert!(status.success());
		return;
	};
	let dir = project(&root);
	for (id, text) in [("failed", "{failure.message}"), ("repaired", "All mended")] {
		std::fs::write(
			dir.join(format!("layouts/{id}.layout.json")),
			format!(
				r#"{{ "version": 1, "id": "{id}", "root": {{ "kind": "window", "children": [
					{{ "kind": "text", "props": {{ "text": "{text}" }} }}
				] }} }}"#
			),
		)
		.unwrap();
	}
	let project = Project::load_installer_dir(&dir).unwrap();
	let plain = pack_payload(&project, "linux-x86_64").unwrap();
	let lip = root.join("payload.lip");
	std::fs::write(
		&lip,
		bundle_project(&project, &plain, "linux-x86_64", "1.0.0", None).unwrap(),
	)
	.unwrap();

	// A file where the install folder should go.
	std::fs::write(root.join("blocked"), "in the way").unwrap();
	let (pages, failed) = run(&[
		"install".into(),
		"--install-dir".into(),
		root.join("blocked").into_os_string(),
		"--lip".into(),
		lip.clone().into_os_string(),
	]);
	let (step, vars) = pages.last().expect("a last page");
	assert_eq!(step, "failed");
	let failed = failed.expect("the run failed");
	assert_eq!(vars["failure.message"], failed);

	install(&root, &lip, "mended", false, false);
	let (pages, failed) = run(&[
		"repair".into(),
		"--install-dir".into(),
		root.join("mended").into_os_string(),
	]);
	assert_eq!(failed, None);
	assert_eq!(pages.last().expect("a last page").0, "repaired");
}

/// A page's step and placeholders.
type Shown = (String, BTreeMap<String, String>);

/// The pages a run showed and why it failed.
fn run(args: &[std::ffi::OsString]) -> (Vec<Shown>, Option<String>) {
	let mut all = vec!["liminal-runner".into()];
	all.extend_from_slice(args);
	let session = Session::spawn(parse_args(all).unwrap().runner);
	let (mut pages, mut failed) = (Vec::new(), None);
	while let Some(event) = session.recv() {
		match event {
			RunEvent::Page { page } if page.kind != PageKind::Commit => {
				pages.push((page.step.clone(), page.vars.clone()));
				session.answer(PageAnswer {
					action: "next".into(),
					state: page.state,
				});
			}
			RunEvent::Failed { message } => failed = Some(message),
			_ => {}
		}
	}
	let _ = session.finish();
	(pages, failed)
}
