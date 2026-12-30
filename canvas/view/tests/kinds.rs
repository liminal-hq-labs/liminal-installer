// A page holding every node kind the canvas window draws, its golden, and the line `custom` draws.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

mod common;

use li_canvas_view::{Headless, Scheme, words};
use li_render_web::{PageKind, PageView};
use serde_json::json;

fn every_kind() -> PageView {
	let layout = json!({
		"kind": "window",
		"props": { "title": "{product.name} Setup", "label": "Every kind" },
		"children": [
			{ "kind": "stack", "props": { "region": "side", "label": "Steps" }, "children": [
				{ "kind": "text", "props": { "role": "step-item", "state": "done", "text": "Done step" } },
				{ "kind": "text", "props": { "role": "step-item", "state": "current", "text": "This step" } },
				{ "kind": "text", "props": { "role": "step-item", "state": "todo", "text": "Next step" } }
			]},
			{ "kind": "stack", "props": { "direction": "column", "gap": 1 }, "children": [
				{ "kind": "text", "props": { "role": "heading", "text": "Every kind of node" } },
				{ "kind": "text", "props": { "role": "body", "text": "Body text for {product.name}." } },
				{ "kind": "text", "props": { "role": "error", "text": "An error line" } },
				{ "kind": "text", "props": { "role": "error", "text": "" } },
				{ "kind": "grid", "children": [
					{ "kind": "image", "props": { "alt": "A square", "panel": "#1d2b6b",
						"art": { "viewBox": [8, 8], "scale": 4, "rects": [[0, 0, 8, 8, "#0f7a7a"], [2, 2, 4, 4, "#ffffff"]] } } },
					{ "kind": "progress", "props": { "role": "steps", "label": "Steps", "value": 2, "max": 5 } }
				]},
				{ "kind": "stack", "props": { "direction": "row", "gap": 2 }, "children": [
					{ "kind": "button", "props": { "action": "help", "label": "A body button" } },
					{ "kind": "button", "props": { "action": "web", "label": "A link", "variant": "link" } }
				]},
				{ "kind": "checklist", "bind": "extras", "props": { "label": "Extras", "items": [
					{ "id": "a", "label": "First extra", "description": "What the first one is", "checked": true },
					{ "id": "b", "label": "Second extra", "required": true }
				]}},
				{ "kind": "radio", "bind": "scope", "props": { "label": "Install for", "default": "me", "options": [
					{ "id": "me", "label": "Only me" }, { "id": "all", "label": "Everyone" }
				]}},
				{ "kind": "field", "bind": "edition", "props": { "label": "Edition", "options": [
					{ "id": "std", "label": "Standard" }, { "id": "pro", "label": "Professional" }
				]}},
				{ "kind": "path", "bind": "install.path", "props": { "label": "Folder", "browse": "Browse…" } },
				{ "kind": "meter", "props": { "label": "Free space", "source": "free_space", "caption": "{system.free_space}" } },
				{ "kind": "billboard", "props": { "label": "Highlights", "captions": [
					{ "title": "First caption", "text": "The first of two." },
					{ "title": "Second caption", "text": "The second of two." }
				]}},
				{ "kind": "text", "props": { "role": "summary", "label": "Summary", "text": "One line\n\nAnother line" } },
				{ "kind": "custom", "props": { "element": "sparkles" } }
			]},
			{ "kind": "stack", "props": { "region": "footer", "direction": "row", "align": "end" }, "children": [
				{ "kind": "text", "props": { "role": "note", "text": "A footer note" } },
				{ "kind": "button", "props": { "action": "back", "label": "Back" } },
				{ "kind": "button", "props": { "action": "next", "label": "Next", "default": true } },
				{ "kind": "button", "props": { "action": "cancel", "label": "Cancel" } }
			]}
		]
	});
	PageView {
		step: "kinds".into(),
		kind: PageKind::Page,
		index: 1,
		layout: Some(serde_json::from_value(layout).unwrap()),
		state: serde_json::from_value(json!({ "install.path": "/opt/kinds" })).unwrap(),
		vars: [("product.name", "Kinds"), ("system.free_space", "45.0 GB")]
			.into_iter()
			.map(|(k, v)| (k.to_string(), v.to_string()))
			.collect(),
		problems: vec!["A problem the last Next found".into()],
		disabled: Vec::new(),
	}
}

fn ui() -> Headless {
	let (mut info, _, _) = common::page("neutral", "welcome");
	info.window.height = 1000;
	Headless::new(common::shot(info, every_kind(), None, Scheme::Light))
}

#[test]
fn every_kind_draws() {
	let mut ui = ui();
	common::assert_png("kinds/every-kind-light-1x", &ui.frame(1.0));
	assert!(
		ui.unnamed_focusable().is_empty(),
		"{:?}",
		ui.unnamed_focusable()
	);
	let tree = ui.a11y_text();
	common::assert_text("kinds/every-kind.a11y", &tree);
	for name in [
		"Every kind of node",
		"An error line",
		"A problem the last Next found",
		"A square",
		"A body button",
		"A link",
		"First extra",
		"What the first one is",
		"Only me",
		"Edition",
		"Folder",
		"Browse…",
		"Free space",
		"First caption",
		"Summary",
		words::NOT_DRAWN,
		"A footer note",
	] {
		assert!(tree.contains(name), "{name:?} is not in the tree:\n{tree}");
	}
	// The second error line was empty, so nothing stands in for it.
	assert_eq!(tree.matches("An error line").count(), 1);
}

#[test]
fn custom_draws_its_line() {
	let tree = ui().a11y_text();
	assert!(tree.contains(words::NOT_DRAWN), "{tree}");
}

#[test]
fn the_billboard_turns_and_browse_asks_for_a_folder() {
	let mut ui = ui();
	assert_eq!(
		ui.app().page().billboard_interval(),
		Some(std::time::Duration::from_secs(6))
	);
	ui.runtime().dispatch(li_canvas_view::Msg::NextCaption);
	assert!(ui.a11y_text().contains("Second caption"));
	ui.take_effects();
	ui.runtime()
		.dispatch(li_canvas_view::Msg::Browse("install.path".into()));
	assert_eq!(
		ui.take_effects(),
		[li_canvas_view::Effect::Browse("install.path".into())]
	);
}

#[test]
fn a_required_item_stays_ticked_and_answers_keep_the_list_order() {
	let mut ui = ui();
	ui.runtime().dispatch(li_canvas_view::Msg::Tick {
		key: "extras".into(),
		id: "b".into(),
		on: true,
	});
	ui.runtime().dispatch(li_canvas_view::Msg::Tick {
		key: "extras".into(),
		id: "a".into(),
		on: true,
	});
	assert_eq!(ui.app().page().values()["extras"], json!(["a", "b"]));
	let tree = ui.a11y_text();
	let second = tree
		.lines()
		.find(|l| l.contains("Second extra"))
		.expect("the required item");
	assert!(second.contains("disabled"), "{second}");
}

/// A progress bar with a picture: at the start, half way and at the end, light and dark.
#[test]
fn a_picture_follows_the_bar() {
	let (mut info, _, _) = common::page("neutral", "welcome");
	info.window.height = 200;
	let layout = json!({
		"kind": "window",
		"props": { "title": "{product.name} Setup", "label": "Progress" },
		"children": [{ "kind": "progress", "props": {
			"label": "Overall progress", "source": "total",
			"art": { "viewBox": [16, 16], "scale": 2, "shapes": [
				{ "circle": [8, 5, 4], "fill": "#d97706" },
				{ "rect": [4, 9, 8, 7], "rx": 2, "fill": "#1d4ed8" }
			] }
		} }]
	});
	for (scheme, name) in [(Scheme::Light, "light"), (Scheme::Dark, "dark")] {
		for (total, at) in [(0.0, "start"), (0.5, "half"), (1.0, "end")] {
			let mut page = every_kind();
			page.layout = serde_json::from_value(layout.clone()).unwrap();
			page.problems.clear();
			let progress = serde_json::from_value(json!({
				"phase": "commit", "files_done": 0, "files_total": 2, "total": total,
				"file_fraction": 0.0, "free_fraction": 1.0, "low_space": false, "vars": {}
			}))
			.unwrap();
			let mut ui = Headless::new(common::shot(info.clone(), page, Some(progress), scheme));
			common::assert_png(&format!("kinds/along-{at}-{name}-1x"), &ui.frame(1.0));
			// The picture says nothing: the bar alone is heard.
			let heard = ui.a11y_text().to_lowercase();
			assert!(!heard.contains("image"), "{heard}");
		}
	}
}
