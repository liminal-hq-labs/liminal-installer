// The node schema: every layout node kind, the properties it reads and the children it accepts.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! One table of the node kinds in `SPEC.md` section 6 (Table 2) and the properties each reads
//! (Table 3), as data. The Studio's inspector, insert palette and drop rules read it, and the
//! `unknown-property` check uses it to catch a typo such as `lable`. SPEC stays the source: a test
//! parses its two tables and fails when a kind or a property named there is missing here.
//!
//! A node's `bind` is a field of the node, not a property, so a kind that binds state lists a
//! property named `bind` of type [`PropType::Bind`]. `children` and `overrides` are not properties.

use std::sync::OnceLock;

use serde::Serialize;

/// What a property holds, which decides the field the inspector draws for it.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PropType {
	/// A line of text.
	Text,
	/// A text that may hold `{placeholders}` such as `{product.version}`.
	PlaceholderText,
	Number,
	Bool,
	/// One of `PropSpec::values`.
	Enum,
	/// Pixel or vector art (`{ width, height, scale, rects }` or `{ viewBox, shapes }`).
	Art,
	/// A colour as `#rrggbb`.
	Colour,
	/// The name of a state field or engine value.
	Bind,
	/// Inline `{id, label, ...}` entries, or the name of a list.
	Items,
	/// A list of records edited as a whole, such as a billboard's captions.
	List,
	/// A condition expression (`SPEC.md` section 5).
	Condition,
	/// A path to an asset or a project file.
	Asset,
}

/// One property a node may carry.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PropSpec {
	pub name: String,
	#[serde(rename = "type")]
	pub ty: PropType,
	/// The accepted values of an `enum` property, otherwise empty.
	pub values: Vec<String>,
	/// The renderers that read it, or empty when every renderer does.
	pub renderers: Vec<String>,
	/// One line of help, in English.
	pub help: String,
}

/// One node kind: what it is, what it reads and what it holds.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NodeKindSpec {
	pub kind: String,
	/// One line of help, in English.
	pub help: String,
	/// The kinds it accepts as children, empty for a node that holds none.
	pub accepts: Vec<String>,
	/// The renderers that draw it, or empty when every renderer does.
	pub renderers: Vec<String>,
	/// True for `custom`, whose properties belong to the theme that draws it, so no property is
	/// reported as unknown on it.
	pub open_properties: bool,
	/// The properties it reads, beside the ones every node reads.
	pub props: Vec<PropSpec>,
}

impl NodeKindSpec {
	/// Whether the node holds children.
	pub fn is_container(&self) -> bool {
		!self.accepts.is_empty()
	}
}

/// The whole schema.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NodeSchema {
	pub kinds: Vec<NodeKindSpec>,
	/// The properties every node reads, whatever its kind.
	pub common: Vec<PropSpec>,
}

impl NodeSchema {
	pub fn kind(&self, kind: &str) -> Option<&NodeKindSpec> {
		self.kinds.iter().find(|k| k.kind == kind)
	}

	/// The property a node of `kind` reads under `name`, from its own list or the common one.
	pub fn prop(&self, kind: &str, name: &str) -> Option<&PropSpec> {
		self.kind(kind)
			.and_then(|k| k.props.iter().find(|p| p.name == name))
			.or_else(|| self.common.iter().find(|p| p.name == name))
	}

	/// Whether a node of `parent` kind accepts a child of `child` kind.
	pub fn accepts(&self, parent: &str, child: &str) -> bool {
		self.kind(parent)
			.is_some_and(|k| k.accepts.iter().any(|c| c == child))
	}

	/// The property names closest to `name` on a node of `kind`, for a "did you mean" hint.
	pub fn suggest(&self, kind: &str, name: &str) -> Option<&str> {
		let own = self.kind(kind).into_iter().flat_map(|k| k.props.iter());
		own.chain(self.common.iter())
			.map(|p| (edit_distance(name, &p.name), p.name.as_str()))
			.filter(|(d, p)| *d <= 2.max(p.len() / 4))
			.min_by_key(|(d, _)| *d)
			.map(|(_, p)| p)
	}
}

fn edit_distance(a: &str, b: &str) -> usize {
	let a: Vec<char> = a.chars().collect();
	let b: Vec<char> = b.chars().collect();
	let mut prev: Vec<usize> = (0..=b.len()).collect();
	for (i, ca) in a.iter().enumerate() {
		let mut row = vec![i + 1];
		for (j, cb) in b.iter().enumerate() {
			let cost = usize::from(ca != cb);
			row.push((prev[j] + cost).min(prev[j + 1] + 1).min(row[j] + 1));
		}
		prev = row;
	}
	prev[b.len()]
}

fn prop(name: &str, ty: PropType, help: &str) -> PropSpec {
	PropSpec {
		name: name.into(),
		ty,
		values: Vec::new(),
		renderers: Vec::new(),
		help: help.into(),
	}
}

fn choice(name: &str, values: &[&str], help: &str) -> PropSpec {
	PropSpec {
		values: values.iter().map(|v| (*v).into()).collect(),
		..prop(name, PropType::Enum, help)
	}
}

fn text(name: &str, help: &str) -> PropSpec {
	prop(name, PropType::PlaceholderText, help)
}

fn kind(
	kind: &str,
	help: &str,
	accepts: &[&str],
	renderers: &[&str],
	props: Vec<PropSpec>,
) -> NodeKindSpec {
	NodeKindSpec {
		kind: kind.into(),
		help: help.into(),
		accepts: accepts.iter().map(|k| (*k).into()).collect(),
		renderers: renderers.iter().map(|r| (*r).into()).collect(),
		open_properties: false,
		props,
	}
}

/// What a `dialog`, `window`, `backdrop` or `stack` may hold: content and controls, and a `slot`
/// (which only has a meaning in a theme's stage).
const CONTENT: &[&str] = &[
	"stack",
	"grid",
	"text",
	"image",
	"billboard",
	"meter",
	"slot",
	"button",
	"checklist",
	"radio",
	"field",
	"path",
	"progress",
	"custom",
];

/// Where a `backdrop` may also put a window or dialog.
const BACKDROP: &[&str] = &[
	"dialog",
	"window",
	"stack",
	"grid",
	"text",
	"image",
	"billboard",
	"meter",
	"slot",
	"button",
	"checklist",
	"radio",
	"field",
	"path",
	"progress",
	"custom",
];

fn build() -> NodeSchema {
	use PropType::*;
	let items_help = "Inline entries `{id, label, description, required, checked, badges}`, or the name of a list such as `components`.";
	let common = vec![
		prop(
			"label",
			Text,
			"The accessible name of the node; a control needs one.",
		),
		choice(
			"region",
			&["side", "footer", "hints", "status"],
			"Where a child of a dialog, window or backdrop sits: art beside the content, the button row, a key-hint bar or the status meters.",
		),
		prop(
			"show_on",
			List,
			"In a theme's stage: step ids or step types the node is drawn on.",
		),
		prop(
			"hide_on",
			List,
			"In a theme's stage: step ids or step types the node is left out of.",
		),
		prop(
			"name",
			Text,
			"An alternative to `label` for the accessible name.",
		),
		prop("id", Text, "An identifier for the node."),
	];
	let kinds = vec![
		kind(
			"window",
			"A titled window, as the classic setup looks draw one.",
			CONTENT,
			&[],
			vec![
				text("title", "The title bar text."),
				prop("icon", Art, "A title-bar icon."),
				text("caption", "A line of text under the window."),
				choice(
					"border",
					&["double", "rounded", "single"],
					"The frame style.",
				),
				prop(
					"style",
					Text,
					"The look to draw this page in, such as `win11`.",
				),
			],
		),
		kind(
			"backdrop",
			"Fills the screen behind a dialog, as in the classic setup look.",
			BACKDROP,
			&[],
			vec![
				text("title", "The wordmark."),
				text("subtitle", "The wordmark's second line."),
				text("credit", "The credit line."),
				prop(
					"width",
					Number,
					"In a stage, the width in pixels of the area a web window's page fills.",
				),
				prop(
					"height",
					Number,
					"In a stage, the height in pixels of the area a web window's page fills.",
				),
				text("taskbar", "The taskbar label of a classic look."),
				prop("fill", Text, "The DOS fill character."),
				prop("charset", Text, "The character set of a text-mode look."),
				prop(
					"style",
					Text,
					"The look to draw this page in, such as `win11`.",
				),
			],
		),
		kind(
			"dialog",
			"A bordered dialog in the middle of the screen.",
			CONTENT,
			&[],
			vec![
				text("title", "The title shown in the border."),
				choice(
					"border",
					&["double", "rounded", "single"],
					"The border style.",
				),
				prop("shadow", Bool, "Draw a drop shadow."),
				prop("width", Number, "The width in cells or pixels."),
				prop(
					"style",
					Text,
					"The look to draw this page in, such as `win11`.",
				),
			],
		),
		kind(
			"stack",
			"Children in a row or a column.",
			CONTENT,
			&[],
			vec![
				choice(
					"direction",
					&["column", "row", "vertical", "horizontal"],
					"Whether children run down or across.",
				),
				prop("gap", Number, "The space between children."),
				choice(
					"align",
					&["start", "centre", "end"],
					"Where children sit along the main axis.",
				),
				prop("group", Text, "A name that groups related stacks."),
			],
		),
		kind(
			"grid",
			"Children in cells.",
			CONTENT,
			&[],
			vec![
				prop("columns", Number, "The number of columns (default 2)."),
				prop("gap", Number, "The space between cells."),
			],
		),
		kind(
			"text",
			"A line or a paragraph of text.",
			&[],
			&[],
			vec![
				text("text", "The words, which may hold `{placeholders}`."),
				choice(
					"role",
					&[
						"heading",
						"body",
						"caption",
						"error",
						"document",
						"summary",
						"title",
						"subtitle",
						"note",
						"step-item",
						"task",
					],
					"What the text is for, which decides how it is drawn.",
				),
				choice(
					"state",
					&["done", "current", "todo"],
					"The state of a step item.",
				),
				prop("key", Text, "The key a hint-bar entry names."),
				prop("source", Asset, "A project file shown as scrolling text."),
				prop("scroll", Bool, "Let a long text scroll."),
				prop(
					"lines",
					Number,
					"The height of scrolling text in lines (default 8).",
				),
				prop("icon", Art, "A small picture beside the text."),
				choice(
					"align",
					&["left", "centre", "right"],
					"Horizontal alignment.",
				),
			],
		),
		kind(
			"image",
			"Pixel or vector art, drawn as inline SVG.",
			&[],
			&[],
			vec![
				prop("art", Art, "The picture."),
				prop(
					"panel",
					Colour,
					"The colour of the side panel behind the art.",
				),
				prop("ground", Colour, "The colour of the ground under the art."),
				prop("alt", Text, "A text alternative for the picture."),
				prop("source", Asset, "A picture file in the project."),
				choice(
					"variant",
					&["hero"],
					"A `hero` image is a wide banner card.",
				),
			],
		),
		kind(
			"billboard",
			"Slides that rotate while files copy.",
			&[],
			&[],
			vec![
				prop(
					"captions",
					List,
					"Slides as `{title, text, art}`, shown in turn.",
				),
				prop("slides", List, "Theme assets shown as slides."),
				prop("items", Items, "Text slides."),
				prop("interval_seconds", Number, "Seconds each slide stays."),
				prop("bind", Bind, "The state that holds the index shown."),
			],
		),
		kind(
			"meter",
			"A live gauge fed by the engine.",
			&[],
			&[],
			vec![
				choice(
					"source",
					&["file", "total", "free_space"],
					"What it measures: the file being copied, the whole package or free space after the install.",
				),
				choice(
					"meter",
					&["file", "total", "free_space"],
					"An older spelling of `source`.",
				),
				text("caption", "A line of text with the gauge."),
				prop(
					"low_below",
					Number,
					"The fraction of the drive under which free space is Low (default 0.05).",
				),
				text(
					"warn_label",
					"The word shown when space is low (default Low).",
				),
				choice(
					"place",
					&["backdrop", "dialog"],
					"Where it is drawn: on the backdrop (the default in a stage) or inline in the page.",
				),
				prop("width", Number, "The width of the gauge."),
				prop(
					"bind",
					Bind,
					"The engine value it shows, `engine.meter.<source>`.",
				),
			],
		),
		kind(
			"slot",
			"In a theme's stage only: where the page's layout goes.",
			&[],
			&[],
			vec![],
		),
		kind(
			"button",
			"A button.",
			&[],
			&[],
			vec![
				prop(
					"action",
					Text,
					"What it does: `next`, `back`, `cancel`, `commit`, `finish` or `skip`.",
				),
				prop("default", Bool, "The button Enter chooses."),
				prop(
					"hotkey",
					Text,
					"The access key, underlined (classic) or coloured (DOS).",
				),
				prop("browse", Text, "The label of a Browse button."),
				prop(
					"enabled_when",
					Condition,
					"A condition; the button is disabled until it holds.",
				),
				choice(
					"variant",
					&["link"],
					"A `link` button draws as a hyperlink.",
				),
			],
		),
		kind(
			"checklist",
			"A list of items to tick.",
			&[],
			&[],
			vec![
				prop("items", Items, items_help),
				prop("options", Items, "A name for `items`."),
				prop("cards", Bool, "Draw each item as a card."),
				prop("sunken", Bool, "Draw the list sunken."),
				choice(
					"control",
					&["checkbox", "toggle"],
					"A `toggle` draws each item as a switch, for optional components.",
				),
				prop("bind", Bind, "The state that holds the ticked ids."),
			],
		),
		kind(
			"radio",
			"A group of choices, one of which is chosen.",
			&[],
			&[],
			vec![
				prop("options", Items, items_help),
				prop("items", Items, "A name for `options`."),
				prop("cards", Bool, "Draw each option as a card."),
				prop("sunken", Bool, "Draw the group sunken."),
				prop("default", Text, "The id chosen at first."),
				prop("bind", Bind, "The state that holds the chosen id."),
			],
		),
		kind(
			"field",
			"A line of text the person types.",
			&[],
			&[],
			vec![
				prop("default", Text, "The text at first."),
				prop("width", Number, "The width of the field."),
				prop(
					"placeholder",
					Text,
					"Faint text shown while the field is empty.",
				),
				prop("bind", Bind, "The state that holds the text."),
			],
		),
		kind(
			"path",
			"A folder or file path with a Browse button.",
			&[],
			&[],
			vec![
				choice("mode", &["directory", "file"], "What it picks."),
				prop("browse", Text, "The label of the Browse button."),
				prop("hotkey", Text, "The access key of the Browse button."),
				prop("width", Number, "The width of the field."),
				prop(
					"placeholder",
					Text,
					"Faint text shown while the field is empty.",
				),
				prop("bind", Bind, "The state that holds the path."),
			],
		),
		kind(
			"progress",
			"A progress bar, or the steps list `role = \"steps\"`.",
			&[],
			&[],
			vec![
				choice(
					"role",
					&["steps"],
					"`steps` draws \"Step n of m\" with a block bar.",
				),
				prop("value", Number, "The current step."),
				prop("max", Number, "The number of steps."),
				text("text", "On the DOS artboard, the text of the side column."),
				text("caption", "A line of text with the bar."),
				prop("source", Text, "What the bar measures."),
				prop("width", Number, "The width of the bar."),
				prop("bind", Bind, "The engine value it shows."),
				prop(
					"art",
					Art,
					"A picture that moves along under the bar as it fills. Drawn by the web and canvas runners.",
				),
			],
		),
		NodeKindSpec {
			open_properties: true,
			..kind(
				"custom",
				"Theme-drawn content such as a game. Other renderers skip it.",
				&[],
				&["web", "canvas"],
				vec![],
			)
		},
	];
	NodeSchema { kinds, common }
}

/// The schema, built once.
pub fn node_schema() -> &'static NodeSchema {
	static SCHEMA: OnceLock<NodeSchema> = OnceLock::new();
	SCHEMA.get_or_init(build)
}

#[cfg(test)]
mod tests {
	use super::*;

	/// The backticked names of a table cell.
	fn names(cell: &str) -> Vec<String> {
		cell.split('`')
			.enumerate()
			.filter(|(i, _)| i % 2 == 1)
			.map(|(_, s)| s.to_owned())
			.collect()
	}

	/// The rows of the Markdown table that follows `after`, as cells, up to the line `Table N.`.
	fn rows(after: &str, until: &str) -> Vec<Vec<String>> {
		let spec = include_str!("../../../SPEC.md");
		let from = spec.find(after).expect("the SPEC text is there");
		let body = &spec[from..];
		let to = body.find(until).expect("the table ends");
		body[..to]
			.lines()
			.filter(|l| l.starts_with("| `"))
			.map(|l| {
				l.trim_matches('|')
					.split('|')
					.map(|c| c.trim().to_owned())
					.collect()
			})
			.collect()
	}

	#[test]
	fn every_kind_of_table_two_is_in_the_schema() {
		let schema = node_schema();
		let rows = rows("| Node | Notes |", "Table 2.");
		assert!(rows.len() >= 7, "the table was not read: {rows:?}");
		for row in rows {
			for k in names(&row[0]) {
				assert!(schema.kind(&k).is_some(), "SPEC Table 2 names `{k}`");
			}
		}
	}

	#[test]
	fn every_property_of_table_three_is_in_the_schema() {
		let schema = node_schema();
		let rows = rows("| Property | On | Meaning |", "Table 3. Node properties.");
		assert!(rows.len() >= 15, "the table was not read: {rows:?}");
		for row in rows {
			let kinds: Vec<String> = names(&row[1])
				.into_iter()
				.filter(|k| schema.kind(k).is_some())
				.collect();
			// A row whose "On" names no kind (`any child of ...`) is a common property.
			for p in names(&row[0]) {
				if kinds.is_empty() {
					assert!(
						schema.common.iter().any(|c| c.name == p),
						"SPEC Table 3 names common `{p}`"
					);
				}
				for k in &kinds {
					assert!(
						schema.prop(k, &p).is_some(),
						"SPEC Table 3 names `{p}` on `{k}`"
					);
				}
			}
		}
	}

	#[test]
	fn table_two_lists_every_kind_of_the_schema() {
		let table = rows("| Node | Notes |", "Table 2.");
		let named: Vec<String> = table.iter().flat_map(|r| names(&r[0])).collect();
		for k in &node_schema().kinds {
			assert!(named.contains(&k.kind), "`{}` is not in Table 2", k.kind);
		}
	}

	#[test]
	fn accepted_children_are_kinds_and_containers_are_the_ones_spec_names() {
		let schema = node_schema();
		for k in &schema.kinds {
			for c in &k.accepts {
				assert!(
					schema.kind(c).is_some(),
					"`{}` accepts unknown `{c}`",
					k.kind
				);
			}
		}
		let containers: Vec<&str> = schema
			.kinds
			.iter()
			.filter(|k| k.is_container())
			.map(|k| k.kind.as_str())
			.collect();
		assert_eq!(
			containers,
			["window", "backdrop", "dialog", "stack", "grid"]
		);
		assert!(schema.accepts("backdrop", "dialog"));
		assert!(!schema.accepts("dialog", "backdrop"));
		assert!(!schema.accepts("button", "text"));
	}

	#[test]
	fn enums_have_values_and_others_have_none() {
		for k in &node_schema().kinds {
			for p in k.props.iter().chain(node_schema().common.iter()) {
				assert_eq!(p.ty == PropType::Enum, !p.values.is_empty(), "{}", p.name);
				assert!(!p.help.is_empty(), "{} has no help", p.name);
			}
		}
	}

	#[test]
	fn a_typo_is_unknown_and_has_a_suggestion() {
		let schema = node_schema();
		assert!(schema.prop("button", "lable").is_none());
		assert_eq!(schema.suggest("button", "lable"), Some("label"));
		assert_eq!(schema.suggest("button", "zzzzzzzz"), None);
		assert!(schema.prop("button", "show_on").is_some());
	}

	#[test]
	fn every_property_the_examples_use_is_known() {
		// The layouts the repository ships are the best test that the schema is not too strict.
		let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
		let mut found = 0;
		let mut stack = vec![root];
		let mut unknown = Vec::new();
		while let Some(dir) = stack.pop() {
			for entry in std::fs::read_dir(&dir).unwrap().flatten() {
				let path = entry.path();
				if path.is_dir() {
					stack.push(path);
				} else if path.to_string_lossy().ends_with(".layout.json") {
					let layout: crate::Layout =
						serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
					found += 1;
					let mut nodes = vec![&layout.root];
					while let Some(n) = nodes.pop() {
						nodes.extend(&n.children);
						nodes.extend(n.overrides.values());
						for key in n.props.keys() {
							if node_schema().prop(&n.kind, key).is_none()
								&& !node_schema()
									.kind(&n.kind)
									.is_some_and(|k| k.open_properties)
							{
								unknown.push(format!("{} on {}", key, n.kind));
							}
						}
					}
				}
			}
		}
		assert!(found > 5);
		assert!(unknown.is_empty(), "unknown properties: {unknown:?}");
	}

	/// Writes the schema for the Studio UI next to the generated types. Runs with the bindings.
	#[cfg(feature = "ts")]
	#[test]
	fn export_bindings_node_schema_data() {
		let mut out = Vec::new();
		let format = serde_json::ser::PrettyFormatter::with_indent(b"\t");
		let mut ser = serde_json::Serializer::with_formatter(&mut out, format);
		node_schema().serialize(&mut ser).unwrap();
		let body = format!(
			"// Generated from `li-model`'s node schema by the protocol bindings test. Do not edit.\n\nimport type {{ NodeSchema }} from './NodeSchema';\n\nexport const NODE_SCHEMA: NodeSchema = {} as NodeSchema;\n",
			String::from_utf8(out).unwrap()
		);
		let dir = std::path::Path::new(env!("TS_RS_EXPORT_DIR"));
		std::fs::create_dir_all(dir).unwrap();
		std::fs::write(dir.join("NodeSchemaData.ts"), body).unwrap();
	}
}
