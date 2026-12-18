// Layout listing in flow order, and the binds a node of each kind can take.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The Layouts screen's two lists. [`list_layouts`] orders every layout of a project by where its
//! flow uses it, so the screen need not sort. [`list_binds`] names the state a node of one kind can
//! bind: the engine's own names first, then every other bind the project's layouts already use.

use std::collections::{BTreeMap, BTreeSet};

use li_model::{Flow, Layout, Node, STAGE_LAYOUT};
use serde::Serialize;

use crate::project::DocKey;

/// One layout of the project, with where it lives and where the active flow uses it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct LayoutEntry {
	/// The layout id the other commands take: `welcome`, or `theme/welcome` for a theme's own.
	pub id: String,
	/// The theme it belongs to, or an empty string for the project's shared `layouts/`.
	pub group: String,
	/// The id without its theme.
	pub name: String,
	/// The file, below the project's `installer/` folder.
	pub path: String,
	/// The position of the first step of the flow that shows this layout, from the flow's start.
	#[ts(optional)]
	pub step: Option<u32>,
	/// Whether this is a theme's stage, the screen around every page of the theme.
	pub stage: bool,
	/// The ids of the other layouts with the same name, in other groups.
	pub also_in: Vec<String>,
}

/// Where a suggested bind comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
#[serde(rename_all = "lowercase")]
pub enum BindOrigin {
	/// A name the engine or a renderer fills in.
	Engine,
	/// A name another layout of this project already binds.
	Project,
}

/// A bind a node of a given kind can take.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct BindSuggestion {
	pub bind: String,
	/// One line on what the bind carries, in English.
	pub description: String,
	pub origin: BindOrigin,
}

/// What a `meter` can measure, as `engine.meter.<source>`, and what the engine puts in it.
const METER_SOURCES: &[(&str, &str)] = &[
	("file", "Progress of the file being copied right now."),
	("total", "Progress across the whole package."),
	(
		"free_space",
		"Free space left on the target drive after the install.",
	),
];

/// The state names the engine and the renderers fill, by the node kinds that bind them.
const STATE_BINDS: &[(&str, &[&str], &str)] = &[
	(
		"components.selected",
		&["checklist"],
		"The ids of the components the person has ticked.",
	),
	(
		"components",
		&["checklist"],
		"The component list itself, with nothing chosen.",
	),
	(
		"finish.launch",
		&["checklist"],
		"The finish-page options that are ticked, such as launching the app.",
	),
	(
		"uninstall.options",
		&["checklist"],
		"The uninstall options that are ticked, such as keeping settings.",
	),
	(
		"install.path",
		&["path", "field"],
		"The folder to install into.",
	),
	(
		"install.scope",
		&["radio"],
		"Whether to install for the current user or the whole machine.",
	),
	(
		"licence.accepted",
		&["radio"],
		"The answer to the licence page: `yes` or `no`.",
	),
];

fn meter_bind(source: &str) -> String {
	format!("engine.meter.{source}")
}

/// The ids of the layouts a flow shows, in the order a run first reaches them. A step shows the
/// layout its `layout` names, else the one named like the step.
fn flow_layout_names(flow: &Flow) -> Vec<String> {
	let mut seen_steps = BTreeSet::new();
	let mut order: Vec<&str> = Vec::new();
	let mut stack: Vec<&str> = flow.start_id().into_iter().collect();
	while let Some(id) = stack.pop() {
		if !seen_steps.insert(id) {
			continue;
		}
		let Some(step) = flow.step(id) else { continue };
		order.push(id);
		// The branch targets are pushed last-first so the first branch is walked before `next`.
		let mut next: Vec<&str> = step.branches.iter().map(|b| b.next.as_str()).collect();
		next.extend(step.next.as_deref());
		stack.extend(next.into_iter().rev());
	}
	// A step no path reaches still belongs to the flow; it follows in file order.
	for step in &flow.steps {
		if seen_steps.insert(step.id.as_str()) {
			order.push(step.id.as_str());
		}
	}
	let mut names = Vec::new();
	for id in order {
		if let Some(step) = flow.step(id) {
			let name = step.layout.as_deref().unwrap_or(id).to_owned();
			if !names.contains(&name) {
				names.push(name);
			}
		}
	}
	names
}

/// Every layout of the project, shared ones first and then each theme's. Within a group the layouts
/// the flow uses come first, in the flow's step order, then the theme's stage, then the rest by name.
pub fn list_layouts(
	layouts: &BTreeMap<String, Layout>,
	flows: &BTreeMap<String, Flow>,
	flow_id: Option<&str>,
) -> Vec<LayoutEntry> {
	let flow = flow_id
		.and_then(|id| flows.get(id))
		.or_else(|| flows.get("install"))
		.or_else(|| flows.values().next());
	let used = flow.map(flow_layout_names).unwrap_or_default();
	let mut by_name: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
	for id in layouts.keys() {
		let name = id.split_once('/').map_or(id.as_str(), |(_, n)| n);
		by_name.entry(name).or_default().push(id);
	}
	let mut entries: Vec<LayoutEntry> = layouts
		.keys()
		.map(|id| {
			let (group, name) = id.split_once('/').unwrap_or(("", id));
			LayoutEntry {
				id: id.clone(),
				group: group.to_owned(),
				name: name.to_owned(),
				path: DocKey::Layout(id.clone()).relative_path(),
				step: used.iter().position(|n| n == name).map(|i| i as u32),
				stage: name == STAGE_LAYOUT,
				also_in: by_name[name]
					.iter()
					.filter(|other| **other != id)
					.map(|other| (*other).to_owned())
					.collect(),
			}
		})
		.collect();
	entries.sort_by(|a, b| {
		// Shared first, then themes by name; then used, stage, unused.
		let rank = |e: &LayoutEntry| match (e.step, e.stage) {
			(Some(i), _) => (0, i),
			(None, true) => (1, 0),
			(None, false) => (2, 0),
		};
		(a.group.is_empty(), &a.group)
			.cmp(&(b.group.is_empty(), &b.group))
			.reverse()
			.then(rank(a).cmp(&rank(b)))
			.then(a.name.cmp(&b.name))
	});
	entries
}

fn collect_binds<'a>(node: &'a Node, out: &mut Vec<(&'a str, &'a str)>) {
	if let Some(bind) = node.bind.as_deref().filter(|b| !b.is_empty()) {
		out.push((node.kind.as_str(), bind));
	}
	for child in node.children.iter().chain(node.overrides.values()) {
		collect_binds(child, out);
	}
}

fn project_binds(layouts: &BTreeMap<String, Layout>, kind: &str) -> BTreeMap<String, String> {
	let mut found: BTreeMap<String, String> = BTreeMap::new();
	for (id, layout) in layouts {
		let mut binds = Vec::new();
		collect_binds(&layout.root, &mut binds);
		for (bind_kind, bind) in binds {
			if bind_kind == kind && !bind.starts_with("engine.meter.") {
				found
					.entry(bind.to_owned())
					.or_insert_with(|| format!("Already bound by the `{id}` layout."));
			}
		}
	}
	found
}

/// The layout a target draws for a page, and the stage around it: the ids the other commands take.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct LayoutChoice {
	/// The page's layout: the theme's own, else the nearest theme on its `fallback` chain, else the
	/// project's shared one.
	pub id: String,
	/// The stage of the first theme on the chain that has one, when the page is not a stage itself.
	#[ts(optional)]
	pub stage: Option<String>,
	/// The theme the page layout came from, or `None` when it is the shared one.
	#[ts(optional)]
	pub theme: Option<String>,
}

/// Finds the layout `name` for the target with `target_theme` as the engine does
/// (`Project::layout_for`, `Project::stage_for`): the theme's own, then its fallbacks that the
/// project has, then the shared layout. `None` when no layout of that name is on the chain.
pub fn choose_layout(
	layouts: &BTreeMap<String, Layout>,
	themes: &BTreeMap<String, li_model::ThemeFile>,
	target_theme: Option<&str>,
	name: &str,
) -> Option<LayoutChoice> {
	let chain = |layout_name: &str| -> Option<String> {
		let mut next = target_theme;
		let mut seen: Vec<&str> = Vec::new();
		while let Some(id) = next {
			if seen.contains(&id) {
				break;
			}
			seen.push(id);
			let Some(theme) = themes.get(id) else { break };
			let key = format!("{id}/{layout_name}");
			if layouts.contains_key(&key) {
				return Some(key);
			}
			next = theme.theme.fallback.as_deref();
		}
		None
	};
	let (id, theme) = match chain(name) {
		Some(key) => {
			let theme = key.split_once('/').map(|(t, _)| t.to_owned());
			(key, theme)
		}
		None if layouts.contains_key(name) => (name.to_owned(), None),
		None => return None,
	};
	let stage = if name == STAGE_LAYOUT {
		None
	} else {
		chain(STAGE_LAYOUT)
	};
	Some(LayoutChoice { id, stage, theme })
}

/// The binds a node of `kind` can take: the engine's names for it, then the project's own.
pub fn list_binds(layouts: &BTreeMap<String, Layout>, kind: &str) -> Vec<BindSuggestion> {
	let mut out: Vec<BindSuggestion> = Vec::new();
	match kind {
		"meter" | "progress" => {
			for (source, description) in METER_SOURCES {
				out.push(BindSuggestion {
					bind: meter_bind(source),
					description: (*description).to_owned(),
					origin: BindOrigin::Engine,
				});
			}
		}
		_ => {
			for (bind, kinds, description) in STATE_BINDS {
				if kinds.contains(&kind) {
					out.push(BindSuggestion {
						bind: (*bind).to_owned(),
						description: (*description).to_owned(),
						origin: BindOrigin::Engine,
					});
				}
			}
		}
	}
	if matches!(kind, "checklist" | "radio" | "field" | "path") {
		for (bind, description) in project_binds(layouts, kind) {
			if !out.iter().any(|s| s.bind == bind) {
				out.push(BindSuggestion {
					bind,
					description,
					origin: BindOrigin::Project,
				});
			}
		}
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;
	use serde_json::json;

	fn flow(steps: serde_json::Value) -> Flow {
		serde_json::from_value(json!({ "version": 1, "id": "install", "steps": steps })).unwrap()
	}

	fn layout(id: &str, root: serde_json::Value) -> Layout {
		serde_json::from_value(json!({ "version": 1, "id": id, "root": root })).unwrap()
	}

	type Fixture = (BTreeMap<String, Layout>, BTreeMap<String, Flow>);

	fn project() -> Fixture {
		let mut flows = BTreeMap::new();
		flows.insert(
			"install".into(),
			flow(json!([
				{ "id": "welcome", "type": "page", "next": "folder" },
				{ "id": "folder", "type": "page", "layout": "where", "next": "copying" },
				{ "id": "copying", "type": "commit", "next": "done" },
				{ "id": "done", "type": "finish" }
			])),
		);
		let mut layouts = BTreeMap::new();
		for id in [
			"zebra",
			"done",
			"where",
			"welcome",
			"copying",
			"fizz/stage",
			"fizz/done",
		] {
			layouts.insert(id.into(), layout(id, json!({ "kind": "dialog" })));
		}
		(layouts, flows)
	}

	#[test]
	fn layouts_follow_the_flows_step_order_and_unused_ones_come_last() {
		let listed = {
			let (l, f) = project();
			list_layouts(&l, &f, Some("install"))
		};
		let ids: Vec<&str> = listed.iter().map(|e| e.id.as_str()).collect();
		assert_eq!(
			ids,
			[
				"welcome",
				"where",
				"copying",
				"done",
				"zebra",
				"fizz/done",
				"fizz/stage"
			]
		);
		assert_eq!(listed[0].step, Some(0));
		assert_eq!(listed[1].step, Some(1));
		assert_eq!(listed[4].step, None);
		assert!(listed[6].stage);
	}

	#[test]
	fn a_listing_names_the_file_and_the_other_groups_with_the_same_name() {
		let listed = {
			let (l, f) = project();
			list_layouts(&l, &f, None)
		};
		let shared = listed.iter().find(|e| e.id == "done").unwrap();
		assert_eq!(shared.path, "layouts/done.layout.json");
		assert_eq!(shared.also_in, ["fizz/done"]);
		let themed = listed.iter().find(|e| e.id == "fizz/done").unwrap();
		assert_eq!(themed.path, "themes/fizz/layouts/done.layout.json");
		assert_eq!(themed.group, "fizz");
		assert_eq!(themed.step, Some(3));
		assert!(
			listed
				.iter()
				.find(|e| e.id == "zebra")
				.unwrap()
				.also_in
				.is_empty()
		);
	}

	#[test]
	fn a_branch_is_walked_before_the_step_after_it() {
		let (_l, mut flows) = project();
		flows.insert(
			"install".into(),
			flow(json!([
				{ "id": "welcome", "type": "branch", "branches": [{ "when": "true", "next": "b" }], "next": "a" },
				{ "id": "a", "type": "page", "next": "done" },
				{ "id": "b", "type": "page", "next": "done" },
				{ "id": "done", "type": "finish" }
			])),
		);
		let used = flow_layout_names(&flows["install"]);
		assert_eq!(used, ["welcome", "b", "done", "a"]);
	}

	#[test]
	fn a_meter_offers_the_three_engine_sources() {
		let binds = list_binds(&project().0, "meter");
		let names: Vec<&str> = binds.iter().map(|b| b.bind.as_str()).collect();
		assert_eq!(
			names,
			[
				"engine.meter.file",
				"engine.meter.total",
				"engine.meter.free_space"
			]
		);
		assert!(binds.iter().all(|b| b.origin == BindOrigin::Engine));
	}

	#[test]
	fn a_checklist_offers_components_and_the_projects_own_binds() {
		let (mut layouts, _f) = project();
		layouts.insert(
			"extras".into(),
			layout(
				"extras",
				json!({ "kind": "dialog", "children": [
					{ "kind": "checklist", "bind": "my.extras" },
					{ "kind": "checklist", "bind": "components.selected" },
					{ "kind": "field", "bind": "user.name" }
				] }),
			),
		);
		let binds = list_binds(&layouts, "checklist");
		let names: Vec<&str> = binds.iter().map(|b| b.bind.as_str()).collect();
		assert!(names.starts_with(&["components.selected", "components"]));
		assert!(names.contains(&"my.extras"));
		assert!(!names.contains(&"user.name"));
		assert_eq!(
			names
				.iter()
				.filter(|n| **n == "components.selected")
				.count(),
			1
		);
		let own = binds.iter().find(|b| b.bind == "my.extras").unwrap();
		assert_eq!(own.origin, BindOrigin::Project);
		assert!(own.description.contains("extras"));
	}

	#[test]
	fn field_path_and_radio_offer_the_state_the_engine_fills() {
		let p = project().0;
		let path = list_binds(&p, "path");
		assert_eq!(path[0].bind, "install.path");
		let radio: Vec<String> = list_binds(&p, "radio")
			.into_iter()
			.map(|b| b.bind)
			.collect();
		assert_eq!(radio, ["install.scope", "licence.accepted"]);
		assert!(list_binds(&p, "text").is_empty());
	}

	fn theme(id: &str, fallback: Option<&str>) -> (String, li_model::ThemeFile) {
		let fallback = fallback.map_or(String::new(), |f| format!("fallback = \"{f}\"\n"));
		let text =
			format!("[theme]\nid = \"{id}\"\nname = \"{id}\"\nrenderers = [\"win16\"]\n{fallback}");
		(id.to_owned(), toml::from_str(&text).unwrap())
	}

	#[test]
	fn a_target_draws_its_theme_layout_then_the_fallback_chain_then_the_shared_one() {
		let (mut layouts, _) = project();
		for id in [
			"classic/welcome",
			"classic/stage",
			"base/where",
			"base/stage",
		] {
			let name = id.split_once('/').unwrap().1;
			layouts.insert(
				id.to_owned(),
				layout(id, json!({ "kind": "text", "props": { "text": name } })),
			);
		}
		let themes: BTreeMap<_, _> = [theme("classic", Some("base")), theme("base", None)].into();
		let pick = |theme: Option<&str>, name: &str| choose_layout(&layouts, &themes, theme, name);
		// The theme's own layout, with its own stage.
		let own = pick(Some("classic"), "welcome").unwrap();
		assert_eq!(own.id, "classic/welcome");
		assert_eq!(own.theme.as_deref(), Some("classic"));
		assert_eq!(own.stage.as_deref(), Some("classic/stage"));
		// One the theme lacks comes from its fallback.
		assert_eq!(pick(Some("classic"), "where").unwrap().id, "base/where");
		// One no theme has is the shared layout; the stage still comes from the chain.
		let shared = pick(Some("classic"), "done").unwrap();
		assert_eq!((shared.id.as_str(), shared.theme), ("done", None));
		assert_eq!(shared.stage.as_deref(), Some("classic/stage"));
		// No theme at all: the shared layout and no stage.
		let bare = pick(None, "welcome").unwrap();
		assert_eq!((bare.id.as_str(), bare.stage), ("welcome", None));
		assert!(pick(Some("classic"), "missing").is_none());
		// The stage itself has no stage around it.
		assert_eq!(pick(Some("classic"), "stage").unwrap().stage, None);
	}
}
