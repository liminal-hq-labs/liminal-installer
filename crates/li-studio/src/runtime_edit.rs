// The runtime choice of a target: what each option offers, what runs where, and the edits that choose one.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The Studio's side of the runtime options (D226). `li-build`'s `runtime_options()` and
//! `runtime_matrix()` and its `check_runtime` are the one table of rules; this module reads them
//! for one target, swaps in the sizes of the runtime files it can find (D239), and writes the
//! choice into `installer.toml` with `toml_edit`, so comments and layout stay. Every edit is one
//! undo entry. The web view words the codes and numbers and holds no rule (D229 backend-first).
//!
//! A refusal carries a stable `code` (`runtime-placeholder`, `theme-cannot-draw`,
//! `outputs-not-built`, `fallback-cycle`, and so on). A failed command words it as
//! `code: message`; [`Studio::check_runtime_field`] answers with the code and message as data.

use std::collections::BTreeSet;
use std::path::Path;

use li_build::catalogue::{makes_output, outputs_for};
use li_build::check::check_runtime;
use li_build::runtime::{
	FieldKind, FieldSpec, OptionStatus, OsRow, RuntimeOption, SizeKind, option_id_for,
	options_for_target_id, runtime_matrix, runtime_options, theme_supports_renderer,
};
use li_build::{Diagnostic, Severity};
use li_model::{InstallerFile, Look, Target};
use serde::{Deserialize, Serialize};
use toml_edit::{Item, Table, Value};

use crate::backend::{Problem, ProblemAt};
use crate::build_jobs::RuntimeKind;
use crate::components_edit::set_value;
use crate::engine::engine_project;
use crate::error::{ErrorKind, StudioError};
use crate::history::Source;
use crate::project::{Doc, DocKey, Project};
use crate::studio::Studio;
use crate::targets_edit::{
	add_target_text, find, index_of, installer_text, parse, strings, target_tables,
};

/// The codes of the runtime checks `liminst check` makes, which a target's runtime answer lists.
pub const RUNTIME_CODES: [&str; 9] = [
	"fallback-missing",
	"fallback-cycle",
	"fallback-family",
	"fallback-not-lower",
	"fallback-placeholder",
	"window-field-unused",
	"webview2-no-fallback",
	"runtime-outweighs-product",
	"canvas-theme-invalid",
];

/// The renderers that draw a modern window: they read `[target.window]` and may name a fallback.
fn is_windowed(renderer: &str) -> bool {
	matches!(renderer, "web" | "winui3" | "canvas")
}

/// Whether the project's classic Windows target can be a fallback of `t`: a modern window on Windows.
/// A Linux Lintel window has no classic Windows setup below it.
fn takes_classic_fallback(t: &Target) -> bool {
	is_windowed(&t.renderer) && li_build::catalogue::family_of(&t.id) == "windows"
}

/// A reason a change is not allowed, as a code and a sentence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct RuntimeRefusal {
	pub code: String,
	pub message: String,
}

fn refusal(code: &str, message: impl ToString) -> RuntimeRefusal {
	RuntimeRefusal {
		code: code.to_owned(),
		message: message.to_string(),
	}
}

fn refuse(code: &str, message: impl ToString) -> StudioError {
	StudioError::new(
		ErrorKind::InvalidInput,
		format!("{code}: {}", message.to_string()),
	)
}

/// One option as a target sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct RuntimeChoice {
	/// The option's facts; its size is measured when the runtime file was found.
	pub option: RuntimeOption,
	/// This is the option the target has chosen.
	pub selected: bool,
	/// Why choosing it is refused now, when it is.
	pub refusal: Option<RuntimeRefusal>,
	/// The project's themes that list the option's renderer.
	pub themes: Vec<String>,
}

/// A setting of the chosen option, resolved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct FieldValue {
	/// The table and key, such as `window.backdrop`.
	pub key: String,
	/// What is in force: the written value, else the default.
	pub value: String,
	/// The key is written in `installer.toml`.
	pub written: bool,
}

/// Whether a value would be accepted for a setting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct FieldCheck {
	pub ok: bool,
	pub refusal: Option<RuntimeRefusal>,
	/// Allowed, but `liminst check` would warn.
	pub warnings: Vec<RuntimeRefusal>,
}

/// Everything the Runtime screen shows for one target.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct TargetRuntime {
	/// `os-arch:renderer`.
	pub target: String,
	/// The option the renderer and look make; none for a renderer with no option.
	pub option: Option<String>,
	pub renderer: String,
	/// The theme in force: the target's own, else the project's default.
	pub theme: Option<String>,
	/// The chosen option's settings, in the order it reads them.
	pub fields: Vec<FieldValue>,
	/// The target's fallback, as `os-arch:renderer`.
	pub fallback: Option<String>,
	pub choices: Vec<RuntimeChoice>,
	/// What each kind of Windows shows.
	pub matrix: Vec<OsRow>,
	/// The project's targets `fallback` may name, from the same checks `liminst check` makes.
	pub fallback_candidates: Vec<String>,
	/// A classic fallback target can be added and linked in one step.
	pub can_add_classic_fallback: bool,
	/// The runtime checks that point at this target.
	pub problems: Vec<Problem>,
}

fn problem_of(t: &Target, d: &Diagnostic) -> Problem {
	let scope = format!("target:{}", t.full_id());
	let p = match d.severity {
		Severity::Error => Problem::error(scope, d.message.clone()),
		Severity::Warning => Problem::warning(scope, d.message.clone()),
	};
	p.with_code(d.code.clone()).with_at(ProblemAt {
		target: Some(t.id.clone()),
		..Default::default()
	})
}

/// The runtime findings for `t` in `eng`.
fn findings(eng: &li_engine::Project, t: &Target) -> Vec<Diagnostic> {
	let mut d = Vec::new();
	check_runtime(eng, &[t], &mut d);
	d
}

/// `eng` as it would be with `text` as its `installer.toml`.
fn engine_with(project: &Project, text: &str) -> Result<li_engine::Project, StudioError> {
	let mut eng = engine_project(project)?;
	eng.installer = toml::from_str::<InstallerFile>(text)
		.map_err(|e| crate::targets_edit::bad("installer.toml", e))?;
	Ok(eng)
}

fn theme_of<'a>(project: &'a Project, t: &'a Target) -> Option<&'a str> {
	t.theme
		.as_deref()
		.or(project.installer.defaults.theme.as_deref())
}

fn themes_listing(project: &Project, renderer: &str) -> Vec<String> {
	project
		.themes
		.values()
		.filter(|t| theme_supports_renderer(&t.theme, renderer))
		.map(|t| t.theme.id.clone())
		.collect()
}

/// Whether the theme in force can be drawn by `renderer` (`li_build::runtime::theme_supports_renderer`). A theme's `fallback` chain would draw something,
/// but only the look of a listed renderer is the one its author made, so that is what a choice
/// needs. No theme at all is fine: the project's shared layouts apply.
fn theme_draws(project: &Project, theme: Option<&str>, renderer: &str) -> bool {
	match theme.and_then(|id| project.themes.get(id)) {
		Some(t) => theme_supports_renderer(&t.theme, renderer),
		None => true,
	}
}

fn refusal_for(project: &Project, t: &Target, option: &RuntimeOption) -> Option<RuntimeRefusal> {
	if option.status == OptionStatus::Placeholder {
		return Some(refusal(
			"runtime-placeholder",
			format!("`{}` is a placeholder: nothing builds it yet", option.id),
		));
	}
	if option.renderer != t.renderer
		&& !theme_draws(project, theme_of(project, t), &option.renderer)
	{
		return Some(refusal(
			"theme-cannot-draw",
			format!(
				"theme `{}` does not list renderer `{}`; the themes that do are {}",
				theme_of(project, t).unwrap_or_default(),
				option.renderer,
				names(&themes_listing(project, &option.renderer))
			),
		));
	}
	None
}

fn names(items: &[String]) -> String {
	if items.is_empty() {
		"none".to_owned()
	} else {
		items
			.iter()
			.map(|i| format!("`{i}`"))
			.collect::<Vec<_>>()
			.join(", ")
	}
}

/// The value in force for a setting, from the target's model.
fn resolved(t: &Target, key: &str, default: &str) -> String {
	let window = t.window.unwrap_or_default();
	match key {
		"win32.look" => t.win32.unwrap_or_default().look.name().to_owned(),
		"win32.accent" => t.win32.unwrap_or_default().accent.name().to_owned(),
		"window.titlebar" => window.titlebar.name().to_owned(),
		"window.backdrop" => window.backdrop.name().to_owned(),
		"window.solid_when_unfocused" => window.solid_when_unfocused.to_string(),
		"window.accent" => window.accent.name().to_owned(),
		"window.webview2" => window.webview2_for(t.fallback.is_some()).name().to_owned(),
		_ => default.to_owned(),
	}
}

/// Whether `sub.key` is written for the target in the file text.
fn written_in(text: &str, t: &Target, key: &str) -> bool {
	let Some((sub, field)) = key.split_once('.') else {
		return false;
	};
	let Ok(mut doc) = parse(text) else {
		return false;
	};
	let Ok(at) = index_of(&mut doc, &t.id, &t.renderer) else {
		return false;
	};
	target_tables(&mut doc)
		.and_then(|tables| tables.get(at))
		.and_then(|table| table.get(sub))
		.and_then(Item::as_table_like)
		.is_some_and(|table| table.contains_key(field))
}

/// Sets `sub.key` in the target's table, or takes it out with `None`, and takes the sub-table out
/// when it is left empty. A table the file writes inline stays inline.
fn put_field(table: &mut Table, sub: &str, key: &str, value: Option<Value>) {
	match value {
		Some(mut value) => {
			if table.get(sub).and_then(Item::as_table_like).is_none() {
				let mut created = Table::new();
				created.decor_mut().set_prefix("\n");
				table.insert(sub, Item::Table(created));
			}
			let inner = table
				.get_mut(sub)
				.and_then(Item::as_table_like_mut)
				.expect("the sub-table was just made");
			if let Some(old) = inner.get(key).and_then(Item::as_value) {
				*value.decor_mut() = old.decor().clone();
			}
			inner.insert(key, Item::Value(value));
		}
		None => {
			let emptied = match table.get_mut(sub).and_then(Item::as_table_like_mut) {
				Some(inner) => {
					inner.remove(key);
					inner.is_empty()
				}
				None => false,
			};
			if emptied {
				table.remove(sub);
			}
		}
	}
}

fn target_table<'a>(
	doc: &'a mut toml_edit::DocumentMut,
	t: &Target,
) -> Result<&'a mut Table, StudioError> {
	let at = index_of(doc, &t.id, &t.renderer)?;
	Ok(target_tables(doc)
		.and_then(|tables| tables.get_mut(at))
		.expect("the index was just found"))
}

/// The text with `option` chosen for `before`. A change of renderer takes out the tables and
/// the fallback the new renderer does not read, so no setting is left that does nothing.
pub fn set_option_text(
	text: &str,
	before: &Target,
	option: &RuntimeOption,
	theme: Option<&str>,
	outputs: Option<&[String]>,
) -> Result<String, StudioError> {
	let mut doc = parse(text)?;
	let table = target_table(&mut doc, before)?;
	if option.renderer != before.renderer {
		set_value(table, "renderer", Value::from(option.renderer.as_str()));
		if !is_windowed(&option.renderer) {
			table.remove("window");
			table.remove("fallback");
		}
		if option.renderer != "win32-classic" {
			table.remove("win32");
		}
	}
	if option.renderer == "win32-classic" {
		let now = before.win32.map(|w| w.look).unwrap_or_default();
		let want = if option.id == "win32-classic" {
			Look::Classic
		} else if now == Look::Classic {
			option.look.unwrap_or(Look::Auto)
		} else {
			now
		};
		if want != now {
			let value = (want != Look::Classic).then(|| Value::from(want.name()));
			put_field(table, "win32", "look", value);
		}
	}
	if let Some(theme) = theme {
		set_value(table, "theme", Value::from(theme));
	}
	if let Some(outputs) = outputs {
		if outputs.is_empty() {
			table.remove("outputs");
		} else {
			set_value(table, "outputs", strings(outputs));
		}
	}
	Ok(doc.to_string())
}

/// The text with one setting written (`value` empty takes the key out).
pub fn set_field_text(
	text: &str,
	target: &Target,
	spec: &FieldSpec,
	value: &str,
) -> Result<String, StudioError> {
	let Some((sub, field)) = spec.key.split_once('.') else {
		return Err(refuse(
			"field-unknown",
			format!("`{}` is not a setting", spec.key),
		));
	};
	let mut doc = parse(text)?;
	let table = target_table(&mut doc, target)?;
	let written = (!value.is_empty()).then(|| match spec.kind {
		FieldKind::Bool => Value::from(value == "true"),
		FieldKind::Choice => Value::from(value),
	});
	put_field(table, sub, field, written);
	Ok(doc.to_string())
}

/// The text with the target's `fallback` set, or taken out.
pub fn set_fallback_text(
	text: &str,
	target: &Target,
	fallback: Option<&str>,
) -> Result<String, StudioError> {
	let mut doc = parse(text)?;
	let table = target_table(&mut doc, target)?;
	match fallback {
		Some(name) => set_value(table, "fallback", Value::from(name)),
		None => {
			table.remove("fallback");
		}
	}
	Ok(doc.to_string())
}

fn spec_for<'a>(option: &'a RuntimeOption, key: &str) -> Result<&'a FieldSpec, RuntimeRefusal> {
	option.fields.iter().find(|f| f.key == key).ok_or_else(|| {
		refusal(
			"field-unused",
			format!(
				"the `{}` option does not read `{key}`; it reads {}",
				option.id,
				names(
					&option
						.fields
						.iter()
						.map(|f| f.key.clone())
						.collect::<Vec<_>>()
				)
			),
		)
	})
}

fn option_of(t: &Target) -> Option<RuntimeOption> {
	let id = option_id_for(t)?;
	runtime_options().into_iter().find(|o| o.id == id)
}

/// Whether `value` suits the setting `key` of the option `t` has chosen. An empty value takes
/// the key out and is always allowed.
fn check_field(t: &Target, key: &str, value: &str) -> FieldCheck {
	let no = |r: RuntimeRefusal| FieldCheck {
		ok: false,
		refusal: Some(r),
		warnings: Vec::new(),
	};
	let Some(option) = option_of(t) else {
		return no(refusal(
			"field-unused",
			format!("the `{}` renderer has no runtime option", t.renderer),
		));
	};
	let spec = match spec_for(&option, key) {
		Ok(spec) => spec,
		Err(r) => return no(r),
	};
	if !value.is_empty() {
		match spec.kind {
			FieldKind::Choice if !spec.choices.iter().any(|c| c == value) => {
				return no(refusal(
					"value-invalid",
					format!(
						"`{value}` is not a value of `{key}`; the values are {}",
						names(&spec.choices)
					),
				));
			}
			FieldKind::Bool if value != "true" && value != "false" => {
				return no(refusal(
					"value-invalid",
					format!("`{value}` is not a value of `{key}`; it is `true` or `false`"),
				));
			}
			_ => {}
		}
	}
	let mut warnings = Vec::new();
	if key == "window.webview2" && value == "fallback" && t.fallback.is_none() {
		warnings.push(refusal(
			"webview2-no-fallback",
			"this target runs its fallback when WebView2 is missing, but names no fallback",
		));
	}
	FieldCheck {
		ok: true,
		refusal: None,
		warnings,
	}
}

fn classic_theme(project: &Project) -> Option<String> {
	let themes = themes_listing(project, "win32-classic");
	themes
		.iter()
		.find(|t| t.contains("classic"))
		.or(themes.first())
		.cloned()
}

/// A runtime found on disk, with its size read.
struct Measured {
	id: &'static str,
	/// The target id it is measured for, when the option carries a different file on each system.
	for_target: Option<&'static str>,
	bytes: u64,
	files: Option<u32>,
	source: String,
}

/// The target id whose Lintel window is the canvas runner built for this machine: a Linux target's,
/// when the Studio runs on 64-bit Linux.
fn host_canvas_target() -> Option<&'static str> {
	(cfg!(target_os = "linux") && cfg!(target_arch = "x86_64")).then_some("linux-x86_64")
}

impl Studio {
	/// The sizes of the runtime files a build would carry, found as a build finds them: DOS,
	/// Windows 3.1, Win32, the web runner, the WinUI 3 shell's folder and the canvas runner (the
	/// Windows program for a Windows target, this machine's for a target of this system).
	fn measured_sizes(&self) -> Vec<Measured> {
		let Ok(found) = self.get_build_runtimes() else {
			return Vec::new();
		};
		let mut out = Vec::new();
		for status in found.iter().filter(|s| s.found) {
			let (id, for_target) = match status.kind {
				RuntimeKind::Dos => ("dos-text", None),
				RuntimeKind::Win16 => ("win16", None),
				RuntimeKind::Win32 => ("win32-classic", None),
				RuntimeKind::WebRunner => ("web-native", None),
				RuntimeKind::WinuiShell => ("winui3", None),
				RuntimeKind::CanvasRunner => ("lintel", Some("windows-x86_64")),
				RuntimeKind::CanvasHostRunner => match host_canvas_target() {
					Some(target) => ("lintel", Some(target)),
					None => continue,
				},
				RuntimeKind::Engine => continue,
			};
			let Some(path) = status.path.as_deref() else {
				continue;
			};
			if status.kind == RuntimeKind::WinuiShell {
				// A folder: every file in it added up, as it is unpacked (the zip is not measured).
				if let Ok(folder) = li_build::runtimes::scan_winui_shell(Path::new(path)) {
					out.push(Measured {
						id,
						for_target,
						bytes: folder.bytes,
						files: Some(folder.files.len() as u32),
						source: format!("the shell folder, found at {path}"),
					});
				}
			} else if let Ok(meta) = std::fs::metadata(path) {
				let canvas = matches!(
					status.kind,
					RuntimeKind::CanvasRunner | RuntimeKind::CanvasHostRunner
				);
				out.push(Measured {
					id,
					for_target,
					bytes: meta.len(),
					// The canvas runner is one file, and says so.
					files: canvas.then_some(1),
					source: if canvas {
						format!("the canvas runner, found at {path}")
					} else {
						format!("the runtime file, found at {path}")
					},
				});
			}
		}
		out
	}

	fn choices_for(project: &Project, t: &Target, measured: &[Measured]) -> Vec<RuntimeChoice> {
		let selected = option_id_for(t);
		options_for_target_id(&t.id)
			.into_iter()
			.map(|mut option| {
				if let Some(m) = measured
					.iter()
					.find(|m| m.id == option.id && m.for_target.is_none_or(|id| id == t.id))
				{
					option.size.bytes = Some(m.bytes);
					option.size.files = m.files;
					option.size.compressed_bytes = None;
					option.size.kind = SizeKind::Measured;
					option.size.source = m.source.clone();
				}
				RuntimeChoice {
					selected: Some(option.id.as_str()) == selected,
					refusal: refusal_for(project, t, &option),
					themes: themes_listing(project, &option.renderer),
					option,
				}
			})
			.collect()
	}

	/// The options a target may choose, each with its measured or estimated size, and why one is
	/// refused now.
	pub fn list_runtime_options(&self, target: &str) -> Result<Vec<RuntimeChoice>, StudioError> {
		let measured = self.measured_sizes();
		self.with_project(|p| Ok(Self::choices_for(p, find(p, target)?, &measured)))
	}

	/// The runtime choice of a target: its settings, the options, what runs on each Windows, the
	/// fallbacks it may name and the runtime checks that point at it.
	pub fn get_target_runtime(&self, target: &str) -> Result<TargetRuntime, StudioError> {
		let measured = self.measured_sizes();
		self.with_project(|p| {
			let t = find(p, target)?;
			let eng = engine_project(p)?;
			let text = installer_text(p);
			let option = option_of(t);
			let fields = option
				.as_ref()
				.map(|o| {
					o.fields
						.iter()
						.map(|f| FieldValue {
							key: f.key.clone(),
							value: resolved(t, &f.key, &f.default),
							written: written_in(&text, t, &f.key),
						})
						.collect()
				})
				.unwrap_or_default();
			let mut probe = eng.clone();
			let at = probe
				.installer
				.targets
				.iter()
				.position(|x| x.full_id() == t.full_id())
				.ok_or_else(|| StudioError::NotFound(format!("target `{}`", t.full_id())))?;
			let mut candidates = Vec::new();
			for other in &eng.installer.targets {
				if other.full_id() == t.full_id() {
					continue;
				}
				probe.installer.targets[at].fallback = Some(other.full_id());
				let bad = findings(&probe, &probe.installer.targets[at].clone())
					.iter()
					.any(|d| d.severity == Severity::Error && d.code.starts_with("fallback-"));
				if !bad {
					candidates.push(other.full_id());
				}
			}
			Ok(TargetRuntime {
				target: t.full_id(),
				option: option_id_for(t).map(str::to_owned),
				renderer: t.renderer.clone(),
				theme: theme_of(p, t).map(str::to_owned),
				fields,
				fallback: t.fallback.clone(),
				choices: Self::choices_for(p, t, &measured),
				matrix: runtime_matrix(&eng, t),
				fallback_candidates: candidates,
				can_add_classic_fallback: takes_classic_fallback(t)
					&& t.fallback.is_none()
					&& classic_theme(p).is_some(),
				problems: findings(&eng, t)
					.iter()
					.filter(|d| RUNTIME_CODES.contains(&d.code.as_str()))
					.map(|d| problem_of(t, d))
					.collect(),
			})
		})
	}

	/// Chooses `option` for the target: writes its renderer and look, and, when the renderer
	/// changes, the `theme` and `outputs` that suit it (the target's own are kept when they do).
	/// One undoable change.
	pub fn set_target_runtime(
		&self,
		target: &str,
		option: &str,
		theme: Option<&str>,
		outputs: Option<&[String]>,
		label: &str,
		source: Source,
	) -> Result<TargetRuntime, StudioError> {
		let (text, full) = self.with_project(|p| {
			let before = find(p, target)?;
			let chosen = runtime_options()
				.into_iter()
				.find(|o| o.id == option)
				.ok_or_else(|| {
					refuse(
						"unknown-option",
						format!(
							"`{option}` is not a runtime option; the options are {}",
							names(
								&runtime_options()
									.iter()
									.map(|o| o.id.clone())
									.collect::<Vec<_>>()
							)
						),
					)
				})?;
			if !chosen.target_ids.contains(&before.id) {
				return Err(refuse(
					"option-not-for-target",
					format!("`{option}` cannot be chosen for a `{}` target", before.id),
				));
			}
			if chosen.status == OptionStatus::Placeholder {
				return Err(refuse(
					"runtime-placeholder",
					format!("`{option}` is a placeholder: nothing builds it yet"),
				));
			}
			if let Some(theme) = theme
				&& !p.themes.contains_key(theme)
			{
				return Err(refuse(
					"unknown-theme",
					format!("theme `{theme}` is not in this project"),
				));
			}
			let mut after = before.clone();
			after.renderer = chosen.renderer.clone();
			if chosen.renderer != before.renderer {
				let in_force = theme.or_else(|| theme_of(p, before));
				if !theme_draws(p, in_force, &chosen.renderer) {
					return Err(refuse(
						"theme-cannot-draw",
						format!(
							"theme `{}` does not list renderer `{}`; choose one of {} as the target's theme",
							in_force.unwrap_or_default(),
							chosen.renderer,
							names(&themes_listing(p, &chosen.renderer))
						),
					));
				}
				if p.installer
					.targets
					.iter()
					.any(|t| t.full_id() == after.full_id())
				{
					return Err(refuse(
						"target-exists",
						format!("the project already has a target `{}`", after.full_id()),
					));
				}
				if let Some(user) = p
					.installer
					.targets
					.iter()
					.find(|t| t.fallback.as_deref() == Some(before.full_id().as_str()))
				{
					return Err(refuse(
						"fallback-in-use",
						format!(
							"target `{}` names this target as its fallback; change that first",
							user.full_id()
						),
					));
				}
				let wanted = outputs
					.map(<[String]>::to_vec)
					.unwrap_or(before.outputs.clone());
				let unbuilt: Vec<String> = wanted
					.iter()
					.filter(|o| !makes_output(&after, o))
					.cloned()
					.collect();
				if !unbuilt.is_empty() {
					return Err(refuse(
						"outputs-not-built",
						format!(
							"a `{}` target does not build {}; the outputs it builds are {}",
							after.renderer,
							names(&unbuilt),
							outputs_for(&after)
								.iter()
								.map(|o| format!("`{}`", o.name))
								.collect::<Vec<_>>()
								.join(", ")
						),
					));
				}
			}
			let text = set_option_text(&installer_text(p), before, &chosen, theme, outputs)?;
			Ok((text, after.full_id()))
		})?;
		self.apply(DocKey::Installer, Some(Doc::Installer(text)), label, source)?;
		self.get_target_runtime(&full)
	}

	/// Whether `value` suits the setting `key` of the target's chosen option, as data. An empty
	/// value means "take the key out".
	pub fn check_runtime_field(
		&self,
		target: &str,
		key: &str,
		value: &str,
	) -> Result<FieldCheck, StudioError> {
		self.with_project(|p| Ok(check_field(find(p, target)?, key, value)))
	}

	/// Writes one setting of the target's chosen option (`win32.look`, `window.backdrop`, ...);
	/// an empty `value` takes the key out. One undoable change.
	pub fn set_target_runtime_field(
		&self,
		target: &str,
		key: &str,
		value: &str,
		label: &str,
		source: Source,
	) -> Result<TargetRuntime, StudioError> {
		let (text, full) = self.with_project(|p| {
			let t = find(p, target)?;
			let checked = check_field(t, key, value);
			if let Some(r) = checked.refusal {
				return Err(refuse(&r.code, r.message));
			}
			let option = option_of(t).expect("a checked field belongs to an option");
			let spec = spec_for(&option, key).map_err(|r| refuse(&r.code, r.message))?;
			let text = set_field_text(&installer_text(p), t, spec, value)?;
			// A look written on a `win32-classic` target may change which option it is.
			let mut after = t.clone();
			if let Ok(eng) = engine_with(p, &text)
				&& let Some(x) = eng
					.installer
					.targets
					.iter()
					.find(|x| x.full_id() == t.full_id())
			{
				after = x.clone();
			}
			Ok((text, after.full_id()))
		})?;
		self.apply(DocKey::Installer, Some(Doc::Installer(text)), label, source)?;
		self.get_target_runtime(&full)
	}

	/// Names the target's fallback (`os-arch:renderer`), or takes it out with `None`. The same
	/// checks `liminst check` makes refuse a missing, circular, other-family, not-lower or
	/// placeholder fallback. One undoable change.
	pub fn set_target_fallback(
		&self,
		target: &str,
		fallback: Option<&str>,
		label: &str,
		source: Source,
	) -> Result<TargetRuntime, StudioError> {
		let (text, full) = self.with_project(|p| {
			let t = find(p, target)?;
			let text =
				set_fallback_text(&installer_text(p), t, fallback.filter(|f| !f.is_empty()))?;
			refuse_fallback_errors(p, &text, t)?;
			Ok((text, t.full_id()))
		})?;
		self.apply(DocKey::Installer, Some(Doc::Installer(text)), label, source)?;
		self.get_target_runtime(&full)
	}

	/// Adds the project's classic target (`windows-x86:win32-classic`, with its classic theme
	/// and a `zip`) when it has none, and links it as the target's fallback, as one undoable
	/// change. A target that already has a fallback, or one that is not a web, WinUI 3 or Lintel
	/// window on Windows, is refused.
	pub fn add_classic_fallback(
		&self,
		target: &str,
		label: &str,
		source: Source,
	) -> Result<TargetRuntime, StudioError> {
		let (text, full) = self.with_project(|p| {
			let t = find(p, target)?;
			if !is_windowed(&t.renderer) {
				return Err(refuse(
					"fallback-needs-window",
					format!(
						"only a `web`, `winui3` or `canvas` target has a fallback; this one is `{}`",
						t.renderer
					),
				));
			}
			if !takes_classic_fallback(t) {
				return Err(refuse(
					"fallback-family",
					format!(
						"the classic Windows setup cannot be the fallback of a `{}` target",
						t.id
					),
				));
			}
			if let Some(existing) = &t.fallback {
				return Err(refuse(
					"fallback-already-set",
					format!(
						"target `{}` already falls back to `{existing}`",
						t.full_id()
					),
				));
			}
			let classic = "windows-x86:win32-classic";
			let mut text = installer_text(p);
			if !p.installer.targets.iter().any(|x| x.full_id() == classic) {
				let theme = classic_theme(p).ok_or_else(|| {
					refuse(
						"no-classic-theme",
						"no theme in this project lists the `win32-classic` renderer",
					)
				})?;
				let mut fresh = Target::new("windows-x86", "win32-classic");
				fresh.theme = Some(theme);
				fresh.outputs = vec!["zip".to_owned()];
				text = add_target_text(&text, &fresh)?;
			}
			text = set_fallback_text(&text, t, Some(classic))?;
			refuse_fallback_errors(p, &text, t)?;
			Ok((text, t.full_id()))
		})?;
		self.apply(DocKey::Installer, Some(Doc::Installer(text)), label, source)?;
		self.get_target_runtime(&full)
	}
}

/// Refuses `text` when the fallback checks find an error for `t` in it.
fn refuse_fallback_errors(project: &Project, text: &str, t: &Target) -> Result<(), StudioError> {
	let eng = engine_with(project, text)?;
	let Some(after) = eng
		.installer
		.targets
		.iter()
		.find(|x| x.full_id() == t.full_id())
	else {
		return Ok(());
	};
	let errors: BTreeSet<(String, String)> = findings(&eng, after)
		.into_iter()
		.filter(|d| d.severity == Severity::Error && d.code.starts_with("fallback-"))
		.map(|d| (d.code, d.message))
		.collect();
	match errors.into_iter().next() {
		Some((code, message)) => Err(refuse(&code, message)),
		None => Ok(()),
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::studio::testutil::open_example;
	use serde_json::json;

	const WEB: &str = "windows-x86_64:web";
	const CLASSIC: &str = "windows-x86:win32-classic";

	fn read(root: &std::path::Path) -> String {
		std::fs::read_to_string(root.join("installer.toml")).unwrap()
	}

	fn codes(r: &TargetRuntime) -> Vec<&str> {
		r.problems
			.iter()
			.filter_map(|p| p.code.as_deref())
			.collect()
	}

	fn refused(e: StudioError) -> String {
		e.to_string()
	}

	#[test]
	fn a_target_lists_the_options_its_id_allows_and_marks_its_own() {
		let (_d, s, _root) = open_example("lt-fizz");
		let web = s.list_runtime_options(WEB).unwrap();
		let ids: Vec<&str> = web.iter().map(|c| c.option.id.as_str()).collect();
		assert_eq!(
			ids,
			[
				"win32-classic",
				"win32-modern",
				"web-native",
				"winui3",
				"lintel"
			]
		);
		let chosen: Vec<&str> = web
			.iter()
			.filter(|c| c.selected)
			.map(|c| c.option.id.as_str())
			.collect();
		assert_eq!(chosen, ["web-native"]);
		let lintel = web.iter().find(|c| c.option.id == "lintel").unwrap();
		assert_eq!(lintel.refusal, None);
		let classic = s.list_runtime_options(CLASSIC).unwrap();
		assert_eq!(classic.len(), 2);
		assert!(classic[0].selected);
	}

	#[test]
	fn the_runtime_answer_carries_settings_matrix_fallbacks_and_checks() {
		let (_d, s, _root) = open_example("lt-fizz");
		let r = s.get_target_runtime(WEB).unwrap();
		assert_eq!(r.option.as_deref(), Some("web-native"));
		let backdrop = r
			.fields
			.iter()
			.find(|f| f.key == "window.backdrop")
			.unwrap();
		assert_eq!((backdrop.value.as_str(), backdrop.written), ("mica", false));
		let webview2 = r
			.fields
			.iter()
			.find(|f| f.key == "window.webview2")
			.unwrap();
		assert_eq!(webview2.value, "bootstrap");
		assert_eq!(r.matrix.len(), 9);
		assert!(r.fallback_candidates.contains(&CLASSIC.to_owned()));
		assert!(!r.fallback_candidates.contains(&WEB.to_owned()));
		assert!(r.can_add_classic_fallback);
		let classic = s.get_target_runtime(CLASSIC).unwrap();
		assert_eq!(classic.option.as_deref(), Some("win32-classic"));
		assert!(!classic.can_add_classic_fallback);
		assert!(classic.fallback_candidates.is_empty());
	}

	#[test]
	fn a_setting_is_written_in_a_new_table_and_the_file_keeps_its_comments() {
		let (_d, s, root) = open_example("lt-fizz");
		let before = read(&root);
		let r = s
			.set_target_runtime_field(WEB, "window.backdrop", "acrylic", "Backdrop", Source::Ui)
			.unwrap();
		let after = read(&root);
		assert!(
			after.contains("[target.window]\nbackdrop = \"acrylic\"\n"),
			"{after}"
		);
		let removed: Vec<&str> = before.lines().filter(|l| !after.contains(l)).collect();
		assert!(removed.is_empty(), "{removed:?}");
		let field = r
			.fields
			.iter()
			.find(|f| f.key == "window.backdrop")
			.unwrap();
		assert_eq!((field.value.as_str(), field.written), ("acrylic", true));
		s.undo(Source::Ui).unwrap();
		assert_eq!(read(&root), before);
		s.redo(Source::Ui).unwrap();
		assert_eq!(read(&root), after);
	}

	#[test]
	fn an_empty_value_takes_the_key_and_its_empty_table_out() {
		let (_d, s, root) = open_example("lt-fizz");
		let before = read(&root);
		s.set_target_runtime_field(WEB, "window.titlebar", "custom", "Bar", Source::Ui)
			.unwrap();
		s.set_target_runtime_field(WEB, "window.titlebar", "", "Bar", Source::Ui)
			.unwrap();
		assert_eq!(read(&root), before);
	}

	#[test]
	fn the_look_setting_moves_a_classic_target_between_options() {
		let (_d, s, root) = open_example("lt-fizz");
		let r = s
			.set_target_runtime_field(CLASSIC, "win32.look", "auto", "Look", Source::Ui)
			.unwrap();
		assert_eq!(r.option.as_deref(), Some("win32-modern"));
		assert!(read(&root).contains("[target.win32]\nlook = \"auto\""));
		let r = s
			.set_target_runtime(CLASSIC, "win32-classic", None, None, "Classic", Source::Ui)
			.unwrap();
		assert_eq!(r.option.as_deref(), Some("win32-classic"));
		assert!(!read(&root).contains("target.win32"), "{}", read(&root));
	}

	#[test]
	fn a_bad_setting_is_refused_with_a_code_and_check_says_the_same() {
		let (_d, s, root) = open_example("lt-fizz");
		let before = read(&root);
		for (key, value, code) in [
			("window.backdrop", "glass", "value-invalid"),
			("window.solid_when_unfocused", "yes", "value-invalid"),
			("win32.look", "auto", "field-unused"),
			("window.nothing", "x", "field-unused"),
		] {
			let check = s.check_runtime_field(WEB, key, value).unwrap();
			assert!(!check.ok);
			assert_eq!(check.refusal.unwrap().code, code, "{key}");
			let e = s
				.set_target_runtime_field(WEB, key, value, "x", Source::Ui)
				.unwrap_err();
			assert!(refused(e).starts_with(&format!("{code}: ")), "{key}");
		}
		assert!(
			s.check_runtime_field(WEB, "window.backdrop", "none")
				.unwrap()
				.ok
		);
		let warn = s
			.check_runtime_field(WEB, "window.webview2", "fallback")
			.unwrap();
		assert!(warn.ok && warn.warnings[0].code == "webview2-no-fallback");
		assert_eq!(read(&root), before);
	}

	#[test]
	fn changing_the_renderer_checks_theme_outputs_and_dependants() {
		let (_d, s, root) = open_example("lt-fizz");
		let before = read(&root);
		// fizz-modern does not list win32-classic.
		let e = s
			.set_target_runtime(WEB, "win32-modern", None, None, "x", Source::Ui)
			.unwrap_err();
		assert!(refused(e).starts_with("theme-cannot-draw: "));
		// The win32 target of the same id already exists.
		let e = s
			.set_target_runtime(
				WEB,
				"win32-classic",
				Some("fizz-win95"),
				None,
				"x",
				Source::Ui,
			)
			.unwrap_err();
		assert!(refused(e).starts_with("target-exists: "));
		let e = s
			.set_target_runtime(CLASSIC, "web-native", None, None, "x", Source::Ui)
			.unwrap_err();
		assert!(refused(e).starts_with("option-not-for-target: "));
		let e = s
			.set_target_runtime(WEB, "unheard-of", None, None, "x", Source::Ui)
			.unwrap_err();
		assert!(refused(e).starts_with("unknown-option: "));
		assert_eq!(read(&root), before);
		// A fallback names the classic target, so it may not change renderer.
		s.set_target_fallback(WEB, Some(CLASSIC), "Fallback", Source::Ui)
			.unwrap();
		let e = s
			.set_target_runtime(CLASSIC, "win32-modern", None, None, "x", Source::Ui)
			.map(|_| ());
		assert!(e.is_ok(), "the same renderer keeps its name");
	}

	#[test]
	fn lintel_is_chosen_like_any_other_option() {
		let (_d, s, root) = open_example("lt-fizz");
		let r = s
			.set_target_runtime(WEB, "lintel", None, Some(&[]), "Lintel", Source::Ui)
			.unwrap();
		assert_eq!(r.target, "windows-x86_64:canvas");
		assert_eq!(r.option.as_deref(), Some("lintel"));
		assert!(read(&root).contains("renderer = \"canvas\""));
	}

	#[test]
	fn a_renderer_change_is_one_undo_entry_that_takes_the_unread_tables_out() {
		let (_d, s, root) = open_example("lt-fizz");
		s.remove_target("windows-x86_64:win32-classic", "Remove", Source::Ui)
			.unwrap();
		s.set_target_runtime_field(WEB, "window.backdrop", "none", "Backdrop", Source::Ui)
			.unwrap();
		let before = read(&root);
		let entries = s.history().entries.len();
		let r = s
			.set_target_runtime(
				WEB,
				"win32-modern",
				Some("fizz-win95"),
				Some(&["msix".to_owned()]),
				"Classic",
				Source::Ui,
			)
			.unwrap();
		assert_eq!(r.target, "windows-x86_64:win32-classic");
		assert_eq!(r.option.as_deref(), Some("win32-modern"));
		let text = read(&root);
		assert!(text.contains("[target.win32]\nlook = \"auto\""), "{text}");
		assert!(!text.contains("target.window") && !text.contains("renderer = \"web\""));
		assert_eq!(s.history().entries.len(), entries + 1);
		s.undo(Source::Ui).unwrap();
		assert_eq!(read(&root), before);
	}

	#[test]
	fn choosing_winui3_reads_any_theme_and_keeps_the_window_table() {
		let (_d, s, root) = open_example("lt-fizz");
		s.set_target_runtime_field(WEB, "window.backdrop", "acrylic", "x", Source::Ui)
			.unwrap();
		let entries = s.history().entries.len();
		let r = s
			.set_target_runtime(
				WEB,
				"winui3",
				None,
				Some(&["msix".to_owned()]),
				"WinUI",
				Source::Ui,
			)
			.unwrap();
		assert_eq!(r.target, "windows-x86_64:winui3");
		assert!(
			r.problems
				.iter()
				.any(|p| p.code.as_deref() == Some("runtime-outweighs-product"))
		);
		assert!(read(&root).contains("[target.window]\nbackdrop = \"acrylic\""));
		assert_eq!(s.history().entries.len(), entries + 1);
		s.undo(Source::Ui).unwrap();
		assert!(read(&root).contains("renderer = \"web\""));
	}

	#[test]
	fn a_fallback_is_named_and_the_checks_refuse_a_cycle_and_a_not_lower_one() {
		let (_d, s, root) = open_example("lt-fizz");
		let r = s
			.set_target_fallback(WEB, Some(CLASSIC), "Fallback", Source::Ui)
			.unwrap();
		assert_eq!(r.fallback.as_deref(), Some(CLASSIC));
		assert!(read(&root).contains("fallback = \"windows-x86:win32-classic\""));
		let e = s
			.set_target_fallback(CLASSIC, Some(WEB), "Loop", Source::Ui)
			.unwrap_err();
		assert!(refused(e).starts_with("fallback-cycle: "));
		let e = s
			.set_target_fallback(WEB, Some("windows-x86:nothing"), "Gone", Source::Ui)
			.unwrap_err();
		assert!(refused(e).starts_with("fallback-missing: "));
		let e = s
			.set_target_fallback(WEB, Some("linux-x86_64:tui"), "Family", Source::Ui)
			.unwrap_err();
		assert!(refused(e).starts_with("fallback-family: "));
		s.set_target_fallback(WEB, None, "Clear", Source::Ui)
			.unwrap();
		assert!(!read(&root).contains("fallback"));
	}

	#[test]
	fn a_classic_fallback_is_added_and_linked_in_one_undo_entry() {
		let (_d, s, root) = open_example("lt-fizz");
		s.remove_target(CLASSIC, "Remove", Source::Ui).unwrap();
		let before = read(&root);
		let entries = s.history().entries.len();
		let r = s.add_classic_fallback(WEB, "Fallback", Source::Ui).unwrap();
		assert_eq!(r.fallback.as_deref(), Some(CLASSIC));
		assert!(
			r.problems
				.iter()
				.all(|p| p.code.as_deref() != Some("fallback-missing"))
		);
		let text = read(&root);
		assert!(
			text.contains("id       = \"windows-x86\"") || text.contains("id = \"windows-x86\"")
		);
		assert!(text.contains("outputs = [\"zip\"]"));
		assert_eq!(s.history().entries.len(), entries + 1);
		s.undo(Source::Ui).unwrap();
		assert_eq!(read(&root), before);
		// With the target there, only the link is written; a second link is refused.
		s.redo(Source::Ui).unwrap();
		let e = s
			.add_classic_fallback(WEB, "Again", Source::Ui)
			.unwrap_err();
		assert!(refused(e).starts_with("fallback-already-set: "));
		let e = s
			.add_classic_fallback(CLASSIC, "Wrong", Source::Ui)
			.unwrap_err();
		assert!(refused(e).starts_with("fallback-needs-window: "));
	}

	#[test]
	fn an_existing_classic_target_is_linked_not_added_again() {
		let (_d, s, root) = open_example("lt-fizz");
		let before = read(&root);
		s.add_classic_fallback(WEB, "Fallback", Source::Ui).unwrap();
		let after = read(&root);
		assert_eq!(
			after.matches("[[target]]").count(),
			before.matches("[[target]]").count()
		);
		assert!(after.contains("fallback = \"windows-x86:win32-classic\""));
	}

	#[test]
	fn measured_sizes_replace_estimates_when_a_runtime_file_is_named() {
		let (d, s, _root) = open_example("lt-fizz");
		let exe = d.path().join("SETUP.EXE");
		std::fs::write(&exe, vec![0u8; 4321]).unwrap();
		s.set_build_runtime(
			crate::build_jobs::RuntimeKind::Win32,
			Some(exe.to_str().unwrap()),
		)
		.unwrap();
		let classic = s.list_runtime_options(CLASSIC).unwrap();
		let size = &classic[0].option.size;
		assert_eq!((size.kind, size.bytes), (SizeKind::Measured, Some(4321)));
		assert!(size.source.contains("SETUP.EXE"));
		// The modern look has no file of its own yet: an estimate, said as such.
		assert_eq!(classic[1].option.size.kind, SizeKind::Estimate);
	}

	fn lintel_of(s: &Studio, target: &str) -> RuntimeChoice {
		s.list_runtime_options(target)
			.unwrap()
			.into_iter()
			.find(|c| c.option.id == "lintel")
			.unwrap()
	}

	#[test]
	fn the_lintel_card_is_measured_from_each_systems_runner() {
		let (d, s, _root) = open_example("planboard");
		let windows = "windows-x86_64:canvas";
		let linux = "linux-x86_64:canvas";
		if std::env::var_os(li_build::runtimes::CANVAS_RUNNER_ENV).is_none() {
			assert_eq!(lintel_of(&s, windows).option.size.kind, SizeKind::Estimate);
		}
		let exe = d.path().join("liminal-canvas.exe");
		std::fs::write(&exe, vec![0u8; 1234]).unwrap();
		s.set_build_runtime(RuntimeKind::CanvasRunner, Some(exe.to_str().unwrap()))
			.unwrap();
		let size = lintel_of(&s, windows).option.size;
		assert_eq!(
			(size.kind, size.bytes, size.files, size.compressed_bytes),
			(SizeKind::Measured, Some(1234), Some(1), None)
		);
		assert!(size.source.contains("canvas runner"), "{}", size.source);
		// The Windows program is not a Linux target's size.
		if std::env::var_os(li_build::runtimes::CANVAS_HOST_RUNNER_ENV).is_none() {
			assert_ne!(lintel_of(&s, linux).option.size.bytes, Some(1234));
		}
		let host = d.path().join("liminal-canvas");
		std::fs::write(&host, vec![0u8; 999]).unwrap();
		s.set_build_runtime(RuntimeKind::CanvasHostRunner, Some(host.to_str().unwrap()))
			.unwrap();
		let linux_size = lintel_of(&s, linux).option.size;
		if host_canvas_target() == Some("linux-x86_64") {
			assert_eq!(
				(linux_size.kind, linux_size.bytes, linux_size.files),
				(SizeKind::Measured, Some(999), Some(1))
			);
		} else {
			assert_eq!(linux_size.kind, SizeKind::Unknown);
		}
		assert_eq!(lintel_of(&s, windows).option.size.bytes, Some(1234));
	}

	#[test]
	fn choosing_lintel_keeps_the_window_table_and_the_fallback() {
		let (_d, s, root) = open_example("lt-fizz");
		s.add_classic_fallback(WEB, "Fallback", Source::Ui).unwrap();
		s.set_target_runtime_field(WEB, "window.accent", "theme", "Accent", Source::Ui)
			.unwrap();
		let r = s
			.set_target_runtime(
				WEB,
				"lintel",
				None,
				Some(&["setup-exe".to_owned()]),
				"Lintel",
				Source::Ui,
			)
			.unwrap();
		assert_eq!(r.option.as_deref(), Some("lintel"));
		assert_eq!(r.target, "windows-x86_64:canvas");
		let text = read(&root);
		assert!(text.contains("renderer = \"canvas\""), "{text}");
		assert!(
			text.contains("fallback = \"windows-x86:win32-classic\""),
			"{text}"
		);
		assert!(
			text.contains("[target.window]\naccent = \"theme\""),
			"{text}"
		);
		let fields: Vec<(&str, &str, bool)> = r
			.fields
			.iter()
			.map(|f| (f.key.as_str(), f.value.as_str(), f.written))
			.collect();
		assert_eq!(fields, [("window.accent", "theme", true)]);
		assert_eq!(r.fallback.as_deref(), Some(CLASSIC));
		assert!(!r.can_add_classic_fallback);
		assert!(codes(&r).is_empty(), "{:?}", codes(&r));
		assert!(
			r.matrix
				.iter()
				.any(|row| row.runs.as_deref() == Some(CLASSIC))
		);
	}

	#[test]
	fn a_lintel_target_takes_a_classic_fallback_on_windows_only() {
		let (_d, s, root) = open_example("planboard");
		let windows = "windows-x86_64:canvas";
		let r = s.get_target_runtime(windows).unwrap();
		assert!(r.can_add_classic_fallback);
		assert!(r.fallback_candidates.contains(&CLASSIC.to_owned()));
		let r = s
			.add_classic_fallback(windows, "Fallback", Source::Ui)
			.unwrap();
		assert_eq!(r.fallback.as_deref(), Some(CLASSIC));
		assert!(read(&root).contains("fallback = \"windows-x86:win32-classic\""));
		let linux = s.get_target_runtime("linux-x86_64:canvas").unwrap();
		assert!(!linux.can_add_classic_fallback);
		assert!(!linux.fallback_candidates.contains(&CLASSIC.to_owned()));
		let e = s
			.add_classic_fallback("linux-x86_64:canvas", "Fallback", Source::Ui)
			.unwrap_err();
		assert!(refused(e).starts_with("fallback-family: "));
		let e = s
			.add_classic_fallback(CLASSIC, "Fallback", Source::Ui)
			.unwrap_err();
		assert!(refused(e).contains("`web`, `winui3` or `canvas`"));
	}

	#[test]
	fn a_bad_canvas_colour_file_is_one_of_the_targets_checks() {
		let (_d, s, root) = open_example("planboard");
		let windows = "windows-x86_64:canvas";
		assert!(!codes(&s.get_target_runtime(windows).unwrap()).contains(&"canvas-theme-invalid"));
		let dir = root.join("themes/afterglow/canvas");
		std::fs::create_dir_all(&dir).unwrap();
		std::fs::write(
			dir.join("light.json"),
			"{ \"roles\": { \"surface.app\": \"blue\" } }",
		)
		.unwrap();
		let r = s.get_target_runtime(windows).unwrap();
		let found = r
			.problems
			.iter()
			.find(|p| p.code.as_deref() == Some("canvas-theme-invalid"))
			.expect("the bad colour is listed");
		assert!(
			found.message.contains("canvas/light.json"),
			"{}",
			found.message
		);
	}

	#[test]
	fn the_winui_card_turns_from_an_estimate_to_a_measure_when_the_shell_folder_is_named() {
		let (d, s, _root) = open_example("lt-fizz");
		let by_id = |s: &Studio| {
			s.list_runtime_options(WEB)
				.unwrap()
				.into_iter()
				.find(|c| c.option.id == "winui3")
				.unwrap()
		};
		if std::env::var_os("LIMINST_WINUI_SHELL").is_none() {
			assert_eq!(by_id(&s).option.size.kind, SizeKind::Estimate);
		}
		let shell = d.path().join("shell");
		std::fs::create_dir_all(shell.join("Microsoft.UI")).unwrap();
		std::fs::write(shell.join("LiminalSetup.exe"), vec![0u8; 1000]).unwrap();
		std::fs::write(shell.join("li_setup.dll"), vec![0u8; 500]).unwrap();
		std::fs::write(shell.join("Microsoft.UI/a.dll"), vec![0u8; 250]).unwrap();
		// A folder that is not the shell is refused, and the card stays an estimate.
		let bare = d.path().join("bare");
		std::fs::create_dir_all(&bare).unwrap();
		assert!(
			s.set_build_runtime(
				crate::build_jobs::RuntimeKind::WinuiShell,
				Some(bare.to_str().unwrap()),
			)
			.is_err()
		);
		s.set_build_runtime(
			crate::build_jobs::RuntimeKind::WinuiShell,
			Some(shell.to_str().unwrap()),
		)
		.unwrap();
		let size = by_id(&s).option.size;
		assert_eq!(
			(size.kind, size.bytes, size.files, size.compressed_bytes),
			(SizeKind::Measured, Some(1750), Some(3), None)
		);
		assert!(size.source.contains("shell folder"), "{}", size.source);
	}

	#[test]
	fn the_answer_and_liminst_check_agree_on_every_example() {
		for name in [
			"lt-fizz",
			"planboard",
			"neutral",
			"tauri-notes",
			"startup-helper",
		] {
			let (_d, s, root) = open_example(name);
			let eng = li_engine::Project::load_installer_dir(&root).unwrap();
			let report = li_build::check_project(&eng, &[], &[&li_build::DefaultChecker]);
			let mut expected: Vec<String> = report
				.diagnostics
				.iter()
				.filter(|d| RUNTIME_CODES.contains(&d.code.as_str()))
				.map(|d| d.code.clone())
				.collect();
			let mut got: Vec<String> = Vec::new();
			for t in &eng.installer.targets {
				let r = s.get_target_runtime(&t.full_id()).unwrap();
				got.extend(codes(&r).into_iter().map(str::to_owned));
				assert_eq!(r.matrix, runtime_matrix(&eng, t), "{name} {}", t.full_id());
			}
			expected.sort();
			got.sort();
			assert_eq!(got, expected, "{name}");
		}
	}

	#[test]
	fn the_mcp_tools_answer_and_edit_like_the_commands() {
		let (_d, s, root) = open_example("lt-fizz");
		let call = |name: &str, args: serde_json::Value| {
			crate::mcp_authoring::call(&s, name, &args).expect("a known tool")
		};
		let listed = call("list_runtime_options", json!({"target": WEB})).unwrap();
		assert_eq!(listed.as_array().unwrap().len(), 5);
		let got = call("get_target_runtime", json!({"target": WEB})).unwrap();
		assert_eq!(got["option"], "web-native");
		let set = call(
			"set_target_runtime_field",
			json!({"target": WEB, "key": "window.backdrop", "value": "none"}),
		)
		.unwrap();
		assert_eq!(set["fields"][1]["value"], "none");
		assert!(read(&root).contains("backdrop = \"none\""));
		let check = call(
			"check_runtime_field",
			json!({"target": WEB, "key": "window.backdrop", "value": "glass"}),
		)
		.unwrap();
		assert_eq!(check["ok"], false);
		assert_eq!(check["refusal"]["code"], "value-invalid");
		let e = call(
			"set_target_runtime",
			json!({"target": WEB, "option": "unheard-of"}),
		)
		.unwrap_err();
		assert!(e.to_string().starts_with("unknown-option: "));
		assert!(call("add_classic_fallback", json!({"target": WEB})).is_ok());
		assert!(
			call(
				"set_target_fallback",
				json!({"target": WEB, "fallback": ""})
			)
			.is_ok()
		);
	}

	#[test]
	fn each_command_answers_quickly_for_lt_fizz() {
		let (_d, s, _root) = open_example("lt-fizz");
		s.get_target_runtime(WEB).unwrap();
		let start = std::time::Instant::now();
		s.get_target_runtime(WEB).unwrap();
		s.list_runtime_options(WEB).unwrap();
		s.check_runtime_field(WEB, "window.backdrop", "none")
			.unwrap();
		let each = start.elapsed() / 3;
		eprintln!("runtime commands: {each:?} each");
		assert!(each < std::time::Duration::from_millis(20), "{each:?}");
	}
	/// The Runtime screen and `liminst check` ask one rule (D252): for every shipped theme and
	/// every renderer in the option table, the Studio refuses a change of renderer exactly when
	/// `check` warns `renderer-not-supported` (a theme with a `fallback` only softens `check`).
	#[test]
	fn studio_and_check_agree_on_which_themes_a_renderer_supports() {
		let mut seen = 0;
		for example in [
			"lt-fizz",
			"neutral",
			"planboard",
			"startup-helper",
			"tauri-notes",
		] {
			let (_d, s, _root) = open_example(example);
			s.with_project(|p| {
				let eng = engine_project(p)?;
				for (theme_id, theme) in &p.themes {
					for option in runtime_options() {
						if option.status == OptionStatus::Placeholder {
							continue;
						}
						// The target is on another renderer, so choosing `option` changes it.
						let mut from = Target::new("windows-x86_64", "tui");
						from.theme = Some(theme_id.clone());
						let refused = refusal_for(p, &from, &option)
							.is_some_and(|r| r.code == "theme-cannot-draw");
						let mut to = from.clone();
						to.renderer = option.renderer.clone();
						let mut with_target = eng.clone();
						with_target.installer.targets = vec![to.clone()];
						let report = li_build::check_project(
							&with_target,
							&[],
							&[&li_build::DefaultChecker],
						);
						let warned = report
							.diagnostics
							.iter()
							.any(|d| d.code == "renderer-not-supported");
						let listed = themes_listing(p, &option.renderer).contains(theme_id);
						let label = format!("{example}: {theme_id} x {}", option.renderer);
						assert_eq!(refused, !listed, "{label}");
						if theme.theme.fallback.is_none() {
							assert_eq!(refused, warned, "{label}");
						} else {
							assert!(!warned, "{label}");
						}
						seen += 1;
					}
				}
				Ok(())
			})
			.unwrap();
		}
		assert!(seen > 30, "{seen}");
	}

	#[test]
	fn the_fizz_modern_theme_is_offered_the_winui_option() {
		let (_d, s, _root) = open_example("lt-fizz");
		let web = s.list_runtime_options(WEB).unwrap();
		let winui = web.iter().find(|c| c.option.id == "winui3").unwrap();
		assert!(winui.refusal.is_none(), "{:?}", winui.refusal);
		assert!(winui.themes.contains(&"fizz-modern".to_owned()));
	}
}
