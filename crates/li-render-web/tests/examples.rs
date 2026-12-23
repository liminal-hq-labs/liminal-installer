// Installs the example projects through the web runner's headless mode, into a scratch directory.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::path::{Path, PathBuf};

use assert_cmd::Command;
use li_engine::{Project, bundle::bundle_project, pack_payload};
use li_model::Receipt;
use li_model::{Accent, Backdrop, Titlebar};
use li_pack::{SigningKey, generate_keypair};
use li_render_web::cli::parse_args;
use li_render_web::{PageAnswer, PageKind, RunEvent, Session};
use predicates::prelude::*;
use tempfile::TempDir;

fn example(name: &str) -> PathBuf {
	Path::new(env!("CARGO_MANIFEST_DIR"))
		.join("../../examples")
		.join(name)
		.join("installer")
}

/// A `.lip` of an example for a target (`os-arch:renderer`), as `liminst build` writes it.
fn lip(name: &str, target: &str, version: &str, key: &SigningKey) -> Vec<u8> {
	let project = Project::load_installer_dir(&example(name)).unwrap();
	let (id, renderer) = target.split_once(':').unwrap();
	let t = project
		.installer
		.targets
		.iter()
		.find(|t| t.id == id && t.renderer == renderer)
		.unwrap_or_else(|| panic!("{name} has no target {target}"));
	let plain = pack_payload(&project, &t.id).unwrap();
	let shared = project
		.installer
		.targets
		.iter()
		.filter(|x| x.id == t.id)
		.count()
		> 1;
	bundle_project(
		&project,
		&plain,
		&if shared { t.full_id() } else { t.id.clone() },
		version,
		Some(&key.verifying_key()),
	)
	.unwrap()
}

/// A scratch machine: the install directory, and `HOME` and the data directories under it, so
/// shortcuts and the registry stay out of the real user's files.
struct Scratch {
	dir: TempDir,
}

impl Scratch {
	fn new() -> Self {
		Scratch {
			dir: tempfile::tempdir().unwrap(),
		}
	}

	fn path(&self, rel: &str) -> PathBuf {
		self.dir.path().join(rel)
	}

	fn runner(&self) -> Command {
		let mut cmd = Command::cargo_bin("liminal-runner-headless").unwrap();
		cmd.env("HOME", self.path("home"))
			.env("XDG_DATA_HOME", self.path("home/data"))
			.env("TMPDIR", self.path("tmp"));
		std::fs::create_dir_all(self.path("home/data")).unwrap();
		std::fs::create_dir_all(self.path("tmp")).unwrap();
		cmd
	}

	fn receipt(&self) -> Receipt {
		let bytes = std::fs::read(self.path("app/.liminal/receipt.json")).unwrap();
		serde_json::from_slice(&bytes).unwrap()
	}
}

fn events(path: &Path) -> Vec<RunEvent> {
	std::fs::read_to_string(path)
		.unwrap()
		.lines()
		.map(|l| serde_json::from_str(l).unwrap())
		.collect()
}

fn pages(events: &[RunEvent]) -> Vec<String> {
	events
		.iter()
		.filter_map(|e| match e {
			RunEvent::Page { page } => Some(page.step.clone()),
			_ => None,
		})
		.collect()
}

/// What each example's web target should be drawn as, and the window it opens at.
struct Case {
	name: &'static str,
	target: &'static str,
	look: &'static str,
	window: (u32, u32),
	file: &'static str,
}

const CASES: &[Case] = &[
	Case {
		name: "lt-fizz",
		target: "windows-x86_64:web",
		look: "win11",
		window: (1100, 720),
		file: "FIZZ.EXE",
	},
	Case {
		name: "planboard",
		target: "macos-aarch64:web",
		look: "afterglow",
		window: (1024, 720),
		file: "planboard",
	},
];

#[test]
fn the_examples_install_headless_and_uninstall() {
	let (key, _) = generate_keypair().unwrap();
	for case in CASES {
		let s = Scratch::new();
		let payload = s.path("payload.lip");
		std::fs::write(&payload, lip(case.name, case.target, "1.0.0", &key)).unwrap();
		let log = s.path("install-events.jsonl");
		s.runner()
			.args(["--headless", "--install-dir"])
			.arg(s.path("app"))
			.args(["--answer", "licence.accepted=yes", "--events"])
			.arg(&log)
			.args(["install", "--lip"])
			.arg(&payload)
			.assert()
			.success()
			.stdout(predicate::str::contains("Installed"));

		assert!(s.path("app").join(case.file).is_file(), "{}", case.name);
		assert_eq!(
			s.receipt().target,
			case.target,
			"{}: the right target ran",
			case.name
		);

		let seen = events(&log);
		let RunEvent::Info { info } = &seen[0] else {
			panic!("{}: the first event is not Info", case.name);
		};
		assert_eq!(info.look, case.look, "{}", case.name);
		assert_eq!((info.window.width, info.window.height), case.window);
		// No `[target.window]` yet, so every setting is its default.
		assert_eq!(
			(
				info.window.titlebar,
				info.window.backdrop,
				info.window.accent
			),
			(Titlebar::Native, Backdrop::Mica, Accent::System)
		);
		assert!(info.window.solid_when_unfocused);
		assert_eq!(info.target, case.target);
		let steps = pages(&seen);
		assert_eq!(steps.first().map(String::as_str), Some("welcome"));
		assert_eq!(steps.last().map(String::as_str), Some("done"), "{steps:?}");
		assert!(steps.contains(&"copying".to_owned()), "{steps:?}");
		let commit = seen.iter().find_map(|e| match e {
			RunEvent::Page { page } if page.kind == PageKind::Commit => Some(page),
			_ => None,
		});
		assert!(
			commit.is_some_and(|p| p.layout.is_some()),
			"{}: a commit page",
			case.name
		);
		let last = seen.iter().rev().find_map(|e| match e {
			RunEvent::Progress { progress } => Some(progress),
			_ => None,
		});
		assert!(
			last.is_some_and(|p| p.total >= 0.999),
			"{}: progress reaches 1",
			case.name
		);
		assert!(matches!(seen.last(), Some(RunEvent::Done)));

		// The licence page shows the licence's own text, read from the bundled project.
		let licence = seen.iter().find_map(|e| match e {
			RunEvent::Page { page } if page.step == "licence" => page.layout.as_ref(),
			_ => None,
		});
		let mut documents = Vec::new();
		fn collect(n: &li_model::Node, out: &mut Vec<String>) {
			if n.props.get("role").and_then(|r| r.as_str()) == Some("document")
				&& let Some(t) = n.props.get("text").and_then(|t| t.as_str())
			{
				out.push(t.to_owned());
			}
			n.children.iter().for_each(|c| collect(c, out));
		}
		collect(licence.expect("a licence page"), &mut documents);
		assert!(
			documents.iter().any(|t| t.len() > 100),
			"{}: the licence text is on the page",
			case.name
		);

		s.runner()
			.args(["--headless", "--install-dir"])
			.arg(s.path("app"))
			.arg("uninstall")
			.assert()
			.success();
		assert!(
			!s.path("app").exists(),
			"{}: uninstall leaves nothing",
			case.name
		);
	}
}

#[test]
fn a_page_with_next_switched_off_stops_the_headless_run() {
	let (key, _) = generate_keypair().unwrap();
	let s = Scratch::new();
	let payload = s.path("payload.lip");
	std::fs::write(
		&payload,
		lip("planboard", "macos-aarch64:web", "1.0.0", &key),
	)
	.unwrap();
	s.runner()
		.args(["--headless", "--install-dir"])
		.arg(s.path("app"))
		.args(["install", "--lip"])
		.arg(&payload)
		.assert()
		.code(1)
		.stderr(predicate::str::contains("licence").and(predicate::str::contains("Next")));
	assert!(!s.path("app").exists(), "nothing was installed");
}

#[test]
fn repair_modify_and_update_run_headless() {
	let (key, _) = generate_keypair().unwrap();
	let s = Scratch::new();
	let payload = s.path("payload.lip");
	std::fs::write(
		&payload,
		lip("lt-fizz", "windows-x86_64:web", "1.0.0", &key),
	)
	.unwrap();
	let at = |cmd: &mut Command| {
		cmd.args(["--headless", "--install-dir"]).arg(s.path("app"));
	};
	let mut install = s.runner();
	at(&mut install);
	install
		.args([
			"--answer",
			"licence.accepted=yes",
			"--answer",
			"components=game",
			"install",
			"--lip",
		])
		.arg(&payload)
		.assert()
		.success();
	assert!(!s.path("app/LEVELS").exists(), "only the game was chosen");

	// Repair puts back a file that went missing.
	std::fs::remove_file(s.path("app/FIZZ.EXE")).unwrap();
	let log = s.path("repair-events.jsonl");
	let mut repair = s.runner();
	at(&mut repair);
	repair
		.arg("--events")
		.arg(&log)
		.arg("repair")
		.assert()
		.success();
	assert!(s.path("app/FIZZ.EXE").is_file(), "repair restored the file");
	let seen = events(&log);
	assert!(matches!(&seen[0], RunEvent::Info { info } if info.look == "win11"));
	assert!(seen.iter().any(|e| matches!(e, RunEvent::Progress { .. })));

	// Modify adds a component.
	let mut modify = s.runner();
	at(&mut modify);
	modify
		.args(["modify", "--component", "game", "--component", "levels"])
		.assert()
		.success();
	assert!(s.path("app/LEVELS/EP1.LVL").is_file());

	// Update to a signed release.
	let feed = s.path("feed");
	std::fs::create_dir_all(&feed).unwrap();
	let v2 = lip("lt-fizz", "windows-x86_64:web", "1.1.0", &key);
	std::fs::write(feed.join("fizz-1.1.0.lip"), &v2).unwrap();
	let project = Project::load_installer_dir(&example("lt-fizz")).unwrap();
	let p = &project.installer.product;
	let release = li_model::Release {
		version: "1.1.0".into(),
		artefacts: vec![li_model::Artefact {
			target: "windows-x86_64:web".into(),
			kind: "payload".into(),
			url: "fizz-1.1.0.lip".into(),
			size: v2.len() as u64,
			sha256: li_pack::sha256_hex(&v2),
		}],
	};
	let product = li_model::FeedProduct {
		id: p.id.clone(),
		name: p.name.clone(),
		channels: [("stable".to_owned(), "1.1.0".to_owned())].into(),
		releases: vec![release],
		themes: vec![],
	};
	let feed_file = li_model::Feed {
		version: 1,
		publisher: p.publisher.clone(),
		timestamp: Some("2026-11-23T12:00:00Z".into()),
		products: vec![product],
	};
	li_pack::write_feed(&feed, &feed_file, &key).unwrap();
	let mut update = s.runner();
	at(&mut update);
	update
		.arg("update")
		.arg("--feed")
		.arg(&feed)
		.assert()
		.success();
	assert_eq!(s.receipt().installed, "1.1.0");
}

fn leftovers(dir: &Path, prefix: &str) -> Vec<String> {
	std::fs::read_dir(dir)
		.unwrap()
		.filter_map(|e| e.ok())
		.map(|e| e.file_name().to_string_lossy().into_owned())
		.filter(|n| n.starts_with(prefix))
		.collect()
}

#[test]
fn a_one_file_setup_installs_from_its_own_pack_and_cleans_up() {
	let (key, _) = generate_keypair().unwrap();
	let s = Scratch::new();
	let runner = std::fs::read(assert_cmd::cargo::cargo_bin("liminal-runner-headless")).unwrap();
	let setup = s.path("lt-fizz-1.0.0-setup.exe");
	let lip = lip("lt-fizz", "windows-x86_64:web", "1.0.0", &key);
	std::fs::write(
		&setup,
		li_runner::appended::append(&runner, &lip, b"{}").unwrap(),
	)
	.unwrap();
	#[cfg(unix)]
	{
		use std::os::unix::fs::PermissionsExt;
		std::fs::set_permissions(&setup, std::fs::Permissions::from_mode(0o755)).unwrap();
	}
	let run = |args: &[&str]| {
		let mut cmd = std::process::Command::new(&setup);
		cmd.env("HOME", s.path("home"))
			.env("XDG_DATA_HOME", s.path("home/data"))
			.env("TMPDIR", s.path("tmp"))
			.args(["--headless", "--install-dir"])
			.arg(s.path("app"))
			.args(args);
		cmd
	};
	std::fs::create_dir_all(s.path("home/data")).unwrap();
	std::fs::create_dir_all(s.path("tmp")).unwrap();

	let out = run(&["--answer", "licence.accepted=yes", "install"])
		.output()
		.unwrap();
	assert!(
		out.status.success(),
		"{}",
		String::from_utf8_lossy(&out.stderr)
	);
	assert!(s.path("app/FIZZ.EXE").is_file());
	assert_eq!(
		leftovers(&s.path("tmp"), "liminal-setup-"),
		Vec::<String>::new(),
		"the temporary folder is removed"
	);
	let kept = s.path("app/.liminal/runner/lt-fizz-1.0.0-setup.exe");
	assert_eq!(
		std::fs::metadata(&kept).unwrap().len(),
		runner.len() as u64,
		"the copy kept in the install is the runner without its pack"
	);
	assert!(li_runner::appended::locate(&kept).is_none());

	// An uninstall from the kept copy runs from a temporary one and removes the whole stash.
	let out = std::process::Command::new(&kept)
		.env("HOME", s.path("home"))
		.env("XDG_DATA_HOME", s.path("home/data"))
		.env("TMPDIR", s.path("tmp"))
		.env("LIMINAL_UNINSTALL_FROM_TEMP", "1")
		.args(["--headless", "uninstall"])
		.output()
		.unwrap();
	assert!(
		out.status.success(),
		"{}",
		String::from_utf8_lossy(&out.stderr)
	);
	assert!(!s.path("app").exists(), "uninstall leaves nothing");
	assert_eq!(
		leftovers(&s.path("tmp"), "liminal-uninstall-"),
		Vec::<String>::new(),
		"the temporary copy is removed"
	);
}

/// Set for the child process that plays the person, to the scratch folder it installs in.
const PLAY: &str = "LI_TEST_PLAY_FOLDER";

/// A window's front end answers each page with every value it was shown, the flow's `install_dir`
/// beside the `install.path` the folder field binds, so the new folder has to win over the echo.
#[test]
fn a_folder_chosen_on_the_page_is_where_it_installs() {
	let Some(root) = std::env::var_os(PLAY).map(PathBuf::from) else {
		// The run writes shortcuts under the home folder, so it gets a process of its own.
		let s = Scratch::new();
		std::fs::create_dir_all(s.path("home/data")).unwrap();
		std::fs::create_dir_all(s.path("tmp")).unwrap();
		let status = std::process::Command::new(std::env::current_exe().unwrap())
			.args([
				"--exact",
				"a_folder_chosen_on_the_page_is_where_it_installs",
			])
			.env(PLAY, s.dir.path())
			.env("HOME", s.path("home"))
			.env("XDG_DATA_HOME", s.path("home/data"))
			.env("TMPDIR", s.path("tmp"))
			.status()
			.unwrap();
		assert!(status.success());
		return;
	};
	let (key, _) = generate_keypair().unwrap();
	let payload = root.join("payload.lip");
	std::fs::write(
		&payload,
		lip("lt-fizz", "windows-x86_64:web", "1.0.0", &key),
	)
	.unwrap();
	let chosen = root.join("chosen").to_string_lossy().into_owned();
	let cli = parse_args([
		"liminal-runner".into(),
		"install".into(),
		"--install-dir".into(),
		root.join("app").into_os_string(),
		"--lip".into(),
		payload.into_os_string(),
	])
	.unwrap();
	let session = Session::spawn(cli.runner);
	let mut picked = false;
	while let Some(event) = session.recv() {
		match event {
			RunEvent::Page { page } if page.kind != PageKind::Commit => {
				if picked {
					assert_eq!(page.vars["install.path"], chosen, "{}", page.step);
				}
				let mut state = page.state;
				state.insert("licence.accepted".into(), "yes".into());
				if page.step == "folder" {
					state.insert("install.path".into(), chosen.clone().into());
					picked = true;
				}
				session.answer(PageAnswer {
					action: "next".into(),
					state,
				});
			}
			RunEvent::Failed { message } => panic!("{message}"),
			_ => {}
		}
	}
	assert_eq!(session.install_dir().as_deref(), Some(chosen.as_str()));
	session.finish().unwrap();
	assert!(picked, "the flow has a folder page");
	assert!(Path::new(&chosen).join("FIZZ.EXE").is_file());
	assert!(!root.join("app").exists());
}

/// A silent install reports the folder it installed into, the one `--answer install.path=` chose, so
/// the WinUI 3 shell keeps its folder there as a windowed install does.
#[test]
fn a_headless_run_reports_the_folder_it_installed_into() {
	const PLAY_HEADLESS: &str = "LI_TEST_PLAY_HEADLESS";
	let Some(root) = std::env::var_os(PLAY_HEADLESS).map(PathBuf::from) else {
		let s = Scratch::new();
		std::fs::create_dir_all(s.path("home/data")).unwrap();
		std::fs::create_dir_all(s.path("tmp")).unwrap();
		let status = std::process::Command::new(std::env::current_exe().unwrap())
			.args([
				"--exact",
				"a_headless_run_reports_the_folder_it_installed_into",
			])
			.env(PLAY_HEADLESS, s.dir.path())
			.env("HOME", s.path("home"))
			.env("XDG_DATA_HOME", s.path("home/data"))
			.env("TMPDIR", s.path("tmp"))
			.status()
			.unwrap();
		assert!(status.success());
		return;
	};
	let (key, _) = generate_keypair().unwrap();
	let payload = root.join("payload.lip");
	std::fs::write(
		&payload,
		lip("lt-fizz", "windows-x86_64:web", "1.0.0", &key),
	)
	.unwrap();
	let chosen = root.join("chosen").to_string_lossy().into_owned();
	let cli = parse_args([
		"liminal-runner".into(),
		"install".into(),
		"--install-dir".into(),
		root.join("app").into_os_string(),
		"--lip".into(),
		payload.into_os_string(),
	])
	.unwrap();
	let mut answers = li_runner::parse_answers(&["licence.accepted=yes".to_owned()]).unwrap();
	answers.insert("install.path".into(), chosen.clone().into());
	let report = li_render_web::run_headless(cli.runner, answers);
	report.result.unwrap();
	assert_eq!(report.install_dir.as_deref(), Some(chosen.as_str()));
	assert!(Path::new(&chosen).join("FIZZ.EXE").is_file());
}
