// Every shipped example and template ends an uninstall on a page that says the product was removed,
// in the base layouts and in every theme's own.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::collections::BTreeMap;
use std::fs;

use li_engine::Project;
use li_examples_test::{examples_root, uninstall_page_problems};
use li_model::{Flow, Layout, StepType};
use li_template::{ApplyOptions, Catalog, Kind, Params, Value, apply};

fn finish_layout(flow: &Flow) -> &str {
	flow.steps
		.iter()
		.find(|s| s.kind == StepType::Finish)
		.and_then(|s| s.layout.as_deref())
		.expect("a finish step with a layout")
}

/// What is wrong with the uninstall's last page of `project`, in every variant a renderer can draw.
fn problems(name: &str, project: &Project) -> Vec<String> {
	let id = finish_layout(&project.flows["uninstall"]);
	let base = project.layouts.get(id).map(|l| ("base".to_owned(), l));
	let themed = project
		.themes
		.iter()
		.filter_map(|(theme, data)| data.layouts.get(id).map(|l| (format!("theme {theme}"), l)));
	// A theme that draws the install's last page itself also draws the uninstall's.
	let install = finish_layout(&project.flows["install"]);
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
fn every_example_ends_an_uninstall_on_an_uninstall_complete_page() {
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
fn every_project_template_ends_an_uninstall_on_an_uninstall_complete_page() {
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
