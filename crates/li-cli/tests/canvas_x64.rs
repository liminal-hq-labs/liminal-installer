// `setup-exe-x64`: the stamped 64-bit runner with the payload appended.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

#[path = "../../li-stamp/tests/common/mod.rs"]
mod pe;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use li_stamp::read;

/// A copy of `lt-fizz` with a 64-bit canvas target. `extra` is appended to the target.
fn project(into: &Path, extra: &str) -> PathBuf {
	let to = into.join("lt-fizz");
	let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/lt-fizz");
	let copied = Command::new("cp")
		.arg("-r")
		.arg(example)
		.arg(&to)
		.status()
		.unwrap();
	assert!(copied.success());
	let toml = to.join("installer/installer.toml");
	let mut text = std::fs::read_to_string(&toml).unwrap();
	text.push_str(&format!(
		"\n[[target]]\nid = \"windows-x86_64\"\nrenderer = \"canvas\"\noutputs = [\"setup-exe-x64\"]\n{extra}"
	));
	std::fs::write(&toml, text).unwrap();
	to
}

fn build(project: &Path, runner: &[u8], extra: &[&str]) -> (Output, PathBuf) {
	let beside = project.parent().unwrap();
	let exe = beside.join("liminal-canvas.exe");
	std::fs::write(&exe, runner).unwrap();
	std::fs::write(beside.join("NOTICE.txt"), "notices").unwrap();
	let out = beside.join("out");
	let output = Command::new(env!("CARGO_BIN_EXE_liminst"))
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
		.arg(&out)
		.arg("--canvas-runner")
		.arg(&exe)
		.args(extra)
		.output()
		.unwrap();
	(output, out.join("lt-fizz-1.0.0-setup.exe"))
}

fn said(o: &Output) -> String {
	format!(
		"{}{}",
		String::from_utf8_lossy(&o.stdout),
		String::from_utf8_lossy(&o.stderr)
	)
}

#[test]
fn the_file_is_the_stamped_runner_with_the_payload_appended() {
	let tmp = tempfile::tempdir().unwrap();
	let runner = pe::synthetic_pe64();
	let (o, setup) = build(&project(tmp.path(), ""), &runner, &[]);
	assert!(o.status.success(), "{}", said(&o));
	let file = std::fs::read(&setup).unwrap();

	let located = li_runner::appended::locate(&setup).expect("a LISETUP1 trailer");
	let program = &file[..located.offset as usize];
	let info = li_stamp::pe::inspect(program).expect("a whole program before the pack");
	assert!(info.plus);
	assert_eq!(info.checksum, 0);
	assert_eq!(&program[0x400..0xA00], &runner[0x400..0xA00]);
	let set = read::pe_resources(program).unwrap();
	assert!(read::icon_group(&set, 1).is_ok());
	let version = read::version_info(set.get(16, 1, 0x0409).unwrap()).unwrap();
	assert!(format!("{version:?}").contains("Fizz"), "{version:?}");
	let manifest = String::from_utf8(set.get(24, 1, 0x0409).unwrap().to_vec()).unwrap();
	assert!(manifest.contains("asInvoker"), "{manifest}");
	assert!(manifest.contains("PerMonitorV2"), "{manifest}");

	let unpacked = tmp.path().join("unpacked");
	li_runner::appended::unpack(&setup, located, &unpacked).unwrap();
	li_pack::Lip::parse(&std::fs::read(unpacked.join("payload.lip")).unwrap()).unwrap();
	assert_eq!(
		std::fs::read(unpacked.join("NOTICE.txt")).unwrap(),
		b"notices"
	);
	assert!(!unpacked.join("liminal-canvas.exe").exists());
}

#[test]
fn a_runner_that_cannot_be_stamped_fails_the_build_and_is_left_as_it_was() {
	let tmp = tempfile::tempdir().unwrap();
	let mut full = pe::synthetic_pe64();
	full[pe::OPT_AT + 0xF0 + 3 * 40] = 1;
	let (o, setup) = build(&project(tmp.path(), ""), &full, &[]);
	assert!(!o.status.success());
	assert!(
		said(&o).contains("the canvas runner cannot be stamped"),
		"{}",
		said(&o)
	);
	assert!(!setup.exists());
	assert_eq!(
		std::fs::read(tmp.path().join("liminal-canvas.exe")).unwrap(),
		full
	);

	let (o, setup) = build(&tmp.path().join("lt-fizz"), b"MZ not a program", &[]);
	assert!(!o.status.success(), "{}", said(&o));
	assert!(!setup.exists());
}

#[test]
fn a_fallback_is_refused() {
	let tmp = tempfile::tempdir().unwrap();
	let project = project(tmp.path(), "fallback = \"windows-x86:win32-classic\"\n");
	let (o, setup) = build(&project, &pe::synthetic_pe64(), &[]);
	assert!(!o.status.success());
	assert!(said(&o).contains("has no first stage"), "{}", said(&o));
	assert!(!setup.exists());
}

#[test]
fn it_cannot_be_named_beside_setup_exe() {
	let tmp = tempfile::tempdir().unwrap();
	let (o, setup) = build(
		&project(tmp.path(), ""),
		&pe::synthetic_pe64(),
		&["--output", "setup-exe", "--output", "setup-exe-x64"],
	);
	assert!(!o.status.success());
	assert!(said(&o).contains("write the same file"), "{}", said(&o));
	assert!(!setup.exists());
}
