// The keyboard contract the web runner keeps, held for the canvas window: first focus, Tab order, Enter, Esc, Alt keys.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

mod common;

use li_canvas_view::{Effect, Headless, Msg, Scheme};
use lintel_core::event::{Key, Modifiers};

const CAPTION_BUTTONS: [&str; 3] = ["Minimise", "Maximise", "Close"];

const ALT: Modifiers = Modifiers {
	alt: true,
	..Modifiers::NONE
};

fn answered(effects: &[Effect]) -> Vec<String> {
	effects
		.iter()
		.filter_map(|e| match e {
			Effect::Answer(answer) => Some(answer.action.clone()),
			_ => None,
		})
		.collect()
}

fn press(ui: &mut Headless, key: Key, modifiers: Modifiers) -> Vec<Effect> {
	ui.take_effects();
	ui.press(key, modifiers);
	ui.take_effects()
}

#[test]
fn a_new_page_focuses_its_first_input_else_its_default_button() {
	assert_eq!(
		common::headless("lt-fizz", "welcome")
			.focused_name()
			.as_deref(),
		Some("Next")
	);
	assert_eq!(
		common::headless("lt-fizz", "licence")
			.focused_name()
			.as_deref(),
		Some("I accept the agreement")
	);
	assert_eq!(
		common::headless("neutral", "folder")
			.focused_name()
			.as_deref(),
		Some("Destination folder")
	);
}

#[test]
fn first_focus_is_never_a_caption_button() {
	for example in common::EXAMPLES {
		let (info, pages) = common::pages(example);
		for (page, progress) in pages {
			let step = page.step.clone();
			let mut ui = Headless::new(common::shot(info.clone(), page, progress, Scheme::Light));
			let focused = ui.focused_name();
			assert!(
				focused
					.as_deref()
					.is_none_or(|name| !CAPTION_BUTTONS.contains(&name)),
				"{example} {step}: the focus starts on {focused:?}"
			);
		}
	}
}

#[test]
fn tab_reaches_the_caption_buttons_last() {
	let mut ui = common::headless("lt-fizz", "licence");
	let mut order = vec![ui.focused_name().unwrap_or_default()];
	for _ in 0..8 {
		ui.press(Key::Tab, Modifiers::NONE);
		order.push(ui.focused_name().unwrap_or_default());
	}
	let first_caption = order
		.iter()
		.position(|n| n == "Minimise")
		.expect("Tab reaches Minimise");
	let cancel = order
		.iter()
		.position(|n| n == "Cancel")
		.expect("Tab reaches Cancel");
	assert!(cancel < first_caption, "the Tab order is {order:?}");
	assert!(
		!order.iter().any(|n| n == "Maximise"),
		"a fixed-size window has no Maximise: {order:?}"
	);
}

#[test]
fn enter_presses_the_default_button() {
	let mut ui = common::headless("lt-fizz", "welcome");
	assert_eq!(
		answered(&press(&mut ui, Key::Enter, Modifiers::NONE)),
		["next"]
	);
	// From a choice too: a radio group leaves Enter to the window.
	let mut ui = common::headless("lt-fizz", "licence");
	assert_eq!(
		answered(&press(&mut ui, Key::Enter, Modifiers::NONE)),
		["next"]
	);
}

#[test]
fn enter_on_a_focused_button_presses_that_button() {
	let mut ui = common::headless("lt-fizz", "licence");
	while ui.focused_name().as_deref() != Some("Back") {
		ui.press(Key::Tab, Modifiers::NONE);
	}
	assert_eq!(
		answered(&press(&mut ui, Key::Enter, Modifiers::NONE)),
		["back"]
	);
}

#[test]
fn ctrl_enter_presses_the_default_button_from_anywhere() {
	let mut ui = common::headless("neutral", "folder");
	assert_eq!(ui.focused_name().as_deref(), Some("Destination folder"));
	assert_eq!(
		answered(&press(&mut ui, Key::Enter, Modifiers::CTRL)),
		["next"]
	);
	// A text field leaves plain Enter to the default button as well.
	assert_eq!(
		answered(&press(&mut ui, Key::Enter, Modifiers::NONE)),
		["next"]
	);
}

#[test]
fn a_switched_off_default_button_ignores_enter() {
	let (info, mut page, _) = common::page("lt-fizz", "licence");
	let probe = li_canvas_view::Page::new(page.clone(), info.clone());
	let next = probe.default_button().expect("a default button");
	page.disabled.push(next.path.clone());
	let mut ui = Headless::new(common::shot(info, page, None, Scheme::Light));
	assert!(answered(&press(&mut ui, Key::Enter, Modifiers::NONE)).is_empty());
	assert!(answered(&press(&mut ui, Key::Enter, Modifiers::CTRL)).is_empty());
	// It is disabled to assistive technology as well.
	let tree = ui.a11y_text();
	let line = tree
		.lines()
		.find(|l| l.contains("name=\"Next\""))
		.expect("Next is in the tree");
	assert!(line.contains("disabled"), "{line}");
}

#[test]
fn escape_cancels_a_page_but_not_the_commit() {
	let mut ui = common::headless("lt-fizz", "folder");
	assert_eq!(
		press(&mut ui, Key::Escape, Modifiers::NONE),
		[Effect::Cancel]
	);
	let mut ui = common::headless("lt-fizz", "copying");
	assert!(press(&mut ui, Key::Escape, Modifiers::NONE).is_empty());
}

#[test]
fn alt_left_presses_back_where_there_is_one() {
	let mut ui = common::headless("lt-fizz", "licence");
	assert_eq!(answered(&press(&mut ui, Key::ArrowLeft, ALT)), ["back"]);
	let mut ui = common::headless("lt-fizz", "welcome");
	assert!(press(&mut ui, Key::ArrowLeft, ALT).is_empty());
}

#[test]
fn alt_and_a_hotkey_press_its_button() {
	let (info, mut page, _) = common::page("lt-fizz", "folder");
	let probe = li_canvas_view::Page::new(page.clone(), info.clone());
	let back = probe
		.buttons()
		.into_iter()
		.find(|b| b.action == "back")
		.expect("a Back button");
	set_prop(page.layout.as_mut().unwrap(), &back.path, "hotkey", "b");
	let mut ui = Headless::new(common::shot(info, page, None, Scheme::Light));
	assert_eq!(
		answered(&press(&mut ui, Key::Character("b".into()), ALT)),
		["back"]
	);
}

#[test]
fn a_change_asks_the_session_what_follows() {
	let mut ui = common::headless("lt-fizz", "components");
	ui.take_effects();
	ui.runtime().dispatch(Msg::Tick {
		key: "components.selected".into(),
		id: "bonus".into(),
		on: true,
	});
	assert_eq!(ui.take_effects(), [Effect::Changed]);
	let values = ui.app().page().values().clone();
	assert_eq!(
		values["components.selected"],
		serde_json::json!(["game", "levels", "bonus"])
	);
}

#[test]
fn arrival_announces_the_page() {
	let mut ui = common::headless("lt-fizz", "components");
	let tree = ui.a11y_text();
	assert!(
		tree.contains("Status name=\"Choose what to install\" live=Polite"),
		"{tree}"
	);
}

fn set_prop(root: &mut li_model::Node, path: &str, key: &str, value: &str) {
	let mut node = root;
	for index in path.split('.').filter(|p| !p.is_empty()) {
		node = &mut node.children[index.parse::<usize>().unwrap()];
	}
	node.props
		.insert(key.into(), serde_json::Value::String(value.into()));
}

// What the pinned Lintel cannot do yet. Each is asked of Lintel in WP-RTO-11b; the number is the
// item there.

#[test]
#[ignore = "waits on Lintel: WP-RTO-11b item 3 (access keys: underline while Alt is held, accesskit keyboard shortcut for UIA AccessKey)"]
fn a_hotkey_is_the_buttons_access_key() {
	let (info, mut page, _) = common::page("lt-fizz", "folder");
	let probe = li_canvas_view::Page::new(page.clone(), info.clone());
	let back = probe
		.buttons()
		.into_iter()
		.find(|b| b.action == "back")
		.unwrap();
	set_prop(page.layout.as_mut().unwrap(), &back.path, "hotkey", "b");
	let mut ui = Headless::new(common::shot(info, page, None, Scheme::Light));
	let tree = ui.accessibility();
	let node = tree
		.nodes
		.iter()
		.find(|(_, n)| n.label() == Some("Back"))
		.unwrap();
	assert_eq!(node.1.keyboard_shortcut(), Some("Alt+B"));
}

#[test]
#[ignore = "waits on Lintel: WP-RTO-11b item 6 (an author id on an element becomes UIA's AutomationId)"]
fn every_control_has_an_automation_id() {
	let mut ui = common::headless("lt-fizz", "licence");
	let tree = ui.accessibility();
	for (_, node) in &tree.nodes {
		if node.label() == Some("Next") {
			assert!(node.author_id().is_some(), "Next has no automation id");
		}
	}
}

#[test]
#[ignore = "waits on Lintel: WP-RTO-11b item 2 (a default Button, drawn as primary and exposed as the default button)"]
fn the_default_button_is_exposed_as_the_default() {
	let mut ui = common::headless("lt-fizz", "welcome");
	let tree = ui.accessibility();
	let next = tree
		.nodes
		.iter()
		.find(|(_, n)| n.label() == Some("Next"))
		.unwrap();
	assert_eq!(next.1.role(), accesskit::Role::DefaultButton);
}
