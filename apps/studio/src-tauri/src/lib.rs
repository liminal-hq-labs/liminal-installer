// The Tauri shell: commands over `li-studio`, the change event and the MCP server.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

mod agent;
#[cfg(test)]
mod api_contract;
mod settings;
mod tools;
mod windows;

use std::path::PathBuf;
use std::sync::Arc;

use agent::Agent;
use li_model::{Flow, Layout};
use li_studio::install_tree::InstallTree;
use li_studio::layouts::LayoutChoice;
use li_studio::mcp::McpInfo;
use li_studio::media::{MediaEdit, MediaInfo, MediaKind, MediaPlan};
use li_studio::studio::{FlowView, HistoryView, ProjectSummary, TargetInfo};
use li_studio::templates::{
	NewTheme, TemplateInfo, TemplateKind, TemplatePlan, TemplatePreview, TemplateProblem,
	TemplateRequest,
};
use li_studio::theme_edit::{AssetResult, ThemeEdit, ThemeSummary, ThemeView};
use li_studio::{
	BuildPlan, BuildStatus, CompiledPage, EngineBackend, ErrorKind, Preview, Problem,
	RealRenderJob, RealRenderKey, RealRenderTool, RenderOptions, RuntimeKind, RuntimeStatus,
	ScriptDiagnostic, ScriptReport, Source, Studio, StudioError, TauriImportResult,
	TauriSettingsChange, TauriView, TuiFrame, TuiKey, TuiKeyResult, TuiOpened,
};
use serde::Serialize;
use tauri::{Emitter, Manager, State};

/// Where the UI listens for changes from any source.
const CHANGE_EVENT: &str = "studio://changed";

/// Where the UI hears a build's phase, progress and end (the payload is a `BuildStatus`).
const JOB_EVENT: &str = "studio://job";

/// Where the UI hears how a rerun of the dry run ended (the payload is a `PreviewEvent`, D166).
const PREVIEW_EVENT: &str = "studio://preview";

struct AppState {
	studio: Arc<Studio>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
	version: String,
	settings_file: String,
	log_dir: String,
}

type Res<T> = Result<T, StudioError>;

/// A failure of the shell itself, such as a path Tauri cannot resolve.
fn internal(e: impl ToString) -> StudioError {
	StudioError::new(ErrorKind::Internal, e)
}

#[tauri::command]
fn open_project(state: State<AppState>, path: String) -> Res<ProjectSummary> {
	state.studio.open(&PathBuf::from(path))
}

#[tauri::command]
fn project_summary(state: State<AppState>) -> Res<ProjectSummary> {
	state.studio.project_summary()
}

#[tauri::command]
fn list_targets(state: State<AppState>) -> Res<Vec<TargetInfo>> {
	state.studio.list_targets()
}

#[tauri::command]
fn list_layouts(state: State<AppState>, flow: Option<String>) -> Res<Vec<li_studio::LayoutEntry>> {
	state.studio.list_layouts(flow.as_deref())
}

#[tauri::command]
fn get_node_schema(state: State<AppState>) -> Res<li_model::NodeSchema> {
	Ok(state.studio.get_node_schema())
}

#[tauri::command]
fn list_binds(state: State<AppState>, kind: String) -> Res<Vec<li_studio::BindSuggestion>> {
	state.studio.list_binds(&kind)
}

#[tauri::command]
fn get_script_step(state: State<AppState>, script: String) -> Res<Option<li_studio::ScriptStep>> {
	state.studio.get_script_step(&script)
}

#[tauri::command]
fn list_pickable_files(state: State<AppState>, kind: String) -> Res<Vec<li_studio::PickableFile>> {
	state.studio.list_pickable_files(&kind)
}

#[tauri::command]
fn list_art_presets(state: State<AppState>) -> Res<Vec<li_studio::ArtPreset>> {
	Ok(state.studio.list_art_presets())
}

#[tauri::command]
fn list_swatches(state: State<AppState>, renderer: Option<String>) -> Res<Vec<li_studio::Swatch>> {
	Ok(state.studio.list_swatches(renderer.as_deref()))
}

#[tauri::command]
fn list_placeholders(state: State<AppState>) -> Res<Vec<li_studio::PlaceholderInfo>> {
	Ok(state.studio.list_placeholders())
}

#[tauri::command]
fn check_prop(
	state: State<AppState>,
	kind: String,
	name: String,
	value: serde_json::Value,
	renderer: Option<String>,
) -> Res<li_studio::PropCheck> {
	state
		.studio
		.check_prop(&kind, &name, &value, renderer.as_deref())
}

#[tauri::command]
fn get_flow(state: State<AppState>, id: String) -> Res<FlowView> {
	state.studio.get_flow(&id)
}

#[tauri::command]
fn set_flow(state: State<AppState>, id: String, flow: Flow, label: String) -> Res<FlowView> {
	state.studio.set_flow(&id, flow, &label, Source::Ui)
}

#[tauri::command]
fn check_condition(
	state: State<AppState>,
	text: String,
	flow: Option<String>,
) -> Res<li_studio::ConditionCheck> {
	state.studio.check_condition(&text, flow.as_deref())
}

#[tauri::command]
fn walk_flow(
	state: State<AppState>,
	flow: String,
	scenario: li_studio::Scenario,
) -> Res<li_studio::FlowWalk> {
	state.studio.walk_flow(&flow, &scenario)
}

#[tauri::command]
fn compare_flow_targets(state: State<AppState>, flow: String) -> Res<li_studio::FlowCompare> {
	state.studio.compare_flow_targets(&flow)
}

#[tauri::command]
fn move_step(
	state: State<AppState>,
	flow: String,
	step: String,
	anchor: String,
	after: bool,
	label: String,
) -> Res<FlowView> {
	state
		.studio
		.move_step(&flow, &step, &anchor, after, &label, Source::Ui)
}

#[tauri::command]
fn get_layout(state: State<AppState>, id: String, renderer: Option<String>) -> Res<Layout> {
	state.studio.get_layout(&id, renderer.as_deref())
}

#[tauri::command]
fn set_layout(state: State<AppState>, id: String, layout: Layout, label: String) -> Res<Layout> {
	state.studio.set_layout(&id, layout, &label, Source::Ui)
}

// Moving and inserting layout nodes: the schema's rules and one undo entry per gesture.
#[tauri::command]
fn move_node(
	state: State<AppState>,
	id: String,
	path: Vec<usize>,
	target: Vec<usize>,
	placement: li_studio::Placement,
	label: String,
) -> Res<li_studio::NodeEdit> {
	state
		.studio
		.move_node(&id, &path, &target, placement, &label, Source::Ui)
}

#[tauri::command]
fn insert_node(
	state: State<AppState>,
	id: String,
	target: Vec<usize>,
	placement: li_studio::Placement,
	nodes: Vec<li_model::Node>,
	label: String,
) -> Res<li_studio::NodeEdit> {
	state
		.studio
		.insert_node(&id, &target, placement, nodes, &label, Source::Ui)
}

#[tauri::command]
fn get_layout_choice(state: State<AppState>, target: String, name: String) -> Res<LayoutChoice> {
	state.studio.get_layout_choice(&target, &name)
}

#[tauri::command]
fn read_script(state: State<AppState>, path: String) -> Res<String> {
	state.studio.read_script(&path)
}

#[tauri::command]
fn write_script(state: State<AppState>, path: String, source: String, label: String) -> Res<()> {
	state
		.studio
		.write_script(&path, &source, &label, Source::Ui)
}

#[tauri::command]
fn test_script(
	state: State<AppState>,
	path: String,
	source: Option<String>,
	target: Option<String>,
) -> Res<ScriptReport> {
	state
		.studio
		.test_script(&path, source.as_deref(), target.as_deref())
}

#[tauri::command]
fn check_script_syntax(state: State<AppState>, source: String) -> Vec<ScriptDiagnostic> {
	state.studio.check_script_syntax(&source)
}

#[tauri::command]
fn run_preview(state: State<AppState>, target: String) -> Res<Preview> {
	state.studio.run_preview(&target)
}

#[tauri::command]
fn get_preview(state: State<AppState>) -> Res<Option<Preview>> {
	state.studio.get_preview()
}

#[tauri::command]
fn tui_session_open(
	state: State<AppState>,
	target: String,
	step_id: String,
	page_state: Option<serde_json::Map<String, serde_json::Value>>,
	cols: Option<u16>,
	rows: Option<u16>,
) -> Res<TuiOpened> {
	let size = cols.zip(rows);
	state
		.studio
		.tui_session_open(&target, &step_id, page_state.unwrap_or_default(), size)
}

#[tauri::command]
fn tui_session_key(state: State<AppState>, session: String, key: TuiKey) -> Res<TuiKeyResult> {
	state.studio.tui_session_key(&session, &key)
}

#[tauri::command]
fn tui_session_resize(
	state: State<AppState>,
	session: String,
	cols: u16,
	rows: u16,
) -> Res<TuiFrame> {
	state.studio.tui_session_resize(&session, cols, rows)
}

#[tauri::command]
fn tui_session_close(state: State<AppState>, session: String) {
	state.studio.tui_session_close(&session);
}

#[tauri::command]
fn get_compiled_page(
	state: State<AppState>,
	target: String,
	step_id: String,
	page_state: Option<serde_json::Map<String, serde_json::Value>>,
) -> Res<CompiledPage> {
	state
		.studio
		.compiled_page(&target, &step_id, &page_state.unwrap_or_default())
}

#[tauri::command]
fn real_render_tools(state: State<AppState>) -> Vec<RealRenderTool> {
	state.studio.real_render_tools()
}

#[tauri::command]
fn real_render_key(
	state: State<AppState>,
	target: String,
	step_id: String,
	page_state: Option<serde_json::Map<String, serde_json::Value>>,
	options: Option<RenderOptions>,
) -> Res<RealRenderKey> {
	state.studio.real_render_key_with(
		&target,
		&step_id,
		&page_state.unwrap_or_default(),
		&options.unwrap_or_default(),
	)
}

/// Lets the webview read a finished render's picture through the asset protocol (`convertFileSrc`) and
/// takes the base64 copy off the reply: the UI shows the file, it is not sent through a command.
fn serve_image(app: &tauri::AppHandle, mut job: RealRenderJob) -> Res<RealRenderJob> {
	if let Some(image) = job.image.as_mut() {
		app.asset_protocol_scope()
			.allow_file(&image.path)
			.map_err(|e| StudioError::io(&image.path, e))?;
		image.png_base64.clear();
	}
	Ok(job)
}

#[tauri::command]
fn real_render_start(
	app: tauri::AppHandle,
	state: State<AppState>,
	target: String,
	step_id: String,
	page_state: Option<serde_json::Map<String, serde_json::Value>>,
	options: Option<RenderOptions>,
) -> Res<RealRenderJob> {
	let job = state.studio.real_render_start_with(
		&target,
		&step_id,
		&page_state.unwrap_or_default(),
		&options.unwrap_or_default(),
	)?;
	serve_image(&app, job)
}

#[tauri::command]
fn real_render_status(
	app: tauri::AppHandle,
	state: State<AppState>,
	job: String,
) -> Res<RealRenderJob> {
	serve_image(&app, state.studio.real_render_status(&job)?)
}

#[tauri::command]
fn real_render_cancel(
	app: tauri::AppHandle,
	state: State<AppState>,
	job: String,
) -> Res<RealRenderJob> {
	serve_image(&app, state.studio.real_render_cancel(&job)?)
}

#[tauri::command]
fn get_build_plan(state: State<AppState>, target: String) -> Res<BuildPlan> {
	state.studio.get_build_plan(&target)
}

#[tauri::command]
fn build_target(
	state: State<AppState>,
	target: String,
	version: Option<String>,
	save_version: Option<bool>,
	outputs: Option<Vec<String>>,
) -> Res<BuildStatus> {
	state.studio.build_target(
		&target,
		version.as_deref(),
		save_version.unwrap_or(false),
		&outputs.unwrap_or_default(),
		Source::Ui,
	)
}

#[tauri::command]
fn build_all(
	state: State<AppState>,
	version: Option<String>,
	save_version: Option<bool>,
) -> Res<BuildStatus> {
	state.studio.build_all(
		version.as_deref(),
		save_version.unwrap_or(false),
		Source::Ui,
	)
}

#[tauri::command]
fn build_status(state: State<AppState>, job: String) -> Res<BuildStatus> {
	state.studio.build_status(&job)
}

#[tauri::command]
fn build_cancel(state: State<AppState>, job: String) -> Res<BuildStatus> {
	state.studio.build_cancel(&job)
}

#[tauri::command]
fn list_builds(state: State<AppState>) -> Vec<BuildStatus> {
	state.studio.list_builds()
}

#[tauri::command]
fn get_build_runtimes(state: State<AppState>) -> Res<Vec<RuntimeStatus>> {
	state.studio.get_build_runtimes()
}

/// Names the file a build carries for `runtime`; the Studio keeps it in Preferences.
#[tauri::command]
fn set_build_runtime(
	state: State<AppState>,
	runtime: String,
	path: Option<String>,
) -> Res<Vec<RuntimeStatus>> {
	state
		.studio
		.set_build_runtime(RuntimeKind::parse(&runtime)?, path.as_deref())
}

#[tauri::command]
fn check_project(state: State<AppState>) -> Res<Vec<Problem>> {
	state.studio.check_project()
}

#[tauri::command]
fn get_tauri(state: State<AppState>) -> Res<TauriView> {
	state.studio.tauri_view()
}

#[tauri::command]
fn import_tauri(
	state: State<AppState>,
	config: Option<String>,
	label: String,
) -> Res<TauriImportResult> {
	state
		.studio
		.tauri_import(config.as_deref(), &label, Source::Ui)
}

#[tauri::command]
fn set_tauri_settings(
	state: State<AppState>,
	change: TauriSettingsChange,
	label: String,
) -> Res<TauriView> {
	state.studio.tauri_set(change, &label, Source::Ui)
}

#[tauri::command]
fn list_media(state: State<AppState>) -> Res<Vec<MediaInfo>> {
	state.studio.list_media()
}

/// Async, so compressing the project's files runs off the thread that draws the window. It takes
/// the app handle, not `State`, because a borrowed `State` needs a lifetime the contract test's
/// parser does not read.
#[tauri::command]
async fn get_media_plan(
	app: tauri::AppHandle,
	id: String,
	overrides: Option<MediaEdit>,
) -> Res<MediaPlan> {
	app.state::<AppState>()
		.studio
		.media_plan(&id, overrides.as_ref())
}

/// What lands where for a target (D171). Async, so the retro install that reads the files runs off
/// the thread that draws the window.
#[tauri::command]
async fn get_install_tree(
	app: tauri::AppHandle,
	target: String,
	components: Option<Vec<String>>,
	against: Option<Vec<String>>,
) -> Res<InstallTree> {
	app.state::<AppState>()
		.studio
		.install_tree(&target, components.as_deref(), against.as_deref())
}

#[tauri::command]
fn add_media(state: State<AppState>, kind: MediaKind, label: String) -> Res<MediaInfo> {
	state.studio.add_media(kind, &label, Source::Ui)
}

#[tauri::command]
fn set_media(state: State<AppState>, id: String, edit: MediaEdit, label: String) -> Res<MediaInfo> {
	state.studio.set_media(&id, &edit, &label, Source::Ui)
}

#[tauri::command]
fn remove_media(state: State<AppState>, id: String, label: String) -> Res<()> {
	state.studio.remove_media(&id, &label, Source::Ui)
}

#[tauri::command]
fn list_templates(state: State<AppState>, kind: Option<TemplateKind>) -> Vec<TemplateInfo> {
	state.studio.list_templates(kind)
}

#[tauri::command]
fn check_template(state: State<AppState>, request: TemplateRequest) -> Res<Vec<TemplateProblem>> {
	state.studio.check_template(&request)
}

#[tauri::command]
fn preview_template(state: State<AppState>, request: TemplateRequest) -> Res<TemplatePreview> {
	state.studio.preview_template(&request)
}

#[tauri::command]
fn plan_template(state: State<AppState>, request: TemplateRequest) -> Res<TemplatePlan> {
	state.studio.plan_template(&request)
}

#[tauri::command]
fn apply_template(
	state: State<AppState>,
	request: TemplateRequest,
	label: Option<String>,
) -> Res<TemplatePlan> {
	state
		.studio
		.apply_template(&request, label.as_deref(), Source::Ui)
}

#[tauri::command]
fn new_theme(state: State<AppState>, theme: NewTheme, label: Option<String>) -> Res<TemplatePlan> {
	state.studio.new_theme(&theme, label.as_deref(), Source::Ui)
}

/// Lets the web view load each of a theme's files through the asset protocol, and no others.
fn allow_assets(app: &tauri::AppHandle, view: &ThemeView) -> Res<()> {
	let scope = app.asset_protocol_scope();
	for asset in &view.assets {
		scope.allow_file(&asset.path).map_err(internal)?;
	}
	Ok(())
}

#[tauri::command]
fn list_themes(state: State<AppState>) -> Res<Vec<ThemeSummary>> {
	state.studio.list_themes()
}

#[tauri::command]
fn get_theme(app: tauri::AppHandle, state: State<AppState>, id: String) -> Res<ThemeView> {
	let view = state.studio.get_theme(&id)?;
	allow_assets(&app, &view)?;
	Ok(view)
}

#[tauri::command]
fn update_theme(
	app: tauri::AppHandle,
	state: State<AppState>,
	id: String,
	edit: ThemeEdit,
	label: String,
) -> Res<ThemeView> {
	let view = state.studio.update_theme(&id, &edit, &label, Source::Ui)?;
	allow_assets(&app, &view)?;
	Ok(view)
}

#[tauri::command]
fn import_asset(
	state: State<AppState>,
	theme: String,
	source: String,
	name: Option<String>,
	label: String,
) -> Res<AssetResult> {
	state.studio.import_asset(
		&theme,
		&PathBuf::from(source),
		name.as_deref(),
		&label,
		Source::Ui,
	)
}

#[tauri::command]
fn remove_asset(
	state: State<AppState>,
	theme: String,
	name: String,
	label: String,
) -> Res<AssetResult> {
	state.studio.remove_asset(&theme, &name, &label, Source::Ui)
}

#[tauri::command]
fn history(state: State<AppState>) -> HistoryView {
	state.studio.history()
}

#[tauri::command]
fn undo(state: State<AppState>) -> Res<HistoryView> {
	state.studio.undo(Source::Ui)
}

#[tauri::command]
fn redo(state: State<AppState>) -> Res<HistoryView> {
	state.studio.redo(Source::Ui)
}

/// Where the agent server listens, or nothing while it is off. The token is a separate request.
#[tauri::command]
fn mcp_info(agent: State<Agent>) -> Option<McpInfo> {
	agent.info()
}

/// Why the agent server is not running although it is switched on, such as a taken port.
#[tauri::command]
fn mcp_error(agent: State<Agent>) -> Option<String> {
	agent.error()
}

/// The token, shown only when a person asks for it. It is never logged.
#[tauri::command]
fn mcp_token(agent: State<Agent>) -> Option<String> {
	agent.token()
}

#[tauri::command]
fn mcp_regenerate_token(agent: State<Agent>) -> Res<String> {
	agent.regenerate_token()
}

#[tauri::command]
fn app_info(app: tauri::AppHandle) -> Res<AppInfo> {
	let log_dir = app.path().app_log_dir().map_err(internal)?;
	Ok(AppInfo {
		version: app.package_info().version.to_string(),
		settings_file: settings::file(&app)
			.map_err(internal)?
			.to_string_lossy()
			.into_owned(),
		log_dir: log_dir.to_string_lossy().into_owned(),
	})
}

/// Shows the settings file or the log folder in the file manager. Only these two places can be asked for.
#[tauri::command]
fn reveal(app: tauri::AppHandle, what: String) -> Res<()> {
	let path = match what.as_str() {
		"settings" => {
			let file = settings::file(&app).map_err(internal)?;
			if let Some(dir) = file.parent() {
				std::fs::create_dir_all(dir).map_err(|e| StudioError::io(dir, e))?;
			}
			file
		}
		"logs" => {
			let dir = app.path().app_log_dir().map_err(internal)?;
			std::fs::create_dir_all(&dir).map_err(|e| StudioError::io(&dir, e))?;
			dir
		}
		other => {
			return Err(StudioError::new(
				ErrorKind::InvalidInput,
				format!("cannot show `{other}`"),
			));
		}
	};
	tools::reveal(&path).map_err(|e| StudioError::new(ErrorKind::Io, e))
}

/// Shows what a build wrote, a file or its folder, in the file manager. Only a path inside the output
/// folder of a build this session ran can be asked for.
#[tauri::command]
fn reveal_build_output(state: State<AppState>, path: String) -> Res<()> {
	let roots: Vec<PathBuf> = state
		.studio
		.list_builds()
		.iter()
		.flat_map(|build| build.results.iter())
		.filter_map(|result| result.report.as_ref())
		.map(|report| PathBuf::from(&report.out_dir))
		.collect();
	let wanted = std::path::Path::new(&path);
	if !tools::inside_any(&roots, wanted) {
		return Err(StudioError::new(
			ErrorKind::InvalidInput,
			format!("`{path}` is not in the output of a build"),
		));
	}
	tools::reveal(wanted).map_err(|e| StudioError::new(ErrorKind::Io, e))
}

// ---- components, targets and staged files (WP-STU-20) -------------------------------------

#[tauri::command]
fn target_catalogue(state: State<AppState>) -> Vec<li_studio::TargetKind> {
	state.studio.target_catalogue()
}

#[tauri::command]
fn outputs_for(
	state: State<AppState>,
	target: String,
	renderer: Option<String>,
) -> Res<Vec<li_studio::OutputSpec>> {
	state.studio.outputs_for(&target, renderer.as_deref())
}

#[tauri::command]
fn list_dest_placeholders(
	state: State<AppState>,
	target: String,
) -> Res<Vec<li_studio::sources::Placeholder>> {
	state.studio.list_dest_placeholders(&target)
}

#[tauri::command]
fn list_shortcut_places(
	state: State<AppState>,
	target: String,
) -> Res<Vec<li_studio::sources::ShortcutPlace>> {
	state.studio.list_shortcut_places(&target)
}

#[tauri::command]
fn get_components(state: State<AppState>) -> Res<Vec<li_studio::components_edit::ComponentView>> {
	state.studio.get_components()
}

#[tauri::command]
fn add_component(
	state: State<AppState>,
	component: li_studio::components_edit::ComponentData,
	label: String,
) -> Res<li_studio::components_edit::ComponentView> {
	state.studio.add_component(component, &label, Source::Ui)
}

#[tauri::command]
fn update_component(
	state: State<AppState>,
	id: String,
	patch: li_studio::components_edit::ComponentPatch,
	label: String,
) -> Res<li_studio::components_edit::ComponentView> {
	state
		.studio
		.update_component(&id, &patch, &label, Source::Ui)
}

#[tauri::command]
fn move_component(
	state: State<AppState>,
	id: String,
	index: usize,
	label: String,
) -> Res<Vec<li_studio::components_edit::ComponentView>> {
	state.studio.move_component(&id, index, &label, Source::Ui)
}

#[tauri::command]
fn rename_component(
	state: State<AppState>,
	id: String,
	new_id: String,
	label: String,
) -> Res<li_studio::components_edit::RenameReport> {
	state
		.studio
		.rename_component(&id, &new_id, &label, Source::Ui)
}

#[tauri::command]
fn split_component_for_target(
	state: State<AppState>,
	component: String,
	target: String,
	label: String,
) -> Res<li_studio::components_edit::ComponentView> {
	state
		.studio
		.split_component_for_target(&component, &target, &label, Source::Ui)
}

#[tauri::command]
fn remove_component(
	state: State<AppState>,
	id: String,
	label: String,
) -> Res<li_studio::components_edit::RenameReport> {
	state.studio.remove_component(&id, &label, Source::Ui)
}

#[tauri::command]
fn get_targets(state: State<AppState>) -> Res<Vec<li_studio::targets_edit::TargetView>> {
	state.studio.get_targets()
}

#[tauri::command]
fn get_product(state: State<AppState>) -> Res<li_studio::product::ProductView> {
	state.studio.get_product()
}

#[tauri::command]
fn set_product_field(
	state: State<AppState>,
	field: String,
	value: String,
	label: String,
) -> Res<li_studio::product::ProductView> {
	state
		.studio
		.set_product_field(&field, &value, &label, Source::Ui)
}

#[tauri::command]
fn set_product_icon(
	state: State<AppState>,
	field: String,
	path: Option<String>,
	label: String,
) -> Res<li_studio::product::ProductView> {
	state.studio.set_product_icon(
		&field,
		path.as_deref().map(std::path::Path::new),
		&label,
		Source::Ui,
	)
}

#[tauri::command]
fn installer_identity(
	state: State<AppState>,
	target: String,
) -> Res<li_studio::product::IdentityView> {
	state.studio.installer_identity(&target)
}

#[tauri::command]
fn add_target(
	state: State<AppState>,
	target: li_studio::targets_edit::TargetData,
	label: String,
) -> Res<li_studio::targets_edit::TargetView> {
	state.studio.add_target(target, &label, Source::Ui)
}

#[tauri::command]
fn update_target(
	state: State<AppState>,
	target: String,
	patch: li_studio::targets_edit::TargetPatch,
	label: String,
) -> Res<li_studio::targets_edit::TargetView> {
	state
		.studio
		.update_target(&target, &patch, &label, Source::Ui)
}

#[tauri::command]
fn move_target(
	state: State<AppState>,
	target: String,
	index: usize,
	label: String,
) -> Res<Vec<li_studio::targets_edit::TargetView>> {
	state.studio.move_target(&target, index, &label, Source::Ui)
}

#[tauri::command]
fn rename_target(
	state: State<AppState>,
	target: String,
	new_id: String,
	label: String,
) -> Res<li_studio::components_edit::RenameReport> {
	state
		.studio
		.rename_target(&target, &new_id, &label, Source::Ui)
}

#[tauri::command]
fn remove_target(
	state: State<AppState>,
	target: String,
	label: String,
) -> Res<li_studio::components_edit::RenameReport> {
	state.studio.remove_target(&target, &label, Source::Ui)
}

#[tauri::command]
fn set_target_components(
	state: State<AppState>,
	target: String,
	components: Vec<String>,
	label: String,
) -> Res<li_studio::targets_edit::TargetView> {
	state
		.studio
		.set_target_components(&target, &components, &label, Source::Ui)
}

#[tauri::command]
fn list_runtime_options(
	state: State<AppState>,
	target: String,
) -> Res<Vec<li_studio::runtime_edit::RuntimeChoice>> {
	state.studio.list_runtime_options(&target)
}

#[tauri::command]
fn get_target_runtime(
	state: State<AppState>,
	target: String,
) -> Res<li_studio::runtime_edit::TargetRuntime> {
	state.studio.get_target_runtime(&target)
}

#[tauri::command]
fn set_target_runtime(
	state: State<AppState>,
	target: String,
	option: String,
	theme: Option<String>,
	outputs: Option<Vec<String>>,
	label: String,
) -> Res<li_studio::runtime_edit::TargetRuntime> {
	state.studio.set_target_runtime(
		&target,
		&option,
		theme.as_deref(),
		outputs.as_deref(),
		&label,
		Source::Ui,
	)
}

#[tauri::command]
fn set_target_runtime_field(
	state: State<AppState>,
	target: String,
	key: String,
	value: String,
	label: String,
) -> Res<li_studio::runtime_edit::TargetRuntime> {
	state
		.studio
		.set_target_runtime_field(&target, &key, &value, &label, Source::Ui)
}

#[tauri::command]
fn check_runtime_field(
	state: State<AppState>,
	target: String,
	key: String,
	value: String,
) -> Res<li_studio::runtime_edit::FieldCheck> {
	state.studio.check_runtime_field(&target, &key, &value)
}

#[tauri::command]
fn set_target_fallback(
	state: State<AppState>,
	target: String,
	fallback: Option<String>,
	label: String,
) -> Res<li_studio::runtime_edit::TargetRuntime> {
	state
		.studio
		.set_target_fallback(&target, fallback.as_deref(), &label, Source::Ui)
}

#[tauri::command]
fn add_classic_fallback(
	state: State<AppState>,
	target: String,
	label: String,
) -> Res<li_studio::runtime_edit::TargetRuntime> {
	state
		.studio
		.add_classic_fallback(&target, &label, Source::Ui)
}

#[tauri::command]
fn match_sources(
	state: State<AppState>,
	from: String,
	target: String,
) -> Res<li_studio::sources::SourceMatches> {
	state.studio.match_sources(&from, &target)
}

#[tauri::command]
fn expand_component(
	state: State<AppState>,
	component: String,
	target: String,
) -> Res<li_studio::sources::ComponentLanding> {
	state.studio.expand_component(&component, &target)
}

#[tauri::command]
fn expand_target(state: State<AppState>, target: String) -> Res<li_studio::sources::TargetLanding> {
	state.studio.expand_target(&target)
}

#[tauri::command]
fn list_unstaged(state: State<AppState>) -> Res<Vec<li_studio::staging::UnstagedRow>> {
	state.studio.list_unstaged()
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn stage_files(
	state: State<AppState>,
	component: String,
	rule: usize,
	target: String,
	paths: Vec<String>,
	mode: Option<li_studio::staging::StageMode>,
	replace: Option<bool>,
	label: String,
) -> Res<li_studio::staging::StageStarted> {
	let request = li_studio::staging::StageRequest {
		component,
		rule,
		target,
		paths,
		mode: mode.unwrap_or_default(),
		replace: replace.unwrap_or(false),
	};
	state.studio.stage_files(&request, &label, Source::Ui)
}

#[tauri::command]
fn stage_status(state: State<AppState>, job: String) -> Res<li_studio::JobProgress> {
	state.studio.stage_status(&job)
}

#[tauri::command]
fn stage_cancel(state: State<AppState>, job: String) -> Res<bool> {
	state.studio.stage_cancel(&job)
}

#[tauri::command]
fn list_staged(state: State<AppState>) -> Res<li_studio::staging::StagedList> {
	state.studio.list_staged()
}

#[tauri::command]
fn unstage_files(
	state: State<AppState>,
	paths: Vec<String>,
	force: Option<bool>,
) -> Res<li_studio::staging::UnstageResult> {
	state.studio.unstage_files(
		&paths,
		force.unwrap_or(false),
		"Removed staged files",
		Source::Ui,
	)
}

#[tauri::command]
fn refresh_staged(
	state: State<AppState>,
	paths: Option<Vec<String>>,
) -> Res<li_studio::staging::StageStarted> {
	state
		.studio
		.refresh_staged(paths.as_deref(), "Refreshed staged files", Source::Ui)
}

/// Lets the web view load one staged file through the asset protocol, and no other: a thumbnail of
/// a bitmap or an icon. Only a path `list_staged` names is allowed; the answer is its absolute path.
#[tauri::command]
fn grant_staged_asset(app: tauri::AppHandle, state: State<AppState>, path: String) -> Res<String> {
	let staged = state.studio.list_staged()?;
	let file = staged
		.files
		.iter()
		.find(|f| f.path == path)
		.ok_or_else(|| StudioError::NotFound(format!("staged file `{path}`")))?;
	app.asset_protocol_scope()
		.allow_file(&file.absolute)
		.map_err(internal)?;
	Ok(file.absolute.clone())
}

pub fn run() {
	let studio = Arc::new(Studio::new(Box::new(EngineBackend)));
	let agent = Agent::new(studio.clone());
	let initial = std::env::args()
		.nth(1)
		.or_else(|| std::env::var("LIMINAL_STUDIO_PROJECT").ok());

	#[cfg_attr(any(not(debug_assertions), windows), allow(unused_mut))]
	let mut builder = tauri::Builder::default();
	// The debug-only bridge that lets an automation client drive the running app.
	#[cfg(all(debug_assertions, not(windows)))]
	{
		builder = builder.plugin(tauri_plugin_mcp_bridge::init());
	}
	builder
		.plugin(
			tauri_plugin_log::Builder::new()
				.level(if cfg!(debug_assertions) {
					tauri_plugin_log::log::LevelFilter::Trace
				} else {
					tauri_plugin_log::log::LevelFilter::Info
				})
				.build(),
		)
		.plugin(tauri_plugin_dialog::init())
		.plugin(tauri_plugin_system_appearance::init())
		.plugin(windows::window_state_plugin())
		.manage(AppState {
			studio: studio.clone(),
		})
		.manage(agent)
		.setup(move |app| {
			let handle = app.handle().clone();
			settings::migrate_legacy_for(&handle);
			// The agent server follows the saved settings; its address is logged, its token never is.
			let saved = settings::file(&handle)
				.map(|path| settings::load(&path))
				.unwrap_or_default();
			let agent = app.state::<Agent>();
			match agent.apply(saved.mcp_enabled, saved.mcp_port) {
				Ok(()) => {
					if let Some(line) = agent.banner() {
						println!("{line}");
					}
				}
				// The agent card and Preferences show the reason too.
				Err(e) => eprintln!("Studio MCP server did not start: {e}"),
			}
			studio.load_build_runtimes(settings::build_runtimes(&saved));
			// The dry run follows edits in the background, unless Preferences turned that off (D166).
			studio.attach_live_preview();
			settings::apply_follow_edits(&studio, &saved);
			let preview_handle = handle.clone();
			studio.on_preview(move |event| {
				let _ = preview_handle.emit(PREVIEW_EVENT, event);
			});
			let job_handle = handle.clone();
			studio.on_job(move |status| {
				let _ = job_handle.emit(JOB_EVENT, status);
			});
			let keep_handle = handle.clone();
			studio.on_build_runtimes(move |runtimes| {
				settings::keep_build_runtimes(&keep_handle, runtimes);
			});
			// Where staged files came from is remembered on this machine, beside the settings.
			if let Ok(dir) = app.path().app_config_dir() {
				studio.set_origins_file(Some(dir.join("staging-origins.json")));
			}
			studio.on_change(move |event| {
				let _ = handle.emit(CHANGE_EVENT, event);
			});
			if let Some(path) = initial
				&& let Err(e) = studio.open(&PathBuf::from(&path))
			{
				eprintln!("could not open {path}: {e}");
			}
			if let Some(window) = app.get_webview_window("main") {
				let _ = window.set_focus();
			}
			Ok(())
		})
		.invoke_handler(tauri::generate_handler![
			open_project,
			project_summary,
			list_targets,
			list_layouts,
			list_binds,
			get_script_step,
			get_node_schema,
			list_pickable_files,
			list_art_presets,
			list_swatches,
			list_placeholders,
			check_prop,
			get_flow,
			set_flow,
			check_condition,
			walk_flow,
			compare_flow_targets,
			move_step,
			get_layout,
			get_layout_choice,
			set_layout,
			move_node,
			insert_node,
			read_script,
			write_script,
			test_script,
			check_script_syntax,
			run_preview,
			get_preview,
			tui_session_open,
			tui_session_key,
			tui_session_resize,
			tui_session_close,
			get_compiled_page,
			real_render_tools,
			real_render_key,
			real_render_start,
			real_render_status,
			real_render_cancel,
			get_build_plan,
			build_target,
			build_all,
			build_status,
			build_cancel,
			list_builds,
			get_build_runtimes,
			set_build_runtime,
			check_project,
			get_tauri,
			import_tauri,
			set_tauri_settings,
			list_media,
			get_media_plan,
			get_install_tree,
			add_media,
			set_media,
			remove_media,
			list_templates,
			check_template,
			preview_template,
			plan_template,
			apply_template,
			new_theme,
			list_themes,
			get_theme,
			update_theme,
			import_asset,
			remove_asset,
			target_catalogue,
			outputs_for,
			list_dest_placeholders,
			list_shortcut_places,
			get_components,
			add_component,
			update_component,
			move_component,
			rename_component,
			split_component_for_target,
			remove_component,
			get_targets,
			get_product,
			set_product_field,
			set_product_icon,
			installer_identity,
			add_target,
			update_target,
			move_target,
			rename_target,
			remove_target,
			set_target_components,
			list_runtime_options,
			get_target_runtime,
			set_target_runtime,
			set_target_runtime_field,
			check_runtime_field,
			set_target_fallback,
			add_classic_fallback,
			match_sources,
			expand_component,
			expand_target,
			list_unstaged,
			stage_files,
			stage_status,
			stage_cancel,
			list_staged,
			unstage_files,
			refresh_staged,
			grant_staged_asset,
			history,
			undo,
			redo,
			mcp_info,
			mcp_error,
			mcp_token,
			mcp_regenerate_token,
			app_info,
			reveal,
			reveal_build_output,
			settings::read_settings,
			settings::write_settings,
			settings::reset_settings,
			windows::open_window,
		])
		.run(tauri::generate_context!())
		.expect("error while running the Studio");
}
