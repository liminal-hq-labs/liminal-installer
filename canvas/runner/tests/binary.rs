// The program itself with no window: install, repair and uninstall, parity with the web runner, pictures and exit codes.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

#![cfg(target_os = "linux")]

mod common;

use std::path::{Path, PathBuf};
use std::process::Output;

use common::{lip, root, root_tools, scratch_command};
use li_canvas_view::frame::decode_png;
use serde_json::Value;

const CANVAS: &str = env!("CARGO_BIN_EXE_liminal-canvas");

fn scratch() -> tempfile::TempDir {
	tempfile::tempdir().unwrap()
}

fn ok(output: &Output) {
	assert!(
		output.status.success(),
		"{:?}\n{}\n{}",
		output.status,
		String::from_utf8_lossy(&output.stdout),
		String::from_utf8_lossy(&output.stderr)
	);
}

fn install(program: &Path, scratch: &Path, lip: &Path, dir: &Path, events: &Path) -> Output {
	scratch_command(program, scratch)
		.args([
			"--headless",
			"--answer",
			"licence.accepted=yes",
			"--install-dir",
		])
		.arg(dir)
		.arg("--events")
		.arg(events)
		.args(["install", "--lip"])
		.arg(lip)
		.output()
		.unwrap()
}

/// The events both runners must agree on: every one but the progress readings, whose number depends
/// on timing, with the free space blanked.
fn comparable(path: &Path) -> Vec<Value> {
	std::fs::read_to_string(path)
		.unwrap()
		.lines()
		.map(|line| serde_json::from_str::<Value>(line).unwrap())
		.filter(|event| event["type"] != "progress")
		.map(|mut event| {
			if let Some(vars) = event
				.pointer_mut("/page/vars")
				.and_then(Value::as_object_mut)
			{
				for (key, value) in vars {
					if key.starts_with("system.free_space") {
						*value = Value::Null;
					}
				}
			}
			event
		})
		.collect()
}

#[test]
fn headless_installs_repairs_and_uninstalls_like_the_web_runner() {
	let tools = root_tools();
	let work = scratch();
	let lip = lip(
		&tools,
		"neutral",
		"linux-x86_64:canvas",
		&work.path().join("build"),
	);
	let dir = work.path().join("app");

	// The web runner first, then the same install by this program in the same place.
	let web = work.path().join("web.jsonl");
	ok(&install(
		&tools.join("liminal-runner-headless"),
		&work.path().join("web"),
		&lip,
		&dir,
		&web,
	));
	std::fs::remove_dir_all(&dir).unwrap();

	// The setup's sidecar files sit beside the program; a copy of it stands in for a setup.
	let setup = work.path().join("setup");
	std::fs::create_dir_all(&setup).unwrap();
	let program = setup.join("liminal-canvas");
	std::fs::copy(CANVAS, &program).unwrap();
	std::fs::write(setup.join("NOTICE.txt"), "notices\n").unwrap();
	std::fs::copy(
		root().join("assets/icons/dist/installer.ico"),
		setup.join("setup.ico"),
	)
	.unwrap();

	let mine = work.path().join("canvas.jsonl");
	let home = work.path().join("canvas");
	ok(&install(&program, &home, &lip, &dir, &mine));
	assert_eq!(comparable(&mine), comparable(&web));

	let kept = dir.join(".liminal/runner");
	for name in ["liminal-canvas", "payload.lip", "NOTICE.txt", "setup.ico"] {
		assert!(kept.join(name).is_file(), "{name} is kept");
	}

	// Repair and uninstall are the kept program's, with nothing but its place to go on.
	let kept = kept.join("liminal-canvas");
	ok(&scratch_command(&kept, &home)
		.args(["--headless", "repair"])
		.output()
		.unwrap());
	ok(&scratch_command(&kept, &home)
		.env("LIMINAL_UNINSTALL_FROM_TEMP", "1")
		.args(["--headless", "uninstall"])
		.output()
		.unwrap());
	assert!(!dir.exists(), "nothing is left of the install");
	let left: Vec<_> = std::fs::read_dir(home.join("tmp"))
		.unwrap()
		.map(|e| e.unwrap().file_name())
		.collect();
	assert!(
		left.is_empty(),
		"nothing is left in the temporary folder: {left:?}"
	);
}

#[test]
fn a_shot_is_the_views_golden_for_the_same_page() {
	let tools = root_tools();
	let work = scratch();
	let lip = lip(
		&tools,
		"lt-fizz",
		"windows-x86_64:web",
		&work.path().join("build"),
	);
	let out: PathBuf = work.path().join("welcome.png");
	ok(&scratch_command(Path::new(CANVAS), work.path())
		.args(["--shot", "welcome", "--theme", "light", "--out"])
		.arg(&out)
		.arg("--install-dir")
		.arg(work.path().join("app"))
		.args(["install", "--lip"])
		.arg(&lip)
		.output()
		.unwrap());
	let golden = root().join("canvas/view/tests/golden/lt-fizz/01-welcome-light-1x.png");
	assert!(
		decode_png(&std::fs::read(out).unwrap()) == decode_png(&std::fs::read(golden).unwrap()),
		"the shot differs from the golden"
	);
	assert!(
		!work.path().join("app").exists(),
		"a picture installs nothing"
	);

	let missing = scratch_command(Path::new(CANVAS), work.path())
		.args([
			"--shot",
			"nowhere",
			"--answer",
			"licence.accepted=yes",
			"--out",
		])
		.arg(work.path().join("none.png"))
		.arg("--install-dir")
		.arg(work.path().join("app2"))
		.args(["install", "--lip"])
		.arg(&lip)
		.output()
		.unwrap();
	assert_eq!(missing.status.code(), Some(1));
	assert!(String::from_utf8_lossy(&missing.stderr).contains("no page for the step `nowhere`"));
}

#[test]
fn bad_arguments_exit_2_and_help_exits_0() {
	let work = scratch();
	for (args, code) in [
		(&["--no-such-option"][..], 2),
		(&["--headless", "--answer", "broken"], 2),
		(&["--shot", "welcome"], 2),
		(&["--help"], 0),
		(&["--version"], 0),
	] {
		let output = scratch_command(Path::new(CANVAS), work.path())
			.args(args)
			.output()
			.unwrap();
		assert_eq!(output.status.code(), Some(code), "{args:?}");
	}
}

#[test]
fn no_display_is_exit_4_and_changes_nothing() {
	let tools = root_tools();
	let work = scratch();
	let lip = lip(
		&tools,
		"neutral",
		"linux-x86_64:canvas",
		&work.path().join("build"),
	);
	let output = scratch_command(Path::new(CANVAS), work.path())
		.env_remove("DISPLAY")
		.env_remove("WAYLAND_DISPLAY")
		.env_remove("WAYLAND_SOCKET")
		.arg("--install-dir")
		.arg(work.path().join("app"))
		.args(["install", "--lip"])
		.arg(&lip)
		.output()
		.unwrap();
	assert_eq!(
		output.status.code(),
		Some(4),
		"{}",
		String::from_utf8_lossy(&output.stderr)
	);
	assert!(!work.path().join("app").exists());
}

#[test]
fn a_probe_says_whether_a_window_can_open_and_starts_nothing() {
	let work = scratch();
	let output = scratch_command(Path::new(CANVAS), work.path())
		.env_remove("DISPLAY")
		.env_remove("WAYLAND_DISPLAY")
		.env_remove("WAYLAND_SOCKET")
		.arg("--probe")
		.output()
		.unwrap();
	assert_eq!(output.status.code(), Some(4));
	assert!(String::from_utf8_lossy(&output.stderr).contains("cannot show a window"));
}

#[test]
fn the_raw_one_file_setup_keeps_what_it_carries() {
	let tools = root_tools();
	let work = scratch();
	// `liminst` appends whatever runner it is given, so this program stands in for the Windows one.
	let beside = work.path().join("runner");
	std::fs::create_dir_all(&beside).unwrap();
	let runner = beside.join("liminal-canvas.exe");
	std::fs::copy(CANVAS, &runner).unwrap();
	std::fs::write(beside.join("NOTICE.txt"), "notices\n").unwrap();
	let out = work.path().join("out");
	ok(&std::process::Command::new(tools.join("liminst"))
		.current_dir(root())
		.args([
			"build",
			"-C",
			"examples/neutral",
			"-t",
			"windows-x86_64:canvas",
		])
		.args([
			"--version",
			"1.0.0",
			"--output",
			"setup-exe-raw",
			"--canvas-runner",
		])
		.arg(&runner)
		.arg("-o")
		.arg(&out)
		.output()
		.unwrap());
	let setup = std::fs::read_dir(&out)
		.unwrap()
		.map(|e| e.unwrap().path())
		.find(|p| p.to_string_lossy().ends_with("-setup-raw.exe"))
		.expect("the raw setup");
	use std::os::unix::fs::PermissionsExt;
	std::fs::set_permissions(&setup, std::fs::Permissions::from_mode(0o755)).unwrap();

	let dir = work.path().join("app");
	ok(&scratch_command(&setup, work.path())
		.args([
			"--headless",
			"--answer",
			"licence.accepted=yes",
			"--install-dir",
		])
		.arg(&dir)
		.output()
		.unwrap());
	let kept = dir.join(".liminal/runner");
	assert_eq!(
		std::fs::read_to_string(kept.join("NOTICE.txt")).unwrap(),
		"notices\n"
	);
	let left: Vec<_> = std::fs::read_dir(work.path().join("tmp"))
		.unwrap()
		.map(|e| e.unwrap().file_name())
		.collect();
	assert!(
		left.is_empty(),
		"nothing is left in the temporary folder: {left:?}"
	);
}
