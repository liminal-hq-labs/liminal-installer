// The Studio's themes: a theme's `theme.toml` read and edited in place, its assets, and the side image checked.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! One state for the Themes screen and the MCP tools (`SPEC.md` section 6). A theme is the folder
//! `themes/<id>/`. Its `theme.toml` is edited with `toml_edit`, so a person's comments, order and
//! spacing survive an edit made from a form ([`DocKey::ThemeToml`], one undo each). Its other files
//! are assets ([`DocKey::Asset`]): an import is one undo up to [`UNDO_LIMIT`] bytes, and a larger one
//! is written without a history entry, and the result says so.
//!
//! The rules live here and nowhere else. `bad-side-image` is the check `liminst check` runs
//! (`li_retro_build::side_image_file`, over `li_retro::side::Side`), the wizard's geometry is the
//! Win32 runtime's (D130), and the foot's brightness is measured from the picture's pixels.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use li_model::ThemeFile;
use li_retro::side::{MAX_BYTES, MAX_HEIGHT, MAX_WIDTH, Side};
use serde::{Deserialize, Serialize};
use toml_edit::{DocumentMut, Item, TableLike, Value};

use crate::backend::Severity;
use crate::checks::RENDERERS;
use crate::error::StudioError;
use crate::history::Source;
use crate::project::{Doc, DocKey, Project, is_asset_name};
use crate::studio::Studio;

/// An asset up to this many bytes keeps its bytes in the history, so Undo takes an import back.
pub const UNDO_LIMIT: usize = 1024 * 1024;

/// The widest a file the Studio imports as an asset may be.
pub const IMPORT_LIMIT: u64 = 256 * 1024 * 1024;

/// The width of the page beside the picture in the Win32 wizard, in pixels (D130).
pub const PAGE_WIDTH: u32 = 336;
/// The height of the button row under the picture, in pixels: a 164 by 328 picture gives a 500 by 380 window.
pub const BUTTON_ROW: u32 = 52;
/// How many rows at the picture's foot the step caption is drawn over.
pub const FOOT_ROWS: u32 = 24;
/// A foot whose mean luma is above this (0 to 1) is too light for the white caption. An estimate.
pub const LIGHT_FOOT_ABOVE: f32 = 0.5;

/// One row of a theme's `[pages]` table: a page the theme adds to any flow.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct PageRow {
	pub id: String,
	pub layout: String,
	#[serde(default)]
	#[ts(optional)]
	pub before: Option<String>,
	#[serde(default)]
	#[ts(optional)]
	pub after: Option<String>,
	#[serde(default)]
	pub skippable: bool,
}

/// What a theme's asset is, from its extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
#[serde(rename_all = "lowercase")]
pub enum AssetKind {
	Image,
	Audio,
	Other,
}

/// One file of a theme's folder that is not `theme.toml` or a layout.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct AssetInfo {
	/// The path below the theme's folder, with `/` separators.
	pub name: String,
	pub kind: AssetKind,
	#[ts(type = "number")]
	pub size: u64,
	/// The file's absolute path, which the shell lets the web view load through Tauri's asset protocol.
	pub path: String,
	/// Pixels, for a bitmap or a PNG whose header says.
	#[ts(optional)]
	pub width: Option<u32>,
	#[ts(optional)]
	pub height: Option<u32>,
	/// What uses it: `win32.side_image`, `audio.music`, or `layout:<id>`.
	pub used_by: Vec<String>,
}

/// The limits and geometry the side picture is checked against, so the screen states them without a copy.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct SideLimits {
	pub max_width: u32,
	pub max_height: u32,
	pub max_bytes: u32,
	pub page_width: u32,
	pub button_row: u32,
	pub foot_rows: u32,
	pub light_foot_above: f32,
}

/// The side picture a theme names, and what the Win32 wizard would make of it.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct SideImageInfo {
	/// The name `[win32] side_image` gives, below the theme's folder.
	pub name: String,
	/// The file's absolute path, when it exists.
	#[ts(optional)]
	pub path: Option<String>,
	#[ts(optional)]
	pub width: Option<u32>,
	#[ts(optional)]
	pub height: Option<u32>,
	#[ts(optional)]
	pub bits: Option<u16>,
	#[ts(type = "number")]
	pub bytes: u64,
	/// The wizard's client size with this picture, when the picture is usable.
	#[ts(optional)]
	pub window_width: Option<u32>,
	#[ts(optional)]
	pub window_height: Option<u32>,
	/// The mean luma (0 to 1) of the bottom rows, under the white caption.
	#[ts(optional)]
	pub foot_luma: Option<f32>,
	pub light_foot: bool,
	pub limits: SideLimits,
}

/// A finding about a theme, with the code `liminst check` uses where there is one.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ThemeProblem {
	pub code: String,
	pub severity: Severity,
	pub message: String,
}

/// One row of the Themes screen's list.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ThemeSummary {
	pub id: String,
	pub name: String,
	pub renderers: Vec<String>,
	#[ts(optional)]
	pub fallback: Option<String>,
	/// The targets (`os-arch:renderer`) that use the theme.
	pub targets: Vec<String>,
	/// Whether it is the project's default theme.
	pub is_default: bool,
	/// Whether it has a stage layout.
	pub has_stage: bool,
	#[ts(optional)]
	pub side_image: Option<String>,
	pub layouts: Vec<String>,
	pub assets: usize,
	pub problems: usize,
}

/// A theme as the screen shows it.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ThemeView {
	pub summary: ThemeSummary,
	/// The text of `theme.toml`, with its comments.
	pub toml: String,
	pub pages: Vec<PageRow>,
	#[ts(optional)]
	pub music: Option<String>,
	pub assets: Vec<AssetInfo>,
	#[ts(optional)]
	pub side: Option<SideImageInfo>,
	pub problems: Vec<ThemeProblem>,
	/// The renderer names a theme may list.
	pub known_renderers: Vec<String>,
}

/// A change to a theme. A field left out is not touched; an empty string clears `fallback`, `music`
/// and `side_image`. `toml` replaces the whole file and is not combined with the others.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ThemeEdit {
	#[serde(default)]
	#[ts(optional)]
	pub toml: Option<String>,
	#[serde(default)]
	#[ts(optional)]
	pub name: Option<String>,
	#[serde(default)]
	#[ts(optional)]
	pub renderers: Option<Vec<String>>,
	#[serde(default)]
	#[ts(optional)]
	pub fallback: Option<String>,
	/// The whole `[pages]` table: rows left out are removed.
	#[serde(default)]
	#[ts(optional)]
	pub pages: Option<Vec<PageRow>>,
	#[serde(default)]
	#[ts(optional)]
	pub music: Option<String>,
	#[serde(default)]
	#[ts(optional)]
	pub side_image: Option<String>,
}

/// What importing or removing an asset did.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct AssetResult {
	pub theme: String,
	pub name: String,
	/// True when the change is one undo; false above [`UNDO_LIMIT`] bytes.
	pub undoable: bool,
	/// True when an asset of that name was there already.
	pub replaced: bool,
	#[ts(type = "number")]
	pub bytes: u64,
}

// ---- what a file says about itself ----

fn kind_of(name: &str) -> AssetKind {
	let ext = name
		.rsplit_once('.')
		.map(|(_, e)| e.to_ascii_lowercase())
		.unwrap_or_default();
	match ext.as_str() {
		"bmp" | "png" | "jpg" | "jpeg" | "gif" | "svg" | "webp" => AssetKind::Image,
		"mod" | "xm" | "s3m" | "it" | "mid" | "midi" | "wav" | "ogg" | "mp3" | "flac" => {
			AssetKind::Audio
		}
		_ => AssetKind::Other,
	}
}

/// Pixel size from a bitmap's or PNG's header, when the first bytes say.
fn dimensions(head: &[u8]) -> Option<(u32, u32)> {
	let le = |at: usize| {
		head.get(at..at + 4)
			.map(|b| u32::from_le_bytes(b.try_into().unwrap()))
	};
	let be = |at: usize| {
		head.get(at..at + 4)
			.map(|b| u32::from_be_bytes(b.try_into().unwrap()))
	};
	if head.starts_with(b"BM") {
		// A bottom-up bitmap has a positive height; a top-down one has it negated.
		let h = le(22)? as i32;
		return Some((le(18)?, h.unsigned_abs()));
	}
	if head.starts_with(b"\x89PNG\r\n\x1a\n") {
		return Some((be(16)?, be(20)?));
	}
	None
}

fn head_of(path: &Path) -> Vec<u8> {
	let mut head = vec![0u8; 32];
	let n = fs::File::open(path)
		.and_then(|mut f| f.read(&mut head))
		.unwrap_or(0);
	head.truncate(n);
	head
}

/// The mean luma (0 to 1) of the bottom `rows` rows of a bitmap `Side::parse` accepted. The file is
/// bottom-up, so those rows are the first ones stored.
fn foot_luma(file: &[u8], side: &Side, rows: u32) -> f32 {
	let (w, h) = (side.width as usize, side.height as usize);
	let depth = usize::from(side.bit_count);
	let stride = (w * depth).div_ceil(32) * 4;
	let rows = (rows as usize).min(h);
	let (mut sum, mut count) = (0f64, 0f64);
	for row in 0..rows {
		let line = side.bits + row * stride;
		for x in 0..w {
			let (r, g, b) = if depth == 8 {
				let index = usize::from(file[line + x]);
				let at = side.info + 40 + index * 4;
				(file[at + 2], file[at + 1], file[at])
			} else {
				let at = line + x * 3;
				(file[at + 2], file[at + 1], file[at])
			};
			sum += 0.299 * f64::from(r) + 0.587 * f64::from(g) + 0.114 * f64::from(b);
			count += 1.0;
		}
	}
	if count == 0.0 {
		0.0
	} else {
		(sum / count / 255.0) as f32
	}
}

fn limits() -> SideLimits {
	SideLimits {
		max_width: MAX_WIDTH,
		max_height: MAX_HEIGHT,
		max_bytes: MAX_BYTES as u32,
		page_width: PAGE_WIDTH,
		button_row: BUTTON_ROW,
		foot_rows: FOOT_ROWS,
		light_foot_above: LIGHT_FOOT_ABOVE,
	}
}

/// The side picture a theme names, with the findings about it.
fn side_image(
	project: &Project,
	id: &str,
	name: &str,
	problems: &mut Vec<ThemeProblem>,
) -> SideImageInfo {
	let dir = project.root.join("themes").join(id);
	let path = dir.join(name);
	let exists = path.is_file();
	let bytes = fs::metadata(&path).map_or(0, |m| m.len());
	let head = if exists { head_of(&path) } else { Vec::new() };
	let (hw, hh) = dimensions(&head).map_or((None, None), |(w, h)| (Some(w), Some(h)));
	let mut info = SideImageInfo {
		name: name.to_owned(),
		path: exists.then(|| path.display().to_string()),
		width: hw,
		height: hh,
		bits: None,
		bytes,
		window_width: None,
		window_height: None,
		foot_luma: None,
		light_foot: false,
		limits: limits(),
	};
	match li_retro_build::side_image_file(&dir, name) {
		Err(message) => problems.push(ThemeProblem {
			code: "bad-side-image".to_owned(),
			severity: Severity::Error,
			message,
		}),
		Ok(file) => {
			if let Ok(side) = Side::parse(&file) {
				info.width = Some(side.width as u32);
				info.height = Some(side.height as u32);
				info.bits = Some(side.bit_count);
				info.window_width = Some(side.width as u32 + PAGE_WIDTH);
				info.window_height = Some(side.height as u32 + BUTTON_ROW);
				let luma = foot_luma(&file, &side, FOOT_ROWS);
				info.foot_luma = Some(luma);
				info.light_foot = luma > LIGHT_FOOT_ABOVE;
				if info.light_foot {
					problems.push(ThemeProblem {
						code: "light-foot".to_owned(),
						severity: Severity::Warning,
						message: format!(
							"the bottom {FOOT_ROWS} rows of the side image are light (mean luma {:.0}%), so the white `Step N of M` caption will be hard to read",
							luma * 100.0
						),
					});
				}
			}
		}
	}
	info
}

// ---- format-keeping edits ----

fn invalid_edit(why: impl ToString) -> StudioError {
	StudioError::invalid("theme edit", why)
}

/// Sets `key` to `new`, keeping the old value's spacing and trailing comment.
fn set_value(table: &mut dyn TableLike, key: &str, new: Value) {
	match table.get_mut(key).and_then(Item::as_value_mut) {
		Some(old) => {
			let decor = old.decor().clone();
			*old = new;
			*old.decor_mut() = decor;
		}
		None => {
			table.insert(key, Item::Value(new));
		}
	}
}

fn string_at(table: &dyn TableLike, key: &str) -> Option<String> {
	table.get(key)?.as_str().map(str::to_owned)
}

fn strings_at(table: &dyn TableLike, key: &str) -> Vec<String> {
	table
		.get(key)
		.and_then(Item::as_array)
		.map(|a| {
			a.iter()
				.filter_map(Value::as_str)
				.map(str::to_owned)
				.collect()
		})
		.unwrap_or_default()
}

/// Sets or (with `None`) removes a string key.
fn put_string(table: &mut dyn TableLike, key: &str, value: Option<&str>) {
	match value {
		Some(v) => {
			if string_at(table, key).as_deref() != Some(v) {
				set_value(table, key, Value::from(v));
			}
		}
		None => {
			table.remove(key);
		}
	}
}

/// The table `name` of the document, made when it is missing.
fn section<'a>(doc: &'a mut DocumentMut, name: &str) -> Result<&'a mut dyn TableLike, StudioError> {
	if !doc.contains_key(name) {
		doc.insert(name, toml_edit::table());
	}
	doc.get_mut(name)
		.and_then(Item::as_table_like_mut)
		.ok_or_else(|| invalid_edit(format!("[{name}] is not a table")))
}

fn clear_section_if_empty(doc: &mut DocumentMut, name: &str) {
	let empty = doc
		.get(name)
		.and_then(Item::as_table_like)
		.is_some_and(|t| t.is_empty());
	if empty {
		doc.remove(name);
	}
}

fn page_rows(file: &ThemeFile) -> Vec<PageRow> {
	file.pages
		.iter()
		.map(|(id, p)| PageRow {
			id: id.clone(),
			layout: p.layout.clone(),
			before: p.before.clone(),
			after: p.after.clone(),
			skippable: p.skippable,
		})
		.collect()
}

fn set_page(table: &mut dyn TableLike, row: &PageRow) {
	put_string(table, "layout", Some(&row.layout));
	put_string(
		table,
		"before",
		row.before.as_deref().filter(|s| !s.is_empty()),
	);
	put_string(
		table,
		"after",
		row.after.as_deref().filter(|s| !s.is_empty()),
	);
	if row.skippable {
		if table.get("skippable").and_then(Item::as_bool) != Some(true) {
			set_value(table, "skippable", Value::from(true));
		}
	} else {
		table.remove("skippable");
	}
}

/// `text` with `edit` applied, keeping everything the edit does not name exactly as written.
pub fn apply_edit(text: &str, id: &str, edit: &ThemeEdit) -> Result<String, StudioError> {
	if let Some(whole) = &edit.toml {
		if edit.name.is_some()
			|| edit.renderers.is_some()
			|| edit.fallback.is_some()
			|| edit.pages.is_some()
			|| edit.music.is_some()
			|| edit.side_image.is_some()
		{
			return Err(invalid_edit(
				"`toml` replaces the whole file; send no other field with it",
			));
		}
		return checked(whole.clone(), id);
	}
	let mut doc: DocumentMut = text
		.parse()
		.map_err(|e| StudioError::invalid("theme.toml", e))?;
	{
		let theme = section(&mut doc, "theme")?;
		if let Some(name) = &edit.name {
			if name.trim().is_empty() {
				return Err(invalid_edit("the name is empty"));
			}
			put_string(theme, "name", Some(name));
		}
		if let Some(renderers) = &edit.renderers {
			if renderers.is_empty() {
				return Err(invalid_edit("a theme lists at least one renderer"));
			}
			if let Some(bad) = renderers.iter().find(|r| !RENDERERS.contains(&r.as_str())) {
				return Err(invalid_edit(format!("`{bad}` is not a renderer")));
			}
			if strings_at(theme, "renderers") != *renderers {
				let array = renderers
					.iter()
					.map(String::as_str)
					.collect::<toml_edit::Array>();
				set_value(theme, "renderers", Value::Array(array));
			}
		}
		if let Some(fallback) = &edit.fallback {
			put_string(
				theme,
				"fallback",
				Some(fallback.as_str()).filter(|f| !f.is_empty()),
			);
		}
	}
	if let Some(rows) = &edit.pages {
		let mut seen = std::collections::BTreeSet::new();
		for row in rows {
			if row.id.is_empty() || row.layout.is_empty() {
				return Err(invalid_edit("a page needs an id and a layout"));
			}
			if !seen.insert(row.id.as_str()) {
				return Err(invalid_edit(format!("page `{}` is listed twice", row.id)));
			}
		}
		if rows.is_empty() {
			doc.remove("pages");
		} else {
			let pages = section(&mut doc, "pages")?;
			let stale: Vec<String> = pages
				.iter()
				.map(|(k, _)| k.to_owned())
				.filter(|k| !rows.iter().any(|r| &r.id == k))
				.collect();
			for key in stale {
				pages.remove(&key);
			}
			for row in rows {
				match pages.get_mut(&row.id).and_then(Item::as_table_like_mut) {
					Some(existing) => set_page(existing, row),
					None => {
						let mut inline = toml_edit::InlineTable::new();
						set_page(&mut inline, row);
						pages.insert(&row.id, Item::Value(Value::InlineTable(inline)));
					}
				}
			}
		}
	}
	if let Some(music) = &edit.music {
		if music.is_empty() {
			if let Some(audio) = doc.get_mut("audio").and_then(Item::as_table_like_mut) {
				audio.remove("music");
			}
			clear_section_if_empty(&mut doc, "audio");
		} else {
			put_string(section(&mut doc, "audio")?, "music", Some(music));
		}
	}
	if let Some(name) = &edit.side_image {
		if name.is_empty() {
			if let Some(win32) = doc.get_mut("win32").and_then(Item::as_table_like_mut) {
				win32.remove("side_image");
			}
			clear_section_if_empty(&mut doc, "win32");
		} else {
			put_string(section(&mut doc, "win32")?, "side_image", Some(name));
		}
	}
	checked(doc.to_string(), id)
}

/// `text` when it is a theme file for `id`.
fn checked(text: String, id: &str) -> Result<String, StudioError> {
	let file: ThemeFile =
		toml::from_str(&text).map_err(|e| StudioError::invalid("theme.toml", e))?;
	if file.theme.id != id {
		return Err(StudioError::invalid(
			"theme.toml",
			format!(
				"its id is `{}`; the theme's folder is `{id}`",
				file.theme.id
			),
		));
	}
	Ok(text)
}

// ---- reading a theme ----

/// Every asset below `dir`: files that are not `theme.toml` and not layouts.
fn walk_assets(dir: &Path, prefix: &str, out: &mut Vec<(String, PathBuf, u64)>) {
	let Ok(rd) = fs::read_dir(dir) else { return };
	let mut entries: Vec<_> = rd.filter_map(Result::ok).collect();
	entries.sort_by_key(|e| e.file_name());
	for entry in entries {
		let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
		let Ok(kind) = entry.file_type() else {
			continue;
		};
		if kind.is_dir() {
			walk_assets(&entry.path(), &format!("{name}/"), out);
		} else if kind.is_file() && is_asset_name(&name) {
			let size = entry.metadata().map_or(0, |m| m.len());
			out.push((name, entry.path(), size));
		}
	}
}

fn assets_of(project: &Project, id: &str, file: &ThemeFile) -> Vec<AssetInfo> {
	let dir = project.root.join("themes").join(id);
	let mut found = Vec::new();
	walk_assets(&dir, "", &mut found);
	let layout_text: Vec<(&String, String)> = project
		.layouts
		.iter()
		.map(|(lid, l)| (lid, serde_json::to_string(l).unwrap_or_default()))
		.collect();
	let side = file.win32.as_ref().and_then(|w| w.side_image.as_deref());
	let music = file.audio.as_ref().map(|a| a.music.as_str());
	found
		.into_iter()
		.map(|(name, path, size)| {
			let mut used_by = Vec::new();
			if side == Some(name.as_str()) {
				used_by.push("win32.side_image".to_owned());
			}
			if music == Some(name.as_str()) {
				used_by.push("audio.music".to_owned());
			}
			let quoted = format!("\"{name}\"");
			let base = format!("\"{}\"", name.rsplit('/').next().unwrap_or(&name));
			for (lid, text) in &layout_text {
				if text.contains(&quoted) || text.contains(&base) {
					used_by.push(format!("layout:{lid}"));
				}
			}
			let (width, height) =
				dimensions(&head_of(&path)).map_or((None, None), |(w, h)| (Some(w), Some(h)));
			AssetInfo {
				kind: kind_of(&name),
				size,
				path: path.display().to_string(),
				width,
				height,
				used_by,
				name,
			}
		})
		.collect()
}

fn theme_layouts(project: &Project, id: &str) -> Vec<String> {
	let prefix = format!("{id}/");
	project
		.layouts
		.keys()
		.filter(|k| k.starts_with(&prefix))
		.cloned()
		.collect()
}

fn problems_of(
	project: &Project,
	id: &str,
	file: &ThemeFile,
	assets: &[AssetInfo],
) -> (Vec<ThemeProblem>, Option<SideImageInfo>) {
	let mut problems = Vec::new();
	let side = file
		.win32
		.as_ref()
		.and_then(|w| w.side_image.as_deref())
		.map(|name| side_image(project, id, name, &mut problems));
	if let Some(audio) = &file.audio
		&& !assets.iter().any(|a| a.name == audio.music)
	{
		problems.push(ThemeProblem {
			code: "missing-music".to_owned(),
			severity: Severity::Warning,
			message: format!("the music `{}` is not in the theme's folder", audio.music),
		});
	}
	for (page, insert) in &file.pages {
		let own = format!("{id}/{}", insert.layout);
		if !project.layouts.contains_key(&own) && !project.layouts.contains_key(&insert.layout) {
			problems.push(ThemeProblem {
				code: "missing-layout".to_owned(),
				severity: Severity::Error,
				message: format!(
					"theme page `{page}` uses layout `{}`, which the theme does not have",
					insert.layout
				),
			});
		}
	}
	(problems, side)
}

fn summary_of(
	project: &Project,
	id: &str,
	file: &ThemeFile,
	assets: usize,
	problems: usize,
) -> ThemeSummary {
	let layouts = theme_layouts(project, id);
	ThemeSummary {
		id: id.to_owned(),
		name: file.theme.name.clone(),
		renderers: file.theme.renderers.clone(),
		fallback: file.theme.fallback.clone(),
		targets: project
			.installer
			.targets
			.iter()
			.filter(|t| project.theme_for(t).as_deref() == Some(id))
			.map(li_model::Target::full_id)
			.collect(),
		is_default: project.installer.defaults.theme.as_deref() == Some(id),
		has_stage: layouts.iter().any(|l| l == &format!("{id}/stage")),
		side_image: file.win32.as_ref().and_then(|w| w.side_image.clone()),
		layouts,
		assets,
		problems,
	}
}

fn view_of(project: &Project, id: &str) -> Result<ThemeView, StudioError> {
	let file = project
		.themes
		.get(id)
		.ok_or_else(|| StudioError::NotFound(format!("theme `{id}`")))?;
	let manifest = project.root.join("themes").join(id).join("theme.toml");
	let toml = fs::read_to_string(&manifest).map_err(|e| StudioError::io(&manifest, e))?;
	let assets = assets_of(project, id, file);
	let (problems, side) = problems_of(project, id, file, &assets);
	Ok(ThemeView {
		summary: summary_of(project, id, file, assets.len(), problems.len()),
		toml,
		pages: page_rows(file),
		music: file.audio.as_ref().map(|a| a.music.clone()),
		assets,
		side,
		problems,
		known_renderers: RENDERERS.iter().map(|r| (*r).to_owned()).collect(),
	})
}

// ---- the Studio's theme calls ----

impl Studio {
	/// Every theme of the project with the targets that use it.
	pub fn list_themes(&self) -> Result<Vec<ThemeSummary>, StudioError> {
		self.with_project(|p| {
			p.themes
				.iter()
				.map(|(id, file)| {
					let mut assets = Vec::new();
					walk_assets(&p.root.join("themes").join(id), "", &mut assets);
					let assets_info = assets_of(p, id, file);
					let (problems, _) = problems_of(p, id, file, &assets_info);
					Ok(summary_of(p, id, file, assets.len(), problems.len()))
				})
				.collect()
		})
	}

	/// One theme: its `theme.toml` as written, its pages, assets, side picture and findings.
	pub fn get_theme(&self, id: &str) -> Result<ThemeView, StudioError> {
		DocKey::Theme(id.to_owned()).validate()?;
		self.with_project(|p| view_of(p, id))
	}

	/// Changes a theme's `theme.toml` with a format-keeping edit; one undoable change.
	pub fn update_theme(
		&self,
		id: &str,
		edit: &ThemeEdit,
		label: &str,
		source: Source,
	) -> Result<ThemeView, StudioError> {
		DocKey::Theme(id.to_owned()).validate()?;
		let key = DocKey::ThemeToml(id.to_owned());
		let after = self.with_project(|p| {
			if !p.themes.contains_key(id) {
				return Err(StudioError::NotFound(format!("theme `{id}`")));
			}
			let path = p.root.join("themes").join(id).join("theme.toml");
			let text = fs::read_to_string(&path).map_err(|e| StudioError::io(&path, e))?;
			apply_edit(&text, id, edit)
		})?;
		self.apply(key, Some(Doc::ThemeToml(after)), label, source)?;
		self.get_theme(id)
	}

	/// Copies the file at `from` into a theme as `name` (`assets/<file name>` by default), replacing an
	/// asset of that name. A file above [`UNDO_LIMIT`] bytes is written without a history entry. The
	/// theme's side picture is refused when it would not pass `bad-side-image`.
	pub fn import_asset(
		&self,
		theme: &str,
		from: &Path,
		name: Option<&str>,
		label: &str,
		source: Source,
	) -> Result<AssetResult, StudioError> {
		DocKey::Theme(theme.to_owned()).validate()?;
		let meta = fs::metadata(from).map_err(|e| StudioError::io(from, e))?;
		if !meta.is_file() {
			return Err(StudioError::invalid("asset", "it is not a file"));
		}
		if meta.len() > IMPORT_LIMIT {
			return Err(StudioError::invalid(
				"asset",
				format!("it is larger than {} MiB", IMPORT_LIMIT / 1024 / 1024),
			));
		}
		let default = from
			.file_name()
			.map(|n| format!("assets/{}", n.to_string_lossy()))
			.ok_or_else(|| StudioError::invalid("asset", "it has no file name"))?;
		let name = name.map_or(default, str::to_owned);
		if !is_asset_name(&name) {
			return Err(StudioError::invalid(
				"asset name",
				format!("`{name}` is not a path below the theme's folder for an asset"),
			));
		}
		let bytes = fs::read(from).map_err(|e| StudioError::io(from, e))?;
		let key = DocKey::Asset(format!("themes/{theme}/{name}"));
		let (replaced, is_side) = self.with_project(|p| {
			let file = p
				.themes
				.get(theme)
				.ok_or_else(|| StudioError::NotFound(format!("theme `{theme}`")))?;
			let is_side =
				file.win32.as_ref().and_then(|w| w.side_image.as_deref()) == Some(name.as_str());
			Ok((p.get(&key).is_some(), is_side))
		})?;
		if is_side && let Err(why) = Side::parse(&bytes) {
			return Err(StudioError::invalid("bad-side-image", why));
		}
		let undoable = bytes.len() <= UNDO_LIMIT;
		let size = bytes.len() as u64;
		if undoable {
			self.apply(key, Some(Doc::Asset(bytes)), label, source)?;
		} else {
			self.apply_unrecorded(key, Some(Doc::Asset(bytes)), label, source)?;
		}
		Ok(AssetResult {
			theme: theme.to_owned(),
			name,
			undoable,
			replaced,
			bytes: size,
		})
	}

	/// Removes an asset from a theme's folder. One undo when the file is up to [`UNDO_LIMIT`] bytes.
	pub fn remove_asset(
		&self,
		theme: &str,
		name: &str,
		label: &str,
		source: Source,
	) -> Result<AssetResult, StudioError> {
		DocKey::Theme(theme.to_owned()).validate()?;
		if !is_asset_name(name) {
			return Err(StudioError::invalid("asset name", name));
		}
		let key = DocKey::Asset(format!("themes/{theme}/{name}"));
		let before = self.with_project(|p| {
			if !p.themes.contains_key(theme) {
				return Err(StudioError::NotFound(format!("theme `{theme}`")));
			}
			p.get(&key)
				.ok_or_else(|| StudioError::NotFound(format!("asset `{name}` of theme `{theme}`")))
		})?;
		let Doc::Asset(bytes) = before else {
			return Err(StudioError::invalid("asset", name));
		};
		let (size, undoable) = (bytes.len() as u64, bytes.len() <= UNDO_LIMIT);
		if undoable {
			self.apply(key, None, label, source)?;
		} else {
			self.apply_unrecorded(key, None, label, source)?;
		}
		Ok(AssetResult {
			theme: theme.to_owned(),
			name: name.to_owned(),
			undoable,
			replaced: false,
			bytes: size,
		})
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::studio::testutil::open_example;

	const FIXTURE: &str = "# Header comment.\n\n[theme]\nid        = \"t\"\nname      = \"T\" # the name\nrenderers = [\"win32-classic\"]\nfallback  = \"plain\"\n\n[pages]\n# the intro\nintro = { layout = \"intro\", before = \"welcome\", skippable = true }\n\n[audio]\nmusic = \"assets/theme.mod\"\n";

	fn edit() -> ThemeEdit {
		ThemeEdit::default()
	}

	#[test]
	fn an_edit_keeps_comments_order_and_spacing() {
		let out = apply_edit(
			FIXTURE,
			"t",
			&ThemeEdit {
				name: Some("Renamed".into()),
				..edit()
			},
		)
		.unwrap();
		assert_eq!(out, FIXTURE.replace("\"T\"", "\"Renamed\""));
		// No change at all is byte for byte the same file.
		assert_eq!(apply_edit(FIXTURE, "t", &edit()).unwrap(), FIXTURE);
		let same = ThemeEdit {
			renderers: Some(vec!["win32-classic".into()]),
			fallback: Some("plain".into()),
			..edit()
		};
		assert_eq!(apply_edit(FIXTURE, "t", &same).unwrap(), FIXTURE);
	}

	#[test]
	fn pages_music_and_the_side_image_are_edited_in_place() {
		let out = apply_edit(
			FIXTURE,
			"t",
			&ThemeEdit {
				renderers: Some(vec!["win16".into(), "win32-classic".into()]),
				fallback: Some(String::new()),
				pages: Some(vec![
					PageRow {
						id: "intro".into(),
						layout: "intro".into(),
						before: Some("welcome".into()),
						after: None,
						skippable: false,
					},
					PageRow {
						id: "outro".into(),
						layout: "outro".into(),
						before: None,
						after: Some("finish".into()),
						skippable: true,
					},
				]),
				music: Some(String::new()),
				side_image: Some("side.bmp".into()),
				..edit()
			},
		)
		.unwrap();
		assert!(out.starts_with("# Header comment.\n"));
		assert!(out.contains("# the name"), "{out}");
		assert!(out.contains("# the intro"), "{out}");
		assert!(
			out.contains("renderers = [\"win16\", \"win32-classic\"]"),
			"{out}"
		);
		assert!(!out.contains("fallback"), "{out}");
		assert!(!out.contains("[audio]") && !out.contains("music"), "{out}");
		assert!(
			out.contains("[win32]") && out.contains("side_image = \"side.bmp\""),
			"{out}"
		);
		assert!(out.contains("outro = {"), "{out}");
		let file: ThemeFile = toml::from_str(&out).unwrap();
		assert_eq!(file.pages.len(), 2);
		assert!(!file.pages["intro"].skippable);
		assert_eq!(file.pages["outro"].after.as_deref(), Some("finish"));
		// Removing the side image takes its empty table with it.
		let back = apply_edit(
			&out,
			"t",
			&ThemeEdit {
				side_image: Some(String::new()),
				pages: Some(Vec::new()),
				..edit()
			},
		)
		.unwrap();
		assert!(
			!back.contains("[win32]") && !back.contains("[pages]"),
			"{back}"
		);
	}

	#[test]
	fn a_bad_edit_is_refused_with_its_reason() {
		let refused = |e: ThemeEdit| apply_edit(FIXTURE, "t", &e).unwrap_err().to_string();
		assert!(
			refused(ThemeEdit {
				renderers: Some(vec![]),
				..edit()
			})
			.contains("at least one")
		);
		assert!(
			refused(ThemeEdit {
				renderers: Some(vec!["gopher".into()]),
				..edit()
			})
			.contains("not a renderer")
		);
		assert!(
			refused(ThemeEdit {
				name: Some(" ".into()),
				..edit()
			})
			.contains("empty")
		);
		assert!(
			refused(ThemeEdit {
				toml: Some("[theme]\nid = \"other\"\nname = \"x\"\nrenderers = []\n".into()),
				..edit()
			})
			.contains("the theme's folder is `t`")
		);
		assert!(
			refused(ThemeEdit {
				toml: Some("nonsense = [".into()),
				..edit()
			})
			.contains("theme.toml")
		);
		assert!(
			refused(ThemeEdit {
				toml: Some(FIXTURE.into()),
				name: Some("x".into()),
				..edit()
			})
			.contains("replaces the whole file")
		);
	}

	/// A bitmap of `w` by `h` pixels, 24 bits, every pixel `rgb`.
	pub(crate) fn bmp24(w: u32, h: u32, rgb: (u8, u8, u8)) -> Vec<u8> {
		let stride = (w * 24).div_ceil(32) * 4;
		let mut f = Vec::new();
		f.extend_from_slice(b"BM");
		f.extend_from_slice(&(54 + stride * h).to_le_bytes());
		f.extend_from_slice(&[0; 4]);
		f.extend_from_slice(&54u32.to_le_bytes());
		for v in [40u32, w, h] {
			f.extend_from_slice(&v.to_le_bytes());
		}
		f.extend_from_slice(&1u16.to_le_bytes());
		f.extend_from_slice(&24u16.to_le_bytes());
		f.extend_from_slice(&[0; 24]);
		for _ in 0..h {
			for _ in 0..w {
				f.extend_from_slice(&[rgb.2, rgb.1, rgb.0]);
			}
			f.resize(f.len() + (stride - w * 3) as usize, 0);
		}
		f
	}

	fn theme_with_side(file: &str) -> (tempfile::TempDir, Studio, PathBuf) {
		let (tmp, studio, root) = open_example("lt-fizz");
		let manifest = root.join("themes/fizz-win95/theme.toml");
		let text = fs::read_to_string(&manifest).unwrap();
		fs::write(
			&manifest,
			format!("{text}\n[win32]\nside_image = \"{file}\"\n"),
		)
		.unwrap();
		studio.open(&root).unwrap();
		(tmp, studio, root)
	}

	#[test]
	fn the_side_picture_is_checked_with_the_engines_rule_and_measured() {
		let (_tmp, studio, root) = theme_with_side("side.bmp");
		let missing = studio.get_theme("fizz-win95").unwrap();
		assert_eq!(missing.problems[0].code, "bad-side-image");
		assert!(missing.side.as_ref().unwrap().path.is_none());

		let dir = root.join("themes/fizz-win95");
		fs::write(dir.join("side.bmp"), bmp24(164, 328, (10, 20, 60))).unwrap();
		let ok = studio.get_theme("fizz-win95").unwrap();
		assert!(ok.problems.is_empty(), "{:?}", ok.problems);
		let side = ok.side.unwrap();
		assert_eq!(
			(side.width, side.height, side.bits),
			(Some(164), Some(328), Some(24))
		);
		assert_eq!(
			(side.window_width, side.window_height),
			(Some(500), Some(380))
		);
		assert!(!side.light_foot && side.foot_luma.unwrap() < 0.2);

		fs::write(dir.join("side.bmp"), bmp24(164, 328, (240, 240, 230))).unwrap();
		let light = studio.get_theme("fizz-win95").unwrap();
		assert_eq!(light.problems.len(), 1);
		assert_eq!(light.problems[0].code, "light-foot");
		assert_eq!(light.problems[0].severity, Severity::Warning);
		assert!(light.side.unwrap().light_foot);

		// Too big, cut short and not a bitmap are all `bad-side-image`, with what the picture said.
		fs::write(dir.join("side.bmp"), bmp24(400, 700, (0, 0, 0))).unwrap();
		let big = studio.get_theme("fizz-win95").unwrap();
		assert_eq!(big.problems[0].code, "bad-side-image");
		let side = big.side.unwrap();
		assert_eq!((side.width, side.height), (Some(400), Some(700)));
		assert_eq!(side.window_width, None);
		let mut cut = bmp24(164, 328, (0, 0, 0));
		cut.truncate(1000);
		fs::write(dir.join("side.bmp"), cut).unwrap();
		assert_eq!(
			studio.get_theme("fizz-win95").unwrap().problems[0].code,
			"bad-side-image"
		);
		fs::write(dir.join("side.bmp"), b"GIF89a").unwrap();
		assert_eq!(
			studio.get_theme("fizz-win95").unwrap().problems[0].code,
			"bad-side-image"
		);
		// The listing counts them, too.
		let listed = studio.list_themes().unwrap();
		assert_eq!(
			listed
				.iter()
				.find(|t| t.id == "fizz-win95")
				.unwrap()
				.problems,
			1
		);
	}

	#[test]
	fn an_asset_import_is_one_undo_and_the_side_picture_is_validated() {
		let (tmp, studio, root) = theme_with_side("side.bmp");
		let source = tmp.path().join("pic.bmp");
		fs::write(&source, bmp24(164, 328, (0, 0, 40))).unwrap();
		let dir = root.join("themes/fizz-win95");

		let done = studio
			.import_asset(
				"fizz-win95",
				&source,
				Some("side.bmp"),
				"Import side.bmp",
				Source::Ui,
			)
			.unwrap();
		assert!(done.undoable && !done.replaced);
		assert!(dir.join("side.bmp").is_file());
		let view = studio.get_theme("fizz-win95").unwrap();
		let asset = view.assets.iter().find(|a| a.name == "side.bmp").unwrap();
		assert_eq!(asset.used_by, ["win32.side_image"]);
		assert_eq!(
			(asset.width, asset.height, asset.kind),
			(Some(164), Some(328), AssetKind::Image)
		);
		assert!(view.problems.is_empty());
		studio.undo(Source::Ui).unwrap();
		assert!(!dir.join("side.bmp").exists());
		studio.redo(Source::Ui).unwrap();
		assert!(dir.join("side.bmp").is_file());

		// A replacement that is not a usable bitmap is refused and the file stays.
		let broken = tmp.path().join("broken.bmp");
		fs::write(&broken, bmp24(400, 700, (0, 0, 0))).unwrap();
		let err = studio
			.import_asset(
				"fizz-win95",
				&broken,
				Some("side.bmp"),
				"Replace",
				Source::Ui,
			)
			.unwrap_err();
		assert!(err.to_string().contains("bad-side-image"), "{err}");
		assert_eq!(
			fs::read(dir.join("side.bmp")).unwrap(),
			bmp24(164, 328, (0, 0, 40))
		);
		// Any other name is imported as it is, beside the theme's other assets by default.
		let other = studio
			.import_asset("fizz-win95", &broken, None, "Import", Source::Mcp)
			.unwrap();
		assert_eq!(other.name, "assets/broken.bmp");

		// Names that leave the folder, the manifest and layouts are not assets.
		for bad in [
			"../x.bin",
			"theme.toml",
			"layouts/a.layout.json",
			"/etc/passwd",
			"a\\b",
		] {
			let err = studio
				.import_asset("fizz-win95", &source, Some(bad), "x", Source::Ui)
				.unwrap_err();
			assert_eq!(err.kind(), crate::ErrorKind::InvalidInput, "{bad}");
		}
		assert_eq!(
			studio
				.import_asset("nowhere", &source, None, "x", Source::Ui)
				.unwrap_err()
				.kind(),
			crate::ErrorKind::NotFound
		);

		// Removing is one undo, and a missing asset is not found.
		let gone = studio
			.remove_asset("fizz-win95", "side.bmp", "Remove side.bmp", Source::Ui)
			.unwrap();
		assert!(gone.undoable);
		assert!(!dir.join("side.bmp").exists());
		studio.undo(Source::Ui).unwrap();
		assert!(dir.join("side.bmp").is_file());
		assert_eq!(
			studio
				.remove_asset("fizz-win95", "nope.bin", "x", Source::Ui)
				.unwrap_err()
				.kind(),
			crate::ErrorKind::NotFound
		);
	}

	#[test]
	fn a_big_asset_is_written_without_an_undo_entry() {
		let (tmp, studio, root) = open_example("lt-fizz");
		let big = tmp.path().join("big.mod");
		fs::write(&big, vec![7u8; UNDO_LIMIT + 1]).unwrap();
		let before = studio.history().entries.len();
		let done = studio
			.import_asset(
				"fizz-win95",
				&big,
				Some("assets/big.mod"),
				"Import",
				Source::Ui,
			)
			.unwrap();
		assert!(!done.undoable);
		assert!(root.join("themes/fizz-win95/assets/big.mod").is_file());
		assert_eq!(studio.history().entries.len(), before);
		let gone = studio
			.remove_asset("fizz-win95", "assets/big.mod", "Remove", Source::Ui)
			.unwrap();
		assert!(!gone.undoable);
		assert!(!root.join("themes/fizz-win95/assets/big.mod").exists());
	}

	#[test]
	fn a_theme_edit_is_one_undo_and_leaves_the_assets_alone() {
		let (tmp, studio, root) = open_example("lt-fizz");
		let manifest = root.join("themes/fizz-win95/theme.toml");
		let original = fs::read_to_string(&manifest).unwrap();
		let view = studio.get_theme("fizz-win95").unwrap();
		assert_eq!(view.toml, original);
		assert!(
			view.assets
				.iter()
				.any(|a| a.name == "assets/theme.mod"
					&& a.used_by.contains(&"audio.music".to_owned()))
		);
		assert_eq!(view.pages[0].id, "intro");

		let source = tmp.path().join("x.bin");
		fs::write(&source, b"data").unwrap();
		studio
			.update_theme(
				"fizz-win95",
				&ThemeEdit {
					name: Some("Fizz 95".into()),
					..edit()
				},
				"Rename theme",
				Source::Ui,
			)
			.unwrap();
		let text = fs::read_to_string(&manifest).unwrap();
		assert!(text.contains("name      = \"Fizz 95\""), "{text}");
		assert!(text.contains("# The Fizz Win95 theme"));
		// An asset imported after the edit survives undoing the edit and is taken back by its own undo.
		studio
			.import_asset("fizz-win95", &source, None, "Import x.bin", Source::Ui)
			.unwrap();
		studio.undo(Source::Ui).unwrap();
		studio.undo(Source::Ui).unwrap();
		assert_eq!(fs::read_to_string(&manifest).unwrap(), original);
		assert_eq!(
			studio.get_theme("fizz-win95").unwrap().summary.name,
			"Fizz Windows 95"
		);
		assert_eq!(
			studio
				.update_theme(
					"fizz-win95",
					&ThemeEdit {
						toml: Some("[theme".into()),
						..edit()
					},
					"x",
					Source::Mcp
				)
				.unwrap_err()
				.kind(),
			crate::ErrorKind::InvalidInput
		);
		assert_eq!(fs::read_to_string(&manifest).unwrap(), original);
	}

	#[test]
	fn the_list_says_which_targets_use_each_theme() {
		let (_tmp, studio, _root) = open_example("lt-fizz");
		let themes = studio.list_themes().unwrap();
		let win95 = themes.iter().find(|t| t.id == "fizz-win95").unwrap();
		assert!(win95.is_default);
		assert!(
			win95.targets.iter().any(|t| t.contains("win32-classic")),
			"{:?}",
			win95.targets
		);
		assert!(win95.has_stage);
		assert!(win95.layouts.iter().any(|l| l == "fizz-win95/stage"));
	}
}
