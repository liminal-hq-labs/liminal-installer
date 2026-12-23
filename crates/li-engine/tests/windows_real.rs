// The real machine on Windows: the registry in both views, elevation and a shortcut's AppUserModelID.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Runs only on Windows. Each test works under its own `LiminalInstallerTest` key and removes it.
//! The `HKLM` test needs an elevated process and says so when it skips.

#![cfg(windows)]

use li_engine::machine::{Machine, registry_entry_key};
use li_engine::real_windows::{self, KeyPath};
use li_engine::{DirPayload, InstallRequest, Project, RealMachine, RunOptions};
use li_model::{Operation, Scope};

fn unique(tag: &str) -> String {
	format!("LiminalInstallerTest\\{tag}-{}", std::process::id())
}

fn op_json(key: &str, name: &str, value: &str) -> String {
	serde_json::to_string(&Operation::RegistrySet {
		key: key.to_owned(),
		name: name.to_owned(),
		value: value.to_owned(),
	})
	.unwrap()
}

#[test]
fn hkcu_values_round_trip_and_the_empty_keys_go() {
	let mut m = RealMachine::from_environment();
	let key = format!(r"HKCU\Software\{}\Deep\Er", unique("round"));
	let text = registry_entry_key(&key, "DisplayName");
	let size = registry_entry_key(&key, "EstimatedSize");
	let default = registry_entry_key(&key, "");

	m.registry_set(&text, Some(&op_json(&key, "DisplayName", "Plume Notes")))
		.unwrap();
	m.registry_set(
		&size,
		Some(&op_json(&key, "EstimatedSize", "dword:0000002a")),
	)
	.unwrap();
	m.registry_set(&default, Some(&op_json(&key, "", r"C:\Apps\Plume Notes")))
		.unwrap();

	assert_eq!(
		m.registry_value(&key, "DisplayName").as_deref(),
		Some("Plume Notes")
	);
	assert_eq!(
		m.registry_value(&key, "EstimatedSize").as_deref(),
		Some("dword:0000002a")
	);
	assert_eq!(
		m.registry_value(&key, "").as_deref(),
		Some(r"C:\Apps\Plume Notes")
	);
	// What a previous value reads back as is what puts it back.
	let previous = m.registry_get(&text);
	m.registry_set(&text, Some(&op_json(&key, "DisplayName", "Changed")))
		.unwrap();
	assert_eq!(
		m.registry_value(&key, "DisplayName").as_deref(),
		Some("Changed")
	);
	m.registry_set(&text, previous.as_deref()).unwrap();
	assert_eq!(
		m.registry_value(&key, "DisplayName").as_deref(),
		Some("Plume Notes")
	);

	for entry in [&text, &size, &default] {
		m.registry_set(entry, None).unwrap();
	}
	assert!(m.registry_get(&text).is_none());
	// The key and every empty parent below `Software` are pruned.
	assert!(!real_windows::key_exists(&KeyPath::parse(&key).unwrap()));
	let vendor = KeyPath::parse(r"HKCU\Software\LiminalInstallerTest").unwrap();
	assert!(!real_windows::key_exists(&vendor));
	assert!(real_windows::key_exists(
		&KeyPath::parse(r"HKCU\Software").unwrap()
	));
}

#[test]
fn a_sandboxed_machine_leaves_the_registry_alone() {
	let dir = tempfile::tempdir().unwrap();
	let mut m = RealMachine::sandboxed(dir.path()).unwrap();
	let key = format!(r"HKCU\Software\{}", unique("sandbox"));
	let entry = registry_entry_key(&key, "Name");
	m.registry_set(&entry, Some(&op_json(&key, "Name", "x")))
		.unwrap();
	assert!(m.registry_value(&key, "Name").is_some());
	let real = KeyPath::parse(&key).unwrap();
	assert!(real_windows::read_value(&real, "Name").is_none());
	m.registry_set(&entry, None).unwrap();
}

#[test]
fn the_two_machine_views_are_the_same_data_under_different_paths() {
	let m = RealMachine::from_environment_scoped(Scope::Machine);
	if !m.is_elevated() {
		eprintln!("skipped: HKLM needs an elevated process");
		return;
	}
	let mut m = m;
	let tail = unique("views");
	let in_32 = format!(r"HKLM32\SOFTWARE\{tail}");
	let literal = format!(r"HKLM\SOFTWARE\WOW6432Node\{tail}");
	let in_64 = format!(r"HKLM\SOFTWARE\{tail}");
	let entry = registry_entry_key(&in_32, "pv");
	m.registry_set(&entry, Some(&op_json(&in_32, "pv", "1.2.3")))
		.unwrap();
	assert_eq!(m.registry_value(&literal, "pv").as_deref(), Some("1.2.3"));
	assert_eq!(m.registry_value(&in_32, "pv").as_deref(), Some("1.2.3"));
	assert!(m.registry_value(&in_64, "pv").is_none());
	m.registry_set(&entry, None).unwrap();
	assert!(m.registry_value(&literal, "pv").is_none());
	let vendor = KeyPath::parse(r"HKLM32\SOFTWARE\LiminalInstallerTest").unwrap();
	assert!(!real_windows::key_exists(&vendor));
}

#[test]
fn elevation_is_detected() {
	let m = RealMachine::from_environment();
	// `LI_EXPECT_ELEVATED=1` or `=0` pins the answer where the run knows it.
	if let Ok(expected) = std::env::var("LI_EXPECT_ELEVATED") {
		assert_eq!(m.is_elevated(), expected == "1");
	}
	assert_eq!(m.is_elevated(), real_windows::is_elevated());
}

#[test]
fn a_shortcut_carries_its_app_user_model_id() {
	let dir = tempfile::tempdir().unwrap();
	let file = dir.path().join("Plume Notes.lnk");
	let target = dir.path().join("Plume Notes.exe");
	std::fs::write(&target, b"MZ").unwrap();
	let mut m = RealMachine::from_environment();
	assert_eq!(m.shortcut_extension(), "lnk");
	let made = m
		.write_shortcut(
			&file,
			&target,
			Some("--background"),
			Some("ca.liminalhq.plumenotes"),
		)
		.unwrap();
	assert!(made);
	let link = real_windows::read_link(&file).unwrap();
	// The shell reports the long form of a path a runner's temporary folder gives in its 8.3 form.
	assert_eq!(
		std::fs::canonicalize(&link.target).unwrap(),
		std::fs::canonicalize(&target).unwrap()
	);
	assert_eq!(link.args, "--background");
	assert_eq!(link.app_id.as_deref(), Some("ca.liminalhq.plumenotes"));

	let plain = dir.path().join("Plain.lnk");
	m.write_shortcut(&plain, &target, None, None).unwrap();
	assert_eq!(real_windows::read_link(&plain).unwrap().app_id, None);
}

/// A one-file Windows product with a test-only id, so its Installed apps entry is its own.
fn tiny_product(root: &std::path::Path, id: &str) -> Project {
	let installer = root.join("installer");
	std::fs::create_dir_all(installer.join("dist")).unwrap();
	std::fs::write(installer.join("dist/APP.EXE"), b"MZ").unwrap();
	std::fs::write(
		installer.join("installer.toml"),
		format!(
			"[product]\nid = \"{id}\"\nname = \"Liminal test {id}\"\npublisher = \"Liminal HQ\"\nversion = \"1.0.0\"\n\n[defaults]\nscope = \"user\"\n\n[[target]]\nid = \"windows-x86_64\"\nrenderer = \"canvas\"\noutputs = [\"lip\"]\n"
		),
	)
	.unwrap();
	std::fs::write(
		installer.join("components.toml"),
		"[[component]]\nid = \"app\"\nname = \"App\"\nrequired = true\nfiles = [{ from = \"dist/APP.EXE\", to = \"{install}/\" }]\n",
	)
	.unwrap();
	Project::load(root).unwrap()
}

#[test]
fn a_per_user_install_is_listed_in_installed_apps_until_it_is_uninstalled() {
	let tmp = tempfile::tempdir().unwrap();
	let id = format!("hq.liminal.test-arp-{}", std::process::id());
	let project = tiny_product(tmp.path(), &id);
	let payload = DirPayload::new(&project.dir).unwrap();
	let dir = tmp.path().join("Apps").join("Test");
	let req = InstallRequest {
		target: "windows-x86_64".into(),
		install_dir: dir.clone(),
		scope: Scope::User,
		components: None,
		version: None,
		feed: None,
		channel: None,
		uninstaller: Some("{install}/.liminal/runner/liminal-canvas.exe".into()),
	};
	let mut m = RealMachine::from_environment_scoped(Scope::User);
	li_engine::install(&mut m, &project, &payload, &req, &mut RunOptions::default()).unwrap();
	let key = KeyPath::parse(&format!(
		r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\{id}"
	))
	.unwrap();
	let read = |name: &str| real_windows::read_value(&key, name);
	assert_eq!(read("DisplayName"), Some(format!("Liminal test {id}")));
	assert_eq!(read("DisplayVersion").as_deref(), Some("1.0.0"));
	let runner = dir.join(r".liminal\runner\liminal-canvas.exe");
	assert_eq!(
		read("UninstallString"),
		Some(format!("\"{}\" uninstall", runner.display()))
	);
	assert_eq!(
		read("QuietUninstallString"),
		Some(format!("\"{}\" --headless uninstall", runner.display()))
	);
	assert_eq!(read("InstallLocation"), Some(dir.display().to_string()));
	assert_eq!(read("NoModify").as_deref(), Some("dword:00000001"));
	assert_eq!(read("EstimatedSize").as_deref(), Some("dword:00000001"));
	// The 64-bit view of the machine's list is not touched by a per-user install.
	let machine = KeyPath::parse(&format!(
		r"HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall\{id}"
	))
	.unwrap();
	assert!(!real_windows::key_exists(&machine));

	// A reinstall rewrites the one entry.
	let mut again = req.clone();
	again.version = Some("1.0.1".into());
	li_engine::install(
		&mut m,
		&project,
		&payload,
		&again,
		&mut RunOptions::default(),
	)
	.unwrap();
	assert_eq!(read("DisplayVersion").as_deref(), Some("1.0.1"));

	li_engine::uninstall(&mut m, None, &dir, &mut RunOptions::default()).unwrap();
	assert!(
		!real_windows::key_exists(&key),
		"the key goes with its last value"
	);
}
