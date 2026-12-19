// The open project: its files read into li-model types and written back on every change.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use li_model::{ComponentsFile, Flow, InstallerFile, Layout, ThemeFile};
use serde::{Deserialize, Serialize};

use crate::error::StudioError;

/// Names one editable document.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
#[serde(tag = "type", content = "id", rename_all = "lowercase")]
pub enum DocKey {
	Flow(String),
	Layout(String),
	/// A path relative to `installer/`, such as `scripts/sound-setup.lua`.
	Script(String),
	/// The Tauri import and its settings: `installer.toml`, `components.toml` and `tauri.json`
	/// change together, so they are one document in the undo history.
	Tauri,
	/// The project's `[[media]]` entries: the document is `installer.toml`, which a Tauri change
	/// also writes, so the history keeps each one's whole text.
	Media,
	/// `components.toml` as text, so an edit keeps its comments and order.
	Components,
	/// `installer.toml` as text, for the targets and everything else that is not a medium or a
	/// Tauri setting, so an edit keeps its comments and order.
	Installer,
	/// A theme's whole folder, `themes/<id>/`: `theme.toml`, its layouts and its assets. Added or
	/// removed as one document, so a new theme is one undo.
	Theme(String),
	/// A theme's `theme.toml` alone, so an edit to it never restores or drops the theme's other files.
	ThemeToml(String),
	/// One file of a theme other than `theme.toml` and its layouts: a path relative to `installer/`,
	/// such as `themes/fizz-win95/side.bmp`. Its document is the file's bytes.
	Asset(String),
	/// An `.ico` beside `installer.toml` that a `[product]` icon field names: its file name, such
	/// as `app.ico`. Its document is the file's bytes (a [`Doc::Asset`]).
	Icon(String),
}

/// The text of the files a Tauri import or settings change writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TauriFiles {
	pub installer_toml: String,
	pub components_toml: String,
	/// `None` when the project has not been imported.
	pub snapshot_json: Option<String>,
}

/// The contents of one editable document.
#[derive(Debug, Clone, PartialEq)]
pub enum Doc {
	Flow(Flow),
	Layout(Layout),
	Script(String),
	Tauri(TauriFiles),
	/// The text of `installer.toml`.
	Media(String),
	/// The text of `components.toml`.
	Components(String),
	/// The text of `installer.toml`.
	Installer(String),
	Theme(ThemeFiles),
	/// The text of a theme's `theme.toml`.
	ThemeToml(String),
	/// The bytes of one theme asset.
	Asset(Vec<u8>),
}

/// Every file of a theme's folder, by path below `themes/<id>/`, with `/` separators.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ThemeFiles {
	pub files: BTreeMap<String, Vec<u8>>,
}

impl Doc {
	/// About how much memory the document holds, for the history's byte limit.
	pub fn weight(&self) -> usize {
		match self {
			Doc::Flow(f) => serde_json::to_vec(f).map_or(0, |v| v.len()),
			Doc::Layout(l) => serde_json::to_vec(l).map_or(0, |v| v.len()),
			Doc::Script(s)
			| Doc::Media(s)
			| Doc::Components(s)
			| Doc::Installer(s)
			| Doc::ThemeToml(s) => s.len(),
			Doc::Asset(bytes) => bytes.len(),
			Doc::Tauri(t) => {
				t.installer_toml.len()
					+ t.components_toml.len()
					+ t.snapshot_json.as_ref().map_or(0, String::len)
			}
			Doc::Theme(t) => t.files.iter().map(|(k, v)| k.len() + v.len()).sum(),
		}
	}
}

/// An `installer/` directory loaded into memory.
#[derive(Debug, Clone)]
pub struct Project {
	/// The `installer/` directory.
	pub root: PathBuf,
	pub installer: InstallerFile,
	pub components: ComponentsFile,
	pub flows: BTreeMap<String, Flow>,
	pub layouts: BTreeMap<String, Layout>,
	pub themes: BTreeMap<String, ThemeFile>,
	pub scripts: BTreeMap<String, String>,
}

/// Serializes as JSON indented with tabs, as the project's `.editorconfig` asks.
pub fn to_tab_json<T: Serialize>(value: &T) -> Result<String, serde_json::Error> {
	let mut buf = Vec::new();
	let fmt = serde_json::ser::PrettyFormatter::with_indent(b"\t");
	let mut ser = serde_json::Serializer::with_formatter(&mut buf, fmt);
	value.serialize(&mut ser)?;
	buf.push(b'\n');
	Ok(String::from_utf8(buf).expect("serde_json writes UTF-8"))
}

fn safe_segment(id: &str) -> bool {
	!id.is_empty()
		&& id != "."
		&& !id.contains("..")
		&& id
			.chars()
			.all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// A document id: one safe name, or for a layout `theme/name`.
fn safe_id(id: &str) -> bool {
	let mut parts = id.split('/');
	let (a, b) = (parts.next(), parts.next());
	parts.next().is_none() && a.is_some_and(safe_segment) && b.is_none_or(safe_segment)
}

fn safe_script(path: &str) -> bool {
	path.starts_with("scripts/")
		&& path.ends_with(".lua")
		&& !path.contains("..")
		&& !path.contains('\\')
		&& !path.starts_with('/')
}

impl DocKey {
	pub fn validate(&self) -> Result<(), StudioError> {
		let ok = match self {
			DocKey::Flow(id) => safe_id(id) && !id.contains('/'),
			DocKey::Layout(id) => safe_id(id),
			DocKey::Script(path) => safe_script(path),
			DocKey::Theme(id) | DocKey::ThemeToml(id) => safe_segment(id),
			DocKey::Asset(path) => asset_theme(path).is_some(),
			DocKey::Icon(name) => is_icon_name(name),
			DocKey::Tauri | DocKey::Media | DocKey::Components | DocKey::Installer => true,
		};
		if ok {
			Ok(())
		} else {
			Err(StudioError::invalid("document name", format!("{self:?}")))
		}
	}

	pub(crate) fn relative_path(&self) -> String {
		match self {
			DocKey::Flow(id) => format!("flows/{id}.flow.json"),
			DocKey::Layout(id) => match id.split_once('/') {
				Some((theme, name)) => format!("themes/{theme}/layouts/{name}.layout.json"),
				None => format!("layouts/{id}.layout.json"),
			},
			DocKey::Script(path) => path.clone(),
			DocKey::Theme(id) => format!("themes/{id}"),
			DocKey::ThemeToml(id) => format!("themes/{id}/theme.toml"),
			DocKey::Asset(path) => path.clone(),
			DocKey::Icon(name) => name.clone(),
			DocKey::Tauri | DocKey::Media | DocKey::Installer => "installer.toml".to_owned(),
			DocKey::Components => "components.toml".to_owned(),
		}
	}
}

/// The name of a product icon: one safe file name ending in `.ico`, in `installer/` itself.
pub fn is_icon_name(name: &str) -> bool {
	name.len() > 4
		&& name.to_ascii_lowercase().ends_with(".ico")
		&& safe_segment(name)
		&& !name.starts_with('.')
}

/// The theme an asset path belongs to: `themes/<id>/<name>` with a safe `id` and a safe `name` that
/// is neither the manifest nor one of the theme's layouts.
pub fn asset_theme(path: &str) -> Option<(&str, &str)> {
	let rest = path.strip_prefix("themes/")?;
	let (id, name) = rest.split_once('/')?;
	(safe_segment(id) && is_asset_name(name)).then_some((id, name))
}

/// A path below a theme's folder that is an asset: safe, not `theme.toml`, not under `layouts/`.
pub fn is_asset_name(name: &str) -> bool {
	safe_theme_path(name) && name != "theme.toml" && !name.starts_with("layouts/")
}

/// A path below a theme's folder: relative, no `..`, no backslash or colon.
fn safe_theme_path(path: &str) -> bool {
	!path.is_empty()
		&& !path.starts_with('/')
		&& !path.contains(['\\', ':', '\0'])
		&& path
			.split('/')
			.all(|part| !part.is_empty() && part != "." && part != "..")
}

/// Reads every file below `dir` into `out`, keyed by its path below the starting folder.
fn read_tree(dir: &Path, prefix: &str, out: &mut BTreeMap<String, Vec<u8>>) {
	let Ok(rd) = fs::read_dir(dir) else { return };
	for entry in rd.filter_map(Result::ok) {
		let name = entry.file_name().to_string_lossy().into_owned();
		let rel = format!("{prefix}{name}");
		let path = entry.path();
		match entry.file_type() {
			Ok(t) if t.is_dir() => read_tree(&path, &format!("{rel}/"), out),
			Ok(t) if t.is_file() => {
				if let Ok(bytes) = fs::read(&path) {
					out.insert(rel, bytes);
				}
			}
			_ => {}
		}
	}
}

fn read(path: &Path) -> Result<String, StudioError> {
	fs::read_to_string(path).map_err(|e| StudioError::io(path, e))
}

fn dir_files(dir: &Path, suffix: &str) -> Vec<PathBuf> {
	let Ok(rd) = fs::read_dir(dir) else {
		return Vec::new();
	};
	let mut out: Vec<PathBuf> = rd
		.filter_map(Result::ok)
		.map(|e| e.path())
		.filter(|p| {
			p.file_name()
				.and_then(|n| n.to_str())
				.is_some_and(|n| n.ends_with(suffix))
		})
		.collect();
	out.sort();
	out
}

impl Project {
	/// Opens a project from its `installer/` directory, or from the directory that holds it.
	pub fn open(path: &Path) -> Result<Project, StudioError> {
		let root = if path.join("installer.toml").is_file() {
			path.to_path_buf()
		} else if path.join("installer/installer.toml").is_file() {
			path.join("installer")
		} else {
			return Err(StudioError::NotFound(format!(
				"installer.toml under {}",
				path.display()
			)));
		};
		let installer = toml::from_str(&read(&root.join("installer.toml"))?)
			.map_err(|e| StudioError::invalid("installer.toml", e))?;
		let components_path = root.join("components.toml");
		let components = if components_path.is_file() {
			toml::from_str(&read(&components_path)?)
				.map_err(|e| StudioError::invalid("components.toml", e))?
		} else {
			ComponentsFile::default()
		};
		let mut flows = BTreeMap::new();
		for p in dir_files(&root.join("flows"), ".flow.json") {
			let flow: Flow = serde_json::from_str(&read(&p)?)
				.map_err(|e| StudioError::invalid(p.display().to_string(), e))?;
			flows.insert(flow.id.clone(), flow);
		}
		let mut layouts = BTreeMap::new();
		for p in dir_files(&root.join("layouts"), ".layout.json") {
			let layout: Layout = serde_json::from_str(&read(&p)?)
				.map_err(|e| StudioError::invalid(p.display().to_string(), e))?;
			layouts.insert(layout.id.clone(), layout);
		}
		let mut themes = BTreeMap::new();
		if let Ok(rd) = fs::read_dir(root.join("themes")) {
			for entry in rd.filter_map(Result::ok) {
				let file = entry.path().join("theme.toml");
				if file.is_file() {
					let theme: ThemeFile = toml::from_str(&read(&file)?)
						.map_err(|e| StudioError::invalid(file.display().to_string(), e))?;
					let theme_id = theme.theme.id.clone();
					themes.insert(theme_id.clone(), theme);
					for p in dir_files(&entry.path().join("layouts"), ".layout.json") {
						let mut layout: Layout = serde_json::from_str(&read(&p)?)
							.map_err(|e| StudioError::invalid(p.display().to_string(), e))?;
						layout.id = format!("{theme_id}/{}", layout.id);
						layouts.insert(layout.id.clone(), layout);
					}
				}
			}
		}
		let mut scripts = BTreeMap::new();
		for p in dir_files(&root.join("scripts"), ".lua") {
			let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
			scripts.insert(format!("scripts/{name}"), read(&p)?);
		}
		Ok(Project {
			root,
			installer,
			components,
			flows,
			layouts,
			themes,
			scripts,
		})
	}

	/// The layout a flow step names: the shared one, else the first theme's.
	pub fn find_layout(&self, id: &str) -> Option<&Layout> {
		self.layouts.get(id).or_else(|| {
			self.layouts
				.iter()
				.find(|(k, _)| k.split_once('/').is_some_and(|(_, n)| n == id))
				.map(|(_, l)| l)
		})
	}

	pub fn get(&self, key: &DocKey) -> Option<Doc> {
		match key {
			DocKey::Flow(id) => self.flows.get(id).cloned().map(Doc::Flow),
			DocKey::Layout(id) => self.layouts.get(id).cloned().map(Doc::Layout),
			DocKey::Script(path) => self.scripts.get(path).cloned().map(Doc::Script),
			DocKey::Theme(id) => {
				if !self.themes.contains_key(id) {
					return None;
				}
				let mut files = BTreeMap::new();
				read_tree(&self.root.join("themes").join(id), "", &mut files);
				Some(Doc::Theme(ThemeFiles { files }))
			}
			DocKey::ThemeToml(id) => {
				if !self.themes.contains_key(id) {
					return None;
				}
				fs::read_to_string(self.root.join("themes").join(id).join("theme.toml"))
					.ok()
					.map(Doc::ThemeToml)
			}
			DocKey::Asset(path) => fs::read(self.root.join(path)).ok().map(Doc::Asset),
			DocKey::Icon(name) => fs::read(self.root.join(name)).ok().map(Doc::Asset),
			DocKey::Media => fs::read_to_string(self.root.join("installer.toml"))
				.ok()
				.map(Doc::Media),
			DocKey::Installer => fs::read_to_string(self.root.join("installer.toml"))
				.ok()
				.map(Doc::Installer),
			// A project with no `components.toml` has the empty document.
			DocKey::Components => Some(Doc::Components(
				fs::read_to_string(self.root.join("components.toml")).unwrap_or_default(),
			)),
			DocKey::Tauri => Some(Doc::Tauri(TauriFiles {
				installer_toml: fs::read_to_string(self.root.join("installer.toml")).ok()?,
				components_toml: fs::read_to_string(self.root.join("components.toml"))
					.unwrap_or_default(),
				snapshot_json: fs::read_to_string(self.root.join(li_model::TauriSnapshot::PATH))
					.ok(),
			})),
		}
	}

	/// Replaces, creates or (with `None`) removes a document, in memory and on disk.
	pub fn put(&mut self, key: &DocKey, doc: Option<Doc>) -> Result<(), StudioError> {
		key.validate()?;
		if *key == DocKey::Tauri {
			return self.put_tauri(doc);
		}
		if *key == DocKey::Media || *key == DocKey::Installer {
			return self.put_installer(doc);
		}
		if *key == DocKey::Components {
			return self.put_components(doc);
		}
		if let DocKey::Theme(id) = key {
			return self.put_theme(id, doc);
		}
		if let DocKey::ThemeToml(id) = key {
			return self.put_theme_toml(id, doc);
		}
		if let DocKey::Asset(asset) = key {
			return self.put_asset(asset, doc);
		}
		if let DocKey::Icon(name) = key {
			return self.put_icon(name, doc);
		}
		let path = self.root.join(key.relative_path());
		match doc {
			Some(doc) => {
				let text = match (&doc, key) {
					(Doc::Flow(f), DocKey::Flow(id)) if &f.id == id => to_tab_json(f),
					(Doc::Layout(l), DocKey::Layout(id)) if &l.id == id => {
						// A theme's layout is stored under its own short id.
						let mut file = l.clone();
						if let Some((_, name)) = id.split_once('/') {
							file.id = name.to_owned();
						}
						to_tab_json(&file)
					}
					(Doc::Script(s), DocKey::Script(_)) => Ok(s.clone()),
					_ => {
						return Err(StudioError::invalid(
							"document",
							"the document does not match its name",
						));
					}
				}
				.map_err(|e| StudioError::invalid("document", e))?;
				if let Some(parent) = path.parent() {
					fs::create_dir_all(parent).map_err(|e| StudioError::io(parent, e))?;
				}
				fs::write(&path, text).map_err(|e| StudioError::io(&path, e))?;
				match doc {
					Doc::Flow(f) => self.flows.insert(f.id.clone(), f).map(drop),
					Doc::Layout(l) => self.layouts.insert(l.id.clone(), l).map(drop),
					Doc::Script(s) => {
						let DocKey::Script(p) = key else {
							unreachable!()
						};
						self.scripts.insert(p.clone(), s).map(drop)
					}
					Doc::Tauri(_)
					| Doc::Media(_)
					| Doc::Components(_)
					| Doc::Installer(_)
					| Doc::Theme(_)
					| Doc::ThemeToml(_)
					| Doc::Asset(_) => None,
				};
			}
			None => {
				if path.exists() {
					fs::remove_file(&path).map_err(|e| StudioError::io(&path, e))?;
				}
				match key {
					DocKey::Flow(id) => self.flows.remove(id).map(drop),
					DocKey::Layout(id) => self.layouts.remove(id).map(drop),
					DocKey::Script(p) => self.scripts.remove(p).map(drop),
					DocKey::Tauri
					| DocKey::Media
					| DocKey::Components
					| DocKey::Installer
					| DocKey::Theme(_)
					| DocKey::ThemeToml(_)
					| DocKey::Asset(_)
					| DocKey::Icon(_) => None,
				};
			}
		}
		Ok(())
	}

	fn put_theme(&mut self, id: &str, doc: Option<Doc>) -> Result<(), StudioError> {
		let dir = self.root.join("themes").join(id);
		let prefix = format!("{id}/");
		let Some(doc) = doc else {
			if dir.exists() {
				fs::remove_dir_all(&dir).map_err(|e| StudioError::io(&dir, e))?;
			}
			self.themes.remove(id);
			self.layouts.retain(|k, _| !k.starts_with(&prefix));
			return Ok(());
		};
		let Doc::Theme(files) = doc else {
			return Err(StudioError::invalid(
				"document",
				"the document does not match its name",
			));
		};
		// Check everything first, so a refused theme leaves the folder as it was.
		for path in files.files.keys() {
			if !safe_theme_path(path) {
				return Err(StudioError::invalid(
					"theme",
					format!("`{path}` would leave the theme's folder"),
				));
			}
		}
		let manifest = files
			.files
			.get("theme.toml")
			.ok_or_else(|| StudioError::invalid("theme", "the theme has no theme.toml"))?;
		let text = std::str::from_utf8(manifest)
			.map_err(|_| StudioError::invalid("theme.toml", "it is not UTF-8"))?;
		let theme: ThemeFile =
			toml::from_str(text).map_err(|e| StudioError::invalid("theme.toml", e))?;
		if theme.theme.id != id {
			return Err(StudioError::invalid(
				"theme.toml",
				format!("its id is `{}`, not `{id}`", theme.theme.id),
			));
		}
		let mut layouts = Vec::new();
		for (path, bytes) in &files.files {
			if path
				.strip_prefix("layouts/")
				.is_some_and(|n| n.ends_with(".layout.json") && !n.contains('/'))
			{
				let mut layout: Layout = serde_json::from_slice(bytes)
					.map_err(|e| StudioError::invalid(format!("themes/{id}/{path}"), e))?;
				layout.id = format!("{id}/{}", layout.id);
				layouts.push(layout);
			}
		}
		if dir.exists() {
			fs::remove_dir_all(&dir).map_err(|e| StudioError::io(&dir, e))?;
		}
		for (path, bytes) in &files.files {
			let target = dir.join(path);
			if let Some(parent) = target.parent() {
				fs::create_dir_all(parent).map_err(|e| StudioError::io(parent, e))?;
			}
			fs::write(&target, bytes).map_err(|e| StudioError::io(&target, e))?;
		}
		self.themes.insert(id.to_owned(), theme);
		self.layouts.retain(|k, _| !k.starts_with(&prefix));
		for layout in layouts {
			self.layouts.insert(layout.id.clone(), layout);
		}
		Ok(())
	}

	fn put_theme_toml(&mut self, id: &str, doc: Option<Doc>) -> Result<(), StudioError> {
		let Some(Doc::ThemeToml(text)) = doc else {
			return Err(StudioError::invalid(
				"document",
				"theme.toml cannot be removed on its own",
			));
		};
		if !self.themes.contains_key(id) {
			return Err(StudioError::NotFound(format!("theme `{id}`")));
		}
		// Parse first, so a refused change leaves the file as it was.
		let theme: ThemeFile =
			toml::from_str(&text).map_err(|e| StudioError::invalid("theme.toml", e))?;
		if theme.theme.id != id {
			return Err(StudioError::invalid(
				"theme.toml",
				format!("its id is `{}`, not `{id}`", theme.theme.id),
			));
		}
		let path = self.root.join("themes").join(id).join("theme.toml");
		fs::write(&path, &text).map_err(|e| StudioError::io(&path, e))?;
		self.themes.insert(id.to_owned(), theme);
		Ok(())
	}

	fn put_icon(&mut self, name: &str, doc: Option<Doc>) -> Result<(), StudioError> {
		if !is_icon_name(name) {
			return Err(StudioError::invalid("icon", name));
		}
		let path = self.root.join(name);
		match doc {
			Some(Doc::Asset(bytes)) => {
				fs::write(&path, bytes).map_err(|e| StudioError::io(&path, e))
			}
			Some(_) => Err(StudioError::invalid(
				"document",
				"the document does not match its name",
			)),
			None => {
				if path.is_file() {
					fs::remove_file(&path).map_err(|e| StudioError::io(&path, e))?;
				}
				Ok(())
			}
		}
	}

	fn put_asset(&mut self, asset: &str, doc: Option<Doc>) -> Result<(), StudioError> {
		let (id, _) = asset_theme(asset).ok_or_else(|| StudioError::invalid("asset", asset))?;
		if !self.themes.contains_key(id) {
			return Err(StudioError::NotFound(format!("theme `{id}`")));
		}
		let path = self.root.join(asset);
		match doc {
			Some(Doc::Asset(bytes)) => {
				if let Some(parent) = path.parent() {
					fs::create_dir_all(parent).map_err(|e| StudioError::io(parent, e))?;
				}
				fs::write(&path, bytes).map_err(|e| StudioError::io(&path, e))
			}
			Some(_) => Err(StudioError::invalid(
				"document",
				"the document does not match its name",
			)),
			None => {
				if path.is_file() {
					fs::remove_file(&path).map_err(|e| StudioError::io(&path, e))?;
				}
				Ok(())
			}
		}
	}

	/// Writes `installer.toml`, for the media document and the installer document alike.
	fn put_installer(&mut self, doc: Option<Doc>) -> Result<(), StudioError> {
		let (Some(Doc::Media(text)) | Some(Doc::Installer(text))) = doc else {
			return Err(StudioError::invalid(
				"document",
				"installer.toml cannot be removed",
			));
		};
		// Parse first, so a refused change leaves the file as it was.
		let installer: InstallerFile =
			toml::from_str(&text).map_err(|e| StudioError::invalid("installer.toml", e))?;
		let path = self.root.join("installer.toml");
		fs::write(&path, &text).map_err(|e| StudioError::io(&path, e))?;
		self.installer = installer;
		Ok(())
	}

	fn put_components(&mut self, doc: Option<Doc>) -> Result<(), StudioError> {
		let Some(Doc::Components(text)) = doc else {
			return Err(StudioError::invalid(
				"document",
				"components.toml cannot be removed",
			));
		};
		// Parse first, so a refused change leaves the file as it was.
		let components: ComponentsFile = if text.trim().is_empty() {
			ComponentsFile::default()
		} else {
			toml::from_str(&text).map_err(|e| StudioError::invalid("components.toml", e))?
		};
		let path = self.root.join("components.toml");
		fs::write(&path, &text).map_err(|e| StudioError::io(&path, e))?;
		self.components = components;
		Ok(())
	}

	fn put_tauri(&mut self, doc: Option<Doc>) -> Result<(), StudioError> {
		let Some(Doc::Tauri(files)) = doc else {
			return Err(StudioError::invalid(
				"document",
				"the Tauri import cannot be removed",
			));
		};
		// Parse first, so a refused change leaves every file as it was.
		let installer: InstallerFile = toml::from_str(&files.installer_toml)
			.map_err(|e| StudioError::invalid("installer.toml", e))?;
		let components: ComponentsFile = if files.components_toml.trim().is_empty() {
			ComponentsFile::default()
		} else {
			toml::from_str(&files.components_toml)
				.map_err(|e| StudioError::invalid("components.toml", e))?
		};
		let write = |name: &str, text: &str| {
			let path = self.root.join(name);
			fs::write(&path, text).map_err(|e| StudioError::io(&path, e))
		};
		write("installer.toml", &files.installer_toml)?;
		if !files.components_toml.is_empty() || self.root.join("components.toml").exists() {
			write("components.toml", &files.components_toml)?;
		}
		let snapshot = self.root.join(li_model::TauriSnapshot::PATH);
		match &files.snapshot_json {
			Some(text) => write(li_model::TauriSnapshot::PATH, text)?,
			None => {
				if snapshot.exists() {
					fs::remove_file(&snapshot).map_err(|e| StudioError::io(&snapshot, e))?;
				}
			}
		}
		self.installer = installer;
		self.components = components;
		Ok(())
	}

	/// The theme a target uses: its own, else the project default.
	pub fn theme_for(&self, target: &li_model::Target) -> Option<String> {
		target
			.theme
			.clone()
			.or_else(|| self.installer.defaults.theme.clone())
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn rejects_unsafe_names() {
		assert!(DocKey::Flow("install".into()).validate().is_ok());
		assert!(DocKey::Flow("../x".into()).validate().is_err());
		assert!(DocKey::Layout("a/b/c".into()).validate().is_err());
		assert!(DocKey::Layout("a/../b".into()).validate().is_err());
		assert!(DocKey::Layout("theme/welcome".into()).validate().is_ok());
		assert!(DocKey::Flow("a/b".into()).validate().is_err());
		assert!(DocKey::Script("scripts/a.lua".into()).validate().is_ok());
		assert!(
			DocKey::Script("scripts/../a.lua".into())
				.validate()
				.is_err()
		);
		assert!(DocKey::Script("/etc/passwd".into()).validate().is_err());
		assert!(DocKey::Script("scripts/a.sh".into()).validate().is_err());
	}

	#[test]
	fn doc_keys_serialize_as_tagged_objects() {
		let v = serde_json::to_value(DocKey::Flow("install".into())).unwrap();
		assert_eq!(v, serde_json::json!({"type": "flow", "id": "install"}));
	}

	#[test]
	fn tab_json_indents_with_tabs() {
		let s = to_tab_json(&serde_json::json!({"a": [1]})).unwrap();
		assert!(s.contains("\n\t\"a\""));
	}
}
