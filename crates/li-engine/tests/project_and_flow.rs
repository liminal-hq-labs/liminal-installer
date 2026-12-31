// Project loading, checks and the flow runner.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

mod common;

use common::*;
use li_engine::{
	Action, FlowEnv, FlowOutcome, FlowRunner, HeadlessUi, ProjectScripts, Severity, SimMachine,
	State, Ui, check,
};
use li_model::{Layout, Step};
use serde_json::json;

fn codes(project: &li_engine::Project) -> Vec<&'static str> {
	check(project).into_iter().map(|d| d.code).collect()
}

#[test]
fn the_fixture_loads_and_checks_clean() {
	let p = project();
	assert_eq!(p.installer.product.id, "hq.liminal.fixture");
	assert_eq!(p.components.components.len(), 3);
	assert!(p.flows.contains_key("install"));
	assert!(p.themes["fixture"].layouts.contains_key("welcome"));
	assert!(p.scripts.contains_key("scripts/setup.lua"));
	let diags = check(&p);
	assert!(diags.is_empty(), "{diags:?}");
}

#[test]
fn check_reports_problems() {
	let base = project();

	let mut p = base.clone();
	p.flows.get_mut("install").unwrap().steps[0].layout = Some("nope".into());
	assert!(codes(&p).contains(&"unknown-layout"));

	let mut p = base.clone();
	p.flows.get_mut("install").unwrap().steps[0].when = Some("len(components) > 1".into());
	assert!(codes(&p).contains(&"bad-condition"));

	let mut p = base.clone();
	p.flows.get_mut("install").unwrap().steps[2].branches[0].when = "'ghost' in components".into();
	assert!(codes(&p).contains(&"unknown-component"));

	let mut p = base.clone();
	p.flows.get_mut("install").unwrap().steps[0].next = Some("nowhere".into());
	assert!(codes(&p).contains(&"bad-flow"));

	let mut p = base.clone();
	p.components.components[1].targets = vec!["amiga-m68k".into()];
	assert!(codes(&p).contains(&"unknown-target"));

	let mut p = base.clone();
	p.components.components[0].files[0].from = "dist/{target}/MISSING".into();
	let d = check(&p);
	assert!(
		d.iter()
			.any(|d| d.code == "missing-source" && d.severity == Severity::Error),
		"{d:?}"
	);

	let mut p = base.clone();
	p.flows.get_mut("install").unwrap().steps[1].on_enter = Some("scripts/gone.lua#detect".into());
	assert!(codes(&p).contains(&"missing-script"));

	let mut p = base.clone();
	p.installer.targets[0].theme = Some("elsewhere".into());
	let d = check(&p);
	assert!(
		d.iter()
			.any(|d| d.code == "unknown-theme" && d.severity == Severity::Warning)
	);
}

fn runner_setup() -> (li_engine::Project, ProjectScripts) {
	let p = project();
	let sim = SimMachine::new();
	let env = [("os".to_owned(), "linux".to_owned())].into();
	let scripts = ProjectScripts::load(&p, env, li_engine::Machine::script_fs(&sim)).unwrap();
	(p, scripts)
}

fn env() -> FlowEnv {
	FlowEnv {
		target: json!({"id": "linux-x86_64", "renderer": "canvas"}),
		system: json!({"os": "linux"}),
	}
}

#[test]
fn headless_flow_follows_branches_and_when() {
	let (p, scripts) = runner_setup();
	let flow = &p.flows["install"];
	let layouts = &p.themes["fixture"].layouts;

	// With sound selected the branch visits `sound-info`.
	let mut answers = State::new();
	answers.insert("components".into(), json!(["game", "sound"]));
	let mut ui = HeadlessUi::new(answers);
	let mut runner = FlowRunner::new(flow, env())
		.with_layouts(layouts)
		.with_scripts(&scripts);
	let mut committed = 0;
	let mut commit = |state: &State, _: &mut dyn FnMut(&li_engine::Progress) -> bool| {
		committed += 1;
		assert_eq!(state["detected_os"], "linux", "on_enter detect ran");
		Ok(())
	};
	let outcome = runner.run(&mut ui, &mut commit).unwrap();
	assert_eq!(outcome, FlowOutcome::Finished);
	assert_eq!(committed, 1);
	assert_eq!(
		ui.pages,
		vec!["welcome", "choose", "sound-info", "ready", "done"]
	);

	// Without it, the branch falls through; `when` hides `ready`.
	let mut answers = State::new();
	answers.insert("components".into(), json!(["game"]));
	answers.insert("skip_ready".into(), json!(true));
	let mut ui = HeadlessUi::new(answers);
	let mut runner = FlowRunner::new(flow, env())
		.with_layouts(layouts)
		.with_scripts(&scripts);
	let mut commit = |_: &State, _: &mut dyn FnMut(&li_engine::Progress) -> bool| Ok(());
	runner.run(&mut ui, &mut commit).unwrap();
	assert_eq!(ui.pages, vec!["welcome", "choose", "done"]);
	assert_eq!(
		runner.visited,
		vec!["welcome", "choose", "route", "copy", "done"]
	);
}

struct Scripted {
	actions: Vec<Action>,
	pages: Vec<String>,
	problems: Vec<String>,
	layouts_seen: Vec<bool>,
	set_name: Vec<&'static str>,
}

impl Ui for Scripted {
	fn page(&mut self, step: &Step, layout: Option<&Layout>, state: &mut State) -> Action {
		self.pages.push(step.id.clone());
		self.layouts_seen.push(layout.is_some());
		if step.id == "choose" && !self.set_name.is_empty() {
			state.insert("name".into(), json!(self.set_name.remove(0)));
		}
		if self.actions.is_empty() {
			Action::Next
		} else {
			self.actions.remove(0)
		}
	}

	fn problems(&mut self, _: &Step, problems: &[String]) {
		self.problems.extend(problems.iter().cloned());
	}
}

#[test]
fn back_cancel_and_validation() {
	let (p, scripts) = runner_setup();
	let flow = &p.flows["install"];
	let layouts = &p.themes["fixture"].layouts;
	let mut commit = |_: &State, _: &mut dyn FnMut(&li_engine::Progress) -> bool| Ok(());

	// welcome Next, choose Back, welcome Next, choose Next ... then cancel at ready.
	let mut ui = Scripted {
		actions: vec![
			Action::Next,
			Action::Back,
			Action::Next,
			Action::Next,
			Action::Cancel,
		],
		pages: vec![],
		problems: vec![],
		layouts_seen: vec![],
		set_name: vec![],
	};
	let mut runner = FlowRunner::new(flow, env())
		.with_layouts(layouts)
		.with_scripts(&scripts);
	assert_eq!(
		runner.run(&mut ui, &mut commit).unwrap(),
		FlowOutcome::Cancelled
	);
	assert_eq!(
		ui.pages,
		vec!["welcome", "choose", "welcome", "choose", "ready"]
	);
	assert!(ui.layouts_seen.iter().all(|s| *s));

	// A rejected page is shown again until the script accepts it.
	let mut ui = Scripted {
		actions: vec![],
		pages: vec![],
		problems: vec![],
		layouts_seen: vec![],
		set_name: vec!["bad", "good"],
	};
	let mut runner = FlowRunner::new(flow, env())
		.with_layouts(layouts)
		.with_scripts(&scripts);
	assert_eq!(
		runner.run(&mut ui, &mut commit).unwrap(),
		FlowOutcome::Finished
	);
	assert_eq!(ui.problems, vec!["the name `bad` is not allowed"]);
	assert_eq!(ui.pages.iter().filter(|p| *p == "choose").count(), 2);

	// A page that never validates ends the flow with an error instead of looping.
	let mut answers = State::new();
	answers.insert("name".into(), json!("bad"));
	struct Stubborn(State);
	impl Ui for Stubborn {
		fn page(&mut self, _: &Step, _: Option<&Layout>, s: &mut State) -> Action {
			s.extend(self.0.clone());
			Action::Next
		}
	}
	let mut runner = FlowRunner::new(flow, env()).with_scripts(&scripts);
	assert!(runner.run(&mut Stubborn(answers), &mut commit).is_err());
}

#[test]
fn the_commit_step_reports_progress_and_can_cancel() {
	let (p, scripts) = runner_setup();
	let flow = &p.flows["install"];
	struct Meter(Vec<f64>);
	impl Ui for Meter {
		fn page(&mut self, _: &Step, _: Option<&Layout>, _: &mut State) -> Action {
			Action::Next
		}
		fn progress(&mut self, p: &li_engine::Progress) -> bool {
			self.0.push(p.fraction());
			self.0.len() < 2
		}
	}
	let mut ui = Meter(vec![]);
	let mut runner = FlowRunner::new(flow, env()).with_scripts(&scripts);
	let mut commit = |_: &State, report: &mut dyn FnMut(&li_engine::Progress) -> bool| {
		let p = li_engine::Progress {
			phase: li_engine::Phase::Commit,
			current_file: Some("{install}/a".into()),
			files_done: 1,
			files_total: 4,
			bytes_done: 0,
			bytes_total: 0,
			free_space: 1,
			low_space: false,
		};
		let mut ok = true;
		for _ in 0..3 {
			ok = report(&p);
			if !ok {
				break;
			}
		}
		assert!(!ok, "second event cancels");
		Ok(())
	};
	runner.run(&mut ui, &mut commit).unwrap();
	assert_eq!(ui.0, vec![0.25, 0.25]);
}

#[test]
fn a_screen_is_the_page_inside_the_themes_stage() {
	let mut p = project();
	let target = p.installer.targets[0].clone();
	let theme = p.theme_id_for(&target).unwrap().to_owned();
	assert!(p.stage_for(&target).is_none());
	let page = p.layout_for(&target, "welcome").unwrap().clone();
	assert_eq!(
		p.screen_for(&target, "welcome", "welcome", "page"),
		Some(page.clone())
	);

	let stage: Layout = serde_json::from_value(json!({
		"version": 1,
		"id": "stage",
		"root": { "kind": "backdrop", "children": [
			{ "kind": "text", "props": { "text": "Setup", "show_on": ["commit"] } },
			{ "kind": "slot" }
		] }
	}))
	.unwrap();
	p.themes
		.get_mut(&theme)
		.unwrap()
		.layouts
		.insert("stage".into(), stage);
	let mut page = page;
	page.root.kind = "dialog".into();
	p.themes
		.get_mut(&theme)
		.unwrap()
		.layouts
		.insert("welcome".into(), page);
	let screen = p.screen_for(&target, "welcome", "welcome", "page").unwrap();
	assert_eq!(screen.root.kind, "backdrop");
	assert_eq!(screen.root.children.len(), 1);
	assert_eq!(screen.root.children[0].kind, "dialog");
	let screen = p
		.screen_for(&target, "welcome", "copying", "commit")
		.unwrap();
	assert_eq!(screen.root.children.len(), 2);
}

#[test]
fn an_unticked_component_is_left_out_unless_it_is_asked_for() {
	let mut p = project();
	let optional = p
		.components
		.components
		.iter()
		.position(|c| !c.required)
		.expect("an optional component");
	p.components.components[optional].default = false;
	let id = p.components.components[optional].id.clone();
	let target = p.installer.targets[0].id.clone();

	let by_default = li_engine::select_components(&p, &target, None).unwrap();
	assert!(!by_default.contains(&id), "{by_default:?}");
	let asked = li_engine::select_components(&p, &target, Some(std::slice::from_ref(&id))).unwrap();
	assert!(asked.contains(&id), "{asked:?}");
	assert!(check(&p).is_empty());
}

#[test]
fn a_required_component_that_starts_unticked_is_an_error() {
	let mut p = project();
	let required = p
		.components
		.components
		.iter()
		.position(|c| c.required)
		.expect("a required component");
	p.components.components[required].default = false;
	assert!(codes(&p).contains(&"required-default-off"));
}

#[test]
fn a_component_starts_ticked_unless_its_file_says_otherwise() {
	let file: li_model::ComponentsFile = toml::from_str(
		"[[component]]\nid = \"a\"\nname = \"A\"\n[[component]]\nid = \"b\"\nname = \"B\"\ndefault = false\n",
	)
	.unwrap();
	assert!(file.components[0].default && file.components[0].on_by_default());
	assert!(!file.components[1].default && !file.components[1].on_by_default());
}

/// The fixture with a first component that writes `to`, applying to `targets` (all when empty).
fn project_writing(to: &str, targets: &[&str]) -> li_engine::Project {
	let mut p = project();
	let c = &mut p.components.components[0];
	c.files = vec![li_model::project::FileRule {
		from: "dist/shared/a.dat".into(),
		to: to.into(),
	}];
	c.targets = targets.iter().map(|t| (*t).to_owned()).collect();
	p
}

#[test]
fn a_windows_folder_file_is_refused_on_a_target_without_one() {
	let p = project_writing("{windows}/FIZZ.SCR", &[]);
	let d = check(&p);
	let found = d
		.iter()
		.find(|d| d.code == "system-folder-unsupported")
		.unwrap_or_else(|| panic!("{d:?}"));
	assert_eq!(found.severity, Severity::Error);
	assert!(found.message.contains("does not have"), "{}", found.message);
	// The same for the system folder, and when a component names only a target that has none.
	assert!(
		codes(&project_writing("{system}/VGA.DRV", &[])).contains(&"system-folder-unsupported")
	);
	let only = p.installer.targets[0].id.clone();
	assert!(
		codes(&project_writing("{windows}/A.SCR", &[&only])).contains(&"system-folder-unsupported")
	);
}

#[test]
fn a_windows_folder_file_is_fine_on_a_windows_target() {
	let mut p = project_writing("{windows}/FIZZ.SCR", &[]);
	for t in &mut p.installer.targets {
		t.renderer = "win16".into();
	}
	assert!(
		!codes(&p).iter().any(|c| c.starts_with("system-folder-")),
		"{:?}",
		check(&p)
	);
	p.installer.targets[0].renderer = "win32-classic".into();
	assert!(!codes(&p).contains(&"system-folder-unsupported"));
}

#[test]
fn a_file_below_a_windows_folder_subfolder_is_refused() {
	for to in [
		"{windows}/SUB/",
		"{windows}/SUB/A.SCR",
		"{system}/SUB/A.DRV",
	] {
		let mut p = project_writing(to, &[]);
		for t in &mut p.installer.targets {
			t.renderer = "win32-classic".into();
		}
		assert!(codes(&p).contains(&"system-folder-subfolder"), "{to}");
	}
	for to in ["{windows}/", "{windows}/A.SCR", "{system}"] {
		let mut p = project_writing(to, &[]);
		for t in &mut p.installer.targets {
			t.renderer = "win32-classic".into();
		}
		assert!(!codes(&p).contains(&"system-folder-subfolder"), "{to}");
	}
}

fn helper() -> li_engine::Project {
	li_engine::Project::load(
		&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/helper"),
	)
	.expect("helper fixture loads")
}

#[test]
fn a_picture_on_a_progress_bar_is_warned_about_where_it_is_not_drawn() {
	let mut p = helper();
	let layout: li_model::Layout = serde_json::from_value(serde_json::json!({
		"version": 1, "id": "walking", "root": { "kind": "window", "children": [
			{ "kind": "progress", "props": { "art": { "viewBox": [1, 1] } } }
		] }
	}))
	.unwrap();
	p.layouts.insert("walking".into(), layout);
	p.installer.targets.push(li_model::Target {
		id: "dos-x86".into(),
		renderer: "tui-retro".into(),
		theme: None,
		outputs: vec![],
		win32: None,
		window: None,
		fallback: None,
	});
	let count = |p: &li_engine::Project| {
		codes(p)
			.iter()
			.filter(|c| **c == "progress-art-unsupported")
			.count()
	};
	let drawn_without = p
		.installer
		.targets
		.iter()
		.filter(|t| !matches!(t.renderer.as_str(), "web" | "canvas"))
		.count();
	assert!(
		drawn_without > 0,
		"the fixture has a target that cannot draw it"
	);
	assert_eq!(count(&p), drawn_without);
	p.installer
		.targets
		.iter_mut()
		.for_each(|t| t.renderer = "canvas".into());
	assert_eq!(count(&p), 0);
}

#[test]
fn a_failure_page_has_to_show_what_happened() {
	let mut p = helper();
	let layout = |text: &str| -> li_model::Layout {
		serde_json::from_value(serde_json::json!({
			"version": 1, "id": "failed", "root": { "kind": "window", "children": [
				{ "kind": "text", "props": { "text": text } }
			] }
		}))
		.unwrap()
	};
	p.layouts.insert("failed".into(), layout("Oh no"));
	assert!(codes(&p).contains(&"failure-page-without-message"));
	p.layouts
		.insert("failed".into(), layout("Oh no. {failure.message}"));
	assert!(!codes(&p).contains(&"failure-page-without-message"));
}

#[test]
fn a_folder_to_delete_needs_a_plain_path_and_a_box_to_ask_with() {
	let mut p = helper();
	let folder = |path: &str| li_model::DataFolder {
		name: "Settings".into(),
		path: path.into(),
	};
	p.installer.uninstall.data = vec![folder("{config}/../elsewhere")];
	assert!(codes(&p).contains(&"data-path-refused"));
	p.installer.uninstall.data = vec![folder("{config}/sample")];
	assert!(!codes(&p).contains(&"data-path-refused"));
	assert!(codes(&p).contains(&"data-box-missing"));
	let layout = serde_json::from_value(serde_json::json!({
		"version": 1, "id": "confirm", "root": { "kind": "window", "children": [
			{ "kind": "checklist", "bind": "uninstall.data" }
		] }
	}))
	.unwrap();
	p.layouts.insert("confirm".into(), layout);
	assert!(!codes(&p).contains(&"data-box-missing"));
}

#[test]
fn the_helper_fixture_is_clean() {
	assert!(check(&helper()).is_empty());
}

#[test]
fn a_program_to_run_needs_the_run_capability() {
	let mut p = helper();
	p.installer.capabilities.clear();
	assert_eq!(codes(&p), ["run-undeclared"]);
	p.installer.capabilities = vec!["run".into(), "teleport".into()];
	assert_eq!(codes(&p), ["unknown-capability"]);
}

#[test]
fn shortcut_places_and_the_retro_runtimes_that_cannot_use_the_new_ones() {
	let mut p = helper();
	p.components.components[0].shortcut[0].place = "taskbar".into();
	assert_eq!(codes(&p), ["unknown-shortcut-place"]);
	let mut p = helper();
	// DOS and Windows 3.1 have no startup place, no shortcut arguments and no program to run.
	for (id, renderer) in [("dos-x86", "tui-retro"), ("win16-x86", "win16")] {
		p.installer.targets.push(li_model::Target {
			id: id.into(),
			renderer: renderer.into(),
			theme: None,
			outputs: vec![],
			win32: None,
			window: None,
			fallback: None,
		});
	}
	let found: Vec<_> = codes(&p)
		.into_iter()
		.filter(|c| *c != "missing-source")
		.collect();
	// One finding per target for the startup shortcut and the program to run, and one for each of
	// the two shortcuts that carry arguments.
	for (want, n) in [
		("startup-unsupported", 2),
		("shortcut-args-unsupported", 4),
		("uninstall-pre-unsupported", 2),
	] {
		assert_eq!(
			found.iter().filter(|c| **c == want).count(),
			n,
			"{want}: {found:?}"
		);
	}
	assert_eq!(found.len(), 8, "{found:?}");
}

#[test]
fn the_windows_95_runtime_runs_only_a_program_of_the_product() {
	let mut p = helper();
	p.installer.targets.push(li_model::Target {
		id: "windows-x86".into(),
		renderer: "win32-classic".into(),
		theme: None,
		outputs: vec![],
		win32: None,
		window: None,
		fallback: None,
	});
	p.installer.uninstall.pre[0].run = "{system}/TASKKILL.EXE".into();
	let found: Vec<_> = codes(&p)
		.into_iter()
		.filter(|c| *c != "missing-source")
		.collect();
	assert_eq!(found, ["uninstall-pre-outside-install"]);
}
