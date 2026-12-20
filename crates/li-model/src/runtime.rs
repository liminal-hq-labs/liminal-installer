// The per-target runtime settings in `installer.toml`: the Windows look and the window.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! `[target.win32]` (read by the `win32-classic` renderer) and `[target.window]` (read by the
//! `web` and `winui3` renderers). The defaults here are the ones `docs/runtime-options.md` lists,
//! and a target without either table gets `Win32Options::default()` or none at all, so a project
//! written before these tables existed builds exactly as it did.

use serde::{Deserialize, Serialize};

/// How the Win32 setup program looks.
///
/// `Classic` is the Windows 95 look on every Windows. `Modern` turns on themed controls, the
/// system font, per-monitor DPI and the title bar and corner settings wherever the running
/// Windows has them. `Auto` is `Modern` from Windows 10 (`MODERN_FROM` in the runtime) and
/// `Classic` below it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum Look {
	Auto,
	#[default]
	Classic,
	Modern,
}

impl Look {
	pub const ALL: [Look; 3] = [Look::Auto, Look::Classic, Look::Modern];

	/// The word written in `installer.toml`.
	pub fn name(self) -> &'static str {
		match self {
			Look::Auto => "auto",
			Look::Classic => "classic",
			Look::Modern => "modern",
		}
	}
}

/// Where an accent colour comes from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum Accent {
	/// The person's Windows accent colour.
	#[default]
	System,
	/// The theme's own colour.
	Theme,
}

impl Accent {
	pub const ALL: [Accent; 2] = [Accent::System, Accent::Theme];

	pub fn name(self) -> &'static str {
		match self {
			Accent::System => "system",
			Accent::Theme => "theme",
		}
	}
}

/// `[target.win32]`: the `win32-classic` renderer's look.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct Win32Options {
	/// `auto`, `classic` or `modern`. Missing means `classic`.
	#[serde(default)]
	pub look: Look,
	/// The banner colour when the theme has no side picture. Missing means `system`.
	#[serde(default)]
	pub accent: Accent,
}

/// The title bar of a web or WinUI 3 window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum Titlebar {
	/// Windows' own.
	#[default]
	Native,
	/// The shared chrome, as the real window's title bar.
	Custom,
}

impl Titlebar {
	pub const ALL: [Titlebar; 2] = [Titlebar::Native, Titlebar::Custom];

	pub fn name(self) -> &'static str {
		match self {
			Titlebar::Native => "native",
			Titlebar::Custom => "custom",
		}
	}
}

/// The material behind a web or WinUI 3 window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum Backdrop {
	/// Mica, falling back to none where Windows has no effect to give.
	#[default]
	Mica,
	Acrylic,
	None,
}

impl Backdrop {
	pub const ALL: [Backdrop; 3] = [Backdrop::Mica, Backdrop::Acrylic, Backdrop::None];

	pub fn name(self) -> &'static str {
		match self {
			Backdrop::Mica => "mica",
			Backdrop::Acrylic => "acrylic",
			Backdrop::None => "none",
		}
	}
}

/// What the installer's own window does when Microsoft Edge WebView2 is missing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum Webview2Policy {
	/// Run the target named by `fallback`.
	Fallback,
	/// Run Microsoft's download bootstrapper first, then the window.
	Bootstrap,
	/// Show a plain message and stop.
	Require,
}

impl Webview2Policy {
	pub const ALL: [Webview2Policy; 3] = [
		Webview2Policy::Fallback,
		Webview2Policy::Bootstrap,
		Webview2Policy::Require,
	];

	pub fn name(self) -> &'static str {
		match self {
			Webview2Policy::Fallback => "fallback",
			Webview2Policy::Bootstrap => "bootstrap",
			Webview2Policy::Require => "require",
		}
	}
}

fn solid() -> bool {
	true
}

/// `[target.window]`: the window of the `web` and `winui3` renderers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(deny_unknown_fields)]
pub struct WindowOptions {
	#[serde(default)]
	pub titlebar: Titlebar,
	#[serde(default)]
	pub backdrop: Backdrop,
	/// Draw a flat colour while the window is not the active one. Windows 11 flattens the effect
	/// itself, so this keeps every Windows alike.
	#[serde(default = "solid")]
	pub solid_when_unfocused: bool,
	#[serde(default)]
	pub accent: Accent,
	/// Web only. Missing means `fallback` when the target names a fallback, else `bootstrap`
	/// (see [`WindowOptions::webview2_for`]).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	#[cfg_attr(feature = "ts", ts(optional))]
	pub webview2: Option<Webview2Policy>,
}

impl Default for WindowOptions {
	fn default() -> Self {
		WindowOptions {
			titlebar: Titlebar::default(),
			backdrop: Backdrop::default(),
			solid_when_unfocused: true,
			accent: Accent::default(),
			webview2: None,
		}
	}
}

impl WindowOptions {
	/// The policy in force: the written one, else `fallback` for a target that names a fallback
	/// and `bootstrap` for one that does not.
	pub fn webview2_for(&self, has_fallback: bool) -> Webview2Policy {
		self.webview2.unwrap_or(if has_fallback {
			Webview2Policy::Fallback
		} else {
			Webview2Policy::Bootstrap
		})
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::project::InstallerFile;

	const BASE: &str = "[product]\nid = \"a.b\"\nname = \"Thing\"\npublisher = \"Pub\"\nversion = \"1.0\"\n\n[[target]]\nid = \"windows-x86\"\nrenderer = \"win32-classic\"\n";

	fn parse(extra: &str) -> InstallerFile {
		toml::from_str(&format!("{BASE}{extra}")).expect("parses")
	}

	#[test]
	fn absent_tables_stay_absent() {
		let file = parse("");
		let target = &file.targets[0];
		assert!(target.win32.is_none() && target.window.is_none() && target.fallback.is_none());
		let out = toml::to_string(&file).expect("writes");
		for key in ["target.win32", "target.window", "fallback"] {
			assert!(!out.contains(key), "unexpected `{key}` in:\n{out}");
		}
	}

	#[test]
	fn the_defaults_are_the_documented_ones() {
		assert_eq!(Win32Options::default().look, Look::Classic);
		assert_eq!(Win32Options::default().accent, Accent::System);
		let window = WindowOptions::default();
		assert_eq!(window.titlebar, Titlebar::Native);
		assert_eq!(window.backdrop, Backdrop::Mica);
		assert!(window.solid_when_unfocused);
		assert_eq!(window.accent, Accent::System);
		assert_eq!(window.webview2, None);
		assert_eq!(window.webview2_for(true), Webview2Policy::Fallback);
		assert_eq!(window.webview2_for(false), Webview2Policy::Bootstrap);
	}

	#[test]
	fn a_table_with_only_some_keys_fills_the_rest_from_the_defaults() {
		let file = parse("\n[target.win32]\nlook = \"auto\"\n");
		let win32 = file.targets[0].win32.unwrap();
		assert_eq!(
			win32,
			Win32Options {
				look: Look::Auto,
				accent: Accent::System
			}
		);
		let file = parse("\n[target.window]\nbackdrop = \"none\"\n");
		let window = file.targets[0].window.unwrap();
		assert_eq!(window.backdrop, Backdrop::None);
		assert!(window.solid_when_unfocused);
	}

	#[test]
	fn every_key_round_trips() {
		let text = "\nfallback = \"windows-x86:win32-classic\"\n\n[target.win32]\nlook = \"modern\"\naccent = \"theme\"\n\n[target.window]\ntitlebar = \"custom\"\nbackdrop = \"acrylic\"\nsolid_when_unfocused = false\naccent = \"theme\"\nwebview2 = \"require\"\n";
		let first = parse(text);
		let again: InstallerFile = toml::from_str(&toml::to_string(&first).unwrap()).unwrap();
		assert_eq!(again, first);
		let target = &first.targets[0];
		assert_eq!(
			target.fallback.as_deref(),
			Some("windows-x86:win32-classic")
		);
		assert_eq!(
			target.window.unwrap().webview2,
			Some(Webview2Policy::Require)
		);
	}

	#[test]
	fn an_unknown_value_is_a_parse_error() {
		assert!(
			toml::from_str::<InstallerFile>(&format!("{BASE}\n[target.win32]\nlook = \"glass\"\n"))
				.is_err()
		);
		assert!(
			toml::from_str::<InstallerFile>(&format!("{BASE}\n[target.window]\nmica = true\n"))
				.is_err()
		);
	}

	#[test]
	fn names_match_the_serde_words() {
		for look in Look::ALL {
			assert_eq!(
				serde_json::to_string(&look).unwrap(),
				format!("\"{}\"", look.name())
			);
		}
		for item in Backdrop::ALL {
			assert_eq!(
				serde_json::to_string(&item).unwrap(),
				format!("\"{}\"", item.name())
			);
		}
		for item in Webview2Policy::ALL {
			assert_eq!(
				serde_json::to_string(&item).unwrap(),
				format!("\"{}\"", item.name())
			);
		}
		for item in Titlebar::ALL {
			assert_eq!(
				serde_json::to_string(&item).unwrap(),
				format!("\"{}\"", item.name())
			);
		}
		for item in Accent::ALL {
			assert_eq!(
				serde_json::to_string(&item).unwrap(),
				format!("\"{}\"", item.name())
			);
		}
	}
}
