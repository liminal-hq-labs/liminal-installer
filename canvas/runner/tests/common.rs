// What the runner's tests share: the root workspace's tools and a `.lip` built from an example.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;

/// The repository's root.
pub fn root() -> PathBuf {
	Path::new(env!("CARGO_MANIFEST_DIR"))
		.ancestors()
		.nth(2)
		.expect("canvas/runner sits two levels down")
		.to_path_buf()
}

/// Builds `liminst` and `liminal-runner-headless` in the root workspace and returns their folder.
pub fn root_tools() -> PathBuf {
	let target =
		std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root().join("target"), PathBuf::from);
	let built = Command::new(env!("CARGO"))
		.current_dir(root())
		.args([
			"build",
			"--locked",
			"-q",
			"-p",
			"li-cli",
			"-p",
			"li-render-web",
		])
		.env("CARGO_TARGET_DIR", &target)
		.status()
		.expect("cargo runs");
	assert!(built.success(), "the root tools build");
	target.join("debug")
}

/// Builds the `.lip` of an example's target into `out`.
pub fn lip(tools: &Path, example: &str, target: &str, out: &Path) -> PathBuf {
	let built = Command::new(tools.join("liminst"))
		.current_dir(root())
		.args(["build", "-C"])
		.arg(format!("examples/{example}"))
		.args(["-t", target, "--version", "1.0.0", "--output", "lip", "-o"])
		.arg(out)
		.output()
		.expect("liminst runs");
	assert!(
		built.status.success(),
		"{}",
		String::from_utf8_lossy(&built.stderr)
	);
	std::fs::read_dir(out)
		.unwrap()
		.filter_map(Result::ok)
		.map(|e| e.path())
		.find(|p| p.extension().is_some_and(|e| e == "lip"))
		.expect("a .lip")
}

/// A command whose home, data and temporary folders are inside `scratch`, so a run touches nothing of
/// the person's.
pub fn scratch_command(program: &Path, scratch: &Path) -> Command {
	for dir in ["home/data", "tmp"] {
		std::fs::create_dir_all(scratch.join(dir)).unwrap();
	}
	let mut command = Command::new(program);
	command
		.env("HOME", scratch.join("home"))
		.env("XDG_DATA_HOME", scratch.join("home/data"))
		.env("XDG_CONFIG_HOME", scratch.join("home/config"))
		.env("TMPDIR", scratch.join("tmp"));
	command
}
