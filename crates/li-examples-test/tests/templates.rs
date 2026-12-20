// Every starter project template, made with its defaults and with each target choice: checked,
// previewed on every target and compiled for every retro target.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use li_cli::check::{DefaultChecker, EngineChecker, ProjectChecker, check_project};
use li_cli::preview::{Only, PreviewOptions, preview};
use li_cli::{EnginePlanner, Severity, project};
use li_render_tui::Look;
use li_retro_build::{compile, compile_win16, compile_win32};
use li_template::{ApplyOptions, Catalog, Kind, Params, Template, Value, apply};

/// The starter set, in the order the gallery lists it.
const STARTERS: &[&str] = &["neutral", "windows-wizard", "dos", "game", "tauri-app"];

/// Which project template carries each bundled look, and the theme template made from it.
const LOOKS: &[(&str, &str)] = &[
	("neutral", "neutral"),
	("classic-wizard", "windows-wizard"),
	("dos-blue", "dos"),
	("modern", "game"),
];

/// What `scripts/sync-theme-templates.sh` makes of one file of a project template's theme folder:
/// the id and name become parameters, `{{product.name}}` becomes the runtime bind, and the game's
/// Modern look loses its sound-card page and three phrases about "the game".
fn as_theme_template(theme: &str, path: &str, bytes: &[u8]) -> Option<Vec<u8>> {
	if theme == "modern" && path == "layouts/sound-card.layout.json" {
		return None;
	}
	if path.ends_with(".layout.json") {
		let mut text = String::from_utf8(bytes.to_vec())
			.unwrap()
			.replace("{{product.name}}", "{product.name}");
		if theme == "modern" {
			text = text
				.replace("install the game on", "install {product.name} on")
				.replace("The game is required", "{product.name} is required")
				.replace("Your saved games and settings", "Your settings");
		}
		return Some(text.into_bytes());
	}
	if path == "theme.toml" {
		let text = String::from_utf8(bytes.to_vec()).unwrap();
		let text: Vec<String> = text
			.lines()
			.map(|line| {
				if line.starts_with("id ") {
					"id        = \"{{theme.id}}\"".to_owned()
				} else if line.starts_with("name ") {
					"name      = \"{{theme.name}}\"".to_owned()
				} else {
					line.to_owned()
				}
			})
			.collect();
		return Some((text.join("\n") + "\n").into_bytes());
	}
	Some(bytes.to_vec())
}

#[test]
fn theme_templates_match_their_project_templates() {
	let catalog = catalog();
	let themes: Vec<&str> = catalog
		.list()
		.iter()
		.filter(|t| t.kind == Kind::Theme)
		.map(|t| t.id.as_str())
		.collect();
	assert_eq!(themes, ["classic-wizard", "dos-blue", "modern", "neutral"]);
	for (theme_id, project_id) in LOOKS {
		let theme = catalog.get(Kind::Theme, theme_id).unwrap();
		let project = catalog.get(Kind::Project, project_id).unwrap();
		let prefix = format!("files/themes/{theme_id}/");
		let expected: BTreeMap<String, Vec<u8>> = project
			.files
			.iter()
			.filter_map(|f| {
				let path = f.path.strip_prefix(&prefix)?;
				let bytes = as_theme_template(theme_id, path, &f.bytes)?;
				Some((format!("files/{path}"), bytes))
			})
			.collect();
		let actual: BTreeMap<String, Vec<u8>> = theme
			.files
			.iter()
			.map(|f| (f.path.clone(), f.bytes.clone()))
			.collect();
		let expected_paths: Vec<_> = expected.keys().collect();
		let actual_paths: Vec<_> = actual.keys().collect();
		assert_eq!(
			actual_paths, expected_paths,
			"{theme_id} differs from {project_id}; run scripts/sync-theme-templates.sh"
		);
		for (path, bytes) in &expected {
			assert!(
				actual[path] == *bytes,
				"{theme_id}/{path} differs from {project_id}; run scripts/sync-theme-templates.sh"
			);
		}
		assert_eq!(
			theme
				.params
				.iter()
				.map(|p| p.id.as_str())
				.collect::<Vec<_>>(),
			Vec::<&str>::new()
		);
	}
}

#[test]
fn the_classic_wizard_theme_template_carries_its_side_picture() {
	let catalog = catalog();
	let theme = catalog.get(Kind::Theme, "classic-wizard").unwrap();
	let bmp = theme
		.files
		.iter()
		.find(|f| f.path == "files/side.bmp")
		.unwrap();
	let side = li_retro::side::Side::parse(&bmp.bytes).unwrap();
	assert_eq!((side.width, side.height, side.bit_count), (164, 328, 8));
}

fn catalog() -> Catalog {
	let catalog = Catalog::bundled();
	assert!(catalog.problems().is_empty(), "{:?}", catalog.problems());
	catalog
}

fn projects(catalog: &Catalog) -> Vec<&Template> {
	catalog
		.list()
		.iter()
		.filter(|t| t.kind == Kind::Project)
		.collect()
}

/// The answers to try: the defaults, then each choice of a multiple-choice parameter alone, then
/// all of its choices together.
fn answer_sets(template: &Template) -> Vec<(String, Vec<(String, Value)>)> {
	let mut sets = vec![("defaults".to_owned(), Vec::new())];
	for param in template.params.iter().filter(|p| p.multi) {
		for choice in &param.choices {
			sets.push((
				format!("{}={choice}", param.id),
				vec![(param.id.clone(), Value::List(vec![choice.clone()]))],
			));
		}
		sets.push((
			format!("{}=all", param.id),
			vec![(param.id.clone(), Value::List(param.choices.clone()))],
		));
	}
	sets
}

fn make(template: &Template, answers: &[(String, Value)], root: &Path) {
	let mut given: BTreeMap<String, Value> = [
		("product.id", "hq.test.sample"),
		("product.name", "Sample Product"),
		("product.publisher", "Test Publisher"),
	]
	.into_iter()
	.map(|(k, v)| (k.to_owned(), Value::Text(v.to_owned())))
	.collect();
	given.extend(answers.iter().cloned());
	let params = Params::resolve(template, given).expect("the answers fit the template");
	apply(
		template,
		&params,
		&root.join("installer"),
		&ApplyOptions::default(),
	)
	.expect("the template applies");
}

/// Writes a small file for every source a component names, so the preview and the compiler have a
/// payload to read. `*` becomes `A`.
fn write_payload(project: &li_engine::Project) {
	for target in &project.installer.targets {
		for component in &project.components.components {
			if !component.applies_to(&target.id) {
				continue;
			}
			for rule in &component.files {
				let from = rule.from.replace("{target}", &target.id).replace('*', "A");
				let path = project.dir.join(from);
				fs::create_dir_all(path.parent().unwrap()).unwrap();
				fs::write(path, b"payload").unwrap();
			}
		}
	}
}

#[test]
fn the_starter_set_is_bundled() {
	let catalog = catalog();
	let ids: Vec<&str> = projects(&catalog).iter().map(|t| t.id.as_str()).collect();
	for id in STARTERS {
		assert!(ids.contains(id), "missing the {id} template: {ids:?}");
	}
}

#[test]
fn every_template_checks_previews_and_compiles() {
	let catalog = catalog();
	let checkers: [&dyn ProjectChecker; 2] = [&DefaultChecker, &EngineChecker];
	for template in projects(&catalog) {
		for (label, answers) in answer_sets(template) {
			let what = format!("{} ({label})", template.id);
			let dir = tempfile::tempdir().unwrap();
			make(template, &answers, dir.path());
			let project = project::load(dir.path()).unwrap_or_else(|e| panic!("{what}: {e}"));

			let report = check_project(&project, &[], &checkers);
			let errors: Vec<_> = report
				.diagnostics
				.iter()
				.filter(|d| d.severity == Severity::Error)
				.collect();
			assert!(errors.is_empty(), "{what}: {errors:?}");

			write_payload(&project);
			assert!(!project.installer.targets.is_empty(), "{what}: no targets");
			for target in &project.installer.targets {
				for flow in project.flows.keys() {
					let options = PreviewOptions {
						flow: flow.clone(),
						only: Only::All,
						look: Look::Retro,
						width: 80,
						height: 25,
						json: false,
					};
					let shown = preview(&project, target, &EnginePlanner, &options)
						.unwrap_or_else(|e| panic!("{what}: preview {} {flow}: {e}", target.id));
					assert!(
						!shown.contains("not found)"),
						"{what}: {} {flow} names a missing layout:\n{shown}",
						target.id
					);
				}
				let built = match target.renderer.as_str() {
					"tui-retro" => Some(compile(&project, &target.id, "1.0.0")),
					"win16" => Some(compile_win16(&project, &target.id, "1.0.0")),
					"win32-classic" => Some(compile_win32(&project, &target.id, "1.0.0")),
					_ => None,
				};
				if let Some(built) = built {
					let built = built.unwrap_or_else(|e| panic!("{what}: {}: {e}", target.id));
					built
						.lpk()
						.unwrap_or_else(|e| panic!("{what}: {} pack: {e}", target.id));
				}
			}
		}
	}
}

#[test]
fn no_template_carries_an_example_s_own_words() {
	let catalog = catalog();
	for template in projects(&catalog) {
		for file in &template.files {
			let Ok(text) = std::str::from_utf8(&file.bytes) else {
				continue;
			};
			for word in ["Fizz", "Plume", "Helper Sample", "Episode One", "colony"] {
				assert!(
					!text.contains(word),
					"{}: {} mentions {word}",
					template.id,
					file.path
				);
			}
		}
	}
}

#[test]
fn a_gallery_thumbnail_names_a_real_step() {
	let catalog = catalog();
	for template in projects(&catalog) {
		let file = template
			.files
			.iter()
			.find(|f| f.path == "preview.json")
			.unwrap_or_else(|| panic!("{} has no preview.json", template.id));
		let want: serde_json::Value = serde_json::from_slice(&file.bytes).unwrap();
		let dir = tempfile::tempdir().unwrap();
		make(template, &[], dir.path());
		let project = project::load(dir.path()).unwrap();
		let flow = project
			.flows
			.get(want["flow"].as_str().unwrap())
			.unwrap_or_else(|| panic!("{}: no such flow", template.id));
		assert!(
			flow.step(want["step"].as_str().unwrap()).is_some(),
			"{}: no such step",
			template.id
		);
		assert!(
			project.target(want["target"].as_str().unwrap()).is_some(),
			"{}: the default targets lack the preview target",
			template.id
		);
	}
}

#[test]
fn the_windows_wizard_carries_its_side_picture() {
	let catalog = catalog();
	let template = catalog.get(Kind::Project, "windows-wizard").unwrap();
	let dir = tempfile::tempdir().unwrap();
	make(template, &[], dir.path());
	let project = project::load(dir.path()).unwrap();
	let target = project.target("windows-x86").unwrap();
	let bytes = li_retro_build::side_image(&project, target).unwrap();
	let side = li_retro::side::Side::parse(&bytes).unwrap();
	assert_eq!((side.width, side.height, side.bit_count), (164, 328, 8));
}

#[test]
fn the_windows_wizard_asks_for_the_automatic_look() {
	let catalog = catalog();
	let template = catalog.get(Kind::Project, "windows-wizard").unwrap();
	let dir = tempfile::tempdir().unwrap();
	make(template, &[], dir.path());
	let project = project::load(dir.path()).unwrap();
	let target = project.target("windows-x86").unwrap();
	assert_eq!(target.win32.map(|w| w.look), Some(li_model::Look::Auto));
	// The neutral scaffold writes no runtime table at all.
	let neutral = catalog.get(Kind::Project, "neutral").unwrap();
	let dir = tempfile::tempdir().unwrap();
	make(neutral, &[], dir.path());
	let text = std::fs::read_to_string(dir.path().join("installer/installer.toml")).unwrap();
	assert!(!text.contains("[target.win") && !text.contains("fallback"));
}

#[test]
fn the_game_asks_about_sound_only_on_the_old_runtimes() {
	let catalog = catalog();
	let template = catalog.get(Kind::Project, "game").unwrap();
	let dir = tempfile::tempdir().unwrap();
	make(template, &[], dir.path());
	let project = project::load(dir.path()).unwrap();
	let step = project.flows["install"].step("sound-card").unwrap();
	assert_eq!(step.on_enter.as_deref(), Some("builtin:detect-sound"));
	assert!(step.when.as_deref().unwrap().contains("tui-retro"));
	for flow in ["install", "launch", "uninstall"] {
		assert!(project.flows.contains_key(flow), "game lacks {flow}");
	}
}

#[test]
fn the_dos_template_uses_only_built_ins() {
	let catalog = catalog();
	let template = catalog.get(Kind::Project, "dos").unwrap();
	assert!(
		!template.files.iter().any(|f| f.path.contains("scripts/")),
		"the DOS runtime has no Lua"
	);
	let dir = tempfile::tempdir().unwrap();
	make(template, &[], dir.path());
	let project = project::load(dir.path()).unwrap();
	for flow in project.flows.values() {
		for step in &flow.steps {
			if let Some(hook) = &step.on_enter {
				assert!(hook.starts_with("builtin:"), "{}: {hook}", step.id);
			}
		}
	}
}

/// Every file of every bundled template, project, page and theme, with its text.
fn bundled_text(catalog: &Catalog) -> Vec<(String, String, String)> {
	let mut all = Vec::new();
	for template in catalog.list() {
		for file in &template.files {
			if let Ok(text) = std::str::from_utf8(&file.bytes) {
				all.push((template.id.clone(), file.path.clone(), text.to_owned()));
			}
		}
	}
	all
}

#[test]
fn no_bundled_template_says_another_product_s_name() {
	let catalog = catalog();
	for (template, path, text) in bundled_text(&catalog) {
		assert!(
			!text.contains("Neutral Sample"),
			"{template}: {path} names the neutral example's product"
		);
	}
}

#[test]
fn an_uninstall_flow_ends_on_a_page_of_its_own() {
	let catalog = catalog();
	for template in projects(&catalog) {
		let dir = tempfile::tempdir().unwrap();
		make(template, &[], dir.path());
		let project = project::load(dir.path()).unwrap();
		let Some(uninstall) = project.flows.get("uninstall") else {
			continue;
		};
		let finish_layout = |flow: &li_model::Flow| {
			flow.steps
				.iter()
				.find(|s| s.kind == li_model::StepType::Finish)
				.and_then(|s| s.layout.clone())
		};
		let removed = finish_layout(uninstall);
		assert_eq!(removed.as_deref(), Some("removed"), "{}", template.id);
		assert_ne!(removed, finish_layout(&project.flows["install"]));
	}
}

#[test]
fn a_stand_in_licence_carries_its_marker_and_the_product_s_name() {
	let catalog = catalog();
	for template in projects(&catalog) {
		let Some(licence) = template
			.files
			.iter()
			.find(|f| f.path == "files/LICENCE.TXT")
		else {
			continue;
		};
		let text = std::str::from_utf8(&licence.bytes).unwrap();
		assert!(
			text.contains("This file is a stand-in."),
			"{}: the marker line is gone",
			template.id
		);
		assert!(
			text.starts_with("{{product.name}} licence"),
			"{}",
			template.id
		);
	}
}

/// Installs the template's Windows project, then runs its uninstaller from the kept project on
/// the host simulator, and returns the window that was scripted for the uninstall.
fn uninstalled_windows_project(template_id: &str) -> li_retro::sim::ScriptGui {
	use li_retro::app;
	use li_retro::sim::{GuiOp, HostPlatform, ScriptGui};
	let catalog = catalog();
	let template = catalog.get(Kind::Project, template_id).unwrap();
	let dir = tempfile::tempdir().unwrap();
	make(template, &[], dir.path());
	let project = li_engine::Project::load(dir.path()).unwrap();
	write_payload(&project);
	let compiled = compile_win32(&project, "windows-x86", "1.0.0").unwrap();
	let root = tempfile::tempdir().unwrap();
	fs::create_dir_all(root.path().join("Program Files")).unwrap();
	let mut gui = ScriptGui::new();
	gui.on(
		"licence",
		vec![GuiOp::Choose("licence.accepted".into(), "yes".into())],
	);
	let mut setup = HostPlatform::new(root.path(), compiled.lpk().unwrap());
	setup.native = true;
	setup.gui = Some(gui);
	assert_eq!(app::run(&mut setup, ""), 0);
	let installed = "C:\\Program Files\\Sample Product";
	let kept = fs::read(setup.host(&format!("{installed}\\UNINST.DAT"))).unwrap();
	let mut remover = HostPlatform::new(root.path(), Vec::new());
	remover.native = true;
	remover.gui = Some(ScriptGui::new());
	remover.kept_project = Some(kept);
	remover.registry = setup.registry.clone();
	assert_eq!(app::run(&mut remover, &format!("/U \"{installed}\"")), 0);
	remover.gui.take().unwrap()
}

#[test]
fn a_template_s_uninstaller_names_the_product_and_ends_on_step_2_of_2() {
	{
		let id = "windows-wizard";
		let gui = uninstalled_windows_project(id);
		let page = |step: &str| gui.pages.iter().find(|(s, _, _)| s == step).unwrap();
		let (_, title, text) = page("confirm");
		assert!(title.contains("Sample Product"), "{id}: {title}");
		assert!(
			text.iter().any(|t| t == "Remove Sample Product?"),
			"{id}: {text:?}"
		);
		let (_, _, text) = page("done");
		assert!(
			text.iter()
				.any(|t| t.contains("Sample Product has been removed")),
			"{id}: {text:?}"
		);
		assert!(
			!text
				.iter()
				.any(|t| t.contains("Launch") || t.contains("installing")),
			"{id}: {text:?}"
		);
		let numbers: Vec<_> = gui
			.numbers
			.iter()
			.map(|(s, n, t)| (s.as_str(), *n, *t))
			.collect();
		assert_eq!(numbers, [("confirm", 1, 2), ("done", 2, 2)], "{id}");
	}
}
