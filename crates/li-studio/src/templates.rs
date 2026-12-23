// Page and theme templates: list, plan and apply them to the open project as one undoable change.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A page template inserts one step into a flow after a chosen step, renames the ids that clash,
//! and writes its layouts: one shared layout, and a theme family's own version into each project
//! theme of that family. A theme template writes a new `themes/<id>/` folder. Either way the
//! change is planned first ([`Studio::plan_template`]) and applied as one history entry
//! ([`Studio::apply_template`]), so one undo puts every file back (D141).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use li_engine::check::{BUILTIN_ACTIONS, NO_SCRIPT_RENDERERS};
use li_model::{Flow, Layout, Step, StepType};
use li_template::{Catalog, ErrorKind as TemplateErrorKind, Kind, Params, Template, Value};
use serde::{Deserialize, Serialize};

use crate::backend::Preview;
use crate::error::StudioError;
use crate::history::Source;
use crate::project::{Doc, DocKey, Project, ThemeFiles, to_tab_json};
use crate::scaffold::from_template;
use crate::studio::Studio;

/// What a template makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
#[serde(rename_all = "lowercase")]
pub enum TemplateKind {
	Project,
	Page,
	Theme,
}

impl TemplateKind {
	fn model(self) -> Kind {
		match self {
			TemplateKind::Project => Kind::Project,
			TemplateKind::Page => Kind::Page,
			TemplateKind::Theme => Kind::Theme,
		}
	}

	fn of(kind: Kind) -> TemplateKind {
		match kind {
			Kind::Project => TemplateKind::Project,
			Kind::Page => TemplateKind::Page,
			Kind::Theme => TemplateKind::Theme,
		}
	}
}

/// A parameter's value on the wire: text, a bool or a list of text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
#[serde(untagged)]
pub enum TemplateValue {
	Bool(bool),
	Text(String),
	List(Vec<String>),
}

impl From<&Value> for TemplateValue {
	fn from(v: &Value) -> Self {
		match v {
			Value::Text(s) => TemplateValue::Text(s.clone()),
			Value::Bool(b) => TemplateValue::Bool(*b),
			Value::List(l) => TemplateValue::List(l.clone()),
		}
	}
}

impl From<TemplateValue> for Value {
	fn from(v: TemplateValue) -> Self {
		match v {
			TemplateValue::Text(s) => Value::Text(s),
			TemplateValue::Bool(b) => Value::Bool(b),
			TemplateValue::List(l) => Value::List(l),
		}
	}
}

/// One parameter a template asks for.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct TemplateParam {
	pub id: String,
	pub label: String,
	/// `text`, `id`, `choice`, `bool` or `path`.
	pub kind: String,
	pub multi: bool,
	pub choices: Vec<String>,
	/// Absent when the person must give a value.
	#[ts(optional)]
	pub default: Option<TemplateValue>,
}

/// A template as a list shows it.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct TemplateInfo {
	pub kind: TemplateKind,
	pub id: String,
	pub version: u32,
	pub name: String,
	pub description: String,
	pub renderers: Vec<String>,
	pub params: Vec<TemplateParam>,
}

/// One file a template will write, below the project's `installer/` folder.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct TemplateWrite {
	pub path: String,
	/// The contents, for a text file.
	#[ts(optional)]
	pub text: Option<String>,
	pub bytes: usize,
	/// True when the file exists and will be replaced.
	pub replaces: bool,
}

/// An id a page template changed because the project already used it.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct TemplateRename {
	/// `step` or `layout`.
	pub what: String,
	pub from: String,
	pub to: String,
}

/// What applying a template will write, or has written.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct TemplatePlan {
	pub kind: TemplateKind,
	pub id: String,
	pub writes: Vec<TemplateWrite>,
	pub renamed: Vec<TemplateRename>,
	/// A page template's step id as inserted, or a theme template's theme id.
	#[ts(optional)]
	pub made: Option<String>,
	/// The flow a page template changed.
	#[ts(optional)]
	pub flow: Option<String>,
	/// A project template that names an existing `tauri.conf.json` in its `tauri.config` parameter:
	/// the path to import once the project is open, as given (relative to the project's
	/// `installer/` folder, or absolute). Absent when the template has none or the file is not
	/// there yet, which leaves the Tauri screen's import pending.
	#[ts(optional)]
	pub then_import: Option<String>,
}

/// A request to plan or apply a template.
#[derive(Debug, Clone, PartialEq, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct TemplateRequest {
	pub kind: TemplateKind,
	pub id: String,
	#[serde(default)]
	pub params: BTreeMap<String, TemplateValue>,
	/// A page template: the step to insert after. By default, before the flow's commit step.
	#[serde(default)]
	#[ts(optional)]
	pub at: Option<String>,
	/// A page template: the flow, `install` by default.
	#[serde(default)]
	#[ts(optional)]
	pub flow: Option<String>,
	/// A project template: the folder the project goes in (`installer/` is made below it).
	#[serde(default)]
	#[ts(optional)]
	pub dest: Option<String>,
	/// A theme template: `project` makes the new theme the project's default, and a target's full
	/// id (`os-arch:renderer`) makes it that target's theme.
	#[serde(default)]
	#[ts(optional)]
	pub use_for: Option<String>,
}

/// One answer of a request that does not fit its parameter.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct TemplateProblem {
	/// The parameter's id; the name of an undeclared parameter when that is what was given.
	pub param: String,
	/// `invalid_param`, `missing_param` or `unknown_param`.
	pub kind: String,
	/// What is wrong, without the parameter's name in front.
	pub message: String,
}

/// A project template's first page as a gallery draws it: one step of the flow, run for one target.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct TemplatePreview {
	/// The flow the step belongs to (`install`).
	pub flow: String,
	/// The step id, from the template's `preview.json`.
	pub step: String,
	/// The preview of the project the answers would make, with only `step` kept in `steps`.
	pub preview: Preview,
}

/// A request to make a theme from a theme template.
#[derive(Debug, Clone, PartialEq, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct NewTheme {
	/// The theme template's id.
	pub template: String,
	/// The new theme's id, which is also its folder's name.
	pub id: String,
	/// Its display name; the id by default.
	#[serde(default)]
	#[ts(optional)]
	pub name: Option<String>,
	#[serde(default)]
	pub params: BTreeMap<String, TemplateValue>,
	/// `project` or a target's `os-arch:renderer`: switch to the new theme.
	#[serde(default)]
	#[ts(optional)]
	pub use_for: Option<String>,
}

/// What a template's `preview.json` names: the flow, step and target a thumbnail draws.
#[derive(Deserialize)]
struct PreviewChoice {
	flow: String,
	step: String,
	target: String,
}

/// A value that stands in for an answer that is missing or does not fit, so a thumbnail can be
/// drawn while the form is still being filled in.
fn sample_value(p: &TemplateParam) -> TemplateValue {
	match p.kind.as_str() {
		"bool" => TemplateValue::Bool(false),
		"choice" if p.multi => {
			TemplateValue::List(p.choices.first().cloned().into_iter().collect())
		}
		"choice" => TemplateValue::Text(p.choices.first().cloned().unwrap_or_default()),
		"id" => TemplateValue::Text("example.product".into()),
		"path" => TemplateValue::Text("example".into()),
		_ if p.id == "product.publisher" => TemplateValue::Text("Example publisher".into()),
		_ => TemplateValue::Text("Example product".into()),
	}
}

fn template_error(e: li_template::TemplateError) -> StudioError {
	match e.kind {
		TemplateErrorKind::UnknownTemplate => {
			StudioError::NotFound(format!("template: {}", e.message))
		}
		_ => from_template(e),
	}
}

fn info(t: &Template) -> TemplateInfo {
	TemplateInfo {
		kind: TemplateKind::of(t.kind),
		id: t.id.clone(),
		version: t.version,
		name: t.name.clone(),
		description: t.description.clone(),
		renderers: t.renderers.clone(),
		params: t
			.all_params()
			.into_iter()
			.map(|p| TemplateParam {
				id: p.id,
				label: p.label,
				kind: p.kind.as_str().to_owned(),
				multi: p.multi,
				choices: p.choices,
				default: p.default.as_ref().map(TemplateValue::from),
			})
			.collect(),
	}
}

/// The theme family of a theme's renderers: `dos` for the DOS text renderer, `classic` for the
/// Windows 3.1 and Windows 95 looks, `modern` for the web and canvas renderers. The first renderer
/// that has a family decides; a theme for any other renderer (`tui`) has none and uses the
/// shared layouts.
pub fn theme_family(renderers: &[String]) -> Option<&'static str> {
	renderers.iter().find_map(|r| match r.as_str() {
		"tui-retro" => Some("dos"),
		"win16" | "win32-classic" => Some("classic"),
		"web" | "canvas" => Some("modern"),
		_ => None,
	})
}

const FAMILIES: &[&str] = &["dos", "classic", "modern"];

/// Replaces what would break a TOML or JSON string in a value taken from the project.
fn sanitized(text: &str) -> String {
	text.chars()
		.map(|c| match c {
			'"' => '\'',
			'\\' => '/',
			c if c.is_control() => ' ',
			c => c,
		})
		.collect()
}

/// The values a page template may use from the open project: `{{product.id}}`,
/// `{{product.name}}`, `{{product.publisher}}` and `{{product.slug}}`.
fn with_project_context(params: Params, project: &Project) -> Params {
	let product = &project.installer.product;
	let slug = product.id.rsplit('.').next().unwrap_or(&product.id);
	params
		.with_context("product.id", Value::Text(sanitized(&product.id)))
		.with_context("product.name", Value::Text(sanitized(&product.name)))
		.with_context(
			"product.publisher",
			Value::Text(sanitized(&product.publisher)),
		)
		.with_context("product.slug", Value::Text(sanitized(slug)))
}

fn resolve(
	template: &Template,
	given: &BTreeMap<String, TemplateValue>,
) -> Result<Params, StudioError> {
	let typed = given
		.iter()
		.map(|(k, v)| (k.clone(), Value::from(v.clone())))
		.collect();
	Params::resolve(template, typed).map_err(template_error)
}

/// A name no flow step, and no layout (shared or in a theme), already has: `id`, else `id-2`, `id-3`…
fn unique(id: &str, taken: impl Fn(&str) -> bool) -> String {
	if !taken(id) {
		return id.to_owned();
	}
	(2..)
		.map(|n| format!("{id}-{n}"))
		.find(|candidate| !taken(candidate))
		.expect("an unbounded range")
}

fn layout_taken(project: &Project, id: &str) -> bool {
	let suffix = format!("/{id}");
	project
		.layouts
		.keys()
		.any(|k| k == id || k.ends_with(&suffix))
}

/// The changes a template makes, in the order they are written, and what to tell the person.
struct Planned {
	changes: Vec<(DocKey, Option<Doc>)>,
	renamed: Vec<TemplateRename>,
	made: Option<String>,
	flow: Option<String>,
}

fn refuse(template: &Template, why: impl std::fmt::Display) -> StudioError {
	StudioError::invalid(format!("page template `{}`", template.id), why)
}

/// Can the flow take this step? A template inserts a page, or a commit or finish step into a flow
/// that has none; it never adds a branch or an action, and its hook must be one the project's
/// targets can run.
fn check_step(
	template: &Template,
	project: &Project,
	flow: &Flow,
	step: &Step,
) -> Result<(), StudioError> {
	match step.kind {
		StepType::Page => {}
		StepType::Commit => {
			if flow.steps.iter().any(|s| s.kind == StepType::Commit) {
				return Err(refuse(
					template,
					format!(
						"it is a commit step and flow `{}` already has one; a flow needs exactly one",
						flow.id
					),
				));
			}
		}
		StepType::Finish => {
			if flow.steps.iter().any(|s| s.kind == StepType::Finish) {
				return Err(refuse(
					template,
					format!("it is a finish step and flow `{}` already has one", flow.id),
				));
			}
		}
		StepType::Branch | StepType::Action => {
			return Err(refuse(
				template,
				"a page template inserts a page, a commit or a finish step, not a branch or an action",
			));
		}
	}
	if !step.branches.is_empty() {
		return Err(refuse(template, "its step has branches"));
	}
	if let Some(spec) = &step.on_enter {
		if let Some(name) = spec.strip_prefix("builtin:") {
			if !BUILTIN_ACTIONS.contains(&name) {
				return Err(refuse(
					template,
					format!(
						"its step names the built-in action `{name}`, which is not one of {}",
						BUILTIN_ACTIONS.join(", ")
					),
				));
			}
		} else {
			let path = spec.split_once('#').map_or(spec.as_str(), |(p, _)| p);
			if !project.scripts.contains_key(path) {
				return Err(refuse(
					template,
					format!("its step runs `{path}`, which the project does not have"),
				));
			}
			if let Some(t) = project
				.installer
				.targets
				.iter()
				.find(|t| NO_SCRIPT_RENDERERS.contains(&t.renderer.as_str()))
			{
				return Err(refuse(
					template,
					format!(
						"its step runs a script, and target `{}` uses the `{}` renderer, whose runtime has no Lua; use a built-in such as `builtin:detect-sound`",
						t.id, t.renderer
					),
				));
			}
		}
	}
	Ok(())
}

/// The layouts of a page template: by id, the shared one, and by theme family the family's own.
struct PageFiles {
	step: Step,
	shared: BTreeMap<String, Layout>,
	families: BTreeMap<(String, String), Layout>,
}

fn read_page(template: &Template, params: &Params) -> Result<PageFiles, StudioError> {
	let files = li_template::fill_files(template, params, "").map_err(template_error)?;
	let bad = |why: String| StudioError::invalid(format!("page template `{}`", template.id), why);
	let text = |bytes: &[u8], path: &str| {
		std::str::from_utf8(bytes)
			.map(str::to_owned)
			.map_err(|_| bad(format!("{path} is not UTF-8")))
	};
	let mut step = None;
	let mut shared = BTreeMap::new();
	let mut families = BTreeMap::new();
	for file in &files {
		let path = file.path.as_str();
		if path == "step.json" {
			let parsed: Step = serde_json::from_str(&text(&file.bytes, path)?)
				.map_err(|e| bad(format!("step.json: {e}")))?;
			step = Some(parsed);
		} else if let Some(name) = path.strip_prefix("layouts/") {
			let stem = name
				.strip_suffix(".layout.json")
				.filter(|s| !s.contains('/'))
				.ok_or_else(|| bad(format!("{path}: layouts are named <id>.layout.json")))?;
			let layout: Layout = serde_json::from_str(&text(&file.bytes, path)?)
				.map_err(|e| bad(format!("{path}: {e}")))?;
			if layout.id != stem {
				return Err(bad(format!("{path}: the layout's id is `{}`", layout.id)));
			}
			shared.insert(stem.to_owned(), layout);
		} else if let Some(rest) = path.strip_prefix("themes/") {
			let (family, name) = rest
				.split_once('/')
				.ok_or_else(|| bad(format!("{path}: use themes/<family>/<id>.layout.json")))?;
			if !FAMILIES.contains(&family) {
				return Err(bad(format!(
					"{path}: `{family}` is not a theme family ({})",
					FAMILIES.join(", ")
				)));
			}
			let stem = name
				.strip_suffix(".layout.json")
				.filter(|s| !s.contains('/'))
				.ok_or_else(|| bad(format!("{path}: layouts are named <id>.layout.json")))?;
			let layout: Layout = serde_json::from_str(&text(&file.bytes, path)?)
				.map_err(|e| bad(format!("{path}: {e}")))?;
			if layout.id != stem {
				return Err(bad(format!("{path}: the layout's id is `{}`", layout.id)));
			}
			families.insert((family.to_owned(), stem.to_owned()), layout);
		} else {
			return Err(bad(format!(
				"{path}: a page template holds step.json, layouts/ and themes/<family>/"
			)));
		}
	}
	let step = step.ok_or_else(|| bad("it has no step.json".into()))?;
	if let Some(layout) = &step.layout
		&& !shared.contains_key(layout)
	{
		return Err(bad(format!(
			"the step names layout `{layout}`, which layouts/ does not hold"
		)));
	}
	if let Some((family, id)) = families.keys().find(|(_, id)| !shared.contains_key(id)) {
		return Err(bad(format!(
			"themes/{family}/{id}.layout.json has no shared layouts/{id}.layout.json to fall back on"
		)));
	}
	Ok(PageFiles {
		step,
		shared,
		families,
	})
}

fn plan_page(
	project: &Project,
	template: &Template,
	params: &Params,
	flow_id: &str,
	at: Option<&str>,
) -> Result<Planned, StudioError> {
	let page = read_page(template, params)?;
	let flow = project
		.flows
		.get(flow_id)
		.ok_or_else(|| StudioError::NotFound(format!("flow `{flow_id}`")))?;
	let mut step = page.step;
	check_step(template, project, flow, &step)?;

	// Where it goes.
	let after = match at {
		Some(id) => flow
			.step(id)
			.ok_or_else(|| StudioError::NotFound(format!("step `{id}` in flow `{flow_id}`")))?,
		None => {
			let commit = flow
				.steps
				.iter()
				.find(|s| s.kind == StepType::Commit)
				.ok_or_else(|| {
					StudioError::invalid(
						"at",
						"the flow has no commit step; name the step to insert after",
					)
				})?;
			flow.steps
				.iter()
				.find(|s| s.next.as_deref() == Some(commit.id.as_str()))
				.ok_or_else(|| {
					StudioError::invalid(
						"at",
						"no step leads to the commit step; name the step to insert after",
					)
				})?
		}
	};
	if after.kind == StepType::Finish {
		return Err(StudioError::invalid(
			"at",
			format!("`{}` is a finish step; nothing follows it", after.id),
		));
	}
	if !after.branches.is_empty() {
		return Err(StudioError::invalid(
			"at",
			format!(
				"`{}` branches; insert after one of the steps it leads to",
				after.id
			),
		));
	}

	// Ids the project already uses.
	let mut renamed = Vec::new();
	let new_step_id = unique(&step.id, |c| flow.step(c).is_some());
	if new_step_id != step.id {
		renamed.push(TemplateRename {
			what: "step".into(),
			from: step.id.clone(),
			to: new_step_id.clone(),
		});
	}
	let mut layout_ids: BTreeMap<String, String> = BTreeMap::new();
	let mut used: BTreeSet<String> = BTreeSet::new();
	for id in page.shared.keys() {
		let new = unique(id, |c| layout_taken(project, c) || used.contains(c));
		used.insert(new.clone());
		if &new != id {
			renamed.push(TemplateRename {
				what: "layout".into(),
				from: id.clone(),
				to: new.clone(),
			});
		}
		layout_ids.insert(id.clone(), new);
	}
	step.id = new_step_id.clone();
	if let Some(layout) = &mut step.layout {
		*layout = layout_ids[layout.as_str()].clone();
	}

	// Rewire `next`, as the flow editor's Add step does.
	let mut new_flow = flow.clone();
	let position = new_flow
		.steps
		.iter()
		.position(|s| s.id == after.id)
		.expect("the step was found above");
	step.next = if step.kind == StepType::Finish {
		None
	} else {
		new_flow.steps[position].next.clone()
	};
	new_flow.steps[position].next = Some(new_step_id.clone());
	new_flow.steps.insert(position + 1, step);
	let before_errors: BTreeSet<String> = flow.validate().iter().map(ToString::to_string).collect();
	if let Some(why) = new_flow
		.validate()
		.iter()
		.map(ToString::to_string)
		.find(|e| !before_errors.contains(e))
	{
		return Err(refuse(
			template,
			format!("flow `{flow_id}` could not take the step: {why}"),
		));
	}

	// What to write.
	let mut changes: Vec<(DocKey, Option<Doc>)> = Vec::new();
	for (id, layout) in &page.shared {
		let new = &layout_ids[id];
		let mut layout = layout.clone();
		layout.id = new.clone();
		changes.push((DocKey::Layout(new.clone()), Some(Doc::Layout(layout))));
	}
	for (theme_id, theme) in &project.themes {
		let Some(family) = theme_family(&theme.theme.renderers) else {
			continue;
		};
		for (id, new) in &layout_ids {
			if let Some(layout) = page.families.get(&(family.to_owned(), id.clone())) {
				let key = format!("{theme_id}/{new}");
				let mut layout = layout.clone();
				layout.id = key.clone();
				changes.push((DocKey::Layout(key), Some(Doc::Layout(layout))));
			}
		}
	}
	changes.push((DocKey::Flow(flow_id.to_owned()), Some(Doc::Flow(new_flow))));
	for (key, _) in &changes {
		key.validate()?;
	}
	Ok(Planned {
		changes,
		renamed,
		made: Some(new_step_id),
		flow: Some(flow_id.to_owned()),
	})
}

fn plan_theme(
	project: &Project,
	template: &Template,
	params: &Params,
	use_for: Option<&str>,
) -> Result<Planned, StudioError> {
	let Some(Value::Text(id)) = params.get("theme.id") else {
		return Err(StudioError::invalid("theme.id", "a theme id is needed"));
	};
	let id = id.clone();
	let key = DocKey::Theme(id.clone());
	key.validate()
		.map_err(|_| StudioError::invalid("theme.id", "use letters, digits, `-`, `_` and `.`"))?;
	if project.themes.contains_key(&id) || project.root.join("themes").join(&id).exists() {
		return Err(StudioError::invalid(
			"theme.id",
			format!("the project already has a theme `{id}`"),
		));
	}
	let files = li_template::fill_files(template, params, "files/").map_err(template_error)?;
	let files: BTreeMap<String, Vec<u8>> = files.into_iter().map(|f| (f.path, f.bytes)).collect();
	let manifest = files.get("theme.toml").ok_or_else(|| {
		StudioError::invalid(
			format!("theme template `{}`", template.id),
			"files/ has no theme.toml",
		)
	})?;
	let theme: li_model::ThemeFile = std::str::from_utf8(manifest)
		.map_err(|_| StudioError::invalid("theme.toml", "it is not UTF-8"))
		.and_then(|t| toml::from_str(t).map_err(|e| StudioError::invalid("theme.toml", e)))?;
	if theme.theme.id != id {
		return Err(StudioError::invalid(
			format!("theme template `{}`", template.id),
			format!(
				"its theme.toml has the id `{}`; it should be `{{{{theme.id}}}}`",
				theme.theme.id
			),
		));
	}
	let mut changes = vec![(key, Some(Doc::Theme(ThemeFiles { files })))];
	if let Some(target) = use_for {
		let text = std::fs::read_to_string(project.root.join("installer.toml"))
			.map_err(|e| StudioError::io(project.root.join("installer.toml"), e))?;
		let edited = set_theme(&text, &id, target, project)?;
		changes.push((DocKey::Media, Some(Doc::Media(edited))));
	}
	Ok(Planned {
		changes,
		renamed: Vec::new(),
		made: Some(id),
		flow: None,
	})
}

/// Sets `[defaults] theme` (`project`) or one target's `theme` in `installer.toml`'s text, keeping
/// the rest of the file as it is.
fn set_theme(
	text: &str,
	theme: &str,
	target: &str,
	project: &Project,
) -> Result<String, StudioError> {
	let mut doc: toml_edit::DocumentMut = text
		.parse()
		.map_err(|e| StudioError::invalid("installer.toml", e))?;
	if target == "project" {
		if !doc.contains_key("defaults") {
			doc["defaults"] = toml_edit::table();
		}
		doc["defaults"]["theme"] = toml_edit::value(theme);
	} else {
		let index = project
			.installer
			.targets
			.iter()
			.position(|t| t.full_id() == target)
			.ok_or_else(|| StudioError::NotFound(format!("target `{target}`")))?;
		let tables = doc
			.get_mut("target")
			.and_then(toml_edit::Item::as_array_of_tables_mut)
			.ok_or_else(|| StudioError::invalid("installer.toml", "it has no [[target]] tables"))?;
		tables
			.get_mut(index)
			.ok_or_else(|| StudioError::NotFound(format!("target `{target}`")))?["theme"] =
			toml_edit::value(theme);
	}
	Ok(doc.to_string())
}

/// The files a set of changes writes, for a plan the person reads before they apply it.
fn writes_of(
	project: &Project,
	changes: &[(DocKey, Option<Doc>)],
) -> Result<Vec<TemplateWrite>, StudioError> {
	let mut out = Vec::new();
	let text_write = |path: String, text: String, replaces: bool| TemplateWrite {
		bytes: text.len(),
		path,
		text: Some(text),
		replaces,
	};
	for (key, doc) in changes {
		let replaces = project.get(key).is_some();
		match doc {
			Some(Doc::Flow(f)) => out.push(text_write(
				key.relative_path(),
				to_tab_json(f).map_err(|e| StudioError::invalid("flow", e))?,
				replaces,
			)),
			Some(Doc::Layout(l)) => {
				let mut file = l.clone();
				if let DocKey::Layout(id) = key
					&& let Some((_, name)) = id.split_once('/')
				{
					file.id = name.to_owned();
				}
				out.push(text_write(
					key.relative_path(),
					to_tab_json(&file).map_err(|e| StudioError::invalid("layout", e))?,
					replaces,
				));
			}
			Some(Doc::Media(t))
			| Some(Doc::Components(t))
			| Some(Doc::Installer(t))
			| Some(Doc::Script(t))
			| Some(Doc::ThemeToml(t)) => out.push(text_write(key.relative_path(), t.clone(), replaces)),
			Some(Doc::Theme(t)) => {
				for (path, bytes) in &t.files {
					out.push(TemplateWrite {
						path: format!("{}/{path}", key.relative_path()),
						text: std::str::from_utf8(bytes).ok().map(str::to_owned),
						bytes: bytes.len(),
						replaces: false,
					});
				}
			}
			Some(Doc::Asset(bytes)) => out.push(TemplateWrite {
				path: key.relative_path(),
				text: None,
				bytes: bytes.len(),
				replaces,
			}),
			Some(Doc::Tauri(_)) | None => {}
		}
	}
	Ok(out)
}

impl Studio {
	/// Looks in this folder, after the bundled templates, for a person's own (`<kind>/<id>/`).
	pub fn set_templates_dir(&self, dir: Option<PathBuf>) {
		*self.templates_dir.lock().expect("templates dir") = dir;
	}

	fn catalog(&self) -> Catalog {
		match self.templates_dir.lock().expect("templates dir").as_deref() {
			Some(dir) => Catalog::with_dir(dir),
			None => Catalog::bundled(),
		}
	}

	/// The templates of a kind (all kinds without one), bundled first. Needs no open project.
	pub fn list_templates(&self, kind: Option<TemplateKind>) -> Vec<TemplateInfo> {
		let catalog = self.catalog();
		let mut listed: Vec<_> = catalog
			.list()
			.iter()
			.filter(|t| kind.is_none_or(|k| t.kind == k.model()))
			.collect();
		// A gallery's own order first; the sort is stable, so the rest keep the catalogue's order.
		listed.sort_by_key(|t| t.order.unwrap_or(u32::MAX));
		listed.into_iter().map(info).collect()
	}

	/// Every answer of `request` that does not fit its parameter, one per parameter, so a form can
	/// say what is wrong beside the field as it is filled in. Needs no open project; an empty list
	/// means the request can be planned.
	pub fn check_template(
		&self,
		request: &TemplateRequest,
	) -> Result<Vec<TemplateProblem>, StudioError> {
		let catalog = self.catalog();
		let template = catalog
			.get(request.kind.model(), &request.id)
			.map_err(template_error)?;
		let typed = request
			.params
			.iter()
			.map(|(k, v)| (k.clone(), Value::from(v.clone())))
			.collect();
		Ok(Params::problems(template, &typed)
			.into_iter()
			.map(|(param, e)| {
				let message = e
					.message
					.strip_prefix(&format!("{param}: "))
					.unwrap_or(&e.message)
					.to_owned();
				TemplateProblem {
					param,
					kind: e.kind.as_str().to_owned(),
					message,
				}
			})
			.collect())
	}

	/// The first page of the project a project template would make, in the look of the target its
	/// `preview.json` names (the project's first target when the answers leave that one out). A
	/// missing or unfitting answer is replaced by a sample so the page can still be drawn; the
	/// project is made in a scratch folder that is removed again. Writes nothing the person keeps.
	pub fn preview_template(
		&self,
		request: &TemplateRequest,
	) -> Result<TemplatePreview, StudioError> {
		let catalog = self.catalog();
		let template = catalog
			.get(request.kind.model(), &request.id)
			.map_err(template_error)?;
		if request.kind != TemplateKind::Project {
			return Err(StudioError::invalid(
				"template",
				"only a project template has a first page to preview",
			));
		}
		let choice: PreviewChoice = template
			.files
			.iter()
			.find(|f| f.path == "preview.json")
			.ok_or_else(|| {
				StudioError::NotFound(format!("preview.json in template {}", template.id))
			})
			.and_then(|f| {
				serde_json::from_slice(&f.bytes)
					.map_err(|e| StudioError::invalid("preview.json", e))
			})?;
		if choice.flow != "install" {
			return Err(StudioError::invalid(
				"preview.json",
				"a preview draws a step of the install flow",
			));
		}
		let mut answers = request.params.clone();
		let typed = answers
			.iter()
			.map(|(k, v)| (k.clone(), Value::from(v.clone())))
			.collect();
		let samples = info(template).params;
		for (param, _) in Params::problems(template, &typed) {
			match samples.iter().find(|p| p.id == param) {
				Some(p) => {
					answers.insert(param, sample_value(p));
				}
				None => {
					answers.remove(&param);
				}
			}
		}
		let params = resolve(template, &answers)?;
		let scratch = tempfile::tempdir().map_err(|e| StudioError::io("scratch folder", e))?;
		li_template::apply(
			template,
			&params,
			&scratch.path().join("installer"),
			&li_template::ApplyOptions { force: false },
		)
		.map_err(template_error)?;
		let project = Project::open(scratch.path())?;
		let target = project
			.installer
			.targets
			.iter()
			.find(|t| t.id == choice.target)
			.or_else(|| project.installer.targets.first())
			.map(li_model::Target::full_id)
			.ok_or_else(|| StudioError::invalid("targets", "the project has no target to draw"))?;
		let mut preview = self.backend.run_preview(&project, &target)?;
		preview.steps.retain(|s| s.id == choice.step);
		if preview.steps.is_empty() {
			return Err(StudioError::NotFound(format!(
				"step {} in the preview of template {}",
				choice.step, template.id
			)));
		}
		Ok(TemplatePreview {
			flow: choice.flow,
			step: choice.step,
			preview,
		})
	}

	/// What a template would write, without writing it. A page or theme template is planned against
	/// the open project; a project template needs `dest`.
	pub fn plan_template(&self, request: &TemplateRequest) -> Result<TemplatePlan, StudioError> {
		self.plan_or_apply(request, None)
	}

	/// Applies a template. A page or theme template is one history entry (one undo restores the
	/// flow, the layouts and any theme folder together); a project template writes a new project
	/// and records nothing.
	pub fn apply_template(
		&self,
		request: &TemplateRequest,
		label: Option<&str>,
		source: Source,
	) -> Result<TemplatePlan, StudioError> {
		self.plan_or_apply(request, Some((label, source)))
	}

	/// Makes a theme from a theme template; one history entry.
	pub fn new_theme(
		&self,
		theme: &NewTheme,
		label: Option<&str>,
		source: Source,
	) -> Result<TemplatePlan, StudioError> {
		let mut params = theme.params.clone();
		params.insert("theme.id".into(), TemplateValue::Text(theme.id.clone()));
		params.entry("theme.name".into()).or_insert_with(|| {
			TemplateValue::Text(theme.name.clone().unwrap_or_else(|| theme.id.clone()))
		});
		self.apply_template(
			&TemplateRequest {
				kind: TemplateKind::Theme,
				id: theme.template.clone(),
				params,
				at: None,
				flow: None,
				dest: None,
				use_for: theme.use_for.clone(),
			},
			label,
			source,
		)
	}

	fn plan_or_apply(
		&self,
		request: &TemplateRequest,
		apply: Option<(Option<&str>, Source)>,
	) -> Result<TemplatePlan, StudioError> {
		let catalog = self.catalog();
		let template = catalog
			.get(request.kind.model(), &request.id)
			.map_err(template_error)?;
		let make_plan = |writes, planned: &Planned| TemplatePlan {
			kind: request.kind,
			id: request.id.clone(),
			writes,
			renamed: planned.renamed.clone(),
			made: planned.made.clone(),
			flow: planned.flow.clone(),
			then_import: None,
		};
		if request.kind == TemplateKind::Project {
			return project_template(template, request, apply.is_some());
		}
		let params = resolve(template, &request.params)?;
		let (planned, writes) = self.with_project(|project| {
			let params = with_project_context(params, project);
			let planned = match request.kind {
				TemplateKind::Page => plan_page(
					project,
					template,
					&params,
					request.flow.as_deref().unwrap_or("install"),
					request.at.as_deref(),
				)?,
				_ => plan_theme(project, template, &params, request.use_for.as_deref())?,
			};
			let writes = writes_of(project, &planned.changes)?;
			Ok((planned, writes))
		})?;
		if let Some((label, source)) = apply {
			let default_label = match request.kind {
				TemplateKind::Page => format!("Add page: {}", template.name),
				_ => format!("New theme: {}", template.name),
			};
			self.apply_group(
				planned.changes.clone(),
				label.unwrap_or(&default_label),
				source,
			)?;
		}
		Ok(make_plan(writes, &planned))
	}
}

fn project_template(
	template: &Template,
	request: &TemplateRequest,
	apply: bool,
) -> Result<TemplatePlan, StudioError> {
	let dest = request
		.dest
		.as_deref()
		.ok_or_else(|| StudioError::invalid("dest", "a project template needs a folder"))?;
	let dir = Path::new(dest).join("installer");
	let params = resolve(template, &request.params)?;
	let options = li_template::ApplyOptions { force: false };
	let writes = li_template::plan(template, &params, &dir, &options).map_err(template_error)?;
	if apply {
		li_template::apply(template, &params, &dir, &options).map_err(template_error)?;
	}
	Ok(TemplatePlan {
		kind: TemplateKind::Project,
		id: template.id.clone(),
		writes: writes
			.iter()
			.map(|w| TemplateWrite {
				path: w.path.clone(),
				text: w.text().map(str::to_owned),
				bytes: w.bytes.len(),
				replaces: w.full.exists(),
			})
			.collect(),
		renamed: Vec::new(),
		made: Some(dest.to_owned()),
		flow: None,
		then_import: match params.get("tauri.config") {
			Some(Value::Text(config)) if dir.join(config).is_file() => Some(config.clone()),
			_ => None,
		},
	})
}

#[cfg(test)]
mod tests {
	use std::fs;

	use super::*;
	use crate::studio::testutil::open_example;

	/// Every file below `dir` with its bytes, to compare a project before and after.
	fn snapshot(dir: &Path) -> BTreeMap<String, Vec<u8>> {
		fn walk(dir: &Path, prefix: &str, out: &mut BTreeMap<String, Vec<u8>>) {
			for e in fs::read_dir(dir).unwrap() {
				let e = e.unwrap();
				let name = format!("{prefix}{}", e.file_name().to_string_lossy());
				if e.file_type().unwrap().is_dir() {
					walk(&e.path(), &format!("{name}/"), out);
				} else {
					out.insert(name, fs::read(e.path()).unwrap());
				}
			}
		}
		let mut out = BTreeMap::new();
		walk(dir, "", &mut out);
		out
	}

	fn page(id: &str, at: Option<&str>) -> TemplateRequest {
		TemplateRequest {
			kind: TemplateKind::Page,
			id: id.into(),
			params: BTreeMap::new(),
			at: at.map(str::to_owned),
			flow: None,
			dest: None,
			use_for: None,
		}
	}

	/// A folder of the person's own templates, with the files given as (path, text).
	fn own_templates(files: &[(&str, &str)]) -> tempfile::TempDir {
		let dir = tempfile::tempdir().unwrap();
		for (path, text) in files {
			let full = dir.path().join(path);
			fs::create_dir_all(full.parent().unwrap()).unwrap();
			fs::write(full, text).unwrap();
		}
		dir
	}

	fn page_manifest(id: &str) -> String {
		format!(
			"[template]\nformat = 1\nkind = \"page\"\nid = \"{id}\"\nversion = 1\nname = \"{id}\"\n"
		)
	}

	fn bare_layout(id: &str) -> String {
		format!(
			r#"{{"version": 1, "id": "{id}", "root": {{"kind": "window", "props": {{"title": "x"}}}}}}"#
		)
	}

	#[test]
	fn the_bundled_page_set_is_listed() {
		let (_d, s, _r) = open_example("neutral");
		let ids: Vec<_> = s
			.list_templates(Some(TemplateKind::Page))
			.into_iter()
			.map(|t| t.id)
			.collect();
		for id in [
			"welcome",
			"licence",
			"folder",
			"components",
			"ready",
			"copying",
			"done",
			"readme",
			"sound-card",
			"update-offer",
			"confirm-uninstall",
			"removed",
			"removing",
		] {
			assert!(ids.contains(&id.to_owned()), "{id}");
		}
		assert!(
			s.list_templates(None)
				.iter()
				.any(|t| t.kind == TemplateKind::Project && t.id == "neutral")
		);
	}

	#[test]
	fn one_undo_puts_back_the_flow_and_every_layout() {
		let (_d, s, root) = open_example("lt-fizz");
		let original = snapshot(&root);

		// `licence` is taken, so the page arrives as `licence-2`, and each theme of a family that
		// has its own version of the layout gets it.
		let plan = s
			.apply_template(&page("licence", Some("welcome")), None, Source::Ui)
			.unwrap();
		assert_eq!(plan.made.as_deref(), Some("licence-2"));
		assert_eq!(
			plan.renamed
				.iter()
				.map(|r| (r.what.as_str(), r.from.as_str(), r.to.as_str()))
				.collect::<Vec<_>>(),
			[
				("step", "licence", "licence-2"),
				("layout", "licence", "licence-2")
			]
		);
		let after = snapshot(&root);
		for path in [
			"layouts/licence-2.layout.json",
			"themes/fizz-dos/layouts/licence-2.layout.json",
			"themes/fizz-win95/layouts/licence-2.layout.json",
			"themes/fizz-modern/layouts/licence-2.layout.json",
		] {
			assert!(after.contains_key(path), "{path}");
			assert!(!original.contains_key(path), "{path}");
		}
		assert_eq!(
			plan.writes
				.iter()
				.map(|w| w.path.as_str())
				.collect::<Vec<_>>()
				.len(),
			5
		);

		let flow = s.get_flow("install").unwrap().flow;
		let ids: Vec<_> = flow.steps.iter().map(|st| st.id.as_str()).collect();
		assert_eq!(&ids[..3], ["welcome", "licence-2", "licence"]);
		assert_eq!(
			flow.step("welcome").unwrap().next.as_deref(),
			Some("licence-2")
		);
		assert_eq!(
			flow.step("licence-2").unwrap().next.as_deref(),
			Some("licence")
		);
		assert_eq!(
			flow.step("licence-2").unwrap().layout.as_deref(),
			Some("licence-2")
		);
		assert!(flow.validate().is_empty());

		// One entry holds every document.
		let history = s.history();
		assert_eq!(history.entries.len(), 1);
		assert_eq!(history.entries[0].docs.len(), 5);

		s.undo(Source::Ui).unwrap();
		assert_eq!(snapshot(&root), original, "undo restores every file");
		assert!(s.get_layout("licence-2", None).is_err());
		assert!(!s.history().can_undo);

		s.redo(Source::Ui).unwrap();
		assert_eq!(snapshot(&root), after, "redo writes them all again");
		assert!(s.get_layout("fizz-dos/licence-2", None).is_ok());
	}

	#[test]
	fn a_page_without_a_clash_keeps_its_ids_and_picks_layouts_by_theme_family() {
		let (_d, s, root) = open_example("neutral");
		let plan = s
			.apply_template(&page("sound-card", Some("components")), None, Source::Mcp)
			.unwrap();
		assert!(plan.renamed.is_empty());
		assert_eq!(plan.made.as_deref(), Some("sound-card"));
		// `installshield-classic` is a classic theme and `neutral` a modern one; the project has no
		// DOS theme, so the DOS version is not written.
		assert!(root.join("layouts/sound-card.layout.json").exists());
		assert!(
			root.join("themes/installshield-classic/layouts/sound-card.layout.json")
				.exists()
		);
		assert!(
			root.join("themes/neutral/layouts/sound-card.layout.json")
				.exists()
		);
		let flow = s.get_flow("install").unwrap().flow;
		let step = flow.step("sound-card").unwrap();
		assert_eq!(step.on_enter.as_deref(), Some("builtin:detect-sound"));
		assert_eq!(
			flow.step("components").unwrap().next.as_deref(),
			Some("sound-card")
		);

		let classic = std::fs::read_to_string(
			root.join("themes/installshield-classic/layouts/sound-card.layout.json"),
		)
		.unwrap();
		let modern =
			std::fs::read_to_string(root.join("themes/neutral/layouts/sound-card.layout.json"))
				.unwrap();
		assert_ne!(classic, modern, "each family has its own look");

		assert_eq!(s.history().entries[0].source, Source::Mcp);
	}

	#[test]
	fn applying_twice_numbers_the_second_and_a_missing_at_goes_before_commit() {
		let (_d, s, _r) = open_example("neutral");
		s.apply_template(&page("readme", None), None, Source::Ui)
			.unwrap();
		let second = s
			.apply_template(&page("readme", None), None, Source::Ui)
			.unwrap();
		assert_eq!(second.made.as_deref(), Some("readme-2"));
		let flow = s.get_flow("install").unwrap().flow;
		assert!(flow.validate().is_empty());
		let walk: Vec<_> = {
			let mut out = Vec::new();
			let mut at = flow.start_id().map(str::to_owned);
			while let Some(id) = at {
				let st = flow.step(&id).unwrap();
				out.push(id);
				at = st.next.clone();
			}
			out
		};
		let copying = walk.iter().position(|i| i == "copying").unwrap();
		assert_eq!(&walk[copying - 2..copying], ["readme", "readme-2"]);
		assert_eq!(s.history().entries.len(), 2);
	}

	#[test]
	fn a_plan_writes_nothing() {
		let (_d, s, root) = open_example("neutral");
		let before = snapshot(&root);
		let plan = s.plan_template(&page("readme", Some("welcome"))).unwrap();
		assert!(
			plan.writes
				.iter()
				.any(|w| w.path == "flows/install.flow.json")
		);
		assert!(plan.writes.iter().all(|w| w.text.is_some()));
		assert_eq!(snapshot(&root), before);
		assert!(s.history().entries.is_empty());
	}

	#[test]
	fn every_bundled_page_either_applies_cleanly_or_is_refused_with_a_reason() {
		for name in ["neutral", "lt-fizz"] {
			let (_d, s, _r) = open_example(name);
			let errors = |s: &Studio| {
				s.local_check()
					.unwrap()
					.iter()
					.filter(|p| p.severity == crate::Severity::Error)
					.count()
			};
			let baseline = errors(&s);
			for t in s.list_templates(Some(TemplateKind::Page)) {
				match s.apply_template(&page(&t.id, Some("welcome")), None, Source::Ui) {
					Ok(_) => {
						assert!(
							s.get_flow("install").unwrap().errors.is_empty(),
							"{name}: {}",
							t.id
						);
					}
					Err(e) => {
						// The flow already has a commit and a finish step.
						assert!(
							["copying", "done", "removed", "removing"].contains(&t.id.as_str()),
							"{name}: {} was refused: {e}",
							t.id
						);
						assert!(e.to_string().contains("already has"), "{e}");
					}
				}
			}
			assert_eq!(errors(&s), baseline, "{name}: the pages add no errors");
		}
	}

	#[test]
	fn a_page_the_flow_cannot_take_is_refused_and_changes_nothing() {
		let (_d, s, root) = open_example("lt-fizz");
		s.write_script("scripts/helper.lua", "-- helper\n", "Script", Source::Ui)
			.unwrap();
		let mut files: Vec<(String, String)> = Vec::new();
		let mut add = |id: &str, step: &str| {
			files.push((format!("page/{id}/template.toml"), page_manifest(id)));
			files.push((format!("page/{id}/step.json"), step.to_owned()));
			files.push((
				format!("page/{id}/layouts/{id}.layout.json"),
				bare_layout(id),
			));
		};
		add(
			"second-commit",
			r#"{"id": "again", "type": "commit", "layout": "second-commit"}"#,
		);
		add(
			"a-branch",
			r#"{"id": "fork", "type": "branch", "layout": "a-branch"}"#,
		);
		add(
			"odd-hook",
			r#"{"id": "odd", "type": "page", "layout": "odd-hook", "on_enter": "builtin:make-coffee"}"#,
		);
		add(
			"missing-script",
			r#"{"id": "ms", "type": "page", "layout": "missing-script", "on_enter": "scripts/nope.lua#detect"}"#,
		);
		add(
			"script-on-dos",
			r#"{"id": "sd", "type": "page", "layout": "script-on-dos", "on_enter": "scripts/helper.lua#detect"}"#,
		);
		add(
			"no-layout",
			r#"{"id": "nl", "type": "page", "layout": "elsewhere"}"#,
		);
		let tmp = own_templates(
			&files
				.iter()
				.map(|(p, t)| (p.as_str(), t.as_str()))
				.collect::<Vec<_>>(),
		);
		s.set_templates_dir(Some(tmp.path().to_owned()));

		let before = snapshot(&root);
		let entries = s.history().entries.len();
		for (id, why) in [
			("second-commit", "already has one"),
			("a-branch", "not a branch"),
			("odd-hook", "make-coffee"),
			("missing-script", "does not have"),
			("script-on-dos", "has no Lua"),
			("no-layout", "elsewhere"),
		] {
			let e = s
				.apply_template(&page(id, Some("welcome")), None, Source::Ui)
				.expect_err(id);
			assert!(e.to_string().contains(why), "{id}: {e}");
			assert_eq!(
				s.plan_template(&page(id, Some("welcome")))
					.unwrap_err()
					.to_string(),
				e.to_string()
			);
		}
		// After a finish step, or a step that is not there.
		assert!(
			s.apply_template(&page("welcome", Some("done")), None, Source::Ui)
				.unwrap_err()
				.to_string()
				.contains("finish step")
		);
		assert!(
			s.apply_template(&page("welcome", Some("nowhere")), None, Source::Ui)
				.is_err()
		);
		assert!(
			s.apply_template(&page("no-such-page", None), None, Source::Ui)
				.is_err()
		);
		assert_eq!(snapshot(&root), before);
		assert_eq!(s.history().entries.len(), entries);
	}

	fn theme_templates() -> tempfile::TempDir {
		own_templates(&[
			(
				"theme/plain/template.toml",
				"[template]\nformat = 1\nkind = \"theme\"\nid = \"plain\"\nversion = 1\nname = \"Plain\"\nrenderers = [\"tui\"]\n\n[[param]]\nid = \"style\"\nkind = \"choice\"\nchoices = [\"light\", \"dark\"]\ndefault = \"light\"\n",
			),
			(
				"theme/plain/files/theme.toml",
				"[theme]\nid = \"{{theme.id}}\"\nname = \"{{theme.name}} ({{style}})\"\nrenderers = [\"tui\"]\n",
			),
			(
				"theme/plain/files/layouts/stage.layout.json",
				&bare_layout("stage"),
			),
		])
	}

	#[test]
	fn a_new_theme_is_one_undo_across_its_folder_and_installer_toml() {
		let (_d, s, root) = open_example("neutral");
		let tmp = theme_templates();
		s.set_templates_dir(Some(tmp.path().to_owned()));
		let original = snapshot(&root);

		let mut params = BTreeMap::new();
		params.insert("style".to_owned(), TemplateValue::Text("dark".into()));
		let plan = s
			.new_theme(
				&NewTheme {
					template: "plain".into(),
					id: "mine".into(),
					name: Some("Mine".into()),
					params,
					use_for: Some("project".into()),
				},
				None,
				Source::Ui,
			)
			.unwrap();
		assert_eq!(plan.made.as_deref(), Some("mine"));
		let theme = fs::read_to_string(root.join("themes/mine/theme.toml")).unwrap();
		assert!(theme.contains("name = \"Mine (dark)\""), "{theme}");
		assert!(root.join("themes/mine/layouts/stage.layout.json").exists());
		let summary = s.project_summary().unwrap();
		assert_eq!(summary.default_theme.as_deref(), Some("mine"));
		assert!(summary.layouts.contains(&"mine/stage".to_owned()));
		assert_eq!(s.history().entries.len(), 1);
		assert_eq!(s.history().entries[0].docs.len(), 2);

		s.undo(Source::Ui).unwrap();
		assert_eq!(snapshot(&root), original);
		let summary = s.project_summary().unwrap();
		assert_eq!(summary.default_theme.as_deref(), Some("neutral"));
		assert!(!summary.themes.iter().any(|t| t.id == "mine"));
		assert!(!summary.layouts.contains(&"mine/stage".to_owned()));

		s.redo(Source::Ui).unwrap();
		assert!(root.join("themes/mine/theme.toml").exists());
		assert_eq!(
			s.project_summary().unwrap().default_theme.as_deref(),
			Some("mine")
		);
	}

	#[test]
	fn a_theme_for_one_target_leaves_the_default_alone_and_a_taken_id_is_refused() {
		let (_d, s, root) = open_example("neutral");
		let tmp = theme_templates();
		s.set_templates_dir(Some(tmp.path().to_owned()));
		let new = |id: &str, use_for: Option<&str>| NewTheme {
			template: "plain".into(),
			id: id.into(),
			name: None,
			params: BTreeMap::new(),
			use_for: use_for.map(str::to_owned),
		};
		let target = s.list_targets().unwrap()[1].full_id.clone();
		s.new_theme(&new("solo", Some(&target)), None, Source::Ui)
			.unwrap();
		let sum = s.project_summary().unwrap();
		assert_eq!(sum.default_theme.as_deref(), Some("neutral"));
		assert_eq!(
			sum.targets
				.iter()
				.find(|t| t.full_id == target)
				.unwrap()
				.theme
				.as_deref(),
			Some("solo")
		);
		let before = snapshot(&root);
		for bad in ["solo", "neutral", "../x", "a b"] {
			assert!(
				s.new_theme(&new(bad, None), None, Source::Ui).is_err(),
				"{bad}"
			);
		}
		assert!(
			s.new_theme(&new("other", Some("nowhere:tui")), None, Source::Ui)
				.is_err()
		);
		assert_eq!(snapshot(&root), before);
	}

	#[test]
	fn a_project_template_writes_a_new_project_and_records_no_history() {
		let (_d, s, _r) = open_example("neutral");
		let tmp = tempfile::tempdir().unwrap();
		let dest = tmp.path().join("fresh");
		let mut params = BTreeMap::new();
		params.insert(
			"product.id".to_owned(),
			TemplateValue::Text("hq.test.fresh".into()),
		);
		params.insert(
			"product.name".to_owned(),
			TemplateValue::Text("Fresh".into()),
		);
		params.insert(
			"product.publisher".to_owned(),
			TemplateValue::Text("Test".into()),
		);
		let request = TemplateRequest {
			kind: TemplateKind::Project,
			id: "neutral".into(),
			params,
			at: None,
			flow: None,
			dest: Some(dest.display().to_string()),
			use_for: None,
		};
		let plan = s.plan_template(&request).unwrap();
		assert!(!dest.exists());
		assert!(plan.writes.iter().any(|w| w.path == "installer.toml"));
		s.apply_template(&request, None, Source::Ui).unwrap();
		assert!(dest.join("installer/installer.toml").exists());
		assert!(s.history().entries.is_empty());
		assert!(s.apply_template(&request, None, Source::Ui).is_err());
	}
	fn project_request(id: &str, answers: &[(&str, &str)]) -> TemplateRequest {
		TemplateRequest {
			kind: TemplateKind::Project,
			id: id.into(),
			params: answers
				.iter()
				.map(|(k, v)| ((*k).to_owned(), TemplateValue::Text((*v).to_owned())))
				.collect(),
			at: None,
			flow: None,
			dest: None,
			use_for: None,
		}
	}

	#[test]
	fn the_gallery_lists_project_templates_in_its_own_order() {
		let s = Studio::new(Box::new(crate::EngineBackend));
		let ids: Vec<String> = s
			.list_templates(Some(TemplateKind::Project))
			.into_iter()
			.map(|t| t.id)
			.collect();
		assert_eq!(
			ids,
			["neutral", "windows-wizard", "dos", "game", "tauri-app"]
		);
	}

	#[test]
	fn a_check_names_each_parameter_that_does_not_fit_and_needs_no_project() {
		let s = Studio::new(Box::new(crate::EngineBackend));
		let problems = s
			.check_template(&project_request("neutral", &[("product.id", "nodots")]))
			.unwrap();
		let names: Vec<&str> = problems.iter().map(|p| p.param.as_str()).collect();
		assert_eq!(names, ["product.id", "product.name", "product.publisher"]);
		assert_eq!(problems[0].kind, "invalid_param");
		assert!(
			problems[0].message.contains("reverse-DNS"),
			"{:?}",
			problems[0]
		);
		assert_eq!(problems[1].kind, "missing_param");
		let fine = s
			.check_template(&project_request(
				"neutral",
				&[
					("product.id", "hq.test.ok"),
					("product.name", "Ok"),
					("product.publisher", "Test"),
				],
			))
			.unwrap();
		assert!(fine.is_empty());
		let unknown = s
			.check_template(&project_request("neutral", &[("nope", "x")]))
			.unwrap();
		assert!(unknown.iter().any(|p| p.kind == "unknown_param"));
	}

	#[test]
	fn every_project_template_previews_its_named_step_and_writes_nothing_the_person_keeps() {
		let s = Studio::new(Box::new(crate::EngineBackend));
		for t in s.list_templates(Some(TemplateKind::Project)) {
			// No answers at all: samples stand in for the product's three.
			let shown = s
				.preview_template(&project_request(&t.id, &[]))
				.unwrap_or_else(|e| panic!("{}: {e}", t.id));
			assert_eq!(shown.flow, "install");
			assert_eq!(shown.preview.steps.len(), 1, "{}", t.id);
			assert_eq!(shown.preview.steps[0].id, shown.step);
			assert!(shown.preview.steps[0].layout_tree.is_some(), "{}", t.id);
		}
		let named = s
			.preview_template(&project_request(
				"windows-wizard",
				&[("product.name", "Gallery Test")],
			))
			.unwrap();
		assert_eq!(named.preview.product.name, "Gallery Test");
		assert_eq!(named.preview.target, "windows-x86:win32-classic");
		assert_eq!(named.preview.renderer, "win32-classic");
		assert!(s.preview_template(&page("welcome", None)).is_err());
	}

	#[test]
	fn the_tauri_template_offers_its_import_only_when_the_config_is_there() {
		let s = Studio::new(Box::new(crate::EngineBackend));
		let tmp = tempfile::tempdir().unwrap();
		let mut request = project_request(
			"tauri-app",
			&[
				("product.id", "hq.test.tauri"),
				("product.name", "Tauri Test"),
				("product.publisher", "Test"),
			],
		);
		request.dest = Some(tmp.path().display().to_string());
		assert_eq!(s.plan_template(&request).unwrap().then_import, None);
		fs::create_dir_all(tmp.path().join("src-tauri")).unwrap();
		fs::write(tmp.path().join("src-tauri/tauri.conf.json"), "{}").unwrap();
		let plan = s.apply_template(&request, None, Source::Ui).unwrap();
		assert_eq!(
			plan.then_import.as_deref(),
			Some("../src-tauri/tauri.conf.json")
		);
		let neutral = project_request("neutral", &[]);
		assert_eq!(s.preview_template(&neutral).unwrap().preview.steps.len(), 1);
	}

	#[test]
	fn every_bundled_theme_template_makes_a_theme_a_neutral_project_checks_and_previews() {
		let s = Studio::new(Box::new(crate::EngineBackend));
		let ids: Vec<String> = s
			.list_templates(Some(TemplateKind::Theme))
			.into_iter()
			.map(|t| t.id)
			.collect();
		assert_eq!(ids, ["classic-wizard", "dos-blue", "modern", "neutral"]);
		// The target each look is made for; a theme is refused by a renderer it does not list.
		let target_for = |id: &str| match id {
			"classic-wizard" => ("windows-x86", "win32-classic"),
			"dos-blue" => ("dos-x86", "tui-retro"),
			"modern" => ("windows-x86_64", "web"),
			_ => ("linux-x86_64", "tui"),
		};
		for id in ids {
			let tmp = tempfile::tempdir().unwrap();
			let dest = tmp.path().join("made");
			let mut request = project_request(
				"neutral",
				&[
					("product.id", "hq.test.looks"),
					("product.name", "Looks Test"),
					("product.publisher", "Test"),
				],
			);
			request.dest = Some(dest.display().to_string());
			s.apply_template(&request, None, Source::Ui).unwrap();
			let (target_id, renderer) = target_for(&id);
			if target_id != "linux-x86_64" {
				let manifest = dest.join("installer/installer.toml");
				let mut text = fs::read_to_string(&manifest).unwrap();
				text.push_str(&format!(
					"\n[[target]]\nid       = \"{target_id}\"\nrenderer = \"{renderer}\"\noutputs  = [\"zip\"]\n"
				));
				fs::write(&manifest, text).unwrap();
			}
			s.open(&dest).unwrap();
			let errors = |s: &Studio| -> Vec<String> {
				s.check_project()
					.unwrap()
					.into_iter()
					.filter(|p| p.severity == crate::Severity::Error)
					.map(|p| format!("{}: {}", p.scope, p.message))
					.collect()
			};
			let before = errors(&s);
			let target = format!("{target_id}:{renderer}");
			let new = NewTheme {
				template: id.clone(),
				id: "fresh-look".into(),
				name: Some("Fresh look".into()),
				params: BTreeMap::new(),
				use_for: Some(target.clone()),
			};
			s.new_theme(&new, None, Source::Ui)
				.unwrap_or_else(|e| panic!("{id}: {e}"));
			let after = errors(&s);
			// The new theme may clear an error (the added target had none that fit); it adds none.
			let added: Vec<_> = after.iter().filter(|e| !before.contains(e)).collect();
			assert!(added.is_empty(), "{id}: new errors {added:?}");
			let theme =
				fs::read_to_string(dest.join("installer/themes/fresh-look/theme.toml")).unwrap();
			assert!(
				theme.contains("id        = \"fresh-look\""),
				"{id}: {theme}"
			);
			assert!(
				theme.contains("name      = \"Fresh look\""),
				"{id}: {theme}"
			);
			let preview = s.run_preview(&target).unwrap();
			assert_eq!(preview.theme.as_deref(), Some("fresh-look"), "{id}");
			let first = preview
				.steps
				.iter()
				.find(|st| !st.skipped && st.layout.is_some())
				.unwrap_or_else(|| panic!("{id}: no page"));
			assert!(first.layout_tree.is_some(), "{id}: {}", first.id);
			// The page is the new theme's own layout, with the product's name bound at run time.
			let choice = s
				.get_layout_choice(&target, first.layout.as_deref().unwrap())
				.unwrap();
			assert_eq!(choice.theme.as_deref(), Some("fresh-look"), "{id}");
		}
	}
}
