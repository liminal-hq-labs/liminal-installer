// Outside readers: `llvm-readobj`, `7z`, `winedump` and `win32/tools/check-pe.sh` read a stamped file.
// Each check runs when its tool is installed and is skipped with a note when it is not.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::*;
use li_stamp::pe;

fn stamped_file(dir: &Path) -> PathBuf {
	let out = pe::stamp(&synthetic_pe(), &default_stamp()).unwrap();
	let path = dir.join("SETUP.EXE");
	std::fs::write(&path, &out.bytes).unwrap();
	path
}

fn run(cmd: &mut Command) -> String {
	let out = cmd.output().unwrap();
	let text = format!(
		"{}{}",
		String::from_utf8_lossy(&out.stdout),
		String::from_utf8_lossy(&out.stderr)
	);
	assert!(out.status.success(), "{cmd:?} failed:\n{text}");
	text
}

#[test]
fn llvm_readobj_reads_the_resources() {
	let Some(tool) = tool("llvm-readobj") else {
		return;
	};
	let dir = tempfile::tempdir().unwrap();
	let path = stamped_file(dir.path());
	let text = run(Command::new(tool).arg("--coff-resources").arg(&path));
	assert!(text.contains("Total Number of Resources: 20"), "{text}");
	for kind in ["(ID 3)", "(ID 14)", "(ID 16)", "(ID 24)"] {
		assert!(text.contains(kind), "{kind} missing:\n{text}");
	}
	assert!(
		text.contains("Time/Date Stamp: 1970-01-01 00:00:00 (0x0)"),
		"{text}"
	);
}

#[test]
fn seven_zip_lists_the_resources_and_the_version_strings() {
	let Some(tool) = tool("7z") else { return };
	let dir = tempfile::tempdir().unwrap();
	let path = stamped_file(dir.path());
	let text = run(Command::new(&tool).arg("l").arg(&path));
	for name in [
		"ICON/1",
		"ICON/16",
		"GROUP_ICON/1",
		"GROUP_ICON/2",
		"MANIFEST/1",
		"version.txt",
	] {
		assert!(text.contains(name), "{name} missing:\n{text}");
	}
	let out = dir.path().join("x");
	run(Command::new(&tool)
		.arg("x")
		.arg("-y")
		.arg(format!("-o{}", out.display()))
		.arg(&path));
	let version = std::fs::read(out.join(".rsrc/version.txt")).unwrap();
	// 7-Zip writes it as UTF-16LE without a byte order mark.
	let units: Vec<u16> = version
		.as_chunks::<2>()
		.0
		.iter()
		.map(|&c| u16::from_le_bytes(c))
		.collect();
	let version = String::from_utf16(&units).unwrap();
	for want in [
		"1,0,0,0",
		"VOS__WINDOWS32",
		"VFT_APP",
		"\"CompanyName\"",
		"\"Liminal HQ\"",
		"\"© Liminal HQ\"",
		"\"Quill Setup\"",
		"\"1.0.0-beta.1\"",
		"\"Made with Liminal Installer\"",
		"0x409, 1200",
	] {
		assert!(version.contains(want), "{want} missing:\n{version}");
	}
}

#[test]
fn winedump_reads_the_resources() {
	let Some(tool) = tool("winedump") else { return };
	let dir = tempfile::tempdir().unwrap();
	let path = stamped_file(dir.path());
	let text = run(Command::new(tool)
		.args(["dump", "-j", "resource"])
		.arg(&path));
	assert!(text.contains("GROUP_ICON"), "{text}");
	assert!(text.contains("Quill Setup"), "{text}");
}

#[test]
fn check_pe_still_passes() {
	if tool("llvm-objdump").is_none() || tool("file").is_none() {
		return;
	}
	let dir = tempfile::tempdir().unwrap();
	let path = stamped_file(dir.path());
	let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../win32/tools/check-pe.sh");
	let text = run(Command::new("bash").arg(script).arg(&path));
	assert!(text.contains("check-pe: ok"), "{text}");
}
