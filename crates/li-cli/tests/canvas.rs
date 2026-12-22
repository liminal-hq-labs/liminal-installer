// `liminst build -t windows-x86_64:canvas`: the one-file setup with a stand-in canvas runner inside.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::path::{Path, PathBuf};
use std::process::Command;

use li_retro::chooser::{CANVAS_FLOOR_BUILD, Runtime, TRAILER_LEN, Trailer};

const RUNNER: &[u8] = b"MZ not really the canvas runner";
const STUB: &[u8] = b"MZ not really a first stage";
const LIGHT: &str = r##"{ "roles": { "surface.app": "#f3f3f3" } }"##;

/// A copy of `lt-fizz` with a `windows-x86_64:canvas` target drawn with `fizz-modern`, which gets a light
/// colour file. `extra` is appended to the target.
fn canvas_project(into: &Path, extra: &str) -> PathBuf {
	let to = into.join("lt-fizz");
	let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/lt-fizz");
	let status = Command::new("cp")
		.arg("-r")
		.arg(example)
		.arg(&to)
		.status()
		.unwrap();
	assert!(status.success());
	let toml = to.join("installer/installer.toml");
	let mut text = std::fs::read_to_string(&toml).unwrap();
	text.push_str(&format!(
		"\n[[target]]\nid = \"windows-x86_64\"\nrenderer = \"canvas\"\ntheme = \"fizz-modern\"\noutputs = [\"setup-exe\"]\n{extra}"
	));
	std::fs::write(&toml, text).unwrap();
	let theme = to.join("installer/themes/fizz-modern/canvas");
	std::fs::create_dir_all(&theme).unwrap();
	std::fs::write(theme.join("light.json"), LIGHT).unwrap();
	to
}

fn build(project: &Path, out: &Path, extra: &[&str]) -> std::process::Output {
	Command::new(env!("CARGO_BIN_EXE_liminst"))
		// No runner from this checkout or this person's environment.
		.env("LIMINST_CANVAS_RUNNER", "")
		.arg("-C")
		.arg(project)
		.args([
			"build",
			"-t",
			"windows-x86_64:canvas",
			"--version",
			"1.0.0",
			"-o",
		])
		.arg(out)
		.args(extra)
		.output()
		.unwrap()
}

/// The stand-in runner, with a notice beside it, and the stand-in first stage.
fn programs(into: &Path) -> (PathBuf, PathBuf) {
	let dir = into.join("bin");
	std::fs::create_dir_all(&dir).unwrap();
	let runner = dir.join("liminal-canvas.exe");
	std::fs::write(&runner, RUNNER).unwrap();
	std::fs::write(dir.join("NOTICE.txt"), b"notices").unwrap();
	let stub = into.join("SETUP.EXE");
	std::fs::write(&stub, STUB).unwrap();
	(runner, stub)
}

fn said(o: &std::process::Output) -> String {
	format!(
		"{}{}",
		String::from_utf8_lossy(&o.stdout),
		String::from_utf8_lossy(&o.stderr)
	)
}

fn read(dir: &Path, name: &str) -> Vec<u8> {
	std::fs::read(dir.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// The layout of the composite: the stub, the classic pack, the deflated modern pack and the trailer.
#[test]
fn setup_exe_carries_the_runner_and_what_it_reads_with_the_classic_fallback() {
	let tmp = tempfile::tempdir().unwrap();
	let project = canvas_project(tmp.path(), "fallback = \"windows-x86:win32-classic\"\n");
	let (runner, stub) = programs(tmp.path());
	let out = tmp.path().join("out");
	let o = build(
		&project,
		&out,
		&[
			"--canvas-runner",
			runner.to_str().unwrap(),
			"--win32-runtime",
			stub.to_str().unwrap(),
		],
	);
	assert!(o.status.success(), "{}", said(&o));
	let setup = out.join("lt-fizz-1.0.0-setup.exe");
	let file = std::fs::read(&setup).unwrap();
	let t = Trailer::parse(&file[file.len() - TRAILER_LEN..], file.len() as u64)
		.expect("a LISETUP2 trailer");
	assert_eq!((t.runtime, t.floor), (Runtime::Canvas, CANVAS_FLOOR_BUILD));
	assert_eq!(file[file.len() - TRAILER_LEN + 40], 3);
	assert_eq!(&file[..STUB.len()], STUB);
	let classic = t.classic.expect("the fallback's pack");
	assert_eq!(classic.offset, STUB.len() as u64);
	let modern = t.modern.unwrap();
	assert_eq!(modern.offset, classic.offset + classic.len);

	let unpacked = tmp.path().join("unpacked");
	let mut src = li_lpk::host::FileRange::open(&setup, modern.offset, modern.len).unwrap();
	li_lpk::host::unpack_from(&mut src, Some(&unpacked), false).unwrap();
	let mut names: Vec<String> = std::fs::read_dir(&unpacked)
		.unwrap()
		.map(|e| e.unwrap().file_name().into_string().unwrap())
		.collect();
	names.sort();
	// Lt. Fizz names no icon, so there is no `setup.ico`, and the theme has no dark colour file.
	assert_eq!(
		names,
		[
			"NOTICE.txt",
			"liminal-canvas.exe",
			"manifest.json",
			"payload.lip",
			"theme-light.json",
		]
	);
	assert_eq!(read(&unpacked, "liminal-canvas.exe"), RUNNER);
	assert_eq!(read(&unpacked, "theme-light.json"), LIGHT.as_bytes());
	assert_eq!(read(&unpacked, "NOTICE.txt"), b"notices");
	let manifest = String::from_utf8(read(&unpacked, "manifest.json")).unwrap();
	assert!(
		manifest.contains("\"renderer\": \"canvas\"") && manifest.contains("liminal-canvas.exe"),
		"{manifest}"
	);
	li_pack::Lip::parse(&read(&unpacked, "payload.lip")).unwrap();

	// The budget: beyond the stub, the classic pack and what the runner reads, under 1 KiB of pack
	// structure and trailer. The files here barely compress, so their sizes are a fair bound.
	let carried: u64 = std::fs::read_dir(&unpacked)
		.unwrap()
		.map(|e| e.unwrap().metadata().unwrap().len())
		.sum();
	assert!(
		modern.len + TRAILER_LEN as u64 <= carried + 1024,
		"{} bytes of modern pack for {carried} bytes of files",
		modern.len
	);
}

#[test]
fn the_products_icon_is_carried_as_setup_ico() {
	let tmp = tempfile::tempdir().unwrap();
	let project = canvas_project(tmp.path(), "");
	let toml = project.join("installer/installer.toml");
	let text = std::fs::read_to_string(&toml).unwrap();
	std::fs::write(
		&toml,
		text.replacen("licence ", "icon = \"FIZZ.ICO\"\nlicence ", 1),
	)
	.unwrap();
	let icon = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/icons/dist/installer.ico");
	std::fs::copy(icon, project.join("installer/FIZZ.ICO")).unwrap();
	let (runner, stub) = programs(tmp.path());
	let out = tmp.path().join("out");
	let o = build(
		&project,
		&out,
		&[
			"--canvas-runner",
			runner.to_str().unwrap(),
			"--win32-runtime",
			stub.to_str().unwrap(),
			"--output",
			"setup-exe-raw",
		],
	);
	assert!(o.status.success(), "{}", said(&o));
	let raw = out.join("lt-fizz-1.0.0-setup-raw.exe");
	let unpacked = tmp.path().join("unpacked");
	let located = li_runner::appended::locate(&raw).unwrap();
	li_runner::appended::unpack(&raw, located, &unpacked).unwrap();
	assert_eq!(
		read(&unpacked, "setup.ico"),
		std::fs::read(project.join("installer/FIZZ.ICO")).unwrap()
	);
}

#[test]
fn setup_exe_raw_is_the_runner_with_the_same_files_appended() {
	let tmp = tempfile::tempdir().unwrap();
	let project = canvas_project(tmp.path(), "");
	let (runner, stub) = programs(tmp.path());
	let out = tmp.path().join("out");
	let o = build(
		&project,
		&out,
		&[
			"--canvas-runner",
			runner.to_str().unwrap(),
			"--win32-runtime",
			stub.to_str().unwrap(),
			"--output",
			"setup-exe-raw",
		],
	);
	assert!(o.status.success(), "{}", said(&o));
	let raw = out.join("lt-fizz-1.0.0-setup-raw.exe");
	assert_eq!(&std::fs::read(&raw).unwrap()[..RUNNER.len()], RUNNER);
	let located = li_runner::appended::locate(&raw).expect("a LISETUP1 trailer");
	assert_eq!(located.offset, RUNNER.len() as u64);
	let unpacked = tmp.path().join("unpacked");
	li_runner::appended::unpack(&raw, located, &unpacked).unwrap();
	assert_eq!(read(&unpacked, "theme-light.json"), LIGHT.as_bytes());
	assert_eq!(read(&unpacked, "NOTICE.txt"), b"notices");
	li_pack::Lip::parse(&read(&unpacked, "payload.lip")).unwrap();
}

#[test]
fn a_runner_with_no_notice_beside_it_is_carried_with_a_warning() {
	let tmp = tempfile::tempdir().unwrap();
	let project = canvas_project(tmp.path(), "");
	let (runner, stub) = programs(tmp.path());
	std::fs::remove_file(runner.with_file_name("NOTICE.txt")).unwrap();
	let o = build(
		&project,
		&tmp.path().join("out"),
		&[
			"--canvas-runner",
			runner.to_str().unwrap(),
			"--win32-runtime",
			stub.to_str().unwrap(),
		],
	);
	assert!(o.status.success(), "{}", said(&o));
	assert!(said(&o).contains("canvas-notice-missing"), "{}", said(&o));
}

#[test]
fn with_no_runner_setup_exe_is_skipped_as_before() {
	let tmp = tempfile::tempdir().unwrap();
	let project = canvas_project(tmp.path(), "");
	let out = tmp.path().join("out");
	let o = build(&project, &out, &[]);
	assert!(o.status.success(), "{}", said(&o));
	assert!(
		said(&o).contains("`setup-exe` is not available yet; skipped"),
		"{}",
		said(&o)
	);
	assert!(!out.join("lt-fizz-1.0.0-setup.exe").exists());
}

#[test]
fn a_named_runner_that_is_not_there_fails_the_build() {
	let tmp = tempfile::tempdir().unwrap();
	let project = canvas_project(tmp.path(), "");
	let o = build(
		&project,
		&tmp.path().join("out"),
		&["--canvas-runner", "/no/such/liminal-canvas.exe"],
	);
	assert!(!o.status.success());
	assert!(
		said(&o).contains("cannot read the canvas runtime"),
		"{}",
		said(&o)
	);
}
