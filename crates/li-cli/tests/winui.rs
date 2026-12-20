// `liminst build -t windows-x86_64:winui3`: the one-file setup with the shell's folder inside.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::path::{Path, PathBuf};
use std::process::Command;

fn example(name: &str) -> PathBuf {
	Path::new(env!("CARGO_MANIFEST_DIR"))
		.join("../../examples")
		.join(name)
}

/// A copy of `lt-fizz` whose web target is a `winui3` one, and whose modern theme lists it.
fn winui_project(into: &Path) -> PathBuf {
	let to = into.join("lt-fizz");
	let status = Command::new("cp")
		.arg("-r")
		.arg(example("lt-fizz"))
		.arg(&to)
		.status()
		.unwrap();
	assert!(status.success());
	let toml = to.join("installer/installer.toml");
	let text = std::fs::read_to_string(&toml).unwrap();
	std::fs::write(
		&toml,
		text.replace("renderer = \"web\"", "renderer = \"winui3\""),
	)
	.unwrap();
	let theme = to.join("installer/themes/fizz-modern/theme.toml");
	let text = std::fs::read_to_string(&theme).unwrap();
	std::fs::write(
		&theme,
		text.replace("[\"web\", \"canvas\"]", "[\"web\", \"winui3\"]"),
	)
	.unwrap();
	to
}

/// A stand-in for `winui/tools/publish.ps1`'s folder: a program, its library and a runtime in a subfolder.
fn shell_folder(into: &Path) -> PathBuf {
	let dir = into.join("shell");
	std::fs::create_dir_all(dir.join("Microsoft.UI.Xaml/Assets")).unwrap();
	std::fs::write(dir.join("LiminalSetup.exe"), b"MZ not really a shell").unwrap();
	std::fs::write(dir.join("li_setup.dll"), b"MZ not really a library").unwrap();
	std::fs::write(
		dir.join("Microsoft.UI.Xaml/Assets/cursor.bin"),
		vec![7u8; 5000],
	)
	.unwrap();
	dir
}

fn build(project: &Path, out: &Path, extra: &[&str]) -> std::process::Output {
	Command::new(env!("CARGO_BIN_EXE_liminst"))
		.arg("-C")
		.arg(project)
		.args([
			"build",
			"-t",
			"windows-x86_64:winui3",
			"--version",
			"1.0.0",
			"-o",
		])
		.arg(out)
		.args(extra)
		.output()
		.unwrap()
}

fn trailer_of(file: &[u8]) -> li_retro::chooser::Trailer {
	li_retro::chooser::Trailer::parse(
		&file[file.len() - li_retro::chooser::TRAILER_LEN..],
		file.len() as u64,
	)
	.expect("a LISETUP2 trailer")
}

#[test]
fn setup_exe_carries_the_shell_folder_the_payload_and_the_notice() {
	let tmp = tempfile::tempdir().unwrap();
	let project = winui_project(tmp.path());
	let shell = shell_folder(tmp.path());
	let stub = tmp.path().join("SETUP.EXE");
	std::fs::write(&stub, b"MZ not really a first stage").unwrap();
	let out = tmp.path().join("out");
	let o = build(
		&project,
		&out,
		&[
			"--winui-shell",
			shell.to_str().unwrap(),
			"--win32-runtime",
			stub.to_str().unwrap(),
			"--output",
			"setup-exe",
		],
	);
	assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
	let setup = out.join("lt-fizz-1.0.0-setup.exe");
	let file = std::fs::read(&setup).unwrap();
	let t = trailer_of(&file);
	assert_eq!(t.runtime, li_retro::chooser::Runtime::WinUi);
	assert!(t.classic.is_none());
	assert_eq!(t.stub_len(), "MZ not really a first stage".len() as u64);

	let m = t.modern.unwrap();
	let unpacked = tmp.path().join("unpacked");
	let mut src = li_lpk::host::FileRange::open(&setup, m.offset, m.len).unwrap();
	li_lpk::host::unpack_from(&mut src, Some(&unpacked), false).unwrap();
	assert_eq!(
		std::fs::read(unpacked.join("LiminalSetup.exe")).unwrap(),
		b"MZ not really a shell"
	);
	assert_eq!(
		std::fs::read(unpacked.join("li_setup.dll")).unwrap(),
		b"MZ not really a library"
	);
	assert_eq!(
		std::fs::read(unpacked.join("Microsoft.UI.Xaml/Assets/cursor.bin")).unwrap(),
		vec![7u8; 5000]
	);
	let notice = std::fs::read_to_string(unpacked.join("NOTICE.txt")).unwrap();
	assert!(
		notice.contains("Windows App SDK") && notice.contains("distributable"),
		"{notice}"
	);

	// The licence page's text carries the clause; the project's own file does not.
	let lip = li_pack::Lip::parse(&std::fs::read(unpacked.join("payload.lip")).unwrap()).unwrap();
	let licence =
		String::from_utf8(lip.read("_project/installer/LICENCE.TXT").unwrap().to_vec()).unwrap();
	assert!(
		licence.contains("Microsoft Windows App SDK and WinUI 3"),
		"{licence}"
	);
	let own = std::fs::read_to_string(project.join("installer/LICENCE.TXT")).unwrap();
	assert!(!own.contains("WinUI") && licence.starts_with(own.trim_end()));

	// Deflated, and nothing else added: the 5000 repeated bytes of the stand-in cost a few dozen, so the file is the
	// stub, the payload and the pack's directory, notice and trailer (a budget of 3 KiB for those).
	let payload = std::fs::metadata(unpacked.join("payload.lip"))
		.unwrap()
		.len();
	let stub_len = t.stub_len();
	assert!(
		file.len() as u64 <= stub_len + payload + 3 * 1024,
		"{} bytes for a {payload}-byte payload",
		file.len()
	);
}

#[test]
fn no_shell_means_no_setup_and_the_build_says_how_to_get_one() {
	let tmp = tempfile::tempdir().unwrap();
	let project = winui_project(tmp.path());
	let stub = tmp.path().join("SETUP.EXE");
	std::fs::write(&stub, b"MZ").unwrap();
	let out = tmp.path().join("out");
	let o = build(
		&project,
		&out,
		&[
			"--win32-runtime",
			stub.to_str().unwrap(),
			"--output",
			"setup-exe",
		],
	);
	assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
	assert!(!out.join("lt-fizz-1.0.0-setup.exe").exists());
	let said = String::from_utf8_lossy(&o.stdout);
	assert!(
		said.contains("needs the WinUI 3 shell") && said.contains("--winui-shell"),
		"{said}"
	);
}

#[test]
fn a_folder_that_is_not_the_shell_is_an_error_naming_what_is_missing() {
	let tmp = tempfile::tempdir().unwrap();
	let project = winui_project(tmp.path());
	let empty = tmp.path().join("empty");
	std::fs::create_dir_all(&empty).unwrap();
	let o = build(
		&project,
		&tmp.path().join("out"),
		&["--winui-shell", empty.to_str().unwrap()],
	);
	assert!(!o.status.success());
	assert!(String::from_utf8_lossy(&o.stderr).contains("LiminalSetup.exe"));
}
