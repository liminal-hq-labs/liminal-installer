// The screens the runner makes itself: work with no flow, the end of a run and an error.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Each is a layout tree like any page's, inside the theme's stage when it has one, so the view
//! draws it in the theme's look with the same keys.

use std::collections::BTreeMap;

use li_model::Node;
use li_render_web::{PageKind, PageView, RunComponent, RunInfo, RunMode, RunProduct, RunWindow};
use serde_json::{Map, Value, json};

use crate::words;

/// Which screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Screen {
	/// The work of a run with no flow, with its progress and Cancel.
	Working,
	/// The work is done, and no page of the flow said so.
	Done,
	/// The run failed, with why.
	Failed(String),
}

/// The run to describe a failure by when it stopped before saying anything about itself.
pub fn unknown_run(mode: RunMode) -> RunInfo {
	RunInfo {
		mode,
		product: RunProduct {
			id: "liminal-setup".into(),
			name: "Setup".into(),
			publisher: String::new(),
			version: String::new(),
		},
		target: String::new(),
		renderer: "canvas".into(),
		theme: None,
		look: "neutral".into(),
		window: RunWindow::sized(680, 480),
		install_dir: String::new(),
		components: Vec::<RunComponent>::new(),
		stage: None,
	}
}

fn node(value: Value) -> Node {
	serde_json::from_value(value).expect("a screen is a layout tree")
}

/// The page for `screen` of the run `info` describes.
pub fn page(screen: &Screen, info: &RunInfo) -> PageView {
	let name = &info.product.name;
	let (step, heading, body) = match screen {
		Screen::Working => (
			"working",
			words::working(info.mode, name),
			words::WORKING_BODY.to_string(),
		),
		Screen::Done => (
			"done",
			words::done(info.mode, name),
			words::DONE_BODY.to_string(),
		),
		Screen::Failed(message) => (
			"failed",
			words::FAILED_TITLE.to_string(),
			words::failed(message),
		),
	};
	let mut content = vec![
		json!({ "kind": "text", "props": { "role": "heading", "text": heading } }),
		json!({ "kind": "text", "props": { "role": "body", "text": body } }),
	];
	let working = *screen == Screen::Working;
	if working {
		content.push(json!({ "kind": "progress", "props": {
			"label": words::PROGRESS, "source": "total", "caption": "{progress.percent}%" } }));
		content.push(
			json!({ "kind": "text", "props": { "role": "note", "text": "{progress.file}" } }),
		);
	}
	let button = if working {
		json!({ "kind": "button", "props": { "label": words::CANCEL, "action": "cancel" } })
	} else {
		json!({ "kind": "button", "props": { "label": words::CLOSE, "action": "close", "default": true } })
	};
	let window = node(json!({
		"kind": "window",
		"props": { "label": heading },
		"children": [
			{ "kind": "stack", "props": { "direction": "column", "gap": 2 }, "children": content },
			{ "kind": "stack", "props": { "direction": "row", "region": "footer" }, "children": [button] },
		],
	}));
	let kind = if working {
		PageKind::Commit
	} else {
		PageKind::Finish
	};
	let vars = BTreeMap::from(
		[
			("product.name", name.clone()),
			("product.publisher", info.product.publisher.clone()),
			("product.version", info.product.version.clone()),
			("install.path", info.install_dir.clone()),
			("progress.percent", "0".to_string()),
			("progress.file", String::new()),
		]
		.map(|(k, v)| (k.to_string(), v)),
	);
	PageView {
		step: step.into(),
		kind,
		index: 1,
		layout: Some(compose(info.stage.as_ref(), window, step, kind)),
		state: Map::new(),
		vars,
		problems: Vec::new(),
		disabled: Vec::new(),
	}
}

/// Whether a stage node is drawn on this step, by its `show_on` and `hide_on` lists.
fn shown(node: &Node, step: &str, kind: &str) -> bool {
	let listed = |key: &str| {
		node.props
			.get(key)
			.and_then(Value::as_array)
			.map(|list| list.iter().any(|s| *s == step || *s == kind))
	};
	listed("show_on").unwrap_or(true) && !listed("hide_on").unwrap_or(false)
}

/// The stage with `page` in its `slot` (or last, when it has none), as the renderer composes it.
fn compose(stage: Option<&Node>, page: Node, step: &str, kind: PageKind) -> Node {
	let Some(stage) = stage else {
		return page;
	};
	let kind = if kind == PageKind::Commit {
		"commit"
	} else {
		"finish"
	};
	fn place(node: &Node, page: &mut Option<Node>, step: &str, kind: &str) -> Node {
		let mut out = node.clone();
		out.children = Vec::new();
		for child in node.children.iter().filter(|c| shown(c, step, kind)) {
			if child.kind == "slot" {
				out.children.extend(page.take());
			} else {
				out.children.push(place(child, page, step, kind));
			}
		}
		out
	}
	let mut slot = Some(page);
	let mut root = place(stage, &mut slot, step, kind);
	root.children.extend(slot);
	root
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_screen_sits_in_the_stages_slot() {
		let mut info = unknown_run(RunMode::Repair);
		info.stage = Some(node(json!({ "kind": "backdrop", "children": [
			{ "kind": "slot" },
			{ "kind": "text", "props": { "hide_on": ["commit"] } },
		] })));
		let working = page(&Screen::Working, &info).layout.unwrap();
		assert_eq!(working.children.len(), 1);
		assert_eq!(working.children[0].kind, "window");
		let done = page(&Screen::Done, &info).layout.unwrap();
		assert_eq!(done.children.len(), 2);
	}
}
