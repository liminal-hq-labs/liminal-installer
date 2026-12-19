// The Studio: one project, one undo history and one event stream for every client.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::path::Path;
use std::sync::{Arc, Mutex};

use li_model::{Flow, Layout, Node};
use serde::Serialize;
use serde_json::Value;

use crate::backend::{Preview, Problem, ScriptReport, StudioBackend};
use crate::checks::{check_project, flow_problems};
use crate::error::{ErrorKind, StudioError};
use crate::history::{Change, Entry, EntrySummary, History, Source};
use crate::layout_checks::check_layouts;
use crate::project::{Doc, DocKey, Project};
use crate::resolve::{merge_patch, node_at_mut, resolve_for_renderer};

/// Raised after every change to the project, whoever made it.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ChangeEvent {
	/// `open`, `edit`, `undo` or `redo`; `files` when the staged files changed (a copy ended or files were
	/// removed) and no document did, so the checks, the unstaged list and the components read again.
	#[ts(type = "'open' | 'edit' | 'undo' | 'redo' | 'files'")]
	pub kind: &'static str,
	/// The first document changed.
	pub doc: Option<DocKey>,
	/// Every document changed; more than one for a template or a new theme (D141).
	#[serde(skip_serializing_if = "Vec::is_empty")]
	#[ts(optional, as = "Option<Vec<DocKey>>")]
	pub docs: Vec<DocKey>,
	pub label: String,
	pub source: Source,
	pub can_undo: bool,
	pub can_redo: bool,
	/// The target whose dry run the Studio now reruns after a short wait (D166); the result comes
	/// as a preview event. Absent when no preview was asked for or the rerun is off.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub preview_rerun: Option<String>,
}

fn send_to(listeners: &Mutex<Vec<Listener>>, event: &ChangeEvent) {
	for l in listeners.lock().expect("listeners").iter() {
		l(event);
	}
}

type Listener = Arc<dyn Fn(&ChangeEvent) + Send + Sync>;

struct Inner {
	project: Option<Project>,
	history: History,
	preview: Option<Preview>,
}

pub struct Studio {
	inner: Mutex<Inner>,
	pub(crate) backend: Box<dyn StudioBackend>,
	pub(crate) sessions: Mutex<crate::tui::Sessions>,
	pub(crate) renders: crate::realrender::Renders,
	pub(crate) builds: std::sync::Arc<crate::build_jobs::Builds>,
	listeners: Arc<Mutex<Vec<Listener>>>,
	/// A folder of the person's own templates, listed after the bundled ones.
	pub(crate) templates_dir: Mutex<Option<std::path::PathBuf>>,
	/// Staged-file jobs and where staged files came from (WP-STU-20).
	pub(crate) staging: crate::staging::StagingState,
	/// The dry run that follows edits (WP-STU-27).
	pub(crate) live: crate::live_preview::LivePreview,
}

#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct TargetInfo {
	pub full_id: String,
	pub id: String,
	pub renderer: String,
	pub theme: Option<String>,
	pub outputs: Vec<String>,
	pub components: Vec<String>,
}

#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ComponentInfo {
	pub id: String,
	pub name: String,
	pub required: bool,
	/// Whether the component starts ticked; `false` for an optional component the person ticks.
	pub default: bool,
	pub targets: Vec<String>,
	pub files: usize,
	/// The system folders the component installs into: `"windows"`, then `"system"`, each once.
	pub system_folders: Vec<String>,
}

#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ThemeInfo {
	pub id: String,
	pub name: String,
	pub renderers: Vec<String>,
}

#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct FlowInfo {
	pub id: String,
	pub steps: usize,
	pub errors: usize,
}

#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ProjectSummary {
	pub root: String,
	pub id: String,
	pub name: String,
	pub publisher: String,
	pub version: String,
	pub default_theme: Option<String>,
	pub targets: Vec<TargetInfo>,
	pub components: Vec<ComponentInfo>,
	pub themes: Vec<ThemeInfo>,
	pub flows: Vec<FlowInfo>,
	pub layouts: Vec<String>,
	pub scripts: Vec<String>,
}

#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct FlowView {
	pub flow: Flow,
	/// What is wrong with the flow, each with the step it concerns where there is one: the flow's
	/// own rules and the engine's checks of its conditions, hooks and built-in actions.
	pub errors: Vec<Problem>,
	/// The layout a page added now should start with: the first of the project's layouts that no
	/// step of any flow uses yet. `None` when every layout is in use, so the page shows the
	/// `page-without-layout` finding until one is chosen.
	#[ts(optional)]
	pub new_page_layout: Option<String>,
	/// The steps in the order a person walks them, for the Steps list.
	pub rows: Vec<crate::flow_edit::FlowRow>,
}

#[derive(Debug, Clone, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct HistoryView {
	pub entries: Vec<EntrySummary>,
	pub can_undo: bool,
	pub can_redo: bool,
}

impl Studio {
	pub fn new(backend: Box<dyn StudioBackend>) -> Self {
		Studio {
			inner: Mutex::new(Inner {
				project: None,
				history: History::default(),
				preview: None,
			}),
			backend,
			sessions: Mutex::new(crate::tui::Sessions::default()),
			renders: crate::realrender::Renders::default(),
			builds: Default::default(),
			listeners: Arc::default(),
			templates_dir: Mutex::new(None),
			staging: crate::staging::StagingState::default(),
			live: Default::default(),
		}
	}

	/// Registers a callback for every change; the Tauri shell forwards these to the UI.
	pub fn on_change(&self, f: impl Fn(&ChangeEvent) + Send + Sync + 'static) {
		self.listeners.lock().expect("listeners").push(Arc::new(f));
	}

	fn emit(&self, mut event: ChangeEvent) {
		// A new project forgets the target; any other change reruns the chosen one after a wait.
		event.preview_rerun = if event.kind == "open" {
			self.live.reset();
			None
		} else {
			self.live.changed()
		};
		send_to(&self.listeners, &event);
	}

	/// Tells every listener the staged files changed (D187). It names no document and asks for no rerun
	/// of the preview, so a copy that ends on a job can say so without the Studio itself.
	pub(crate) fn files_notifier(
		&self,
		label: &str,
		source: Source,
	) -> impl Fn() + Send + Sync + 'static {
		let listeners = Arc::clone(&self.listeners);
		let (can_undo, can_redo) = {
			let inner = self.inner.lock().expect("studio");
			(inner.history.can_undo(), inner.history.can_redo())
		};
		let label = label.to_owned();
		move || {
			send_to(
				&listeners,
				&ChangeEvent {
					kind: "files",
					doc: None,
					docs: Vec::new(),
					label: label.clone(),
					source,
					can_undo,
					can_redo,
					preview_rerun: None,
				},
			)
		}
	}

	pub(crate) fn with_project<T>(
		&self,
		f: impl FnOnce(&Project) -> Result<T, StudioError>,
	) -> Result<T, StudioError> {
		let inner = self.inner.lock().expect("studio");
		f(inner.project.as_ref().ok_or(StudioError::NoProject)?)
	}

	pub fn open(&self, path: &Path) -> Result<ProjectSummary, StudioError> {
		let project = Project::open(path)?;
		self.staging.reset();
		{
			let mut inner = self.inner.lock().expect("studio");
			inner.project = Some(project);
			inner.history.clear();
			inner.preview = None;
		}
		self.builds.clear();
		self.emit(ChangeEvent {
			kind: "open",
			doc: None,
			docs: Vec::new(),
			label: format!("Opened {}", path.display()),
			source: Source::Ui,
			can_undo: false,
			can_redo: false,
			preview_rerun: None,
		});
		self.project_summary()
	}

	pub fn is_open(&self) -> bool {
		self.inner.lock().expect("studio").project.is_some()
	}

	pub fn project_summary(&self) -> Result<ProjectSummary, StudioError> {
		self.with_project(|p| {
			let product = &p.installer.product;
			Ok(ProjectSummary {
				root: p.root.display().to_string(),
				id: product.id.clone(),
				name: product.name.clone(),
				publisher: product.publisher.clone(),
				version: match &product.version {
					li_model::project::VersionSource::Literal(v) => v.clone(),
					li_model::project::VersionSource::From { from } => format!("from {from}"),
				},
				default_theme: p.installer.defaults.theme.clone(),
				targets: target_infos(p),
				components: p
					.components
					.components
					.iter()
					.map(|c| ComponentInfo {
						id: c.id.clone(),
						name: c.name.clone(),
						required: c.required,
						default: c.default,
						targets: c.targets.clone(),
						files: c.files.len(),
						system_folders: system_folders(c),
					})
					.collect(),
				themes: p
					.themes
					.values()
					.map(|t| ThemeInfo {
						id: t.theme.id.clone(),
						name: t.theme.name.clone(),
						renderers: t.theme.renderers.clone(),
					})
					.collect(),
				flows: p
					.flows
					.values()
					.map(|f| FlowInfo {
						id: f.id.clone(),
						steps: f.steps.len(),
						errors: f.validate().len(),
					})
					.collect(),
				layouts: p.layouts.keys().cloned().collect(),
				scripts: p.scripts.keys().cloned().collect(),
			})
		})
	}

	/// Every layout in the order the flow shows them (`flow` defaults to `install`), with its file.
	pub fn list_layouts(
		&self,
		flow: Option<&str>,
	) -> Result<Vec<crate::layouts::LayoutEntry>, StudioError> {
		self.with_project(|p| Ok(crate::layouts::list_layouts(&p.layouts, &p.flows, flow)))
	}

	/// The binds a node of `kind` can take.
	pub fn list_binds(
		&self,
		kind: &str,
	) -> Result<Vec<crate::layouts::BindSuggestion>, StudioError> {
		self.with_project(|p| Ok(crate::layouts::list_binds(&p.layouts, kind)))
	}

	/// The node schema: every layout node kind, what it reads and what it accepts. It does not
	/// depend on the project, so it needs none open.
	pub fn get_node_schema(&self) -> li_model::NodeSchema {
		li_model::node_schema().clone()
	}

	/// The project's pictures or text files (`kind` is `picture` or `text`), for a node's `source`.
	pub fn list_pickable_files(
		&self,
		kind: &str,
	) -> Result<Vec<crate::inspector::PickableFile>, StudioError> {
		let kind = crate::inspector::FileKind::parse(kind)?;
		self.with_project(|p| Ok(crate::inspector::list_pickable_files(&p.root, kind)))
	}

	/// The pixel art an image can start from. It does not depend on the project.
	pub fn list_art_presets(&self) -> Vec<crate::inspector::ArtPreset> {
		crate::inspector::list_art_presets()
	}

	/// The colours a look offers. It does not depend on the project.
	pub fn list_swatches(&self, renderer: Option<&str>) -> Vec<crate::inspector::Swatch> {
		crate::inspector::list_swatches(renderer)
	}

	/// The `{placeholders}` a text may hold. It does not depend on the project.
	pub fn list_placeholders(&self) -> Vec<crate::inspector::PlaceholderInfo> {
		crate::inspector::list_placeholders()
	}

	/// Whether `value` is acceptable as the property `name` of a node of `kind`, drawn in `renderer`.
	pub fn check_prop(
		&self,
		kind: &str,
		name: &str,
		value: &serde_json::Value,
		renderer: Option<&str>,
	) -> Result<crate::inspector::PropCheck, StudioError> {
		self.with_project(|p| crate::inspector::check_prop(&p.root, kind, name, value, renderer))
	}

	pub fn list_targets(&self) -> Result<Vec<TargetInfo>, StudioError> {
		self.with_project(|p| Ok(target_infos(p)))
	}

	pub fn get_flow(&self, id: &str) -> Result<FlowView, StudioError> {
		self.with_project(|p| {
			let flow = p
				.flows
				.get(id)
				.ok_or_else(|| StudioError::NotFound(format!("flow `{id}`")))?;
			let mut errors = match self.backend.check(p) {
				Ok(all) => all
					.into_iter()
					.filter(|x| x.scope == format!("flow:{id}"))
					.collect(),
				// Without the engine the flow still gets its own rules.
				Err(_) => flow_problems(flow),
			};
			let mut seen = std::collections::BTreeSet::new();
			errors.retain(|x: &Problem| seen.insert((x.message.clone(), x.step.clone())));
			let new_page_layout = p
				.layouts
				.keys()
				.find(|id| {
					!p.flows.values().any(|f| {
						f.steps
							.iter()
							.any(|s| s.layout.as_deref() == Some(id.as_str()))
					})
				})
				.cloned();
			Ok(FlowView {
				flow: flow.clone(),
				errors,
				new_page_layout,
				rows: crate::flow_edit::walk_rows(flow),
			})
		})
	}

	/// The layout a target draws for the page `name`, and its stage: the theme's own, then the
	/// theme's `fallback` chain, then the shared layout (as the compiled and running installer do).
	pub fn get_layout_choice(
		&self,
		target: &str,
		name: &str,
	) -> Result<crate::layouts::LayoutChoice, StudioError> {
		self.with_project(|p| {
			let t = p
				.installer
				.targets
				.iter()
				.find(|t| t.full_id() == target)
				.or_else(|| p.installer.targets.iter().find(|t| t.id == target))
				.ok_or_else(|| StudioError::NotFound(format!("target `{target}`")))?;
			crate::layouts::choose_layout(&p.layouts, &p.themes, p.theme_for(t).as_deref(), name)
				.ok_or_else(|| StudioError::NotFound(format!("layout `{name}` for `{target}`")))
		})
	}

	pub fn get_layout(&self, id: &str, renderer: Option<&str>) -> Result<Layout, StudioError> {
		self.with_project(|p| {
			let layout = p
				.layouts
				.get(id)
				.ok_or_else(|| StudioError::NotFound(format!("layout `{id}`")))?;
			let mut out = layout.clone();
			if let Some(r) = renderer {
				out.root = resolve_for_renderer(&layout.root, r);
			}
			Ok(out)
		})
	}

	pub fn read_script(&self, path: &str) -> Result<String, StudioError> {
		self.with_project(|p| {
			p.scripts
				.get(path)
				.cloned()
				.ok_or_else(|| StudioError::NotFound(format!("script `{path}`")))
		})
	}

	/// Records and writes one change. Returns false, recording nothing, when the document is
	/// already as asked.
	pub(crate) fn apply(
		&self,
		key: DocKey,
		after: Option<Doc>,
		label: &str,
		source: Source,
	) -> Result<bool, StudioError> {
		self.apply_group(vec![(key, after)], label, source)
	}

	/// Records and writes changes to several documents as one history entry. A document already as
	/// asked is left out; with none left, nothing is recorded and the result is false. When a write
	/// fails, the ones before it are put back and nothing is recorded.
	pub(crate) fn apply_group(
		&self,
		changes: Vec<(DocKey, Option<Doc>)>,
		label: &str,
		source: Source,
	) -> Result<bool, StudioError> {
		let event = {
			let mut inner = self.inner.lock().expect("studio");
			let project = inner.project.as_mut().ok_or(StudioError::NoProject)?;
			let mut made: Vec<Change> = Vec::new();
			for (key, after) in changes {
				let before = project.get(&key);
				if before == after {
					continue;
				}
				if let Err(e) = project.put(&key, after.clone()) {
					for done in made.iter().rev() {
						// Best effort: the project was valid before this call.
						let _ = project.put(&done.key, done.before.clone());
					}
					return Err(e);
				}
				made.push(Change { key, before, after });
			}
			if made.is_empty() {
				return Ok(false);
			}
			let entry = Entry::new(label, source, made);
			let docs = entry.keys();
			inner.history.record(entry);
			inner.preview = None;
			ChangeEvent {
				kind: "edit",
				doc: docs.first().cloned(),
				docs,
				label: label.to_owned(),
				source,
				can_undo: inner.history.can_undo(),
				can_redo: inner.history.can_redo(),
				preview_rerun: None,
			}
		};
		self.emit(event);
		Ok(true)
	}

	/// Writes one document without a history entry, for a change too big to keep (a theme asset above
	/// the undo limit). The change event still goes out; what it left in the history is untouched.
	pub(crate) fn apply_unrecorded(
		&self,
		key: DocKey,
		after: Option<Doc>,
		label: &str,
		source: Source,
	) -> Result<(), StudioError> {
		let event = {
			let mut inner = self.inner.lock().expect("studio");
			let project = inner.project.as_mut().ok_or(StudioError::NoProject)?;
			project.put(&key, after)?;
			inner.preview = None;
			ChangeEvent {
				kind: "edit",
				doc: Some(key.clone()),
				docs: vec![key],
				label: label.to_owned(),
				source,
				can_undo: inner.history.can_undo(),
				can_redo: inner.history.can_redo(),
				preview_rerun: None,
			}
		};
		self.emit(event);
		Ok(())
	}

	pub fn set_flow(
		&self,
		id: &str,
		flow: Flow,
		label: &str,
		source: Source,
	) -> Result<FlowView, StudioError> {
		if flow.id != id {
			return Err(StudioError::invalid(
				"flow",
				"its id does not match the request",
			));
		}
		self.apply(
			DocKey::Flow(id.into()),
			Some(Doc::Flow(flow)),
			label,
			source,
		)?;
		self.get_flow(id)
	}

	pub fn patch_flow(
		&self,
		id: &str,
		patch: &Value,
		label: &str,
		source: Source,
	) -> Result<FlowView, StudioError> {
		let current = self.get_flow(id)?.flow;
		let mut value =
			serde_json::to_value(&current).map_err(|e| StudioError::invalid("flow", e))?;
		merge_patch(&mut value, patch);
		let flow: Flow =
			serde_json::from_value(value).map_err(|e| StudioError::invalid("flow patch", e))?;
		self.set_flow(id, flow, label, source)
	}

	pub fn set_layout(
		&self,
		id: &str,
		layout: Layout,
		label: &str,
		source: Source,
	) -> Result<Layout, StudioError> {
		if layout.id != id {
			return Err(StudioError::invalid(
				"layout",
				"its id does not match the request",
			));
		}
		self.apply(
			DocKey::Layout(id.into()),
			Some(Doc::Layout(layout)),
			label,
			source,
		)?;
		self.get_layout(id, None)
	}

	pub fn patch_layout(
		&self,
		id: &str,
		patch: &Value,
		label: &str,
		source: Source,
	) -> Result<Layout, StudioError> {
		let current = self.get_layout(id, None)?;
		let mut value =
			serde_json::to_value(&current).map_err(|e| StudioError::invalid("layout", e))?;
		merge_patch(&mut value, patch);
		let layout: Layout =
			serde_json::from_value(value).map_err(|e| StudioError::invalid("layout patch", e))?;
		self.set_layout(id, layout, label, source)
	}

	/// Replaces the node at `path` (child indexes from the root), or, with `renderer`, sets or
	/// removes that renderer's override of it.
	pub fn set_layout_node(
		&self,
		id: &str,
		path: &[usize],
		renderer: Option<&str>,
		node: Option<Node>,
		label: &str,
		source: Source,
	) -> Result<Layout, StudioError> {
		let mut layout = self.get_layout(id, None)?;
		let target = node_at_mut(&mut layout.root, path)
			.ok_or_else(|| StudioError::NotFound(format!("node {path:?} in layout `{id}`")))?;
		match (renderer, node) {
			(Some(r), Some(n)) => {
				target.overrides.insert(r.to_owned(), n);
			}
			(Some(r), None) => {
				target.overrides.remove(r);
			}
			(None, Some(n)) => {
				let overrides = std::mem::take(&mut target.overrides);
				*target = n;
				if target.overrides.is_empty() {
					target.overrides = overrides;
				}
			}
			(None, None) => {
				return Err(StudioError::invalid(
					"node",
					"a node is required without a renderer",
				));
			}
		}
		self.set_layout(id, layout, label, source)
	}

	pub fn write_script(
		&self,
		path: &str,
		source_text: &str,
		label: &str,
		source: Source,
	) -> Result<(), StudioError> {
		self.apply(
			DocKey::Script(path.into()),
			Some(Doc::Script(source_text.to_owned())),
			label,
			source,
		)?;
		Ok(())
	}

	pub fn test_script(
		&self,
		path: &str,
		source: Option<&str>,
		target: Option<&str>,
	) -> Result<ScriptReport, StudioError> {
		let inner = self.inner.lock().expect("studio");
		let project = inner.project.as_ref().ok_or(StudioError::NoProject)?;
		let text = match source {
			Some(s) => s.to_owned(),
			None => project
				.scripts
				.get(path)
				.cloned()
				.ok_or_else(|| StudioError::NotFound(format!("script `{path}`")))?,
		};
		self.backend
			.test_script(project, path, &text, target)
			.map_err(|e| StudioError::new(ErrorKind::Script, e))
	}

	/// Checks Lua source without running it: syntax errors, and warnings about capabilities,
	/// removed globals and what the retro subset lacks. Needs no project.
	pub fn check_script_syntax(&self, source: &str) -> Vec<crate::ScriptDiagnostic> {
		li_script::check::check(source)
	}

	pub fn run_preview(&self, target: &str) -> Result<Preview, StudioError> {
		let mut inner = self.inner.lock().expect("studio");
		let project = inner.project.as_ref().ok_or(StudioError::NoProject)?;
		let preview = self.backend.run_preview(project, target)?;
		inner.preview = Some(preview.clone());
		drop(inner);
		self.live.choose(target);
		Ok(preview)
	}

	/// A copy of the open project, so a long run need not hold the lock edits wait on.
	pub(crate) fn project_copy(&self) -> Result<Project, StudioError> {
		self.with_project(|p| Ok(p.clone()))
	}

	/// Keeps a rerun's preview as the held one, as `run_preview` does.
	pub(crate) fn keep_preview(&self, preview: Preview) {
		self.inner.lock().expect("studio").preview = Some(preview);
	}

	/// Walks the flow `flow` for `scenario` with the engine's own walker.
	pub fn walk_flow(
		&self,
		flow: &str,
		scenario: &crate::walk::Scenario,
	) -> Result<crate::walk::FlowWalk, StudioError> {
		self.with_project(|p| Ok(self.backend.walk_flow(p, flow, scenario)?))
	}

	/// Walks the flow `flow` for every target and lines the results up by step.
	pub fn compare_flow_targets(
		&self,
		flow: &str,
	) -> Result<crate::walk::FlowCompare, StudioError> {
		self.with_project(|p| Ok(self.backend.compare_flow_targets(p, flow)?))
	}

	/// The last preview, or `None` if none was run since the project last changed.
	pub fn get_preview(&self) -> Result<Option<Preview>, StudioError> {
		let inner = self.inner.lock().expect("studio");
		if inner.project.is_none() {
			return Err(StudioError::NoProject);
		}
		Ok(inner.preview.clone())
	}

	pub fn check_project(&self) -> Result<Vec<Problem>, StudioError> {
		self.with_project(|p| {
			let mut out = self.backend.check(p)?;
			out.extend(check_layouts(p));
			Ok(out)
		})
	}

	pub fn history(&self) -> HistoryView {
		let inner = self.inner.lock().expect("studio");
		HistoryView {
			entries: inner.history.summaries(),
			can_undo: inner.history.can_undo(),
			can_redo: inner.history.can_redo(),
		}
	}

	pub fn undo(&self, source: Source) -> Result<HistoryView, StudioError> {
		self.step(true, source)
	}

	pub fn redo(&self, source: Source) -> Result<HistoryView, StudioError> {
		self.step(false, source)
	}

	fn step(&self, undo: bool, source: Source) -> Result<HistoryView, StudioError> {
		let event = {
			let mut inner = self.inner.lock().expect("studio");
			if inner.project.is_none() {
				return Err(StudioError::NoProject);
			}
			let entry = if undo {
				inner.history.undo().cloned()
			} else {
				inner.history.redo().cloned()
			}
			.ok_or(StudioError::NothingTo(if undo { "undo" } else { "redo" }))?;
			let project = inner.project.as_mut().expect("checked above");
			// Undo restores the last change first, redo replays the first change first.
			let order: Vec<&Change> = if undo {
				entry.changes.iter().rev().collect()
			} else {
				entry.changes.iter().collect()
			};
			let mut result = Ok(());
			let mut done: Vec<&Change> = Vec::new();
			for change in order {
				let doc = if undo {
					change.before.clone()
				} else {
					change.after.clone()
				};
				match project.put(&change.key, doc) {
					Ok(()) => done.push(change),
					Err(e) => {
						result = Err(e);
						break;
					}
				}
			}
			if let Err(e) = result {
				// Put what was restored back and the cursor too, so history still matches the files.
				for change in done.iter().rev() {
					let doc = if undo {
						change.after.clone()
					} else {
						change.before.clone()
					};
					let _ = project.put(&change.key, doc);
				}
				if undo {
					inner.history.redo();
				} else {
					inner.history.undo();
				}
				return Err(e);
			}
			inner.preview = None;
			ChangeEvent {
				kind: if undo { "undo" } else { "redo" },
				doc: entry.first_key().cloned(),
				docs: entry.keys(),
				label: entry.label,
				source,
				can_undo: inner.history.can_undo(),
				can_redo: inner.history.can_redo(),
				preview_rerun: None,
			}
		};
		self.emit(event);
		Ok(self.history())
	}

	/// Runs every check the Studio knows without the backend, for callers that have no engine.
	pub fn local_check(&self) -> Result<Vec<Problem>, StudioError> {
		self.with_project(|p| {
			let mut out = check_project(p);
			out.extend(check_layouts(p));
			Ok(out)
		})
	}
}

/// The system folders a component's file rules install into, in a fixed order.
fn system_folders(c: &li_model::Component) -> Vec<String> {
	["windows", "system"]
		.into_iter()
		.filter(|name| {
			let prefix = format!("{{{name}}}");
			c.files.iter().any(|f| f.to.starts_with(&prefix))
		})
		.map(String::from)
		.collect()
}

fn target_infos(p: &Project) -> Vec<TargetInfo> {
	p.installer
		.targets
		.iter()
		.map(|t| TargetInfo {
			full_id: t.full_id(),
			id: t.id.clone(),
			renderer: t.renderer.clone(),
			theme: p.theme_for(t),
			outputs: t.outputs.clone(),
			components: p
				.components
				.components
				.iter()
				.filter(|c| c.applies_to(&t.id))
				.map(|c| c.id.clone())
				.collect(),
		})
		.collect()
}

#[cfg(test)]
pub(crate) mod testutil {
	use std::fs;
	use std::path::{Path, PathBuf};

	use super::Studio;
	use crate::mock::MockBackend;

	pub fn copy_dir(from: &Path, to: &Path) {
		fs::create_dir_all(to).unwrap();
		for e in fs::read_dir(from).unwrap() {
			let e = e.unwrap();
			let dest = to.join(e.file_name());
			if e.file_type().unwrap().is_dir() {
				copy_dir(&e.path(), &dest);
			} else {
				fs::copy(e.path(), dest).unwrap();
			}
		}
	}

	/// A studio open on a scratch copy of an example, so tests can write freely.
	pub fn open_example(name: &str) -> (tempfile::TempDir, Studio, PathBuf) {
		let src = Path::new(env!("CARGO_MANIFEST_DIR"))
			.join("../../examples")
			.join(name);
		let dir = tempfile::tempdir().unwrap();
		copy_dir(&src, dir.path());
		let studio = Studio::new(Box::new(MockBackend));
		studio.open(dir.path()).unwrap();
		let root = dir.path().join("installer");
		(dir, studio, root)
	}
}

#[cfg(test)]
mod tests {
	use std::fs;
	use std::sync::{Arc, Mutex};

	use serde_json::json;

	use super::testutil::open_example;
	use super::*;

	#[test]
	fn edits_write_files_and_undo_restores_them() {
		let (_d, s, root) = open_example("planboard");
		let path = root.join("flows/install.flow.json");
		let original = fs::read_to_string(&path).unwrap();
		let mut flow = s.get_flow("install").unwrap().flow;
		flow.steps.retain(|st| st.id != "licence");
		flow.steps[0].next = Some("folder".into());
		s.set_flow("install", flow, "Remove licence", Source::Ui)
			.unwrap();
		assert_ne!(fs::read_to_string(&path).unwrap(), original);
		assert!(!fs::read_to_string(&path).unwrap().contains("\"licence\""));

		s.undo(Source::Ui).unwrap();
		assert_eq!(fs::read_to_string(&path).unwrap(), original);
		let h = s.redo(Source::Ui).unwrap();
		assert!(!h.can_redo && h.can_undo);
		assert!(!fs::read_to_string(&path).unwrap().contains("\"licence\""));
	}

	#[test]
	fn ui_and_mcp_changes_share_one_history_and_events() {
		let (_d, s, _root) = open_example("neutral");
		let events = Arc::new(Mutex::new(Vec::new()));
		let sink = events.clone();
		s.on_change(move |e| {
			sink.lock()
				.unwrap()
				.push((e.kind, e.source, e.label.clone()))
		});

		s.write_script(
			"scripts/a.lua",
			"function detect(page) end\n",
			"UI edit",
			Source::Ui,
		)
		.unwrap();
		s.write_script(
			"scripts/a.lua",
			"function validate(page) return {} end\n",
			"Agent edit",
			Source::Mcp,
		)
		.unwrap();
		let labels: Vec<_> = s
			.history()
			.entries
			.iter()
			.map(|e| (e.label.clone(), e.source))
			.collect();
		assert_eq!(
			labels,
			[
				("UI edit".into(), Source::Ui),
				("Agent edit".into(), Source::Mcp)
			]
		);
		// A person can undo the agent's change.
		s.undo(Source::Ui).unwrap();
		assert_eq!(
			s.read_script("scripts/a.lua").unwrap(),
			"function detect(page) end\n"
		);
		s.undo(Source::Ui).unwrap();
		assert!(s.read_script("scripts/a.lua").is_err());

		let seen = events.lock().unwrap();
		let kinds: Vec<_> = seen.iter().map(|e| (e.0, e.1)).collect();
		assert_eq!(
			kinds,
			[
				("edit", Source::Ui),
				("edit", Source::Mcp),
				("undo", Source::Ui),
				("undo", Source::Ui)
			]
		);
	}

	#[test]
	fn undoing_a_created_script_removes_the_file() {
		let (_d, s, root) = open_example("neutral");
		s.write_script("scripts/new.lua", "-- x\n", "Add", Source::Ui)
			.unwrap();
		assert!(root.join("scripts/new.lua").exists());
		s.undo(Source::Ui).unwrap();
		assert!(!root.join("scripts/new.lua").exists());
	}

	#[test]
	fn no_op_edits_record_nothing() {
		let (_d, s, _r) = open_example("neutral");
		let flow = s.get_flow("install").unwrap().flow;
		s.set_flow("install", flow, "Same", Source::Ui).unwrap();
		assert!(s.history().entries.is_empty());
		assert!(matches!(
			s.undo(Source::Ui),
			Err(StudioError::NothingTo("undo"))
		));
	}

	#[test]
	fn invalid_flows_are_saved_and_reported() {
		let (_d, s, _r) = open_example("neutral");
		let view = s
			.patch_flow("install", &json!({"steps": []}), "Empty", Source::Mcp)
			.unwrap();
		assert_eq!(view.errors.len(), 1);
		assert!(view.errors[0].message.contains("no steps"));
	}

	#[test]
	fn rejects_mismatched_ids_and_unsafe_paths() {
		let (_d, s, _r) = open_example("neutral");
		let flow = s.get_flow("install").unwrap().flow;
		assert!(s.set_flow("update", flow, "x", Source::Ui).is_err());
		assert!(
			s.write_script("scripts/../evil.lua", "x", "x", Source::Mcp)
				.is_err()
		);
	}

	#[test]
	fn layout_overrides_can_be_set_and_cleared_for_one_renderer() {
		let (_d, s, root) = open_example("neutral");
		let retro = s.get_layout("welcome", Some("tui")).unwrap();
		assert_eq!(retro.root.kind, "window");
		let node = Node {
			kind: "dialog".into(),
			bind: None,
			props: Default::default(),
			children: vec![],
			overrides: Default::default(),
		};
		s.set_layout_node(
			"welcome",
			&[],
			Some("web"),
			Some(node),
			"Web override",
			Source::Ui,
		)
		.unwrap();
		assert_eq!(
			s.get_layout("welcome", Some("web")).unwrap().root.kind,
			"dialog"
		);
		assert_eq!(
			s.get_layout("welcome", Some("canvas")).unwrap().root.kind,
			"window"
		);
		assert!(
			fs::read_to_string(root.join("layouts/welcome.layout.json"))
				.unwrap()
				.contains("\"web\"")
		);
		s.set_layout_node("welcome", &[], Some("web"), None, "Clear", Source::Ui)
			.unwrap();
		assert_eq!(
			s.get_layout("welcome", Some("web")).unwrap().root.kind,
			"window"
		);
		assert!(
			s.set_layout_node("welcome", &[9, 9], None, None, "x", Source::Ui)
				.is_err()
		);
	}

	#[test]
	fn a_themes_own_layout_is_listed_and_saved_in_its_theme_folder() {
		let (_d, s, root) = open_example("lt-fizz");
		let ids = s.project_summary().unwrap().layouts;
		assert!(ids.contains(&"fizz-win95/welcome".to_owned()));
		assert!(ids.contains(&"welcome".to_owned()));
		let mut layout = s.get_layout("fizz-win95/welcome", None).unwrap();
		layout.root.props.insert("title".into(), "Edited".into());
		s.set_layout("fizz-win95/welcome", layout, "Edit", Source::Ui)
			.unwrap();
		let file =
			fs::read_to_string(root.join("themes/fizz-win95/layouts/welcome.layout.json")).unwrap();
		assert!(file.contains("Edited") && file.contains("\"id\": \"welcome\""));
	}

	#[test]
	fn preview_is_dropped_when_the_project_changes() {
		let (_d, s, _r) = open_example("lt-fizz");
		s.run_preview("dos-x86:tui-retro").unwrap();
		assert!(s.get_preview().unwrap().is_some());
		s.write_script("scripts/a.lua", "-- x\n", "Edit", Source::Ui)
			.unwrap();
		assert!(s.get_preview().unwrap().is_none());
	}

	#[test]
	fn summary_lists_targets_with_their_components() {
		let (_d, s, _r) = open_example("lt-fizz");
		let sum = s.project_summary().unwrap();
		let dos = sum.targets.iter().find(|t| t.id == "dos-x86").unwrap();
		assert!(dos.components.contains(&"sound".to_string()));
		let win = sum
			.targets
			.iter()
			.find(|t| t.id == "windows-x86_64")
			.unwrap();
		assert!(!win.components.contains(&"sound".to_string()));
		assert_eq!(sum.flows.len(), 5);
	}

	#[test]
	fn a_component_reports_the_system_folders_it_installs_into() {
		let (_d, s, _r) = open_example("lt-fizz");
		let sum = s.project_summary().unwrap();
		let saver = sum
			.components
			.iter()
			.find(|c| c.id == "screensaver")
			.unwrap();
		assert_eq!(saver.system_folders, vec!["windows".to_string()]);
		let game = sum.components.iter().find(|c| c.id == "game").unwrap();
		assert!(game.system_folders.is_empty());
	}

	/// A backend that always fails, to reach the errors the mock never raises.
	struct Failing;

	impl crate::StudioBackend for Failing {
		fn check(&self, _: &Project) -> Result<Vec<Problem>, crate::BackendError> {
			Err(crate::BackendError("the engine stopped".into()))
		}
		fn run_preview(&self, _: &Project, _: &str) -> Result<Preview, crate::BackendError> {
			Err(crate::BackendError("the engine stopped".into()))
		}
		fn test_script(
			&self,
			_: &Project,
			_: &str,
			_: &str,
			_: Option<&str>,
		) -> Result<ScriptReport, crate::BackendError> {
			Err(crate::BackendError("the sandbox would not start".into()))
		}
	}

	fn kind<T>(r: Result<T, StudioError>) -> (ErrorKind, String) {
		let e = r.err().expect("the call should fail");
		let p = e.payload();
		(p.kind, p.message)
	}

	#[test]
	fn each_kind_of_failure_reaches_the_caller_with_its_kind() {
		let none = Studio::new(Box::new(crate::MockBackend));
		assert_eq!(kind(none.project_summary()).0, ErrorKind::Project);
		assert_eq!(
			kind(none.open(Path::new("/no/such/project"))).0,
			ErrorKind::NotFound
		);

		let (dir, s, root) = open_example("neutral");
		assert_eq!(kind(s.get_flow("nope")).0, ErrorKind::NotFound);
		assert_eq!(kind(s.undo(Source::Ui)).0, ErrorKind::Project);
		let flow = s.get_flow("install").unwrap().flow;
		assert_eq!(
			kind(s.set_flow("other", flow, "Edit", Source::Ui)).0,
			ErrorKind::InvalidInput
		);
		assert_eq!(
			kind(s.write_script("../escape.lua", "x", "Edit", Source::Ui)).0,
			ErrorKind::InvalidInput
		);
		assert_eq!(kind(s.run_preview("nowhere:tui")).0, ErrorKind::Backend);

		// A file where a folder is needed makes the write fail.
		let scripts = root.join("scripts");
		std::fs::create_dir_all(&scripts).unwrap();
		std::fs::write(scripts.join("blocker"), "x").unwrap();
		assert_eq!(
			kind(s.write_script("scripts/blocker/a.lua", "-- x\n", "Edit", Source::Ui)).0,
			ErrorKind::Io
		);

		let failing = Studio::new(Box::new(Failing));
		failing.open(&root).unwrap();
		let (k, message) = kind(failing.test_script("scripts/a.lua", Some("x"), None));
		assert_eq!(
			(k, message.as_str()),
			(ErrorKind::Script, "the sandbox would not start")
		);
		assert_eq!(kind(failing.check_project()).0, ErrorKind::Backend);
		drop(dir);
	}

	#[test]
	fn calls_fail_cleanly_without_a_project() {
		let s = Studio::new(Box::new(crate::MockBackend));
		assert!(matches!(s.project_summary(), Err(StudioError::NoProject)));
		assert!(matches!(s.undo(Source::Ui), Err(StudioError::NoProject)));
	}
}
