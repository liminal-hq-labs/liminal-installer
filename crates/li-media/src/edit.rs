// Reading and changing the `[[media]]` entries of `installer.toml` without disturbing the rest of the file.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The Studio, the MCP tools and the CLI change a medium through these functions, so the text of
//! `installer.toml` is edited one way: a function takes the file's text and returns the new text.
//! Comments, blank lines and every other section are kept; only the `[[media]]` entry named is
//! touched, and an edit rewrites that entry's `[[media.target]]` tables when it changes the
//! targets.

use serde::Deserialize;
use toml_edit::{Array, ArrayOfTables, DocumentMut, Item, Table, value};

use crate::types::{CommonMode, MediaEdit, MediaInfo, MediaKind, MediaTarget, Overflow};

/// What stopped a read or an edit.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EditError {
	#[error("installer.toml: {0}")]
	Parse(String),
	#[error("no medium called `{0}`")]
	NotFound(String),
	#[error("a medium called `{0}` already exists")]
	Duplicate(String),
}

/// What a `[[media]]` entry may leave out.
#[derive(Deserialize)]
struct RawMedia {
	id: String,
	kind: MediaKind,
	#[serde(default)]
	label: String,
	#[serde(default = "auto")]
	serial: String,
	#[serde(default = "auto_common")]
	common: CommonMode,
	#[serde(default)]
	exclude: Vec<String>,
	#[serde(default = "error_overflow")]
	overflow: Overflow,
	#[serde(default = "default_reserve")]
	reserve: u64,
	#[serde(default)]
	readme: Option<String>,
	#[serde(default)]
	extra: Vec<String>,
	#[serde(default)]
	autorun: Option<String>,
	#[serde(default, rename = "target")]
	targets: Vec<MediaTarget>,
}

#[derive(Deserialize)]
struct RawFile {
	#[serde(default)]
	media: Vec<RawMedia>,
}

fn auto() -> String {
	"auto".to_owned()
}

fn auto_common() -> CommonMode {
	CommonMode::Auto
}

fn error_overflow() -> Overflow {
	Overflow::Error
}

/// The bytes that stay free when `reserve` is left out: 16 KiB.
pub const DEFAULT_RESERVE: u64 = 16 * 1024;

fn default_reserve() -> u64 {
	DEFAULT_RESERVE
}

/// The `[[media]]` entries of `installer.toml`, with what an entry leaves out filled in.
pub fn read_media(text: &str) -> Result<Vec<MediaInfo>, EditError> {
	let file: RawFile = toml::from_str(text).map_err(|e| EditError::Parse(e.to_string()))?;
	Ok(file
		.media
		.into_iter()
		.map(|m| MediaInfo {
			id: m.id,
			kind: m.kind,
			label: m.label,
			serial: m.serial,
			common: m.common,
			exclude: m.exclude,
			overflow: m.overflow,
			reserve: m.reserve,
			readme: m.readme.filter(|r| !r.is_empty()),
			extra: m.extra,
			autorun: m.autorun.filter(|a| !a.is_empty()),
			targets: m.targets,
		})
		.collect())
}

fn kind_name(kind: MediaKind) -> &'static str {
	match kind {
		MediaKind::Floppy1440 => "floppy-1440",
		MediaKind::Cdrom => "cdrom",
	}
}

fn common_name(common: CommonMode) -> &'static str {
	match common {
		CommonMode::Auto => "auto",
		CommonMode::None => "none",
	}
}

fn overflow_name(overflow: Overflow) -> &'static str {
	match overflow {
		Overflow::Error => "error",
		Overflow::Span => "span",
	}
}

fn strings(items: &[String]) -> Item {
	value(items.iter().map(String::as_str).collect::<Array>())
}

fn targets_item(targets: &[MediaTarget]) -> Item {
	let mut tables = ArrayOfTables::new();
	for t in targets {
		let mut table = Table::new();
		table["target"] = value(t.target.as_str());
		table["dir"] = value(t.dir.as_str());
		tables.push(table);
	}
	Item::ArrayOfTables(tables)
}

fn document(text: &str) -> Result<DocumentMut, EditError> {
	text.parse::<DocumentMut>()
		.map_err(|e| EditError::Parse(e.to_string()))
}

fn media_tables(doc: &mut DocumentMut) -> Option<&mut ArrayOfTables> {
	doc.get_mut("media").and_then(Item::as_array_of_tables_mut)
}

fn index_of(doc: &mut DocumentMut, id: &str) -> Result<usize, EditError> {
	media_tables(doc)
		.and_then(|tables| {
			tables
				.iter()
				.position(|t| t.get("id").and_then(Item::as_str) == Some(id))
		})
		.ok_or_else(|| EditError::NotFound(id.to_owned()))
}

/// The text with a new `[[media]]` entry added after everything else. The id must be new.
pub fn add_media(text: &str, info: &MediaInfo) -> Result<String, EditError> {
	let mut doc = document(text)?;
	if read_media(text)?.iter().any(|m| m.id == info.id) {
		return Err(EditError::Duplicate(info.id.clone()));
	}
	let mut table = Table::new();
	table["id"] = value(info.id.as_str());
	table["kind"] = value(kind_name(info.kind));
	table["label"] = value(info.label.as_str());
	table["serial"] = value(info.serial.as_str());
	table["common"] = value(common_name(info.common));
	table["exclude"] = strings(&info.exclude);
	table["overflow"] = value(overflow_name(info.overflow));
	table["reserve"] = value(info.reserve as i64);
	if let Some(r) = &info.readme {
		table["readme"] = value(r.as_str());
	}
	if !info.extra.is_empty() {
		table["extra"] = strings(&info.extra);
	}
	if let Some(a) = &info.autorun {
		table["autorun"] = value(a.as_str());
	}
	table["target"] = targets_item(&info.targets);
	match media_tables(&mut doc) {
		Some(tables) => tables.push(table),
		None => {
			let mut tables = ArrayOfTables::new();
			tables.push(table);
			doc["media"] = Item::ArrayOfTables(tables);
		}
	}
	let mut out = doc.to_string();
	if !text.is_empty() && !text.ends_with('\n') && out.starts_with(text) {
		// toml_edit keeps the text as it was, so a missing final newline is the file's own.
		out = out.replacen(text, &format!("{text}\n"), 1);
	}
	Ok(out)
}

/// The text with `edit` applied to the entry called `id`. A field the edit leaves out is not
/// touched; an empty `readme` or `autorun` takes the key out.
pub fn set_media(text: &str, id: &str, edit: &MediaEdit) -> Result<String, EditError> {
	let mut doc = document(text)?;
	let at = index_of(&mut doc, id)?;
	let table = media_tables(&mut doc)
		.and_then(|tables| tables.get_mut(at))
		.expect("the index was just found");
	if let Some(v) = &edit.label {
		table["label"] = value(v.as_str());
	}
	if let Some(v) = &edit.serial {
		table["serial"] = value(v.as_str());
	}
	if let Some(v) = edit.common {
		table["common"] = value(common_name(v));
	}
	if let Some(v) = &edit.exclude {
		table["exclude"] = strings(v);
	}
	if let Some(v) = edit.overflow {
		table["overflow"] = value(overflow_name(v));
	}
	if let Some(v) = edit.reserve {
		table["reserve"] = value(v as i64);
	}
	for (key, v) in [("readme", &edit.readme), ("autorun", &edit.autorun)] {
		match v {
			Some(v) if !v.is_empty() => table[key] = value(v.as_str()),
			Some(_) => {
				table.remove(key);
			}
			None => {}
		}
	}
	if let Some(v) = &edit.extra {
		if v.is_empty() {
			table.remove("extra");
		} else {
			table["extra"] = strings(v);
		}
	}
	if let Some(v) = &edit.targets {
		table["target"] = targets_item(v);
	}
	Ok(doc.to_string())
}

/// The text without the entry called `id` and its targets.
pub fn remove_media(text: &str, id: &str) -> Result<String, EditError> {
	let mut doc = document(text)?;
	let at = index_of(&mut doc, id)?;
	let empty = {
		let tables = media_tables(&mut doc).expect("the index was just found");
		tables.remove(at);
		tables.is_empty()
	};
	if empty {
		doc.remove("media");
	}
	Ok(doc.to_string())
}

#[cfg(test)]
mod tests {
	use super::*;

	const FILE: &str = r#"# The product.
[product]
id = "hq.example"

# The floppy.
[[media]]
id = "floppy"
kind = "floppy-1440"
label = "EXAMPLE"   # eleven at most
exclude = ["extras"]

[[media.target]]
target = "dos-x86"
dir = ""

[[media.target]]
target = "win16-x86"
dir = "WIN31"

[[target]]
id = "dos-x86"
"#;

	#[test]
	fn an_entry_leaves_out_what_has_a_default() {
		let media = read_media(FILE).unwrap();
		assert_eq!(media.len(), 1);
		let m = &media[0];
		assert_eq!(m.serial, "auto");
		assert_eq!(m.common, CommonMode::Auto);
		assert_eq!(m.overflow, Overflow::Error);
		assert_eq!(m.reserve, DEFAULT_RESERVE);
		assert_eq!(m.exclude, vec!["extras".to_owned()]);
		assert_eq!(m.targets.len(), 2);
		assert_eq!(m.targets[1].dir, "WIN31");
	}

	#[test]
	fn an_edit_changes_the_fields_it_names_and_keeps_the_rest_of_the_file() {
		let out = set_media(
			FILE,
			"floppy",
			&MediaEdit {
				label: Some("NEW".into()),
				reserve: Some(8192),
				exclude: Some(vec![]),
				..Default::default()
			},
		)
		.unwrap();
		assert!(out.starts_with("# The product.\n[product]"));
		assert!(out.contains("# The floppy.\n[[media]]"));
		assert!(out.contains("[[target]]\nid = \"dos-x86\""));
		let m = &read_media(&out).unwrap()[0];
		assert_eq!(m.label, "NEW");
		assert_eq!(m.reserve, 8192);
		assert!(m.exclude.is_empty());
		assert_eq!(m.targets.len(), 2);
	}

	#[test]
	fn an_empty_readme_or_autorun_takes_the_key_out() {
		let with = set_media(
			FILE,
			"floppy",
			&MediaEdit {
				readme: Some("media/README.TXT".into()),
				autorun: Some("windows-x86".into()),
				extra: Some(vec!["LICENCE.TXT".into()]),
				..Default::default()
			},
		)
		.unwrap();
		let m = &read_media(&with).unwrap()[0];
		assert_eq!(m.readme.as_deref(), Some("media/README.TXT"));
		assert_eq!(m.autorun.as_deref(), Some("windows-x86"));
		let without = set_media(
			&with,
			"floppy",
			&MediaEdit {
				readme: Some(String::new()),
				autorun: Some(String::new()),
				extra: Some(vec![]),
				..Default::default()
			},
		)
		.unwrap();
		let m = &read_media(&without).unwrap()[0];
		assert!(m.readme.is_none() && m.autorun.is_none() && m.extra.is_empty());
		assert!(!without.contains("readme"));
	}

	#[test]
	fn the_targets_are_replaced_as_a_set() {
		let out = set_media(
			FILE,
			"floppy",
			&MediaEdit {
				targets: Some(vec![MediaTarget {
					target: "windows-x86".into(),
					dir: "WIN95".into(),
				}]),
				..Default::default()
			},
		)
		.unwrap();
		let m = &read_media(&out).unwrap()[0];
		assert_eq!(m.targets.len(), 1);
		assert_eq!(m.targets[0].target, "windows-x86");
		assert!(out.contains("[[target]]\nid = \"dos-x86\""));
	}

	fn sample(id: &str) -> MediaInfo {
		MediaInfo {
			id: id.into(),
			kind: MediaKind::Cdrom,
			label: "CD".into(),
			serial: "auto".into(),
			common: CommonMode::Auto,
			exclude: vec![],
			overflow: Overflow::Error,
			reserve: DEFAULT_RESERVE,
			readme: None,
			extra: vec![],
			autorun: Some("windows-x86".into()),
			targets: vec![MediaTarget {
				target: "windows-x86".into(),
				dir: "WIN95".into(),
			}],
		}
	}

	#[test]
	fn an_added_entry_goes_last_and_reads_back_the_same() {
		let out = add_media(FILE, &sample("cd")).unwrap();
		let media = read_media(&out).unwrap();
		assert_eq!(media.len(), 2);
		assert_eq!(media[1], sample("cd"));
		// The new entry follows the others, and the rest of the file is as it was.
		assert!(out.starts_with("# The product.\n[product]"));
		assert!(out.contains("label = \"EXAMPLE\"   # eleven at most"));
		assert!(out.ends_with("[[target]]\nid = \"dos-x86\"\n"));
		assert_eq!(
			add_media(&out, &sample("cd")),
			Err(EditError::Duplicate("cd".into()))
		);
	}

	#[test]
	fn the_first_entry_makes_the_array() {
		let out = add_media("[product]\nid = \"x\"\n", &sample("cd")).unwrap();
		assert_eq!(read_media(&out).unwrap(), vec![sample("cd")]);
		let back = remove_media(&out, "cd").unwrap();
		assert_eq!(back, "[product]\nid = \"x\"\n");
	}

	#[test]
	fn a_removed_entry_takes_its_targets_with_it() {
		let out = remove_media(FILE, "floppy").unwrap();
		assert!(!out.contains("media"));
		assert!(out.contains("[[target]]"));
		assert_eq!(
			remove_media(&out, "floppy"),
			Err(EditError::NotFound("floppy".into()))
		);
	}

	#[test]
	fn a_file_that_is_not_toml_is_refused() {
		assert!(matches!(read_media("[[media"), Err(EditError::Parse(_))));
		assert!(matches!(
			set_media("[[media", "x", &MediaEdit::default()),
			Err(EditError::Parse(_))
		));
	}
}
