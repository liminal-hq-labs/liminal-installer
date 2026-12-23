// The Studio's editing core: project files, shared undo history, the engine trait and MCP.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Everything the Studio does that is not drawing. The Tauri shell and the MCP server both
//! call [`Studio`], so a change made by a person or an agent goes through one undo history
//! and raises one event.

// The MCP tool list is one large `json!` literal.
#![recursion_limit = "256"]

pub mod backend;
pub mod build_jobs;
pub mod checks;
pub mod compiled;
pub mod components_edit;
pub mod conditions;
pub mod engine;
pub mod error;
pub mod flow_edit;
pub mod history;
pub mod icon_png;
pub mod inspector;
pub mod install_tree;
pub mod layout_checks;
pub mod layout_move;
pub mod layouts;
pub mod live_preview;
pub mod mcp;
pub mod mcp_authoring;
pub mod media;
pub mod mock;
pub mod product;
pub mod project;
pub mod realrender;
pub mod resolve;
pub mod runtime_edit;
pub mod scaffold;
pub mod screens;
pub mod script_step;
pub mod sources;
pub mod staging;
pub mod studio;
pub mod targets_edit;
pub mod tauri;
pub mod templates;
pub mod theme_edit;
pub mod tui;
pub mod walk;

pub use backend::{
	BackendError, HookInfo, Preview, PreviewStep, Problem, ProblemAt, Screenshot, ScriptReport,
	Severity, StudioBackend,
};
pub use build_jobs::check_winui_shell;
pub use build_jobs::{
	BuildCause, BuildKind, BuildPlan, BuildRuntimes, BuildState, BuildStatus, CauseKind,
	RuntimeKind, RuntimeStatus, TargetBuild,
};
pub use compiled::{CompiledDifference, CompiledItem, CompiledPage, CompiledWidget};
pub use conditions::{ConditionCheck, ConditionCompletion, ConditionSpan};
pub use engine::EngineBackend;
pub use error::{ErrorKind, ErrorPayload, StudioError};
pub use flow_edit::FlowRow;
pub use history::{Change, Entry, EntrySummary, History, Source};
pub use inspector::{
	ArtPreset, FileKind, NoteSeverity, PickableFile, PlaceholderInfo, PropCheck, PropNote, Swatch,
};
pub use install_tree::{
	InstallTree, TreeChange, TreeComponent, TreeDiskLink, TreeDropped, TreeEntry, TreeEntryKind,
	TreeRegKind, TreeRegistration, TreeRoot, TreeSource, TreeTotals,
};
pub use layout_move::{NodeEdit, Placement};
pub use layouts::{BindOrigin, BindSuggestion, LayoutEntry};
pub use li_build::{JobProgress, OutputSpec, TargetKind};
pub use li_script::check::Diagnostic as ScriptDiagnostic;
pub use live_preview::{PreviewEvent, PreviewOutcome};
pub use mock::MockBackend;
pub use project::{Doc, DocKey, Project};
pub use realrender::{
	RealRenderImage, RealRenderJob, RealRenderKey, RealRenderTool, RenderOptions, RenderRunner,
	RenderSpec, RenderState, Runtime, Scheme, ShellRunner,
};
pub use script_step::ScriptStep;
pub use studio::{ChangeEvent, Studio};
pub use tauri::{TauriImportResult, TauriSettingsChange, TauriView};
pub use theme_edit::{
	AssetInfo, AssetKind, AssetResult, PageRow, SideImageInfo, SideLimits, ThemeEdit, ThemeProblem,
	ThemeSummary, ThemeView,
};
pub use tui::{TuiFrame, TuiKey, TuiKeyResult, TuiOpened, TuiOutcome};
pub use walk::{
	BranchTaken, CompareCell, CompareColumn, CompareStatus, FlowCompare, FlowWalk, Scenario,
	WalkStep,
};
