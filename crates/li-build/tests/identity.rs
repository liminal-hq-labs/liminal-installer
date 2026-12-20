// The installer's identity for a target: every field set, none set, bad icons and the version rules.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::fs;
use std::path::Path;

use li_build::identity::{
	DEFAULT_SETUP_ICON_WIN31, IconSource, Kind, UninstallIconSource, for_target,
};
use li_build::project::load;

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

fn fizz() -> tempfile::TempDir {
	let dir = tempfile::tempdir().unwrap();
	copy(
		&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/lt-fizz"),
		dir.path(),
	);
	dir
}

fn icons(name: &str) -> Vec<u8> {
	fs::read(
		Path::new(env!("CARGO_MANIFEST_DIR"))
			.join("../../assets/icons/dist")
			.join(name),
	)
	.unwrap()
}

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

fn strings(identity: &li_build::identity::InstallerIdentity) -> Vec<(String, String)> {
	identity.version_tab.as_ref().unwrap().strings.clone()
}

#[test]
fn a_project_with_no_fields_gets_the_named_defaults() {
	let dir = fizz();
	let project = load(dir.path()).unwrap();
	let target = project.target("windows-x86").unwrap();
	let id = for_target(&project, target, "1.2.3");
	assert_eq!(id.kind, Kind::Win32);
	assert!(id.errors.is_empty() && id.warnings.is_empty());
	assert_eq!(id.description, "Lieutenant Fizz \u{2014} Episode One");
	assert_eq!(id.copyright, "\u{a9} Liminal HQ");
	assert!(id.homepage.is_none() && id.support.is_none() && id.readme.is_none());
	let setup = id.setup_icon.as_ref().unwrap();
	let uninstall = id.uninstall_icon.as_ref().unwrap();
	assert!(setup.is_default && uninstall.is_default);
	assert_eq!(setup.source, IconSource::Bundled);
	assert_eq!(id.uninstall_icon_source, UninstallIconSource::Bundled);
	// Group 1 keeps every image of the bundled icon, group 2 only 16 and 32 pixels.
	assert!(setup.images.iter().any(|i| i.width == 256 && i.png));
	assert!(
		uninstall
			.images
			.iter()
			.all(|i| i.width == 16 || i.width == 32)
	);
	let tab = strings(&id);
	let get = |k: &str| tab.iter().find(|(n, _)| n == k).unwrap().1.clone();
	assert_eq!(
		get("FileDescription"),
		"Lieutenant Fizz \u{2014} Episode One Setup"
	);
	assert_eq!(get("OriginalFilename"), "SETUP.EXE");
	assert_eq!(get("InternalName"), "SETUP");
	assert_eq!(get("Comments"), "Made with Liminal Installer");
	assert_eq!(id.version_tab.as_ref().unwrap().fixed_version, "1.2.3.0");
	assert_eq!(
		id.title_uninstall.as_deref(),
		Some("Lieutenant Fizz \u{2014} Episode One Uninstall")
	);
	assert_eq!(id.names.zip, "lt-fizz-1.2.3-windows-x86.zip");
	assert_eq!(id.names.floppy_label, "LTFIZZ");
	// No ARP value is invented for a field that is not set, and nothing says "template".
	let arp: Vec<&str> = id.arp.iter().map(|f| f.name.as_str()).collect();
	assert_eq!(arp, ["DisplayName", "DisplayVersion", "Publisher"]);
	let text = id.to_text();
	for leftover in ["{{", "}}", "Neutral Sample", "TODO"] {
		assert!(!text.contains(leftover), "{leftover} in {text}");
	}
	let json = serde_json::to_string(&id).unwrap();
	assert!(!json.contains("{{"));
}

#[test]
fn a_project_with_every_field_shows_every_field() {
	let dir = fizz();
	fs::write(dir.path().join("installer/app.ico"), icons("document.ico")).unwrap();
	fs::write(
		dir.path().join("installer/remove.ico"),
		icons("installer.ico"),
	)
	.unwrap();
	add_product_lines(
		dir.path(),
		"icon = \"app.ico\"\nuninstall_icon = \"remove.ico\"\ndescription = \"A space adventure\"\nhomepage = \"https://example.org/fizz\"\nsupport = \"https://example.org/help\"\ncopyright = \"\u{a9} 2026 Fizz Co\"\nlicence_id = \"MIT\"\nreadme = \"{install}/README.TXT\"\n",
	);
	let project = load(dir.path()).unwrap();
	let target = project.target("windows-x86").unwrap();
	let id = for_target(&project, target, "v2.0.0-rc.1");
	assert!(id.errors.is_empty(), "{:?}", id.errors);
	assert_eq!(id.version, "2.0.0-rc.1");
	assert_eq!(
		id.setup_icon.as_ref().unwrap().source,
		IconSource::File("app.ico".into())
	);
	assert!(!id.setup_icon.as_ref().unwrap().is_default);
	assert_eq!(id.uninstall_icon_source, UninstallIconSource::ProductFile);
	assert_eq!(id.description, "A space adventure");
	let tab = strings(&id);
	assert!(tab.contains(&("LegalCopyright".into(), "\u{a9} 2026 Fizz Co".into())));
	assert!(tab.contains(&("FileVersion".into(), "2.0.0-rc.1".into())));
	assert_eq!(id.version_tab.as_ref().unwrap().fixed_version, "2.0.0.0");
	let arp: Vec<(&str, &str)> = id
		.arp
		.iter()
		.map(|f| (f.name.as_str(), f.value.as_str()))
		.collect();
	assert!(arp.contains(&("URLInfoAbout", "https://example.org/fizz")));
	assert!(arp.contains(&("HelpLink", "https://example.org/help")));
	assert!(arp.contains(&("Readme", "{install}/README.TXT")));
	let names: Vec<&str> = id.start_menu.iter().map(|e| e.name.as_str()).collect();
	assert_eq!(
		names,
		[
			"Lieutenant Fizz",
			"Uninstall Lieutenant Fizz \u{2014} Episode One",
			"Read me"
		]
	);
	assert_eq!(id.licence_id.as_deref(), Some("MIT"));
}

#[test]
fn the_identity_serialises_without_the_icon_bytes() {
	let dir = fizz();
	let project = load(dir.path()).unwrap();
	let target = project.target("windows-x86").unwrap();
	let id = for_target(&project, target, "1.0.0");
	let json = serde_json::to_value(&id).unwrap();
	assert_eq!(json["kind"], "win32");
	assert!(json["setup_icon"]["images"].is_array());
	assert!(json["setup_icon"].get("set").is_none());
}

#[test]
fn a_dos_target_has_names_and_no_icons() {
	let dir = fizz();
	let project = load(dir.path()).unwrap();
	let target = project.target("dos-x86").unwrap();
	let id = for_target(&project, target, "1.0.0");
	assert_eq!(id.kind, Kind::Dos);
	assert!(id.setup_icon.is_none() && id.version_tab.is_none() && id.arp.is_empty());
	assert_eq!(id.names.pack, "SETUP.LPK");
}

#[test]
fn a_native_package_target_has_no_setup_program() {
	let dir = fizz();
	let project = load(dir.path()).unwrap();
	let target = project.target("linux-x86_64").unwrap();
	let id = for_target(&project, target, "1.0.0");
	assert_eq!(id.kind, Kind::Package);
	assert_eq!(id.names.setup, "");
	assert_eq!(id.names.pack, "lt-fizz-1.0.0-linux-x86_64.lip");
}

#[test]
fn a_version_with_no_number_warns_and_stays_text() {
	let dir = fizz();
	let project = load(dir.path()).unwrap();
	let target = project.target("windows-x86").unwrap();
	let id = for_target(&project, target, "nightly");
	assert!(id.warnings.iter().any(|w| w.code == "version-not-numeric"));
	assert_eq!(id.version_tab.as_ref().unwrap().fixed_version, "0.0.0.0");
	assert!(strings(&id).contains(&("FileVersion".into(), "nightly".into())));
}

#[test]
fn an_icon_file_that_cannot_be_read_is_an_error_and_the_default_stands_in() {
	let dir = fizz();
	fs::write(dir.path().join("installer/app.ico"), b"not an icon").unwrap();
	add_product_lines(
		dir.path(),
		"icon = \"app.ico\"\nuninstall_icon = \"gone.ico\"\n",
	);
	let project = load(dir.path()).unwrap();
	let target = project.target("windows-x86").unwrap();
	let id = for_target(&project, target, "1.0.0");
	let codes: Vec<&str> = id.errors.iter().map(|e| e.code.as_str()).collect();
	assert_eq!(codes, ["bad-icon", "bad-icon"]);
	assert!(id.setup_icon.as_ref().unwrap().is_default);
}

#[test]
fn a_windows_3_1_icon_without_a_16_colour_image_keeps_the_liminal_one() {
	let dir = fizz();
	// The bundled 32-bit-only look: take the uninstaller's 256-pixel PNG-only subset by using a
	// file the Win32 target accepts but Windows 3.1 cannot show.
	let only_32_bit = {
		let set = li_stamp::IconSet::parse(&icons("installer.ico")).unwrap();
		let images: Vec<_> = set
			.images
			.into_iter()
			.filter(|i| i.bit_count == 32)
			.collect();
		li_stamp::IconSet { images }.to_ico()
	};
	fs::write(dir.path().join("installer/app.ico"), only_32_bit).unwrap();
	add_product_lines(dir.path(), "icon = \"app.ico\"\n");
	let project = load(dir.path()).unwrap();
	let target = project.target("win16-x86").unwrap();
	let id = for_target(&project, target, "1.0.0");
	assert_eq!(id.kind, Kind::Win16);
	assert!(id.warnings.iter().any(|w| w.code == "icon-no-16-colour"));
	let setup = id.setup_icon.as_ref().unwrap();
	assert!(setup.is_default);
	assert_eq!(
		setup.set,
		li_stamp::IconSet::parse(DEFAULT_SETUP_ICON_WIN31).unwrap()
	);
	let groups = id.win16_groups();
	assert_eq!(groups.iter().map(|g| g.0).collect::<Vec<_>>(), [1, 2]);
}

#[test]
fn the_win32_stamp_is_the_identity() {
	let dir = fizz();
	let project = load(dir.path()).unwrap();
	let target = project.target("windows-x86").unwrap();
	let id = for_target(&project, target, "1.2.3-beta.1");
	let stamp = id.win32_stamp().unwrap();
	let exe = stamp.identity.unwrap();
	assert_eq!(exe.fixed_file_version.to_string(), "1.2.3.0");
	assert_eq!(exe.file_version, "1.2.3-beta.1");
	assert!(stamp.manifest.is_some());
	let dos = project.target("dos-x86").unwrap();
	assert!(for_target(&project, dos, "1.0.0").win32_stamp().is_none());
}

#[test]
fn the_manifest_follows_the_look() {
	use li_build::identity::manifest_look;
	use li_model::{Look, Win32Options};
	let dir = fizz();
	let mut project = load(dir.path()).unwrap();
	let level = li_build::identity::EXECUTION_LEVEL.unwrap();
	let manifest_of = |project: &li_build::project::Project| {
		let target = project.target("windows-x86").unwrap();
		let id = for_target(project, target, "1.0.0");
		assert_eq!(
			id.version_tab.as_ref().unwrap().look,
			target.win32.map_or(Look::Classic, |w| w.look)
		);
		li_stamp::manifest::manifest_with_look(level, manifest_look(id.version_tab.unwrap().look))
	};
	// A target with no table gets today's manifest, byte for byte.
	let classic = manifest_of(&project);
	assert_eq!(classic, li_stamp::manifest::manifest(level));
	for look in [Look::Auto, Look::Modern] {
		let target = project
			.installer
			.targets
			.iter_mut()
			.find(|t| t.id == "windows-x86")
			.unwrap();
		target.win32 = Some(Win32Options {
			look,
			..Win32Options::default()
		});
		let text = String::from_utf8(manifest_of(&project)).unwrap();
		assert!(text.contains("Microsoft.Windows.Common-Controls"));
		assert!(text.contains("PerMonitorV2"));
	}
	let target = project
		.installer
		.targets
		.iter_mut()
		.find(|t| t.id == "windows-x86")
		.unwrap();
	target.win32 = Some(Win32Options {
		look: Look::Classic,
		..Win32Options::default()
	});
	assert_eq!(manifest_of(&project), classic);
}
