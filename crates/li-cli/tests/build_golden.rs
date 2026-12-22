// A golden of `liminst build` and `liminst check` on every example project and target.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! For every target of every project under `examples/`, run `liminst build` with stand-in
//! runtimes and a fixed version, then compare the printed lines and each written file's size and
//! SHA-256 with `tests/golden/build/<example>.txt`. `liminst check` is recorded the same way.
//! `LI_UPDATE_GOLDEN=1` writes the goldens.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};

fn examples() -> PathBuf {
	Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

fn golden_dir() -> PathBuf {
	Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/build")
}

/// Runs `liminst` with an empty `PATH`, so a build tool that is installed on this machine (such
/// as `dpkg-deb`) does not change what is written.
fn liminst(project: &Path, args: &[&str], extra: &[&Path]) -> std::process::Output {
	let no_tools = tempfile::tempdir().unwrap();
	Command::new(env!("CARGO_BIN_EXE_liminst"))
		.env("PATH", no_tools.path())
		// No canvas runner, even when this checkout has built one.
		.env("LIMINST_CANVAS_RUNNER", "")
		.arg("-C")
		.arg(project)
		.args(args)
		.args(extra)
		.output()
		.unwrap()
}

/// Every file under `dir`, sorted, as `sha256  size  relative/path`.
fn tree(dir: &Path, base: &Path, into: &mut Vec<String>) {
	let mut entries: Vec<_> = std::fs::read_dir(dir)
		.unwrap()
		.map(|e| e.unwrap().path())
		.collect();
	entries.sort();
	for path in entries {
		let rel = path
			.strip_prefix(base)
			.unwrap()
			.to_string_lossy()
			.into_owned();
		let meta = std::fs::symlink_metadata(&path).unwrap();
		if meta.file_type().is_symlink() {
			let to = std::fs::read_link(&path).unwrap();
			into.push(format!("symlink  {rel} -> {}", to.display()));
		} else if meta.is_dir() {
			tree(&path, base, into);
		} else {
			let bytes = std::fs::read(&path).unwrap();
			let sum = Sha256::digest(&bytes);
			into.push(format!("{sum:x}  {:>9}  {rel}", bytes.len()));
		}
	}
}

fn scrub(text: &str, tmp: &Path) -> String {
	text.replace(&tmp.to_string_lossy().into_owned(), "<tmp>")
}

fn record(example: &str) -> String {
	let project = examples().join(example);
	let tmp = tempfile::tempdir().unwrap();
	let tmp_path = tmp.path().canonicalize().unwrap();
	let runtime = tmp_path.join("SETUP.EXE");
	std::fs::write(&runtime, vec![0x4du8; 140_000]).unwrap();
	let toml = std::fs::read_to_string(project.join("installer/installer.toml")).unwrap();
	let doc: toml::Table = toml::from_str(&toml).unwrap();
	let mut ids = Vec::new();
	for t in doc["target"].as_array().unwrap() {
		let id = t["id"].as_str().unwrap();
		let renderer = t["renderer"].as_str().unwrap();
		ids.push(format!("{id}:{renderer}"));
	}
	let mut out = String::new();

	let checked = liminst(&project, &["check"], &[]);
	let _ = writeln!(out, "== check (exit {})", checked.status.code().unwrap());
	out.push_str(&String::from_utf8_lossy(&checked.stdout));
	out.push_str(&String::from_utf8_lossy(&checked.stderr));
	let checked = liminst(&project, &["check", "--json"], &[]);
	let _ = writeln!(
		out,
		"== check --json (exit {})",
		checked.status.code().unwrap()
	);
	out.push_str(&String::from_utf8_lossy(&checked.stdout));

	for (n, id) in ids.iter().enumerate() {
		let dir = tmp_path.join(format!("out{n}"));
		let o = liminst(
			&project,
			&[
				"build",
				"-t",
				id,
				"--version",
				"1.2.3",
				"--dos-runtime",
				&runtime.to_string_lossy(),
				"--win32-runtime",
				&runtime.to_string_lossy(),
				"--win16-runtime",
				&runtime.to_string_lossy(),
				"-o",
			],
			&[&dir],
		);
		let _ = writeln!(out, "== build {id} (exit {})", o.status.code().unwrap());
		out.push_str(
			&scrub(&String::from_utf8_lossy(&o.stdout), &tmp_path)
				.replace(&format!("out{n}"), "out"),
		);
		let err = scrub(&String::from_utf8_lossy(&o.stderr), &tmp_path)
			.replace(&format!("out{n}"), "out");
		if !err.is_empty() {
			let _ = writeln!(out, "-- stderr");
			out.push_str(&err);
		}
		let mut files = Vec::new();
		if dir.is_dir() {
			tree(&dir, &dir, &mut files);
		}
		let _ = writeln!(out, "-- files");
		for f in files {
			let _ = writeln!(out, "{f}");
		}
	}
	out
}

fn check(example: &str) {
	let got = record(example);
	let path = golden_dir().join(format!("{example}.txt"));
	if std::env::var_os("LI_UPDATE_GOLDEN").is_some() {
		std::fs::create_dir_all(golden_dir()).unwrap();
		std::fs::write(&path, &got).unwrap();
		return;
	}
	let want = std::fs::read_to_string(&path)
		.unwrap_or_else(|e| panic!("{}: {e}; run with LI_UPDATE_GOLDEN=1", path.display()));
	assert_eq!(got, want, "the build output of `{example}` changed");
}

#[test]
fn lt_fizz() {
	check("lt-fizz");
}

#[test]
fn planboard() {
	check("planboard");
}

#[test]
fn neutral() {
	check("neutral");
}

#[test]
fn startup_helper() {
	check("startup-helper");
}

#[test]
fn tauri_notes() {
	check("tauri-notes");
}

#[test]
fn json_report_matches_the_files_and_the_text() {
	let project = examples().join("lt-fizz");
	let tmp = tempfile::tempdir().unwrap();
	let runtime = tmp.path().join("SETUP.EXE");
	std::fs::write(&runtime, vec![0x4du8; 140_000]).unwrap();
	let out = tmp.path().join("out");
	let o = liminst(
		&project,
		&[
			"build",
			"-t",
			"dos-x86",
			"--version",
			"1.2.3",
			"--json",
			"--dos-runtime",
			&runtime.to_string_lossy(),
			"-o",
		],
		&[&out],
	);
	assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
	let text = String::from_utf8(o.stdout).unwrap();
	assert!(
		text.contains("\n\t\"artefacts\": ["),
		"tab-indented: {text}"
	);
	let json: serde_json::Value = serde_json::from_str(&text).unwrap();
	assert_eq!(json["target"], "dos-x86:tui-retro");
	assert_eq!(json["version"], "1.2.3");
	assert_eq!(json["warnings"].as_array().unwrap().len(), 3);
	let artefacts = json["artefacts"].as_array().unwrap();
	let kinds: Vec<&str> = artefacts
		.iter()
		.map(|a| a["kind"].as_str().unwrap())
		.collect();
	assert_eq!(kinds, ["files", "floppy-1440", "zip"]);
	for a in artefacts {
		let path = Path::new(a["path"].as_str().unwrap());
		assert!(path.starts_with(&out));
		if path.is_file() {
			let bytes = std::fs::read(path).unwrap();
			assert_eq!(a["bytes"], bytes.len());
			assert_eq!(a["sha256"], format!("{:x}", Sha256::digest(&bytes)));
		} else {
			assert!(a.get("sha256").is_none(), "a folder has no hash");
		}
	}
}
