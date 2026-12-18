// The flow walker the Dry run and the Flow screen's walk-through share.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! One walker, two callers. [`walk_steps`] follows a flow from its start the way the installer
//! does: a step whose `when` is false is passed over, a branch takes the first of its conditions
//! that holds, and a page's `detect` hook runs against the state. The Dry run (`EngineBackend::
//! run_preview`) draws a page for each visit; [`EngineBackend::walk_flow`] records what each visit
//! decided for a scenario. Both evaluate conditions with `li_engine::cond::eval_bool`, so the two
//! views cannot disagree and no second evaluator exists.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use li_engine::{CondContext, Machine, ProjectScripts, SimMachine, State, cond};
use li_model::{Flow, Step, StepType, Target};
use li_script::Page;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::backend::{BackendError, Problem};
use crate::project::Project;

/// The sample machine's `BLASTER` variable, which the scripts and `builtin:detect-sound` read.
pub(crate) const SAMPLE_BLASTER: &str = "A220 I5 D1 T4";

/// The last part of the product id, as the sample install folder is named.
pub(crate) fn slug_of(eng: &li_engine::Project) -> String {
	eng.installer
		.product
		.id
		.rsplit('.')
		.next()
		.unwrap_or("app")
		.to_owned()
}

/// The values the scripts see as their environment.
pub(crate) fn script_env(
	target: &Target,
	install: &Path,
	version: &str,
) -> BTreeMap<String, String> {
	let (os, arch) = target.id.split_once('-').unwrap_or((&target.id, ""));
	BTreeMap::from([
		("os".to_owned(), os.to_owned()),
		("arch".to_owned(), arch.to_owned()),
		("target".to_owned(), target.id.clone()),
		("install".to_owned(), install.to_string_lossy().into_owned()),
		("version".to_owned(), version.to_owned()),
		// The sample machine has a Sound Blaster, as DOS drivers read it.
		("BLASTER".to_owned(), SAMPLE_BLASTER.to_owned()),
	])
}

/// The machine, install folder and scripts a walk of one target runs against.
pub(crate) struct WalkEnv {
	pub sim: SimMachine,
	pub install: PathBuf,
	pub selected: Vec<String>,
	pub scripts: Option<ProjectScripts>,
}

impl WalkEnv {
	/// The sample machine for `target`: a Windows Tauri product is drawn against a Windows machine
	/// with no WebView2 runtime. `components` is the chosen set, or the target's defaults. A script
	/// that does not load is reported in `problems` and the walk goes on without scripts.
	pub fn new(
		eng: &li_engine::Project,
		target: &Target,
		components: Option<&[String]>,
		problems: &mut Vec<Problem>,
	) -> Self {
		let sim = if eng.installer.tauri.is_some() && target.id.starts_with("windows") {
			SimMachine::new().with_os("windows")
		} else {
			SimMachine::new()
		};
		let install = PathBuf::from(format!("/opt/{}", slug_of(eng)));
		let version = eng.literal_version().unwrap_or("0.0.0").to_owned();
		let selected = match components {
			Some(c) => c.to_vec(),
			None => li_engine::select_components(eng, &target.id, None).unwrap_or_default(),
		};
		let scripts = match ProjectScripts::load(
			eng,
			script_env(target, &install, &version),
			sim.script_fs(),
		) {
			Ok(s) => Some(s),
			Err(e) => {
				problems.push(Problem::error("script", e.to_string()));
				None
			}
		};
		WalkEnv {
			sim,
			install,
			selected,
			scripts,
		}
	}

	/// The state a walk starts from, before a scenario's own values.
	pub fn base_state(&self) -> State {
		let mut state = State::new();
		state.insert("components".into(), json!(self.selected));
		state.insert("components.selected".into(), json!(self.selected));
		state.insert(
			"install.path".into(),
			json!(self.install.to_string_lossy().into_owned()),
		);
		state.insert("install.scope".into(), json!("user"));
		state.insert("licence.accepted".into(), json!("yes"));
		state.insert("finish.launch".into(), json!(["launch"]));
		state
	}

	/// The `system` object conditions read.
	pub fn system(&self) -> Value {
		li_engine::system_info(&self.sim, &self.install)
	}
}

/// The `target` object conditions read.
pub(crate) fn target_value(target: &Target) -> Value {
	let (os, arch) = target.id.split_once('-').unwrap_or((&target.id, ""));
	json!({
		"id": target.id,
		"renderer": target.renderer,
		"os": os,
		"arch": arch,
	})
}

/// What a branch step decided.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BranchTaken {
	/// The condition that held, or `None` when none did and the step's own `next` was followed.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub when: Option<String>,
	/// Where it went; `None` when the walk ended there.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub next: Option<String>,
}

/// What the walker decided at one step.
pub(crate) struct Visit {
	pub skipped: bool,
	/// The step's `when`, when it was false (or did not read).
	pub skipped_because: Option<String>,
	pub branch_taken: Option<BranchTaken>,
}

/// Runs a page's `detect` hook and the built-in sound detection against the state.
fn on_enter(
	step: &Step,
	state: &mut State,
	scripts: Option<&ProjectScripts>,
	problems: &mut Vec<Problem>,
) {
	if let (Some(spec), Some(scripts)) = (&step.on_enter, scripts)
		&& let Some((path, "detect")) = spec.split_once('#')
		&& let Some(script) = scripts.get(path)
	{
		let mut page = Page {
			id: step.id.clone(),
			fields: state.clone(),
		};
		match script.detect(&mut page) {
			Ok(()) => *state = page.fields,
			Err(e) => problems.push(
				Problem::error(format!("script:{path}"), format!("detect: {e}")).at_step(&step.id),
			),
		}
	}
	if step.on_enter.as_deref() == Some("builtin:detect-sound") {
		// What the DOS runtime finds on the sample machine.
		let field = |tag| li_retro::sound::blaster_field(SAMPLE_BLASTER, tag).unwrap_or_default();
		state.insert("sound.card".into(), json!("sbpro"));
		state.insert("sound.port".into(), json!(field('A')));
		state.insert("sound.irq".into(), json!(field('I')));
		state.insert("sound.dma".into(), json!(field('D')));
		state.insert("sound.detected".into(), json!("Sound Blaster"));
	}
}

/// Follows `flow` from its start. `visited` is called once per step reached, after the step's
/// condition, hooks and branch have been decided and with the state as the step leaves it. The
/// walk stops at a finish step that runs, at a step it has seen and where a link is missing.
pub(crate) fn walk_steps(
	flow: &Flow,
	target: &Target,
	state: &mut State,
	system: &Value,
	scripts: Option<&ProjectScripts>,
	problems: &mut Vec<Problem>,
	mut visited: impl FnMut(&Step, &Visit, &State),
) {
	let target_json = target_value(target);
	let scope = format!("flow:{}", flow.id);
	let holds = |expr: &str, state: &State, step: &Step, problems: &mut Vec<Problem>| {
		let ctx = CondContext {
			target: target_json.clone(),
			components: state.get("components").cloned().unwrap_or(json!([])),
			state: Value::Object(state.clone()),
			system: system.clone(),
		};
		match cond::eval_bool(expr, &ctx) {
			Ok(v) => v,
			Err(e) => {
				problems.push(
					Problem::error(scope.clone(), format!("condition `{expr}`: {e}"))
						.at_step(&step.id),
				);
				false
			}
		}
	};
	let mut seen = BTreeSet::new();
	let mut cursor = flow.start_id().map(str::to_owned);
	while let Some(id) = cursor {
		if !seen.insert(id.clone()) {
			break;
		}
		let Some(step) = flow.step(&id) else { break };
		let skipped = match &step.when {
			Some(w) => !holds(w, state, step, problems),
			None => false,
		};
		let mut visit = Visit {
			skipped,
			skipped_because: if skipped { step.when.clone() } else { None },
			branch_taken: None,
		};
		let mut next = step.next.clone();
		if !skipped {
			on_enter(step, state, scripts, problems);
			if step.kind == StepType::Branch {
				let mut taken = BranchTaken {
					when: None,
					next: step.next.clone(),
				};
				for b in &step.branches {
					if holds(&b.when, state, step, problems) {
						taken = BranchTaken {
							when: Some(b.when.clone()),
							next: Some(b.next.clone()),
						};
						break;
					}
				}
				next = taken.next.clone();
				visit.branch_taken = Some(taken);
			}
		}
		visited(step, &visit, state);
		if step.kind == StepType::Finish && !skipped {
			break;
		}
		cursor = next;
	}
}

// ---------------------------------------------------------------------------------------------
// Scenarios and the wire types of a walk.

/// What a walk-through asks about: a target, the components chosen, the values conditions read.
/// Anything left empty takes the Dry run's sample.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scenario {
	/// The target, as `os-arch:renderer`.
	pub target: String,
	/// The components chosen; `None` takes the target's defaults.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub components: Option<Vec<String>>,
	/// Values for `state.*`, by key (`licence.accepted`). A value is read as JSON when it is
	/// (`true`, `3`, `["a"]`), and is text otherwise.
	#[serde(default)]
	pub state: BTreeMap<String, String>,
	/// Values for `system.*` (`os`, `arch`, `free_space`, `installed`), read the same way.
	#[serde(default)]
	pub system: BTreeMap<String, String>,
}

/// One step of a walk.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WalkStep {
	pub id: String,
	/// The step type: `page`, `action`, `branch`, `commit` or `finish`.
	pub kind: String,
	/// False for a step whose `when` was false.
	pub taken: bool,
	/// Its place on the path (1, 2, …) among the steps taken.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub number: Option<u32>,
	/// The `when` that skipped it.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub skipped_because: Option<String>,
	/// For a branch step, the way it went and the condition that decided it.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub branch_taken: Option<BranchTaken>,
	/// The layout the step names, when the target has one to draw for it.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub screen: Option<String>,
	/// The step names a layout this target has no page for.
	pub screen_missing: bool,
}

/// A walk of one flow for one scenario.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlowWalk {
	pub flow: String,
	/// The scenario as the walk read it: the target's defaults filled in for what was left empty.
	pub scenario: Scenario,
	/// The `system.*` values the walk used, for the scenario's panel.
	pub system: BTreeMap<String, String>,
	/// The steps reached, in order.
	pub steps: Vec<WalkStep>,
	/// Conditions that did not read, scripts that did not load.
	pub problems: Vec<Problem>,
}

/// How one step went on one target.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompareStatus {
	/// The step is taken and its page can be drawn (or it has no page).
	Shown,
	/// The step's `when` is false.
	Skipped,
	/// The step is taken and names a layout the target has no page for.
	MissingLayout,
	/// No path reaches the step for this target.
	NotReached,
}

#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompareCell {
	pub status: CompareStatus,
	/// The `when` that skipped it, or the layout that is missing.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub why: Option<String>,
}

#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompareColumn {
	pub target: String,
	/// One cell per row of [`FlowCompare::steps`].
	pub cells: Vec<CompareCell>,
}

/// A flow walked for every target with its default scenario.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlowCompare {
	pub flow: String,
	/// Every step of the flow, in the Steps list's order.
	pub steps: Vec<String>,
	pub targets: Vec<CompareColumn>,
}

/// Reads a scenario value: JSON when it is, text otherwise.
fn read_value(text: &str) -> Value {
	serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.to_owned()))
}

/// Sets `state.<key>` where a condition reads it: a dotted key (`update.available`) is a path
/// through nested objects, as `state.update.available` is looked up.
fn set_path(state: &mut State, key: &str, value: Value) {
	let mut parts = key.split('.');
	let first = parts.next().unwrap_or(key);
	let rest: Vec<&str> = parts.collect();
	if rest.is_empty() {
		state.insert(first.to_owned(), value);
		return;
	}
	let mut slot = state
		.entry(first.to_owned())
		.or_insert_with(|| Value::Object(Default::default()));
	for (i, part) in rest.iter().enumerate() {
		if !slot.is_object() {
			*slot = Value::Object(Default::default());
		}
		let map = slot.as_object_mut().expect("an object");
		if i + 1 == rest.len() {
			map.insert((*part).to_owned(), value);
			return;
		}
		slot = map
			.entry((*part).to_owned())
			.or_insert_with(|| Value::Object(Default::default()));
	}
}

/// Shows a value the way a scenario's panel types it: text as is, anything else as JSON.
fn show_value(v: &Value) -> String {
	match v {
		Value::String(s) => s.clone(),
		other => other.to_string(),
	}
}

/// Walks `flow_id` of `project` for `scenario`.
pub fn walk_flow(
	project: &Project,
	flow_id: &str,
	scenario: &Scenario,
) -> Result<FlowWalk, BackendError> {
	let eng = crate::engine::engine_project(project)?;
	let target = eng
		.installer
		.targets
		.iter()
		.find(|t| t.full_id() == scenario.target)
		.ok_or_else(|| BackendError(format!("unknown target `{}`", scenario.target)))?
		.clone();
	let flow = eng
		.flows
		.get(flow_id)
		.ok_or_else(|| BackendError(format!("unknown flow `{flow_id}`")))?;
	let mut problems = Vec::new();
	let env = WalkEnv::new(&eng, &target, scenario.components.as_deref(), &mut problems);
	let mut state = env.base_state();
	for (key, text) in &scenario.state {
		set_path(&mut state, key, read_value(text));
	}
	let mut system = env.system();
	if let Value::Object(map) = &mut system {
		for (key, text) in &scenario.system {
			map.insert(key.clone(), read_value(text));
		}
	}
	let kind_name = |s: &Step| format!("{:?}", s.kind).to_lowercase();
	let mut steps = Vec::new();
	let mut number = 0;
	walk_steps(
		flow,
		&target,
		&mut state,
		&system,
		env.scripts.as_ref(),
		&mut problems,
		|step, visit, _| {
			let resolved = step.layout.as_deref().and_then(|l| {
				eng.screen_for(&target, l, &step.id, &kind_name(step))
					.map(|_| l.to_owned())
			});
			let taken = !visit.skipped;
			if taken {
				number += 1;
			}
			steps.push(WalkStep {
				id: step.id.clone(),
				kind: kind_name(step),
				taken,
				number: taken.then_some(number),
				skipped_because: visit.skipped_because.clone(),
				branch_taken: visit.branch_taken.clone(),
				screen_missing: step.layout.is_some() && resolved.is_none(),
				screen: resolved,
			});
		},
	);
	// What the walk used, so the panel shows the defaults it filled in.
	let used_state = scenario.state.clone();
	let used_system = match &system {
		Value::Object(map) => map
			.iter()
			.map(|(k, v)| (k.clone(), show_value(v)))
			.collect(),
		_ => BTreeMap::new(),
	};
	Ok(FlowWalk {
		flow: flow_id.to_owned(),
		scenario: Scenario {
			target: scenario.target.clone(),
			components: Some(env.selected.clone()),
			state: used_state,
			system: scenario.system.clone(),
		},
		system: used_system,
		steps,
		problems,
	})
}

/// Walks `flow_id` for every target of the project with its default scenario and lines the
/// results up by step.
pub fn compare_flow_targets(project: &Project, flow_id: &str) -> Result<FlowCompare, BackendError> {
	let eng = crate::engine::engine_project(project)?;
	let flow = eng
		.flows
		.get(flow_id)
		.ok_or_else(|| BackendError(format!("unknown flow `{flow_id}`")))?;
	let steps: Vec<String> = crate::flow_edit::walk_rows(flow)
		.into_iter()
		.map(|r| r.id)
		.collect();
	let mut targets = Vec::new();
	for t in &eng.installer.targets {
		let walk = walk_flow(
			project,
			flow_id,
			&Scenario {
				target: t.full_id(),
				..Scenario::default()
			},
		)?;
		let cells = steps
			.iter()
			.map(|id| match walk.steps.iter().find(|s| &s.id == id) {
				None => CompareCell {
					status: CompareStatus::NotReached,
					why: None,
				},
				Some(s) if !s.taken => CompareCell {
					status: CompareStatus::Skipped,
					why: s.skipped_because.clone(),
				},
				Some(s) if s.screen_missing => CompareCell {
					status: CompareStatus::MissingLayout,
					why: flow.step(id).and_then(|st| st.layout.clone()),
				},
				Some(_) => CompareCell {
					status: CompareStatus::Shown,
					why: None,
				},
			})
			.collect();
		targets.push(CompareColumn {
			target: t.full_id(),
			cells,
		});
	}
	Ok(FlowCompare {
		flow: flow_id.to_owned(),
		steps,
		targets,
	})
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::backend::StudioBackend;
	use crate::engine::EngineBackend;
	use serde::Serialize;

	fn open(name: &str) -> Project {
		Project::open(
			&Path::new(env!("CARGO_MANIFEST_DIR"))
				.join("../../examples")
				.join(name),
		)
		.unwrap()
	}

	fn scenario(target: &str) -> Scenario {
		Scenario {
			target: target.to_owned(),
			..Scenario::default()
		}
	}

	#[test]
	fn the_walk_equals_the_dry_run_for_every_example_target() {
		let mut compared = 0;
		for name in [
			"lt-fizz",
			"neutral",
			"planboard",
			"startup-helper",
			"tauri-notes",
		] {
			let p = open(name);
			let eng = crate::engine::engine_project(&p).unwrap();
			for t in &eng.installer.targets {
				let id = t.full_id();
				let dry = EngineBackend.run_preview(&p, &id).unwrap();
				let walk = walk_flow(&p, "install", &scenario(&id)).unwrap();
				let from_dry: Vec<(&str, bool, Option<&str>)> = dry
					.steps
					.iter()
					.map(|s| (s.id.as_str(), !s.skipped, s.layout.as_deref()))
					.collect();
				let from_walk: Vec<(&str, bool, Option<&str>)> = walk
					.steps
					.iter()
					.map(|s| {
						let layout = eng.flows["install"].step(&s.id).unwrap().layout.as_deref();
						(s.id.as_str(), s.taken, layout)
					})
					.collect();
				assert_eq!(from_dry, from_walk, "{name} for {id}");
				compared += 1;
			}
		}
		assert!(compared >= 5, "{compared} targets compared");
	}

	#[test]
	fn a_dos_only_step_is_skipped_on_win32_and_says_why() {
		let p = open("lt-fizz");
		let dos = walk_flow(&p, "install", &scenario("dos-x86:tui-retro")).unwrap();
		let win = walk_flow(&p, "install", &scenario("windows-x86_64:win32-classic")).unwrap();
		let step = |w: &FlowWalk| {
			w.steps
				.iter()
				.find(|s| s.id == "sound-card")
				.cloned()
				.unwrap()
		};
		assert!(step(&dos).taken);
		assert!(step(&dos).number.is_some());
		let skipped = step(&win);
		assert!(!skipped.taken && skipped.number.is_none());
		assert_eq!(
			skipped.skipped_because.as_deref(),
			Some("target.renderer in ['tui-retro', 'win16']")
		);
		// The path is numbered over the steps taken only.
		let numbers: Vec<u32> = win.steps.iter().filter_map(|s| s.number).collect();
		assert_eq!(numbers, (1..=numbers.len() as u32).collect::<Vec<_>>());
	}

	#[test]
	fn a_branch_on_the_update_flag_goes_both_ways() {
		let p = open("lt-fizz");
		let target = "windows-x86_64:win32-classic";
		let went = |state: &[(&str, &str)]| {
			let mut s = scenario(target);
			for (k, v) in state {
				s.state.insert((*k).to_owned(), (*v).to_owned());
			}
			let w = walk_flow(&p, "update", &s).unwrap();
			let branch = w.steps.iter().find(|s| s.id == "has-update").unwrap();
			(
				branch.branch_taken.clone().unwrap(),
				w.steps.iter().map(|s| s.id.clone()).collect::<Vec<_>>(),
				w.problems,
			)
		};
		let (yes, path, problems) = went(&[("update.available", "true")]);
		assert_eq!(yes.when.as_deref(), Some("state.update.available"));
		assert_eq!(yes.next.as_deref(), Some("update-offer"));
		assert!(path.contains(&"update-offer".to_owned()), "{path:?}");
		assert!(problems.is_empty(), "{problems:?}");
		let (no, path, _) = went(&[("update.available", "false")]);
		assert_eq!(no.when, None);
		assert_eq!(no.next.as_deref(), Some("up-to-date"));
		assert!(path.contains(&"up-to-date".to_owned()), "{path:?}");
		assert!(!path.contains(&"update-offer".to_owned()));
	}

	#[test]
	fn a_scenario_changes_the_system_and_the_components() {
		let p = open("lt-fizz");
		let mut s = scenario("dos-x86:tui-retro");
		s.system.insert("installed".into(), "true".into());
		s.components = Some(Vec::new());
		let w = walk_flow(&p, "install", &s).unwrap();
		assert_eq!(w.system["installed"], "true");
		assert_eq!(w.scenario.components, Some(Vec::new()));
		assert!(!w.steps.is_empty());
		assert!(walk_flow(&p, "install", &scenario("nope:x")).is_err());
		assert!(walk_flow(&p, "nope", &scenario("dos-x86:tui-retro")).is_err());
	}

	#[test]
	fn comparing_targets_lines_up_skips_and_missing_pages() {
		let p = open("lt-fizz");
		let c = compare_flow_targets(&p, "install").unwrap();
		let eng = crate::engine::engine_project(&p).unwrap();
		assert_eq!(c.targets.len(), eng.installer.targets.len());
		let col = |t: &str| c.targets.iter().find(|x| x.target == t).unwrap();
		let at = c.steps.iter().position(|s| s == "sound-card").unwrap();
		assert_eq!(
			col("dos-x86:tui-retro").cells[at].status,
			CompareStatus::Shown
		);
		let win = &col("windows-x86_64:win32-classic").cells[at];
		assert_eq!(win.status, CompareStatus::Skipped);
		assert!(win.why.is_some());
		assert!(c.targets.iter().all(|t| t.cells.len() == c.steps.len()));
	}

	/// Writes the walks the browser demo serves, next to the generated types: every flow of
	/// Lt. Fizz for every target with its default scenario and with the update flag both ways,
	/// and every flow's target comparison. The demo has no engine, so it answers from these and
	/// holds no walking rules of its own. Runs with the bindings.
	#[test]
	fn export_bindings_walk_demo_data() {
		let p = open("lt-fizz");
		let eng = crate::engine::engine_project(&p).unwrap();
		let mut walks = Vec::new();
		let mut compares = Vec::new();
		for flow in eng.flows.keys() {
			for t in &eng.installer.targets {
				for update in [None, Some("true"), Some("false")] {
					let mut s = scenario(&t.full_id());
					if let Some(v) = update {
						s.state.insert("update.available".into(), v.into());
					}
					walks.push(walk_flow(&p, flow, &s).unwrap());
				}
			}
			compares.push(compare_flow_targets(&p, flow).unwrap());
		}
		let mut out = Vec::new();
		let format = serde_json::ser::PrettyFormatter::with_indent(b"\t");
		let mut ser = serde_json::Serializer::with_formatter(&mut out, format);
		serde_json::json!({"walks": walks, "compares": compares})
			.serialize(&mut ser)
			.unwrap();
		let body = format!(
			"// Generated from the engine's flow walker for Lt. Fizz by the protocol bindings test. Do not edit.\n\nimport type {{ FlowCompare }} from './FlowCompare';\nimport type {{ FlowWalk }} from './FlowWalk';\n\nexport const WALK_DEMO: {{ walks: FlowWalk[]; compares: FlowCompare[] }} = {} as {{\n\twalks: FlowWalk[];\n\tcompares: FlowCompare[];\n}};\n",
			String::from_utf8(out).unwrap()
		);
		let dir = std::path::Path::new(env!("TS_RS_EXPORT_DIR"));
		std::fs::create_dir_all(dir).unwrap();
		std::fs::write(dir.join("WalkDemoData.ts"), body).unwrap();
	}
}
