// One page of the flow as the window holds it: its values, what is switched off, and what each key and button does.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::collections::{BTreeMap, BTreeSet};

use li_model::Node;
use li_render_web::{PageAnswer, PageKind, PageUpdate, PageView, ProgressView, RunInfo};
use serde_json::{Map, Value};

use crate::fill::{self, child_path, flag, placeholders, region, text};

/// What a control or key on the page asks for. The view makes these; [`Page::update`] answers them.
#[derive(Clone, Debug, PartialEq)]
pub enum Msg {
	/// A button with this action (`next`, `back`, `cancel`, `finish` and so on) was pressed.
	Act(String),
	/// A control changed the value under a key.
	Set(String, Value),
	/// One item of a checklist was ticked (`true`) or cleared.
	Tick {
		/// The checklist's key.
		key: String,
		/// The item's id.
		id: String,
		/// Ticked or cleared.
		on: bool,
	},
	/// A dropdown under a key opened or closed.
	Open(String, bool),
	/// The Browse button beside a path field.
	Browse(String),
	/// Enter or Ctrl+Enter: the default button.
	Default,
	/// Escape: Cancel, on a page that waits for an answer.
	Escape,
	/// Alt+Left: Back.
	Back,
	/// The billboard's timer: the next caption.
	NextCaption,
	/// Something of the window's own arrived (an event of the run, a dialog's answer). The page
	/// ignores it.
	Wake,
}

/// What the window must do after a message, if anything.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
	/// Nothing beyond drawing the page again.
	None,
	/// A value changed: ask the session what follows (`Session::update`) and give the answer to
	/// [`Page::apply_update`].
	Changed,
	/// The page is answered: send this to the session.
	Answer(PageAnswer),
	/// The person asked to cancel: confirm, then cancel the session.
	Cancel,
	/// Show the folder picker for the path under this key, then [`Msg::Set`] its answer.
	Browse(String),
}

/// A button on the page, found in the layout tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ButtonInfo {
	/// Its path in the tree.
	pub path: String,
	/// Its action, `next` when it names none.
	pub action: String,
	/// Its label, placeholders filled.
	pub label: String,
	/// Whether it is the default button (Enter presses it).
	pub default: bool,
	/// Its access key, a single lower-case letter, if it has one.
	pub hotkey: Option<char>,
}

/// The node kinds that take a value: the first one on a page gets the focus.
pub const INPUT_KINDS: [&str; 4] = ["radio", "checklist", "field", "path"];

/// One page on show.
#[derive(Clone, Debug)]
pub struct Page {
	view: PageView,
	info: RunInfo,
	values: Map<String, Value>,
	vars: BTreeMap<String, String>,
	disabled: BTreeSet<String>,
	progress: Option<ProgressView>,
	open: Option<String>,
	caption: usize,
	announced_tenth: Option<u32>,
}

impl Page {
	/// The page the session sent, for the run `info` describes.
	pub fn new(view: PageView, info: RunInfo) -> Page {
		Page {
			values: view.state.clone(),
			vars: view.vars.clone(),
			disabled: view.disabled.iter().cloned().collect(),
			view,
			info,
			progress: None,
			open: None,
			caption: 0,
			announced_tenth: None,
		}
	}

	/// The page as the session sent it.
	pub fn view(&self) -> &PageView {
		&self.view
	}

	/// The run.
	pub fn info(&self) -> &RunInfo {
		&self.info
	}

	/// The page's values now, under the keys its controls bind: what `Session::update` and the
	/// answer take.
	pub fn values(&self) -> &Map<String, Value> {
		&self.values
	}

	/// The `{placeholder}` values now.
	pub fn vars(&self) -> &BTreeMap<String, String> {
		&self.vars
	}

	/// The commit's last reading, if any.
	pub fn progress(&self) -> Option<&ProgressView> {
		self.progress.as_ref()
	}

	/// Which billboard caption is on show.
	pub fn caption(&self) -> usize {
		self.caption
	}

	/// The dropdown that is open, by key.
	pub fn open_dropdown(&self) -> Option<&str> {
		self.open.as_deref()
	}

	/// `template` with the page's placeholders filled.
	pub fn fill(&self, template: &str) -> String {
		placeholders(template, &self.vars)
	}

	/// Whether the node at `path` is switched off, or sits under one that is.
	pub fn is_disabled(&self, path: &str) -> bool {
		self.disabled.iter().any(|off| {
			off == path
				|| off.is_empty()
				|| (path.len() > off.len()
					&& path.starts_with(off.as_str())
					&& path.as_bytes()[off.len()] == b'.')
		})
	}

	/// The engine's answer to a change: what is off now, and the new placeholder values.
	pub fn apply_update(&mut self, update: PageUpdate) {
		self.disabled = update.disabled.into_iter().collect();
		self.vars.extend(update.vars);
	}

	/// The commit's reading: the meters move and `{progress.*}` follows. Returns what to announce
	/// when the overall progress reaches the next tenth.
	pub fn apply_progress(&mut self, reading: ProgressView) -> Option<String> {
		self.vars
			.extend(reading.vars.iter().map(|(k, v)| (k.clone(), v.clone())));
		let tenth = (reading.total.clamp(0.0, 1.0) * 10.0).floor() as u32;
		self.progress = Some(reading);
		if self.announced_tenth.is_some_and(|seen| seen >= tenth) {
			return None;
		}
		self.announced_tenth = Some(tenth);
		(tenth > 0).then(|| crate::words::percent(tenth * 10))
	}

	/// The page's title (the frame's `title`, filled), for the title bar.
	pub fn title(&self) -> String {
		let frame = self.frame().map(|f| text(f, "title")).unwrap_or("");
		if frame.is_empty() {
			crate::words::title(self.info.mode, &self.info.product.name)
		} else {
			self.fill(frame)
		}
	}

	/// What a screen reader says when the page arrives: its heading, else the frame's label, then
	/// what validation rejected.
	pub fn arrival(&self) -> String {
		let heading = self
			.layout()
			.and_then(|root| {
				fill::paths(root)
					.into_iter()
					.rev()
					.find(|(node, _)| node.kind == "text" && text(node, "role") == "heading")
					.map(|(node, _)| self.fill(text(node, "text")))
			})
			.or_else(|| self.frame().map(|f| self.fill(text(f, "label"))))
			.unwrap_or_default();
		let mut out = heading;
		for problem in &self.view.problems {
			if !out.is_empty() {
				out.push_str(". ");
			}
			out.push_str(problem);
		}
		out
	}

	/// The layout tree, if the page has one.
	pub fn layout(&self) -> Option<&Node> {
		self.view.layout.as_ref()
	}

	/// The frame (`window` or `dialog`) inside the stage, if there is one.
	pub fn frame(&self) -> Option<&Node> {
		let root = self.layout()?;
		if matches!(root.kind.as_str(), "window" | "dialog") {
			return Some(root);
		}
		root.children
			.iter()
			.find(|n| matches!(n.kind.as_str(), "window" | "dialog"))
	}

	/// Every button on the page, footer and body, in tree order.
	pub fn buttons(&self) -> Vec<ButtonInfo> {
		let Some(root) = self.layout() else {
			return Vec::new();
		};
		let mut out = Vec::new();
		walk(root, String::new(), &mut |node, path| {
			if node.kind == "button" && text(node, "variant") != "link" {
				let action = match text(node, "action") {
					"" => "next",
					action => action,
				};
				let hotkey = text(node, "hotkey");
				let mut letters = hotkey.chars();
				out.push(ButtonInfo {
					path: path.to_string(),
					action: action.to_string(),
					label: self.fill(text(node, "label")),
					default: flag(node, "default"),
					hotkey: match (letters.next(), letters.next()) {
						(Some(c), None) if c.is_alphanumeric() => c.to_lowercase().next(),
						_ => None,
					},
				});
			}
		});
		out
	}

	/// The default button, if the page has one.
	pub fn default_button(&self) -> Option<ButtonInfo> {
		self.buttons().into_iter().find(|b| b.default)
	}

	/// The path of the first input or choice that is switched on, which takes the focus when the
	/// page arrives; else the default button takes it.
	pub fn first_input(&self) -> Option<String> {
		let root = self.layout()?;
		let mut found = None;
		walk(root, String::new(), &mut |node, path| {
			if found.is_none()
				&& INPUT_KINDS.contains(&node.kind.as_str())
				&& region(node) != "footer"
				&& !self.is_disabled(path)
			{
				found = Some(path.to_string());
			}
		});
		found
	}

	/// How often the billboard turns, if the page has one with more than one caption.
	pub fn billboard_interval(&self) -> Option<std::time::Duration> {
		let root = self.layout()?;
		let mut out = None;
		walk(root, String::new(), &mut |node, _| {
			if node.kind == "billboard"
				&& fill::prop(node, "captions")
					.and_then(Value::as_array)
					.is_some_and(|c| c.len() > 1)
			{
				let seconds = fill::number(node, "interval_seconds", 6.0).max(2.0);
				out = Some(std::time::Duration::from_secs_f64(seconds));
			}
		});
		out
	}

	/// The answer for a button press.
	pub fn answer(&self, action: &str) -> PageAnswer {
		PageAnswer {
			action: action.to_string(),
			state: self.values.clone(),
		}
	}

	/// What a message does to the page, and what the window must do next.
	pub fn update(&mut self, message: Msg) -> Effect {
		match message {
			Msg::Act(action) => self.press(&action),
			Msg::Set(key, value) => {
				self.values.insert(key, value);
				self.open = None;
				Effect::Changed
			}
			Msg::Tick { key, id, on } => {
				let mut ticked: Vec<String> = match self.values.get(&key) {
					Some(Value::Array(items)) => items
						.iter()
						.map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_string))
						.collect(),
					_ => Vec::new(),
				};
				ticked.retain(|item| *item != id);
				if on {
					ticked.push(id);
				}
				let order = self.item_order(&key);
				ticked
					.sort_by_key(|item| order.iter().position(|o| o == item).unwrap_or(usize::MAX));
				self.values.insert(
					key,
					Value::Array(ticked.into_iter().map(Value::String).collect()),
				);
				Effect::Changed
			}
			Msg::Open(key, open) => {
				self.open = open.then_some(key);
				Effect::None
			}
			Msg::Browse(key) => Effect::Browse(key),
			Msg::Default => match self.default_button() {
				Some(button) if !self.is_disabled(&button.path) => self.press(&button.action),
				_ => Effect::None,
			},
			Msg::Escape => {
				if self.view.kind == PageKind::Commit {
					Effect::None
				} else {
					self.press("cancel")
				}
			}
			Msg::Back => self.press("back"),
			Msg::NextCaption => {
				self.caption = self.caption.wrapping_add(1);
				Effect::None
			}
			Msg::Wake => Effect::None,
		}
	}

	/// A press of the button with `action`, if the page has one switched on. Cancel always works on
	/// a page that waits for an answer, as closing the window does.
	fn press(&self, action: &str) -> Effect {
		let button = self.buttons().into_iter().find(|b| b.action == action);
		match (action, button) {
			("cancel", Some(b)) if self.is_disabled(&b.path) => Effect::None,
			("cancel", _) => Effect::Cancel,
			(_, Some(b)) if !self.is_disabled(&b.path) => Effect::Answer(self.answer(action)),
			_ => Effect::None,
		}
	}

	/// The ids of a checklist's items in the order the page lists them, so an answer keeps it.
	fn item_order(&self, key: &str) -> Vec<String> {
		let Some(root) = self.layout() else {
			return Vec::new();
		};
		let mut out = Vec::new();
		walk(root, String::new(), &mut |node, path| {
			if node.kind == "checklist" && crate::view::key_of(node, path) == key {
				out = crate::view::items(node, self)
					.into_iter()
					.map(|item| item.id)
					.collect();
			}
		});
		out
	}
}

/// Visits every node under `node` with its path, parents first.
pub(crate) fn walk(node: &Node, path: String, f: &mut dyn FnMut(&Node, &str)) {
	f(node, &path);
	for (index, child) in node.children.iter().enumerate() {
		walk(child, child_path(&path, index), f);
	}
}
