// `liminst build` stamps the setup programs, and `liminst identity` prints what it stamps.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

#[path = "../../li-build/tests/common/mod.rs"]
mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use li_stamp::{IconSet, read};

fn example(name: &str) -> PathBuf {
	Path::new(env!("CARGO_MANIFEST_DIR"))
		.join("../../examples")
		.join(name)
}

fn copy_dir(from: &Path, to: &Path) {
	std::fs::create_dir_all(to).unwrap();
	for e in std::fs::read_dir(from).unwrap().flatten() {
		let dest = to.join(e.file_name());
		if e.path().is_dir() {
			copy_dir(&e.path(), &dest);
		} else {
			std::fs::copy(e.path(), dest).unwrap();
		}
	}
}

fn liminst(project: &Path, args: &[&str]) -> std::process::Output {
	Command::new(env!("CARGO_BIN_EXE_liminst"))
		.arg("-C")
		.arg(project)
		.args(args)
		.output()
		.unwrap()
}

fn build(project: &Path, target: &str, flag: &str, runtime: &Path, out: &Path) -> String {
	let o = Command::new(env!("CARGO_BIN_EXE_liminst"))
		.arg("-C")
		.arg(project)
		.args(["build", "-t", target, "--version", "1.2.3-beta.1", flag])
		.arg(runtime)
		.arg("-o")
		.arg(out)
		.output()
		.unwrap();
	assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
	String::from_utf8_lossy(&o.stdout).into_owned()
}

fn bundled(name: &str) -> Vec<u8> {
	std::fs::read(
		Path::new(env!("CARGO_MANIFEST_DIR"))
			.join("../../assets/icons/dist")
			.join(name),
	)
	.unwrap()
}

/// A runtime to stamp: the real Win32 runtime when the checkout has built one, else the
/// synthetic PE shaped like it.
fn win32_runtime() -> Vec<u8> {
	let built = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../win32/dist/SETUP.EXE");
	std::fs::read(built).unwrap_or_else(|_| common::synthetic_pe())
}

#[test]
fn a_win32_build_is_stamped_and_reads_back() {
	let tmp = tempfile::tempdir().unwrap();
	let runtime = tmp.path().join("SETUP.EXE");
	let original = win32_runtime();
	std::fs::write(&runtime, &original).unwrap();
	let out = tmp.path().join("out");
	let said = build(
		&example("lt-fizz"),
		"windows-x86",
		"--win32-runtime",
		&runtime,
		&out,
	);
	assert!(said.contains("stamped with the icons"), "{said}");

	let stamped = std::fs::read(out.join("win32/SETUP.EXE")).unwrap();
	assert!(stamped.len() > original.len());
	let set = read::pe_resources(&stamped).unwrap();
	let one = read::icon_group(&set, 1).unwrap();
	assert_eq!(one, IconSet::parse(&bundled("installer.ico")).unwrap());
	let two = read::icon_group(&set, 2).unwrap();
	assert_eq!(
		two,
		IconSet::parse(&bundled("uninstaller.ico"))
			.unwrap()
			.only_sizes(&[16, 32])
	);
	// The version block is the identity, and the build's version is the fixed version.
	let version = read::version_info(set.get(16, 1, 0x0409).unwrap()).unwrap();
	assert_eq!(version.string("CompanyName"), Some("Liminal HQ"));
	assert_eq!(
		version.string("FileDescription"),
		Some("Lieutenant Fizz \u{2014} Episode One Setup")
	);
	assert_eq!(version.string("FileVersion"), Some("1.2.3-beta.1"));
	assert_eq!(version.string("OriginalFilename"), Some("SETUP.EXE"));
	assert_eq!(version.fixed.unwrap().file_version.to_string(), "1.2.3.0");
	assert!(set.get(24, 1, 0x0409).is_some(), "the manifest");

	// The zip holds the stamped file, and so does the floppy image.
	let zip = std::fs::read(out.join("lt-fizz-1.2.3-beta.1-windows-x86.zip")).unwrap();
	assert!(
		zip.windows(stamped.len()).any(|w| w == stamped),
		"the zip has the stamped SETUP.EXE"
	);
	let img = std::fs::read(out.join("lt-fizz-1.2.3-beta.1-windows-x86-1440.img")).unwrap();
	let files = li_package::dos::read_floppy(&img);
	assert_eq!(files[0].0, "SETUP.EXE");
	assert_eq!(files[0].1, stamped);
}

#[test]
fn the_stamp_adds_about_46_kib_and_the_floppy_still_fits_for_both_examples() {
	let tmp = tempfile::tempdir().unwrap();
	let runtime = tmp.path().join("SETUP.EXE");
	let original = win32_runtime();
	std::fs::write(&runtime, &original).unwrap();
	for example_name in ["lt-fizz", "planboard"] {
		let out = tmp.path().join(example_name);
		build(
			&example(example_name),
			"windows-x86",
			"--win32-runtime",
			&runtime,
			&out,
		);
		let stamped = std::fs::read(out.join("win32/SETUP.EXE")).unwrap();
		let grew = stamped.len() - original.len();
		assert!(
			(40_000..60_000).contains(&grew),
			"{example_name}: SETUP.EXE grew by {grew} bytes"
		);
	}
	// A real runtime is about 140 KB; the floppy holds 1.44 MB, so the example that was built
	// before still fits with room to spare.
	let floppy = std::fs::read_dir(tmp.path().join("lt-fizz"))
		.unwrap()
		.flatten()
		.any(|e| e.file_name().to_string_lossy().ends_with("-1440.img"));
	assert!(floppy, "Lt. Fizz still gets its floppy image");
}

#[test]
fn a_git_tag_version_becomes_the_fixed_version() {
	let tmp = tempfile::tempdir().unwrap();
	let project = tmp.path().join("fizz");
	copy_dir(&example("lt-fizz"), &project);
	let git = |args: &[&str]| {
		let ok = Command::new("git")
			.arg("-C")
			.arg(&project)
			.args(["-c", "user.name=t", "-c", "user.email=t@example.org"])
			.args(args)
			.output();
		matches!(ok, Ok(o) if o.status.success())
	};
	if !(git(&["init", "-q"])
		&& git(&["add", "."])
		&& git(&["commit", "-q", "-m", "x", "--no-gpg-sign"])
		&& git(&["tag", "v3.4.5"]))
	{
		eprintln!("git is not usable here; skipping");
		return;
	}
	let o = liminst(&project, &["identity", "-t", "windows-x86", "--json"]);
	assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
	let json: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
	assert_eq!(json["version"], "3.4.5");
	assert_eq!(json["version_tab"]["fixed_version"], "3.4.5.0");

	let runtime = tmp.path().join("SETUP.EXE");
	std::fs::write(&runtime, common::synthetic_pe()).unwrap();
	let out = tmp.path().join("out");
	let built = Command::new(env!("CARGO_BIN_EXE_liminst"))
		.arg("-C")
		.arg(&project)
		.args(["build", "-t", "windows-x86", "--win32-runtime"])
		.arg(&runtime)
		.arg("-o")
		.arg(&out)
		.output()
		.unwrap();
	assert!(
		built.status.success(),
		"{}",
		String::from_utf8_lossy(&built.stderr)
	);
	let stamped = std::fs::read(out.join("win32/SETUP.EXE")).unwrap();
	let set = read::pe_resources(&stamped).unwrap();
	let version = read::version_info(set.get(16, 1, 0x0409).unwrap()).unwrap();
	assert_eq!(version.fixed.unwrap().file_version.to_string(), "3.4.5.0");
	assert_eq!(version.string("FileVersion"), Some("3.4.5"));
}

#[test]
fn a_runtime_that_cannot_be_stamped_is_carried_with_a_warning() {
	let tmp = tempfile::tempdir().unwrap();
	let runtime = tmp.path().join("SETUP.EXE");
	std::fs::write(&runtime, vec![0x4du8; 5000]).unwrap();
	let out = tmp.path().join("out");
	let said = build(
		&example("lt-fizz"),
		"windows-x86",
		"--win32-runtime",
		&runtime,
		&out,
	);
	assert!(said.contains("win32-runtime-not-stamped"), "{said}");
	assert_eq!(
		std::fs::read(out.join("win32/SETUP.EXE")).unwrap(),
		vec![0x4du8; 5000]
	);
}

#[test]
fn a_win16_runtime_with_icon_slots_is_stamped_and_one_without_is_warned_about() {
	let tmp = tempfile::tempdir().unwrap();
	let out = tmp.path().join("out");
	let runtime = tmp.path().join("SETUP16.EXE");
	std::fs::write(&runtime, common::synthetic_ne()).unwrap();
	let said = build(
		&example("lt-fizz"),
		"win16-x86",
		"--win16-runtime",
		&runtime,
		&out,
	);
	assert!(said.contains("icons stamped"), "{said}");
	let stamped = std::fs::read(out.join("win16/SETUP.EXE")).unwrap();
	let image = IconSet::parse(&bundled("installer-win31.ico")).unwrap();
	let want = &image.classic_16_colour().unwrap().data;
	let (_, at) = common::NE_ICONS[0];
	assert_eq!(&stamped[at..at + 744], &want[..]);

	// A runtime without the placeholder icons is carried as it is.
	let bare = tmp.path().join("BARE.EXE");
	let mut plain = vec![0u8; 0x200];
	plain[0..2].copy_from_slice(b"MZ");
	plain[0x3C] = 0x40;
	plain[0x40..0x42].copy_from_slice(b"NE");
	plain[0x40 + 0x24] = 0x40;
	plain[0x40 + 0x26] = 0x40;
	std::fs::write(&bare, &plain).unwrap();
	let again = tmp.path().join("again");
	let said = build(
		&example("lt-fizz"),
		"win16-x86",
		"--win16-runtime",
		&bare,
		&again,
	);
	assert!(said.contains("win16-runtime-has-no-icon"), "{said}");
	assert_eq!(std::fs::read(again.join("win16/SETUP.EXE")).unwrap(), plain);
}

#[test]
fn the_dos_readme_names_the_pack_that_ships() {
	let tmp = tempfile::tempdir().unwrap();
	let runtime = tmp.path().join("SETUP.EXE");
	std::fs::write(&runtime, vec![0x4du8; 90_000]).unwrap();
	let out = tmp.path().join("out");
	build(
		&example("lt-fizz"),
		"dos-x86",
		"--dos-runtime",
		&runtime,
		&out,
	);
	let readme = std::fs::read_to_string(out.join("dos/README.TXT")).unwrap();
	assert_eq!(
		readme,
		"Lieutenant Fizz \u{2014} Episode One 1.2.3-beta.1\r\n\r\nTo install, run SETUP from this disk or folder.\r\nTo remove it, run SETUP /U.\r\n\r\nSETUP needs a 386 or later, DOS 5 or later and 2 MB of extended memory.\r\nKeep SETUP.EXE and SETUP.LPK together.\r\n"
	);
	assert!(out.join("dos/SETUP.LPK").is_file());
	assert!(!readme.contains("SETUP.DAT"));
}

#[test]
fn identity_prints_text_and_json() {
	let o = liminst(
		&example("lt-fizz"),
		&["identity", "-t", "windows-x86", "--version", "1.0.0"],
	);
	assert!(o.status.success());
	let text = String::from_utf8_lossy(&o.stdout);
	for want in [
		"Version tab of SETUP.EXE",
		"Setup icon (group 1): the bundled Liminal icon",
		"Fixed version: 1.0.0.0",
		"lt-fizz-1.0.0-windows-x86-1440.img",
	] {
		assert!(text.contains(want), "{want} in {text}");
	}
	let o = liminst(
		&example("lt-fizz"),
		&[
			"identity",
			"-t",
			"windows-x86",
			"--version",
			"1.0.0",
			"--json",
		],
	);
	let json: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
	assert_eq!(json["kind"], "win32");
	assert_eq!(json["names"]["floppy_label"], "LTFIZZ");
	let o = liminst(
		&example("lt-fizz"),
		&["identity", "-t", "nowhere", "--version", "1"],
	);
	assert!(!o.status.success());
}
