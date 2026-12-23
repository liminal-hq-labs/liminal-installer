// `liminst build -t linux-x86_64:canvas`: the `.run` with a window, built with stand-in programs, and the script that picks one.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Enough of an x86-64 ELF program for the build to take it for one.
fn stand_in_runner(into: &Path) -> PathBuf {
	let dir = into.join("bin");
	std::fs::create_dir_all(&dir).unwrap();
	let mut bytes = b"\x7fELF\x02\x01".to_vec();
	bytes.resize(64, 0);
	bytes[18] = 0x3e;
	bytes.extend_from_slice(b"\0GLIBC_2.39\0");
	let runner = dir.join("liminal-canvas");
	std::fs::write(&runner, bytes).unwrap();
	std::fs::write(dir.join("NOTICE.txt"), b"notices").unwrap();
	runner
}

fn neutral(into: &Path) -> PathBuf {
	let to = into.join("neutral");
	let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/neutral");
	let status = Command::new("cp")
		.arg("-r")
		.arg(example)
		.arg(&to)
		.status()
		.unwrap();
	assert!(status.success());
	to
}

fn said(o: &Output) -> String {
	format!(
		"{}{}",
		String::from_utf8_lossy(&o.stdout),
		String::from_utf8_lossy(&o.stderr)
	)
}

/// Builds the Linux canvas `.run` and returns it, with what `liminst` printed.
fn build(project: &Path, out: &Path, runner_env: &str, extra: &[&str]) -> (PathBuf, String) {
	let engine = out.with_extension("engine");
	std::fs::write(&engine, b"not really the engine").unwrap();
	let o = Command::new(env!("CARGO_BIN_EXE_liminst"))
		// No runner from this checkout or this person's environment, unless the test names one.
		.env("LIMINST_CANVAS_HOST_RUNNER", runner_env)
		.arg("-C")
		.arg(project)
		.args(["build", "-t", "linux-x86_64:canvas", "--version", "1.0.0"])
		.args(["--output", "run", "-o"])
		.arg(out)
		.arg("--engine")
		.arg(&engine)
		.args(extra)
		.output()
		.unwrap();
	assert!(o.status.success(), "{}", said(&o));
	let run = std::fs::read_dir(out)
		.unwrap()
		.map(|e| e.unwrap().path())
		.find(|p| p.extension().is_some_and(|x| x == "run"))
		.expect("a .run");
	(run, said(&o))
}

fn listed(run: &Path) -> Vec<String> {
	let o = Command::new("sh").arg(run).arg("--list").output().unwrap();
	assert!(o.status.success(), "{}", said(&o));
	let mut names: Vec<String> = String::from_utf8_lossy(&o.stdout)
		.lines()
		.map(str::to_owned)
		.collect();
	names.sort();
	names
}

fn engine_line(run: &Path) -> String {
	String::from_utf8_lossy(&std::fs::read(run).unwrap())
		.lines()
		.find(|l| l.starts_with("ENGINE="))
		.unwrap()
		.to_owned()
}

#[test]
fn a_run_with_a_runner_carries_the_window_the_engine_and_the_script() {
	let tmp = tempfile::tempdir().unwrap();
	let project = neutral(tmp.path());
	let runner = stand_in_runner(tmp.path());
	let theme = project.join("installer/themes/neutral/canvas");
	std::fs::create_dir_all(&theme).unwrap();
	std::fs::write(theme.join("dark.json"), r##"{ "roles": {} }"##).unwrap();
	let (run, log) = build(
		&project,
		&tmp.path().join("out"),
		"",
		&["--canvas-host-runner", runner.to_str().unwrap()],
	);
	assert_eq!(
		listed(&run),
		[
			"engine/NOTICE.txt",
			"engine/liminal-canvas",
			"engine/liminal-engine",
			"engine/liminal-setup",
			"engine/theme-dark.json",
			"payload.lip",
		]
	);
	assert_eq!(engine_line(&run), "ENGINE='engine/liminal-setup'");
	assert!(log.contains("glibc 2.39"), "{log}");
}

#[test]
fn without_a_linux_runner_the_run_is_the_terminal_one_and_says_why() {
	let tmp = tempfile::tempdir().unwrap();
	let project = neutral(tmp.path());
	let plain = ["engine/liminal-engine", "payload.lip"];

	let (run, log) = build(&project, &tmp.path().join("none"), "", &[]);
	assert_eq!(listed(&run), plain);
	assert_eq!(engine_line(&run), "ENGINE='engine/liminal-engine'");
	assert!(log.contains("canvas-runner-missing"), "{log}");

	let windows = tmp.path().join("liminal-canvas.exe");
	std::fs::write(&windows, b"MZ not a Linux program").unwrap();
	let (run, log) = build(
		&project,
		&tmp.path().join("wrong"),
		windows.to_str().unwrap(),
		&[],
	);
	assert_eq!(listed(&run), plain);
	assert!(log.contains("canvas-runner-not-linux"), "{log}");
}

fn program(path: &Path, text: &str) {
	std::fs::write(path, text).unwrap();
	std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// Runs the carried script with stand-ins for the two programs, each of which says who it is and
/// what it was given.
#[test]
fn the_script_opens_a_window_only_where_one_can_and_else_runs_the_terminal_engine() {
	let tmp = tempfile::tempdir().unwrap();
	let project = neutral(tmp.path());
	let runner = stand_in_runner(tmp.path());
	let (run, _) = build(
		&project,
		&tmp.path().join("out"),
		runner.to_str().unwrap(),
		&[],
	);
	let prefix = tmp.path().join("a prefix");
	let o = Command::new("sh")
		.arg(&run)
		.arg("--noexec")
		.arg("--prefix")
		.arg(&prefix)
		.output()
		.unwrap();
	assert!(o.status.success(), "{}", said(&o));
	let engine = prefix.join("engine");
	program(
		&engine.join("liminal-engine"),
		"#!/bin/sh\necho \"engine $*\"\nexit 7\n",
	);

	let go = |probe: i32, window: i32, env: &[(&str, &str)], args: &[&str]| {
		program(
			&engine.join("liminal-canvas"),
			&format!(
				"#!/bin/sh\n[ \"$1\" = --probe ] && exit {probe}\necho \"window $*\"\nexit {window}\n"
			),
		);
		let o = Command::new(engine.join("liminal-setup"))
			.args(args)
			.env_remove("DISPLAY")
			.env_remove("WAYLAND_DISPLAY")
			.env_remove("WAYLAND_SOCKET")
			.envs(env.iter().copied())
			.output()
			.unwrap();
		(
			String::from_utf8_lossy(&o.stdout).trim().to_owned(),
			o.status.code().unwrap(),
		)
	};
	let x = [("DISPLAY", ":1")];
	let args = ["install", "--from", "a b"];
	let terminal = ("engine install --from a b".to_owned(), 7);
	let window = |code| ("window install --from a b".to_owned(), code);

	assert_eq!(go(0, 0, &x, &args), window(0));
	assert_eq!(go(0, 3, &[("WAYLAND_DISPLAY", "w")], &args), window(3));
	assert_eq!(go(0, 1, &x, &args), window(1), "a failed run is not rerun");
	assert_eq!(go(0, 0, &[], &args), terminal, "no display");
	assert_eq!(go(4, 0, &x, &args), terminal, "the probe says no");
	assert_eq!(go(127, 0, &x, &args), terminal, "the program cannot load");
	let (out, code) = go(0, 4, &x, &args);
	assert_eq!((out.lines().last(), code), (Some(terminal.0.as_str()), 7));
	assert_eq!(
		go(0, 0, &x, &["install", "--text", "--from", "a b"]),
		terminal
	);
	assert_eq!(
		go(0, 0, &x, &["install", "--from", "a b", "--headless"]),
		("engine install --from a b --headless".to_owned(), 7)
	);
}
