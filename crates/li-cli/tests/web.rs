// `liminst build -t <os-arch>:web`: the staged runner bundle, with a placeholder or a named runner.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn example(name: &str) -> PathBuf {
	Path::new(env!("CARGO_MANIFEST_DIR"))
		.join("../../examples")
		.join(name)
}

fn build(name: &str, target: &str, out: &Path, extra: &[&str]) -> std::process::Output {
	Command::new(env!("CARGO_BIN_EXE_liminst"))
		.arg("-C")
		.arg(example(name))
		.args(["build", "-t", target, "--version", "1.0.0", "-o"])
		.arg(out)
		.args(extra)
		.output()
		.unwrap()
}

fn manifest(dir: &Path) -> Value {
	serde_json::from_slice(&std::fs::read(dir.join("manifest.json")).unwrap()).unwrap()
}

#[test]
fn a_web_target_stages_the_bundle_with_a_placeholder_runner() {
	for (name, target, look, window) in [
		("lt-fizz", "windows-x86_64:web", "win11", (1100, 720)),
		("planboard", "macos-aarch64:web", "afterglow", (1024, 720)),
	] {
		let tmp = tempfile::tempdir().unwrap();
		let o = build(name, target, tmp.path(), &[]);
		assert!(
			o.status.success(),
			"{name}: {}",
			String::from_utf8_lossy(&o.stderr)
		);
		let dir = tmp.path().join("web");
		assert!(dir.join("payload.lip").is_file(), "{name}");
		assert!(dir.join("liminal-runner.placeholder").is_file(), "{name}");
		assert!(
			dir.join("project/installer/installer.toml").is_file(),
			"{name}"
		);
		assert!(
			dir.join("project/installer/flows/install.flow.json")
				.is_file(),
			"{name}"
		);
		let m = manifest(&dir);
		assert_eq!(m["target"], target);
		assert_eq!(m["look"], look);
		assert_eq!(m["window"]["width"], window.0);
		assert_eq!(m["window"]["height"], window.1);
		assert_eq!(m["runner"]["placeholder"], true);
		assert_eq!(m["payload"]["file"], "payload.lip");
		let size = std::fs::metadata(dir.join("payload.lip")).unwrap().len();
		assert_eq!(m["payload"]["size"], size);
		let stdout = String::from_utf8_lossy(&o.stdout);
		assert!(stdout.contains("web: "), "{stdout}");
	}
}

#[test]
fn a_named_runner_is_carried_in_the_bundle() {
	let tmp = tempfile::tempdir().unwrap();
	let runner = tmp.path().join("my-runner");
	std::fs::write(&runner, b"#!/bin/sh\nexit 0\n").unwrap();
	let out = tmp.path().join("out");
	let o = build(
		"lt-fizz",
		"windows-x86_64:web",
		&out,
		&["--web-runner", runner.to_str().unwrap(), "--output", "web"],
	);
	assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
	let dir = out.join("web");
	assert!(
		dir.join("liminal-runner.exe").is_file(),
		"a Windows target gets .exe"
	);
	assert!(!dir.join("liminal-runner.placeholder").exists());
	let m = manifest(&dir);
	assert_eq!(m["runner"]["placeholder"], false);
	assert_eq!(m["runner"]["file"], "liminal-runner.exe");
	assert_eq!(m["runner"]["sha256"].as_str().map(str::len), Some(64));
}

/// A copy of an example project, so a test can change its `installer.toml`.
fn copy_of(name: &str, into: &Path) -> PathBuf {
	let to = into.join(name);
	let status = Command::new("cp")
		.arg("-r")
		.arg(example(name))
		.arg(&to)
		.status()
		.unwrap();
	assert!(status.success());
	to
}

fn build_in(project: &Path, target: &str, out: &Path, extra: &[&str]) -> std::process::Output {
	Command::new(env!("CARGO_BIN_EXE_liminst"))
		.arg("-C")
		.arg(project)
		.args(["build", "-t", target, "--version", "1.0.0", "-o"])
		.arg(out)
		.args(extra)
		.output()
		.unwrap()
}

/// The packs a one-file setup carries, read from its trailer.
fn trailer_of(file: &[u8]) -> li_retro::chooser::Trailer {
	li_retro::chooser::Trailer::parse(
		&file[file.len() - li_retro::chooser::TRAILER_LEN..],
		file.len() as u64,
	)
	.expect("a LISETUP2 trailer")
}

#[test]
fn setup_exe_is_the_first_stage_with_the_modern_pack_inside() {
	let tmp = tempfile::tempdir().unwrap();
	let runner = tmp.path().join("my-runner");
	std::fs::write(&runner, b"MZ not really a runner").unwrap();
	let stub = tmp.path().join("SETUP.EXE");
	std::fs::write(&stub, b"MZ not really a first stage").unwrap();
	let out = tmp.path().join("out");
	let o = build(
		"lt-fizz",
		"windows-x86_64:web",
		&out,
		&[
			"--web-runner",
			runner.to_str().unwrap(),
			"--win32-runtime",
			stub.to_str().unwrap(),
		],
	);
	assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
	let setup = out.join("lt-fizz-1.0.0-setup.exe");
	assert!(String::from_utf8_lossy(&o.stdout).contains("setup-exe"));
	// The old runner-plus-pack file is its own output now.
	assert!(!out.join("lt-fizz-1.0.0-setup-raw.exe").exists());

	let file = std::fs::read(&setup).unwrap();
	let t = trailer_of(&file);
	assert!(t.classic.is_none(), "no fallback named, so no classic pack");
	// Nothing written, no fallback: the setting defaults to the bootstrapper.
	assert_eq!(t.webview2, li_retro::chooser::Webview2::Bootstrap);
	assert_eq!(t.stub_len(), "MZ not really a first stage".len() as u64);
	let m = t.modern.unwrap();
	let unpacked = tmp.path().join("unpacked");
	let mut src = li_lpk::host::FileRange::open(&setup, m.offset, m.len).unwrap();
	li_lpk::host::unpack_from(&mut src, Some(&unpacked), false).unwrap();
	assert_eq!(
		std::fs::read(unpacked.join("liminal-runner.exe")).unwrap(),
		b"MZ not really a runner"
	);
	assert_eq!(
		std::fs::read(unpacked.join("payload.lip")).unwrap(),
		std::fs::read(out.join("web/payload.lip")).unwrap()
	);
	assert_eq!(
		std::fs::read(unpacked.join("manifest.json")).unwrap(),
		std::fs::read(out.join("web/manifest.json")).unwrap()
	);

	// No runner, no setup (and the build says why); another system gets none either.
	let bare = tmp.path().join("bare");
	let o = build("lt-fizz", "windows-x86_64:web", &bare, &[]);
	assert!(o.status.success());
	assert!(!bare.join("lt-fizz-1.0.0-setup.exe").exists());
	assert!(String::from_utf8_lossy(&o.stdout).contains("needs the web runner"));
	let mac = tmp.path().join("mac");
	let o = build(
		"planboard",
		"macos-aarch64:web",
		&mac,
		&["--web-runner", runner.to_str().unwrap()],
	);
	assert!(o.status.success());
	assert!(!mac.join("planboard-1.0.0-setup.exe").exists());
}

#[test]
fn a_fallback_puts_the_classic_setup_inside_the_one_file() {
	let tmp = tempfile::tempdir().unwrap();
	let project = copy_of("lt-fizz", tmp.path());
	let toml = project.join("installer/installer.toml");
	let text = std::fs::read_to_string(&toml).unwrap();
	let text = text.replace(
		"renderer = \"web\"\n",
		"renderer = \"web\"\nfallback = \"windows-x86:win32-classic\"\n",
	);
	assert!(text.contains("fallback"));
	std::fs::write(&toml, text).unwrap();
	let runner = tmp.path().join("my-runner");
	std::fs::write(&runner, b"MZ not really a runner").unwrap();
	let stub = tmp.path().join("SETUP.EXE");
	std::fs::write(&stub, b"MZ not really a first stage").unwrap();
	let out = tmp.path().join("out");
	let o = build_in(
		&project,
		"windows-x86_64:web",
		&out,
		&[
			"--web-runner",
			runner.to_str().unwrap(),
			"--win32-runtime",
			stub.to_str().unwrap(),
		],
	);
	assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
	let file = std::fs::read(out.join("lt-fizz-1.0.0-setup.exe")).unwrap();
	let t = trailer_of(&file);
	let c = t.classic.expect("the classic pack");
	assert_eq!(t.webview2, li_retro::chooser::Webview2::Fallback);
	// The classic pack is the fallback target's own SETUP.LPK, byte for byte.
	let classic_out = tmp.path().join("classic");
	let o = build_in(
		&project,
		"windows-x86:win32-classic",
		&classic_out,
		&["--win32-runtime", stub.to_str().unwrap()],
	);
	assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
	assert_eq!(
		&file[c.offset as usize..(c.offset + c.len) as usize],
		std::fs::read(classic_out.join("win32/SETUP.LPK")).unwrap()
	);
	assert_eq!(t.stub_len(), "MZ not really a first stage".len() as u64);

	// What the target writes for `webview2` reaches the trailer, with a fallback or not.
	for (word, want) in [
		("bootstrap", li_retro::chooser::Webview2::Bootstrap),
		("require", li_retro::chooser::Webview2::Require),
		("fallback", li_retro::chooser::Webview2::Fallback),
	] {
		let original = std::fs::read_to_string(&toml).unwrap();
		let text = original.replace(
			"fallback = \"windows-x86:win32-classic\"\n",
			&format!("fallback = \"windows-x86:win32-classic\"\nwindow.webview2 = \"{word}\"\n"),
		);
		std::fs::write(&toml, &text).unwrap();
		let dir = tmp.path().join(format!("w-{word}"));
		let o = build_in(
			&project,
			"windows-x86_64:web",
			&dir,
			&[
				"--web-runner",
				runner.to_str().unwrap(),
				"--win32-runtime",
				stub.to_str().unwrap(),
			],
		);
		std::fs::write(&toml, original).unwrap();
		assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
		let file = std::fs::read(dir.join("lt-fizz-1.0.0-setup.exe")).unwrap();
		assert_eq!(trailer_of(&file).webview2, want, "{word}");
	}

	// A fallback that is not a classic Windows setup cannot be run by the first stage.
	let text = std::fs::read_to_string(&toml)
		.unwrap()
		.replace("windows-x86:win32-classic", "linux-x86_64:tui");
	std::fs::write(&toml, text).unwrap();
	let again = tmp.path().join("again");
	let o = build_in(
		&project,
		"windows-x86_64:web",
		&again,
		&[
			"--web-runner",
			runner.to_str().unwrap(),
			"--win32-runtime",
			stub.to_str().unwrap(),
		],
	);
	assert!(!o.status.success());
}

#[test]
fn setup_exe_raw_is_the_runner_with_the_payload_appended() {
	let tmp = tempfile::tempdir().unwrap();
	let runner = tmp.path().join("my-runner");
	std::fs::write(&runner, b"MZ not really a runner").unwrap();
	let out = tmp.path().join("out");
	let o = build(
		"lt-fizz",
		"windows-x86_64:web",
		&out,
		&[
			"--web-runner",
			runner.to_str().unwrap(),
			"--output",
			"web",
			"--output",
			"setup-exe-raw",
		],
	);
	assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
	let setup = out.join("lt-fizz-1.0.0-setup-raw.exe");
	assert!(!out.join("lt-fizz-1.0.0-setup.exe").exists());
	let located = li_runner::appended::locate(&setup).expect("a trailer");
	assert_eq!(located.offset, "MZ not really a runner".len() as u64);
	let unpacked = tmp.path().join("unpacked");
	li_runner::appended::unpack(&setup, located, &unpacked).unwrap();
	assert_eq!(
		std::fs::read(unpacked.join("payload.lip")).unwrap(),
		std::fs::read(out.join("web/payload.lip")).unwrap()
	);
}

#[test]
fn the_bundled_payload_names_the_web_target() {
	let tmp = tempfile::tempdir().unwrap();
	let o = build("lt-fizz", "windows-x86_64:web", tmp.path(), &[]);
	assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
	let bytes = std::fs::read(tmp.path().join("web/payload.lip")).unwrap();
	let lip = li_pack::Lip::parse(&bytes).unwrap();
	assert_eq!(
		li_engine::bundle::bundled_target(&lip).as_deref(),
		Some("windows-x86_64:web")
	);
}

#[test]
fn an_explicit_output_list_without_web_skips_the_bundle() {
	let tmp = tempfile::tempdir().unwrap();
	let o = build(
		"lt-fizz",
		"windows-x86_64:web",
		tmp.path(),
		&["--output", "msix"],
	);
	assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
	assert!(!tmp.path().join("web").exists());
	assert!(tmp.path().join("AppxManifest.xml").is_file());
}
