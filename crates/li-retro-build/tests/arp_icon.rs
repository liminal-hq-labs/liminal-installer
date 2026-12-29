// The Installed apps icon of a classic install: the main program's own, else the product's icon in the setup program.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::path::{Path, PathBuf};

use li_engine::Project;
use li_retro::model;

fn example() -> PathBuf {
	Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/lt-fizz")
}

fn copy_tree(from: &Path, to: &Path) {
	std::fs::create_dir_all(to).unwrap();
	for entry in std::fs::read_dir(from).unwrap() {
		let entry = entry.unwrap();
		let target = to.join(entry.file_name());
		if entry.file_type().unwrap().is_dir() {
			copy_tree(&entry.path(), &target);
		} else {
			std::fs::copy(entry.path(), &target).unwrap();
		}
	}
}

#[test]
fn a_main_program_with_no_icon_names_the_setup_programs_product_icon() {
	// Lt. Fizz's FIZZ.EXE is a 44-byte stub: no icon, so the row would be blank.
	let project = Project::load(&example()).unwrap();
	let c = li_retro_build::compile_win32(&project, "windows-x86", "1.0.0").unwrap();
	assert_eq!(c.project.meta(model::META_ICON), Some("UNINST.EXE,0"));
}

#[test]
fn a_main_program_with_an_icon_keeps_its_own() {
	let scratch = tempfile::tempdir().unwrap();
	copy_tree(&example(), scratch.path());
	let stamped = Path::new(env!("CARGO_MANIFEST_DIR"))
		.join("../li-stamp/tests/golden/synthetic-stamped.exe");
	std::fs::copy(
		stamped,
		scratch.path().join("installer/dist/windows-x86/FIZZ.EXE"),
	)
	.unwrap();
	let project = Project::load(scratch.path()).unwrap();
	let c = li_retro_build::compile_win32(&project, "windows-x86", "1.0.0").unwrap();
	assert_eq!(c.project.meta(model::META_ICON), None);
}
