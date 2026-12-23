// The Windows Installed apps entry that an `os.register` operation writes.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! An engine-driven Windows install (the web, WinUI 3 and canvas runners) adds the product to
//! Installed apps (Add or Remove Programs) under the same key the classic Win32 setup uses,
//! `<hive>\Software\Microsoft\Windows\CurrentVersion\Uninstall\<product id>`, so one product has
//! one entry whichever setup installed it last. The entry names the runner kept in the install
//! as its uninstaller.
//!
//! The operation carries the values as `Name=value` text, so the receipt reads like the registry
//! and the wire type stays small. A value with a `{placeholder}` is a path, resolved when it is
//! written.
//!
//! An entry is this install's own while its `UninstallString` names a program in the folder of
//! this install's uninstaller. An install that finds another install's entry (the classic setup's,
//! or the same product in another folder) records it in the operation and takes its place; the
//! uninstall puts it back while that install's uninstaller is still on the machine, and an
//! uninstall never removes an entry that another install has since taken over.

use std::path::Path;

use crate::machine::{Machine, Resolver};

/// Where Windows keeps the entries, below a hive.
pub const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";

/// Every value a Liminal setup writes in an entry, the classic setup's included, in the order an
/// entry lists them. An install writes its own and removes the rest, so an entry is never half one
/// install and half another.
pub const VALUES: [&str; 14] = [
	"DisplayName",
	"DisplayVersion",
	"Publisher",
	"DisplayIcon",
	"InstallLocation",
	"UninstallString",
	"QuietUninstallString",
	"EstimatedSize",
	"NoModify",
	"NoRepair",
	"URLInfoAbout",
	"HelpLink",
	"InstallDate",
	"Readme",
];

/// The hive and view of an install's entry: the current user's for a per-user install, the
/// machine's for a per-machine one, in the 32-bit view for a 32-bit target.
pub fn hive_for(target: &str, machine_wide: bool) -> &'static str {
	match (machine_wide, target.ends_with("-x86")) {
		(false, _) => "HKCU",
		(true, false) => "HKLM",
		(true, true) => "HKLM32",
	}
}

/// The entry's key, hive first.
pub fn key(hive: &str, product: &str) -> String {
	format!(r"{hive}\{UNINSTALL}\{product}")
}

/// The other view of the same hive, where a setup of the other bitness writes the product's
/// entry: a 32-bit classic setup run as an administrator writes `HKLM32`. The current user's
/// `Software` is one key in both views.
pub fn other_view(hive: &str) -> Option<&'static str> {
	match hive {
		"HKLM" => Some("HKLM32"),
		"HKLM32" => Some("HKLM"),
		_ => None,
	}
}

/// The command lines that remove the product: `UninstallString` and `QuietUninstallString`.
pub fn commands(program: &str) -> (String, String) {
	(
		format!("\"{program}\" uninstall"),
		format!("\"{program}\" --headless uninstall"),
	)
}

/// One `Name=value` item.
pub fn split(item: &str) -> (&str, &str) {
	item.split_once('=').unwrap_or((item, ""))
}

/// The value named `name` in a list of `Name=value` items.
pub fn get<'a>(values: &'a [String], name: &str) -> Option<&'a str> {
	values
		.iter()
		.map(|v| split(v))
		.find_map(|(n, v)| (n == name).then_some(v))
}

/// Sets `name` in a list of `Name=value` items (`None` removes it) and keeps the list in
/// [`VALUES`] order.
pub fn set(values: &mut Vec<String>, name: &str, value: Option<&str>) {
	values.retain(|v| split(v).0 != name);
	if let Some(value) = value {
		values.push(format!("{name}={value}"));
	}
	let rank = |v: &String| VALUES.iter().position(|n| *n == split(v).0);
	values.sort_by_key(rank);
}

/// The program an `UninstallString` starts: the quoted path, or the text up to `.exe`.
pub fn program_of(command: &str) -> Option<&str> {
	let command = command.trim();
	if let Some(rest) = command.strip_prefix('"') {
		return rest.split_once('"').map(|(p, _)| p);
	}
	let lower = command.to_ascii_lowercase();
	let end = lower.find(".exe").map_or(command.len(), |i| i + 4);
	Some(&command[..end]).filter(|p| !p.is_empty())
}

/// The program an entry names to uninstall, in the form it was planned in.
pub fn uninstaller(values: &[String]) -> Option<&str> {
	program_of(get(values, "UninstallString")?)
}

/// The values as this machine gets them: a value with a placeholder is a path, resolved, and written
/// with backslashes on Windows.
pub fn resolve(m: &dyn Machine, res: &Resolver, values: &[String]) -> Vec<(String, String)> {
	values
		.iter()
		.map(|item| {
			let (name, value) = split(item);
			let value = match value.contains('{').then(|| res.resolve(value)) {
				Some(Ok(path)) if m.os() == "windows" => path.to_string_lossy().replace('/', "\\"),
				Some(Ok(path)) => path.to_string_lossy().into_owned(),
				_ => value.to_owned(),
			};
			(name.to_owned(), value)
		})
		.collect()
}

/// What an entry of another install looks like as it reads back, as `Name=value` items.
pub fn read(m: &dyn Machine, key: &str) -> Vec<String> {
	VALUES
		.iter()
		.filter_map(|name| Some(format!("{name}={}", m.registry_value(key, name)?)))
		.collect()
}

/// Whether there is an entry under `key`: Installed apps lists a key with a name and a command.
pub fn exists(m: &dyn Machine, key: &str) -> bool {
	m.registry_value(key, "DisplayName").is_some()
		|| m.registry_value(key, "UninstallString").is_some()
}

fn same(text: &str) -> String {
	text.trim_matches('"').replace('/', "\\").to_lowercase()
}

/// Whether the entry under `key` is the one `resolved` describes: its `UninstallString` names a
/// program in the folder of this install's uninstaller, or, with no uninstaller, it is for the same
/// install folder.
pub fn is_ours(m: &dyn Machine, resolved: &[(String, String)], key: &str) -> bool {
	let mine = |name: &str| {
		resolved
			.iter()
			.find(|(n, _)| n == name)
			.map(|(_, v)| v.as_str())
	};
	if let Some(program) = mine("UninstallString").and_then(program_of) {
		let folder = same(program);
		let folder = folder.rsplit_once('\\').map_or(folder.as_str(), |(f, _)| f);
		return m
			.registry_value(key, "UninstallString")
			.and_then(|c| program_of(&c).map(same))
			.is_some_and(|p| p.starts_with(&format!("{folder}\\")));
	}
	match (
		mine("InstallLocation"),
		m.registry_value(key, "InstallLocation"),
	) {
		(Some(a), Some(b)) => same(a) == same(&b),
		_ => false,
	}
}

/// Whether the install a replaced entry describes is still there to be removed.
pub fn still_installed(m: &dyn Machine, values: &[String]) -> bool {
	get(values, "UninstallString")
		.and_then(program_of)
		.is_some_and(|p| m.kind(Path::new(p)).is_some())
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_program_is_the_quoted_path_or_the_text_up_to_exe() {
		assert_eq!(
			program_of(r#""C:\Fizz\UNINST.EXE" /U "C:\Fizz""#),
			Some(r"C:\Fizz\UNINST.EXE")
		);
		assert_eq!(
			program_of(r"C:\Fizz\UNINST.EXE /U C:\Fizz"),
			Some(r"C:\Fizz\UNINST.EXE")
		);
		assert_eq!(program_of(""), None);
	}

	#[test]
	fn a_machine_wide_entry_of_a_32_bit_target_is_in_the_32_bit_view() {
		assert_eq!(hive_for("windows-x86_64", false), "HKCU");
		assert_eq!(hive_for("windows-x86_64", true), "HKLM");
		assert_eq!(hive_for("windows-arm64", true), "HKLM");
		assert_eq!(hive_for("windows-x86", true), "HKLM32");
		assert_eq!(hive_for("windows-x86", false), "HKCU");
		assert_eq!(other_view("HKLM"), Some("HKLM32"));
		assert_eq!(other_view("HKCU"), None);
	}

	#[test]
	fn values_are_set_in_the_order_an_entry_lists_them() {
		let mut values = vec!["NoModify=dword:00000001".to_owned()];
		set(&mut values, "DisplayName", Some("Fizz"));
		set(
			&mut values,
			"UninstallString",
			Some(r#""C:\F\x.exe" uninstall"#),
		);
		set(&mut values, "NoModify", None);
		assert_eq!(
			values,
			[
				"DisplayName=Fizz",
				r#"UninstallString="C:\F\x.exe" uninstall"#
			]
		);
		assert_eq!(get(&values, "DisplayName"), Some("Fizz"));
		assert_eq!(uninstaller(&values), Some(r"C:\F\x.exe"));
	}
}
