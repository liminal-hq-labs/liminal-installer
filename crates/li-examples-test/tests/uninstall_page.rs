// Every shipped example and template shows an uninstall that reads as one: its progress page says the
// product is being removed and its last page that it was, in the base layouts and every theme's own.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::collections::BTreeMap;
use std::fs;

use li_engine::Project;
use li_examples_test::{examples_root, uninstall_page_problems, uninstall_progress_problems};
use li_model::{Flow, Layout, StepType};
use li_template::{ApplyOptions, Catalog, Kind, Params, Value, apply};

fn step_of(flow: &Flow, kind: StepType) -> (&str, &str) {
	let step = flow
		.steps
		.iter()
		.find(|s| s.kind == kind)
		.expect("a step of this kind");
	let layout = step.layout.as_deref().expect("a step with a layout");
	(&step.id, layout)
}

/// What is wrong with the uninstall's progress and last pages of `project`.
fn problems(name: &str, project: &Project) -> Vec<String> {
	let mut out = finish_problems(name, project);
	out.extend(progress_problems(name, project));
	out
}

/// The progress page as each renderer draws it: the page itself, then each theme's page (the
/// project's where the theme has none) inside the theme's stage, which shows its own parts on it.
fn progress_problems(name: &str, project: &Project) -> Vec<String> {
	let (step, id) = step_of(&project.flows["uninstall"], StepType::Commit);
	let (_, install) = step_of(&project.flows["install"], StepType::Commit);
	let Some(base) = project.layouts.get(id) else {
		return vec![format!("{name}: no layout `{id}`")];
	};
	let mut out: Vec<String> = uninstall_progress_problems(base)
		.into_iter()
		.map(|p| format!("{name}: `{id}` (base) {p}"))
		.collect();
	for (theme, data) in &project.themes {
		if data.layouts.contains_key(install) && !data.layouts.contains_key(id) {
			out.push(format!("{name}: theme {theme} has no `{id}` of its own"));
		}
		let page = data.layouts.get(id).unwrap_or(base);
		let drawn = match data.layouts.get("stage") {
			Some(stage) => Layout::composed(stage, page, step, "commit"),
			None => page.clone(),
		};
		out.extend(
			uninstall_progress_problems(&drawn)
				.into_iter()
				.map(|p| format!("{name}: `{id}` (theme {theme}) {p}")),
		);
	}
	out
}

/// What is wrong with the uninstall's last page of `project`, in every variant a renderer can draw.
fn finish_problems(name: &str, project: &Project) -> Vec<String> {
	let (_, id) = step_of(&project.flows["uninstall"], StepType::Finish);
	let base = project.layouts.get(id).map(|l| ("base".to_owned(), l));
	let themed = project
		.themes
		.iter()
		.filter_map(|(theme, data)| data.layouts.get(id).map(|l| (format!("theme {theme}"), l)));
	// A theme that draws the install's last page itself also draws the uninstall's.
	let (_, install) = step_of(&project.flows["install"], StepType::Finish);
	let mut out: Vec<String> = project
		.themes
		.iter()
		.filter(|(_, data)| data.layouts.contains_key(install) && !data.layouts.contains_key(id))
		.map(|(theme, _)| format!("{name}: theme {theme} has no `{id}` of its own"))
		.collect();
	for (variant, layout) in base.into_iter().chain(themed) {
		out.extend(
			uninstall_page_problems(layout)
				.into_iter()
				.map(|p| format!("{name}: `{id}` ({variant}) {p}")),
		);
	}
	out
}

#[test]
fn every_example_shows_an_uninstall_as_an_uninstall() {
	let mut wrong = Vec::new();
	let mut seen = 0;
	for entry in fs::read_dir(examples_root()).unwrap() {
		let dir = entry.unwrap().path();
		if !dir.join("installer").is_dir() {
			continue;
		}
		let name = dir.file_name().unwrap().to_string_lossy().into_owned();
		let project = Project::load(&dir).unwrap();
		wrong.extend(problems(&name, &project));
		seen += 1;
	}
	assert!(seen >= li_examples_test::EXAMPLES.len());
	assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn every_project_template_shows_an_uninstall_as_an_uninstall() {
	let catalog = Catalog::bundled();
	let mut wrong = Vec::new();
	for template in catalog.list().iter().filter(|t| t.kind == Kind::Project) {
		let given: BTreeMap<String, Value> = [
			("product.name", "Sample Product"),
			("product.publisher", "Sample Publisher"),
			("product.id", "com.example.sample"),
		]
		.into_iter()
		.map(|(k, v)| (k.to_owned(), Value::Text(v.to_owned())))
		.collect();
		let params = Params::resolve(template, given).unwrap();
		let dir = tempfile::tempdir().unwrap();
		apply(
			template,
			&params,
			&dir.path().join("installer"),
			&ApplyOptions::default(),
		)
		.unwrap();
		let project = Project::load(dir.path()).unwrap();
		// The plain scaffold has no uninstall flow, so each renderer says it in its own words.
		if template.id == "neutral" {
			assert!(!project.flows.contains_key("uninstall"));
			continue;
		}
		wrong.extend(problems(&template.id, &project));
	}
	assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The page and theme templates a person adds to a project of their own.
#[test]
fn every_bundled_uninstall_page_is_an_uninstall_complete_page() {
	let catalog = Catalog::bundled();
	let mut wrong = Vec::new();
	let mut seen = 0;
	for template in catalog.list() {
		for file in &template.files {
			if !file.path.ends_with("removed.layout.json") {
				continue;
			}
			// A project template writes the product's name in; a bind stands for it here.
			let text = std::str::from_utf8(&file.bytes)
				.unwrap()
				.replace("{{product.name}}", "{product.name}");
			let layout: Layout = serde_json::from_str(&text).unwrap();
			wrong.extend(
				uninstall_page_problems(&layout)
					.into_iter()
					.map(|p| format!("{}: {} {p}", template.id, file.path)),
			);
			seen += 1;
		}
	}
	assert!(seen > 0);
	assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Each bundled page and theme template's uninstall progress page, inside its own stage.
#[test]
fn every_bundled_removing_page_says_it_is_removing() {
	let catalog = Catalog::bundled();
	let mut wrong = Vec::new();
	let mut seen = 0;
	for template in catalog.list() {
		let read = |file: &li_template::TemplateFile| -> Layout {
			let text = std::str::from_utf8(&file.bytes)
				.unwrap()
				.replace("{{product.name}}", "{product.name}");
			serde_json::from_str(&text).unwrap()
		};
		for file in &template.files {
			if !file.path.ends_with("removing.layout.json") {
				continue;
			}
			let stage_path = file
				.path
				.replace("removing.layout.json", "stage.layout.json");
			let page = read(file);
			let drawn = match template.files.iter().find(|f| f.path == stage_path) {
				Some(stage) => Layout::composed(&read(stage), &page, "removing", "commit"),
				None => page,
			};
			wrong.extend(
				uninstall_progress_problems(&drawn)
					.into_iter()
					.map(|p| format!("{}: {} {p}", template.id, file.path)),
			);
			seen += 1;
		}
	}
	assert!(seen > 0);
	assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
