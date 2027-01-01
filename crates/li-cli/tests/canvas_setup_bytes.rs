// The one-file `setup.exe` with a first stage is the same bytes from the same input.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The recorded hash covers the stamped first stage, both packs and the trailer. It changes when what
//! goes into them does; `LI_UPDATE_GOLDEN=1` records it again after the difference has been looked at.

#[path = "../../li-stamp/tests/common/mod.rs"]
mod pe;

use std::path::Path;
use std::process::Command;

use sha2::{Digest, Sha256};

#[test]
fn setup_exe_is_byte_for_byte_what_it_was() {
	let tmp = tempfile::tempdir().unwrap();
	let project = tmp.path().join("lt-fizz");
	let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/lt-fizz");
	let copied = Command::new("cp")
		.arg("-r")
		.arg(example)
		.arg(&project)
		.status()
		.unwrap();
	assert!(copied.success());
	let toml = project.join("installer/installer.toml");
	let mut text = std::fs::read_to_string(&toml).unwrap();
	text.push_str(
		"\n[[target]]\nid = \"windows-x86_64\"\nrenderer = \"canvas\"\noutputs = [\"setup-exe\"]\nfallback = \"windows-x86:win32-classic\"\n",
	);
	std::fs::write(&toml, text).unwrap();
	let runner = tmp.path().join("liminal-canvas.exe");
	std::fs::write(&runner, pe::synthetic_pe64()).unwrap();
	std::fs::write(tmp.path().join("NOTICE.txt"), "notices").unwrap();
	let stub = tmp.path().join("SETUP.EXE");
	std::fs::write(&stub, pe::synthetic_pe()).unwrap();
	let out = tmp.path().join("out");

	let built = Command::new(env!("CARGO_BIN_EXE_liminst"))
		.env("LIMINST_CANVAS_RUNNER", "")
		.env("SOURCE_DATE_EPOCH", "0")
		.arg("-C")
		.arg(&project)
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
		.arg(&runner)
		.arg("--win32-runtime")
		.arg(&stub)
		.output()
		.unwrap();
	assert!(
		built.status.success(),
		"{}",
		String::from_utf8_lossy(&built.stderr)
	);

	let setup = std::fs::read(out.join("lt-fizz-1.0.0-setup.exe")).unwrap();
	let hash: String = Sha256::digest(&setup)
		.iter()
		.map(|b| format!("{b:02x}"))
		.collect();
	let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/canvas-setup-exe.sha256");
	if std::env::var_os("LI_UPDATE_GOLDEN").is_some() {
		std::fs::create_dir_all(golden.parent().unwrap()).unwrap();
		std::fs::write(&golden, format!("{hash}\n")).unwrap();
	}
	assert_eq!(std::fs::read_to_string(&golden).unwrap().trim(), hash);
}
