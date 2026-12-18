// Project checks that need no engine: references, targets and payload files.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use li_model::{FlowError, Node, StepType};

use crate::backend::{Problem, ProblemAt};
use crate::project::Project;
use crate::sources::Sources;

/// The code of a rule that matches no file.
pub const MISSING_SOURCE: &str = "missing-source";
/// The code of a hook a script does not define; the CLI's checks do not read scripts.
pub const MISSING_HOOK: &str = "missing-hook";

/// The findings of the Studio's own checks that the CLI's checks do not make; the unified set
/// takes these and leaves the rest to `li-build` and the engine, so a finding is worded once.
pub const STUDIO_ONLY: &[&str] = &[MISSING_SOURCE, MISSING_HOOK, "invalid-flow"];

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
const NEEDS_NAME: &[&str] = &[
	"button",
	"checklist",
	"radio",
	"field",
	"path",
	"progress",
	"meter",
];
pub const RENDERERS: &[&str] = &[
	"tui",
	"tui-retro",
	"win16",
	"win32-classic",
	"canvas",
	"web",
];

/// The flow error as a problem, with the step it concerns where there is one.
pub fn flow_problem(flow_id: &str, err: &FlowError) -> Problem {
	let scope = format!("flow:{flow_id}");
	let p = Problem::error(scope, err.to_string())
		.with_code("invalid-flow")
		.with_at(ProblemAt {
			flow: Some(flow_id.to_owned()),
			..Default::default()
		});
	match err {
		FlowError::DuplicateStep(s) | FlowError::DeadEnd(s) | FlowError::NoFinish(s) => {
			p.at_step(s.clone())
		}
		FlowError::UnknownStep { from, .. } => p.at_step(from.clone()),
		FlowError::CommitCount(_) | FlowError::Empty => p,
	}
}

pub fn flow_problems(flow: &li_model::Flow) -> Vec<Problem> {
	flow.validate()
		.iter()
		.map(|e| flow_problem(&flow.id, e))
		.collect()
}

fn walk<'a>(node: &'a Node, out: &mut Vec<&'a Node>) {
	out.push(node);
	for c in &node.children {
		walk(c, out);
	}
	for o in node.overrides.values() {
		walk(o, out);
	}
}

/// Checks that need no engine, over the whole project.
pub fn check_project(project: &Project) -> Vec<Problem> {
	let mut out = Vec::new();
	let target_ids: Vec<&str> = project
		.installer
		.targets
		.iter()
		.map(|t| t.id.as_str())
		.collect();

	for flow in project.flows.values() {
		out.extend(flow_problems(flow));
		for step in &flow.steps {
			let scope = format!("flow:{}", flow.id);
			if let Some(layout) = &step.layout
				&& project.find_layout(layout).is_none()
			{
				out.push(
					Problem::error(&scope, format!("layout `{layout}` does not exist"))
						.with_code("unknown-layout")
						.at_step(&step.id),
				);
			}
			if step.kind == StepType::Page && step.layout.is_none() {
				out.push(
					Problem::error(&scope, "a page step needs a layout")
						.with_code("page-without-layout")
						.at_step(&step.id),
				);
			}
			if let Some(hook) = &step.on_enter
				&& !hook.starts_with("builtin:")
			{
				match hook.split_once('#') {
					None => out.push(
						Problem::error(&scope, format!("`{hook}` should look like path#hook"))
							.with_code("bad-hook")
							.at_step(&step.id),
					),
					Some((file, name)) => match project.scripts.get(file) {
						None => out.push(
							Problem::error(&scope, format!("script `{file}` does not exist"))
								.with_code("missing-script")
								.at_step(&step.id),
						),
						Some(src) if !src.contains(&format!("function {name}(")) => out.push(
							Problem::error(&scope, format!("`{file}` does not define `{name}`"))
								.with_code(MISSING_HOOK)
								.at_step(&step.id),
						),
						Some(_) => {}
					},
				}
			}
		}
	}

	for layout in project.layouts.values() {
		let scope = format!("layout:{}", layout.id);
		let mut nodes = Vec::new();
		walk(&layout.root, &mut nodes);
		for n in &nodes {
			if !NODE_KINDS.contains(&n.kind.as_str()) {
				out.push(Problem::error(
					&scope,
					format!("unknown node kind `{}`", n.kind),
				));
			}
			if NEEDS_NAME.contains(&n.kind.as_str())
				&& n.props
					.get("label")
					.and_then(|v| v.as_str())
					.is_none_or(str::is_empty)
			{
				out.push(Problem::error(
					&scope,
					format!("`{}` needs an accessible name (`label`)", n.kind),
				));
			}
			for r in n.overrides.keys() {
				if !RENDERERS.contains(&r.as_str()) {
					out.push(Problem::warning(&scope, format!("unknown renderer `{r}`")));
				}
			}
		}
	}

	let sources = Sources::open(&project.root).ok();
	for target in &project.installer.targets {
		let scope = format!("target:{}", target.full_id());
		if !RENDERERS.contains(&target.renderer.as_str()) {
			out.push(Problem::error(
				&scope,
				format!("unknown renderer `{}`", target.renderer),
			));
		}
		match project.theme_for(target) {
			None => out.push(Problem::warning(
				&scope,
				"no theme; the neutral default is used",
			)),
			Some(id) => match project.themes.get(&id) {
				None => out.push(Problem::error(
					&scope,
					format!("theme `{id}` does not exist"),
				)),
				Some(t) if !t.theme.renderers.contains(&target.renderer) => {
					out.push(Problem::error(
						&scope,
						format!("theme `{id}` does not support `{}`", target.renderer),
					))
				}
				Some(_) => {}
			},
		}
		if let Some(sources) = &sources {
			for c in &project.components.components {
				if !c.applies_to(&target.id) {
					continue;
				}
				for rule in &c.files {
					let found = sources.matches(&rule.from, &target.id);
					if found.matches.is_empty() {
						let message = found.problem.clone().unwrap_or_else(|| {
							format!(
								"no file matches `{}` for target `{}`",
								found.pattern, target.id
							)
						});
						out.push(
							Problem::error(&scope, message)
								.with_code(MISSING_SOURCE)
								.with_at(ProblemAt {
									component: Some(c.id.clone()),
									rule: Some(rule.from.clone()),
									target: Some(target.id.clone()),
									..Default::default()
								}),
						);
					}
				}
			}
		}
	}
	for c in &project.components.components {
		for t in &c.targets {
			if !target_ids.contains(&t.as_str()) {
				out.push(
					Problem::warning(
						format!("component:{}", c.id),
						format!("targets `{t}`, which the project does not define"),
					)
					.with_code("unknown-component-target")
					.with_at(ProblemAt {
						component: Some(c.id.clone()),
						target: Some(t.clone()),
						..Default::default()
					}),
				);
			}
		}
	}
	out
}

/// The place a finding's location names, in the words the engine's checks use.
fn at_from_location(location: &str) -> Option<ProblemAt> {
	if let Some(rest) = location.strip_prefix("flow ") {
		let mut parts = rest.split(", step ");
		let flow = parts.next()?.to_owned();
		return Some(ProblemAt {
			flow: Some(flow),
			step: parts.next().map(str::to_owned),
			..Default::default()
		});
	}
	if let Some(id) = location.strip_prefix("component ") {
		return Some(ProblemAt {
			component: Some(id.to_owned()),
			..Default::default()
		});
	}
	location.strip_prefix("target ").map(|id| ProblemAt {
		target: Some(id.to_owned()),
		..Default::default()
	})
}

/// A finding from `li-build`'s checks (the CLI's own and the engine's) as a Studio problem, with
/// the same code and wording `liminst check` prints and a place the editor can mark.
pub fn problem_of(project: &Project, d: &li_build::Diagnostic) -> Problem {
	let mut at = d.at.as_deref().map(ProblemAt::from);
	if at.is_none()
		&& d.message.ends_with(')')
		&& let Some(i) = d.message.rfind(" (")
	{
		at = at_from_location(&d.message[i + 2..d.message.len() - 1]);
	}
	let scope = match &at {
		Some(a) if a.flow.is_some() => format!("flow:{}", a.flow.as_deref().unwrap_or_default()),
		Some(a) if a.layout.is_some() && a.step.is_none() => {
			format!("layout:{}", a.layout.as_deref().unwrap_or_default())
		}
		Some(a) if a.target.is_some() && a.component.is_none() => {
			let id = a.target.as_deref().unwrap_or_default();
			let mut full = project.installer.targets.iter().filter(|t| t.id == id);
			match (full.next(), full.next()) {
				(Some(t), None) => format!("target:{}", t.full_id()),
				_ => format!("target:{id}"),
			}
		}
		Some(a) if a.component.is_some() => {
			format!("component:{}", a.component.as_deref().unwrap_or_default())
		}
		_ => d
			.file
			.as_deref()
			.map_or_else(|| "project".to_owned(), |f| format!("file:{f}")),
	};
	let p = match d.severity {
		li_build::Severity::Error => Problem::error(scope, d.message.clone()),
		li_build::Severity::Warning => Problem::warning(scope, d.message.clone()),
	}
	.with_code(d.code.clone());
	match at {
		Some(at) => p.with_at(at),
		None => p,
	}
}

/// Puts the findings in one list (D161). `local` comes first, so where the Studio knows a place
/// better than `li-build` does it wins: a finding is dropped when an earlier one has the same code
/// and a place at least as specific, and replaces an earlier one whose place it narrows. Findings
/// with the same code and place are the same finding only when they read the same, except
/// `missing-source`, where the engine's error stands for the CLI's warning.
pub fn merge(findings: Vec<Problem>) -> Vec<Problem> {
	let same_finding = |a: &Problem, b: &Problem| {
		a.code == b.code
			&& a.code.is_some()
			&& (a.code.as_deref() == Some(MISSING_SOURCE) || a.message == b.message)
	};
	let mut out: Vec<Problem> = Vec::new();
	for p in findings {
		let at = p.at.clone().unwrap_or_default();
		let mut dropped = false;
		for q in out.iter_mut() {
			if same_finding(&p, q) {
				let q_at = q.at.clone().unwrap_or_default();
				if at.is_covered_by(&q_at) {
					dropped = true;
					break;
				}
				if q_at.is_covered_by(&at) {
					*q = p.clone();
					dropped = true;
					break;
				}
			} else if q.scope == p.scope && q.message == p.message && q.severity == p.severity {
				dropped = true;
				break;
			}
		}
		if !dropped {
			out.push(p);
		}
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::backend::Severity;

	fn example() -> Project {
		let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/lt-fizz");
		Project::open(&dir).expect("example opens")
	}

	#[test]
	fn the_examples_have_no_errors() {
		for name in ["lt-fizz", "planboard", "neutral"] {
			let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
				.join("../../examples")
				.join(name);
			let p = Project::open(&dir).unwrap();
			let errors: Vec<_> = check_project(&p)
				.into_iter()
				.filter(|p| p.severity == Severity::Error)
				.collect();
			assert!(errors.is_empty(), "{name}: {errors:?}");
		}
	}

	#[test]
	fn reports_a_missing_layout_and_hook() {
		let mut p = example();
		let flow = p.flows.get_mut("install").unwrap();
		flow.steps[0].layout = Some("nope".into());
		let sc = flow
			.steps
			.iter_mut()
			.find(|s| s.id == "sound-card")
			.unwrap();
		sc.on_enter = Some("scripts/sound-setup.lua#missing".into());
		let problems = check_project(&p);
		assert!(problems.iter().any(|x| x.message.contains("`nope`")));
		assert!(
			problems
				.iter()
				.any(|x| x.message.contains("does not define `missing`"))
		);
	}

	fn examples() -> std::path::PathBuf {
		std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
	}

	fn lines(problems: &[Problem]) -> Vec<String> {
		problems
			.iter()
			.map(|p| {
				format!(
					"{:?} {} [{}] {}",
					p.severity,
					p.scope,
					p.code.as_deref().unwrap_or("-"),
					p.message
				)
			})
			.collect()
	}

	/// Lists the problems of every example before the unification (the Studio's own checks and the
	/// engine's) and after it, so the change in wording and in what is reported can be read. Run
	/// with `--nocapture` to see them.
	#[test]
	fn the_unified_checks_over_every_example() {
		use crate::backend::StudioBackend;
		for name in [
			"lt-fizz",
			"planboard",
			"neutral",
			"startup-helper",
			"tauri-notes",
		] {
			let p = Project::open(&examples().join(name)).unwrap();
			let eng = crate::engine::EngineBackend;
			let before: Vec<Problem> = {
				let mut v = check_project(&p);
				v.extend(crate::engine::engine_problems_for(&p));
				v
			};
			let after = eng.check(&p).unwrap();
			eprintln!("== {name}: before {} problem(s)", before.len());
			for l in lines(&before) {
				eprintln!("  before  {l}");
			}
			eprintln!("== {name}: after {} problem(s)", after.len());
			for l in lines(&after) {
				eprintln!("  after   {l}");
			}
			let errors: Vec<_> = after
				.iter()
				.filter(|p| p.severity == Severity::Error)
				.collect();
			assert!(errors.is_empty(), "{name}: {errors:?}");
			// Every finding names its code.
			assert!(after.iter().all(|p| p.code.is_some()), "{name}: {after:?}");
		}
	}

	#[test]
	fn a_missing_source_is_one_error_that_names_the_rule_and_the_target() {
		use crate::backend::StudioBackend;
		let dir = tempfile::tempdir().unwrap();
		crate::studio::testutil::copy_dir(&examples().join("lt-fizz"), dir.path());
		std::fs::remove_dir_all(dir.path().join("installer/dist/dos-x86")).unwrap();
		let p = Project::open(dir.path()).unwrap();
		let found = crate::engine::EngineBackend.check(&p).unwrap();
		let missing: Vec<_> = found
			.iter()
			.filter(|x| x.code.as_deref() == Some(MISSING_SOURCE))
			.collect();
		assert_eq!(missing.len(), 1, "{missing:?}");
		let m = missing[0];
		assert_eq!(m.severity, Severity::Error);
		assert_eq!(
			m.message, "no file matches `dist/dos-x86/FIZZ*` for target `dos-x86`",
			"the engine's wording, with {{target}} filled in"
		);
		let at = m.at.as_ref().unwrap();
		assert_eq!(at.component.as_deref(), Some("game"));
		assert_eq!(at.rule.as_deref(), Some("dist/{target}/FIZZ*"));
		assert_eq!(at.target.as_deref(), Some("dos-x86"));
	}

	#[test]
	fn a_flow_error_keeps_its_step_and_is_worded_once() {
		use crate::backend::StudioBackend;
		let dir = tempfile::tempdir().unwrap();
		crate::studio::testutil::copy_dir(&examples().join("lt-fizz"), dir.path());
		let mut p = Project::open(dir.path()).unwrap();
		let mut flow = p.flows["install"].clone();
		flow.steps[1].next = Some("nowhere".into());
		p.put(
			&crate::project::DocKey::Flow("install".into()),
			Some(crate::project::Doc::Flow(flow)),
		)
		.unwrap();
		let found = crate::engine::EngineBackend.check(&p).unwrap();
		let flow_error = found
			.iter()
			.find(|x| x.code.as_deref() == Some("invalid-flow"))
			.expect("the broken link is reported");
		assert!(
			flow_error
				.at
				.as_ref()
				.and_then(|a| a.step.as_deref())
				.is_some(),
			"the narrower place wins: {flow_error:?}"
		);
		assert_eq!(
			found
				.iter()
				.filter(|x| x.code.as_deref() == Some("invalid-flow")
					&& x.message == flow_error.message)
				.count(),
			1
		);
	}

	#[test]
	fn merging_keeps_the_narrower_place_and_drops_the_repeat() {
		let at = |step: Option<&str>| ProblemAt {
			flow: Some("install".into()),
			step: step.map(str::to_owned),
			..Default::default()
		};
		let wide = Problem::error("flow:install", "a")
			.with_code("x")
			.with_at(at(None));
		let narrow = Problem::error("flow:install", "a")
			.with_code("x")
			.with_at(at(Some("s")));
		let merged = merge(vec![wide.clone(), narrow.clone(), narrow.clone(), wide]);
		assert_eq!(merged.len(), 1);
		assert_eq!(merged[0].at, narrow.at);
		// Another message under the same code and place is another finding.
		let other = Problem::error("flow:install", "b")
			.with_code("x")
			.with_at(at(None));
		assert_eq!(merge(vec![narrow, other]).len(), 2);
	}
}
