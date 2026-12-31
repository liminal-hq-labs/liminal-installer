// Types for `installer.toml` and `components.toml`.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use serde::{Deserialize, Serialize};

/// `installer.toml`: identity, defaults, targets and signing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InstallerFile {
	pub product: Product,
	#[serde(default)]
	pub defaults: Defaults,
	#[serde(default, rename = "target")]
	pub targets: Vec<Target>,
	#[serde(default)]
	pub signing: Signing,
	/// A Tauri project to import from (see `docs/tauri-apps.md`).
	#[serde(default)]
	pub tauri: Option<crate::tauri::TauriSection>,
	/// Who applies updates; absent means the installer does, from the feed in the receipt.
	#[serde(default)]
	pub updates: Option<crate::tauri::Updates>,
	/// What the project may do beyond copying files and registering them. `run` lets
	/// `[[uninstall.pre]]` start a program; nothing else is named yet.
	#[serde(default)]
	pub capabilities: Vec<String>,
	/// The `[uninstall]` section: what the installer does before it removes or replaces files.
	#[serde(default)]
	pub uninstall: UninstallSection,
}

/// The capabilities a project may declare in `installer.toml`.
pub const CAPABILITIES: &[&str] = &["run"];

/// `[uninstall]`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UninstallSection {
	/// `[[uninstall.pre]]`: programs to run, in order, before an uninstall removes files and
	/// before an update or repair replaces them.
	#[serde(default)]
	pub pre: Vec<PreCommand>,
	/// `[[uninstall.data]]`: folders the product writes for a person, which an uninstall removes
	/// only when that person asks.
	#[serde(default, skip_serializing_if = "Vec::is_empty")]
	pub data: Vec<DataFolder>,
}

/// One `[[uninstall.data]]` entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DataFolder {
	/// What the folder holds, in words for the person: "Settings", "Saved games".
	pub name: String,
	/// `{config}`, `{local}` or `{state}`, followed by plain folder names.
	pub path: String,
}

/// One `[[uninstall.pre]]` entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PreCommand {
	/// The program, `{install}/NAME.EXE` or a path with another placeholder.
	pub run: String,
	/// Its command line after the program name.
	#[serde(default)]
	pub args: String,
	/// How long to wait for it to exit, in milliseconds; `0` starts it and does not wait.
	#[serde(default)]
	pub wait_ms: u32,
	/// Carry on when it cannot be started, exits non-zero or outlasts `wait_ms`.
	#[serde(default)]
	pub ignore_failure: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Product {
	pub id: String,
	pub name: String,
	pub publisher: String,
	pub version: VersionSource,
	/// The licence file the licence page shows, beside `installer.toml`.
	#[serde(default)]
	pub licence: Option<String>,
	/// The setup program's icon: an `.ico` beside `installer.toml`.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub icon: Option<String>,
	/// The uninstaller's icon: an `.ico` beside `installer.toml`.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub uninstall_icon: Option<String>,
	/// One line saying what the product is. Package metadata reads it; the name stands in when
	/// it is missing.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub description: Option<String>,
	/// An `http` or `https` address for the product's home page.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub homepage: Option<String>,
	/// An `http` or `https` address for help.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub support: Option<String>,
	/// The copyright line, such as `© 2026 Liminal HQ`.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub copyright: Option<String>,
	/// An SPDX licence expression such as `Apache-2.0 OR MIT`, for package metadata. It is not
	/// the licence file; `licence` is.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub licence_id: Option<String>,
	/// An installed path such as `{install}/README.TXT`.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub readme: Option<String>,
}

impl Product {
	/// The line that says what the product is: `description` when set and not blank, else the
	/// name.
	pub fn description_or_name(&self) -> &str {
		self.description
			.as_deref()
			.map(str::trim)
			.filter(|d| !d.is_empty())
			.unwrap_or(&self.name)
	}

	/// The copyright line: `copyright` when set and not blank, else `© {publisher}` with no
	/// year, so a build stays reproducible.
	pub fn copyright_or_default(&self) -> String {
		match self.copyright.as_deref().map(str::trim) {
			Some(c) if !c.is_empty() => c.to_owned(),
			_ => format!("\u{a9} {}", self.publisher),
		}
	}
}

/// A literal version, or the place to read it from at build time (`{ from = "git-tag" }`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum VersionSource {
	Literal(String),
	From { from: String },
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Defaults {
	#[serde(default)]
	pub scope: Scope,
	#[serde(default)]
	pub theme: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
	#[default]
	User,
	Machine,
	Ask,
}

/// A build target such as `linux-x86_64` drawn by one renderer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Target {
	pub id: String,
	pub renderer: String,
	#[serde(default)]
	pub theme: Option<String>,
	#[serde(default)]
	pub outputs: Vec<String>,
	/// `[target.win32]`: the Win32 setup program's look. Absent means the classic look.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub win32: Option<crate::runtime::Win32Options>,
	/// `[target.window]`: the window of a `web` or `winui3` target. Absent means the defaults.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub window: Option<crate::runtime::WindowOptions>,
	/// Another target of the same project, as `os-arch:renderer`, that runs where this one
	/// cannot. Its reach goes lower.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub fallback: Option<String>,
}

impl Target {
	/// A target with no runtime settings.
	pub fn new(id: impl Into<String>, renderer: impl Into<String>) -> Self {
		Target {
			id: id.into(),
			renderer: renderer.into(),
			theme: None,
			outputs: Vec::new(),
			win32: None,
			window: None,
			fallback: None,
		}
	}

	/// The `os-arch:renderer` form used in receipts.
	pub fn full_id(&self) -> String {
		format!("{}:{}", self.id, self.renderer)
	}
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Signing {
	#[serde(default)]
	pub feed_key: Option<String>,
}

/// `components.toml`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ComponentsFile {
	#[serde(default, rename = "component")]
	pub components: Vec<Component>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Component {
	pub id: String,
	pub name: String,
	#[serde(default)]
	pub required: bool,
	/// Whether the component starts ticked on the components page, and is installed by a
	/// silent install that names no components. `false` makes an optional component that
	/// the person ticks to get; a required component cannot start unticked.
	#[serde(default = "ticked")]
	pub default: bool,
	/// Targets this component applies to; empty means all.
	#[serde(default)]
	pub targets: Vec<String>,
	#[serde(default)]
	pub files: Vec<FileRule>,
	#[serde(default)]
	pub shortcut: Vec<ShortcutRule>,
	#[serde(default)]
	pub file_types: Vec<FileTypeRule>,
	#[serde(default)]
	pub url_schemes: Vec<String>,
	#[serde(default)]
	pub path: Vec<String>,
	/// `tauri` for a component the import generated; the next import replaces it.
	#[serde(default)]
	pub origin: Option<String>,
}

fn ticked() -> bool {
	true
}

impl Component {
	/// Whether the install includes the component when the person chooses nothing: required
	/// components, and optional ones that start ticked.
	pub fn on_by_default(&self) -> bool {
		self.required || self.default
	}

	pub fn applies_to(&self, target_id: &str) -> bool {
		self.targets.is_empty() || self.targets.iter().any(|t| t == target_id)
	}
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileRule {
	pub from: String,
	pub to: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShortcutRule {
	pub name: String,
	pub target: String,
	#[serde(rename = "in")]
	pub place: String,
	/// The shortcut's command line after the target, such as `/quit`.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub args: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileTypeRule {
	pub extension: String,
	pub name: String,
	#[serde(default)]
	pub open_with: Option<String>,
}

#[cfg(test)]
mod tests {
	use super::*;

	const MINIMAL: &str =
		"[product]\nid = \"a.b\"\nname = \"Thing\"\npublisher = \"Pub\"\nversion = \"1.0\"\n";

	fn parse(text: &str) -> InstallerFile {
		toml::from_str(text).expect("parses")
	}

	#[test]
	fn a_product_without_the_new_fields_parses_with_none() {
		let p = parse(MINIMAL).product;
		assert!(p.icon.is_none() && p.uninstall_icon.is_none());
		assert!(p.description.is_none() && p.homepage.is_none() && p.support.is_none());
		assert!(p.copyright.is_none() && p.licence_id.is_none() && p.readme.is_none());
		assert_eq!(p.description_or_name(), "Thing");
		assert_eq!(p.copyright_or_default(), "\u{a9} Pub");
	}

	#[test]
	fn a_product_without_the_new_fields_writes_no_new_keys() {
		let out = toml::to_string(&parse(MINIMAL)).expect("writes");
		for key in [
			"icon",
			"uninstall_icon",
			"description",
			"homepage",
			"support",
			"copyright",
			"licence_id",
			"readme",
		] {
			assert!(!out.contains(key), "unexpected `{key}` in:\n{out}");
		}
	}

	#[test]
	fn each_new_field_parses_and_round_trips() {
		let text = format!(
			"{MINIMAL}icon = \"art/app.ico\"\nuninstall_icon = \"art/remove.ico\"\ndescription = \"Does a thing\"\nhomepage = \"https://example.org\"\nsupport = \"https://example.org/help\"\ncopyright = \"\u{a9} 2026 Pub\"\nlicence_id = \"MIT\"\nreadme = \"{{install}}/README.TXT\"\n"
		);
		let first = parse(&text);
		let p = &first.product;
		assert_eq!(p.icon.as_deref(), Some("art/app.ico"));
		assert_eq!(p.uninstall_icon.as_deref(), Some("art/remove.ico"));
		assert_eq!(p.description_or_name(), "Does a thing");
		assert_eq!(p.homepage.as_deref(), Some("https://example.org"));
		assert_eq!(p.support.as_deref(), Some("https://example.org/help"));
		assert_eq!(p.copyright_or_default(), "\u{a9} 2026 Pub");
		assert_eq!(p.licence_id.as_deref(), Some("MIT"));
		assert_eq!(p.readme.as_deref(), Some("{install}/README.TXT"));
		let again = parse(&toml::to_string(&first).expect("writes"));
		assert_eq!(again, first);
	}

	#[test]
	fn a_blank_description_and_copyright_fall_back() {
		let mut p = parse(MINIMAL).product;
		p.description = Some("  ".into());
		p.copyright = Some(String::new());
		assert_eq!(p.description_or_name(), "Thing");
		assert_eq!(p.copyright_or_default(), "\u{a9} Pub");
	}
}
