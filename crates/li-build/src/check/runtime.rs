// Runtime checks: fallbacks, window and look settings, and the options not built yet.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::collections::BTreeSet;

use li_engine::{DirPayload, Payload, expand_sources};
use li_model::{Target, Webview2Policy};

use crate::catalogue::family_of;
use crate::diag::{Diagnostic, DiagnosticAt};
use crate::project::Project;
use crate::runtime::{
	REFUSE_PLACEHOLDER_RUNTIME, RUNTIME_OUTWEIGHS_BYTES, WINUI3_BUILT, reach_rank,
};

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
		check_unused(t, d);
		check_built(project, t, d);
	}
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
	if matches!(other.renderer.as_str(), "canvas") || other.renderer == "winui3" && !WINUI3_BUILT {
		d.push(finding(
			Diagnostic::error(
				"fallback-placeholder",
				format!(
					"target `{}` falls back to `{name}`, whose runtime is not built yet",
					t.full_id()
				),
			),
			t,
		));
	}
}

fn check_unused(t: &Target, d: &mut Vec<Diagnostic>) {
	let renderer = t.renderer.as_str();
	if t.win32.is_some() && renderer != "win32-classic" {
		d.push(finding(
			Diagnostic::warning(
				"window-field-unused",
				format!(
					"target `{}` sets `[target.win32]`, which only the `win32-classic` renderer reads",
					t.full_id()
				),
			),
			t,
		));
	}
	let Some(window) = &t.window else {
		return;
	};
	if !matches!(renderer, "web" | "winui3") {
		d.push(finding(
			Diagnostic::warning(
				"window-field-unused",
				format!(
					"target `{}` sets `[target.window]`, which only the `web` and `winui3` renderers read",
					t.full_id()
				),
			),
			t,
		));
	} else if renderer == "winui3" {
		let defaults = li_model::WindowOptions::default();
		for (key, set) in [
			("webview2", window.webview2.is_some()),
			(
				"solid_when_unfocused",
				window.solid_when_unfocused != defaults.solid_when_unfocused,
			),
		] {
			if set {
				d.push(finding(
					Diagnostic::warning(
						"window-field-unused",
						format!(
							"target `{}` sets `window.{key}`, which the `winui3` renderer does not read",
							t.full_id()
						),
					),
					t,
				));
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

fn check_built(project: &Project, t: &Target, d: &mut Vec<Diagnostic>) {
	check_built_with(project, t, REFUSE_PLACEHOLDER_RUNTIME, d);
}

/// [`check_built`] with the refusal of the Lintel placeholder switched by `refuse_placeholder`.
fn check_built_with(
	project: &Project,
	t: &Target,
	refuse_placeholder: bool,
	d: &mut Vec<Diagnostic>,
) {
	match t.renderer.as_str() {
		"canvas" if refuse_placeholder => {
			d.push(finding(
				Diagnostic::error(
					"runtime-placeholder",
					format!(
						"target `{}` uses the Lintel canvas runtime, which is a placeholder: nothing builds it yet",
						t.full_id()
					),
				),
				t,
			));
		}
		"winui3" => {
			if !WINUI3_BUILT {
				d.push(finding(
					Diagnostic::error(
						"runtime-not-built",
						format!(
							"target `{}` uses `winui3`, whose setup program is not built yet",
							t.full_id()
						),
					),
					t,
				));
			}
			if payload_bytes(project, t) < RUNTIME_OUTWEIGHS_BYTES {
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
		_ => {}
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
	fn a_fallback_that_is_a_placeholder_is_refused() {
		let mut web = Target::new("windows-x86_64", "web");
		web.fallback = Some("windows-x86_64:canvas".into());
		let found = codes(vec![web, Target::new("windows-x86_64", "canvas")]);
		assert!(
			found.iter().any(|c| c == "fallback-placeholder"),
			"{found:?}"
		);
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
	fn lintel_is_refused_only_when_the_switch_is_on() {
		let p = project(vec![Target::new("windows-x86_64", "canvas")]);
		let mut off = Vec::new();
		check_built_with(&p, &p.installer.targets[0], false, &mut off);
		assert!(off.is_empty());
		let mut on = Vec::new();
		check_built_with(&p, &p.installer.targets[0], true, &mut on);
		assert_eq!(on.len(), 1);
		assert_eq!(on[0].code, "runtime-placeholder");
		assert_eq!(on[0].severity, crate::diag::Severity::Error);
		// Today's canvas projects are not refused: every example keeps building.
		assert!(codes(vec![Target::new("windows-x86_64", "canvas")]).is_empty());
	}

	#[test]
	fn winui_is_not_built() {
		let found = codes(vec![Target::new("windows-x86_64", "winui3")]);
		assert_eq!(found, ["runtime-not-built", "runtime-outweighs-product"]);
	}
}
