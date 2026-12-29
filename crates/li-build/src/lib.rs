// The build library: what `liminst build` runs, the checks it refuses on, runtimes and jobs.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! One build for every caller. `liminst`, the Studio and the MCP server all build through this
//! crate, so there is one set of outputs, one set of checks that a build refuses on, and one
//! way to find a runtime.
//!
//! - [`canvas_theme`]: the colour overrides a theme carries for the Lintel window.
//! - [`build`]: [`Builder`] and [`NativeBuilder`] write a target's outputs; [`report::build_target`]
//!   adds the partial folder, cancel and the [`BuildReport`].
//! - [`check`], [`diag`]: the project checks and their findings, with an optional structured
//!   location ([`DiagnosticAt`]).
//! - [`dos`], [`web`], [`winui`], [`canvas`]: the retro, web, WinUI 3 and canvas outputs.
//! - [`runtimes`]: finding a runtime's `SETUP.EXE`.
//! - [`runtime`]: the runtime options a target can choose, their facts and the per-Windows matrix.
//! - [`catalogue`]: the target ids and outputs as data.
//! - [`jobs`]: [`JobTable`], a worker thread per job with progress and cancel.
//!
//! This crate has no UI dependency. With the `ts` feature its wire types derive `ts_rs::TS`.

mod apps_icon;
pub mod build;
pub mod canvas;
pub mod canvas_linux;
pub mod canvas_theme;
pub mod catalogue;
pub mod check;
pub mod composite;
pub mod diag;
pub mod dos;
pub mod identity;
pub mod jobs;
pub mod proc;
pub mod progress;
pub mod project;
pub mod report;
pub mod runtime;
pub mod runtimes;
pub mod web;
pub mod winui;

pub use build::{BuildError, BuildRequest, Builder, BuiltArtefact, NativeBuilder};
pub use catalogue::{OutputSpec, TargetKind, ToolNeed, outputs_for, target_catalogue};
pub use check::{DefaultChecker, EngineChecker, ProjectChecker, check_project, gate};
pub use diag::{Diagnostic, DiagnosticAt, Report, Severity};
pub use jobs::{JobId, JobProgress, JobState, JobTable};
pub use progress::{Cancel, NoProgress, Phase, Progress};
pub use project::{LoadError, Project};
pub use report::{Artefact, BuildReport, build_target};
pub use runtimes::{RuntimeFound, RuntimeHints, RuntimeSource};
