// Builds a page's Lintel elements: the frame split by region, every node kind, the footer, the title bar and the keys.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::rc::Rc;

use li_model::Node;
use lintel_core::element::Element;
use lintel_core::geometry::Size;
use lintel_core::layout::{
	Align, Dim, Justify, Padding, Space, column, row, scroll, spacer, stack,
};
use lintel_core::reference::{Label, LabelTone};
use lintel_core::region::{Landmark, Region};
use lintel_core::widget::{Bounds, MeasureCx, PaintCx, Widget};
use lintel_i18n::UiText;
use lintel_widgets::button::{Button, ButtonVariant};
use lintel_widgets::card::card_with;
use lintel_widgets::checkbox::Checkbox;
use lintel_widgets::dropdown::{Dropdown, DropdownOption};
use lintel_widgets::progress::{ProgressBar, ProgressTone};
use lintel_widgets::radio::{RadioGroup, RadioOption};
use lintel_widgets::scroll::scroll_view;
use lintel_widgets::shortcuts::{NamedKey, Shortcut, ShortcutHost, ShortcutKey, Shortcuts};
use lintel_widgets::switch::Switch;
use lintel_widgets::text_field::TextField;
use lintel_widgets::title_bar::{TitleAlign, TitleBar};
use lintel_widgets::window_buttons::{ButtonLayout, ChromeButton, ControlsStyle};
use serde_json::Value;

use crate::art::{Art, Mark, colour};
use crate::fill::{child_path, flag, number, prop, region, text};
use crate::page::{Msg, Page};
use crate::words;

/// The focus region around the page's first input or choice.
pub const FIRST_REGION: &str = "first";
/// The focus region around the page's default button.
pub const DEFAULT_REGION: &str = "default";
/// The focus region and main landmark around the page's body.
pub const PAGE_REGION: &str = "page";

/// The title bar the view draws as the window's own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chrome {
	/// The caption buttons' style, or `None` to draw no title bar (a page alone, for a test).
	pub style: Option<ControlsStyle>,
	/// The bar's height in logical pixels, from the theme (`ControlsStyle::bar_height`).
	pub bar_height: f64,
}

impl Chrome {
	/// Windows 11's caption buttons: start-aligned title, minimise and close only, 46 px flush.
	pub fn win11(theme: &lintel_tokens::Theme) -> Chrome {
		Chrome {
			style: Some(ControlsStyle::Win11),
			bar_height: f64::from(ControlsStyle::Win11.bar_height(theme)),
		}
	}

	/// The desktop's own style for a host: Windows 11 on Windows, GNOME elsewhere.
	pub fn for_host(theme: &lintel_tokens::Theme) -> Chrome {
		let style = if cfg!(windows) {
			ControlsStyle::Win11
		} else {
			ControlsStyle::Gnome
		};
		Chrome {
			style: Some(style),
			bar_height: f64::from(style.bar_height(theme)),
		}
	}

	/// No title bar.
	pub const NONE: Chrome = Chrome {
		style: None,
		bar_height: 0.0,
	};
}

fn data(text: impl Into<String>) -> UiText {
	UiText::data(text.into())
}

/// The key a control's value lives under: its `bind`, else its path.
pub fn key_of(node: &Node, path: &str) -> String {
	node.bind.clone().unwrap_or_else(|| path.to_string())
}

/// One choice of a checklist, radio group or dropdown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
	/// What the answer holds.
	pub id: String,
	/// What the person reads.
	pub label: String,
	/// A line under it.
	pub description: String,
	/// Ticked unless the page's values say otherwise.
	pub checked: bool,
	/// Always ticked and cannot be cleared.
	pub required: bool,
}

fn item_of(value: &Value, index: usize) -> Item {
	match value {
		Value::Object(o) => {
			let field = |k: &str| o.get(k).and_then(Value::as_str).map(str::to_string);
			let id = o
				.get("id")
				.map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_string))
				.unwrap_or_else(|| index.to_string());
			Item {
				label: field("label")
					.or_else(|| field("name"))
					.unwrap_or_else(|| id.clone()),
				description: field("description").unwrap_or_default(),
				checked: o.get("checked").and_then(Value::as_bool).unwrap_or(false),
				required: o.get("required").and_then(Value::as_bool).unwrap_or(false),
				id,
			}
		}
		other => {
			let text = other
				.as_str()
				.map_or_else(|| other.to_string(), str::to_string);
			Item {
				id: text.clone(),
				label: text,
				description: String::new(),
				checked: false,
				required: false,
			}
		}
	}
}

/// The choices a node offers: `items` or `options`, as a list, or `"components"` for the run's
/// components, or the name of a value that holds the list.
pub fn items(node: &Node, page: &Page) -> Vec<Item> {
	match prop(node, "items").or_else(|| prop(node, "options")) {
		Some(Value::String(name)) if name == "components" => page
			.info()
			.components
			.iter()
			.map(|c| Item {
				id: c.id.clone(),
				label: c.name.clone(),
				description: String::new(),
				checked: true,
				required: c.required,
			})
			.collect(),
		Some(Value::String(name)) => match page.values().get(name) {
			Some(Value::Array(list)) => list
				.iter()
				.enumerate()
				.map(|(i, v)| item_of(v, i))
				.collect(),
			_ => Vec::new(),
		},
		Some(Value::Array(list)) => list
			.iter()
			.enumerate()
			.map(|(i, v)| item_of(v, i))
			.collect(),
		_ => Vec::new(),
	}
}

/// The parts of a frame, sorted by `region` as the renderer's frames sort them.
struct Parts<'a> {
	side: Vec<(&'a Node, String)>,
	footer: Vec<(&'a Node, String)>,
	status: Vec<(&'a Node, String)>,
	body: Vec<(&'a Node, String)>,
	side_label: String,
}

fn split(root: &Node) -> Parts<'_> {
	let backdrop = (root.kind == "backdrop").then_some(root);
	let (frame, frame_path) = match backdrop {
		Some(b) => b
			.children
			.iter()
			.enumerate()
			.find(|(_, n)| matches!(n.kind.as_str(), "window" | "dialog"))
			.map_or((None, String::new()), |(i, n)| (Some(n), child_path("", i))),
		None => (Some(root), String::new()),
	};
	let mut parts = Parts {
		side: Vec::new(),
		footer: Vec::new(),
		status: Vec::new(),
		body: Vec::new(),
		side_label: String::new(),
	};
	let on_status = |n: &Node, in_backdrop: bool| {
		n.kind == "meter"
			&& (text(n, "place") == "backdrop"
				|| region(n) == "status"
				|| (in_backdrop && text(n, "place") != "dialog"))
	};
	if let Some(b) = backdrop {
		for (i, n) in b.children.iter().enumerate() {
			if matches!(n.kind.as_str(), "window" | "dialog") {
				continue;
			}
			let path = child_path("", i);
			match region(n) {
				"side" => parts.side.push((n, path)),
				"footer" => parts.footer.push((n, path)),
				_ if on_status(n, true) => parts.status.push((n, path)),
				"" if n.kind == "meter" => parts.body.push((n, path)),
				_ => {}
			}
		}
	}
	if let Some(frame) = frame {
		for (i, n) in frame.children.iter().enumerate() {
			let path = child_path(&frame_path, i);
			match region(n) {
				"side" => {
					if parts.side_label.is_empty() {
						parts.side_label = text(n, "label").to_string();
					}
					parts.side.push((n, path));
				}
				"footer" => parts.footer.push((n, path)),
				_ if on_status(n, false) => parts.status.push((n, path)),
				"" => parts.body.push((n, path)),
				_ => {}
			}
		}
	}
	parts
}

/// A flat colour behind a part of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fill {
	/// The side rail, with a line along its end edge.
	Rail,
	/// The footer, with a line along its top edge.
	Footer,
}

impl<Msg: 'static> Widget<Msg> for Fill {
	fn measure(&self, _cx: &MeasureCx<'_>, _bounds: Bounds) -> Size {
		Size::ZERO
	}

	fn paint(&self, cx: &mut PaintCx<'_>) {
		let rect = cx.rect();
		let theme = cx.theme();
		let (ground, line) = match self {
			Fill::Rail => (theme.surface.sidebar, theme.border.subtle),
			Fill::Footer => (theme.surface.chrome, theme.border.subtle),
		};
		cx.fill(rect, ground);
		let edge = match self {
			Fill::Rail if cx.is_rtl() => kurbo::Rect::new(rect.x0, rect.y0, rect.x0 + 1.0, rect.y1),
			Fill::Rail => kurbo::Rect::new(rect.x1 - 1.0, rect.y0, rect.x1, rect.y1),
			Fill::Footer => kurbo::Rect::new(rect.x0, rect.y0, rect.x1, rect.y0 + 1.0),
		};
		cx.fill(edge, line);
	}

	fn hit_testable(&self) -> bool {
		false
	}
}

fn gap(node: &Node) -> Space {
	match number(node, "gap", 1.0) {
		g if g <= 0.0 => Space::None,
		g if g <= 1.0 => Space::S2,
		g if g <= 2.0 => Space::S3,
		g if g <= 3.0 => Space::S4,
		_ => Space::S6,
	}
}

/// What the builder carries down the tree.
struct Build<'a> {
	page: &'a Page,
	first: Option<String>,
	default: Option<String>,
}

impl Build<'_> {
	fn fill(&self, template: &str) -> String {
		self.page.fill(template)
	}

	fn off(&self, path: &str) -> bool {
		self.page.is_disabled(path)
	}

	/// Wraps the page's first input in its focus region, so a new page can put the focus there.
	fn mark_first(&self, element: Element<Msg>, path: &str, label: &str) -> Element<Msg> {
		if self.first.as_deref() == Some(path) {
			element.region(Region::new(FIRST_REGION, data(label)))
		} else {
			element
		}
	}

	fn node(&self, node: &Node, path: &str) -> Option<Element<Msg>> {
		match node.kind.as_str() {
			"backdrop" | "window" | "dialog" | "stack" | "grid" => Some(self.stack(node, path)),
			"text" => self.text_node(node),
			"image" => self.image(node),
			"billboard" => Some(self.billboard(node)),
			"meter" | "progress" => Some(self.meter(node)),
			"button" => Some(self.button(node, path)),
			"checklist" => Some(self.checklist(node, path)),
			"radio" => Some(self.radio(node, path)),
			"field" | "path" => Some(self.field(node, path)),
			"custom" => Some(wrapping(
				Label::new(data(words::NOT_DRAWN)).tone(LabelTone::Muted),
			)),
			_ => None,
		}
	}

	fn children(&self, node: &Node, path: &str) -> Vec<Element<Msg>> {
		node.children
			.iter()
			.enumerate()
			.filter_map(|(i, child)| self.node(child, &child_path(path, i)))
			.collect()
	}

	fn stack(&self, node: &Node, path: &str) -> Element<Msg> {
		let children = self.children(node, path);
		let gap = gap(node);
		if matches!(text(node, "direction"), "row" | "horizontal") {
			let out = row(children).gap(gap).align(Align::Center);
			if text(node, "align") == "end" {
				out.justify(Justify::End)
			} else {
				out
			}
		} else {
			column(children).gap(gap).align(Align::Stretch)
		}
	}

	fn text_node(&self, node: &Node) -> Option<Element<Msg>> {
		let content = self.fill(text(node, "text"));
		let element = match text(node, "role") {
			"heading" => {
				let heading = wrapping(Label::heading(data(content)));
				match Art::parse(prop(node, "icon"), "") {
					Some(icon) => row([Element::from(icon.sized(24.0)), heading.grow(1.0)])
						.gap(Space::S3)
						.align(Align::Center),
					None => heading,
				}
			}
			"caption" | "note" => wrapping(
				Label::new(data(content))
					.style("ui-sm")
					.tone(LabelTone::Secondary),
			),
			"step-item" | "task" => {
				let mark = Mark::from_state(text(node, "state"));
				let tone = match mark {
					Mark::Current => LabelTone::Bright,
					Mark::Done => LabelTone::Primary,
					Mark::Todo => LabelTone::Muted,
				};
				row([
					Element::from(mark),
					wrapping(Label::new(data(content)).tone(tone)).grow(1.0),
				])
				.gap(Space::S3)
				.align(Align::Center)
			}
			"error" if content.is_empty() => return None,
			"error" => wrapping(Label::new(data(content)).tone(LabelTone::Error)),
			role @ ("document" | "summary") => {
				let label = match text(node, "label") {
					"" => self.fill(text(node, "title")),
					label => self.fill(label),
				};
				let label = if label.is_empty() {
					self.page
						.frame()
						.map(|f| self.fill(text(f, "label")))
						.unwrap_or_default()
				} else {
					label
				};
				// A blank line is a gap, not an empty label a screen reader stops on.
				let lines = content.lines().map(|line| {
					if line.trim().is_empty() {
						column(Vec::new()).height(Dim::Px(8.0))
					} else {
						wrapping(Label::new(data(line)))
					}
				});
				let height = if role == "document" { 220.0 } else { 120.0 };
				let body = scroll_view(data(label), column(lines).gap(Space::S1));
				card_with(Space::S3, Space::S2, [body.height(Dim::Px(height - 24.0))])
			}
			_ => wrapping(Label::new(data(content))),
		};
		Some(element)
	}

	fn image(&self, node: &Node) -> Option<Element<Msg>> {
		let label = match text(node, "alt") {
			"" => self.fill(text(node, "label")),
			alt => self.fill(alt),
		};
		let art = Art::parse(prop(node, "art"), &label)?;
		let panel = colour(text(node, "panel"));
		let art = if text(node, "variant") == "hero" {
			art.hero(panel, colour(text(node, "ground")))
		} else {
			art.on_panel(panel)
		};
		Some(
			Element::from(art).align_self(if text(node, "variant") == "hero" {
				Align::Stretch
			} else {
				Align::Start
			}),
		)
	}

	fn billboard(&self, node: &Node) -> Element<Msg> {
		let captions: Vec<(String, String, Option<&Value>)> = match prop(node, "captions") {
			Some(Value::Array(list)) => list
				.iter()
				.filter_map(Value::as_object)
				.map(|c| {
					let field =
						|k: &str| c.get(k).and_then(Value::as_str).unwrap_or("").to_string();
					(field("title"), field("text"), c.get("art"))
				})
				.collect(),
			_ if !text(node, "text").is_empty() => {
				vec![(String::new(), text(node, "text").to_string(), None)]
			}
			_ => Vec::new(),
		};
		let mut parts = Vec::new();
		if !captions.is_empty() {
			let (title, body, art) = &captions[self.page.caption() % captions.len()];
			if let Some(art) = Art::parse(art.or_else(|| prop(node, "art")), "") {
				parts.push(Element::from(art));
			}
			if !title.is_empty() {
				parts.push(wrapping(
					Label::new(data(self.fill(title)))
						.style("app-card-title")
						.tone(LabelTone::Bright),
				));
			}
			if !body.is_empty() {
				parts.push(wrapping(Label::new(data(self.fill(body)))));
			}
		}
		let label = self.fill(text(node, "label"));
		let card = card_with(Space::S4, Space::S2, parts);
		if label.is_empty() {
			card
		} else {
			card.region(Region::new("billboard", data(label)))
		}
	}

	fn fraction(&self, node: &Node) -> f32 {
		let source = match text(node, "source") {
			"" => text(node, "meter"),
			source => source,
		};
		let value = match self.page.progress() {
			Some(p) => match source {
				"file" => p.file_fraction,
				"free_space" => p.free_fraction,
				_ => p.total,
			},
			None if source == "free_space" => 1.0,
			None => 0.0,
		};
		value.clamp(0.0, 1.0) as f32
	}

	fn meter(&self, node: &Node) -> Element<Msg> {
		let label = self.fill(text(node, "label"));
		let mut parts = Vec::new();
		if node.kind == "progress" && text(node, "role") == "steps" {
			let max = number(node, "max", 8.0).max(1.0);
			let value = number(node, "value", 1.0);
			let line = match text(node, "text") {
				"" => words::step_of(value, max),
				line => self.fill(line),
			};
			parts.push(wrapping(
				Label::new(data(line))
					.style("ui-sm")
					.tone(LabelTone::Secondary),
			));
			parts.push(
				ProgressBar::determinate(data(label), (value / max).clamp(0.0, 1.0) as f32).into(),
			);
			return column(parts).gap(Space::S1);
		}
		let fraction = self.fraction(node);
		let low = prop(node, "low_below")
			.and_then(Value::as_f64)
			.is_some_and(|below| f64::from(fraction) < below);
		// Lintel's bar draws its own label and percentage above the track.
		let mut bar = ProgressBar::determinate(data(label), fraction);
		if low {
			bar = bar.tone(ProgressTone::Warning);
		}
		parts.push(bar.into());
		// Under the track, and silent: the bar already says how far it is.
		if node.kind == "progress"
			&& let Some(art) = Art::parse(prop(node, "art"), "")
		{
			parts.push(art.along(fraction).into());
		}
		let caption = if low && !text(node, "warn_label").is_empty() {
			self.fill(text(node, "warn_label"))
		} else {
			self.fill(text(node, "caption"))
		};
		let percent = format!("{}%", (fraction * 100.0).round());
		if !caption.is_empty() && caption != percent {
			parts.push(wrapping(
				Label::new(data(caption))
					.style("ui-sm")
					.tone(LabelTone::Secondary),
			));
		}
		column(parts).gap(Space::S1)
	}

	fn button(&self, node: &Node, path: &str) -> Element<Msg> {
		let label = self.fill(text(node, "label"));
		let action = match text(node, "action") {
			"" => "next".to_string(),
			action => action.to_string(),
		};
		let variant = if text(node, "variant") == "link" {
			ButtonVariant::Ghost
		} else if flag(node, "default") {
			ButtonVariant::Primary
		} else {
			ButtonVariant::Secondary
		};
		let button = Element::from(
			Button::new(data(label.clone()))
				.variant(variant)
				.on_press(Msg::Act(action)),
		)
		.disabled(self.off(path));
		if self.default.as_deref() == Some(path) {
			button.region(Region::new(DEFAULT_REGION, data(label)))
		} else {
			button
		}
	}

	fn group_label(&self, label: &str) -> Option<Element<Msg>> {
		(!label.is_empty()).then(|| {
			wrapping(
				Label::new(data(label.to_string()))
					.style("ui-base")
					.tone(LabelTone::Bright),
			)
		})
	}

	fn checklist(&self, node: &Node, path: &str) -> Element<Msg> {
		let key = key_of(node, path);
		let list = items(node, self.page);
		let label = self.fill(text(node, "label"));
		let ticked: Vec<String> = match self.page.values().get(&key) {
			Some(Value::Array(on)) => on
				.iter()
				.map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_string))
				.collect(),
			_ => list
				.iter()
				.filter(|i| i.checked)
				.map(|i| i.id.clone())
				.collect(),
		};
		let toggle = text(node, "control") == "toggle";
		let cards = flag(node, "cards");
		let off = self.off(path);
		let mut parts: Vec<Element<Msg>> = self.group_label(&label).into_iter().collect();
		for item in list {
			let on = item.required || ticked.contains(&item.id);
			let (k, id) = (key.clone(), item.id.clone());
			let name = data(self.fill(&item.label));
			let control: Element<Msg> = if toggle {
				Switch::new(name, on)
					.on_change(move |on| Msg::Tick {
						key: k.clone(),
						id: id.clone(),
						on,
					})
					.into()
			} else {
				Checkbox::new(name, on)
					.on_change(move |on| Msg::Tick {
						key: k.clone(),
						id: id.clone(),
						on,
					})
					.into()
			};
			let control = control.disabled(off || item.required);
			let mut cell = vec![control];
			if !item.description.is_empty() {
				cell.push(wrapping(
					Label::new(data(self.fill(&item.description)))
						.style("ui-sm")
						.tone(LabelTone::Secondary),
				));
			}
			parts.push(if cards {
				card_with(Space::S3, Space::S1, cell)
			} else {
				column(cell).gap(Space::S1)
			});
		}
		let group = column(parts).gap(Space::S2).align(Align::Stretch);
		self.mark_first(group, path, &label)
	}

	fn radio(&self, node: &Node, path: &str) -> Element<Msg> {
		let key = key_of(node, path);
		let list = items(node, self.page);
		let label = self.fill(text(node, "label"));
		let chosen = match self.page.values().get(&key) {
			Some(Value::String(s)) => Some(s.clone()),
			Some(other) if !other.is_null() => Some(other.to_string()),
			_ => Some(text(node, "default").to_string()).filter(|d| !d.is_empty()),
		};
		let selected = chosen.and_then(|c| list.iter().position(|i| i.id == c));
		let ids: Vec<String> = list.iter().map(|i| i.id.clone()).collect();
		let options = list
			.iter()
			.map(|i| RadioOption::new(data(self.fill(&i.label))));
		let group = Element::from(
			RadioGroup::new(data(label.clone()), options)
				.selected(selected)
				.on_select(move |index| {
					Msg::Set(
						key.clone(),
						Value::String(ids.get(index).cloned().unwrap_or_default()),
					)
				}),
		)
		.disabled(self.off(path));
		self.labelled(&label, self.mark_first(group, path, &label))
	}

	/// A control under its visible label, as WinUI's headers sit; the control keeps the label as
	/// its accessible name.
	fn labelled(&self, label: &str, control: Element<Msg>) -> Element<Msg> {
		match self.group_label(label) {
			Some(heading) => column([heading, control])
				.gap(Space::S1)
				.align(Align::Stretch),
			None => control,
		}
	}

	fn field(&self, node: &Node, path: &str) -> Element<Msg> {
		let key = key_of(node, path);
		let label = self.fill(text(node, "label"));
		let current = match self.page.values().get(&key) {
			Some(Value::String(s)) => s.clone(),
			Some(Value::Null) | None => text(node, "default").to_string(),
			Some(other) => other.to_string(),
		};
		let off = self.off(path);
		if let Some(Value::Array(options)) = prop(node, "options") {
			let list: Vec<Item> = options
				.iter()
				.enumerate()
				.map(|(i, v)| item_of(v, i))
				.collect();
			let ids: Vec<String> = list.iter().map(|i| i.id.clone()).collect();
			let selected = list.iter().position(|i| i.id == current);
			let open_key = key.clone();
			let dropdown = Element::from(
				Dropdown::new(
					data(label.clone()),
					list.iter()
						.map(|i| DropdownOption::new(data(self.fill(&i.label)))),
				)
				.selected(selected)
				.open(self.page.open_dropdown() == Some(key.as_str()))
				.on_open_change(move |open| Msg::Open(open_key.clone(), open))
				.on_select(move |index| {
					Msg::Set(
						key.clone(),
						Value::String(ids.get(index).cloned().unwrap_or_default()),
					)
				}),
			)
			.disabled(off);
			return self.labelled(&label, self.mark_first(dropdown, path, &label));
		}
		let set_key = key.clone();
		let field = Element::from(
			TextField::new(data(label.clone()), self.fill(&current))
				.on_change(move |value| Msg::Set(set_key.clone(), Value::String(value)))
				// A text field takes Enter itself; only buttons, links and lists keep it from the
				// default button.
				.on_submit(Msg::Default),
		)
		.disabled(off);
		let field = self.mark_first(field, path, &label);
		let browse = text(node, "browse");
		if node.kind != "path" || browse.is_empty() {
			return self.labelled(&label, field);
		}
		let browse_label = match browse {
			"true" => words::BROWSE.to_string(),
			b => self.fill(b),
		};
		let row = row([
			field.grow(1.0),
			Element::from(
				Button::new(data(browse_label))
					.variant(ButtonVariant::Secondary)
					.on_press(Msg::Browse(key)),
			)
			.disabled(off),
		])
		.gap(Space::S2)
		.align(Align::End);
		self.labelled(&label, row)
	}
}

/// A label that wraps at the width its column gives it.
fn wrapping(label: Label) -> Element<Msg> {
	Element::from(label.wrap(true))
}

/// The keys every page answers: Enter and Ctrl+Enter press the default button, Esc cancels, Alt+Left
/// is Back, and Alt with a button's `hotkey` presses that button.
fn shortcuts(page: &Page) -> Shortcuts<Msg> {
	let mut table = Shortcuts::new()
		.bind(Shortcut::named(NamedKey::Enter), Msg::Default)
		.bind(Shortcut::named(NamedKey::Enter).with_ctrl(), Msg::Default)
		.bind(Shortcut::named(NamedKey::Escape), Msg::Escape)
		.bind(Shortcut::named(NamedKey::ArrowLeft).with_alt(), Msg::Back);
	for button in page.buttons() {
		if let Some(letter) = button.hotkey {
			table = table.bind(
				Shortcut::plain(ShortcutKey::Char(letter)).with_alt(),
				Msg::Act(button.action),
			);
		}
	}
	table
}

/// The whole window for `page`: the title bar (last in the Tab order, drawn on top), the side
/// rail, the body in the main landmark, the status meters and the footer.
pub fn build(page: &Page, chrome: &Chrome) -> Element<Msg> {
	let title = page.title();
	let Some(root) = page.layout() else {
		return window(
			page,
			chrome,
			&title,
			Vec::new(),
			column(Vec::new()),
			None,
			None,
		);
	};
	let parts = split(root);
	let build = Build {
		page,
		first: page.first_input(),
		default: page.default_button().map(|b| b.path),
	};

	let mut body: Vec<Element<Msg>> = page
		.view()
		.problems
		.iter()
		.map(|problem| wrapping(Label::new(data(problem.clone())).tone(LabelTone::Error)))
		.collect();
	body.extend(parts.body.iter().filter_map(|(n, p)| build.node(n, p)));
	let product = page.info().product.name.clone();
	let content = scroll(
		column(body)
			.gap(Space::S4)
			.padding(Padding::all(Space::S6))
			.align(Align::Stretch),
	)
	.grow(1.0)
	.region(Region::new(PAGE_REGION, data(product)).landmark(Landmark::Main));

	let side = (!parts.side.is_empty()).then(|| {
		let label = match parts.side_label.as_str() {
			"" => words::STEPS.to_string(),
			label => page.fill(label),
		};
		let rail = column(parts.side.iter().filter_map(|(n, p)| build.node(n, p)))
			.gap(Space::S2)
			.padding(Padding::symmetric(Space::S5, Space::S5))
			.align(Align::Stretch);
		stack([Element::new(Fill::Rail), rail])
			.width(Dim::Px(220.0))
			.region(Region::new("side", data(label)).landmark(Landmark::Navigation))
	});

	let status = (!parts.status.is_empty()).then(|| {
		column(parts.status.iter().filter_map(|(n, p)| build.node(n, p)))
			.gap(Space::S2)
			.padding(Padding::symmetric(Space::S6, Space::S2))
	});

	let mut notes = Vec::new();
	let mut buttons = Vec::new();
	for (footer, path) in &parts.footer {
		let children: Vec<(&Node, String)> = if footer.kind == "button" {
			vec![(*footer, path.clone())]
		} else {
			footer
				.children
				.iter()
				.enumerate()
				.map(|(i, c)| (c, child_path(path, i)))
				.collect()
		};
		for (child, child_path) in children {
			let element = build.node(child, &child_path);
			match (child.kind.as_str(), element) {
				("button", Some(e)) => buttons.push(e.width(Dim::Auto).min_width(Dim::Px(96.0))),
				(_, Some(e)) => notes.push(e),
				_ => {}
			}
		}
	}
	let footer = (!notes.is_empty() || !buttons.is_empty()).then(|| {
		let mut cells = vec![column(notes).gap(Space::S1).grow(1.0).shrink(1.0)];
		cells.extend(buttons);
		let bar = row(cells)
			.gap(Space::S2)
			.padding(Padding::symmetric(Space::S6, Space::S4))
			.align(Align::Center);
		stack([Element::new(Fill::Footer), bar])
	});

	window(
		page,
		chrome,
		&title,
		side.into_iter().collect(),
		content,
		status,
		footer,
	)
}

fn window(
	page: &Page,
	chrome: &Chrome,
	title: &str,
	side: Vec<Element<Msg>>,
	content: Element<Msg>,
	status: Option<Element<Msg>>,
	footer: Option<Element<Msg>>,
) -> Element<Msg> {
	let mut middle = side;
	middle.push(content);
	let mut rows = Vec::new();
	if chrome.style.is_some() {
		rows.push(column(Vec::new()).height(Dim::Px(chrome.bar_height as f32)));
	}
	rows.push(
		row(middle)
			.grow(1.0)
			.align(Align::Stretch)
			.min_height(Dim::Px(0.0)),
	);
	rows.extend(status);
	rows.extend(footer);
	let main = column(rows).align(Align::Stretch);
	let root = match chrome.style {
		// The title bar comes after the page in the tree, so Tab reaches the caption buttons last;
		// it is drawn over the strut left for it at the top.
		Some(style) => {
			let bar = TitleBar::new()
				.title(data(title.to_string()))
				.controls_style(style)
				.title_align(
					if matches!(style, ControlsStyle::Win11 | ControlsStyle::Win10) {
						TitleAlign::Start
					} else {
						TitleAlign::Center
					},
				)
				.button_layout(ButtonLayout {
					start: Vec::new(),
					end: vec![ChromeButton::Minimise, ChromeButton::Close],
				});
			stack([
				main,
				column([Element::from(bar)])
					.height(Dim::Px(chrome.bar_height as f32))
					.align_self(Align::Start),
			])
		}
		None => main,
	};
	ShortcutHost::new(Rc::new(shortcuts(page)), None).wrap(root)
}

/// A spacer that keeps a row's end-aligned children at the end; re-exported for the runner's own
/// screens, which use the same footer.
pub fn footer_spacer() -> Element<Msg> {
	spacer()
}
