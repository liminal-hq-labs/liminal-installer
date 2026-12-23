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
//! An entry is this install's own while its `UninstallString` names a program in the folder of
//! this install's uninstaller. An install that finds another install's entry (the classic setup's,
//! or the same product in another folder) records it in the operation and takes its place; the
//! uninstall puts it back while that install's uninstaller is still on the machine, and an
//! uninstall never removes an entry that another install has since taken over.

use std::collections::BTreeMap;
use std::path::Path;

use li_model::{AppsEntry, ReplacedEntry};

use crate::error::Result;
use crate::machine::{Machine, Resolver};

/// Where Windows keeps the entries, below a hive.
pub const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";

/// Every value a Liminal setup writes in an entry, the classic setup's included. An install
/// writes its own and removes the rest, so an entry is never half one install and half another.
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

/// A resolved path as Windows writes it, with backslashes, on a Windows machine.
fn native(m: &dyn Machine, path: &Path) -> String {
	let text = path.to_string_lossy().into_owned();
	if m.os() == "windows" {
		text.replace('/', "\\")
	} else {
		text
	}
}

/// The command lines that remove the product: `UninstallString` and `QuietUninstallString`.
pub fn commands(program: &str) -> (String, String) {
	(
		format!("\"{program}\" uninstall"),
		format!("\"{program}\" --headless uninstall"),
	)
}

/// The values of an entry on this machine, in [`VALUES`] order.
pub fn values(
	m: &dyn Machine,
	res: &Resolver,
	entry: &AppsEntry,
	version: &str,
) -> Result<Vec<(&'static str, String)>> {
	let resolve = |p: &str| -> Result<String> { Ok(native(m, &res.resolve(p)?)) };
	let uninstaller = entry.uninstaller.as_deref().map(resolve).transpose()?;
	let icon = match entry.icon.as_deref() {
		Some(icon) => Some(resolve(icon)?),
		None => uninstaller.clone(),
	};
	let mut out = vec![
		("DisplayName", entry.name.clone()),
		("DisplayVersion", version.to_owned()),
		("Publisher", entry.publisher.clone()),
	];
	if let Some(icon) = icon {
		out.push(("DisplayIcon", format!("{icon},0")));
	}
	out.push(("InstallLocation", native(m, &res.install)));
	if let Some(program) = &uninstaller {
		let (plain, quiet) = commands(program);
		out.push(("UninstallString", plain));
		out.push(("QuietUninstallString", quiet));
	}
	out.push(("EstimatedSize", format!("dword:{:08x}", entry.size_kb)));
	// The kept runner can modify and repair, but Installed apps would need a command line for
	// each; the entry offers Uninstall only, as the classic setup's does.
	out.push(("NoModify", "dword:00000001".to_owned()));
	out.push(("NoRepair", "dword:00000001".to_owned()));
	for (name, value) in [
		("URLInfoAbout", &entry.homepage),
		("HelpLink", &entry.support),
	] {
		if let Some(v) = value.as_deref().filter(|v| !v.is_empty()) {
			out.push((name, v.to_owned()));
		}
	}
	Ok(out)
}

/// The values of the entry under `key` that a Liminal setup writes, as they read back.
pub fn read(m: &dyn Machine, key: &str) -> BTreeMap<String, String> {
	VALUES
		.iter()
		.filter_map(|name| Some(((*name).to_owned(), m.registry_value(key, name)?)))
		.collect()
}

/// Whether there is an entry under `key`: Installed apps lists a key with a name and a command.
pub fn exists(m: &dyn Machine, key: &str) -> bool {
	m.registry_value(key, "DisplayName").is_some()
		|| m.registry_value(key, "UninstallString").is_some()
}

/// The folder whose programs mark an entry as this install's: the uninstaller's folder, else the
/// install folder.
fn marker(m: &dyn Machine, res: &Resolver, entry: &AppsEntry) -> Option<String> {
	let program = match entry.uninstaller.as_deref() {
		Some(p) => res.resolve(p).ok()?,
		None => return Some(native(m, &res.install)),
	};
	Some(native(m, program.parent()?))
}

/// Whether the entry under `key` is this install's own.
pub fn is_ours(m: &dyn Machine, res: &Resolver, entry: &AppsEntry, key: &str) -> bool {
	let Some(marker) = marker(m, res, entry) else {
		return false;
	};
	let same = |text: &str| text.replace('/', "\\").to_lowercase();
	let marker = same(&marker);
	match entry.uninstaller {
		Some(_) => m
			.registry_value(key, "UninstallString")
			.is_some_and(|s| same(&s).contains(&format!("{marker}\\"))),
		None => m
			.registry_value(key, "InstallLocation")
			.is_some_and(|s| same(s.trim_matches('"')) == marker),
	}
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

/// Whether the install a replaced entry describes is still there to be removed.
pub fn still_installed(m: &dyn Machine, replaced: &ReplacedEntry) -> bool {
	replaced
		.values
		.get("UninstallString")
		.and_then(|c| program_of(c))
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
}
