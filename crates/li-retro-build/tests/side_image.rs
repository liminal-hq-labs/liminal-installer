// The Win32 wizard's side image: a theme names a bitmap, the compiler checks it and carries it in the compiled project.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::path::Path;

use li_engine::Project;
use li_model::theme::Win32Look;
use li_retro::model;

/// An uncompressed 8-bit bitmap, 4 by 2 pixels, with a two-colour palette.
fn bitmap() -> Vec<u8> {
	let mut f = b"BM".to_vec();
	let bits = 14 + 40 + 2 * 4;
	f.extend_from_slice(&((bits + 8) as u32).to_le_bytes());
	f.extend_from_slice(&[0; 4]);
	f.extend_from_slice(&(bits as u32).to_le_bytes());
	for v in [40u32, 4, 2] {
		f.extend_from_slice(&v.to_le_bytes());
	}
	f.extend_from_slice(&1u16.to_le_bytes());
	f.extend_from_slice(&8u16.to_le_bytes());
	f.extend_from_slice(&[0; 4]);
	f.extend_from_slice(&8u32.to_le_bytes());
	f.extend_from_slice(&[0; 8]);
	f.extend_from_slice(&2u32.to_le_bytes());
	f.extend_from_slice(&0u32.to_le_bytes());
	f.extend_from_slice(&[0x10, 0x20, 0x30, 0, 0xc0, 0xb0, 0xa0, 0]);
	f.extend_from_slice(&[1, 1, 1, 1, 0, 0, 0, 0]);
	f
}

/// Lt. Fizz with its Windows 95 theme naming `name` as the side image, in a folder holding `file`.
fn project(dir: &Path, name: &str, file: Option<&[u8]>) -> Project {
	let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/lt-fizz");
	let mut p = Project::load(&root).expect("load lt-fizz");
	if let Some(bytes) = file {
		std::fs::write(dir.join("side.bmp"), bytes).unwrap();
	}
	let theme = p.themes.get_mut("fizz-win95").expect("theme");
	theme.dir = dir.to_path_buf();
	theme.file.win32 = Some(Win32Look {
		side_image: Some(name.to_string()),
	});
	p
}

#[test]
fn the_win32_project_carries_the_image_and_round_trips() {
	let dir = tempfile::tempdir().unwrap();
	let p = project(dir.path(), "side.bmp", Some(&bitmap()));
	let c = li_retro_build::compile_win32(&p, "windows-x86", "1.0.0").expect("compile");
	assert_eq!(c.project.side, bitmap());
	assert_eq!(c.project.format, model::FORMAT);
	let bytes = c.project.encode().unwrap();
	let back = model::Project::decode(&bytes).expect("decode");
	assert_eq!(back.side, bitmap());
	assert_eq!(back, c.project);
}

#[test]
fn a_theme_with_no_image_carries_none() {
	let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/lt-fizz");
	let p = Project::load(&root).expect("load lt-fizz");
	let c = li_retro_build::compile_win32(&p, "windows-x86", "1.0.0").expect("compile");
	assert!(c.project.side.is_empty());
	// A Windows 95 project is format 8 even without a picture: the image is written empty.
	assert_eq!(c.project.format, model::FORMAT);
	let back = model::Project::decode(&c.project.encode().unwrap()).expect("decode");
	assert_eq!(back, c.project);
}

#[test]
fn the_other_runtimes_leave_it_out() {
	let dir = tempfile::tempdir().unwrap();
	let p = project(dir.path(), "side.bmp", Some(&bitmap()));
	let c = li_retro_build::compile_win16(&p, "win16-x86", "1.0.0").expect("compile");
	assert!(c.project.side.is_empty());
}

#[test]
fn the_compiler_refuses_an_image_it_cannot_carry() {
	let dir = tempfile::tempdir().unwrap();
	let p = project(dir.path(), "side.bmp", Some(b"not a bitmap"));
	let e = li_retro_build::compile_win32(&p, "windows-x86", "1.0.0")
		.err()
		.expect("refused");
	assert!(e.to_string().contains("not a Windows bitmap"), "{e}");
	let p = project(dir.path(), "missing.bmp", None);
	let e = li_retro_build::compile_win32(&p, "windows-x86", "1.0.0")
		.err()
		.expect("refused");
	assert!(e.to_string().contains("cannot read the side image"), "{e}");
	let p = project(dir.path(), "../side.bmp", None);
	let e = li_retro_build::compile_win32(&p, "windows-x86", "1.0.0")
		.err()
		.expect("refused");
	assert!(e.to_string().contains("below the theme's folder"), "{e}");
}
