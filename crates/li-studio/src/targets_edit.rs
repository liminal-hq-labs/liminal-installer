// Adding, changing, moving, renaming and removing targets, and choosing which components each gets.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A target is a `[[target]]` table of `installer.toml`; the model has no per-target component list,
//! so a target's components are the components whose `targets` list names it, or are empty (D160).
//! Every edit writes the text of the file it changes, keeps its comments, and is one undo entry,
//! which holds both files when a rename or a removal reaches the other one.

use std::collections::BTreeSet;

use li_build::catalogue::{KNOWN_RENDERERS, makes_output, outputs_for, target_catalogue};
use li_build::{OutputSpec, TargetKind};
use li_model::{Component, Target};
use serde::{Deserialize, Serialize};
use toml_edit::{ArrayOfTables, DocumentMut, Item, Table, Value, value};

use crate::backend::Problem;
use crate::components_edit::{
	RenameReport, block_value, move_block_text, set_value, update_component_text, valid_id,
};
use crate::error::StudioError;
use crate::history::Source;
use crate::project::{Doc, DocKey, Project};
use crate::studio::Studio;

/// A target's fields as the UI and the MCP tools read and write them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct TargetData {
	/// The `os-arch` id.
	pub id: String,
	pub renderer: String,
	/// The theme, or none for the project's default.
	#[serde(default)]
	#[ts(optional)]
	pub theme: Option<String>,
	#[serde(default)]
	pub outputs: Vec<String>,
}

impl From<&Target> for TargetData {
	fn from(t: &Target) -> Self {
		TargetData {
			id: t.id.clone(),
			renderer: t.renderer.clone(),
			theme: t.theme.clone(),
			outputs: t.outputs.clone(),
		}
	}
}

/// A change to a target: only the fields it names are written. An empty `theme` takes the key out,
/// so the project's default applies, and so does an empty `outputs`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct TargetPatch {
	#[serde(default)]
	#[ts(optional)]
	pub renderer: Option<String>,
	#[serde(default)]
	#[ts(optional)]
	pub theme: Option<String>,
	#[serde(default)]
	#[ts(optional)]
	pub outputs: Option<Vec<String>>,
}

/// A target with what the editor needs beside its fields.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct TargetView {
	pub target: TargetData,
	/// `os-arch:renderer`, the key every target command takes.
	pub full_id: String,
	/// The ids of the components this target gets, in file order.
	pub components: Vec<String>,
	/// The id is in the catalogue (a verified one or a placeholder).
	pub known: bool,
	/// The checks that point at this target.
	pub problems: Vec<Problem>,
}

pub(crate) fn bad(what: &str, why: impl ToString) -> StudioError {
	StudioError::invalid(what, why)
}

fn model_of(data: &TargetData) -> Target {
	Target {
		id: data.id.clone(),
		renderer: data.renderer.clone(),
		theme: data.theme.clone().filter(|t| !t.is_empty()),
		outputs: data.outputs.clone(),
		win32: None,
		window: None,
		fallback: None,
	}
}

fn validate(
	project: &Project,
	data: &TargetData,
	replacing: Option<&Target>,
) -> Result<(), StudioError> {
	if !valid_id(&data.id) {
		return Err(bad(
			"target id",
			format!(
				"`{}` should be an `os-arch` id such as `linux-x86_64`: lower-case letters, digits, `-` or `_`",
				data.id
			),
		));
	}
	if !KNOWN_RENDERERS.contains(&data.renderer.as_str()) {
		return Err(bad(
			"renderer",
			format!(
				"`{}` is not a renderer; the renderers are {}",
				data.renderer,
				KNOWN_RENDERERS.join(", ")
			),
		));
	}
	let full = format!("{}:{}", data.id, data.renderer);
	if project
		.installer
		.targets
		.iter()
		.filter(|t| replacing.is_none_or(|r| r.full_id() != t.full_id()))
		.any(|t| t.full_id() == full)
	{
		return Err(bad(
			"target",
			format!("the project already has a target `{full}`"),
		));
	}
	if let Some(theme) = data.theme.as_deref().filter(|t| !t.is_empty())
		&& !project.themes.contains_key(theme)
	{
		return Err(bad(
			"theme",
			format!("theme `{theme}` is not in this project"),
		));
	}
	let target = model_of(data);
	let mut seen = BTreeSet::new();
	for out in &data.outputs {
		if !makes_output(&target, out) {
			return Err(bad(
				"output",
				format!(
					"a `{}` target does not build `{out}`; the outputs it builds are {}",
					data.renderer,
					outputs_for(&target)
						.iter()
						.map(|o| o.name.clone())
						.collect::<Vec<_>>()
						.join(", ")
				),
			));
		}
		if !seen.insert(out) {
			return Err(bad("output", format!("`{out}` is listed twice")));
		}
	}
	Ok(())
}

pub(crate) fn parse(text: &str) -> Result<DocumentMut, StudioError> {
	text.parse::<DocumentMut>()
		.map_err(|e| bad("installer.toml", e))
}

pub(crate) fn target_tables(doc: &mut DocumentMut) -> Option<&mut ArrayOfTables> {
	doc.get_mut("target").and_then(Item::as_array_of_tables_mut)
}

pub(crate) fn index_of(
	doc: &mut DocumentMut,
	id: &str,
	renderer: &str,
) -> Result<usize, StudioError> {
	target_tables(doc)
		.and_then(|tables| {
			tables.iter().position(|t| {
				t.get("id").and_then(Item::as_str) == Some(id)
					&& t.get("renderer").and_then(Item::as_str) == Some(renderer)
			})
		})
		.ok_or_else(|| StudioError::NotFound(format!("target `{id}:{renderer}`")))
}

pub(crate) fn strings(items: &[String]) -> Value {
	let mut array: toml_edit::Array = items.iter().map(String::as_str).collect();
	array.fmt();
	Value::Array(array)
}

/// The text with a new `[[target]]` after the others.
pub fn add_target_text(text: &str, t: &Target) -> Result<String, StudioError> {
	let mut doc = parse(text)?;
	let mut table = Table::new();
	table["id"] = value(t.id.as_str());
	table["renderer"] = value(t.renderer.as_str());
	if let Some(theme) = &t.theme {
		table["theme"] = value(theme.as_str());
	}
	if !t.outputs.is_empty() {
		table["outputs"] = Item::Value(strings(&t.outputs));
	}
	if target_tables(&mut doc).is_some_and(|t| !t.is_empty()) {
		table.decor_mut().set_prefix("\n");
	}
	match target_tables(&mut doc) {
		Some(tables) => tables.push(table),
		None => {
			let mut tables = ArrayOfTables::new();
			tables.push(table);
			doc["target"] = Item::ArrayOfTables(tables);
		}
	}
	let out = doc.to_string();
	if !text.is_empty() && !text.ends_with('\n') && out.starts_with(text) {
		return Ok(out.replacen(text, &format!("{text}\n"), 1));
	}
	Ok(out)
}

/// The text with the fields that differ between `before` and `after` written to the target.
pub fn update_target_text(
	text: &str,
	before: &Target,
	after: &Target,
) -> Result<String, StudioError> {
	let mut doc = parse(text)?;
	let at = index_of(&mut doc, &before.id, &before.renderer)?;
	let table = target_tables(&mut doc)
		.and_then(|t| t.get_mut(at))
		.expect("the index was just found");
	if after.renderer != before.renderer {
		set_value(table, "renderer", Value::from(after.renderer.as_str()));
	}
	if after.theme != before.theme {
		match &after.theme {
			Some(theme) => set_value(table, "theme", Value::from(theme.as_str())),
			None => {
				table.remove("theme");
			}
		}
	}
	if after.outputs != before.outputs {
		if after.outputs.is_empty() {
			table.remove("outputs");
		} else {
			set_value(table, "outputs", strings(&after.outputs));
		}
	}
	Ok(doc.to_string())
}

/// The text with the target given a new id.
pub fn rename_target_text(
	text: &str,
	target: &Target,
	new_id: &str,
) -> Result<String, StudioError> {
	let mut doc = parse(text)?;
	let at = index_of(&mut doc, &target.id, &target.renderer)?;
	let table = target_tables(&mut doc)
		.and_then(|t| t.get_mut(at))
		.expect("the index was just found");
	set_value(table, "id", Value::from(new_id));
	Ok(doc.to_string())
}

/// The text without the target.
pub fn remove_target_text(text: &str, target: &Target) -> Result<String, StudioError> {
	let mut doc = parse(text)?;
	let at = index_of(&mut doc, &target.id, &target.renderer)?;
	let empty = {
		let tables = target_tables(&mut doc).expect("the index was just found");
		tables.remove(at);
		tables.is_empty()
	};
	if empty {
		doc.remove("target");
	}
	Ok(doc.to_string())
}

pub(crate) fn installer_text(project: &Project) -> String {
	match project.get(&DocKey::Installer) {
		Some(Doc::Installer(text)) => text,
		_ => String::new(),
	}
}

fn components_text(project: &Project) -> String {
	match project.get(&DocKey::Components) {
		Some(Doc::Components(text)) => text,
		_ => String::new(),
	}
}

pub(crate) fn find<'a>(project: &'a Project, target: &str) -> Result<&'a Target, StudioError> {
	let by_full = project
		.installer
		.targets
		.iter()
		.find(|t| t.full_id() == target);
	if let Some(t) = by_full {
		return Ok(t);
	}
	let mut same = project.installer.targets.iter().filter(|t| t.id == target);
	match (same.next(), same.next()) {
		(Some(t), None) => Ok(t),
		(Some(_), Some(_)) => Err(bad(
			"target",
			format!("`{target}` names more than one target; give it as `os-arch:renderer`"),
		)),
		_ => Err(StudioError::NotFound(format!("target `{target}`"))),
	}
}

fn generated(c: &Component) -> bool {
	c.origin.as_deref() == Some("tauri")
}

/// The targets list `c` would have if `target` were in it (`on`) or out of it, or `None` when the
/// list cannot say that: the model has no empty list that means "no target".
fn list_with(
	project: &Project,
	c: &Component,
	target: &str,
	on: bool,
) -> Result<Option<Vec<String>>, StudioError> {
	let all: Vec<String> = {
		let mut v: Vec<String> = Vec::new();
		for t in &project.installer.targets {
			if !v.contains(&t.id) {
				v.push(t.id.clone());
			}
		}
		v
	};
	let applies = c.applies_to(target);
	if on == applies {
		return Ok(None);
	}
	if generated(c) {
		return Err(bad(
			"component",
			format!(
				"`{}` was made by the Tauri import and the next import replaces its targets; change it on the Tauri screen",
				c.id
			),
		));
	}
	let mut list: Vec<String> = if c.targets.is_empty() {
		all.clone()
	} else {
		c.targets.clone()
	};
	if on {
		list.push(target.to_owned());
	} else {
		list.retain(|t| t != target);
	}
	if list.is_empty() {
		return Err(bad(
			"component targets",
			format!(
				"`{}` would apply to no target, which `components.toml` cannot say (an empty list means every target); remove the component or keep it on another target",
				c.id
			),
		));
	}
	// Every target is the same as the empty list, and tidier.
	let every: BTreeSet<&String> = all.iter().collect();
	if list.iter().collect::<BTreeSet<_>>() == every {
		return Ok(Some(Vec::new()));
	}
	// Keep the project's own order of targets in an explicit list.
	list.sort_by_key(|t| all.iter().position(|a| a == t));
	list.dedup();
	Ok(Some(list))
}

/// The components.toml text with the targets of each named component changed, and the ids changed.
fn rewrite_component_lists(
	project: &Project,
	mut text: String,
	changes: &[(String, Vec<String>)],
) -> Result<String, StudioError> {
	for (id, list) in changes {
		let before = project
			.components
			.components
			.iter()
			.find(|c| &c.id == id)
			.expect("the component is in the project");
		let mut after = before.clone();
		after.targets = list.clone();
		text = update_component_text(&text, before, &after)?;
	}
	Ok(text)
}

impl Studio {
	/// The `os-arch` ids a project may declare, with the renderers that suit each.
	pub fn target_catalogue(&self) -> Vec<TargetKind> {
		target_catalogue()
	}

	/// The outputs a build of `target` writes. `target` is a project target (`os-arch` or
	/// `os-arch:renderer`), or, when the project has none by that name, an `os-arch` id with the
	/// `renderer` to ask about.
	pub fn outputs_for(
		&self,
		target: &str,
		renderer: Option<&str>,
	) -> Result<Vec<OutputSpec>, StudioError> {
		let found = self
			.with_project(|p| Ok(find(p, target).ok().cloned()))
			.ok()
			.flatten();
		let t = match found {
			Some(t) => t,
			None => {
				let renderer = renderer
					.map(str::to_owned)
					.or_else(|| {
						target_catalogue()
							.into_iter()
							.find(|k| k.id == target)
							.and_then(|k| k.renderers.first().cloned())
					})
					.ok_or_else(|| StudioError::NotFound(format!("target `{target}`")))?;
				Target {
					id: target.to_owned(),
					renderer,
					theme: None,
					outputs: Vec::new(),
					win32: None,
					window: None,
					fallback: None,
				}
			}
		};
		Ok(outputs_for(&t))
	}

	/// Every target, in file order, with the components each gets and the checks that point at it.
	pub fn get_targets(&self) -> Result<Vec<TargetView>, StudioError> {
		let problems = self.check_project()?;
		self.with_project(|p| {
			let catalogue: BTreeSet<String> =
				target_catalogue().into_iter().map(|k| k.id).collect();
			Ok(p.installer
				.targets
				.iter()
				.map(|t| TargetView {
					target: TargetData::from(t),
					full_id: t.full_id(),
					components: p
						.components
						.components
						.iter()
						.filter(|c| c.applies_to(&t.id))
						.map(|c| c.id.clone())
						.collect(),
					known: catalogue.contains(&t.id),
					problems: problems
						.iter()
						.filter(|x| {
							x.at.as_ref()
								.is_some_and(|a| a.target.as_deref() == Some(t.id.as_str()))
								|| x.scope == format!("target:{}", t.full_id())
						})
						.cloned()
						.collect(),
				})
				.collect())
		})
	}

	fn target_view(&self, full_id: &str) -> Result<TargetView, StudioError> {
		self.get_targets()?
			.into_iter()
			.find(|t| t.full_id == full_id)
			.ok_or_else(|| StudioError::NotFound(format!("target `{full_id}`")))
	}

	/// Adds a target after the others, as one undoable change. A target with no theme takes the
	/// first theme that lists its renderer.
	pub fn add_target(
		&self,
		mut data: TargetData,
		label: &str,
		source: Source,
	) -> Result<TargetView, StudioError> {
		let text = self.with_project(|p| {
			if data.theme.as_deref().is_none_or(str::is_empty) {
				data.theme = p
					.themes
					.values()
					.find(|t| t.theme.renderers.contains(&data.renderer))
					.map(|t| t.theme.id.clone());
			}
			validate(p, &data, None)?;
			add_target_text(&installer_text(p), &model_of(&data))
		})?;
		self.apply(DocKey::Installer, Some(Doc::Installer(text)), label, source)?;
		self.target_view(&format!("{}:{}", data.id, data.renderer))
	}

	/// Changes the fields a patch names, as one undoable change. The id changes by
	/// [`Studio::rename_target`], which also rewrites what names it.
	pub fn update_target(
		&self,
		target: &str,
		patch: &TargetPatch,
		label: &str,
		source: Source,
	) -> Result<TargetView, StudioError> {
		let (text, full) = self.with_project(|p| {
			let before = find(p, target)?;
			let mut data = TargetData::from(before);
			if let Some(r) = &patch.renderer {
				data.renderer = r.clone();
			}
			if let Some(t) = &patch.theme {
				data.theme = Some(t.clone()).filter(|t| !t.is_empty());
			}
			if let Some(o) = &patch.outputs {
				data.outputs = o.clone();
			}
			validate(p, &data, Some(before))?;
			let after = model_of(&data);
			let full = after.full_id();
			update_target_text(&installer_text(p), before, &after).map(|t| (t, full))
		})?;
		self.apply(DocKey::Installer, Some(Doc::Installer(text)), label, source)?;
		self.target_view(&full)
	}

	/// Moves a target to position `to` (0-based, counted after it is taken out), as one undoable
	/// change. The first target is the one the dry run and the preview start with.
	pub fn move_target(
		&self,
		target: &str,
		to: usize,
		label: &str,
		source: Source,
	) -> Result<Vec<TargetView>, StudioError> {
		let text = self.with_project(|p| {
			let t = find(p, target)?;
			let (id, renderer) = (t.id.clone(), t.renderer.clone());
			move_block_text(
				&installer_text(p),
				"target",
				&|b| {
					block_value(b, "id").as_deref() == Some(id.as_str())
						&& block_value(b, "renderer").as_deref() == Some(renderer.as_str())
				},
				to,
			)
		})?;
		self.apply(DocKey::Installer, Some(Doc::Installer(text)), label, source)?;
		self.get_targets()
	}

	/// Chooses which components `target` gets, by writing their `targets` lists (D160): a component
	/// that applied to every target and is left out gets every other target named, and one named
	/// for every target goes back to an empty list. All of it is one undoable change. A generated
	/// component is not changed, and a component that would apply to no target is refused.
	pub fn set_target_components(
		&self,
		target: &str,
		components: &[String],
		label: &str,
		source: Source,
	) -> Result<TargetView, StudioError> {
		let (text, full) = self.with_project(|p| {
			let t = find(p, target)?;
			for id in components {
				if !p.components.components.iter().any(|c| &c.id == id) {
					return Err(StudioError::NotFound(format!("component `{id}`")));
				}
			}
			let mut changes = Vec::new();
			for c in &p.components.components {
				let on = components.contains(&c.id);
				if let Some(list) = list_with(p, c, &t.id, on)? {
					changes.push((c.id.clone(), list));
				}
			}
			let text = rewrite_component_lists(p, components_text(p), &changes)?;
			Ok((text, t.full_id()))
		})?;
		self.apply(
			DocKey::Components,
			Some(Doc::Components(text)),
			label,
			source,
		)?;
		self.target_view(&full)
	}

	/// Renames a target, and writes the new id into the components' `targets` lists and the media
	/// entries that name it, in one undoable change. A flow condition that names it is listed and
	/// left as written.
	pub fn rename_target(
		&self,
		target: &str,
		new_id: &str,
		label: &str,
		source: Source,
	) -> Result<RenameReport, StudioError> {
		let (installer, components, report) = self.with_project(|p| {
			let t = find(p, target)?;
			let old = t.id.clone();
			let mut data = TargetData::from(t);
			data.id = new_id.to_owned();
			validate(p, &data, Some(t))?;
			let mut installer = rename_target_text(&installer_text(p), t, new_id)?;
			let others_keep_it = p
				.installer
				.targets
				.iter()
				.any(|o| o.id == old && o.full_id() != t.full_id());
			let mut report = RenameReport {
				id: format!("{new_id}:{}", t.renderer),
				..Default::default()
			};
			let mut components = None;
			if others_keep_it {
				report.notes.push(format!(
					"another target is still called `{old}`, so the components' and media's lists keep naming it"
				));
			} else {
				let changes: Vec<(String, Vec<String>)> = p
					.components
					.components
					.iter()
					.filter(|c| c.targets.contains(&old))
					.map(|c| {
						(
							c.id.clone(),
							c.targets
								.iter()
								.map(|x| {
									if *x == old {
										new_id.to_owned()
									} else {
										x.clone()
									}
								})
								.collect(),
						)
					})
					.collect();
				for (id, _) in &changes {
					if p.components
						.components
						.iter()
						.any(|c| &c.id == id && generated(c))
					{
						return Err(bad(
							"target",
							format!(
								"generated component `{id}` names `{old}`; change it on the Tauri screen"
							),
						));
					}
				}
				if !changes.is_empty() {
					components = Some(rewrite_component_lists(p, components_text(p), &changes)?);
					report.rewritten.extend(
						changes
							.iter()
							.map(|(id, _)| format!("component `{id}`: targets")),
					);
				}
				let media =
					li_media::read_media(&installer).map_err(|e| bad("installer.toml", e))?;
				for m in media
					.iter()
					.filter(|m| m.targets.iter().any(|x| x.target == old))
				{
					let mut rows = m.targets.clone();
					for row in &mut rows {
						if row.target == old {
							row.target = new_id.to_owned();
						}
					}
					let edit = li_media::MediaEdit {
						targets: Some(rows),
						..Default::default()
					};
					installer = li_media::set_media(&installer, &m.id, &edit)
						.map_err(|e| bad("installer.toml", e))?;
					report.rewritten.push(format!("medium `{}`: targets", m.id));
				}
			}
			report.references = target_conditions(p, &old);
			Ok((installer, components, report))
		})?;
		let mut changes = vec![(DocKey::Installer, Some(Doc::Installer(installer)))];
		if let Some(text) = components {
			changes.push((DocKey::Components, Some(Doc::Components(text))));
		}
		self.apply_group(changes, label, source)?;
		Ok(report)
	}

	/// Removes a target, and its name from the components' lists and the media that carry it, in
	/// one undoable change. A component that named only this target keeps naming it, because an
	/// empty list would mean every target; the checks flag it and the report says so.
	pub fn remove_target(
		&self,
		target: &str,
		label: &str,
		source: Source,
	) -> Result<RenameReport, StudioError> {
		let (installer, components, report) = self.with_project(|p| {
			let t = find(p, target)?;
			let old = t.id.clone();
			let mut installer = remove_target_text(&installer_text(p), t)?;
			let mut report = RenameReport::default();
			let mut components = None;
			let others_keep_it = p
				.installer
				.targets
				.iter()
				.any(|o| o.id == old && o.full_id() != t.full_id());
			if !others_keep_it {
				let mut changes = Vec::new();
				for c in p.components.components.iter().filter(|c| c.targets.contains(&old)) {
					let rest: Vec<String> = c.targets.iter().filter(|x| **x != old).cloned().collect();
					if generated(c) {
						report.notes.push(format!(
							"generated component `{}` still names `{old}`; the next Tauri import replaces it",
							c.id
						));
					} else if rest.is_empty() {
						report.notes.push(format!(
							"component `{}` applied only to `{old}` and still names it; remove it or give it another target",
							c.id
						));
					} else {
						changes.push((c.id.clone(), rest));
					}
				}
				if !changes.is_empty() {
					components = Some(rewrite_component_lists(p, components_text(p), &changes)?);
					report
						.rewritten
						.extend(changes.iter().map(|(id, _)| format!("component `{id}`: targets")));
				}
				let media = li_media::read_media(&installer).map_err(|e| bad("installer.toml", e))?;
				for m in media.iter().filter(|m| m.targets.iter().any(|x| x.target == old)) {
					let rows: Vec<_> = m.targets.iter().filter(|x| x.target != old).cloned().collect();
					if rows.is_empty() {
						report.notes.push(format!("medium `{}` is left with no target", m.id));
					}
					let edit = li_media::MediaEdit {
						targets: Some(rows),
						..Default::default()
					};
					installer = li_media::set_media(&installer, &m.id, &edit)
						.map_err(|e| bad("installer.toml", e))?;
					report.rewritten.push(format!("medium `{}`: targets", m.id));
				}
			}
			report.references = target_conditions(p, &old);
			Ok((installer, components, report))
		})?;
		let mut changes = vec![(DocKey::Installer, Some(Doc::Installer(installer)))];
		if let Some(text) = components {
			changes.push((DocKey::Components, Some(Doc::Components(text))));
		}
		self.apply_group(changes, label, source)?;
		Ok(report)
	}
}

/// Flow conditions that name the target by id, such as `target.id == "dos-x86"`.
fn target_conditions(project: &Project, id: &str) -> Vec<crate::components_edit::Reference> {
	let quoted = format!("\"{id}\"");
	let single = format!("'{id}'");
	let mut out = Vec::new();
	for flow in project.flows.values() {
		for step in &flow.steps {
			let conditions = step
				.when
				.iter()
				.chain(step.branches.iter().map(|b| &b.when));
			for text in conditions {
				if text.contains(&quoted) || text.contains(&single) {
					out.push(crate::components_edit::Reference {
						kind: "condition".to_owned(),
						flow: flow.id.clone(),
						step: step.id.clone(),
						text: text.clone(),
					});
				}
			}
		}
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::studio::testutil::open_example;

	const MEDIA: &str = r#"
# Floppies.
[[media]]
id       = "floppy"
kind     = "floppy-1440"
label    = "FIZZ"
exclude  = ["bonus"]

[[media.target]]
target = "dos-x86"
dir    = "DOS"

[[media.target]]
target = "win16-x86"
dir    = "WIN16"
"#;

	fn with_media() -> (tempfile::TempDir, Studio, std::path::PathBuf) {
		let (d, s, root) = open_example("lt-fizz");
		let path = root.join("installer.toml");
		let mut text = std::fs::read_to_string(&path).unwrap();
		text.push_str(MEDIA);
		std::fs::write(&path, text).unwrap();
		s.open(&root).unwrap();
		(d, s, root)
	}

	fn read(root: &std::path::Path, name: &str) -> String {
		std::fs::read_to_string(root.join(name)).unwrap()
	}

	#[test]
	fn a_target_is_added_where_the_others_are_and_the_file_keeps_its_comments() {
		let (_d, s, root) = with_media();
		let before = read(&root, "installer.toml");
		let view = s
			.add_target(
				TargetData {
					id: "linux-aarch64".into(),
					renderer: "tui".into(),
					theme: None,
					outputs: vec!["run".into()],
				},
				"Add target",
				Source::Ui,
			)
			.unwrap();
		// The first theme that lists the renderer.
		assert!(view.target.theme.is_some(), "{view:?}");
		assert_eq!(view.full_id, "linux-aarch64:tui");
		let after = read(&root, "installer.toml");
		let new_at = after.find("id = \"linux-aarch64\"").unwrap();
		assert!(new_at < after.find("[signing]").unwrap(), "{after}");
		assert!(new_at < after.find("[[media]]").unwrap(), "{after}");
		assert!(after.contains("# Floppies."));
		assert!(after.starts_with("# Lieutenant Fizz example project"));
		s.undo(Source::Ui).unwrap();
		assert_eq!(read(&root, "installer.toml"), before);
	}

	#[test]
	fn a_target_edit_is_checked_against_the_catalogue_and_the_project() {
		let (_d, s, root) = with_media();
		let before = read(&root, "installer.toml");
		let refuse = |patch: TargetPatch| {
			s.update_target("dos-x86", &patch, "x", Source::Ui)
				.unwrap_err()
				.to_string()
		};
		assert!(
			refuse(TargetPatch {
				renderer: Some("hologram".into()),
				..Default::default()
			})
			.contains("not a renderer")
		);
		assert!(
			refuse(TargetPatch {
				theme: Some("nope".into()),
				..Default::default()
			})
			.contains("not in this project")
		);
		assert!(
			refuse(TargetPatch {
				outputs: Some(vec!["deb".into()]),
				..Default::default()
			})
			.contains("does not build `deb`")
		);
		assert!(
			refuse(TargetPatch {
				outputs: Some(vec!["zip".into(), "zip".into()]),
				..Default::default()
			})
			.contains("twice")
		);
		assert!(
			s.update_target("windows-x86_64", &TargetPatch::default(), "x", Source::Ui)
				.unwrap_err()
				.to_string()
				.contains("more than one target")
		);
		assert!(
			s.add_target(
				TargetData {
					id: "dos-x86".into(),
					renderer: "tui-retro".into(),
					theme: None,
					outputs: vec![]
				},
				"x",
				Source::Ui
			)
			.unwrap_err()
			.to_string()
			.contains("already has")
		);
		assert_eq!(read(&root, "installer.toml"), before);
		let view = s
			.update_target(
				"dos-x86:tui-retro",
				&TargetPatch {
					outputs: Some(vec!["zip".into()]),
					theme: Some(String::new()),
					..Default::default()
				},
				"Change dos",
				Source::Ui,
			)
			.unwrap();
		assert_eq!(view.target.outputs, ["zip"]);
		assert_eq!(view.target.theme, None);
		let text = read(&root, "installer.toml");
		assert!(text.contains("outputs  = [\"zip\"]"), "{text}");
		assert!(!text.contains("fizz-dos"), "{text}");
	}

	#[test]
	fn targets_move_and_the_first_is_the_default() {
		let (_d, s, root) = with_media();
		let before = read(&root, "installer.toml");
		let moved = s
			.move_target("linux-x86_64", 0, "Move", Source::Ui)
			.unwrap();
		assert_eq!(moved[0].full_id, "linux-x86_64:tui");
		assert_eq!(moved.len(), 6);
		let text = read(&root, "installer.toml");
		assert!(text.find("linux-x86_64").unwrap() < text.find("dos-x86").unwrap());
		assert!(text.contains("[signing]") && text.contains("[[media]]"));
		s.undo(Source::Ui).unwrap();
		assert_eq!(read(&root, "installer.toml"), before);
		// Two targets share an id: the full id picks one.
		let moved = s
			.move_target("windows-x86_64:web", 0, "Move", Source::Ui)
			.unwrap();
		assert_eq!(moved[0].full_id, "windows-x86_64:web");
	}

	#[test]
	fn a_targets_components_are_written_as_lists_and_back_to_empty() {
		let (_d, s, root) = with_media();
		let before = read(&root, "components.toml");
		let ids = |v: &TargetView| v.components.clone();
		let dos = s
			.get_targets()
			.unwrap()
			.into_iter()
			.find(|t| t.full_id == "dos-x86:tui-retro")
			.unwrap();
		assert_eq!(ids(&dos), ["game", "sound", "levels", "bonus"]);
		// Leave `levels` out of dos: it applied to every target, so it names the other five ids.
		let view = s
			.set_target_components(
				"dos-x86",
				&["game".into(), "sound".into(), "bonus".into()],
				"Untick levels",
				Source::Ui,
			)
			.unwrap();
		assert_eq!(ids(&view), ["game", "sound", "bonus"]);
		let text = read(&root, "components.toml");
		assert!(
			text.contains(
				"targets = [\"win16-x86\", \"windows-x86\", \"windows-x86_64\", \"linux-x86_64\"]"
			),
			"{text}"
		);
		// Tick it again: every target is named, so the list goes back to empty.
		let view = s
			.set_target_components(
				"dos-x86",
				&[
					"game".into(),
					"sound".into(),
					"bonus".into(),
					"levels".into(),
				],
				"Tick levels",
				Source::Ui,
			)
			.unwrap();
		assert!(ids(&view).contains(&"levels".to_owned()));
		let text = read(&root, "components.toml");
		let levels = &text[text.find("id    = \"levels\"").unwrap()..];
		let levels = &levels[..levels.find("\n\n").unwrap()];
		assert!(!levels.contains("targets"), "{levels}");
		// Ticking a component that had a list names the target too.
		let view = s
			.set_target_components(
				"linux-x86_64",
				&[
					"game".into(),
					"levels".into(),
					"bonus".into(),
					"sound".into(),
				],
				"x",
				Source::Ui,
			)
			.unwrap();
		assert!(view.components.contains(&"sound".to_owned()));
		assert!(
			read(&root, "components.toml")
				.contains("targets = [\"dos-x86\", \"win16-x86\", \"linux-x86_64\"]")
		);
		// Undo all three.
		for _ in 0..3 {
			s.undo(Source::Ui).unwrap();
		}
		assert_eq!(read(&root, "components.toml"), before);
	}

	#[test]
	fn a_component_that_would_apply_to_no_target_is_refused() {
		let (_d, s, root) = with_media();
		let before = read(&root, "components.toml");
		// `screensaver` applies to two targets; take the second out as well.
		s.set_target_components(
			"win16-x86",
			&[
				"game".into(),
				"sound".into(),
				"levels".into(),
				"bonus".into(),
				"savegames".into(),
			],
			"x",
			Source::Ui,
		)
		.unwrap();
		let err = s
			.set_target_components(
				"windows-x86",
				&[
					"game".into(),
					"levels".into(),
					"bonus".into(),
					"savegames".into(),
				],
				"x",
				Source::Ui,
			)
			.unwrap_err();
		assert!(err.to_string().contains("apply to no target"), "{err}");
		assert_eq!(s.history().entries.len(), 1);
		s.undo(Source::Ui).unwrap();
		assert_eq!(read(&root, "components.toml"), before);
	}

	#[test]
	fn a_rename_reaches_the_lists_and_the_media_in_one_undo() {
		let (_d, s, root) = with_media();
		let (comp_before, inst_before) = (
			read(&root, "components.toml"),
			read(&root, "installer.toml"),
		);
		let report = s
			.rename_target("win16-x86", "win16-x86_16", "Rename", Source::Ui)
			.unwrap();
		assert_eq!(report.id, "win16-x86_16:win16");
		assert!(
			report
				.rewritten
				.iter()
				.any(|r| r.contains("component `sound`")),
			"{report:?}"
		);
		assert!(
			report
				.rewritten
				.iter()
				.any(|r| r.contains("medium `floppy`")),
			"{report:?}"
		);
		assert!(read(&root, "components.toml").contains("\"win16-x86_16\""));
		let inst = read(&root, "installer.toml");
		assert!(inst.contains("id       = \"win16-x86_16\""), "{inst}");
		assert!(inst.contains("target = \"win16-x86_16\""), "{inst}");
		assert_eq!(s.history().entries.len(), 1);
		assert_eq!(s.history().entries[0].docs.len(), 2);
		s.undo(Source::Ui).unwrap();
		assert_eq!(read(&root, "components.toml"), comp_before);
		assert_eq!(read(&root, "installer.toml"), inst_before);
	}

	#[test]
	fn a_removal_leaves_what_it_cannot_say_and_reports_it() {
		let (_d, s, root) = with_media();
		let (comp_before, inst_before) = (
			read(&root, "components.toml"),
			read(&root, "installer.toml"),
		);
		let report = s.remove_target("win16-x86", "Remove", Source::Ui).unwrap();
		// `sound` keeps dos-x86; `screensaver` keeps windows-x86; the medium keeps dos-x86.
		assert!(
			report
				.rewritten
				.iter()
				.any(|r| r.contains("component `sound`")),
			"{report:?}"
		);
		assert!(
			report
				.rewritten
				.iter()
				.any(|r| r.contains("medium `floppy`")),
			"{report:?}"
		);
		assert!(!read(&root, "installer.toml").contains("WIN16"));
		// Take the last one `screensaver` and the medium name away.
		let report = s.remove_target("dos-x86", "Remove", Source::Ui).unwrap();
		assert!(
			report
				.notes
				.iter()
				.any(|n| n.contains("medium `floppy` is left with no target")),
			"{report:?}"
		);
		let report = s
			.remove_target("windows-x86", "Remove", Source::Ui)
			.unwrap();
		assert!(
			report
				.notes
				.iter()
				.any(|n| n.contains("`savegames`") || n.contains("`screensaver`")),
			"{report:?}"
		);
		for _ in 0..3 {
			s.undo(Source::Ui).unwrap();
		}
		assert_eq!(read(&root, "components.toml"), comp_before);
		assert_eq!(read(&root, "installer.toml"), inst_before);
	}

	#[test]
	fn the_catalogues_are_the_builds() {
		let (_d, s, _root) = open_example("lt-fizz");
		assert!(
			s.target_catalogue()
				.iter()
				.any(|k| k.id == "dos-x86" && k.renderers.contains(&"tui-retro".to_owned()))
		);
		let out = s.outputs_for("dos-x86", None).unwrap();
		assert!(out.iter().any(|o| o.name == "floppy-1440"));
		let linux = s.outputs_for("linux-aarch64", None).unwrap();
		assert!(
			linux.iter().any(|o| o.name == "deb"),
			"an id the project lacks takes the catalogue's first renderer"
		);
		assert!(s.outputs_for("beos-ppc", None).is_err());
	}
}
