// The Studio's settings file: a versioned JSON document in the app's config directory, with typed fields and validation.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tauri::{AppHandle, Emitter, Manager, State};

use li_studio::{BuildRuntimes, ErrorKind, Studio, StudioError};

use crate::agent::Agent;
use crate::tools;

/// Where every window hears about a change to the settings.
pub const SETTINGS_EVENT: &str = "studio://settings-changed";

/// The version this build writes. A file with a newer one is kept as it is, apart from the fields this build knows.
pub const VERSION: u32 = 2;

/// The themes the design tokens define, and the one that follows the system.
const THEMES: [&str; 4] = ["afterglow", "afterglow-dark", "afterglow-light", "system"];
const DENSITIES: [&str; 2] = ["comfortable", "compact"];
const MOTIONS: [&str; 3] = ["system", "on", "off"];
const FLOW_VIEWS: [&str; 2] = ["graph", "steps"];

/// The most recent projects kept, and the bounds of the limit a person may choose.
pub const RECENT_LIMIT: std::ops::RangeInclusive<u32> = 5..=20;
const TEXT_SIZE: std::ops::RangeInclusive<u32> = 90..=130;
const FONT_SIZE: std::ops::RangeInclusive<u32> = 10..=24;
const TAB_WIDTH: std::ops::RangeInclusive<u32> = 1..=8;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
	/// The file format version. Managed by the Studio; a patch cannot change it.
	pub version: u32,

	// General
	/// Whether the conventional menu bar shows under the title bar.
	pub menu_bar: bool,
	pub reopen_last_project: bool,
	pub confirm_discard: bool,
	pub recent_limit: u32,
	/// Newest first, at most `recent_limit` long.
	pub recent_projects: Vec<String>,
	pub last_project: Option<String>,
	/// The publisher a new project starts with; empty asks each time.
	pub publisher: String,

	// Appearance
	/// One of the theme ids in the design tokens, or `system`.
	pub theme: String,
	pub density: String,
	pub reduce_motion: String,
	/// Interface text size, as a percentage.
	pub text_size: u32,

	// Editor
	pub editor_font_size: u32,
	pub tab_width: u32,
	pub wrap_lines: bool,
	pub line_numbers: bool,
	pub format_on_save: bool,

	// Preview
	/// The full id of the target a dry run starts on; empty for the first one.
	pub preview_target: String,
	pub preview_auto_run: bool,
	pub show_skipped_steps: bool,

	// Flow
	/// How the Flow screen lists a flow: `graph` or `steps`.
	pub flow_view: String,

	// Live view
	/// Whether the live view rail shows beside the Overview, Scripts and Tauri screens.
	pub live_rail: bool,

	// Agents
	pub mcp_enabled: bool,
	/// 0 picks a free port.
	pub mcp_port: u32,

	// Projects
	pub projects_folder: String,
	pub runner_path: String,
	pub docker_path: String,

	// Builds
	/// The `SETUP.EXE` a DOS build carries; empty looks for this repository's own build of it.
	pub dos_runtime_path: String,
	pub win32_runtime_path: String,
	pub win16_runtime_path: String,
	/// The web runner a `web` target's bundle carries; empty leaves a placeholder.
	pub web_runner_path: String,
	/// The folder of the WinUI 3 shell a `winui3` target's `setup.exe` carries; empty looks for this repository's
	/// `winui/out/shell`.
	pub winui_runtime_path: String,
	/// The Windows canvas runner (`liminal-canvas.exe`) a Windows `canvas` target's `setup.exe` carries; empty
	/// looks in the environment, then for this repository's cross-build.
	pub canvas_runtime_path: String,
	/// The canvas runner built for this machine, which draws the Lintel previews; empty looks in the
	/// environment, then for this repository's release build.
	pub canvas_host_runtime_path: String,

	/// Keys this build does not know, kept so a newer or older Studio finds its own settings intact.
	#[serde(flatten)]
	pub extra: Map<String, Value>,
}

impl Default for Settings {
	fn default() -> Self {
		Self {
			version: VERSION,
			menu_bar: false,
			reopen_last_project: false,
			confirm_discard: true,
			recent_limit: 10,
			recent_projects: Vec::new(),
			last_project: None,
			publisher: String::new(),
			theme: "afterglow".into(),
			density: "comfortable".into(),
			reduce_motion: "system".into(),
			text_size: 100,
			editor_font_size: 13,
			tab_width: 4,
			wrap_lines: true,
			line_numbers: true,
			format_on_save: false,
			preview_target: String::new(),
			preview_auto_run: true,
			show_skipped_steps: true,
			flow_view: "graph".into(),
			live_rail: true,
			// On while developing; a release build serves nothing until it is asked to.
			mcp_enabled: cfg!(debug_assertions),
			mcp_port: 0,
			projects_folder: String::new(),
			runner_path: String::new(),
			docker_path: String::new(),
			dos_runtime_path: String::new(),
			win32_runtime_path: String::new(),
			win16_runtime_path: String::new(),
			web_runner_path: String::new(),
			winui_runtime_path: String::new(),
			canvas_runtime_path: String::new(),
			canvas_host_runtime_path: String::new(),
			extra: Map::new(),
		}
	}
}

fn within(name: &str, value: u32, range: &std::ops::RangeInclusive<u32>) -> Result<(), String> {
	if range.contains(&value) {
		Ok(())
	} else {
		Err(format!(
			"{name} must be between {} and {}",
			range.start(),
			range.end()
		))
	}
}

fn one_of(name: &str, value: &str, allowed: &[&str]) -> Result<(), String> {
	if allowed.contains(&value) {
		Ok(())
	} else {
		Err(format!("unknown {name} `{value}`"))
	}
}

fn clean_path(name: &str, value: &str) -> Result<(), String> {
	if value.contains('\0') || value.contains('\n') {
		Err(format!("{name} is not a valid path"))
	} else {
		Ok(())
	}
}

impl Settings {
	/// Checks every field against its allowed values.
	pub fn validate(&self) -> Result<(), String> {
		one_of("theme", &self.theme, &THEMES)?;
		one_of("density", &self.density, &DENSITIES)?;
		one_of("motion setting", &self.reduce_motion, &MOTIONS)?;
		one_of("flow view", &self.flow_view, &FLOW_VIEWS)?;
		within(
			"the recent projects limit",
			self.recent_limit,
			&RECENT_LIMIT,
		)?;
		within("text size", self.text_size, &TEXT_SIZE)?;
		within("font size", self.editor_font_size, &FONT_SIZE)?;
		within("tab width", self.tab_width, &TAB_WIDTH)?;
		within("the port", self.mcp_port, &(0..=65535))?;
		clean_path("the publisher", &self.publisher)?;
		clean_path("the projects folder", &self.projects_folder)?;
		clean_path("the runner path", &self.runner_path)?;
		clean_path("the Docker path", &self.docker_path)?;
		clean_path("the DOS runtime path", &self.dos_runtime_path)?;
		clean_path("the Win32 runtime path", &self.win32_runtime_path)?;
		clean_path("the Windows 3.1 runtime path", &self.win16_runtime_path)?;
		clean_path("the web runner path", &self.web_runner_path)?;
		clean_path("the WinUI 3 shell path", &self.winui_runtime_path)?;
		clean_path("the Lintel runner path", &self.canvas_runtime_path)?;
		clean_path(
			"the Lintel runner for previews path",
			&self.canvas_host_runtime_path,
		)?;
		clean_path("the preview target", &self.preview_target)?;
		if self.recent_projects.iter().any(|p| p.is_empty()) {
			return Err("a recent project has no path".into());
		}
		Ok(())
	}

	/// Puts the list fields within their limits.
	fn normalize(&mut self) {
		let mut seen = Vec::<String>::new();
		for p in self.recent_projects.drain(..) {
			if !seen.contains(&p) {
				seen.push(p);
			}
		}
		seen.truncate(self.recent_limit as usize);
		self.recent_projects = seen;
	}

	/// The keys of the typed fields.
	fn known_keys() -> Vec<String> {
		match serde_json::to_value(Settings::default()) {
			Ok(Value::Object(o)) => o.keys().cloned().collect(),
			_ => Vec::new(),
		}
	}

	/// The document written to the file: the version, the keys this build does not know, and only the fields that differ
	/// from the defaults. A field nobody changed stays out of the file, so a default that changes in a later build reaches
	/// everyone who never chose a value.
	pub fn to_file(&self) -> Value {
		let (Ok(Value::Object(mut fields)), Ok(Value::Object(defaults))) = (
			serde_json::to_value(self),
			serde_json::to_value(Settings::default()),
		) else {
			return Value::Null;
		};
		fields.retain(|key, value| {
			key == "version" || !defaults.contains_key(key) || defaults.get(key) != Some(value)
		});
		Value::Object(fields)
	}

	/// Merges the fields in `patch` over these settings. A field that is unknown, of the wrong
	/// type or outside its allowed values refuses the whole patch and changes nothing.
	pub fn merged(&self, patch: &Value) -> Result<Settings, String> {
		let Value::Object(fields) = patch else {
			return Err("settings must be an object".into());
		};
		let known = Self::known_keys();
		let mut current = serde_json::to_value(self).map_err(|e| e.to_string())?;
		let object = current
			.as_object_mut()
			.expect("settings serialize to an object");
		for (key, value) in fields {
			if key == "version" {
				return Err("the version is managed by the Studio".into());
			}
			if !known.contains(key) {
				return Err(format!("unknown setting `{key}`"));
			}
			object.insert(key.clone(), value.clone());
		}
		let mut next: Settings =
			serde_json::from_value(current).map_err(|e| format!("invalid setting: {e}"))?;
		next.validate()?;
		next.normalize();
		Ok(next)
	}
}

/// Brings a file written by an older Studio up to the current version.
///
/// - Version 0 (the first file, with only `menuBar` and `theme`): every field keeps its meaning, so only the version is added.
/// - Version 1 wrote every field, chosen or not, so a default that changed since stayed pinned. The dry run followed edits
///   off in the first builds and on from D166, so a `previewAutoRun` of `false` in such a file is an old default, not a
///   choice, and is dropped. Version 2 writes only the fields that differ from the defaults (see [`Settings::to_file`]).
fn migrate(value: &mut Value) {
	if let Value::Object(o) = value {
		let version = o.get("version").and_then(Value::as_u64).unwrap_or(0);
		if version < 2 && o.get("previewAutoRun") == Some(&Value::Bool(false)) {
			o.remove("previewAutoRun");
		}
		if version < u64::from(VERSION) {
			o.insert("version".into(), VERSION.into());
		}
	}
}

/// Settings from a parsed file. A field that is of the wrong type or out of range takes its default and the others
/// stay, and keys this build does not know are kept.
fn from_value(mut value: Value) -> Settings {
	migrate(&mut value);
	let Value::Object(fields) = value else {
		return Settings::default();
	};
	let known = Settings::known_keys();
	let mut settings = Settings::default();
	for (key, field) in &fields {
		if key == "version" {
			continue;
		}
		if known.contains(key) {
			let mut patch = Map::new();
			patch.insert(key.clone(), field.clone());
			if let Ok(next) = settings.merged(&Value::Object(patch)) {
				settings = next;
			}
		} else {
			settings.extra.insert(key.clone(), field.clone());
		}
	}
	if let Some(v) = fields.get("version").and_then(Value::as_u64) {
		settings.version = u32::try_from(v).unwrap_or(VERSION).max(VERSION);
	}
	settings
}

/// Reads the file, taking the defaults for a missing or unreadable one, so a damaged file never blocks the app.
pub fn load(path: &Path) -> Settings {
	fs::read_to_string(path)
		.ok()
		.and_then(|text| serde_json::from_str::<Value>(&text).ok())
		.map(from_value)
		.unwrap_or_default()
}

pub fn save(path: &Path, settings: &Settings) -> Result<(), String> {
	if let Some(dir) = path.parent() {
		fs::create_dir_all(dir).map_err(|e| e.to_string())?;
	}
	let text = serde_json::to_string_pretty(&settings.to_file()).map_err(|e| e.to_string())?;
	fs::write(path, text + "\n").map_err(|e| e.to_string())
}

pub fn file(app: &AppHandle) -> Result<PathBuf, String> {
	Ok(app
		.path()
		.app_config_dir()
		.map_err(|e| e.to_string())?
		.join("settings.json"))
}

/// The bundle identifier before the Studio moved to `ca.liminalhq.installerstudio`. The settings directory is named
/// after the identifier, so a person's settings stayed behind in the old directory.
pub const LEGACY_IDENTIFIER: &str = "hq.liminal.installer-studio";

/// Copies the settings and window sizes from the old identifier's directory into `new_dir`, once. Nothing is
/// copied when `new_dir` already has a settings file or the old directory has none. Returns whether it copied.
pub fn migrate_legacy(old_dir: &Path, new_dir: &Path) -> bool {
	if new_dir.join("settings.json").exists() || !old_dir.join("settings.json").is_file() {
		return false;
	}
	if fs::create_dir_all(new_dir).is_err() {
		return false;
	}
	let mut copied = false;
	for name in ["settings.json", ".window-state.json"] {
		let from = old_dir.join(name);
		if from.is_file() {
			copied |= fs::copy(&from, new_dir.join(name)).is_ok();
		}
	}
	copied
}

/// Runs [`migrate_legacy`] for the app's own config directory and its sibling under the old identifier.
pub fn migrate_legacy_for(app: &AppHandle) {
	if let Ok(new_dir) = app.path().app_config_dir()
		&& let Some(parent) = new_dir.parent()
	{
		migrate_legacy(&parent.join(LEGACY_IDENTIFIER), &new_dir);
	}
}

/// What a write needs from the machine, beyond the values themselves: a folder that exists and tools that run.
/// Only a field the patch names is looked at, so an unrelated change is never refused for an old path.
pub fn check_machine(next: &Settings, patch: &Value) -> Result<(), String> {
	let names = |key: &str| patch.get(key).is_some();
	if names("projectsFolder") && !next.projects_folder.is_empty() {
		let dir = Path::new(&next.projects_folder);
		if !dir.is_dir() {
			return Err(format!("`{}` is not a folder", next.projects_folder));
		}
	}
	if names("runnerPath") && !next.runner_path.is_empty() {
		tools::check_version(Path::new(&next.runner_path))
			.map_err(|e| format!("the runner did not answer `--version`: {e}"))?;
	}
	if names("dockerPath") && !next.docker_path.is_empty() {
		tools::check_version(Path::new(&next.docker_path))
			.map_err(|e| format!("Docker did not answer `--version`: {e}"))?;
	}
	for (key, label, path) in [
		("dosRuntimePath", "the DOS runtime", &next.dos_runtime_path),
		(
			"win32RuntimePath",
			"the Win32 runtime",
			&next.win32_runtime_path,
		),
		(
			"win16RuntimePath",
			"the Windows 3.1 runtime",
			&next.win16_runtime_path,
		),
		("webRunnerPath", "the web runner", &next.web_runner_path),
		(
			"canvasRuntimePath",
			"the Lintel runner",
			&next.canvas_runtime_path,
		),
		(
			"canvasHostRuntimePath",
			"the Lintel runner for previews",
			&next.canvas_host_runtime_path,
		),
	] {
		if names(key) && !path.is_empty() && !Path::new(path).is_file() {
			return Err(format!("{label}: `{path}` is not a file"));
		}
	}
	// The WinUI 3 shell is a folder, with its program and library in it.
	if names("winuiRuntimePath")
		&& !next.winui_runtime_path.is_empty()
		&& let Err(why) = li_studio::check_winui_shell(&next.winui_runtime_path)
	{
		return Err(format!("the WinUI 3 shell: {why}"));
	}
	Ok(())
}

/// The files builds carry, from the settings: the four runtime entries and the runner.
pub fn build_runtimes(settings: &Settings) -> BuildRuntimes {
	let some = |s: &str| (!s.is_empty()).then(|| s.to_owned());
	BuildRuntimes {
		dos: some(&settings.dos_runtime_path),
		win32: some(&settings.win32_runtime_path),
		win16: some(&settings.win16_runtime_path),
		web_runner: some(&settings.web_runner_path),
		engine: some(&settings.runner_path),
		winui_shell: some(&settings.winui_runtime_path),
		canvas_runner: some(&settings.canvas_runtime_path),
		canvas_host_runner: some(&settings.canvas_host_runtime_path),
	}
}

/// Gives the Studio the build paths in `settings`, as they were saved.
pub fn apply_build_runtimes(studio: &Studio, settings: &Settings) {
	studio.load_build_runtimes(build_runtimes(settings));
}

/// Turns the Studio's rerun of the dry run after each change on or off, as the setting says (D166).
pub fn apply_follow_edits(studio: &Studio, settings: &Settings) {
	studio.set_follow_edits(settings.preview_auto_run);
}

/// Saves a path a person or an agent named in the Studio (`set_build_runtime`) and tells every window.
pub fn keep_build_runtimes(app: &AppHandle, runtimes: &BuildRuntimes) {
	let Ok(path) = file(app) else { return };
	let current = load(&path);
	let next = Settings {
		dos_runtime_path: runtimes.dos.clone().unwrap_or_default(),
		win32_runtime_path: runtimes.win32.clone().unwrap_or_default(),
		win16_runtime_path: runtimes.win16.clone().unwrap_or_default(),
		web_runner_path: runtimes.web_runner.clone().unwrap_or_default(),
		runner_path: runtimes.engine.clone().unwrap_or_default(),
		winui_runtime_path: runtimes.winui_shell.clone().unwrap_or_default(),
		canvas_runtime_path: runtimes.canvas_runner.clone().unwrap_or_default(),
		canvas_host_runtime_path: runtimes.canvas_host_runner.clone().unwrap_or_default(),
		..current
	};
	if save(&path, &next).is_ok() {
		let _ = app.emit(SETTINGS_EVENT, &next);
	}
}

/// A failure of the shell, such as a config directory Tauri cannot resolve.
fn internal(e: impl ToString) -> StudioError {
	StudioError::new(ErrorKind::Internal, e)
}

/// A refused value: the reason is the message, shown as it is on the row it concerns.
fn refused(e: impl ToString) -> StudioError {
	StudioError::new(ErrorKind::InvalidInput, e)
}

#[tauri::command]
pub fn read_settings(app: AppHandle) -> Result<Settings, StudioError> {
	Ok(load(&file(&app).map_err(internal)?))
}

/// Merges `patch` into the saved settings, saves them and tells every window. A patch that cannot be applied,
/// including an agent port that is taken, is refused whole with the reason.
#[tauri::command]
pub fn write_settings(
	app: AppHandle,
	agent: State<Agent>,
	state: State<crate::AppState>,
	patch: Value,
) -> Result<Settings, StudioError> {
	let path = file(&app).map_err(internal)?;
	let current = load(&path);
	let next = current.merged(&patch).map_err(refused)?;
	check_machine(&next, &patch).map_err(refused)?;
	apply_agent(&agent, &current, &next)?;
	if let Err(e) = save(&path, &next) {
		let _ = apply_agent(&agent, &next, &current);
		return Err(StudioError::io(&path, e));
	}
	apply_build_runtimes(&state.studio, &next);
	apply_follow_edits(&state.studio, &next);
	app.emit(SETTINGS_EVENT, &next).map_err(internal)?;
	Ok(next)
}

/// Puts every setting back to its default and keeps the keys this build does not know.
#[tauri::command]
pub fn reset_settings(
	app: AppHandle,
	agent: State<Agent>,
	state: State<crate::AppState>,
) -> Result<Settings, StudioError> {
	let path = file(&app).map_err(internal)?;
	let current = load(&path);
	let next = Settings {
		extra: current.extra.clone(),
		..Settings::default()
	};
	apply_agent(&agent, &current, &next)?;
	save(&path, &next).map_err(|e| StudioError::io(&path, e))?;
	apply_build_runtimes(&state.studio, &next);
	apply_follow_edits(&state.studio, &next);
	app.emit(SETTINGS_EVENT, &next).map_err(internal)?;
	Ok(next)
}

/// Starts, stops or moves the agent server when its settings changed.
pub fn apply_agent(agent: &Agent, from: &Settings, to: &Settings) -> Result<(), StudioError> {
	if from.mcp_enabled != to.mcp_enabled || from.mcp_port != to.mcp_port {
		agent
			.apply(to.mcp_enabled, to.mcp_port)
			.map_err(|e| StudioError::new(ErrorKind::Agent, e))?;
	}
	Ok(())
}

#[cfg(test)]
mod tests {
	use super::*;
	use serde_json::json;

	fn temp(name: &str) -> PathBuf {
		std::env::temp_dir().join(format!("li-studio-settings-{}-{name}", std::process::id()))
	}

	#[test]
	fn a_refused_value_rejects_with_its_reason_and_a_kind() {
		let reason = Settings::default()
			.merged(&json!({ "tabWidth": 99 }))
			.unwrap_err();
		let wire = serde_json::to_value(refused(reason.clone())).unwrap();
		assert_eq!(wire, json!({ "kind": "invalid_input", "message": reason }));
		let wire = serde_json::to_value(internal("no config directory")).unwrap();
		assert_eq!(wire["kind"], "internal");
	}

	#[test]
	fn legacy_settings_are_copied_once() {
		let old = temp("legacy-old");
		let new = temp("legacy-new");
		let _ = fs::remove_dir_all(&old);
		let _ = fs::remove_dir_all(&new);
		fs::create_dir_all(&old).unwrap();
		fs::write(old.join("settings.json"), "{\"menuBar\":true}").unwrap();
		fs::write(old.join(".window-state.json"), "{}").unwrap();
		assert!(migrate_legacy(&old, &new));
		assert_eq!(
			fs::read_to_string(new.join("settings.json")).unwrap(),
			"{\"menuBar\":true}"
		);
		assert!(new.join(".window-state.json").is_file());
		// A later change is never overwritten, and an old directory without settings copies nothing.
		fs::write(new.join("settings.json"), "{\"menuBar\":false}").unwrap();
		assert!(!migrate_legacy(&old, &new));
		assert_eq!(
			fs::read_to_string(new.join("settings.json")).unwrap(),
			"{\"menuBar\":false}"
		);
		assert!(!migrate_legacy(
			&temp("legacy-missing"),
			&temp("legacy-other")
		));
		let _ = fs::remove_dir_all(&old);
		let _ = fs::remove_dir_all(&new);
	}

	#[test]
	fn defaults_are_the_documented_ones() {
		let s = Settings::default();
		assert_eq!(s.version, VERSION);
		assert!(!s.menu_bar);
		assert!(s.confirm_discard);
		assert_eq!((s.recent_limit, s.text_size, s.tab_width), (10, 100, 4));
		assert_eq!(s.theme, "afterglow");
		assert_eq!(s.flow_view, "graph");
		assert!(s.live_rail);
		assert!(s.preview_auto_run);
		assert_eq!(s.mcp_enabled, cfg!(debug_assertions));
		assert_eq!(s.mcp_port, 0);
		assert!(s.validate().is_ok());
	}

	#[test]
	fn a_patch_changes_only_the_fields_it_names() {
		let next = Settings::default()
			.merged(&json!({ "menuBar": true, "tabWidth": 2 }))
			.unwrap();
		assert!(next.menu_bar);
		assert_eq!(next.tab_width, 2);
		assert_eq!(next.theme, "afterglow");
	}

	#[test]
	fn a_bad_patch_is_refused_whole() {
		let base = Settings::default();
		for patch in [
			json!({ "menuBar": "yes" }),
			json!({ "theme": "neon" }),
			json!({ "density": "tiny" }),
			json!({ "reduceMotion": "maybe" }),
			json!({ "flowView": "tree" }),
			json!({ "textSize": 89 }),
			json!({ "textSize": 131 }),
			json!({ "editorFontSize": 9 }),
			json!({ "tabWidth": 0 }),
			json!({ "recentLimit": 4 }),
			json!({ "recentLimit": 21 }),
			json!({ "mcpPort": 70000 }),
			json!({ "mcpPort": -1 }),
			json!({ "runnerPath": "a\nb" }),
			json!({ "recentProjects": [""] }),
			json!({ "nope": 1 }),
			json!({ "version": 9 }),
			json!({ "menuBar": true, "nope": 1 }),
			json!([1]),
		] {
			assert!(base.merged(&patch).is_err(), "{patch}");
		}
	}

	#[test]
	fn the_theme_may_follow_the_system() {
		let s = Settings::default();
		assert_eq!(
			s.merged(&json!({ "theme": "system" })).unwrap().theme,
			"system"
		);
	}

	#[test]
	fn recent_projects_are_deduplicated_and_cut_to_the_limit() {
		let s = Settings::default();
		let many: Vec<String> = (0..30).map(|i| format!("/p/{i}")).collect();
		let next = s.merged(&json!({ "recentProjects": many })).unwrap();
		assert_eq!(next.recent_projects.len(), 10);
		let dup = s
			.merged(&json!({ "recentProjects": ["/a", "/b", "/a"] }))
			.unwrap();
		assert_eq!(dup.recent_projects, ["/a", "/b"]);
		let lowered = next.merged(&json!({ "recentLimit": 5 })).unwrap();
		assert_eq!(lowered.recent_projects.len(), 5);
	}

	#[test]
	fn the_old_two_key_file_is_migrated_and_keeps_its_values() {
		let s = from_value(json!({ "menuBar": true, "theme": "afterglow-light" }));
		assert_eq!(s.version, VERSION);
		assert!(s.menu_bar);
		assert_eq!(s.theme, "afterglow-light");
		assert_eq!(
			Settings {
				menu_bar: false,
				theme: "afterglow".into(),
				..s
			},
			Settings::default()
		);
	}

	#[test]
	fn a_bad_field_in_a_file_falls_back_alone_and_unknown_keys_are_kept() {
		let s = from_value(json!({
			"menuBar": true,
			"theme": "neon",
			"tabWidth": "wide",
			"wrapLines": false,
			"futureThing": { "a": 1 }
		}));
		assert!(s.menu_bar);
		assert!(!s.wrap_lines);
		assert_eq!(s.theme, "afterglow");
		assert_eq!(s.tab_width, 4);
		assert_eq!(s.extra.get("futureThing"), Some(&json!({ "a": 1 })));
		let text = serde_json::to_string(&s).unwrap();
		assert!(text.contains("\"futureThing\""));
	}

	#[test]
	fn a_newer_version_is_not_lowered() {
		let s = from_value(json!({ "version": 7, "menuBar": true }));
		assert_eq!(s.version, 7);
		assert!(s.menu_bar);
	}

	#[test]
	fn saves_and_loads_through_a_file() {
		let dir = temp("file");
		let path = dir.join("nested").join("settings.json");
		let mut s = Settings {
			menu_bar: true,
			theme: "afterglow-light".into(),
			..Settings::default()
		};
		s.extra.insert("other".into(), json!(3));
		save(&path, &s).unwrap();
		assert_eq!(load(&path), s);
		fs::write(&path, "{ not json").unwrap();
		assert_eq!(load(&path), Settings::default());
		fs::write(&path, "[1]").unwrap();
		assert_eq!(load(&path), Settings::default());
		assert_eq!(load(&dir.join("missing.json")), Settings::default());
		let _ = fs::remove_dir_all(&dir);
	}

	#[test]
	fn only_fields_that_differ_from_the_defaults_are_written() {
		let dir = temp("minimal");
		let path = dir.join("settings.json");
		let s = Settings {
			tab_width: 2,
			publisher: "Liminal HQ".into(),
			..Settings::default()
		};
		save(&path, &s).unwrap();
		let written: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
		assert_eq!(
			written,
			json!({ "version": VERSION, "publisher": "Liminal HQ", "tabWidth": 2 })
		);
		assert_eq!(load(&path), s);
		save(&path, &Settings::default()).unwrap();
		let written: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
		assert_eq!(written, json!({ "version": VERSION }));
		let _ = fs::remove_dir_all(&dir);
	}

	#[test]
	fn a_key_added_later_takes_its_default_when_the_file_lacks_it() {
		// A file with no `previewAutoRun`, `publisher` or `showSkippedSteps` gets the code's defaults, and saving it
		// does not write them back.
		let s = from_value(json!({ "version": 2, "tabWidth": 3 }));
		assert!(s.preview_auto_run);
		assert!(s.show_skipped_steps);
		assert_eq!(s.publisher, "");
		let written = s.to_file();
		assert_eq!(written, json!({ "version": 2, "tabWidth": 3 }));
	}

	#[test]
	fn a_version_one_file_does_not_pin_the_old_dry_run_default() {
		// The first builds wrote every field, and the dry run followed edits off then; D166 turned it on.
		let old = json!({ "version": 1, "previewAutoRun": false, "tabWidth": 2, "menuBar": false });
		let s = from_value(old);
		assert!(s.preview_auto_run);
		assert_eq!(s.tab_width, 2);
		assert_eq!(s.version, VERSION);
		// A choice made on a version 2 file is kept.
		let chosen = from_value(json!({ "version": 2, "previewAutoRun": false }));
		assert!(!chosen.preview_auto_run);
		let again = from_value(chosen.to_file());
		assert!(!again.preview_auto_run);
	}

	#[test]
	fn the_build_files_are_kept_checked_and_handed_to_the_studio() {
		let dir = temp("build-files");
		fs::create_dir_all(&dir).unwrap();
		let exe = dir.join("SETUP.EXE");
		fs::write(&exe, b"MZ").unwrap();
		let defaults = Settings::default();
		assert!(defaults.dos_runtime_path.is_empty() && defaults.web_runner_path.is_empty());
		assert_eq!(build_runtimes(&defaults), BuildRuntimes::default());
		let patch = json!({
			"dosRuntimePath": exe.to_string_lossy(),
			"webRunnerPath": exe.to_string_lossy(),
			"runnerPath": "/bin/liminal-engine",
		});
		let next = defaults.merged(&patch).unwrap();
		let runtimes = build_runtimes(&next);
		assert_eq!(runtimes.dos.as_deref(), exe.to_str());
		assert_eq!(runtimes.web_runner.as_deref(), exe.to_str());
		assert_eq!(runtimes.engine.as_deref(), Some("/bin/liminal-engine"));
		assert!(runtimes.win32.is_none() && runtimes.win16.is_none());
		// The WinUI 3 shell is a folder holding the program and its library.
		let shell = dir.join("shell");
		fs::create_dir_all(&shell).unwrap();
		let named = json!({ "winuiRuntimePath": shell.to_string_lossy() });
		let bare = defaults.merged(&named).unwrap();
		assert!(
			check_machine(&bare, &named)
				.unwrap_err()
				.contains("LiminalSetup.exe")
		);
		fs::write(shell.join("LiminalSetup.exe"), b"MZ").unwrap();
		fs::write(shell.join("li_setup.dll"), b"MZ").unwrap();
		assert!(check_machine(&bare, &named).is_ok());
		assert_eq!(build_runtimes(&bare).winui_shell.as_deref(), shell.to_str());
		// The two Lintel runners are files: the Windows program and this machine's.
		let lintel = json!({
			"canvasRuntimePath": exe.to_string_lossy(),
			"canvasHostRuntimePath": exe.to_string_lossy(),
		});
		let both = defaults.merged(&lintel).unwrap();
		assert!(check_machine(&both, &lintel).is_ok());
		assert_eq!(build_runtimes(&both).canvas_runner.as_deref(), exe.to_str());
		assert_eq!(
			build_runtimes(&both).canvas_host_runner.as_deref(),
			exe.to_str()
		);
		let gone = json!({ "canvasHostRuntimePath": dir.join("none").to_string_lossy() });
		let refused = check_machine(&defaults.merged(&gone).unwrap(), &gone).unwrap_err();
		assert!(refused.contains("Lintel runner for previews"), "{refused}");
		assert!(
			defaults
				.merged(&json!({ "win32RuntimePath": "a\nb" }))
				.is_err()
		);
		// A path that is not a file is refused when the patch names it, and not otherwise.
		let missing = dir.join("none.exe").to_string_lossy().into_owned();
		let bad = defaults
			.merged(&json!({ "win16RuntimePath": missing }))
			.unwrap();
		let refused = check_machine(&bad, &json!({ "win16RuntimePath": missing }));
		assert!(refused.unwrap_err().contains("not a file"));
		assert!(check_machine(&bad, &json!({ "tabWidth": 2 })).is_ok());
		assert!(check_machine(&next, &json!({ "dosRuntimePath": exe.to_string_lossy() })).is_ok());
		// The Studio holds what the settings name.
		let studio = Studio::new(Box::new(li_studio::MockBackend));
		apply_build_runtimes(&studio, &next);
		assert_eq!(studio.build_runtimes(), runtimes);
		let _ = fs::remove_dir_all(&dir);
	}

	#[test]
	fn machine_checks_look_only_at_the_fields_in_the_patch() {
		let dir = temp("machine");
		fs::create_dir_all(&dir).unwrap();
		let mut s = Settings {
			runner_path: "/definitely/not/here".into(),
			..Settings::default()
		};
		// The old runner path is not in the patch, so an unrelated change goes through.
		assert!(check_machine(&s, &json!({ "tabWidth": 2 })).is_ok());
		assert!(check_machine(&s, &json!({ "runnerPath": s.runner_path })).is_err());
		s.runner_path.clear();
		s.projects_folder = dir.to_string_lossy().into_owned();
		assert!(check_machine(&s, &json!({ "projectsFolder": s.projects_folder })).is_ok());
		s.projects_folder = dir.join("missing").to_string_lossy().into_owned();
		let refused = check_machine(&s, &json!({ "projectsFolder": s.projects_folder }));
		assert!(refused.unwrap_err().contains("not a folder"));
		let _ = fs::remove_dir_all(&dir);
	}
}
