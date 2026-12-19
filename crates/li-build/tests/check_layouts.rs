// `missing-layout`: a theme that falls back to the built-in `plain` is not called short of a layout.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::fs;
use std::path::{Path, PathBuf};

use li_build::{Severity, gate, project::load};

fn copy(from: &Path, to: &Path) {
	fs::create_dir_all(to).unwrap();
	for entry in fs::read_dir(from).unwrap().flatten() {
		let dest = to.join(entry.file_name());
		if entry.path().is_dir() {
			copy(&entry.path(), &dest);
		} else {
			fs::copy(entry.path(), dest).unwrap();
		}
	}
}

fn project_with_unknown_layout() -> (tempfile::TempDir, PathBuf) {
	let dir = tempfile::tempdir().unwrap();
	copy(
		&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/lt-fizz"),
		dir.path(),
	);
	let flow = dir.path().join("installer/flows/install.flow.json");
	let text = fs::read_to_string(&flow).unwrap();
	// Point the first page at a layout no theme of the project has.
	let edited = text.replacen("\"layout\": \"welcome\"", "\"layout\": \"nowhere\"", 1);
	assert_ne!(text, edited);
	fs::write(&flow, edited).unwrap();
	let root = dir.path().to_owned();
	(dir, root)
}

fn missing_layout_errors(root: &Path) -> usize {
	let project = load(root).unwrap();
	gate(&project, "windows-x86")
		.diagnostics
		.iter()
		.filter(|d| d.code == "missing-layout" && d.severity == Severity::Error)
		.count()
}

#[test]
fn a_theme_that_falls_back_to_plain_is_not_missing_a_layout() {
	let (_dir, root) = project_with_unknown_layout();
	assert_eq!(missing_layout_errors(&root), 0);
}

#[test]
fn a_chain_that_stays_in_the_project_still_is() {
	let (_dir, root) = project_with_unknown_layout();
	for entry in fs::read_dir(root.join("installer/themes"))
		.unwrap()
		.flatten()
	{
		let file = entry.path().join("theme.toml");
		let text = fs::read_to_string(&file).unwrap();
		fs::write(&file, text.replace("fallback  = \"plain\"\n", "")).unwrap();
	}
	assert!(missing_layout_errors(&root) >= 1);
}

#[test]
fn a_page_whose_layout_is_empty_names_no_layout() {
	let (_dir, root) = project_with_unknown_layout();
	let flow = root.join("installer/flows/install.flow.json");
	let text = fs::read_to_string(&flow).unwrap();
	// The Studio saves "(none)" as an empty name.
	let edited = text.replacen("\"layout\": \"nowhere\"", "\"layout\": \"\"", 1);
	assert_ne!(text, edited);
	fs::write(&flow, edited).unwrap();
	let project = load(&root).unwrap();
	let found: Vec<_> = gate(&project, "windows-x86")
		.diagnostics
		.iter()
		.filter(|d| d.code == "page-without-layout")
		.map(|d| d.message.clone())
		.collect();
	assert_eq!(found.len(), 1, "{found:?}");
}
