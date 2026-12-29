// The Installed apps entry (the Uninstall registry key) of an engine-driven Windows install.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

mod common;

use std::path::Path;

use li_engine::{InstallRequest, Machine, RunOptions, SimMachine};
use li_model::{Operation, Receipt, Scope};

const PRODUCT: &str = "hq.liminal.fixture";
const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
const RUNNER: &str = "{install}/.liminal/runner/liminal-canvas.exe";
const DIR: &str = "/sim/apps/Fixture";

fn key_of(hive: &str) -> String {
	format!(r"{hive}\{UNINSTALL}\{PRODUCT}")
}

fn windows_request(dir: &Path, scope: Scope) -> InstallRequest {
	let mut req = common::request(dir);
	req.target = "windows-x86_64".into();
	req.scope = scope;
	req.uninstaller = Some(RUNNER.into());
	req
}

fn windows() -> SimMachine {
	SimMachine::new().with_os("windows")
}

fn install(m: &mut SimMachine, req: &InstallRequest) -> Receipt {
	let project = common::project();
	let payload = common::payload(&project);
	li_engine::install(m, &project, &payload, req, &mut RunOptions::default()).unwrap()
}

fn uninstall(m: &mut SimMachine, dir: &Path) {
	li_engine::uninstall(m, None, dir, &mut RunOptions::default()).unwrap();
}

/// Every registry value the machine holds under `key`.
fn values_under(m: &SimMachine, key: &str) -> Vec<(String, String)> {
	let prefix = format!("registry:{key}:");
	m.registry()
		.keys()
		.filter_map(|k| k.strip_prefix(&prefix))
		.map(|name| (name.to_owned(), m.registry_value(key, name).unwrap()))
		.collect()
}

fn registrations(r: &Receipt) -> Vec<&Operation> {
	r.operations
		.iter()
		.filter(|o| matches!(o, Operation::OsRegister { .. }))
		.collect()
}

/// What the classic Win32 setup writes for the same product (`li_retro::install`).
fn classic_entry(m: &SimMachine, key: &str, dir: &str) {
	let uninst = format!(r"{dir}\UNINST.EXE");
	m.add_file(Path::new(&uninst), b"MZ", true);
	for (name, value) in [
		("DisplayName", "Fixture"),
		("DisplayVersion", "0.9.0"),
		("Publisher", "Liminal HQ"),
		("InstallLocation", dir),
		("UninstallString", &format!("\"{uninst}\" /U \"{dir}\"")),
		("DisplayIcon", &format!("{uninst},1")),
		("InstallDate", "20261201"),
		("Readme", &format!(r"{dir}\README.TXT")),
		("EstimatedSize", "dword:00000004"),
		("NoModify", "dword:00000001"),
		("NoRepair", "dword:00000001"),
	] {
		m.set_registry_value(key, name, value);
	}
}

#[test]
fn a_windows_install_adds_an_installed_apps_entry_and_the_uninstall_removes_it() {
	let mut m = windows();
	let dir = Path::new(DIR);
	let receipt = install(&mut m, &windows_request(dir, Scope::User));
	let key = key_of("HKCU");
	let runner = r"\sim\apps\Fixture\.liminal\runner\liminal-canvas.exe";
	let size = m.registry_value(&key, "EstimatedSize").unwrap();
	assert_eq!(
		values_under(&m, &key),
		[
			("DisplayIcon", format!("{runner},0")),
			("DisplayName", "Fixture".into()),
			("DisplayVersion", "1.0.0".into()),
			("EstimatedSize", size.clone()),
			("InstallLocation", r"\sim\apps\Fixture".into()),
			("NoModify", "dword:00000001".into()),
			("NoRepair", "dword:00000001".into()),
			("Publisher", "Liminal HQ".into()),
			(
				"QuietUninstallString",
				format!("\"{runner}\" --headless uninstall")
			),
			("UninstallString", format!("\"{runner}\" uninstall")),
		]
		.map(|(n, v)| (n.to_owned(), v))
	);
	assert_ne!(
		size, "dword:00000000",
		"the size of the copied files, in KiB"
	);
	assert_eq!(registrations(&receipt).len(), 1);
	assert!(
		values_under(&m, &key_of("HKLM")).is_empty(),
		"a per-user install leaves the machine's list alone"
	);

	uninstall(&mut m, dir);
	assert!(values_under(&m, &key).is_empty());
	assert!(m.registry().is_empty(), "{:?}", m.registry());
}

#[test]
fn a_bundled_icon_is_installed_and_named_in_the_entry_and_the_uninstall_removes_it() {
	// The build bundles the product's icon when the main program has none (D282).
	let mut m = windows();
	let dir = Path::new(DIR);
	let project = common::project();
	let plain = li_engine::pack_payload(&project, "windows-x86_64").unwrap();
	let icon = b"\0\0\x01\0an icon";
	let lip = li_engine::bundle::add_icon(&plain, icon).unwrap();
	let payload = li_engine::LipPayload::from_bytes(&lip).unwrap();
	let req = windows_request(dir, Scope::User);
	li_engine::install(&mut m, &project, &payload, &req, &mut RunOptions::default()).unwrap();
	let kept = r"\sim\apps\Fixture\.liminal\icon.ico";
	assert_eq!(
		m.registry_value(&key_of("HKCU"), "DisplayIcon").as_deref(),
		Some(kept)
	);
	let file = dir.join(".liminal/icon.ico");
	assert_eq!(m.read(&file).unwrap(), icon);
	uninstall(&mut m, dir);
	assert!(m.kind(&file).is_none());
	assert!(m.registry().is_empty(), "{:?}", m.registry());
}

#[test]
fn a_machine_wide_install_writes_the_machine_list_in_the_64_bit_view() {
	let mut m = windows().elevated();
	let dir = Path::new(DIR);
	install(&mut m, &windows_request(dir, Scope::Machine));
	assert_eq!(
		m.registry_value(&key_of("HKLM"), "DisplayName").as_deref(),
		Some("Fixture")
	);
	assert!(values_under(&m, &key_of("HKCU")).is_empty());
	assert!(values_under(&m, &key_of("HKLM32")).is_empty());
	uninstall(&mut m, dir);
	assert!(m.registry().is_empty(), "{:?}", m.registry());
}

#[test]
fn a_reinstall_and_a_modify_keep_exactly_one_entry() {
	let mut m = windows();
	let dir = Path::new(DIR);
	install(&mut m, &windows_request(dir, Scope::User));
	let mut again = windows_request(dir, Scope::User);
	again.version = Some("1.1.0".into());
	again.components = Some(vec!["sound".into()]);
	let receipt = install(&mut m, &again);
	assert_eq!(registrations(&receipt).len(), 1);
	let key = key_of("HKCU");
	assert_eq!(
		m.registry_value(&key, "DisplayVersion").as_deref(),
		Some("1.1.0")
	);
	let keys: Vec<String> = m
		.registry()
		.keys()
		.filter(|k| k.contains(UNINSTALL))
		.map(|k| k.rsplit_once(':').unwrap().0.to_owned())
		.collect();
	assert!(
		keys.iter().all(|k| k == &format!("registry:{key}")),
		"{keys:?}"
	);

	// A modify has no request: the entry keeps naming the kept runner.
	let project = common::project();
	let payload = common::payload(&project);
	let receipt = li_engine::modify(
		&mut m,
		&project,
		&payload,
		dir,
		&["game".into()],
		&mut RunOptions::default(),
	)
	.unwrap();
	assert_eq!(registrations(&receipt).len(), 1);
	assert!(
		m.registry_value(&key, "UninstallString")
			.unwrap()
			.ends_with(r#"liminal-canvas.exe" uninstall"#)
	);
	uninstall(&mut m, dir);
	assert!(m.registry().is_empty(), "{:?}", m.registry());
}

#[test]
fn repair_puts_back_a_value_that_went_missing() {
	let mut m = windows();
	let dir = Path::new(DIR);
	install(&mut m, &windows_request(dir, Scope::User));
	m.remove_registry_value(&key_of("HKCU"), "UninstallString");
	let project = common::project();
	let payload = common::payload(&project);
	let report = li_engine::repair(&mut m, &payload, dir, &mut RunOptions::default()).unwrap();
	assert!(
		report
			.restored
			.iter()
			.any(|r| r.starts_with("os_register:")),
		"{:?}",
		report.restored
	);
	assert!(
		m.registry_value(&key_of("HKCU"), "UninstallString")
			.is_some()
	);
}

#[test]
fn only_windows_targets_are_registered() {
	let project = common::project();
	let payload = common::payload(&project);
	let linux = common::request(Path::new(DIR));
	let plan = li_engine::preview(&project, &payload, &linux, &SimMachine::new()).unwrap();
	assert!(
		!plan
			.ops
			.iter()
			.any(|o| matches!(o, Operation::OsRegister { .. }))
	);
	let plan = li_engine::preview(
		&project,
		&payload,
		&windows_request(Path::new(DIR), Scope::User),
		&windows(),
	)
	.unwrap();
	let at = plan
		.ops
		.iter()
		.position(|o| matches!(o, Operation::OsRegister { .. }))
		.expect("a Windows plan registers the product");
	assert!(
		matches!(plan.ops[at + 1], Operation::ReceiptWrite { .. }),
		"registered last, so an uninstall removes the entry first"
	);
}

#[test]
fn an_install_over_a_classic_install_takes_its_entry_and_the_uninstall_puts_it_back() {
	let mut m = windows();
	let key = key_of("HKCU");
	let classic_dir = r"C:\Games\Fixture";
	classic_entry(&m, &key, classic_dir);
	let before = values_under(&m, &key);
	let dir = Path::new(DIR);
	let receipt = install(&mut m, &windows_request(dir, Scope::User));

	// One entry, wholly the new install's: nothing of the classic one is left in it.
	assert!(
		m.registry_value(&key, "UninstallString")
			.unwrap()
			.contains("liminal-canvas.exe")
	);
	assert_eq!(m.registry_value(&key, "InstallDate"), None);
	assert_eq!(m.registry_value(&key, "Readme"), None);
	let Operation::OsRegister { replaced, .. } = registrations(&receipt)[0] else {
		panic!("an entry")
	};
	assert_eq!(
		replaced.first(),
		Some(&key),
		"the classic entry is recorded"
	);
	assert!(replaced.contains(&"InstallDate=20261201".to_owned()));

	// A reinstall keeps the record of the classic entry.
	let receipt = install(&mut m, &windows_request(dir, Scope::User));
	let Operation::OsRegister { replaced, .. } = registrations(&receipt)[0] else {
		panic!("an entry")
	};
	assert!(!replaced.is_empty());

	uninstall(&mut m, dir);
	assert_eq!(values_under(&m, &key), before, "the classic entry is back");
}

#[test]
fn the_classic_entry_is_not_put_back_once_its_install_is_gone() {
	let mut m = windows();
	let key = key_of("HKCU");
	let classic_dir = r"C:\Games\Fixture";
	classic_entry(&m, &key, classic_dir);
	let dir = Path::new(DIR);
	install(&mut m, &windows_request(dir, Scope::User));
	m.remove_file(Path::new(&format!(r"{classic_dir}\UNINST.EXE")))
		.unwrap();
	uninstall(&mut m, dir);
	assert!(values_under(&m, &key).is_empty());
}

#[test]
fn a_machine_wide_install_takes_the_place_of_a_32_bit_classic_entry() {
	let mut m = windows().elevated();
	let classic = key_of("HKLM32");
	classic_entry(&m, &classic, r"C:\Program Files (x86)\Fixture");
	let before = values_under(&m, &classic);
	let dir = Path::new(DIR);
	install(&mut m, &windows_request(dir, Scope::Machine));
	assert!(
		values_under(&m, &classic).is_empty(),
		"one entry in Installed apps, not one in each view"
	);
	assert_eq!(
		m.registry_value(&key_of("HKLM"), "DisplayName").as_deref(),
		Some("Fixture")
	);
	uninstall(&mut m, dir);
	assert_eq!(values_under(&m, &classic), before);
	assert!(values_under(&m, &key_of("HKLM")).is_empty());
}

#[test]
fn an_uninstall_leaves_an_entry_a_later_classic_install_wrote() {
	let mut m = windows();
	let key = key_of("HKCU");
	let dir = Path::new(DIR);
	install(&mut m, &windows_request(dir, Scope::User));
	// The classic setup's own entry replaces the whole key (`register_uninstall` deletes it first).
	for (name, _) in values_under(&m, &key) {
		m.remove_registry_value(&key, &name);
	}
	classic_entry(&m, &key, r"C:\Games\Fixture");
	let classic = values_under(&m, &key);
	uninstall(&mut m, dir);
	assert_eq!(values_under(&m, &key), classic);
}

#[test]
fn a_sandboxed_machine_keeps_the_entry_in_its_own_registry_file() {
	let root = tempfile::tempdir().unwrap();
	let mut m = common::machine(root.path());
	let project = common::project();
	let payload = common::payload(&project);
	let dir = root.path().join("apps/Fixture");
	li_engine::install(
		&mut m,
		&project,
		&payload,
		&windows_request(&dir, Scope::User),
		&mut RunOptions::default(),
	)
	.unwrap();
	let file = m.dirs().user_data.join("liminal-installer/registry.json");
	let text = std::fs::read_to_string(&file).unwrap();
	assert!(
		text.contains(UNINSTALL.replace('\\', r"\\").as_str()),
		"{text}"
	);
	#[cfg(windows)]
	assert!(
		li_engine::real_windows::read_value(
			&li_engine::real_windows::KeyPath::parse(&key_of("HKCU")).unwrap(),
			"DisplayName"
		)
		.is_none(),
		"the system's registry is not touched"
	);
	li_engine::uninstall(&mut m, None, &dir, &mut RunOptions::default()).unwrap();
	assert!(!file.exists(), "the registry file goes when it empties");
}
