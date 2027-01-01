// The targets a project may declare and the outputs a build can write, as data.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! One table of target ids and one of outputs. `liminst check` reads the renderers from the
//! first, `build` reads the output names (and what to say for a name it does not make) from the
//! second, and the Studio shows both, so an editor never offers what a build refuses.

use std::path::{Path, PathBuf};

use li_model::Target;
use serde::Serialize;

/// The renderers a target may use, in the order they are listed to a person.
pub const KNOWN_RENDERERS: &[&str] = &[
	"tui-retro",
	"tui",
	"win16",
	"win32-classic",
	"canvas",
	"web",
	"winui3",
];

/// An `os-arch` target id a project may declare.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct TargetKind {
	/// The `os-arch` id, such as `linux-x86_64`.
	pub id: String,
	/// The operating system family: `linux`, `windows`, `macos`, `freebsd`, `dos` or `win16`.
	pub family: String,
	/// The renderers that suit this id, the most usual first.
	pub renderers: Vec<String>,
	/// Whether a build of this id is exercised by the project's own checks. A placeholder is
	/// not: it writes what it can and says what is left to do.
	pub verified: bool,
	/// What to tell a person about an id that is not verified.
	#[serde(skip_serializing_if = "Option::is_none")]
	pub note: Option<String>,
}

fn kind(
	id: &str,
	family: &str,
	renderers: &[&str],
	verified: bool,
	note: Option<&str>,
) -> TargetKind {
	TargetKind {
		id: id.to_owned(),
		family: family.to_owned(),
		renderers: renderers.iter().map(|s| (*s).to_owned()).collect(),
		verified,
		note: note.map(str::to_owned),
	}
}

/// Every target id the project knows how to build for.
pub fn target_catalogue() -> Vec<TargetKind> {
	const NO_MACOS_CI: &str =
		"a placeholder: it writes the package inputs, and there is no macOS build or test yet";
	vec![
		kind(
			"linux-x86_64",
			"linux",
			&["canvas", "tui", "web"],
			true,
			None,
		),
		kind(
			"linux-aarch64",
			"linux",
			&["canvas", "tui", "web"],
			false,
			Some("built the same way as linux-x86_64, but not run on that hardware"),
		),
		kind(
			"windows-x86_64",
			"windows",
			&["canvas", "web", "win32-classic", "winui3"],
			true,
			None,
		),
		kind(
			"windows-x86",
			"windows",
			&["win32-classic", "canvas", "web"],
			true,
			None,
		),
		kind("win16-x86", "win16", &["win16"], true, None),
		kind("dos-x86", "dos", &["tui-retro"], true, None),
		kind(
			"macos-x86_64",
			"macos",
			&["canvas", "tui", "web"],
			false,
			Some(NO_MACOS_CI),
		),
		kind(
			"macos-aarch64",
			"macos",
			&["canvas", "tui", "web"],
			false,
			Some(NO_MACOS_CI),
		),
		kind(
			"freebsd-x86_64",
			"freebsd",
			&["tui", "web"],
			false,
			Some("writes the package manifest only; not built on FreeBSD"),
		),
	]
}

/// The operating system part of a target id (`linux` of `linux-x86_64`).
pub fn family_of(target_id: &str) -> &str {
	target_id.split('-').next().unwrap_or_default()
}

/// One tool an output needs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ToolNeed {
	pub name: String,
	/// Whether the tool is on `PATH` here.
	pub present: bool,
}

/// One output a target can write.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct OutputSpec {
	/// The name to put in a target's `outputs`.
	pub name: String,
	pub description: String,
	/// The tools a full build needs. Without one, the build writes the inputs and says so.
	pub tools: Vec<ToolNeed>,
	/// `true` when the build writes the finished file, `false` when it only writes what a
	/// vendor tool turns into one.
	pub built: bool,
}

/// How a build makes an output, whatever the target.
struct Row {
	/// The name and the names that mean the same.
	names: &'static [&'static str],
	description: &'static str,
	tool: Option<&'static str>,
	built: bool,
	/// The families it is offered for.
	families: &'static [&'static str],
}

const NATIVE: &[Row] = &[
	Row {
		names: &["lip", "payload"],
		description: "The payload and the bundled project, for a feed",
		tool: None,
		built: true,
		families: &["linux", "windows", "macos", "freebsd"],
	},
	Row {
		names: &["run", "self-extracting"],
		description: "A self-extracting installer",
		tool: None,
		built: true,
		families: &["linux", "freebsd"],
	},
	Row {
		names: &["deb"],
		description: "A Debian package",
		tool: Some("dpkg-deb"),
		built: true,
		families: &["linux"],
	},
	Row {
		names: &["rpm"],
		description: "An RPM spec and its source tarball",
		tool: Some("rpmbuild"),
		built: false,
		families: &["linux"],
	},
	Row {
		names: &["arch", "pkgbuild"],
		description: "A PKGBUILD and its source tarball",
		tool: Some("makepkg"),
		built: false,
		families: &["linux"],
	},
	Row {
		names: &["msi", "wix", "wxs"],
		description: "WiX source for an MSI",
		tool: Some("wix"),
		built: false,
		families: &["windows"],
	},
	Row {
		names: &["msix"],
		description: "An MSIX manifest",
		tool: Some("makeappx"),
		built: false,
		families: &["windows"],
	},
	Row {
		names: &["pkg", "app"],
		description: "A macOS or FreeBSD package's inputs",
		tool: Some("pkgbuild"),
		built: false,
		families: &["macos", "freebsd"],
	},
];

const RETRO: &[Row] = &[
	Row {
		names: &["files"],
		description: "SETUP.EXE, SETUP.LPK and README.TXT (Setup's own readme, not the product's) as they run (always written)",
		tool: None,
		built: true,
		families: &["dos", "win16", "windows"],
	},
	Row {
		names: &["zip"],
		description: "Those files in a zip",
		tool: None,
		built: true,
		families: &["dos", "win16", "windows"],
	},
	Row {
		names: &["floppy-1440"],
		description: "Those files on a FAT12 1.44 MB image",
		tool: None,
		built: true,
		families: &["dos", "win16", "windows"],
	},
];

const WEB: Row = Row {
	names: &["web"],
	description: "The web runner bundle: the runner, the payload and a manifest",
	tool: None,
	built: true,
	families: &["linux", "windows", "macos", "freebsd"],
};

/// The one-file setups a Windows `web` target can write (D232, owner decision 10).
const WEB_WINDOWS: &[Row] = &[
	Row {
		names: &["setup-exe"],
		description: "One setup.exe: the Win32 first stage, the web runner and the payload, with the classic fallback inside",
		tool: None,
		built: true,
		families: &["windows"],
	},
	Row {
		names: &["setup-exe-raw"],
		description: "The web runner with the payload appended, which needs WebView2 and has no first stage",
		tool: None,
		built: true,
		families: &["windows"],
	},
];

/// The one-file setup a Windows `winui3` target writes (D232, D237).
const WINUI_WINDOWS: &[Row] = &[Row {
	names: &["setup-exe"],
	description: "One setup.exe: the Win32 first stage, the WinUI 3 shell and the payload, with the classic fallback inside",
	tool: None,
	built: true,
	families: &["windows"],
}];

/// The one-file setups a `windows-x86_64` `canvas` target can write.
const CANVAS_WINDOWS: &[Row] = &[
	Row {
		names: &["setup-exe"],
		description: "One setup.exe: the Win32 first stage, the canvas runner and the payload, with the classic fallback inside",
		tool: None,
		built: true,
		families: &["windows"],
	},
	Row {
		names: &["setup-exe-raw"],
		description: "The canvas runner with the payload appended, with no first stage",
		tool: None,
		built: true,
		families: &["windows"],
	},
	Row {
		names: &["setup-exe-x64"],
		description: "One 64-bit setup.exe: the stamped canvas runner with the payload appended, with no first stage and no fallback",
		tool: None,
		built: true,
		families: &["windows"],
	},
];

/// Whether `name` is on `PATH`.
pub fn tool_present(name: &str) -> bool {
	std::env::var_os("PATH").is_some_and(|paths| {
		std::env::split_paths(&paths).any(|dir| {
			let p: PathBuf = dir.join(name);
			is_file(&p) || is_file(&p.with_extension("exe"))
		})
	})
}

fn is_file(p: &Path) -> bool {
	p.is_file()
}

fn spec(row: &Row) -> OutputSpec {
	OutputSpec {
		name: row.names[0].to_owned(),
		description: row.description.to_owned(),
		tools: row
			.tool
			.map(|t| ToolNeed {
				name: t.to_owned(),
				present: tool_present(t),
			})
			.into_iter()
			.collect(),
		built: row.built,
	}
}

/// The table a build of `target` draws from, as [`crate::build::NativeBuilder`] dispatches.
fn tables_for(target: &Target) -> Vec<&'static Row> {
	if crate::dos::flavour_for(target).is_some() {
		return RETRO.iter().collect();
	}
	match target.renderer.as_str() {
		"web" => std::iter::once(&WEB)
			.chain(
				WEB_WINDOWS
					.iter()
					.filter(|_| family_of(&target.id) == "windows"),
			)
			.chain(NATIVE.iter())
			.collect(),
		"winui3" => WINUI_WINDOWS.iter().chain(NATIVE.iter()).collect(),
		_ if crate::canvas::is_windows_canvas(target) => {
			CANVAS_WINDOWS.iter().chain(NATIVE.iter()).collect()
		}
		_ => NATIVE.iter().collect(),
	}
}

/// Whether a build of `target` writes `name`, under that name or an alias.
pub fn makes_output(target: &Target, name: &str) -> bool {
	tables_for(target).iter().any(|r| r.names.contains(&name))
}

/// Whether a build of any target writes `name`. A name that is no one's is skipped with
/// "is not available yet".
pub fn is_native_output(name: &str) -> bool {
	NATIVE.iter().any(|r| r.names.contains(&name))
}

/// The outputs worth offering for `target`: what its renderer builds, for its operating system.
pub fn outputs_for(target: &Target) -> Vec<OutputSpec> {
	let family = family_of(&target.id);
	let retro = matches!(
		target.renderer.as_str(),
		"tui-retro" | "win32-classic" | "win16"
	);
	tables_for(target)
		.into_iter()
		.filter(|r| retro || r.families.contains(&family))
		.map(spec)
		.collect()
}

#[cfg(test)]
mod tests {
	use super::*;

	fn target(id: &str, renderer: &str) -> Target {
		Target {
			id: id.into(),
			renderer: renderer.into(),
			theme: None,
			outputs: vec![],
			win32: None,
			window: None,
			fallback: None,
		}
	}

	#[test]
	fn every_renderer_in_the_catalogue_is_known() {
		for k in target_catalogue() {
			for r in &k.renderers {
				assert!(KNOWN_RENDERERS.contains(&r.as_str()), "{} lists {r}", k.id);
			}
		}
	}

	#[test]
	fn the_default_outputs_of_every_id_are_offered_for_it() {
		for k in target_catalogue() {
			for renderer in &k.renderers {
				let t = target(&k.id, renderer);
				if crate::dos::flavour_for(&t).is_some() {
					// A retro target names its own outputs; it has no platform defaults.
					continue;
				}
				let offered: Vec<String> = outputs_for(&t).into_iter().map(|o| o.name).collect();
				for d in crate::build::default_outputs(&k.id) {
					let canonical = NATIVE
						.iter()
						.find(|r| r.names.contains(&d.as_str()))
						.map(|r| r.names[0].to_owned());
					// A default may be a placeholder name the build skips (`setup-exe`).
					if let Some(c) = canonical {
						assert!(offered.contains(&c), "{}: {c} is not offered", k.id);
					}
				}
			}
		}
	}

	#[test]
	fn the_catalogue_agrees_with_the_build_on_every_name() {
		for row in NATIVE {
			for name in row.names {
				assert!(is_native_output(name));
				assert!(makes_output(&target("linux-x86_64", "canvas"), name));
			}
		}
		assert!(!is_native_output("setup-exe"));
		for name in ["setup-exe", "setup-exe-raw"] {
			assert!(makes_output(&target("windows-x86_64", "canvas"), name));
			for id in ["linux-x86_64", "windows-x86"] {
				assert!(!makes_output(&target(id, "canvas"), name), "{id}");
			}
		}
		assert!(makes_output(&target("dos-x86", "tui-retro"), "floppy-1440"));
		assert!(!makes_output(&target("dos-x86", "tui-retro"), "deb"));
		assert!(makes_output(&target("linux-x86_64", "web"), "web"));
	}

	#[test]
	fn a_placeholder_says_so() {
		let macos = target_catalogue()
			.into_iter()
			.find(|k| k.id == "macos-aarch64")
			.unwrap();
		assert!(!macos.verified && macos.note.is_some());
	}
}
