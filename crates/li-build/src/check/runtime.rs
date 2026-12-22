// Runtime checks: fallbacks, window and look settings, and the Lintel colour files.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::collections::BTreeSet;

use li_engine::{DirPayload, Payload, expand_sources};
use li_model::{Backdrop, Target, Titlebar, Webview2Policy, WindowOptions};

use crate::canvas_theme::{CANVAS_THEME_FILES, problems};
use crate::catalogue::family_of;
use crate::diag::{Diagnostic, DiagnosticAt};
use crate::project::Project;
use crate::runtime::{RUNTIME_OUTWEIGHS_BYTES, reach_rank};

const FILE: &str = "installer/installer.toml";

fn finding(d: Diagnostic, t: &Target) -> Diagnostic {
	d.in_file(FILE).at(DiagnosticAt::target(t.id.clone()))
}

fn find<'a>(project: &'a Project, full_id: &str) -> Option<&'a Target> {
	project
		.installer
		.targets
		.iter()
		.find(|t| t.full_id() == full_id)
}

/// Whether following `fallback` from `start` comes back to it.
fn loops_back(project: &Project, start: &Target) -> bool {
	let mut seen = BTreeSet::new();
	let mut at = start;
	while let Some(next) = at.fallback.as_deref().and_then(|f| find(project, f)) {
		if next.full_id() == start.full_id() {
			return true;
		}
		if !seen.insert(next.full_id()) {
			return false;
		}
		at = next;
	}
	false
}

/// What the files of the components that apply to `target` weigh, from the source tree.
fn payload_bytes(project: &Project, target: &Target) -> u64 {
	let Ok(payload) = DirPayload::new(&project.dir) else {
		return 0;
	};
	let mut total = 0;
	for component in project
		.components
		.components
		.iter()
		.filter(|c| c.applies_to(&target.id))
	{
		for rule in &component.files {
			let from = rule.from.replace("{target}", &target.id);
			for (source, _) in expand_sources(&payload, &from) {
				total += payload.size(&source).unwrap_or(0);
			}
		}
	}
	total
}

/// The runtime-option checks for `targets` (all of the project's, or the ones asked for).
pub fn check_runtime(project: &Project, targets: &[&Target], d: &mut Vec<Diagnostic>) {
	for t in targets {
		check_fallback(project, t, d);
		check_unused(project, t, d);
		check_weight(project, t, d);
	}
	check_canvas_themes(project, targets, d);
}

fn check_fallback(project: &Project, t: &Target, d: &mut Vec<Diagnostic>) {
	let Some(name) = t.fallback.as_deref() else {
		return;
	};
	let Some(other) = find(project, name) else {
		d.push(finding(
			Diagnostic::error(
				"fallback-missing",
				format!(
					"target `{}` names fallback `{name}`, which the project does not declare (write it as `os-arch:renderer`)",
					t.id
				),
			),
			t,
		));
		return;
	};
	if other.full_id() == t.full_id() || loops_back(project, t) {
		d.push(finding(
			Diagnostic::error(
				"fallback-cycle",
				format!(
					"target `{}` falls back to `{name}`, which leads back to it",
					t.full_id()
				),
			),
			t,
		));
		return;
	}
	if family_of(&other.id) != family_of(&t.id) {
		d.push(finding(
			Diagnostic::error(
				"fallback-family",
				format!(
					"target `{}` falls back to `{name}`, which is another operating system family",
					t.full_id()
				),
			),
			t,
		));
		return;
	}
	if let (Some(own), Some(lower)) = (reach_rank(t), reach_rank(other))
		&& lower >= own
	{
		d.push(finding(
			Diagnostic::error(
				"fallback-not-lower",
				format!(
					"target `{}` falls back to `{name}`, which does not reach any lower than it does",
					t.full_id()
				),
			),
			t,
		));
	}
	// The Lintel window exists for Windows; elsewhere a `canvas` target has no window yet.
	if other.renderer == "canvas" && family_of(&other.id) != "windows" {
		d.push(finding(
			Diagnostic::error(
				"fallback-placeholder",
				format!(
					"target `{}` falls back to `{name}`, whose window is not built yet",
					t.full_id()
				),
			),
			t,
		));
	}
}

/// The keys `installer.toml` writes in the target's `[target.window]`, so a warning can tell a
/// choice from a default. Empty when the file cannot be read.
fn written_window_keys(project: &Project, t: &Target) -> BTreeSet<String> {
	let read = || {
		if project.dir.as_os_str().is_empty() {
			return None;
		}
		let text = std::fs::read_to_string(project.dir.join("installer.toml")).ok()?;
		let file: toml::Table = toml::from_str(&text).ok()?;
		let found = file.get("target")?.as_array()?.iter().find(|entry| {
			let word = |key| entry.get(key).and_then(toml::Value::as_str);
			word("id") == Some(t.id.as_str()) && word("renderer") == Some(t.renderer.as_str())
		})?;
		Some(found.get("window")?.as_table()?.keys().cloned().collect())
	};
	read().unwrap_or_default()
}

fn unused(t: &Target, message: String, d: &mut Vec<Diagnostic>) {
	d.push(finding(
		Diagnostic::warning("window-field-unused", message),
		t,
	));
}

/// The `[target.window]` keys the Lintel window does not read: it reads `accent` only, draws its
/// own title bar and has no backdrop.
fn check_canvas_window(
	project: &Project,
	t: &Target,
	window: &WindowOptions,
	d: &mut Vec<Diagnostic>,
) {
	let written = written_window_keys(project, t);
	let defaults = WindowOptions::default();
	let id = t.full_id();
	let not_read = |key: &str| {
		format!("target `{id}` sets `window.{key}`, which the `canvas` renderer does not read")
	};
	if window.webview2.is_some() {
		unused(t, not_read("webview2"), d);
	}
	if window.solid_when_unfocused != defaults.solid_when_unfocused {
		unused(t, not_read("solid_when_unfocused"), d);
	}
	if window.titlebar == Titlebar::Native && written.contains("titlebar") {
		unused(
			t,
			format!(
				"target `{id}` sets `window.titlebar = \"native\"`, but the `canvas` renderer draws its own title bar until Lintel can open a framed window"
			),
			d,
		);
	}
	let asked = window.backdrop != defaults.backdrop || written.contains("backdrop");
	if window.backdrop != Backdrop::None && asked {
		unused(
			t,
			format!(
				"target `{id}` sets `window.backdrop = \"{}\"`, but the `canvas` renderer has no backdrop yet",
				window.backdrop.name()
			),
			d,
		);
	}
}

fn check_unused(project: &Project, t: &Target, d: &mut Vec<Diagnostic>) {
	let renderer = t.renderer.as_str();
	if t.win32.is_some() && renderer != "win32-classic" {
		unused(
			t,
			format!(
				"target `{}` sets `[target.win32]`, which only the `win32-classic` renderer reads",
				t.full_id()
			),
			d,
		);
	}
	let Some(window) = &t.window else {
		return;
	};
	if renderer == "canvas" && matches!(family_of(&t.id), "windows" | "linux") {
		check_canvas_window(project, t, window, d);
	} else if !matches!(renderer, "web" | "winui3") {
		unused(
			t,
			format!(
				"target `{}` sets `[target.window]`, which only the `web`, `winui3` and `canvas` renderers read",
				t.full_id()
			),
			d,
		);
	} else if renderer == "winui3" {
		let defaults = WindowOptions::default();
		for (key, set) in [
			("webview2", window.webview2.is_some()),
			(
				"solid_when_unfocused",
				window.solid_when_unfocused != defaults.solid_when_unfocused,
			),
		] {
			if set {
				unused(
					t,
					format!(
						"target `{}` sets `window.{key}`, which the `winui3` renderer does not read",
						t.full_id()
					),
					d,
				);
			}
		}
	} else if window.webview2 == Some(Webview2Policy::Fallback) && t.fallback.is_none() {
		d.push(finding(
			Diagnostic::warning(
				"webview2-no-fallback",
				format!(
					"target `{}` runs its fallback when WebView2 is missing, but names no `fallback`",
					t.full_id()
				),
			),
			t,
		));
	}
}

fn check_weight(project: &Project, t: &Target, d: &mut Vec<Diagnostic>) {
	if t.renderer == "winui3" && payload_bytes(project, t) < RUNTIME_OUTWEIGHS_BYTES {
		d.push(finding(
			Diagnostic::warning(
				"runtime-outweighs-product",
				format!(
					"target `{}`: the WinUI 3 runtime (about 68 MB) is larger than this product's files",
					t.full_id()
				),
			),
			t,
		));
	}
}

/// The colour override files of the themes the `canvas` targets draw with, each read once.
fn check_canvas_themes(project: &Project, targets: &[&Target], d: &mut Vec<Diagnostic>) {
	let mut seen = BTreeSet::new();
	for t in targets.iter().filter(|t| t.renderer == "canvas") {
		let Some((id, theme)) = project
			.theme_id_for(t)
			.and_then(|id| Some((id, project.themes.get(id)?)))
		else {
			continue;
		};
		if !seen.insert(id) {
			continue;
		}
		for name in CANVAS_THEME_FILES {
			let found = match std::fs::read_to_string(theme.dir.join(name)) {
				Ok(text) => problems(&text),
				Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
				Err(e) => vec![format!("it cannot be read: {e}")],
			};
			let folder = theme.dir.file_name().unwrap_or_default().to_string_lossy();
			for problem in found {
				d.push(
					Diagnostic::error(
						"canvas-theme-invalid",
						format!("theme `{id}`, `{name}`: {problem}"),
					)
					.in_file(format!("installer/themes/{folder}/{name}"))
					.at(DiagnosticAt::target(t.id.clone())),
				);
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use li_model::{Webview2Policy, Win32Options, WindowOptions};

	fn project(targets: Vec<Target>) -> Project {
		let installer = li_model::InstallerFile {
			targets,
			..serde_json::from_str(
				r#"{"product": {"id": "a.b", "name": "Thing", "publisher": "Pub", "version": "1.0"}}"#,
			)
			.unwrap()
		};
		Project {
			root: Default::default(),
			dir: Default::default(),
			installer,
			components: Default::default(),
			flows: Default::default(),
			flow_files: Default::default(),
			layouts: Default::default(),
			themes: Default::default(),
			scripts: Default::default(),
			tauri_snapshot: None,
		}
	}

	fn codes(targets: Vec<Target>) -> Vec<String> {
		let p = project(targets);
		let refs: Vec<&Target> = p.installer.targets.iter().collect();
		let mut d = Vec::new();
		check_runtime(&p, &refs, &mut d);
		d.into_iter().map(|d| d.code).collect()
	}

	fn classic() -> Target {
		Target::new("windows-x86", "win32-classic")
	}

	fn web_with(fallback: &str) -> Target {
		let mut t = Target::new("windows-x86_64", "web");
		t.fallback = Some(fallback.into());
		t
	}

	#[test]
	fn a_good_fallback_is_quiet() {
		assert!(codes(vec![classic(), web_with("windows-x86:win32-classic")]).is_empty());
	}

	#[test]
	fn a_project_with_no_new_fields_is_quiet() {
		assert!(codes(vec![classic(), Target::new("windows-x86_64", "web")]).is_empty());
	}

	#[test]
	fn a_fallback_the_project_lacks_is_missing() {
		assert_eq!(
			codes(vec![web_with("windows-x86:win32-classic")]),
			["fallback-missing"]
		);
		assert_eq!(
			codes(vec![classic(), web_with("windows-x86")]),
			["fallback-missing"]
		);
	}

	#[test]
	fn a_fallback_that_leads_back_is_a_cycle() {
		let mut a = Target::new("windows-x86", "win32-classic");
		a.fallback = Some("windows-x86_64:web".into());
		let b = web_with("windows-x86:win32-classic");
		let found = codes(vec![a, b]);
		assert!(found.iter().any(|c| c == "fallback-cycle"), "{found:?}");
		let mut own = Target::new("windows-x86_64", "web");
		own.fallback = Some("windows-x86_64:web".into());
		assert_eq!(codes(vec![own]), ["fallback-cycle"]);
	}

	#[test]
	fn a_chain_that_does_not_return_is_not_a_cycle() {
		let mid = Target::new("windows-x86", "win32-classic");
		let top = web_with("windows-x86:win32-classic");
		let mut tail = Target::new("windows-x86_64", "winui3");
		tail.fallback = Some("windows-x86_64:web".into());
		assert!(
			!codes(vec![mid, top, tail])
				.iter()
				.any(|c| c == "fallback-cycle")
		);
	}

	#[test]
	fn a_fallback_in_another_family_is_refused() {
		let dos = Target::new("dos-x86", "tui-retro");
		assert_eq!(
			codes(vec![dos, web_with("dos-x86:tui-retro")]),
			["fallback-family"]
		);
	}

	#[test]
	fn a_fallback_that_reaches_no_lower_is_refused() {
		let mut classic_target = classic();
		classic_target.fallback = Some("windows-x86_64:web".into());
		let found = codes(vec![classic_target, Target::new("windows-x86_64", "web")]);
		assert_eq!(found, ["fallback-not-lower"]);
		let mut web = Target::new("windows-x86_64", "web");
		web.fallback = Some("windows-x86_64:winui3".into());
		let found = codes(vec![web, Target::new("windows-x86_64", "winui3")]);
		assert!(found.iter().any(|c| c == "fallback-not-lower"), "{found:?}");
	}

	#[test]
	fn a_canvas_fallback_is_refused_only_where_there_is_no_window_yet() {
		let mut web = Target::new("linux-x86_64", "web");
		web.fallback = Some("linux-x86_64:canvas".into());
		let found = codes(vec![web, Target::new("linux-x86_64", "canvas")]);
		assert_eq!(found, ["fallback-placeholder"]);
		// On Windows the Lintel window is real, so only the reach is judged.
		let mut web = Target::new("windows-x86_64", "web");
		web.fallback = Some("windows-x86_64:canvas".into());
		let found = codes(vec![web, Target::new("windows-x86_64", "canvas")]);
		assert_eq!(found, ["fallback-not-lower"]);
		let mut lintel = Target::new("windows-x86_64", "canvas");
		lintel.fallback = Some("windows-x86:win32-classic".into());
		assert!(codes(vec![classic(), lintel]).is_empty());
	}

	#[test]
	fn a_table_the_renderer_does_not_read_is_a_warning() {
		let mut t = Target::new("windows-x86_64", "web");
		t.win32 = Some(Win32Options::default());
		assert_eq!(codes(vec![t]), ["window-field-unused"]);
		let mut t = classic();
		t.window = Some(WindowOptions::default());
		assert_eq!(codes(vec![t]), ["window-field-unused"]);
		let mut t = Target::new("dos-x86", "tui-retro");
		t.window = Some(WindowOptions::default());
		assert_eq!(codes(vec![t]), ["window-field-unused"]);
	}

	#[test]
	fn a_key_winui_does_not_read_is_a_warning() {
		let mut t = Target::new("windows-x86_64", "winui3");
		t.window = Some(WindowOptions {
			webview2: Some(Webview2Policy::Require),
			solid_when_unfocused: false,
			..WindowOptions::default()
		});
		let found = codes(vec![t]);
		assert_eq!(
			found
				.iter()
				.filter(|c| **c == "window-field-unused")
				.count(),
			2
		);
	}

	#[test]
	fn the_web_window_reads_every_key() {
		let mut t = Target::new("windows-x86_64", "web");
		t.window = Some(WindowOptions {
			webview2: Some(Webview2Policy::Bootstrap),
			solid_when_unfocused: false,
			..WindowOptions::default()
		});
		assert!(codes(vec![t]).is_empty());
	}

	#[test]
	fn the_fallback_policy_with_no_fallback_warns() {
		let mut t = Target::new("windows-x86_64", "web");
		t.window = Some(WindowOptions {
			webview2: Some(Webview2Policy::Fallback),
			..WindowOptions::default()
		});
		assert_eq!(codes(vec![t.clone()]), ["webview2-no-fallback"]);
		t.fallback = Some("windows-x86:win32-classic".into());
		assert_eq!(codes(vec![classic(), t]), Vec::<String>::new());
	}

	#[test]
	fn a_canvas_target_is_quiet_without_a_window_table() {
		for id in ["windows-x86_64", "linux-x86_64"] {
			assert!(codes(vec![Target::new(id, "canvas")]).is_empty(), "{id}");
		}
	}

	#[test]
	fn a_canvas_window_reads_the_accent_only() {
		for id in ["windows-x86_64", "linux-x86_64"] {
			let mut t = Target::new(id, "canvas");
			let quiet = WindowOptions {
				accent: li_model::Accent::Theme,
				..WindowOptions::default()
			};
			for window in [
				quiet,
				WindowOptions {
					titlebar: Titlebar::Custom,
					backdrop: Backdrop::None,
					..quiet
				},
			] {
				t.window = Some(window);
				assert!(codes(vec![t.clone()]).is_empty(), "{id} {window:?}");
			}
			t.window = Some(WindowOptions {
				webview2: Some(Webview2Policy::Require),
				solid_when_unfocused: false,
				backdrop: Backdrop::Acrylic,
				..WindowOptions::default()
			});
			assert_eq!(codes(vec![t]), ["window-field-unused"; 3], "{id}");
		}
		let mut mac = Target::new("macos-aarch64", "canvas");
		mac.window = Some(WindowOptions::default());
		assert_eq!(codes(vec![mac]), ["window-field-unused"]);
	}

	#[test]
	fn a_written_default_the_canvas_window_cannot_honour_warns() {
		let dir = tempfile::tempdir().unwrap();
		std::fs::write(
			dir.path().join("installer.toml"),
			"[[target]]\nid = \"windows-x86_64\"\nrenderer = \"canvas\"\n[target.window]\ntitlebar = \"native\"\nbackdrop = \"mica\"\n",
		)
		.unwrap();
		let mut t = Target::new("windows-x86_64", "canvas");
		t.window = Some(WindowOptions::default());
		let mut p = project(vec![t]);
		p.dir = dir.path().to_path_buf();
		let mut d = Vec::new();
		check_runtime(&p, &[&p.installer.targets[0]], &mut d);
		let messages: Vec<&str> = d.iter().map(|d| d.message.as_str()).collect();
		assert_eq!(messages.len(), 2, "{messages:?}");
		assert!(messages[0].contains("draws its own title bar"));
		assert!(messages[1].contains("no backdrop"));
	}

	#[test]
	fn a_bad_canvas_theme_file_is_an_error_for_canvas_targets_only() {
		let dir = tempfile::tempdir().unwrap();
		let theme = dir.path().join("themes/mine");
		std::fs::create_dir_all(theme.join("canvas")).unwrap();
		std::fs::write(
			theme.join("theme.toml"),
			"[theme]\nid = \"mine\"\nname = \"Mine\"\nrenderers = [\"canvas\"]\n",
		)
		.unwrap();
		std::fs::write(
			dir.path().join("installer.toml"),
			"[product]\nid = \"a.b\"\nname = \"Thing\"\npublisher = \"Pub\"\nversion = \"1.0\"\n",
		)
		.unwrap();
		let check = |light: &str, t: &Target| {
			std::fs::write(theme.join("canvas/light.json"), light).unwrap();
			let p = li_engine::Project::load_installer_dir(dir.path()).unwrap();
			let mut d = Vec::new();
			check_runtime(&p, &[t, t], &mut d);
			d.retain(|d| d.code == "canvas-theme-invalid");
			d
		};
		let mut lintel = Target::new("windows-x86_64", "canvas");
		lintel.theme = Some("mine".into());
		assert!(check(r##"{"roles": {"surface.app": "#000000"}}"##, &lintel).is_empty());
		for bad in [
			"{",
			r#"{"roles": {"surface.app": "red"}}"#,
			r##"{"roles": {"surface.nope": "#000000"}}"##,
		] {
			let found = check(bad, &lintel);
			assert_eq!(found.len(), 1, "{bad}: {found:?}");
			assert_eq!(found[0].severity, crate::diag::Severity::Error);
			assert_eq!(
				found[0].file.as_deref(),
				Some("installer/themes/mine/canvas/light.json")
			);
		}
		let mut web = Target::new("windows-x86_64", "web");
		web.theme = Some("mine".into());
		assert!(check("{", &web).is_empty());
	}

	#[test]
	fn every_bundled_example_stays_quiet_about_its_canvas_targets() {
		let examples = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
		let mut canvas = 0;
		for name in [
			"neutral",
			"tauri-notes",
			"planboard",
			"startup-helper",
			"lt-fizz",
		] {
			let p = li_engine::Project::load(&examples.join(name)).unwrap();
			let targets: Vec<&Target> = p
				.installer
				.targets
				.iter()
				.filter(|t| t.renderer == "canvas")
				.collect();
			canvas += targets.len();
			let mut d = Vec::new();
			check_runtime(&p, &targets, &mut d);
			assert!(d.is_empty(), "{name}: {d:?}");
		}
		assert!(canvas > 0);
	}

	#[test]
	fn winui_is_built_and_only_warns_when_its_runtime_outweighs_the_product() {
		let found = codes(vec![Target::new("windows-x86_64", "winui3")]);
		assert_eq!(found, ["runtime-outweighs-product"]);
	}
}
