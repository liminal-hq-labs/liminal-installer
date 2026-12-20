// Product metadata checks: one passing and one failing fixture for each code.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::fs;
use std::path::Path;

use li_build::{DefaultChecker, Diagnostic, Severity, check_project, gate, project::load};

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

/// A copy of the Lieutenant Fizz example, with a real licence so only what a test changes shows.
fn fizz() -> tempfile::TempDir {
	let dir = tempfile::tempdir().unwrap();
	copy(
		&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/lt-fizz"),
		dir.path(),
	);
	fs::write(
		dir.path().join("installer/LICENCE.TXT"),
		"The Fizz licence.\n\nYou may play the game.\n",
	)
	.unwrap();
	dir
}

/// Adds lines to the `[product]` table.
fn add_product_lines(dir: &Path, lines: &str) {
	let file = dir.join("installer/installer.toml");
	let text = fs::read_to_string(&file).unwrap();
	let edited = text.replacen(
		"licence   = \"LICENCE.TXT\"\n",
		&format!("licence   = \"LICENCE.TXT\"\n{lines}"),
		1,
	);
	assert_ne!(text, edited);
	fs::write(file, edited).unwrap();
}

fn found(dir: &Path) -> Vec<Diagnostic> {
	let project = load(dir).unwrap();
	check_project(&project, &[], &[&DefaultChecker]).diagnostics
}

fn codes(dir: &Path) -> Vec<String> {
	found(dir).into_iter().map(|d| d.code).collect()
}

/// An `.ico` whose directory lists `images` as (width, height, bits), each with a 4-byte body.
fn ico(images: &[(u8, u8, u16)]) -> Vec<u8> {
	let mut out = vec![0, 0, 1, 0];
	out.extend((images.len() as u16).to_le_bytes());
	let mut offset = 6 + 16 * images.len() as u32;
	for (width, height, bits) in images {
		out.extend([*width, *height, 0, 0, 1, 0]);
		out.extend(bits.to_le_bytes());
		out.extend(4u32.to_le_bytes());
		out.extend(offset.to_le_bytes());
		offset += 4;
	}
	out.extend(std::iter::repeat_n(7u8, images.len() * 4));
	out
}

const PRODUCT_CODES: &[&str] = &[
	"bad-icon",
	"icon-no-classic",
	"icon-no-16-colour",
	"icon-too-large",
	"bad-url",
	"readme-not-installed",
	"licence-missing",
	"licence-placeholder",
	"stale-product-name",
	"uninstall-finish-reuses-install",
];

fn product_codes(dir: &Path) -> Vec<String> {
	codes(dir)
		.into_iter()
		.filter(|c| PRODUCT_CODES.contains(&c.as_str()))
		.collect()
}

#[test]
fn a_product_without_the_new_fields_reports_none_of_the_icon_url_or_readme_codes() {
	let dir = fizz();
	let got = product_codes(dir.path());
	for code in [
		"bad-icon",
		"icon-no-classic",
		"icon-no-16-colour",
		"icon-too-large",
		"bad-url",
		"readme-not-installed",
		"licence-missing",
		"licence-placeholder",
	] {
		assert!(!got.iter().any(|c| c == code), "{code} in {got:?}");
	}
}

#[test]
fn bad_icon() {
	let dir = fizz();
	add_product_lines(dir.path(), "icon = \"missing.ico\"\n");
	assert!(product_codes(dir.path()).contains(&"bad-icon".to_owned()));
	fs::write(dir.path().join("installer/missing.ico"), b"not an icon").unwrap();
	assert!(product_codes(dir.path()).contains(&"bad-icon".to_owned()));
	fs::write(
		dir.path().join("installer/missing.ico"),
		ico(&[(32, 32, 4), (16, 16, 4)]),
	)
	.unwrap();
	assert!(!product_codes(dir.path()).contains(&"bad-icon".to_owned()));
}

#[test]
fn icon_no_classic_and_no_16_colour() {
	let dir = fizz();
	add_product_lines(dir.path(), "icon = \"app.ico\"\n");
	let file = dir.path().join("installer/app.ico");
	// 32-bit only: neither Windows 95 nor Windows 3.1 can show it.
	fs::write(&file, ico(&[(32, 32, 32), (16, 16, 4)])).unwrap();
	let got = product_codes(dir.path());
	assert!(got.contains(&"icon-no-classic".to_owned()), "{got:?}");
	assert!(got.contains(&"icon-no-16-colour".to_owned()), "{got:?}");
	// 256 colours suits Windows 95 and still fails Windows 3.1.
	fs::write(&file, ico(&[(32, 32, 8)])).unwrap();
	let got = product_codes(dir.path());
	assert!(!got.contains(&"icon-no-classic".to_owned()), "{got:?}");
	assert!(got.contains(&"icon-no-16-colour".to_owned()), "{got:?}");
	// 16 colours suits both.
	fs::write(&file, ico(&[(32, 32, 4), (32, 32, 32)])).unwrap();
	let got = product_codes(dir.path());
	assert!(!got.contains(&"icon-no-classic".to_owned()), "{got:?}");
	assert!(!got.contains(&"icon-no-16-colour".to_owned()), "{got:?}");
}

#[test]
fn the_uninstall_icon_is_checked_too() {
	let dir = fizz();
	add_product_lines(dir.path(), "uninstall_icon = \"remove.ico\"\n");
	fs::write(
		dir.path().join("installer/remove.ico"),
		ico(&[(32, 32, 32)]),
	)
	.unwrap();
	assert!(product_codes(dir.path()).contains(&"icon-no-classic".to_owned()));
}

#[test]
fn icon_too_large() {
	let dir = fizz();
	add_product_lines(dir.path(), "icon = \"app.ico\"\n");
	let mut big = ico(&[(32, 32, 4)]);
	big.extend(std::iter::repeat_n(0u8, 300 * 1024));
	fs::write(dir.path().join("installer/app.ico"), &big).unwrap();
	assert!(product_codes(dir.path()).contains(&"icon-too-large".to_owned()));
	fs::write(dir.path().join("installer/app.ico"), ico(&[(32, 32, 4)])).unwrap();
	assert!(!product_codes(dir.path()).contains(&"icon-too-large".to_owned()));
}

#[test]
fn bad_url() {
	let dir = fizz();
	add_product_lines(
		dir.path(),
		"homepage = \"https://example.org/fizz\"\nsupport = \"example.org/help\"\n",
	);
	let bad: Vec<_> = found(dir.path())
		.into_iter()
		.filter(|d| d.code == "bad-url")
		.collect();
	assert_eq!(bad.len(), 1, "{bad:?}");
	assert!(bad[0].message.contains("support"));
}

#[test]
fn readme_not_installed() {
	let dir = fizz();
	add_product_lines(dir.path(), "readme = \"{install}/NOWHERE.TXT\"\n");
	assert!(product_codes(dir.path()).contains(&"readme-not-installed".to_owned()));
	// Not under {install} at all.
	let file = dir.path().join("installer/installer.toml");
	let text = fs::read_to_string(&file)
		.unwrap()
		.replace("{install}/NOWHERE.TXT", "C:/README.TXT");
	fs::write(&file, text).unwrap();
	assert!(product_codes(dir.path()).contains(&"readme-not-installed".to_owned()));
}

#[test]
fn readme_installed_by_a_rule() {
	let dir = fizz();
	let components = dir.path().join("installer/components.toml");
	let text = fs::read_to_string(&components).unwrap();
	let edited = format!(
		"{text}\n[[component]]\nid = \"notes\"\nname = \"Notes\"\nfiles = [{{ from = \"dist/{{target}}/READ*.TXT\", to = \"{{install}}/\" }}]\n"
	);
	fs::write(&components, edited).unwrap();
	add_product_lines(dir.path(), "readme = \"{install}/readme.txt\"\n");
	assert!(!product_codes(dir.path()).contains(&"readme-not-installed".to_owned()));
}

#[test]
fn licence_missing() {
	let dir = fizz();
	fs::remove_file(dir.path().join("installer/LICENCE.TXT")).unwrap();
	assert!(product_codes(dir.path()).contains(&"licence-missing".to_owned()));
	let file = dir.path().join("installer/installer.toml");
	let text = fs::read_to_string(&file)
		.unwrap()
		.replace("licence   = \"LICENCE.TXT\"\n", "");
	fs::write(&file, text).unwrap();
	assert!(product_codes(dir.path()).contains(&"licence-missing".to_owned()));
}

#[test]
fn licence_placeholder_is_a_warning_to_check_and_an_error_to_a_build() {
	let dir = fizz();
	fs::write(
		dir.path().join("installer/LICENCE.TXT"),
		"Lieutenant Fizz \u{2014} Episode One licence\n\nThis file is a stand-in. Replace it with your own licence text.\nIt grants no rights to any product.\n",
	)
	.unwrap();
	let report = check_project(&load(dir.path()).unwrap(), &[], &[&DefaultChecker]);
	let one = report
		.diagnostics
		.iter()
		.find(|d| d.code == "licence-placeholder")
		.expect("reported");
	assert_eq!(one.severity, Severity::Warning);
	let gated = gate(&load(dir.path()).unwrap(), "windows-x86");
	let one = gated
		.diagnostics
		.iter()
		.find(|d| d.code == "licence-placeholder")
		.expect("reported");
	assert_eq!(one.severity, Severity::Error);
	assert!(!gated.ok);
}

#[test]
fn a_licence_that_only_says_it_is_a_stand_in_warns_a_build_too() {
	let dir = fizz();
	fs::write(
		dir.path().join("installer/LICENCE.TXT"),
		"Fizz licence\n\nThis file is a stand-in. It lets the examples exercise the licence page.\n",
	)
	.unwrap();
	let gated = gate(&load(dir.path()).unwrap(), "windows-x86");
	let one = gated
		.diagnostics
		.iter()
		.find(|d| d.code == "licence-placeholder")
		.expect("reported");
	assert_eq!(one.severity, Severity::Warning);
}

#[test]
fn the_template_licence_is_a_placeholder_once_the_name_is_filled() {
	let dir = fizz();
	fs::write(
		dir.path().join("installer/LICENCE.TXT"),
		"Lieutenant Fizz \u{2014} Episode One licence\r\n\r\nThis file is a stand-in. Replace it with your own licence text.\r\nIt grants no rights to any product.\r\n",
	)
	.unwrap();
	assert!(product_codes(dir.path()).contains(&"licence-placeholder".to_owned()));
}

#[test]
fn stale_product_name() {
	let dir = fizz();
	let layout = dir.path().join("installer/layouts");
	fs::create_dir_all(&layout).unwrap();
	fs::write(
		layout.join("stale.layout.json"),
		r#"{ "version": 1, "id": "stale", "root": { "kind": "window", "props": { "title": "Neutral Sample Setup" } } }"#,
	)
	.unwrap();
	assert!(product_codes(dir.path()).contains(&"stale-product-name".to_owned()));
	fs::write(
		layout.join("stale.layout.json"),
		r#"{ "version": 1, "id": "stale", "root": { "kind": "window", "props": { "title": "{product.name} Setup" } } }"#,
	)
	.unwrap();
	assert!(!product_codes(dir.path()).contains(&"stale-product-name".to_owned()));
}

#[test]
fn uninstall_finish_reuses_install() {
	let dir = fizz();
	let flows = dir.path().join("installer/flows");
	let install = fs::read_to_string(flows.join("install.flow.json")).unwrap();
	let uninstall = fs::read_to_string(flows.join("uninstall.flow.json")).unwrap();
	let finish = |text: &str| -> String {
		let value: serde_json::Value = serde_json::from_str(text).unwrap();
		value["steps"]
			.as_array()
			.unwrap()
			.iter()
			.find(|s| s["type"] == "finish")
			.unwrap()["layout"]
			.as_str()
			.unwrap()
			.to_owned()
	};
	let same = finish(&install) == finish(&uninstall);
	assert_eq!(
		product_codes(dir.path()).contains(&"uninstall-finish-reuses-install".to_owned()),
		same
	);
	// Force each case.
	let forced = uninstall.replace(
		&format!("\"layout\": \"{}\"", finish(&uninstall)),
		&format!("\"layout\": \"{}\"", finish(&install)),
	);
	fs::write(flows.join("uninstall.flow.json"), forced).unwrap();
	assert!(product_codes(dir.path()).contains(&"uninstall-finish-reuses-install".to_owned()));
	let distinct = fs::read_to_string(flows.join("uninstall.flow.json"))
		.unwrap()
		.replace(
			&format!("\"layout\": \"{}\"", finish(&install)),
			"\"layout\": \"removed\"",
		);
	fs::write(flows.join("uninstall.flow.json"), distinct).unwrap();
	assert!(!product_codes(dir.path()).contains(&"uninstall-finish-reuses-install".to_owned()));
}

/// The codes the runtime checks give for Lieutenant Fizz after `edit` changes its targets.
fn runtime_codes(edit: impl FnOnce(&mut Vec<li_model::Target>)) -> Vec<String> {
	let dir = fizz();
	let mut project = load(dir.path()).unwrap();
	edit(&mut project.installer.targets);
	check_project(&project, &[], &[&DefaultChecker])
		.diagnostics
		.into_iter()
		.map(|d| d.code)
		.filter(|code| {
			code.starts_with("fallback-")
				|| code.starts_with("runtime-")
				|| code.starts_with("window-")
				|| code.starts_with("webview2-")
		})
		.collect()
}

#[test]
fn lt_fizz_has_no_runtime_findings_until_it_asks_for_something() {
	assert!(runtime_codes(|_| {}).is_empty());
}

#[test]
fn a_fallback_on_lt_fizz_is_checked_against_its_own_targets() {
	let good = runtime_codes(|targets| {
		let web = targets.iter_mut().find(|t| t.renderer == "web").unwrap();
		web.fallback = Some("windows-x86:win32-classic".into());
	});
	assert!(good.is_empty(), "{good:?}");
	let missing = runtime_codes(|targets| {
		let web = targets.iter_mut().find(|t| t.renderer == "web").unwrap();
		web.fallback = Some("windows-x86:win16".into());
	});
	assert_eq!(missing, ["fallback-missing"]);
}

#[test]
fn a_winui_target_is_no_longer_refused_by_the_build_gate() {
	let dir = fizz();
	let mut project = load(dir.path()).unwrap();
	let web = project
		.installer
		.targets
		.iter_mut()
		.find(|t| t.renderer == "web")
		.unwrap();
	web.renderer = "winui3".into();
	let report = li_build::check::check_project(
		&project,
		&["windows-x86_64:winui3".to_owned()],
		&[&DefaultChecker],
	);
	assert!(
		!report
			.diagnostics
			.iter()
			.any(|d| d.code == "runtime-not-built"),
		"{:?}",
		report.diagnostics
	);
	assert!(
		report
			.diagnostics
			.iter()
			.any(|d| d.severity == Severity::Warning && d.code == "runtime-outweighs-product"),
		"{:?}",
		report.diagnostics
	);
}
