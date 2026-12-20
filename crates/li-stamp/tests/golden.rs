// Golden files: a stamped synthetic PE, its version block and the manifest, committed. The writer
// must keep producing them byte for byte; `LI_UPDATE_GOLDEN=1` rewrites them, and the diff then
// shows exactly what changed.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

mod common;

use std::path::PathBuf;

use common::*;
use li_stamp::rsrc::{LANG_EN_US, RT_VERSION};
use li_stamp::{ExecutionLevel, Look, manifest, ne, pe, read};

fn golden(name: &str) -> PathBuf {
	PathBuf::from(env!("CARGO_MANIFEST_DIR"))
		.join("tests/golden")
		.join(name)
}

fn check(name: &str, bytes: &[u8]) {
	let path = golden(name);
	if std::env::var_os("LI_UPDATE_GOLDEN").is_some() {
		std::fs::write(&path, bytes).unwrap();
		return;
	}
	let want = std::fs::read(&path)
		.unwrap_or_else(|e| panic!("{}: {e} (LI_UPDATE_GOLDEN=1 writes it)", path.display()));
	assert!(
		want == bytes,
		"{name} differs from the golden file (LI_UPDATE_GOLDEN=1 rewrites it)"
	);
}

#[test]
fn the_stamped_synthetic_pe_is_golden() {
	let out = pe::stamp(&synthetic_pe(), &small_stamp()).unwrap();
	check("synthetic-stamped.exe", &out.bytes);
	// And the golden file still reads as the stamp.
	let set = read::pe_resources(&std::fs::read(golden("synthetic-stamped.exe")).unwrap()).unwrap();
	assert_eq!(set, small_stamp().resources().unwrap());
}

#[test]
fn the_version_block_is_golden() {
	let set = small_stamp().resources().unwrap();
	check("version.bin", set.get(RT_VERSION, 1, LANG_EN_US).unwrap());
}

#[test]
fn the_manifest_is_golden() {
	check(
		"manifest.xml.golden",
		&manifest::manifest(ExecutionLevel::RequireAdministrator),
	);
}

#[test]
fn the_modern_manifest_is_golden() {
	check(
		"manifest-modern.xml.golden",
		&manifest::manifest_with_look(
			ExecutionLevel::RequireAdministrator,
			Look {
				visual_styles: true,
				dpi_aware: true,
			},
		),
	);
}

#[test]
fn the_stamped_synthetic_ne_is_golden() {
	let setup = li_stamp::IconSet::parse(&fixture("installer-win31.ico")).unwrap();
	let uninstall = li_stamp::IconSet::parse(&fixture("uninstaller-win31.ico")).unwrap();
	let out = ne::stamp_icon_groups(&synthetic_ne(), &[(1, &setup), (2, &uninstall)]).unwrap();
	check("synthetic-stamped-ne.exe", &out);
}
