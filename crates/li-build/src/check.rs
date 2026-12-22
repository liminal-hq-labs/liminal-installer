// Project checks: files, flows, themes, layouts and components.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::collections::BTreeSet;

use li_model::{Node, StepType, Target};

use crate::diag::{Diagnostic, DiagnosticAt, Report, Severity};
use crate::project::{Project, ThemeData};

mod product;
mod runtime;

pub use product::{ICON_MAX_BYTES, IconImage, read_ico_directory};
pub use runtime::check_runtime;

/// One set of checks over a loaded project. Implementations add their own findings and are run
/// together by [`check_project`].
pub trait ProjectChecker {
	/// Checks the whole project, or only `targets` when the slice is not empty.
	fn check(&self, project: &Project, targets: &[&Target]) -> Vec<Diagnostic>;
}

/// The CLI's own checks: flow rules, themes, layouts, accessible names and components.
pub struct DefaultChecker;

/// The theme every renderer has built in, so a `fallback` may name it without the project
/// carrying a copy.
pub const BUILTIN_THEME: &str = "plain";

pub use crate::catalogue::KNOWN_RENDERERS;

pub const NODE_KINDS: &[&str] = &[
	"window",
	"backdrop",
	"dialog",
	"stack",
	"grid",
	"text",
	"image",
	"billboard",
	"meter",
	"button",
	"checklist",
	"radio",
	"field",
	"path",
	"progress",
	"slot",
	"custom",
];

const CONTROLS: &[&str] = &["button", "checklist", "radio", "field", "path"];

/// Runs `checkers` over the project (all targets, or `only` when given) and builds the report.
pub fn check_project(
	project: &Project,
	only: &[String],
	checkers: &[&dyn ProjectChecker],
) -> Report {
	let targets: Vec<&Target> = project
		.installer
		.targets
		.iter()
		.filter(|t| only.is_empty() || only.contains(&t.id) || only.contains(&t.full_id()))
		.collect();
	let mut diags = Vec::new();
	for c in checkers {
		diags.extend(c.check(project, &targets));
	}
	Report::new(targets.iter().map(|t| t.id.clone()).collect(), diags)
}

/// The checks a build refuses on: [`DefaultChecker`] and [`EngineChecker`] over one target (by
/// id or `id:renderer`). A report with errors means the build does not start.
pub fn gate(project: &Project, target: &str) -> Report {
	let report = check_project(
		project,
		&[target.to_owned()],
		&[&DefaultChecker, &EngineChecker],
	);
	// A licence that is a bundled template's text is a warning to `check` and an error to a
	// build (D197).
	let template_licence = product::licence_is_template_text(project);
	let diagnostics = report
		.diagnostics
		.into_iter()
		.map(|mut d| {
			if template_licence && d.code == "licence-placeholder" {
				d.severity = Severity::Error;
			}
			d
		})
		.collect();
	Report::new(report.targets, diagnostics)
}

fn file_of(_project: &Project, name: &str) -> String {
	format!("installer/{name}")
}

/// Finding codes the CLI's own checks already report, in their own wording and severity.
const COVERED_BY_DEFAULT: &[&str] = &[
	"duplicate-target",
	"duplicate-component",
	"unknown-target",
	"unknown-theme",
	"missing-source",
	"missing-script",
	"bad-flow",
	"unknown-layout",
];

/// The engine's checks: condition syntax, components named in conditions and script hooks.
/// Findings [`DefaultChecker`] already makes are left to it.
pub struct EngineChecker;

impl ProjectChecker for EngineChecker {
	fn check(&self, project: &Project, _targets: &[&Target]) -> Vec<Diagnostic> {
		li_engine::check(project)
			.into_iter()
			.filter(|d| !COVERED_BY_DEFAULT.contains(&d.code))
			.map(|d| {
				let message = format!("{} ({})", d.message, d.location);
				let diag = match d.severity {
					li_engine::Severity::Error => Diagnostic::error(d.code, message),
					li_engine::Severity::Warning => Diagnostic::warning(d.code, message),
				};
				match d.location.strip_prefix("flow ") {
					Some(rest) => {
						let id = rest.split(',').next().unwrap_or(rest);
						diag.in_file(format!("installer/flows/{id}.flow.json"))
					}
					None => diag,
				}
			})
			.collect()
	}
}

impl ProjectChecker for DefaultChecker {
	fn check(&self, project: &Project, targets: &[&Target]) -> Vec<Diagnostic> {
		let mut d = Vec::new();
		check_installer(project, &mut d);
		check_components(project, targets, &mut d);
		check_flows(project, targets, &mut d);
		check_themes(project, targets, &mut d);
		product::check_product(project, targets, &mut d);
		runtime::check_runtime(project, targets, &mut d);
		d
	}
}

fn check_installer(project: &Project, d: &mut Vec<Diagnostic>) {
	let f = file_of(project, "installer.toml");
	let inst = &project.installer;
	if inst.product.id.trim().is_empty() {
		d.push(Diagnostic::error("empty-product-id", "product.id is empty").in_file(&f));
	}
	if inst.targets.is_empty() {
		d.push(Diagnostic::error("no-targets", "the project declares no [[target]]").in_file(&f));
	}
	let mut seen = BTreeSet::new();
	for t in &inst.targets {
		if !seen.insert(t.full_id()) {
			d.push(
				Diagnostic::error(
					"duplicate-target",
					format!("target `{}` is declared twice", t.full_id()),
				)
				.in_file(&f)
				.at(DiagnosticAt::target(t.id.clone())),
			);
		}
		if !KNOWN_RENDERERS.contains(&t.renderer.as_str()) {
			d.push(
				Diagnostic::warning(
					"unknown-renderer",
					format!(
						"target `{}` uses renderer `{}`, which is not one of {}",
						t.id,
						t.renderer,
						KNOWN_RENDERERS.join(", ")
					),
				)
				.in_file(&f)
				.at(DiagnosticAt::target(t.id.clone())),
			);
		}
		match project.theme_id_for(t) {
			Some(name) if !project.themes.contains_key(name) => d.push(
				Diagnostic::error(
					"missing-theme",
					format!(
						"target `{}` uses theme `{name}`, but installer/themes/{name}/ has none",
						t.id
					),
				)
				.in_file(&f)
				.at(DiagnosticAt::target(t.id.clone())),
			),
			None => d.push(
				Diagnostic::error(
					"no-theme",
					format!(
						"target `{}` has no theme and the project sets no default",
						t.id
					),
				)
				.in_file(&f)
				.at(DiagnosticAt::target(t.id.clone())),
			),
			_ => {}
		}
	}
}

fn check_components(project: &Project, targets: &[&Target], d: &mut Vec<Diagnostic>) {
	let f = file_of(project, "components.toml");
	let comps = &project.components.components;
	if comps.is_empty() {
		d.push(Diagnostic::warning("no-components", "the project installs nothing").in_file(&f));
	}
	let mut seen = BTreeSet::new();
	let known: BTreeSet<&str> = project
		.installer
		.targets
		.iter()
		.map(|t| t.id.as_str())
		.collect();
	for c in comps {
		if !seen.insert(c.id.as_str()) {
			d.push(
				Diagnostic::error(
					"duplicate-component",
					format!("component `{}` is declared twice", c.id),
				)
				.in_file(&f)
				.at(DiagnosticAt::component(c.id.clone())),
			);
		}
		for t in &c.targets {
			if !known.contains(t.as_str()) {
				d.push(
					Diagnostic::error(
						"unknown-component-target",
						format!(
							"component `{}` names target `{t}`, which the project does not declare",
							c.id
						),
					)
					.in_file(&f)
					.at(DiagnosticAt::component(c.id.clone()).with_target(t.clone())),
				);
			}
		}
		for rule in &c.files {
			for t in targets.iter().filter(|t| c.applies_to(&t.id)) {
				let from = rule.from.replace("{target}", &t.id);
				if !from.contains('*') && !project.dir.join(&from).exists() {
					d.push(
						Diagnostic::warning(
							"missing-source",
							format!(
								"component `{}` file `{from}` does not exist yet (target `{}`)",
								c.id, t.id
							),
						)
						.in_file(&f)
						.at(DiagnosticAt::component(c.id.clone())
							.with_rule(rule.from.clone())
							.with_target(t.id.clone())),
					);
				}
			}
		}
	}
	for t in targets {
		if !comps.is_empty() && !comps.iter().any(|c| c.applies_to(&t.id)) {
			d.push(
				Diagnostic::warning(
					"no-components-for-target",
					format!("no component applies to target `{}`", t.id),
				)
				.in_file(&f)
				.at(DiagnosticAt::target(t.id.clone())),
			);
		}
	}
}

/// Whether the target's theme chain ends at a fallback the project does not have, such as the
/// built-in `plain`. A layout the project's themes lack may then be one that theme draws, so it
/// cannot be called missing (the engine's check makes the same call).
fn chain_leaves_project(project: &Project, t: &Target) -> bool {
	let mut next = project
		.theme_id_for(t)
		.and_then(|id| project.themes.get(id));
	let mut hops = 0;
	while let Some(theme) = next {
		let Some(fallback) = theme.file.theme.fallback.as_deref() else {
			return false;
		};
		hops += 1;
		if hops >= 16 {
			return false;
		}
		match project.themes.get(fallback) {
			Some(found) => next = Some(found),
			None => return true,
		}
	}
	false
}

fn has_theme(project: &Project, t: &Target) -> bool {
	project
		.theme_id_for(t)
		.is_some_and(|id| project.themes.contains_key(id))
}

fn theme_dir_name(theme: &ThemeData) -> String {
	theme
		.dir
		.file_name()
		.map(|n| n.to_string_lossy().into_owned())
		.unwrap_or_default()
}

fn check_flows(project: &Project, targets: &[&Target], d: &mut Vec<Diagnostic>) {
	if !project.flows.contains_key("install") {
		d.push(
			Diagnostic::error("missing-install-flow", "the project has no install flow")
				.in_file("installer/flows/install.flow.json"),
		);
	}
	for (name, flow) in &project.flows {
		let f = project
			.flow_files
			.get(name)
			.map(|p| crate::project::rel(&project.root, p))
			.unwrap_or_else(|| format!("installer/flows/{name}.flow.json"));
		for e in flow.validate() {
			d.push(
				Diagnostic::error("invalid-flow", e.to_string())
					.in_file(&f)
					.at(DiagnosticAt {
						flow: Some(name.clone()),
						..Default::default()
					}),
			);
		}
		for step in &flow.steps {
			if let Some(hook) = &step.on_enter {
				let script = hook.split('#').next().unwrap_or(hook);
				if !hook.starts_with("builtin:") && !project.dir.join(script).is_file() {
					d.push(
						Diagnostic::error(
							"missing-script",
							format!("step `{}` runs `{script}`, which does not exist", step.id),
						)
						.in_file(&f)
						.at(DiagnosticAt::step(name.clone(), step.id.clone())),
					);
				}
			}
			let needs_layout = matches!(
				step.kind,
				StepType::Page | StepType::Commit | StepType::Finish
			);
			// An empty name is no layout: the Studio's "(none)" is saved as one.
			match (
				step.layout.as_deref().filter(|l| !l.is_empty()),
				needs_layout,
			) {
				(None, true) if step.kind == StepType::Page => d.push(
					Diagnostic::error(
						"page-without-layout",
						format!("page step `{}` names no layout", step.id),
					)
					.in_file(&f)
					.at(DiagnosticAt::step(name.clone(), step.id.clone())),
				),
				(Some(layout), _) => {
					for t in targets {
						if has_theme(project, t)
							&& project.layout_for(t, layout).is_none()
							&& !chain_leaves_project(project, t)
						{
							d.push(
								Diagnostic::error(
									"missing-layout",
									format!(
										"step `{}` uses layout `{layout}`, which theme `{}` does not have (target `{}`)",
										step.id,
										project.theme_id_for(t).unwrap_or_default(),
										t.id
									),
								)
								.in_file(&f)
								.at(DiagnosticAt::step(name.clone(), step.id.clone())
									.with_layout(layout.to_owned())
									.with_target(t.id.clone())),
							);
						}
					}
				}
				_ => {}
			}
		}
	}
}

fn check_themes(project: &Project, targets: &[&Target], d: &mut Vec<Diagnostic>) {
	for theme in project.themes.values() {
		let name = theme_dir_name(theme);
		let f = format!("installer/themes/{name}/theme.toml");
		if theme.file.theme.id != name {
			d.push(
				Diagnostic::warning(
					"theme-id-mismatch",
					format!(
						"theme id `{}` differs from its folder name `{name}`",
						theme.file.theme.id
					),
				)
				.in_file(&f),
			);
		}
		if let Some(fb) = &theme.file.theme.fallback
			&& fb != BUILTIN_THEME
			&& !project.themes.contains_key(fb)
		{
			d.push(
				Diagnostic::error(
					"missing-fallback-theme",
					format!("theme `{name}` falls back to `{fb}`, which the project does not have"),
				)
				.in_file(&f),
			);
		}
		if let Err(message) = li_retro_build::theme_side_image(theme) {
			d.push(Diagnostic::error("bad-side-image", message).in_file(&f));
		}
		for (page, insert) in &theme.file.pages {
			if !theme.layouts.contains_key(&insert.layout)
				&& !project.layouts.contains_key(&insert.layout)
			{
				d.push(
					Diagnostic::error(
						"missing-layout",
						format!(
							"theme page `{page}` uses layout `{}`, which the theme does not have",
							insert.layout
						),
					)
					.in_file(&f),
				);
			}
		}
		for (id, layout) in &theme.layouts {
			let lf = format!("installer/themes/{name}/layouts/{id}.layout.json");
			check_node(&layout.root, &lf, id, d);
		}
	}
	for (id, layout) in &project.layouts {
		let lf = format!("installer/layouts/{id}.layout.json");
		check_node(&layout.root, &lf, id, d);
	}
	for t in targets {
		if let Some(theme) = project
			.theme_id_for(t)
			.and_then(|id| project.themes.get(id))
			&& !crate::runtime::theme_supports_renderer(&theme.file.theme, &t.renderer)
			&& theme.file.theme.fallback.is_none()
		{
			d.push(
				Diagnostic::warning(
					"renderer-not-supported",
					format!(
						"theme `{}` does not list renderer `{}` (target `{}`) and has no fallback",
						theme.file.theme.id, t.renderer, t.id
					),
				)
				.in_file("installer/installer.toml")
				.at(DiagnosticAt::target(t.id.clone())),
			);
		}
	}
}

fn check_node(node: &Node, file: &str, layout: &str, d: &mut Vec<Diagnostic>) {
	if !NODE_KINDS.contains(&node.kind.as_str()) {
		d.push(
			Diagnostic::error(
				"unknown-node",
				format!("unknown layout node kind `{}`", node.kind),
			)
			.in_file(file)
			.at(DiagnosticAt::layout(layout)),
		);
	}
	if CONTROLS.contains(&node.kind.as_str()) {
		let named = ["name", "label", "text"].iter().any(|k| {
			node.props
				.get(*k)
				.and_then(|v| v.as_str())
				.is_some_and(|s| !s.is_empty())
		});
		if !named {
			d.push(
				Diagnostic::error(
					"no-accessible-name",
					format!(
						"a `{}` control{} has no accessible name (set `name` or `label`)",
						node.kind,
						node.bind
							.as_deref()
							.map_or(String::new(), |b| format!(" bound to `{b}`"))
					),
				)
				.in_file(file)
				.at(DiagnosticAt::layout(layout)),
			);
		}
	}
	for child in &node.children {
		check_node(child, file, layout, d);
	}
	for (renderer, over) in &node.overrides {
		if !KNOWN_RENDERERS.contains(&renderer.as_str()) {
			d.push(
				Diagnostic::warning(
					"unknown-override",
					format!("override for unknown renderer `{renderer}`"),
				)
				.in_file(file)
				.at(DiagnosticAt::layout(layout)),
			);
		}
		check_node(over, file, layout, d);
	}
}
