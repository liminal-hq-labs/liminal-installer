// The data model shared by every Liminal Installer crate.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Serde types for the files in `SPEC.md`: the project (`installer.toml`, `components.toml`),
//! flows, themes and layouts, plan operations, receipts and feeds.

pub mod feed;
pub mod flow;
pub mod node_schema;
pub mod plan;
pub mod project;
pub mod receipt;
pub mod runtime;
pub mod tauri;
pub mod theme;

pub use feed::{Artefact, Feed, FeedProduct, Release};
pub use flow::{Branch, Flow, FlowError, Step, StepType};
pub use node_schema::{NodeKindSpec, NodeSchema, PropSpec, PropType, node_schema};
pub use plan::{AppsEntry, Operation, Plan, ReplacedEntry};
pub use project::{
	CAPABILITIES, Component, ComponentsFile, InstallerFile, PreCommand, Product, Scope, Target,
	UninstallSection,
};
pub use receipt::Receipt;
pub use runtime::{Accent, Backdrop, Look, Titlebar, Webview2Policy, Win32Options, WindowOptions};
pub use tauri::{
	External, InstallMode, TauriSection, TauriSnapshot, UpdateMode, Updates, Webview2Mode,
	Webview2Setting,
};
pub use theme::{Layout, Node, STAGE_LAYOUT, ThemeFile, Win32Look};
