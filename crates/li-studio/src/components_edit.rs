// Adding, changing, moving, renaming and removing components, as format-keeping edits of `components.toml`.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Every edit here reads the text of `components.toml`, changes only what it was asked to, and
//! records the whole text as one [`DocKey::Components`] entry (D160), so comments, blank lines,
//! the order of keys and the way each array was written survive. A component the Tauri import
//! generated (`origin = "tauri"`) is read-only: the next import would replace it.

use std::collections::BTreeSet;

use li_model::Component;
use li_model::project::{FileRule, FileTypeRule, ShortcutRule};
use serde::{Deserialize, Serialize};
use toml_edit::{Array, ArrayOfTables, DocumentMut, InlineTable, Item, Table, Value, value};

use crate::backend::Problem;
use crate::error::StudioError;
use crate::history::Source;
use crate::project::{Doc, DocKey, Project};
use crate::sources::{Sources, check_from, placeholders_for};
use crate::studio::Studio;

/// A file rule on the wire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct FileRuleData {
	pub from: String,
	pub to: String,
}

/// A shortcut on the wire; `in` is the place's name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ShortcutData {
	pub name: String,
	pub target: String,
	#[serde(rename = "in")]
	#[ts(rename = "in")]
	pub place: String,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub args: Option<String>,
}

/// A file type on the wire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct FileTypeData {
	pub extension: String,
	pub name: String,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub open_with: Option<String>,
}

fn ticked() -> bool {
	true
}

/// A component's fields as the UI and the MCP tools read and write them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ComponentData {
	pub id: String,
	pub name: String,
	#[serde(default)]
	pub required: bool,
	/// Whether the component starts ticked.
	#[serde(default = "ticked")]
	pub default: bool,
	/// The target ids it applies to; empty means all.
	#[serde(default)]
	pub targets: Vec<String>,
	#[serde(default)]
	pub files: Vec<FileRuleData>,
	#[serde(default)]
	pub shortcut: Vec<ShortcutData>,
	#[serde(default)]
	pub file_types: Vec<FileTypeData>,
	#[serde(default)]
	pub url_schemes: Vec<String>,
	#[serde(default)]
	pub path: Vec<String>,
}

impl From<&Component> for ComponentData {
	fn from(c: &Component) -> Self {
		ComponentData {
			id: c.id.clone(),
			name: c.name.clone(),
			required: c.required,
			default: c.default,
			targets: c.targets.clone(),
			files: c
				.files
				.iter()
				.map(|f| FileRuleData {
					from: f.from.clone(),
					to: f.to.clone(),
				})
				.collect(),
			shortcut: c
				.shortcut
				.iter()
				.map(|s| ShortcutData {
					name: s.name.clone(),
					target: s.target.clone(),
					place: s.place.clone(),
					args: s.args.clone(),
				})
				.collect(),
			file_types: c
				.file_types
				.iter()
				.map(|f| FileTypeData {
					extension: f.extension.clone(),
					name: f.name.clone(),
					open_with: f.open_with.clone(),
				})
				.collect(),
			url_schemes: c.url_schemes.clone(),
			path: c.path.clone(),
		}
	}
}

/// A change to a component: only the fields it names are written. A list given empty is taken
/// out of the file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ComponentPatch {
	#[serde(default)]
	#[ts(optional)]
	pub name: Option<String>,
	#[serde(default)]
	#[ts(optional)]
	pub required: Option<bool>,
	#[serde(default)]
	#[ts(optional)]
	pub default: Option<bool>,
	#[serde(default)]
	#[ts(optional)]
	pub targets: Option<Vec<String>>,
	#[serde(default)]
	#[ts(optional)]
	pub files: Option<Vec<FileRuleData>>,
	#[serde(default)]
	#[ts(optional)]
	pub shortcut: Option<Vec<ShortcutData>>,
	#[serde(default)]
	#[ts(optional)]
	pub file_types: Option<Vec<FileTypeData>>,
	#[serde(default)]
	#[ts(optional)]
	pub url_schemes: Option<Vec<String>>,
	#[serde(default)]
	#[ts(optional)]
	pub path: Option<Vec<String>>,
}

/// A component with what the editor needs beside its fields.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ComponentView {
	pub component: ComponentData,
	/// Made by the Tauri import; read-only.
	pub generated: bool,
	/// The checks that point at this component.
	pub problems: Vec<Problem>,
}

/// Something that names an id and was not rewritten, such as a flow condition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Reference {
	/// `condition`.
	pub kind: String,
	pub flow: String,
	pub step: String,
	/// The text that names the id.
	pub text: String,
}

/// What a rename or a removal changed besides the id itself, and what it left for the person.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct RenameReport {
	/// The id the item has now; empty after a removal.
	pub id: String,
	/// What was rewritten in the same undo entry, such as `medium floppy: exclude`.
	pub rewritten: Vec<String>,
	/// What names the old id and was left as written.
	pub references: Vec<Reference>,
	/// Anything else to tell the person.
	pub notes: Vec<String>,
	/// Staged files that no rule uses once a component is removed; they stay in `dist/`.
	pub unused_files: Vec<String>,
}

pub(crate) fn valid_id(id: &str) -> bool {
	let mut chars = id.chars();
	chars
		.next()
		.is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
		&& id.len() <= 64
		&& id
			.chars()
			.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '_'))
}

fn generated(c: &Component) -> bool {
	c.origin.as_deref() == Some("tauri")
}

fn refuse_generated(c: &Component) -> Result<(), StudioError> {
	if generated(c) {
		return Err(StudioError::invalid(
			"component",
			format!(
				"`{}` was made by the Tauri import and the next import replaces it; change it on the Tauri screen",
				c.id
			),
		));
	}
	Ok(())
}

fn model_of(data: &ComponentData) -> Component {
	Component {
		id: data.id.clone(),
		name: data.name.clone(),
		required: data.required,
		default: data.default,
		targets: data.targets.clone(),
		files: data
			.files
			.iter()
			.map(|f| FileRule {
				from: f.from.clone(),
				to: f.to.clone(),
			})
			.collect(),
		shortcut: data
			.shortcut
			.iter()
			.map(|s| ShortcutRule {
				name: s.name.clone(),
				target: s.target.clone(),
				place: s.place.clone(),
				args: s.args.clone().filter(|a| !a.is_empty()),
			})
			.collect(),
		file_types: data
			.file_types
			.iter()
			.map(|f| FileTypeRule {
				extension: f.extension.clone(),
				name: f.name.clone(),
				open_with: f.open_with.clone().filter(|o| !o.is_empty()),
			})
			.collect(),
		url_schemes: data.url_schemes.clone(),
		path: data.path.clone(),
		origin: None,
	}
}

fn bad(what: &str, why: impl ToString) -> StudioError {
	StudioError::invalid(what, why)
}

/// The rules a component's fields must follow before they are written. These are the structure
/// the file needs; whether a rule suits a target is `check`'s to say.
fn validate(project: &Project, c: &ComponentData) -> Result<(), StudioError> {
	if !valid_id(&c.id) {
		return Err(bad(
			"component id",
			format!(
				"`{}` should be lower-case letters, digits, `-` or `_`, starting with a letter or digit",
				c.id
			),
		));
	}
	if c.name.trim().is_empty() {
		return Err(bad("component name", "the name is empty"));
	}
	if c.required && !c.default {
		return Err(bad(
			"component",
			"a required component is always installed, so it cannot start unticked",
		));
	}
	let known: BTreeSet<&str> = project
		.installer
		.targets
		.iter()
		.map(|t| t.id.as_str())
		.collect();
	let mut seen = BTreeSet::new();
	for t in &c.targets {
		if !known.contains(t.as_str()) {
			return Err(bad(
				"component targets",
				format!("`{t}` is not a target of this project"),
			));
		}
		if !seen.insert(t) {
			return Err(bad("component targets", format!("`{t}` is listed twice")));
		}
	}
	let names: BTreeSet<String> = project
		.installer
		.targets
		.first()
		.map(|t| {
			placeholders_for(project, t)
				.into_iter()
				.map(|p| p.name)
				.collect()
		})
		.unwrap_or_default();
	for f in &c.files {
		check_from(&f.from).map_err(|e| bad("file source", e))?;
		check_to(&f.to, &names)?;
	}
	for s in &c.shortcut {
		if s.name.trim().is_empty() {
			return Err(bad("shortcut", "a shortcut needs a name"));
		}
		if s.target.trim().is_empty() {
			return Err(bad(
				"shortcut",
				format!("shortcut `{}` needs a target", s.name),
			));
		}
		let place = s.place.trim_matches(['{', '}']);
		if !li_engine::check::SHORTCUT_PLACES.contains(&place) {
			return Err(bad(
				"shortcut place",
				format!(
					"`{}` is not a place; the places are {}",
					s.place,
					li_engine::check::SHORTCUT_PLACES.join(", ")
				),
			));
		}
	}
	for ft in &c.file_types {
		if !ft.extension.starts_with('.') || ft.extension.len() < 2 || ft.extension.contains('/') {
			return Err(bad(
				"file type",
				format!("`{}` should be an extension such as `.qld`", ft.extension),
			));
		}
		if ft.name.trim().is_empty() {
			return Err(bad("file type", format!("`{}` needs a name", ft.extension)));
		}
	}
	for scheme in &c.url_schemes {
		let ok = scheme
			.chars()
			.next()
			.is_some_and(|c| c.is_ascii_lowercase())
			&& scheme.chars().all(|c| {
				c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '+' | '-' | '.')
			});
		if !ok {
			return Err(bad(
				"url scheme",
				format!("`{scheme}` should be lower-case letters, digits, `+`, `-` or `.`"),
			));
		}
	}
	for p in &c.path {
		if p.trim().is_empty() {
			return Err(bad("path entry", "a PATH entry is empty"));
		}
	}
	Ok(())
}

/// A destination starts with a placeholder the engine knows, then nothing or a `/`.
pub(crate) fn check_to(to: &str, names: &BTreeSet<String>) -> Result<(), StudioError> {
	let Some(end) = to.find('}').filter(|_| to.starts_with('{')) else {
		return Err(bad(
			"install folder",
			format!("`{to}` should start with a folder such as `{{install}}/`"),
		));
	};
	let (name, rest) = to.split_at(end + 1);
	if !names.contains(name) {
		return Err(bad(
			"install folder",
			format!(
				"`{name}` is not a folder the installer knows; use one of {}",
				names.iter().cloned().collect::<Vec<_>>().join(", ")
			),
		));
	}
	if !(rest.is_empty() || rest.starts_with('/')) {
		return Err(bad(
			"install folder",
			format!("`{to}` should have a `/` after `{name}`"),
		));
	}
	if rest.split('/').any(|part| part == "..") || rest.contains('\\') {
		return Err(bad(
			"install folder",
			format!("`{to}` leaves the folder it starts in"),
		));
	}
	Ok(())
}

// ---- format-keeping writes -----------------------------------------------------------------

/// Replaces the value under `key`, keeping the key's own spacing and the value's decoration (the
/// space after `=` and any comment after it).
pub(crate) fn set_value(table: &mut Table, key: &str, mut new: Value) {
	if let Some(old) = table.get(key).and_then(Item::as_value) {
		*new.decor_mut() = old.decor().clone();
	}
	table[key] = Item::Value(new);
}

fn string_array(items: &[String]) -> Value {
	let mut array: Array = items.iter().map(String::as_str).collect();
	array.fmt();
	Value::Array(array)
}

/// A list of rows, each a list of keys and values, written the way the file already writes that
/// key: as `[[component.key]]` tables when it was, otherwise as an inline array.
fn rows_item(old: Option<&Item>, rows: &[Vec<(&'static str, String)>]) -> Item {
	if matches!(old, Some(Item::ArrayOfTables(_))) {
		let mut tables = ArrayOfTables::new();
		for row in rows {
			let mut table = Table::new();
			for (k, v) in row {
				table[*k] = value(v.as_str());
			}
			tables.push(table);
		}
		return Item::ArrayOfTables(tables);
	}
	let mut array = Array::new();
	for row in rows {
		let mut inline = InlineTable::new();
		for (k, v) in row {
			inline.insert(*k, Value::from(v.as_str()));
		}
		inline.fmt();
		array.push(Value::InlineTable(inline));
	}
	array.fmt();
	Item::Value(Value::Array(array))
}

fn put_rows(table: &mut Table, key: &str, rows: &[Vec<(&'static str, String)>]) {
	if rows.is_empty() {
		table.remove(key);
		return;
	}
	let item = rows_item(table.get(key), rows);
	match (item, table.get(key).and_then(Item::as_value)) {
		(Item::Value(mut v), Some(old)) => {
			*v.decor_mut() = old.decor().clone();
			table[key] = Item::Value(v);
		}
		(item, _) => table[key] = item,
	}
}

fn put_strings(table: &mut Table, key: &str, items: &[String]) {
	if items.is_empty() {
		table.remove(key);
	} else {
		set_value(table, key, string_array(items));
	}
}

fn file_rows(files: &[FileRule]) -> Vec<Vec<(&'static str, String)>> {
	files
		.iter()
		.map(|f| vec![("from", f.from.clone()), ("to", f.to.clone())])
		.collect()
}

fn shortcut_rows(rows: &[ShortcutRule]) -> Vec<Vec<(&'static str, String)>> {
	rows.iter()
		.map(|s| {
			let mut row = vec![
				("name", s.name.clone()),
				("target", s.target.clone()),
				("in", s.place.clone()),
			];
			if let Some(args) = s.args.as_ref().filter(|a| !a.is_empty()) {
				row.push(("args", args.clone()));
			}
			row
		})
		.collect()
}

fn file_type_rows(rows: &[FileTypeRule]) -> Vec<Vec<(&'static str, String)>> {
	rows.iter()
		.map(|f| {
			let mut row = vec![("extension", f.extension.clone()), ("name", f.name.clone())];
			if let Some(open) = f.open_with.as_ref().filter(|o| !o.is_empty()) {
				row.push(("open_with", open.clone()));
			}
			row
		})
		.collect()
}

fn component_tables(doc: &mut DocumentMut) -> Option<&mut ArrayOfTables> {
	doc.get_mut("component")
		.and_then(Item::as_array_of_tables_mut)
}

fn parse(text: &str) -> Result<DocumentMut, StudioError> {
	text.parse::<DocumentMut>()
		.map_err(|e| bad("components.toml", e))
}

fn index_of(doc: &mut DocumentMut, id: &str) -> Result<usize, StudioError> {
	component_tables(doc)
		.and_then(|tables| {
			tables
				.iter()
				.position(|t| t.get("id").and_then(Item::as_str) == Some(id))
		})
		.ok_or_else(|| StudioError::NotFound(format!("component `{id}`")))
}

/// The text with a new `[[component]]` after everything else.
pub fn add_component_text(text: &str, c: &Component) -> Result<String, StudioError> {
	let mut doc = parse(text)?;
	let mut table = Table::new();
	table["id"] = value(c.id.as_str());
	table["name"] = value(c.name.as_str());
	if c.required {
		table["required"] = value(true);
	}
	if !c.default {
		table["default"] = value(false);
	}
	if !c.targets.is_empty() {
		table["targets"] = Item::Value(string_array(&c.targets));
	}
	if !c.files.is_empty() {
		table["files"] = rows_item(None, &file_rows(&c.files));
	}
	if !c.shortcut.is_empty() {
		table["shortcut"] = rows_item(None, &shortcut_rows(&c.shortcut));
	}
	if !c.file_types.is_empty() {
		table["file_types"] = rows_item(None, &file_type_rows(&c.file_types));
	}
	if !c.url_schemes.is_empty() {
		table["url_schemes"] = Item::Value(string_array(&c.url_schemes));
	}
	if !c.path.is_empty() {
		table["path"] = Item::Value(string_array(&c.path));
	}
	let first = component_tables(&mut doc).is_none_or(|t| t.is_empty());
	if !first || !text.trim().is_empty() {
		table.decor_mut().set_prefix("\n");
	}
	match component_tables(&mut doc) {
		Some(tables) => tables.push(table),
		None => {
			let mut tables = ArrayOfTables::new();
			tables.push(table);
			doc["component"] = Item::ArrayOfTables(tables);
		}
	}
	Ok(keep_final_newline(text, doc.to_string()))
}

/// toml_edit keeps the text as it was, so a missing final newline is the file's own; a table
/// added after it needs one.
fn keep_final_newline(text: &str, out: String) -> String {
	if !text.is_empty() && !text.ends_with('\n') && out.starts_with(text) {
		return out.replacen(text, &format!("{text}\n"), 1);
	}
	out
}

/// The text with only the fields that differ between `before` and `after` written to the
/// component `id`.
pub fn update_component_text(
	text: &str,
	before: &Component,
	after: &Component,
) -> Result<String, StudioError> {
	let mut doc = parse(text)?;
	let at = index_of(&mut doc, &before.id)?;
	let table = component_tables(&mut doc)
		.and_then(|t| t.get_mut(at))
		.expect("the index was just found");
	if after.name != before.name {
		set_value(table, "name", Value::from(after.name.as_str()));
	}
	if after.required != before.required {
		set_value(table, "required", Value::from(after.required));
	}
	if after.default != before.default {
		set_value(table, "default", Value::from(after.default));
	}
	if after.targets != before.targets {
		put_strings(table, "targets", &after.targets);
	}
	if after.files != before.files {
		put_rows(table, "files", &file_rows(&after.files));
	}
	if after.shortcut != before.shortcut {
		put_rows(table, "shortcut", &shortcut_rows(&after.shortcut));
	}
	if after.file_types != before.file_types {
		put_rows(table, "file_types", &file_type_rows(&after.file_types));
	}
	if after.url_schemes != before.url_schemes {
		put_strings(table, "url_schemes", &after.url_schemes);
	}
	if after.path != before.path {
		put_strings(table, "path", &after.path);
	}
	Ok(doc.to_string())
}

/// The text with the component `id` named `new`.
pub fn rename_component_text(text: &str, id: &str, new: &str) -> Result<String, StudioError> {
	let mut doc = parse(text)?;
	let at = index_of(&mut doc, id)?;
	let table = component_tables(&mut doc)
		.and_then(|t| t.get_mut(at))
		.expect("the index was just found");
	set_value(table, "id", Value::from(new));
	Ok(doc.to_string())
}

/// The text without the component `id`.
pub fn remove_component_text(text: &str, id: &str) -> Result<String, StudioError> {
	let mut doc = parse(text)?;
	let at = index_of(&mut doc, id)?;
	let header = {
		let tables = component_tables(&mut doc).expect("the index was just found");
		let first = at == 0;
		let removed = tables.remove(at);
		let (head, _) = split_header(prefix_of(&removed));
		if first && !head.is_empty() {
			// The file's own header comment stays at the top.
			if let Some(next) = tables.get_mut(0) {
				let own = split_header(prefix_of(next)).1.to_owned();
				next.decor_mut().set_prefix(format!("{head}{own}"));
			}
		}
		tables.is_empty()
	};
	if header {
		doc.remove("component");
	}
	Ok(doc.to_string())
}

fn prefix_of(table: &Table) -> &str {
	table
		.decor()
		.prefix()
		.and_then(|p| p.as_str())
		.unwrap_or_default()
}

/// A table's leading text split into what belongs to the file (up to its last blank line) and what
/// belongs to the table (the comment right above it).
fn split_header(prefix: &str) -> (&str, &str) {
	match prefix.rfind("\n\n") {
		Some(i) => prefix.split_at(i + 2),
		None => ("", prefix),
	}
}

/// A table array's blocks in a file's text: what comes before the first, each `[[name]]` block with
/// the comment right above it and its sub-tables, and what follows the last.
struct Blocks {
	head: String,
	blocks: Vec<String>,
	tail: String,
}

fn header_of(line: &str, name: &str) -> bool {
	let l = line.trim_end();
	let open = format!("[[{name}]]");
	l == open || (l.starts_with(&open) && l[open.len()..].trim_start().starts_with('#'))
}

fn continues(line: &str, name: &str) -> bool {
	line.starts_with(&format!("[[{name}.")) || line.starts_with(&format!("[{name}."))
}

fn split_blocks(text: &str, name: &str) -> Result<Blocks, StudioError> {
	let lines: Vec<&str> = text.split_inclusive('\n').collect();
	let mut starts: Vec<usize> = Vec::new();
	for (i, line) in lines.iter().enumerate() {
		if header_of(line, name) {
			let mut s = i;
			while s > 0 && lines[s - 1].trim_start().starts_with('#') && !starts.contains(&(s - 1))
			{
				s -= 1;
			}
			starts.push(s);
		}
	}
	if starts.is_empty() {
		return Err(StudioError::NotFound(format!("a `[[{name}]]` table")));
	}
	// Where the last block ends: the first table of anything else after it.
	let last_header = lines
		.iter()
		.rposition(|l| header_of(l, name))
		.expect("a header was found");
	let end = lines
		.iter()
		.enumerate()
		.skip(last_header + 1)
		.find(|(_, l)| l.starts_with('[') && !continues(l, name))
		.map_or(lines.len(), |(i, _)| i);
	// Every table between the first and last block must be a block or one of its sub-tables.
	for (i, line) in lines.iter().enumerate().take(last_header).skip(starts[0]) {
		if line.starts_with('[') && !header_of(line, name) && !continues(line, name) {
			return Err(bad(
				"table order",
				format!(
					"the `[[{name}]]` tables are not together (line {}); move them by hand",
					i + 1
				),
			));
		}
	}
	let mut blocks = Vec::new();
	for (n, s) in starts.iter().enumerate() {
		let e = starts.get(n + 1).copied().unwrap_or(end);
		blocks.push(lines[*s..e].concat());
	}
	Ok(Blocks {
		head: lines[..starts[0]].concat(),
		blocks,
		tail: lines[end..].concat(),
	})
}

/// The string a block gives `key`, such as its `id`.
pub(crate) fn block_value(block: &str, key: &str) -> Option<String> {
	block.lines().find_map(|l| {
		let rest = l
			.trim_start()
			.strip_prefix(key)?
			.trim_start()
			.strip_prefix('=')?;
		let rest = rest.trim_start().strip_prefix('"')?;
		rest.split('"').next().map(str::to_owned)
	})
}

/// The text with the `[[name]]` block whose `id` is `id` moved to position `to` (0-based, counted
/// after it is taken out). The comment above each block moves with it; the file's header stays on top.
pub(crate) fn move_block_text(
	text: &str,
	name: &str,
	is_it: &dyn Fn(&str) -> bool,
	to: usize,
) -> Result<String, StudioError> {
	let Blocks {
		head,
		mut blocks,
		tail,
	} = split_blocks(text, name)?;
	let at = blocks
		.iter()
		.position(|b| is_it(b))
		.ok_or_else(|| StudioError::NotFound(format!("a `[[{name}]]` table")))?;
	let to = to.min(blocks.len() - 1);
	if at == to {
		return Ok(text.to_owned());
	}
	let moved = blocks.remove(at);
	blocks.insert(to, moved);
	let last = blocks.len() - 1;
	let mut out = head;
	for (i, mut b) in blocks.into_iter().enumerate() {
		if !b.ends_with('\n') {
			b.push('\n');
		}
		// A block that is not last needs a blank line after it; the last one keeps the file's own end.
		if i != last && !b.ends_with("\n\n") {
			b.push('\n');
		}
		out.push_str(&b);
	}
	if !tail.is_empty() && !out.ends_with("\n\n") {
		out.push('\n');
	}
	out.push_str(&tail);
	if tail.is_empty() {
		// The file ends as it did before.
		let trailing = text.len() - text.trim_end_matches('\n').len();
		out = out.trim_end_matches('\n').to_owned() + &"\n".repeat(trailing.max(1));
	}
	Ok(out)
}

/// The text with the component `id` moved to position `to` (0-based, counted after it is taken out).
pub fn move_component_text(text: &str, id: &str, to: usize) -> Result<String, StudioError> {
	move_block_text(
		text,
		"component",
		&|b| block_value(b, "id").as_deref() == Some(id),
		to,
	)
}

// ---- the Studio's commands -----------------------------------------------------------------

fn components_text(project: &Project) -> String {
	match project.get(&DocKey::Components) {
		Some(Doc::Components(text)) => text,
		_ => String::new(),
	}
}

fn find<'a>(project: &'a Project, id: &str) -> Result<&'a Component, StudioError> {
	project
		.components
		.components
		.iter()
		.find(|c| c.id == id)
		.ok_or_else(|| StudioError::NotFound(format!("component `{id}`")))
}

fn apply_patch(c: &Component, patch: &ComponentPatch) -> ComponentData {
	let mut data = ComponentData::from(c);
	if let Some(v) = &patch.name {
		data.name = v.clone();
	}
	if let Some(v) = patch.required {
		data.required = v;
	}
	if let Some(v) = patch.default {
		data.default = v;
	}
	if let Some(v) = &patch.targets {
		data.targets = v.clone();
	}
	if let Some(v) = &patch.files {
		data.files = v.clone();
	}
	if let Some(v) = &patch.shortcut {
		data.shortcut = v.clone();
	}
	if let Some(v) = &patch.file_types {
		data.file_types = v.clone();
	}
	if let Some(v) = &patch.url_schemes {
		data.url_schemes = v.clone();
	}
	if let Some(v) = &patch.path {
		data.path = v.clone();
	}
	data
}

/// Flow conditions that name a component, found with the engine's parser.
pub(crate) fn condition_references(project: &Project, id: &str) -> Vec<Reference> {
	let mut out = Vec::new();
	for flow in project.flows.values() {
		for step in &flow.steps {
			let conditions = step
				.when
				.iter()
				.chain(step.branches.iter().map(|b| &b.when));
			for text in conditions {
				if let Ok(expr) = li_engine::cond::parse(text) {
					let mut mentioned = Vec::new();
					expr.component_mentions(&mut mentioned);
					if mentioned.iter().any(|m| m == id) {
						out.push(Reference {
							kind: "condition".to_owned(),
							flow: flow.id.clone(),
							step: step.id.clone(),
							text: text.clone(),
						});
					}
				}
			}
		}
	}
	out
}

/// The `[[media]]` entries whose `exclude` list names `id`, with the list as it would read after
/// `f` changed it. Returns the new `installer.toml` text and what changed.
fn rewrite_media_excludes(
	project: &Project,
	f: impl Fn(&[String]) -> Vec<String>,
	id: &str,
) -> Result<Option<(String, Vec<String>)>, StudioError> {
	let Some(Doc::Installer(text)) = project.get(&DocKey::Installer) else {
		return Ok(None);
	};
	let media = li_media::read_media(&text).map_err(|e| bad("installer.toml", e))?;
	let mut out = text;
	let mut changed = Vec::new();
	for m in media.iter().filter(|m| m.exclude.iter().any(|e| e == id)) {
		let edit = li_media::MediaEdit {
			exclude: Some(f(&m.exclude)),
			..Default::default()
		};
		out = li_media::set_media(&out, &m.id, &edit).map_err(|e| bad("installer.toml", e))?;
		changed.push(format!("medium `{}`: exclude", m.id));
	}
	Ok((!changed.is_empty()).then_some((out, changed)))
}

impl Studio {
	/// Every component, in file order, with the checks that point at it.
	pub fn get_components(&self) -> Result<Vec<ComponentView>, StudioError> {
		let problems = self.check_project()?;
		self.with_project(|p| {
			Ok(p.components
				.components
				.iter()
				.map(|c| ComponentView {
					component: ComponentData::from(c),
					generated: generated(c),
					problems: problems
						.iter()
						.filter(|x| {
							x.at.as_ref()
								.is_some_and(|a| a.component.as_deref() == Some(c.id.as_str()))
						})
						.cloned()
						.collect(),
				})
				.collect())
		})
	}

	fn component_view(&self, id: &str) -> Result<ComponentView, StudioError> {
		self.get_components()?
			.into_iter()
			.find(|c| c.component.id == id)
			.ok_or_else(|| StudioError::NotFound(format!("component `{id}`")))
	}

	/// Adds a component after the others, as one undoable change.
	pub fn add_component(
		&self,
		data: ComponentData,
		label: &str,
		source: Source,
	) -> Result<ComponentView, StudioError> {
		let text = self.with_project(|p| {
			validate(p, &data)?;
			if p.components.components.iter().any(|c| c.id == data.id) {
				return Err(bad(
					"component id",
					format!("a component called `{}` already exists", data.id),
				));
			}
			add_component_text(&components_text(p), &model_of(&data))
		})?;
		self.apply(
			DocKey::Components,
			Some(Doc::Components(text)),
			label,
			source,
		)?;
		self.component_view(&data.id)
	}

	/// Changes the fields a patch names, as one undoable change.
	pub fn update_component(
		&self,
		id: &str,
		patch: &ComponentPatch,
		label: &str,
		source: Source,
	) -> Result<ComponentView, StudioError> {
		let text = self.with_project(|p| {
			let before = find(p, id)?;
			refuse_generated(before)?;
			let data = apply_patch(before, patch);
			validate(p, &data)?;
			update_component_text(&components_text(p), before, &model_of(&data))
		})?;
		self.apply(
			DocKey::Components,
			Some(Doc::Components(text)),
			label,
			source,
		)?;
		self.component_view(id)
	}

	/// Moves a component to position `to` (0-based), as one undoable change.
	pub fn move_component(
		&self,
		id: &str,
		to: usize,
		label: &str,
		source: Source,
	) -> Result<Vec<ComponentView>, StudioError> {
		let text = self.with_project(|p| {
			refuse_generated(find(p, id)?)?;
			move_component_text(&components_text(p), id, to)
		})?;
		self.apply(
			DocKey::Components,
			Some(Doc::Components(text)),
			label,
			source,
		)?;
		self.get_components()
	}

	/// Gives one target a component of its own: a copy that applies to `target` only, with its own rules,
	/// shortcuts and file types, while the original keeps the other targets. A rule that several targets
	/// share can then be renamed for one of them (D188). One undoable change; answers the copy, placed
	/// right after the original, named `<id>-<target>`.
	pub fn split_component_for_target(
		&self,
		id: &str,
		target: &str,
		label: &str,
		source: Source,
	) -> Result<ComponentView, StudioError> {
		let (text, new_id) = self.with_project(|p| {
			let original = find(p, id)?;
			refuse_generated(original)?;
			let target_id = p
				.installer
				.targets
				.iter()
				.find(|t| t.full_id() == target || t.id == target)
				.map(|t| t.id.clone())
				.ok_or_else(|| StudioError::NotFound(format!("target `{target}`")))?;
			if !original.applies_to(&target_id) {
				return Err(bad(
					"target",
					format!("`{id}` does not apply to target `{target_id}`"),
				));
			}
			let mut rest: Vec<String> = Vec::new();
			for t in &p.installer.targets {
				if t.id != target_id && original.applies_to(&t.id) && !rest.contains(&t.id) {
					rest.push(t.id.clone());
				}
			}
			if rest.is_empty() {
				return Err(bad(
					"target",
					format!(
						"`{id}` applies only to target `{target_id}`, so there is nothing to split"
					),
				));
			}
			let taken = |name: &str| p.components.components.iter().any(|c| c.id == name);
			let base = format!("{id}-{target_id}");
			let new_id = (1..)
				.map(|n| {
					if n == 1 {
						base.clone()
					} else {
						format!("{base}-{n}")
					}
				})
				.find(|name| !taken(name))
				.expect("an unused id");
			let mut copy = ComponentData::from(original);
			copy.id = new_id.clone();
			copy.name = format!("{} ({target_id})", original.name);
			copy.targets = vec![target_id.clone()];
			validate(p, &copy)?;
			let mut kept = ComponentData::from(original);
			kept.targets = rest;
			let mut text = update_component_text(&components_text(p), original, &model_of(&kept))?;
			text = add_component_text(&text, &model_of(&copy))?;
			let at = p
				.components
				.components
				.iter()
				.position(|c| c.id == id)
				.expect("found above");
			Ok((move_component_text(&text, &new_id, at + 1)?, new_id))
		})?;
		self.apply(
			DocKey::Components,
			Some(Doc::Components(text)),
			label,
			source,
		)?;
		self.component_view(&new_id)
	}

	/// Renames a component and the lists that name it (a medium's `exclude`), in one undoable
	/// change. A flow condition that names it is listed and left as written.
	pub fn rename_component(
		&self,
		id: &str,
		new_id: &str,
		label: &str,
		source: Source,
	) -> Result<RenameReport, StudioError> {
		let (text, installer, report) = self.with_project(|p| {
			refuse_generated(find(p, id)?)?;
			if !valid_id(new_id) {
				return Err(bad(
					"component id",
					format!("`{new_id}` should be lower-case letters, digits, `-` or `_`"),
				));
			}
			if id != new_id && p.components.components.iter().any(|c| c.id == new_id) {
				return Err(bad(
					"component id",
					format!("a component called `{new_id}` already exists"),
				));
			}
			let text = rename_component_text(&components_text(p), id, new_id)?;
			let rewrite = rewrite_media_excludes(
				p,
				|list| {
					list.iter()
						.map(|e| {
							if e == id {
								new_id.to_owned()
							} else {
								e.clone()
							}
						})
						.collect()
				},
				id,
			)?;
			let (installer, rewritten) = match rewrite {
				Some((t, r)) => (Some(t), r),
				None => (None, Vec::new()),
			};
			let report = RenameReport {
				id: new_id.to_owned(),
				rewritten,
				references: condition_references(p, id),
				..Default::default()
			};
			Ok((text, installer, report))
		})?;
		let mut changes = vec![(DocKey::Components, Some(Doc::Components(text)))];
		if let Some(t) = installer {
			changes.push((DocKey::Installer, Some(Doc::Installer(t))));
		}
		self.apply_group(changes, label, source)?;
		Ok(report)
	}

	/// Removes a component and its name from every medium's `exclude`, as one undoable change.
	/// The staged files only it used stay in `dist/` and are listed.
	pub fn remove_component(
		&self,
		id: &str,
		label: &str,
		source: Source,
	) -> Result<RenameReport, StudioError> {
		let (text, installer, report) = self.with_project(|p| {
			let c = find(p, id)?;
			refuse_generated(c)?;
			let text = remove_component_text(&components_text(p), id)?;
			let rewrite = rewrite_media_excludes(
				p,
				|list| list.iter().filter(|e| *e != id).cloned().collect(),
				id,
			)?;
			let (installer, rewritten) = match rewrite {
				Some((t, r)) => (Some(t), r),
				None => (None, Vec::new()),
			};
			let mut unused = BTreeSet::new();
			if let Ok(sources) = Sources::open(&p.root) {
				let matched = |comp: &Component| -> BTreeSet<String> {
					let mut set = BTreeSet::new();
					for t in p
						.installer
						.targets
						.iter()
						.filter(|t| comp.applies_to(&t.id))
					{
						for rule in &comp.files {
							set.extend(
								sources
									.matches(&rule.from, &t.id)
									.matches
									.into_iter()
									.map(|m| m.path),
							);
						}
					}
					set
				};
				let mine = matched(c);
				let others: BTreeSet<String> = p
					.components
					.components
					.iter()
					.filter(|o| o.id != id)
					.flat_map(matched)
					.collect();
				unused = mine.difference(&others).cloned().collect();
			}
			let report = RenameReport {
				id: String::new(),
				rewritten,
				references: condition_references(p, id),
				notes: Vec::new(),
				unused_files: unused.into_iter().collect(),
			};
			Ok((text, installer, report))
		})?;
		let mut changes = vec![(DocKey::Components, Some(Doc::Components(text)))];
		if let Some(t) = installer {
			changes.push((DocKey::Installer, Some(Doc::Installer(t))));
		}
		self.apply_group(changes, label, source)?;
		Ok(report)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::history::Source;
	use crate::studio::testutil::open_example;

	/// The shape of Quill's file: a header, inline arrays aligned with spaces, comments above components.
	const QUILL: &str = r#"# Quill's installer: what each build installs.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris

# Install names are upper-case 8.3.

[[component]]
id       = "appdos"
name     = "Quill"
required = true
targets  = ["dos-x86"]
files    = [{ from = "dist/{target}/QUILLDOS.EXE", to = "{install}/" }, { from = "dist/{target}/QUILL.FNT", to = "{install}/" }]
shortcut = [{ name = "Quill", target = "{install}/QUILLDOS.EXE", in = "start_menu" }]

# Print to PDF on Windows 95 and later.
[[component]]
id      = "pdf32"
name    = "Print to PDF"
default = true # ticked
targets = ["windows-x86"]
files   = [{ from = "dist/{target}/QUILLPDF.DLL", to = "{install}/" }]

# Pictures.
[[component]]
id      = "pic32"
name    = "Pictures"
targets = ["windows-x86"]
files   = [{ from = "dist/{target}/QUILLPIC.DLL", to = "{install}/" }]
"#;

	fn model(text: &str) -> li_model::ComponentsFile {
		toml::from_str(text).unwrap()
	}

	#[test]
	fn a_field_edit_keeps_every_other_line_as_it_was() {
		let file = model(QUILL);
		let before = file.components[1].clone();
		let mut after = before.clone();
		after.name = "Print to PDF (Windows 95)".into();
		let out = update_component_text(QUILL, &before, &after).unwrap();
		assert!(
			out.contains("name    = \"Print to PDF (Windows 95)\""),
			"{out}"
		);
		assert!(out.contains("default = true # ticked"), "{out}");
		assert_eq!(
			out.replace("Print to PDF (Windows 95)", "Print to PDF"),
			QUILL,
			"only the name changed"
		);
	}

	#[test]
	fn a_list_edit_rewrites_only_that_list() {
		let file = model(QUILL);
		let before = file.components[0].clone();
		let mut after = before.clone();
		after.files.push(FileRule {
			from: "dist/{target}/QUILLPIC.DMD".into(),
			to: "{install}/".into(),
		});
		after.url_schemes.push("quill".into());
		let out = update_component_text(QUILL, &before, &after).unwrap();
		assert!(
			out.contains("{ from = \"dist/{target}/QUILLPIC.DMD\", to = \"{install}/\" }]"),
			"{out}"
		);
		assert!(out.contains("url_schemes = [\"quill\"]"), "{out}");
		assert!(out.contains("shortcut = [{ name = \"Quill\""), "{out}");
		let reread = model(&out);
		assert_eq!(reread.components[0].files.len(), 3);
		assert_eq!(reread.components[0].url_schemes, ["quill"]);
		// Removing the last list takes the key out.
		let mut gone = after.clone();
		gone.url_schemes.clear();
		let back = update_component_text(&out, &after, &gone).unwrap();
		assert!(!back.contains("url_schemes"));
	}

	#[test]
	fn a_new_component_is_appended_with_its_own_blank_line() {
		let new = Component {
			id: "docs".into(),
			name: "Documents".into(),
			required: false,
			default: false,
			targets: vec!["windows-x86".into()],
			files: vec![FileRule {
				from: "dist/docs/".into(),
				to: "{install}/DOCS/".into(),
			}],
			shortcut: vec![],
			file_types: vec![FileTypeRule {
				extension: ".qld".into(),
				name: "Quill document".into(),
				open_with: None,
			}],
			url_schemes: vec![],
			path: vec![],
			origin: None,
		};
		let out = add_component_text(QUILL, &new).unwrap();
		assert!(out.starts_with(QUILL), "the old text is untouched");
		let added = &out[QUILL.len()..];
		assert!(
			added.starts_with("\n[[component]]\nid = \"docs\""),
			"{added}"
		);
		assert!(added.contains("default = false"), "{added}");
		assert_eq!(model(&out).components[3], new);
		// Into an empty file, with no blank line first.
		let first = add_component_text("", &new).unwrap();
		assert!(first.starts_with("[[component]]"), "{first}");
	}

	#[test]
	fn removing_the_first_component_keeps_the_header() {
		let out = remove_component_text(QUILL, "appdos").unwrap();
		assert!(out.starts_with("# Quill's installer"), "{out}");
		assert!(!out.contains("appdos"));
		assert!(out.contains("# Print to PDF"));
		assert_eq!(model(&out).components.len(), 2);
	}

	#[test]
	fn moving_carries_the_comment_above_and_leaves_the_header() {
		let out = move_component_text(QUILL, "pdf32", 0).unwrap();
		assert!(out.starts_with("# Quill's installer"), "{out}");
		let ids: Vec<_> = model(&out)
			.components
			.iter()
			.map(|c| c.id.clone())
			.collect();
		assert_eq!(ids, ["pdf32", "appdos", "pic32"]);
		let pdf = out.find("# Print to PDF").unwrap();
		let at = out.find("id      = \"pdf32\"").unwrap();
		assert!(pdf < at && out[pdf..at].matches("[[component]]").count() == 1);
		assert!(
			out.find("# Install names").unwrap() < pdf,
			"the header block stays on top"
		);
		// Putting it back gives the file back.
		assert_eq!(move_component_text(&out, "pdf32", 1).unwrap(), QUILL);
		// Moving past the end clamps; moving to where it is changes nothing.
		assert_eq!(move_component_text(QUILL, "pic32", 99).unwrap(), QUILL);
		let last = move_component_text(QUILL, "appdos", 99).unwrap();
		assert_eq!(model(&last).components[2].id, "appdos");
		assert_eq!(move_component_text(&last, "appdos", 0).unwrap(), QUILL);
	}

	#[test]
	fn destinations_and_ids_are_checked() {
		let names: BTreeSet<String> = ["{install}", "{windows}"]
			.iter()
			.map(|s| s.to_string())
			.collect();
		assert!(check_to("{install}/", &names).is_ok());
		assert!(check_to("{install}", &names).is_ok());
		assert!(check_to("{windows}/A.SCR", &names).is_ok());
		assert!(check_to("install/", &names).is_err());
		assert!(check_to("{nope}/", &names).is_err());
		assert!(check_to("{install}x/", &names).is_err());
		assert!(check_to("{install}/../x", &names).is_err());
		assert!(valid_id("app-docs_2"));
		assert!(!valid_id("App"));
		assert!(!valid_id(""));
		assert!(!valid_id("-a"));
	}

	#[test]
	fn the_studio_adds_changes_moves_and_undoes() {
		let (_d, s, root) = open_example("lt-fizz");
		let before = std::fs::read_to_string(root.join("components.toml")).unwrap();
		let count = s.get_components().unwrap().len();
		let view = s
			.add_component(
				ComponentData {
					id: "extras".into(),
					name: "Extras".into(),
					required: false,
					default: false,
					targets: vec![],
					files: vec![FileRuleData {
						from: "dist/extras/".into(),
						to: "{install}/EXTRAS/".into(),
					}],
					shortcut: vec![],
					file_types: vec![],
					url_schemes: vec![],
					path: vec![],
				},
				"Add component extras",
				Source::Ui,
			)
			.unwrap();
		assert!(!view.generated);
		assert!(
			view.problems
				.iter()
				.any(|p| p.code.as_deref() == Some("missing-source")
					&& p.at.as_ref().and_then(|a| a.component.as_deref()) == Some("extras")),
			"{:?}",
			view.problems
		);
		assert_eq!(s.get_components().unwrap().len(), count + 1);
		let patched = s
			.update_component(
				"extras",
				&ComponentPatch {
					name: Some("Extra files".into()),
					default: Some(true),
					..Default::default()
				},
				"Rename extras",
				Source::Ui,
			)
			.unwrap();
		assert_eq!(patched.component.name, "Extra files");
		assert!(patched.component.default);
		let moved = s
			.move_component("extras", 0, "Move extras", Source::Ui)
			.unwrap();
		assert_eq!(moved[0].component.id, "extras");
		assert_eq!(s.history().entries.len(), 3);
		assert_eq!(s.history().entries[0].doc, DocKey::Components);
		s.undo(Source::Ui).unwrap();
		s.undo(Source::Ui).unwrap();
		s.undo(Source::Ui).unwrap();
		assert_eq!(
			std::fs::read_to_string(root.join("components.toml")).unwrap(),
			before
		);
		assert_eq!(s.get_components().unwrap().len(), count);
		s.redo(Source::Ui).unwrap();
		assert!(
			s.get_components()
				.unwrap()
				.iter()
				.any(|c| c.component.id == "extras")
		);
	}

	#[test]
	fn a_bad_edit_is_refused_and_writes_nothing() {
		let (_d, s, root) = open_example("lt-fizz");
		let before = std::fs::read_to_string(root.join("components.toml")).unwrap();
		let first = s.get_components().unwrap()[0].component.clone();
		let refuse = |patch: ComponentPatch| {
			s.update_component(&first.id, &patch, "x", Source::Ui)
				.unwrap_err()
				.to_string()
		};
		assert!(
			refuse(ComponentPatch {
				targets: Some(vec!["nope".into()]),
				..Default::default()
			})
			.contains("not a target")
		);
		assert!(
			refuse(ComponentPatch {
				name: Some("  ".into()),
				..Default::default()
			})
			.contains("name is empty")
		);
		assert!(
			refuse(ComponentPatch {
				files: Some(vec![FileRuleData {
					from: "../x".into(),
					to: "{install}/".into()
				}]),
				..Default::default()
			})
			.contains("leaves `installer/`")
		);
		assert!(
			refuse(ComponentPatch {
				files: Some(vec![FileRuleData {
					from: "a".into(),
					to: "C:/x".into()
				}]),
				..Default::default()
			})
			.contains("install folder")
		);
		assert!(
			refuse(ComponentPatch {
				shortcut: Some(vec![ShortcutData {
					name: "x".into(),
					target: "{install}/A".into(),
					place: "menu".into(),
					args: None
				}]),
				..Default::default()
			})
			.contains("is not a place")
		);
		assert!(
			refuse(ComponentPatch {
				required: Some(true),
				default: Some(false),
				..Default::default()
			})
			.contains("cannot start unticked")
		);
		let dup = s
			.add_component(
				ComponentData {
					id: first.id.clone(),
					name: "x".into(),
					..blank()
				},
				"x",
				Source::Ui,
			)
			.unwrap_err();
		assert!(dup.to_string().contains("already exists"));
		assert_eq!(
			std::fs::read_to_string(root.join("components.toml")).unwrap(),
			before
		);
		assert!(s.history().entries.is_empty());
	}

	fn blank() -> ComponentData {
		ComponentData {
			id: String::new(),
			name: String::new(),
			required: false,
			default: true,
			targets: vec![],
			files: vec![],
			shortcut: vec![],
			file_types: vec![],
			url_schemes: vec![],
			path: vec![],
		}
	}

	#[test]
	fn a_generated_component_is_refused() {
		let (_d, s, root) = open_example("tauri-notes");
		let comps = s.get_components().unwrap();
		let generated = comps
			.iter()
			.find(|c| c.generated)
			.expect("the example imports one");
		let before = std::fs::read_to_string(root.join("components.toml")).unwrap();
		let id = generated.component.id.clone();
		for e in [
			s.update_component(
				&id,
				&ComponentPatch {
					name: Some("x".into()),
					..Default::default()
				},
				"x",
				Source::Ui,
			)
			.map(drop),
			s.move_component(&id, 0, "x", Source::Ui).map(drop),
			s.rename_component(&id, "other", "x", Source::Ui).map(drop),
			s.remove_component(&id, "x", Source::Ui).map(drop),
		] {
			let msg = e.unwrap_err().to_string();
			assert!(msg.contains("Tauri"), "{msg}");
		}
		assert_eq!(
			std::fs::read_to_string(root.join("components.toml")).unwrap(),
			before
		);
		assert!(s.history().entries.is_empty());
	}

	#[test]
	fn a_rename_is_one_undo_with_the_media_lists_and_lists_the_conditions() {
		let (_d, s, root) = open_example("lt-fizz");
		let media = "\n[[media]]\nid = \"floppy\"\nkind = \"floppy-1440\"\nexclude = [\"bonus\", \"levels\"]\n\n[[media.target]]\ntarget = \"dos-x86\"\ndir = \"DOS\"\n";
		let installer = root.join("installer.toml");
		let mut text = std::fs::read_to_string(&installer).unwrap();
		text.push_str(media);
		std::fs::write(&installer, text).unwrap();
		let flow = root.join("flows/install.flow.json");
		let json = std::fs::read_to_string(&flow).unwrap().replacen(
			"target.renderer in ['tui-retro', 'win16']",
			"'bonus' in components",
			1,
		);
		std::fs::write(&flow, json).unwrap();
		s.open(&root).unwrap();
		let (c_before, i_before) = (
			std::fs::read_to_string(root.join("components.toml")).unwrap(),
			std::fs::read_to_string(&installer).unwrap(),
		);
		let report = s
			.rename_component("bonus", "extra-levels", "Rename", Source::Ui)
			.unwrap();
		assert_eq!(report.id, "extra-levels");
		assert_eq!(report.rewritten, ["medium `floppy`: exclude"]);
		assert_eq!(report.references.len(), 1, "{report:?}");
		assert_eq!(report.references[0].text, "'bonus' in components");
		let inst = std::fs::read_to_string(&installer).unwrap();
		assert!(
			inst.contains("exclude = [\"extra-levels\", \"levels\"]"),
			"{inst}"
		);
		assert!(
			std::fs::read_to_string(root.join("components.toml"))
				.unwrap()
				.contains("id      = \"extra-levels\"")
		);
		assert!(
			std::fs::read_to_string(&flow)
				.unwrap()
				.contains("'bonus' in components"),
			"conditions are listed, not rewritten"
		);
		assert_eq!(s.history().entries.len(), 1);
		assert_eq!(
			s.history().entries[0].docs,
			[DocKey::Components, DocKey::Installer]
		);
		s.undo(Source::Ui).unwrap();
		assert_eq!(
			std::fs::read_to_string(root.join("components.toml")).unwrap(),
			c_before
		);
		assert_eq!(std::fs::read_to_string(&installer).unwrap(), i_before);
		// A duplicate or malformed new id is refused.
		assert!(
			s.rename_component("bonus", "levels", "x", Source::Ui)
				.is_err()
		);
		assert!(
			s.rename_component("bonus", "Bad Id", "x", Source::Ui)
				.is_err()
		);
		// Removing takes the name out of the medium, lists the condition and the files only it used.
		let report = s.remove_component("bonus", "Remove", Source::Ui).unwrap();
		assert_eq!(report.rewritten, ["medium `floppy`: exclude"]);
		assert_eq!(report.references.len(), 1);
		assert!(
			report
				.unused_files
				.iter()
				.any(|f| f.starts_with("dist/bonus/")),
			"{report:?}"
		);
		assert!(
			!std::fs::read_to_string(&installer)
				.unwrap()
				.contains("\"bonus\"")
		);
		assert!(root.join("dist/bonus").is_dir(), "the staged files stay");
		s.undo(Source::Ui).unwrap();
		assert_eq!(
			std::fs::read_to_string(root.join("components.toml")).unwrap(),
			c_before
		);
		assert_eq!(std::fs::read_to_string(&installer).unwrap(), i_before);
	}
	fn shared_app(s: &Studio, targets: &[&str]) {
		s.add_component(
			ComponentData {
				id: "app".into(),
				name: "App".into(),
				required: false,
				default: true,
				targets: targets.iter().map(|t| (*t).to_owned()).collect(),
				files: vec![FileRuleData {
					from: "dist/{target}/APP.EXE".into(),
					to: "{install}/".into(),
				}],
				shortcut: vec![],
				file_types: vec![],
				url_schemes: vec![],
				path: vec![],
			},
			"Add app",
			Source::Ui,
		)
		.unwrap();
	}

	#[test]
	fn a_split_gives_one_target_a_copy_as_one_undo_entry() {
		let (_d, s, root) = open_example("lt-fizz");
		shared_app(&s, &["dos-x86", "win16-x86"]);
		let before = std::fs::read_to_string(root.join("components.toml")).unwrap();
		let entries = s.history().entries.len();
		let copy = s
			.split_component_for_target("app", "win16-x86", "Split", Source::Mcp)
			.unwrap();
		assert_eq!(copy.component.id, "app-win16-x86");
		assert_eq!(copy.component.targets, ["win16-x86"]);
		assert_eq!(copy.component.files[0].from, "dist/{target}/APP.EXE");
		let views = s.get_components().unwrap();
		let at = |id: &str| views.iter().position(|v| v.component.id == id).unwrap();
		assert_eq!(
			at("app-win16-x86"),
			at("app") + 1,
			"placed after the original"
		);
		assert_eq!(views[at("app")].component.targets, ["dos-x86"]);
		assert_eq!(s.history().entries.len(), entries + 1);
		s.undo(Source::Ui).unwrap();
		assert_eq!(
			std::fs::read_to_string(root.join("components.toml")).unwrap(),
			before
		);
	}

	#[test]
	fn a_split_of_a_component_for_every_target_keeps_the_rest_and_refuses_a_lone_target() {
		let (_d, s, _root) = open_example("lt-fizz");
		shared_app(&s, &[]);
		let mut all: Vec<String> = s
			.get_targets()
			.unwrap()
			.iter()
			.map(|t| t.target.id.clone())
			.collect();
		all.dedup();
		assert!(all.len() > 1, "{all:?}");
		let first = &all[0];
		s.split_component_for_target("app", first, "Split", Source::Ui)
			.unwrap();
		let views = s.get_components().unwrap();
		let kept = &views
			.iter()
			.find(|v| v.component.id == "app")
			.unwrap()
			.component;
		assert_eq!(kept.targets.len(), all.len() - 1);
		assert!(!kept.targets.contains(first));
		// The copy serves only its target, so splitting it again has nothing to do.
		let err = s
			.split_component_for_target(&format!("app-{first}"), first, "Split", Source::Ui)
			.unwrap_err();
		assert!(err.to_string().contains("nothing to split"), "{err}");
		let err = s
			.split_component_for_target("app", first, "Split", Source::Ui)
			.unwrap_err();
		assert!(err.to_string().contains("does not apply"), "{err}");
	}
}
