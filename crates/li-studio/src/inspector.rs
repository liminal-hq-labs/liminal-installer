// What the Layouts inspector's pickers read: files, art presets, swatches, placeholders and a check of one property value.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The rules behind the typed inspector live here, not in the web view. [`list_pickable_files`]
//! offers the project's pictures and text files, [`list_art_presets`] the pixel art a picture can
//! start from, [`list_swatches`] the colours of a look, [`list_placeholders`] the `{names}` a text
//! may hold, and [`check_prop`] says whether one property value is acceptable for its kind, with
//! what a DOS look would draw instead of a colour and the contrast against the look's panel.

use std::path::Path;

use li_model::{PropType, node_schema};
use li_render_tui::{nearest_vga, vga_rgb};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::error::StudioError;

/// The folders a file picker does not look in: built output and tool folders.
const SKIP_DIRS: &[&str] = &["dist", "target", "node_modules"];
/// How many files a listing returns at most.
const MAX_FILES: usize = 500;
/// How deep below `installer/` a listing looks.
const MAX_DEPTH: usize = 8;
/// The smallest contrast ratio the Studio accepts for a colour against its look's panel.
const MIN_CONTRAST: f64 = 3.0;

const PICTURE_EXTENSIONS: &[&str] = &["png", "bmp", "gif", "jpg", "jpeg", "svg"];
const TEXT_EXTENSIONS: &[&str] = &["txt", "md"];

/// What kind of file a picker lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
#[serde(rename_all = "lowercase")]
pub enum FileKind {
	/// A bitmap or an SVG, for an `image`'s `source`.
	Picture,
	/// A text file, for a `text`'s `source`.
	Text,
}

impl FileKind {
	/// Reads the wire name, `picture` or `text`.
	pub fn parse(name: &str) -> Result<Self, StudioError> {
		match name {
			"picture" => Ok(Self::Picture),
			"text" => Ok(Self::Text),
			other => Err(StudioError::invalid(
				"file kind",
				format!("`{other}` is not `picture` or `text`"),
			)),
		}
	}

	fn extensions(self) -> &'static [&'static str] {
		match self {
			Self::Picture => PICTURE_EXTENSIONS,
			Self::Text => TEXT_EXTENSIONS,
		}
	}
}

/// A file of the project's `installer/` folder a property can name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct PickableFile {
	/// The path below `installer/`, with `/` separators: the value a node stores.
	pub path: String,
	pub kind: FileKind,
	pub bytes: u64,
}

/// Lists the files below `root` (the project's `installer/` folder) of one kind, by path.
pub fn list_pickable_files(root: &Path, kind: FileKind) -> Vec<PickableFile> {
	let mut out = Vec::new();
	walk(root, root, kind, 0, &mut out);
	out.sort_by(|a, b| a.path.cmp(&b.path));
	out.truncate(MAX_FILES);
	out
}

fn walk(root: &Path, dir: &Path, kind: FileKind, depth: usize, out: &mut Vec<PickableFile>) {
	if depth > MAX_DEPTH {
		return;
	}
	let Ok(entries) = std::fs::read_dir(dir) else {
		return;
	};
	for entry in entries.flatten() {
		let name = entry.file_name().to_string_lossy().into_owned();
		if name.starts_with('.') {
			continue;
		}
		let Ok(meta) = entry.metadata() else { continue };
		let path = entry.path();
		if meta.is_dir() {
			if !SKIP_DIRS.contains(&name.as_str()) {
				walk(root, &path, kind, depth + 1, out);
			}
		} else if meta.is_file() {
			let extension = path
				.extension()
				.map(|e| e.to_string_lossy().to_ascii_lowercase())
				.unwrap_or_default();
			if kind.extensions().contains(&extension.as_str())
				&& let Ok(relative) = path.strip_prefix(root)
			{
				out.push(PickableFile {
					path: relative
						.components()
						.map(|c| c.as_os_str().to_string_lossy().into_owned())
						.collect::<Vec<_>>()
						.join("/"),
					kind,
					bytes: meta.len(),
				});
			}
		}
	}
}

/// A small picture the art picker can start from.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ArtPreset {
	pub id: String,
	/// What it shows, in English.
	pub name: String,
	/// The `art` value a node stores: `{ width, height, scale, rects }`.
	#[ts(type = "unknown")]
	pub art: Value,
}

fn pixel_art(width: u32, height: u32, scale: u32, rects: Value) -> Value {
	json!({ "width": width, "height": height, "scale": scale, "rects": rects })
}

/// The pixel art presets, the first being the one a new image starts with.
pub fn list_art_presets() -> Vec<ArtPreset> {
	let preset = |id: &str, name: &str, art: Value| ArtPreset {
		id: id.into(),
		name: name.into(),
		art,
	};
	vec![
		preset(
			"computer",
			"A computer",
			pixel_art(
				12,
				14,
				8,
				json!([
					[1, 1, 10, 7, "#c0c0c0"],
					[2, 2, 8, 5, "#0000aa"],
					[3, 3, 6, 1, "#ffffff"],
					[4, 9, 4, 1, "#808080"],
					[2, 10, 8, 2, "#c0c0c0"]
				]),
			),
		),
		preset(
			"disk",
			"A floppy disk",
			pixel_art(
				12,
				12,
				8,
				json!([
					[1, 1, 10, 10, "#000000"],
					[2, 1, 8, 4, "#c0c0c0"],
					[3, 2, 2, 2, "#000000"],
					[2, 7, 8, 4, "#ffffff"],
					[3, 8, 6, 1, "#808080"]
				]),
			),
		),
		preset(
			"folder",
			"A folder",
			pixel_art(
				12,
				10,
				8,
				json!([
					[1, 2, 5, 2, "#ffff55"],
					[1, 3, 10, 6, "#ffff55"],
					[1, 5, 10, 1, "#aa5500"],
					[1, 8, 10, 1, "#aa5500"]
				]),
			),
		),
		preset(
			"tick",
			"A tick",
			pixel_art(
				10,
				10,
				8,
				json!([
					[1, 5, 2, 2, "#00aa00"],
					[3, 6, 2, 2, "#00aa00"],
					[5, 4, 2, 2, "#00aa00"],
					[7, 2, 2, 2, "#00aa00"]
				]),
			),
		),
	]
}

/// One colour of a look's palette.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Swatch {
	pub name: String,
	/// `#rrggbb`.
	pub hex: String,
}

const VGA_NAMES: [&str; 16] = [
	"Black",
	"Blue",
	"Green",
	"Cyan",
	"Red",
	"Magenta",
	"Brown",
	"Light grey",
	"Dark grey",
	"Light blue",
	"Light green",
	"Light cyan",
	"Light red",
	"Light magenta",
	"Yellow",
	"White",
];

const GENERAL_SWATCHES: &[(&str, &str)] = &[
	("White", "#ffffff"),
	("Silver", "#c0c0c0"),
	("Grey", "#808080"),
	("Charcoal", "#323130"),
	("Black", "#000000"),
	("Navy", "#000080"),
	("Teal", "#008080"),
	("Blue", "#0078d4"),
	("Green", "#107c10"),
	("Amber", "#ffb900"),
	("Red", "#c42b1c"),
	("Purple", "#744da9"),
];

/// True when `renderer` draws on the 16 VGA colours.
pub fn is_vga_renderer(renderer: &str) -> bool {
	matches!(renderer, "tui-retro" | "tui")
}

fn hex_of((r, g, b): (u8, u8, u8)) -> String {
	format!("#{r:02x}{g:02x}{b:02x}")
}

/// The colours a look offers: the 16 VGA colours on a DOS look, a general set otherwise.
pub fn list_swatches(renderer: Option<&str>) -> Vec<Swatch> {
	if renderer.is_some_and(is_vga_renderer) {
		(0u8..16)
			.filter_map(|i| {
				vga_rgb(i).map(|rgb| Swatch {
					name: VGA_NAMES[usize::from(i)].into(),
					hex: hex_of(rgb),
				})
			})
			.collect()
	} else {
		GENERAL_SWATCHES
			.iter()
			.map(|(name, hex)| Swatch {
				name: (*name).into(),
				hex: (*hex).into(),
			})
			.collect()
	}
}

/// The colour of the panel a node sits on in a look, which a colour's contrast is measured against.
fn panel_colour(renderer: Option<&str>) -> &'static str {
	match renderer {
		Some("tui-retro" | "tui") => "#aaaaaa",
		Some("win16" | "win32-classic") => "#c0c0c0",
		_ => "#f3f3f3",
	}
}

/// A `{placeholder}` a text may hold, with what it stands for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct PlaceholderInfo {
	/// The name without braces, such as `product.version`.
	pub name: String,
	/// What it fills in, in English.
	pub help: String,
}

const PLACEHOLDERS: &[(&str, &str)] = &[
	("product.id", "The product's identifier."),
	("product.name", "The product's name."),
	("product.publisher", "The publisher's name."),
	("product.version", "The product's version."),
	("target.id", "The target being installed for."),
	("target.renderer", "The renderer of that target."),
	("target.os", "The target's operating system."),
	("target.arch", "The target's architecture."),
	("install.path", "The folder it installs to."),
	("install.size", "The space the chosen components take."),
	("system.free_space", "The free space on the drive."),
	(
		"system.free_space_after",
		"The free space left after the install.",
	),
	("progress.file", "The file being copied right now."),
	("progress.percent", "The percentage done."),
	("plan.summary", "A one-line summary of the plan."),
	("sound.detected", "The sound card the machine reported."),
	("feed.latest", "The newest version in the update feed."),
	("receipt.installed", "The version installed now."),
	("feed.notes", "The update's release notes."),
	("validate.problems", "The problems a page's script found."),
];

/// Every `{placeholder}` a screen fills in.
pub fn list_placeholders() -> Vec<PlaceholderInfo> {
	PLACEHOLDERS
		.iter()
		.map(|(name, help)| PlaceholderInfo {
			name: (*name).into(),
			help: (*help).into(),
		})
		.collect()
}

/// How serious one finding about a value is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
#[serde(rename_all = "lowercase")]
pub enum NoteSeverity {
	/// The value cannot be saved.
	Error,
	/// It can be saved, and the person should know.
	Warning,
	/// Something about how a look draws it.
	Info,
}

/// One finding about a value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct PropNote {
	pub severity: NoteSeverity,
	/// A short stable code, such as `bad-colour` or `vga-snap`.
	pub code: String,
	/// One line, in English.
	pub message: String,
}

/// The result of checking one property value.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct PropCheck {
	/// False when a note is an error: the value should not be saved.
	pub ok: bool,
	pub notes: Vec<PropNote>,
	/// The value in its normal form (a colour as lowercase `#rrggbb`), when it differs from the one given.
	#[ts(type = "unknown", optional)]
	pub value: Option<Value>,
	/// For a colour on a DOS look, the VGA colour it is drawn as when that differs.
	#[ts(optional)]
	pub snapped: Option<String>,
	/// For a colour, the contrast ratio against the look's panel.
	#[ts(optional)]
	pub contrast: Option<f64>,
}

struct Notes(Vec<PropNote>);

impl Notes {
	fn add(&mut self, severity: NoteSeverity, code: &str, message: impl Into<String>) {
		self.0.push(PropNote {
			severity,
			code: code.into(),
			message: message.into(),
		});
	}
	fn error(&mut self, code: &str, message: impl Into<String>) {
		self.add(NoteSeverity::Error, code, message);
	}
}

/// `#rgb` or `#rrggbb` (any case) as red, green and blue.
fn parse_hex(text: &str) -> Option<(u8, u8, u8)> {
	let h = text.strip_prefix('#')?;
	if !h.is_ascii() {
		return None;
	}
	let byte = |s: &str| u8::from_str_radix(s, 16).ok();
	match h.len() {
		3 => {
			let d = |i: usize| byte(&h[i..=i]).map(|v| v * 17);
			Some((d(0)?, d(1)?, d(2)?))
		}
		6 => Some((byte(&h[0..2])?, byte(&h[2..4])?, byte(&h[4..6])?)),
		_ => None,
	}
}

fn luminance((r, g, b): (u8, u8, u8)) -> f64 {
	let channel = |v: u8| {
		let c = f64::from(v) / 255.0;
		if c <= 0.03928 {
			c / 12.92
		} else {
			((c + 0.055) / 1.055).powf(2.4)
		}
	};
	0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
}

/// The WCAG contrast ratio of two colours, 1 to 21.
fn contrast_ratio(a: (u8, u8, u8), b: (u8, u8, u8)) -> f64 {
	let (la, lb) = (luminance(a), luminance(b));
	(la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

fn check_colour(value: &Value, renderer: Option<&str>, notes: &mut Notes, out: &mut PropCheck) {
	let Some(text) = value.as_str() else {
		notes.error("bad-colour", "A colour is written as #rrggbb.");
		return;
	};
	let Some(rgb) = parse_hex(text.trim()) else {
		notes.error(
			"bad-colour",
			format!("`{text}` is not a colour; write it as #rrggbb."),
		);
		return;
	};
	let normal = hex_of(rgb);
	if normal != text {
		out.value = Some(Value::String(normal.clone()));
	}
	if renderer.is_some_and(is_vga_renderer)
		&& let Some(nearest) = nearest_vga(&normal).and_then(vga_rgb).map(hex_of)
		&& nearest != normal
	{
		notes.add(
			NoteSeverity::Info,
			"vga-snap",
			format!("The DOS look draws {normal} as the nearest VGA colour, {nearest}."),
		);
		out.snapped = Some(nearest);
	}
	// A DOS look draws the snapped colour, so its contrast is the snapped colour's.
	let drawn = out.snapped.as_deref().and_then(parse_hex).unwrap_or(rgb);
	let ratio = contrast_ratio(
		drawn,
		parse_hex(panel_colour(renderer)).unwrap_or((255, 255, 255)),
	);
	out.contrast = Some((ratio * 10.0).round() / 10.0);
	if ratio < MIN_CONTRAST {
		notes.add(
			NoteSeverity::Warning,
			"low-contrast",
			format!(
				"The contrast against the panel is {:.1}:1, under {MIN_CONTRAST:.0}:1.",
				ratio
			),
		);
	}
}

fn check_art(value: &Value, notes: &mut Notes) {
	let Some(art) = value.as_object() else {
		notes.error("bad-art", "Art is an object: pixel art or vector shapes.");
		return;
	};
	if let Some(rects) = art.get("rects") {
		for key in ["width", "height"] {
			if !art
				.get(key)
				.and_then(Value::as_f64)
				.is_some_and(|v| v >= 1.0)
			{
				notes.error(
					"bad-art",
					format!("Pixel art needs a `{key}` of 1 or more."),
				);
			}
		}
		let Some(list) = rects.as_array() else {
			notes.error("bad-art", "`rects` is a list of [x, y, w, h, colour].");
			return;
		};
		for (i, rect) in list.iter().enumerate() {
			let ok = rect.as_array().is_some_and(|r| {
				r.len() == 5
					&& r[..4].iter().all(Value::is_number)
					&& r[4].as_str().is_some_and(|c| parse_hex(c).is_some())
			});
			if !ok {
				notes.error(
					"bad-art",
					format!("Rect {} is not [x, y, w, h, \"#rrggbb\"].", i + 1),
				);
				break;
			}
		}
	} else if art.contains_key("shapes") {
		if !art.get("shapes").is_some_and(Value::is_array) || !art.contains_key("viewBox") {
			notes.error(
				"bad-art",
				"Vector art needs a `viewBox` and a list of `shapes`.",
			);
		}
	} else {
		notes.error("bad-art", "Art needs `rects` (pixel) or `shapes` (vector).");
	}
}

fn check_items(value: &Value, notes: &mut Notes) {
	match value {
		Value::String(name) if !name.trim().is_empty() => {}
		Value::String(_) => notes.error("bad-items", "The name of a list is empty."),
		Value::Array(items) => {
			let mut seen = std::collections::BTreeSet::new();
			for (i, item) in items.iter().enumerate() {
				let Some(id) = item
					.get("id")
					.and_then(Value::as_str)
					.filter(|s| !s.is_empty())
				else {
					notes.error("bad-items", format!("Entry {} needs an `id`.", i + 1));
					return;
				};
				if !seen.insert(id.to_owned()) {
					notes.error("duplicate-item-id", format!("The id `{id}` is used twice."));
				}
				// A badge is `{ text, tone }`: a renderer reads its `text`.
				let badges_ok = item.get("badges").is_none_or(|b| {
					b.as_array().is_some_and(|list| {
						list.iter()
							.all(|badge| badge.get("text").is_some_and(Value::is_string))
					})
				});
				if !badges_ok {
					notes.error(
						"bad-items",
						format!(
							"The badges of `{id}` are entries like {{ \"text\": \"optional\" }}."
						),
					);
				}
			}
		}
		_ => notes.error(
			"bad-items",
			"Items are a list of entries, or the name of a list.",
		),
	}
}

fn check_placeholders(text: &str, notes: &mut Notes) {
	let known: Vec<&str> = PLACEHOLDERS.iter().map(|(n, _)| *n).collect();
	let mut rest = text;
	while let Some(open) = rest.find('{') {
		let after = &rest[open + 1..];
		let Some(close) = after.find('}') else { break };
		let name = &after[..close];
		let shaped = name.contains('.')
			&& name
				.chars()
				.all(|c| c.is_ascii_lowercase() || c == '.' || c == '_');
		if shaped && !known.contains(&name) {
			notes.add(
				NoteSeverity::Warning,
				"unknown-placeholder",
				format!("`{{{name}}}` is not a value a screen fills in; it stays as written."),
			);
		}
		rest = &after[close + 1..];
	}
}

fn check_file(root: &Path, text: &str, notes: &mut Notes) {
	if text.is_empty() {
		return;
	}
	let path = Path::new(text);
	if path.is_absolute()
		|| text.contains('\\')
		|| path
			.components()
			.any(|c| matches!(c, std::path::Component::ParentDir))
	{
		notes.error(
			"outside-project",
			"A file is named by a path inside the project's installer folder.",
		);
	} else if !root.join(path).is_file() {
		notes.add(
			NoteSeverity::Warning,
			"missing-file",
			format!("`{text}` is not a file in the project."),
		);
	}
}

/// Checks `value` as the property `name` of a node of `kind`. `renderer` names the look the value is
/// drawn in, which decides the colour palette and contrast. `root` is the project's `installer/` folder.
pub fn check_prop(
	root: &Path,
	kind: &str,
	name: &str,
	value: &Value,
	renderer: Option<&str>,
) -> Result<PropCheck, StudioError> {
	let schema = node_schema();
	if schema.kind(kind).is_none() {
		return Err(StudioError::NotFound(format!("node kind `{kind}`")));
	}
	let mut notes = Notes(Vec::new());
	let mut out = PropCheck {
		ok: true,
		notes: Vec::new(),
		value: None,
		snapped: None,
		contrast: None,
	};
	match schema.prop(kind, name) {
		None => {
			let hint = schema
				.suggest(kind, name)
				.map(|s| format!("; did you mean `{s}`?"))
				.unwrap_or_default();
			let open = schema.kind(kind).is_some_and(|k| k.open_properties);
			if !open {
				notes.add(
					NoteSeverity::Warning,
					"unknown-property",
					format!("`{kind}` does not read a property `{name}`{hint}"),
				);
			}
		}
		Some(spec) => match spec.ty {
			PropType::Text | PropType::PlaceholderText | PropType::Bind => match value.as_str() {
				Some(text) => {
					if spec.ty == PropType::PlaceholderText {
						check_placeholders(text, &mut notes);
					}
				}
				None => notes.error("bad-text", "This is text."),
			},
			PropType::Number => {
				if !value.as_f64().is_some_and(f64::is_finite) {
					notes.error("bad-number", "This is a number.");
				}
			}
			PropType::Bool => {
				if !value.is_boolean() {
					notes.error("bad-bool", "This is on or off.");
				}
			}
			PropType::Enum => {
				if !value
					.as_str()
					.is_some_and(|v| spec.values.iter().any(|x| x == v))
				{
					notes.error(
						"bad-choice",
						format!("Choose one of: {}.", spec.values.join(", ")),
					);
				}
			}
			PropType::Colour => check_colour(value, renderer, &mut notes, &mut out),
			PropType::Art => check_art(value, &mut notes),
			PropType::Items => check_items(value, &mut notes),
			PropType::List => {
				if !value.is_array() {
					notes.error("bad-list", "This is a list.");
				}
			}
			PropType::Condition => match value.as_str() {
				Some(text) if text.trim().is_empty() => {}
				Some(text) => {
					if let Err(e) = li_engine::cond::parse(text) {
						notes.error("bad-condition", e.to_string());
					}
				}
				None => notes.error("bad-condition", "A condition is written as text."),
			},
			PropType::Asset => match value.as_str() {
				Some(text) => check_file(root, text, &mut notes),
				None => notes.error("bad-text", "This is the path of a file."),
			},
		},
	}
	out.ok = !notes.0.iter().any(|n| n.severity == NoteSeverity::Error);
	out.notes = notes.0;
	Ok(out)
}

#[cfg(test)]
mod tests {
	use super::*;

	fn check(kind: &str, name: &str, value: Value, renderer: Option<&str>) -> PropCheck {
		check_prop(Path::new("/nonexistent"), kind, name, &value, renderer).unwrap()
	}

	fn codes(c: &PropCheck) -> Vec<&str> {
		c.notes.iter().map(|n| n.code.as_str()).collect()
	}

	#[test]
	fn a_colour_is_normalised_and_measured_against_the_panel() {
		let c = check("image", "panel", json!("#ABC"), Some("win16"));
		assert!(c.ok);
		assert_eq!(c.value, Some(json!("#aabbcc")));
		assert!(c.contrast.is_some());
		let bad = check("image", "panel", json!("blue"), None);
		assert!(!bad.ok);
		assert_eq!(codes(&bad), ["bad-colour"]);
	}

	#[test]
	fn a_dos_look_snaps_a_colour_to_the_nearest_vga_colour() {
		let c = check("image", "panel", json!("#0000b0"), Some("tui-retro"));
		assert_eq!(c.snapped.as_deref(), Some("#0000aa"));
		assert!(codes(&c).contains(&"vga-snap"));
		let exact = check("image", "panel", json!("#0000aa"), Some("tui-retro"));
		assert_eq!(exact.snapped, None);
		let modern = check("image", "panel", json!("#0000b0"), Some("web"));
		assert_eq!(modern.snapped, None);
	}

	#[test]
	fn a_pale_colour_on_a_pale_panel_is_a_low_contrast_warning_not_an_error() {
		let c = check("image", "ground", json!("#f0f0f0"), Some("web"));
		assert!(c.ok);
		assert_eq!(codes(&c), ["low-contrast"]);
	}

	#[test]
	fn swatches_are_the_vga_colours_on_a_dos_look() {
		assert_eq!(list_swatches(Some("tui-retro")).len(), 16);
		assert_eq!(list_swatches(Some("tui-retro"))[4].hex, "#aa0000");
		assert!(list_swatches(Some("win16")).len() >= 8);
		assert_eq!(list_swatches(None), list_swatches(Some("web")));
	}

	#[test]
	fn numbers_choices_and_conditions_are_checked_by_type() {
		assert!(!check("grid", "columns", json!("two"), None).ok);
		assert!(check("grid", "columns", json!(3), None).ok);
		let bad = check("text", "role", json!("shout"), None);
		assert_eq!(codes(&bad), ["bad-choice"]);
		assert!(check("text", "role", json!("heading"), None).ok);
		assert!(check("button", "enabled_when", json!("state.accepted"), None).ok);
		assert_eq!(
			codes(&check(
				"button",
				"enabled_when",
				json!("state.accepted =="),
				None
			)),
			["bad-condition"]
		);
		assert!(check("button", "enabled_when", json!(""), None).ok);
	}

	#[test]
	fn placeholders_are_known_or_warned() {
		assert!(
			check(
				"text",
				"text",
				json!("v{product.version} at {install.path}"),
				None
			)
			.notes
			.is_empty()
		);
		let c = check("text", "text", json!("{product.versoin}"), None);
		assert!(c.ok);
		assert_eq!(codes(&c), ["unknown-placeholder"]);
		// A brace that is not a placeholder is left alone.
		assert!(check("text", "text", json!("{ x }"), None).notes.is_empty());
	}

	#[test]
	fn art_and_items_must_have_their_shape() {
		let art = &list_art_presets()[0].art;
		assert!(check("image", "art", art.clone(), None).ok);
		assert_eq!(
			codes(&check(
				"image",
				"art",
				json!({"width": 2, "height": 2, "rects": [[0, 0, 1, 1]]}),
				None
			)),
			["bad-art"]
		);
		assert!(check("checklist", "items", json!("components"), None).ok);
		assert!(
			check(
				"checklist",
				"items",
				json!([{"id": "a"}, {"id": "b"}]),
				None
			)
			.ok
		);
		assert_eq!(
			codes(&check(
				"checklist",
				"items",
				json!([{"id": "a"}, {"id": "a"}]),
				None
			)),
			["duplicate-item-id"]
		);
		assert!(!check("checklist", "items", json!([{"label": "x"}]), None).ok);
		assert!(
			check(
				"checklist",
				"items",
				json!([{"id": "a", "badges": [{"text": "optional", "tone": "info"}]}]),
				None
			)
			.ok
		);
		assert_eq!(
			codes(&check(
				"checklist",
				"items",
				json!([{"id": "a", "badges": ["optional"]}]),
				None
			)),
			["bad-items"]
		);
	}

	#[test]
	fn a_file_stays_inside_the_project() {
		let dir = std::env::temp_dir().join(format!("li-inspector-{}", std::process::id()));
		std::fs::create_dir_all(dir.join("assets")).unwrap();
		std::fs::write(dir.join("assets/a.svg"), "<svg/>").unwrap();
		std::fs::write(dir.join("assets/readme.txt"), "x").unwrap();
		let files = list_pickable_files(&dir, FileKind::Picture);
		assert_eq!(files.len(), 1);
		assert_eq!(files[0].path, "assets/a.svg");
		assert_eq!(
			list_pickable_files(&dir, FileKind::Text)[0].path,
			"assets/readme.txt"
		);
		let ok = check_prop(&dir, "image", "source", &json!("assets/a.svg"), None).unwrap();
		assert!(ok.notes.is_empty());
		let missing = check_prop(&dir, "image", "source", &json!("assets/b.svg"), None).unwrap();
		assert!(missing.ok);
		assert_eq!(codes(&missing), ["missing-file"]);
		let outside = check_prop(&dir, "image", "source", &json!("../x.svg"), None).unwrap();
		assert!(!outside.ok);
		std::fs::remove_dir_all(&dir).unwrap();
	}

	#[test]
	fn a_typo_and_an_unknown_kind_are_reported() {
		let c = check("button", "lable", json!("x"), None);
		assert!(c.ok);
		assert_eq!(codes(&c), ["unknown-property"]);
		assert!(c.notes[0].message.contains("label"));
		assert!(check_prop(Path::new("."), "nope", "x", &json!(1), None).is_err());
	}

	/// Writes the tables for the browser demo next to the generated types. Runs with the bindings.
	#[test]
	fn export_bindings_inspector_data() {
		fn write<T: Serialize>(value: &T) -> String {
			let mut out = Vec::new();
			let format = serde_json::ser::PrettyFormatter::with_indent(b"\t");
			let mut ser = serde_json::Serializer::with_formatter(&mut out, format);
			value.serialize(&mut ser).unwrap();
			String::from_utf8(out).unwrap()
		}
		let body = format!(
			"// Generated from `li-studio`'s inspector tables by the protocol bindings test. Do not edit.\n\nimport type {{ ArtPreset }} from './ArtPreset';\nimport type {{ PlaceholderInfo }} from './PlaceholderInfo';\nimport type {{ Swatch }} from './Swatch';\n\nexport const ART_PRESETS: ArtPreset[] = {} as ArtPreset[];\n\nexport const PLACEHOLDERS: PlaceholderInfo[] = {} as PlaceholderInfo[];\n\nexport const VGA_SWATCHES: Swatch[] = {} as Swatch[];\n\nexport const GENERAL_SWATCHES: Swatch[] = {} as Swatch[];\n",
			write(&list_art_presets()),
			write(&list_placeholders()),
			write(&list_swatches(Some("tui-retro"))),
			write(&list_swatches(None)),
		);
		let dir = Path::new(env!("TS_RS_EXPORT_DIR"));
		std::fs::create_dir_all(dir).unwrap();
		std::fs::write(dir.join("InspectorData.ts"), body).unwrap();
	}

	#[test]
	fn every_preset_passes_its_own_check() {
		for preset in list_art_presets() {
			assert!(check("image", "art", preset.art, None).ok, "{}", preset.id);
		}
	}

	#[test]
	fn every_placeholder_the_engine_fills_in_is_listed() {
		use crate::backend::StudioBackend;
		let project = crate::Project::open(
			&Path::new(env!("CARGO_MANIFEST_DIR"))
				.join("../../examples")
				.join("lt-fizz"),
		)
		.unwrap();
		let preview = crate::EngineBackend
			.run_preview(&project, "windows-x86_64:win32-classic")
			.unwrap();
		let known: Vec<&str> = PLACEHOLDERS.iter().map(|(n, _)| *n).collect();
		assert!(!preview.vars.is_empty());
		for name in preview.vars.keys() {
			assert!(known.contains(&name.as_str()), "{name} is not listed");
		}
	}
}
