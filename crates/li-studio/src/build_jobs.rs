// Builds from the Studio: a target built as a cancellable job over `li-build`, the plan before it and the runtime paths.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! `liminst build` and the Studio run one function, [`li_build::build_target`]. This module adds
//! what a window needs around it (D157, D158):
//!
//! - **A job.** A build runs on a [`JobTable`] worker, reports its phases and bytes, and is
//!   cancelled with [`Studio::build_cancel`]. Its outputs are written to a partial folder and moved
//!   into `<root>/build/<target id>/` only when it succeeds, so a cancelled or failed build leaves
//!   the last good outputs alone. A caller reads it by polling [`Studio::build_status`]; the shell
//!   also forwards every change as a `studio://job` event ([`Studio::on_job`]).
//! - **A gate.** The unified checks run first ([`li_build::gate`]). With errors the build does not
//!   start and the status is `refused`, with each error as a [`BuildCause`] naming the row at fault.
//! - **A plan.** [`Studio::get_build_plan`] says before the button is pressed what a build needs:
//!   the version (a project that reads it from a git tag with none asks for one), the runtimes and
//!   whether each was found.
//! - **No runtime builds.** `allow_runtime_build` is off. A missing `SETUP.EXE` is an error that
//!   names the three ways to supply one; the person picks a file, kept in Preferences
//!   ([`BuildRuntimes`]).
//! - **Build all.** One target at a time in the project's order, carrying on after a failure and
//!   ending with a summary in the status.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use li_build::dos::{Flavour, flavour_for};
use li_build::{
	BuildError, BuildReport, BuildRequest, Builder, Diagnostic, DiagnosticAt, JobProgress,
	JobState, JobTable, NativeBuilder, Phase, Progress, RuntimeHints, Severity, gate, runtimes,
};
use li_model::Target;
use li_model::project::VersionSource;
use li_package::PackageError;
use serde::{Deserialize, Serialize};

use crate::error::{ErrorKind, StudioError};
use crate::history::Source;
use crate::project::{Doc, DocKey};
use crate::studio::Studio;

/// How many finished builds the Studio keeps to answer `build_status` and `list_builds`.
const KEEP_BUILDS: usize = 40;

/// The most often a job's bytes and log lines raise an event.
const EVENT_EVERY: Duration = Duration::from_millis(100);

/// Where one build, or one target of a build all, is.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BuildState {
	/// Waiting its turn in a build all.
	Pending,
	Running,
	Done,
	Failed,
	Cancelled,
	/// The checks found errors, so the build did not start.
	Refused,
}

impl BuildState {
	fn finished(self) -> bool {
		!matches!(self, BuildState::Pending | BuildState::Running)
	}
}

/// One target or all of them.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BuildKind {
	Build,
	BuildAll,
}

/// What went wrong, in terms the Build panel can branch on.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CauseKind {
	/// A finding of the project checks (`code` names it).
	CheckError,
	/// A component's rule matches no file.
	MissingSource,
	/// No `SETUP.EXE` (or web runner) was found; the message names the ways to supply one.
	RuntimeMissing,
	/// A runtime that was named could not be read.
	RuntimeUnreadable,
	/// The project reads its version from a git tag and there is none.
	VersionNeeded,
	/// An external tool a format needs is not installed.
	ToolMissing,
	/// An external tool ran and failed.
	ToolFailed,
	/// The retro compiler stopped, at a flow step where it says so.
	CompileError,
	/// An output was skipped without failing the build, such as a floppy image the files do not fit.
	OutputNotBuilt,
	/// A file could not be read or written.
	Io,
	Other,
}

/// One reason a build did not start, failed or left an output out, with the row it concerns.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BuildCause {
	pub kind: CauseKind,
	/// The check's code, for a `check_error`.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub code: Option<String>,
	pub message: String,
	/// The file the finding is in, relative to the project.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub file: Option<String>,
	/// The component and rule, step, output or target at fault.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub at: Option<DiagnosticAt>,
}

/// What became of one target in a build.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TargetBuild {
	/// The target's `os-arch:renderer` id.
	pub target: String,
	pub state: BuildState,
	/// What was written, once it is `done`.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub report: Option<BuildReport>,
	/// Why it was refused or failed, or what it left out.
	pub causes: Vec<BuildCause>,
	/// A one-line account of a failure.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub message: Option<String>,
}

/// A build as the Build panel and `build_status` show it.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BuildStatus {
	/// The job's id, such as `job-3`.
	pub job: String,
	pub kind: BuildKind,
	pub version: String,
	pub state: BuildState,
	/// The target being built now.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub current: Option<String>,
	/// The stage it is in, once it has reported one.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub phase: Option<Phase>,
	/// What it is working on (an output, a file).
	pub item: String,
	/// Bytes done for the current item.
	#[ts(type = "number")]
	pub done: u64,
	/// Bytes in the current item, where known.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional, type = "number")]
	pub total: Option<u64>,
	/// The last lines of the build's log.
	pub log: Vec<String>,
	/// One entry per target, in build order.
	pub results: Vec<TargetBuild>,
	/// The summary of a finished build.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub message: Option<String>,
}

/// The `SETUP.EXE` and other files a build carries, as named in Preferences.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildRuntimes {
	/// The DOS `SETUP.EXE`.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub dos: Option<String>,
	/// The Win32 `SETUP.EXE`.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub win32: Option<String>,
	/// The Windows 3.1 `SETUP.EXE`.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub win16: Option<String>,
	/// The web runner a `web` target's bundle carries.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub web_runner: Option<String>,
	/// The `liminal-engine` a themed `.run` carries.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub engine: Option<String>,
	/// The folder of the WinUI 3 shell a `winui3` target's `setup.exe` carries.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub winui_shell: Option<String>,
	/// The Windows canvas runner (`liminal-canvas.exe`) a Windows `canvas` target's `setup.exe` carries.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub canvas_runner: Option<String>,
	/// The canvas runner built for this machine, which draws the Lintel previews.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub canvas_host_runner: Option<String>,
}

/// Which of the files in [`BuildRuntimes`].
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RuntimeKind {
	Dos,
	Win32,
	Win16,
	WebRunner,
	Engine,
	/// The WinUI 3 shell's folder (`LiminalSetup.exe`, `li_setup.dll` and the Windows App SDK).
	WinuiShell,
	/// The Windows canvas runner, `liminal-canvas.exe`.
	CanvasRunner,
	/// The canvas runner built for this machine, for previews.
	CanvasHostRunner,
}

impl RuntimeKind {
	pub const ALL: [RuntimeKind; 8] = [
		RuntimeKind::Dos,
		RuntimeKind::Win32,
		RuntimeKind::Win16,
		RuntimeKind::WebRunner,
		RuntimeKind::Engine,
		RuntimeKind::WinuiShell,
		RuntimeKind::CanvasRunner,
		RuntimeKind::CanvasHostRunner,
	];

	fn name(self) -> &'static str {
		match self {
			RuntimeKind::Dos => "dos",
			RuntimeKind::Win32 => "win32",
			RuntimeKind::Win16 => "win16",
			RuntimeKind::WebRunner => "web-runner",
			RuntimeKind::Engine => "engine",
			RuntimeKind::WinuiShell => "winui-shell",
			RuntimeKind::CanvasRunner => "canvas-runner",
			RuntimeKind::CanvasHostRunner => "canvas-host-runner",
		}
	}

	fn label(self) -> &'static str {
		match self {
			RuntimeKind::Dos => "DOS runtime",
			RuntimeKind::Win32 => "Win32 runtime",
			RuntimeKind::Win16 => "Windows 3.1 runtime",
			RuntimeKind::WebRunner => "Web runner",
			RuntimeKind::Engine => "liminal-engine",
			RuntimeKind::WinuiShell => "WinUI 3 shell",
			RuntimeKind::CanvasRunner => "Lintel runner",
			RuntimeKind::CanvasHostRunner => "Lintel runner for previews",
		}
	}

	fn flavour(self) -> Option<Flavour> {
		match self {
			RuntimeKind::Dos => Some(Flavour::Dos),
			RuntimeKind::Win32 => Some(Flavour::Win32),
			RuntimeKind::Win16 => Some(Flavour::Win16),
			_ => None,
		}
	}

	/// Parses the wire name (`dos`, `win32`, `win16`, `web-runner`, `engine`, `winui-shell`, `canvas-runner`,
	/// `canvas-host-runner`).
	pub fn parse(name: &str) -> Result<RuntimeKind, StudioError> {
		RuntimeKind::ALL
			.into_iter()
			.find(|k| k.name() == name)
			.ok_or_else(|| {
				StudioError::invalid(
					"runtime",
					format!(
						"`{name}` is not one of dos, win32, win16, web-runner, engine, winui-shell, canvas-runner or canvas-host-runner"
					),
				)
			})
	}
}

impl BuildRuntimes {
	fn get(&self, kind: RuntimeKind) -> Option<&str> {
		match kind {
			RuntimeKind::Dos => self.dos.as_deref(),
			RuntimeKind::Win32 => self.win32.as_deref(),
			RuntimeKind::Win16 => self.win16.as_deref(),
			RuntimeKind::WebRunner => self.web_runner.as_deref(),
			RuntimeKind::Engine => self.engine.as_deref(),
			RuntimeKind::WinuiShell => self.winui_shell.as_deref(),
			RuntimeKind::CanvasRunner => self.canvas_runner.as_deref(),
			RuntimeKind::CanvasHostRunner => self.canvas_host_runner.as_deref(),
		}
		.filter(|p| !p.is_empty())
	}

	fn set(&mut self, kind: RuntimeKind, path: Option<String>) {
		let slot = match kind {
			RuntimeKind::Dos => &mut self.dos,
			RuntimeKind::Win32 => &mut self.win32,
			RuntimeKind::Win16 => &mut self.win16,
			RuntimeKind::WebRunner => &mut self.web_runner,
			RuntimeKind::Engine => &mut self.engine,
			RuntimeKind::WinuiShell => &mut self.winui_shell,
			RuntimeKind::CanvasRunner => &mut self.canvas_runner,
			RuntimeKind::CanvasHostRunner => &mut self.canvas_host_runner,
		};
		*slot = path.filter(|p| !p.is_empty());
	}

	fn path(&self, kind: RuntimeKind) -> Option<PathBuf> {
		self.get(kind).map(PathBuf::from)
	}
}

/// Whether one runtime or tool a build carries was found, and where.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RuntimeStatus {
	pub kind: RuntimeKind,
	pub label: String,
	/// Whether a build of the target cannot go on without it.
	pub required: bool,
	pub found: bool,
	/// What Preferences names, when it names one.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub configured: Option<String>,
	/// Where it was found.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub path: Option<String>,
	/// `named` (Preferences), `environment`, `checkout`; the Studio never builds one.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub source: Option<String>,
	/// The file's SHA-256, which names this build of the runtime.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub build_id: Option<String>,
	/// What is missing and the ways to supply it.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub message: Option<String>,
}

/// What a build of one target needs, before it is started.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BuildPlan {
	/// The target's `os-arch:renderer` id.
	pub target: String,
	/// The version a build would use now, when it can be read.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub version: Option<String>,
	/// `literal`, `git-tag` or the name of another source.
	pub version_source: String,
	/// True when the version comes from a git tag and there is none: the panel asks for one.
	pub needs_version: bool,
	/// Where the outputs go.
	pub out_dir: String,
	/// The outputs a build writes.
	pub outputs: Vec<String>,
	/// The runtimes this target uses.
	pub runtimes: Vec<RuntimeStatus>,
	/// The errors the checks found; with any, a build is refused.
	pub blocking: Vec<BuildCause>,
}

/// The state a build keeps while it runs and after.
struct Record {
	status: BuildStatus,
	/// The `id` of each target, for the check that two builds do not write one folder.
	ids: Vec<String>,
	last_event: Instant,
}

type Shared = Arc<Mutex<Record>>;
type JobListener = Arc<dyn Fn(&BuildStatus) + Send + Sync>;
type RuntimeListener = Arc<dyn Fn(&BuildRuntimes) + Send + Sync>;

/// What the Studio holds for builds.
pub(crate) struct Builds {
	table: JobTable,
	records: Mutex<Vec<Shared>>,
	runtimes: Mutex<BuildRuntimes>,
	job_listeners: Mutex<Vec<JobListener>>,
	runtime_listeners: Mutex<Vec<RuntimeListener>>,
	builder: Mutex<Arc<dyn Builder + Send + Sync>>,
}

impl Default for Builds {
	fn default() -> Self {
		Builds {
			table: JobTable::new(),
			records: Mutex::new(Vec::new()),
			runtimes: Mutex::new(BuildRuntimes::default()),
			job_listeners: Mutex::new(Vec::new()),
			runtime_listeners: Mutex::new(Vec::new()),
			builder: Mutex::new(Arc::new(NativeBuilder)),
		}
	}
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
	m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Builds {
	/// Cancels every running build and forgets them all (a project was opened).
	pub(crate) fn clear(&self) {
		self.table.clear();
		lock(&self.records).clear();
	}

	/// The record's status with the job's live phase, bytes and log laid over it.
	fn snapshot(&self, record: &Shared) -> BuildStatus {
		let mut status = lock(record).status.clone();
		if let Some(job) = self.table.list().into_iter().find(|j| j.id == status.job) {
			overlay(&mut status, job);
		}
		status
	}

	fn publish(&self, record: &Shared) {
		let status = self.snapshot(record);
		let listeners: Vec<JobListener> = lock(&self.job_listeners).clone();
		for l in listeners {
			l(&status);
		}
	}

	/// Like [`Builds::publish`], at most once in [`EVENT_EVERY`].
	fn publish_throttled(&self, record: &Shared) {
		{
			let mut r = lock(record);
			if r.last_event.elapsed() < EVENT_EVERY {
				return;
			}
			r.last_event = Instant::now();
		}
		self.publish(record);
	}

	fn find(&self, job: &str) -> Option<Shared> {
		lock(&self.records)
			.iter()
			.find(|r| lock(r).status.job == job)
			.cloned()
	}

	/// The ids of the targets a running build is writing.
	fn busy(&self) -> Vec<String> {
		lock(&self.records)
			.iter()
			.filter_map(|r| {
				let r = lock(r);
				(!r.status.state.finished()).then(|| r.ids.clone())
			})
			.flatten()
			.collect()
	}
}

fn overlay(status: &mut BuildStatus, job: JobProgress) {
	status.phase = job.phase;
	status.item = job.item;
	status.done = job.done;
	status.total = job.total;
	status.log = job.log;
	// A job that stopped without the worker saying so (it panicked) is not still running.
	if !status.state.finished() {
		match job.state {
			JobState::Failed => status.state = BuildState::Failed,
			JobState::Cancelled => status.state = BuildState::Cancelled,
			_ => {}
		}
		if job.state == JobState::Failed && status.message.is_none() {
			status.message = job.error;
		}
	}
}

/// Sends a job's phases and bytes to its table entry and to the listeners.
struct Reporter<'a> {
	ctx: &'a li_build::jobs::JobContext,
	builds: &'a Builds,
	record: &'a Shared,
}

impl Progress for Reporter<'_> {
	fn phase(&self, phase: Phase, item: &str) {
		self.ctx.phase(phase, item);
		// Each stage is a line of the log, so a finished build has the story of what it did.
		self.ctx.log(format!("{} {item}", phase.name()).trim_end());
		self.builds.publish(self.record);
	}

	fn bytes(&self, done: u64, total: Option<u64>) {
		self.ctx.bytes(done, total);
		self.builds.publish_throttled(self.record);
	}

	fn log(&self, line: &str) {
		self.ctx.log(line);
		self.builds.publish_throttled(self.record);
	}
}

/// One target a build will write.
struct Item {
	target: Target,
	outputs: Vec<String>,
	/// The findings of a gate that already ran, so the job does not run it twice.
	checked: Option<Vec<Diagnostic>>,
}

fn at_target(target: &Target) -> DiagnosticAt {
	DiagnosticAt::target(target.id.clone())
}

fn gate_causes(diagnostics: &[Diagnostic]) -> Vec<BuildCause> {
	diagnostics
		.iter()
		.filter(|d| d.severity == Severity::Error)
		.map(|d| BuildCause {
			kind: CauseKind::CheckError,
			code: Some(d.code.clone()),
			message: d.message.clone(),
			file: d.file.clone(),
			at: d.at.as_deref().cloned(),
		})
		.collect()
}

/// The first backtick-quoted text after `marker`.
fn quoted_after<'a>(text: &'a str, marker: &str) -> Option<&'a str> {
	let rest = &text[text.find(marker)? + marker.len()..];
	let rest = &rest[rest.find('`')? + 1..];
	Some(&rest[..rest.find('`')?])
}

/// What a failed build means, with the row at fault where the error names one.
pub fn cause_of(error: &BuildError, target: &Target) -> BuildCause {
	let plain = |kind, message: String| BuildCause {
		kind,
		code: None,
		message,
		file: None,
		at: Some(at_target(target)),
	};
	match error {
		BuildError::Package(PackageError::MissingFile { component, from }) => BuildCause {
			at: Some(
				DiagnosticAt::component(component.clone())
					.with_rule(from.clone())
					.with_target(target.id.clone()),
			),
			..plain(CauseKind::MissingSource, error.to_string())
		},
		BuildError::Package(PackageError::ToolMissing(_)) => {
			plain(CauseKind::ToolMissing, error.to_string())
		}
		BuildError::Package(PackageError::ToolFailed { .. }) => {
			plain(CauseKind::ToolFailed, error.to_string())
		}
		BuildError::Package(PackageError::VersionNeeded(_)) => {
			plain(CauseKind::VersionNeeded, error.to_string())
		}
		BuildError::Package(PackageError::Io { .. }) => plain(CauseKind::Io, error.to_string()),
		BuildError::Package(_) => plain(CauseKind::Other, error.to_string()),
		BuildError::RuntimeMissing(message) => plain(CauseKind::RuntimeMissing, message.clone()),
		BuildError::Cancelled => plain(CauseKind::Other, error.to_string()),
		BuildError::Other(message) => classify(message, target),
	}
}

/// The causes `li-build` and the retro compiler word as plain messages.
fn classify(message: &str, target: &Target) -> BuildCause {
	let mut cause = BuildCause {
		kind: CauseKind::Other,
		code: None,
		message: message.to_owned(),
		file: None,
		at: Some(at_target(target)),
	};
	if message.starts_with("cannot read the ") && message.contains(" runtime ") {
		cause.kind = CauseKind::RuntimeUnreadable;
	} else if message.contains("output needs the Windows 3.1 runtime") {
		cause.kind = CauseKind::RuntimeMissing;
		let mut at = at_target(target);
		at.output = Some("floppy-1440".to_owned());
		cause.at = Some(at);
	} else if let Some(rest) = message.strip_prefix("flow ")
		&& let Some((flow, after)) = rest.split_once(", step ")
	{
		let step = after.split(':').next().unwrap_or(after);
		cause.kind = CauseKind::CompileError;
		let mut at = DiagnosticAt::step(flow, step);
		at.target = Some(target.id.clone());
		cause.at = Some(at);
	} else if message.contains("no file matches")
		&& let Some(component) = quoted_after(message, "component ")
		&& let Some(pattern) = quoted_after(message, "no file matches ")
	{
		cause.kind = CauseKind::MissingSource;
		cause.at = Some(
			DiagnosticAt::component(component)
				.with_rule(pattern)
				.with_target(target.id.clone()),
		);
	} else if li_build::dos::flavour_for(target).is_some() {
		cause.kind = CauseKind::CompileError;
	}
	cause
}

/// What a finished build left out without failing: an output that was skipped.
fn left_out(report: &BuildReport, target: &Target) -> Vec<BuildCause> {
	report
		.artefacts
		.iter()
		.filter(|a| a.path.is_none())
		.filter_map(|a| {
			let note = a.note.as_ref()?;
			let mut at = at_target(target);
			at.output = Some(a.kind.clone());
			Some(BuildCause {
				kind: CauseKind::OutputNotBuilt,
				code: None,
				message: format!("{}: {note}", a.kind),
				file: None,
				at: Some(at),
			})
		})
		.collect()
}

fn engine_err(e: li_engine::EngineError) -> StudioError {
	StudioError::new(ErrorKind::InvalidInput, e)
}

fn find_target<'a>(eng: &'a li_engine::Project, id: &str) -> Result<&'a Target, StudioError> {
	eng.installer
		.targets
		.iter()
		.find(|t| t.full_id() == id)
		.or_else(|| eng.target(id))
		.ok_or_else(|| StudioError::NotFound(format!("target `{id}`")))
}

fn outputs_of(target: &Target, requested: &[String]) -> Vec<String> {
	if !requested.is_empty() {
		requested.to_vec()
	} else if !target.outputs.is_empty() {
		target.outputs.clone()
	} else {
		li_build::build::default_outputs(&target.id)
	}
}

/// How a runtime of `kind` is looked for: the path saved in Preferences first, then the usual
/// folders. The runtime status and a real render both use this, and never build.
pub(crate) fn runtime_hints(
	kind: RuntimeKind,
	runtimes: &BuildRuntimes,
	root: &Path,
) -> RuntimeHints {
	RuntimeHints {
		named: runtimes.path(kind),
		search_from: RuntimeHints::from_environment(root),
		allow_build: false,
		..RuntimeHints::default()
	}
}

fn source_name(source: li_build::RuntimeSource) -> &'static str {
	match source {
		li_build::RuntimeSource::Named => "named",
		li_build::RuntimeSource::Environment => "environment",
		li_build::RuntimeSource::Checkout => "checkout",
		li_build::RuntimeSource::Built => "built",
	}
}

/// The status of a runtime of `kind`, found as a build finds it and never built.
fn runtime_status(
	kind: RuntimeKind,
	required: bool,
	runtimes: &BuildRuntimes,
	root: &Path,
) -> RuntimeStatus {
	let configured = runtimes.get(kind).map(str::to_owned);
	let mut status = RuntimeStatus {
		kind,
		label: kind.label().to_owned(),
		required,
		found: false,
		configured: configured.clone(),
		path: None,
		source: None,
		build_id: None,
		message: None,
	};
	if kind == RuntimeKind::WinuiShell {
		// A folder, found as a build finds it: the path named, the environment, a checkout's publish folder.
		let hints = runtime_hints(kind, runtimes, root);
		match runtimes::find_winui_shell(&hints) {
			Ok(found) => {
				status.found = true;
				status.path = Some(found.path.display().to_string());
				status.source = Some(source_name(found.source).to_owned());
				status.build_id = Some(found.build_id);
			}
			Err(e) => status.message = Some(e.to_string()),
		}
		return status;
	}
	if matches!(
		kind,
		RuntimeKind::CanvasRunner | RuntimeKind::CanvasHostRunner
	) {
		// One program, found as a build finds it: the path named, the environment, a checkout's release build.
		let hints = runtime_hints(kind, runtimes, root);
		let found = if kind == RuntimeKind::CanvasRunner {
			runtimes::find_canvas_runner(&hints)
		} else {
			runtimes::find_canvas_host_runner(&hints)
		};
		match found {
			Ok(found) => {
				status.found = true;
				status.path = Some(found.path.display().to_string());
				status.source = Some(source_name(found.source).to_owned());
				status.build_id = Some(found.build_id);
			}
			Err(e) => status.message = Some(e.to_string()),
		}
		return status;
	}
	let Some(flavour) = kind.flavour() else {
		// The web runner and the engine are files a person names; with none, a build carries a
		// placeholder or a plain `.run`.
		match configured {
			Some(path) if Path::new(&path).is_file() => {
				status.found = true;
				status.path = Some(path);
				status.source = Some("named".to_owned());
			}
			Some(path) => status.message = Some(format!("`{path}` is not a file")),
			None => {
				status.message = Some(match kind {
					RuntimeKind::WebRunner => {
						"none chosen: the bundle holds a placeholder instead of the runner"
							.to_owned()
					}
					_ => "none chosen: the `.run` only extracts the files".to_owned(),
				});
			}
		}
		return status;
	};
	let hints = runtime_hints(kind, runtimes, root);
	match runtimes::find(flavour, &hints) {
		Ok(found) => {
			status.found = true;
			status.path = Some(found.path.display().to_string());
			status.source = Some(source_name(found.source).to_owned());
			status.build_id = Some(found.build_id);
		}
		Err(e) => status.message = Some(e.to_string()),
	}
	status
}

/// Whether `path` is the WinUI 3 shell's folder, with the reason when it is not (for the settings file's own check).
pub fn check_winui_shell(path: &str) -> Result<(), String> {
	runtimes::scan_winui_shell(Path::new(path)).map(|_| ())
}

/// A `SETUP.EXE` or runner a person names must be a file that exists; the WinUI 3 shell, a folder that holds it.
fn check_file(kind: RuntimeKind, path: &str) -> Result<(), StudioError> {
	if path.contains('\0') || path.contains('\n') {
		return Err(StudioError::invalid(kind.label(), "not a valid path"));
	}
	if kind == RuntimeKind::WinuiShell {
		// A folder: the shell's, with its program and library.
		return runtimes::scan_winui_shell(Path::new(path))
			.map(|_| ())
			.map_err(|e| StudioError::invalid(kind.label(), e));
	}
	if Path::new(path).is_file() {
		Ok(())
	} else {
		Err(StudioError::invalid(
			kind.label(),
			format!("`{path}` is not a file"),
		))
	}
}

/// `installer.toml` with `product.version` set to a literal, its layout and comments kept.
fn with_version(text: &str, version: &str) -> Result<String, StudioError> {
	let mut doc: toml_edit::DocumentMut = text
		.parse()
		.map_err(|e| StudioError::invalid("installer.toml", e))?;
	let product = doc
		.get_mut("product")
		.and_then(|p| p.as_table_like_mut())
		.ok_or_else(|| StudioError::invalid("installer.toml", "it has no [product] table"))?;
	let mut value = toml_edit::Value::from(version);
	match product.get_mut("version") {
		// Replacing the item in place keeps the key's spacing and the comment after the value.
		Some(slot) => {
			if let Some(old) = slot.as_value() {
				*value.decor_mut() = old.decor().clone();
			}
			*slot = toml_edit::Item::Value(value);
		}
		None => {
			value.decor_mut().set_prefix(" ");
			product.insert("version", toml_edit::Item::Value(value));
		}
	}
	Ok(doc.to_string())
}

impl Studio {
	/// Calls `f` with a build's status when it starts, moves to another phase, makes progress (at
	/// most ten times a second) and ends. The shell forwards these as `studio://job`.
	pub fn on_job(&self, f: impl Fn(&BuildStatus) + Send + Sync + 'static) {
		lock(&self.builds.job_listeners).push(Arc::new(f));
	}

	/// Calls `f` after [`Studio::set_build_runtime`] changes a path, so the shell can keep it in
	/// Preferences. Not called by [`Studio::load_build_runtimes`].
	pub fn on_build_runtimes(&self, f: impl Fn(&BuildRuntimes) + Send + Sync + 'static) {
		lock(&self.builds.runtime_listeners).push(Arc::new(f));
	}

	/// Replaces the builder, so a test can run a build with a stand-in that is quick and cancellable.
	pub fn set_builder(&self, builder: Arc<dyn Builder + Send + Sync>) {
		*lock(&self.builds.builder) = builder;
	}

	/// The runtime paths builds use now.
	pub fn build_runtimes(&self) -> BuildRuntimes {
		lock(&self.builds.runtimes).clone()
	}

	/// Sets every runtime path from Preferences, as the shell does when it starts and when the
	/// settings change. It does not call the listeners.
	pub fn load_build_runtimes(&self, runtimes: BuildRuntimes) {
		*lock(&self.builds.runtimes) = runtimes;
	}

	/// Names the file a build carries for `kind`, or clears it with `None`. The file must exist.
	/// The change reaches Preferences through [`Studio::on_build_runtimes`].
	pub fn set_build_runtime(
		&self,
		kind: RuntimeKind,
		path: Option<&str>,
	) -> Result<Vec<RuntimeStatus>, StudioError> {
		if let Some(p) = path.filter(|p| !p.is_empty()) {
			check_file(kind, p)?;
		}
		let now = {
			let mut runtimes = lock(&self.builds.runtimes);
			runtimes.set(kind, path.map(str::to_owned));
			runtimes.clone()
		};
		let listeners: Vec<RuntimeListener> = lock(&self.builds.runtime_listeners).clone();
		for l in listeners {
			l(&now);
		}
		self.get_build_runtimes()
	}

	/// Every runtime a build can carry and whether it is found, as a build would find it. A
	/// runtime is looked for beside the open project and the program; none is built.
	pub fn get_build_runtimes(&self) -> Result<Vec<RuntimeStatus>, StudioError> {
		let root = self.with_project(|p| Ok(p.root.clone()))?;
		let runtimes = self.build_runtimes();
		Ok(RuntimeKind::ALL
			.into_iter()
			.map(|k| runtime_status(k, false, &runtimes, &root))
			.collect())
	}

	fn engine_project(&self) -> Result<li_engine::Project, StudioError> {
		let root = self.with_project(|p| Ok(p.root.clone()))?;
		li_engine::Project::load_installer_dir(&root).map_err(engine_err)
	}

	/// What a build of `target` needs and whether it can start: the version it would use, the
	/// outputs, each runtime found or missing, and the errors that would refuse it.
	pub fn get_build_plan(&self, target: &str) -> Result<BuildPlan, StudioError> {
		let eng = self.engine_project()?;
		let t = find_target(&eng, target)?.clone();
		let runtimes = self.build_runtimes();
		let outputs = outputs_of(&t, &[]);
		let (version_source, version) = match &eng.installer.product.version {
			VersionSource::Literal(v) => ("literal".to_owned(), Some(v.clone())),
			VersionSource::From { from } => (
				from.clone(),
				li_build::build::resolve_version(&eng, None).ok(),
			),
		};
		let mut statuses = Vec::new();
		if let Some(flavour) = flavour_for(&t) {
			let kind = match flavour {
				Flavour::Dos => RuntimeKind::Dos,
				Flavour::Win32 => RuntimeKind::Win32,
				Flavour::Win16 => RuntimeKind::Win16,
			};
			statuses.push(runtime_status(
				kind,
				flavour != Flavour::Win16,
				&runtimes,
				&eng.root,
			));
		} else if t.renderer == "web" {
			statuses.push(runtime_status(
				RuntimeKind::WebRunner,
				false,
				&runtimes,
				&eng.root,
			));
		} else if t.renderer == "winui3" {
			// The one-file setup is the Win32 first stage with the shell's folder inside it (D232).
			statuses.push(runtime_status(
				RuntimeKind::Win32,
				true,
				&runtimes,
				&eng.root,
			));
			statuses.push(runtime_status(
				RuntimeKind::WinuiShell,
				false,
				&runtimes,
				&eng.root,
			));
		} else if t.renderer == "canvas" && t.id == "windows-x86_64" {
			// The same one-file setup, with the canvas runner inside it (D266).
			statuses.push(runtime_status(
				RuntimeKind::Win32,
				true,
				&runtimes,
				&eng.root,
			));
			statuses.push(runtime_status(
				RuntimeKind::CanvasRunner,
				false,
				&runtimes,
				&eng.root,
			));
		} else if outputs.iter().any(|o| o == "run") {
			statuses.push(runtime_status(
				RuntimeKind::Engine,
				false,
				&runtimes,
				&eng.root,
			));
		}
		let checked = gate(&eng, &t.full_id());
		Ok(BuildPlan {
			target: t.full_id(),
			needs_version: version.is_none(),
			version,
			version_source,
			out_dir: eng.root.join("build").join(&t.id).display().to_string(),
			outputs,
			runtimes: statuses,
			blocking: gate_causes(&checked.diagnostics),
		})
	}

	/// The version a build uses: the one asked for, or the project's. Saving a version asked for
	/// writes it as the project's literal `version`, one undoable entry.
	fn build_version(
		&self,
		eng: &li_engine::Project,
		asked: Option<&str>,
		save: bool,
		source: Source,
	) -> Result<String, StudioError> {
		let asked = asked.map(str::trim).filter(|v| !v.is_empty());
		let version = li_build::build::resolve_version(eng, asked).map_err(|e| match e {
			BuildError::Other(m) if m.contains("git tag") => StudioError::new(
				ErrorKind::InvalidInput,
				"the version comes from a git tag, but none was found: enter a version to build with",
			),
			other => StudioError::new(ErrorKind::InvalidInput, other),
		})?;
		if save && asked.is_some() {
			let root = self.with_project(|p| Ok(p.root.clone()))?;
			let path = root.join("installer.toml");
			let text = std::fs::read_to_string(&path).map_err(|e| StudioError::io(&path, e))?;
			let written = with_version(&text, &version)?;
			self.apply(
				DocKey::Media,
				Some(Doc::Media(written)),
				&format!("Set the version to {version}"),
				source,
			)?;
		}
		Ok(version)
	}

	/// Builds one target as a job. The checks run first: with errors nothing starts and the
	/// status is `refused`, with the errors as causes. A project that reads its version from a
	/// git tag and has none needs `version`; `save_version` then keeps it as the project's. The
	/// outputs go to `<root>/build/<target id>/`. `outputs` names only some of the target's.
	pub fn build_target(
		&self,
		target: &str,
		version: Option<&str>,
		save_version: bool,
		outputs: &[String],
		source: Source,
	) -> Result<BuildStatus, StudioError> {
		let eng = self.engine_project()?;
		let t = find_target(&eng, target)?.clone();
		self.refuse_if_busy(std::slice::from_ref(&t))?;
		let checked = gate(&eng, &t.full_id());
		if !checked.ok {
			let causes = gate_causes(&checked.diagnostics);
			let message = format!(
				"Not building {}: {} to fix first",
				t.full_id(),
				plural(causes.len(), "error")
			);
			return Ok(self.record_refused(vec![t.full_id()], BuildKind::Build, causes, message));
		}
		let version = self.build_version(&eng, version, save_version, source)?;
		// A saved version changed `installer.toml`, so the build reads the project again.
		let eng = if save_version {
			self.engine_project()?
		} else {
			eng
		};
		let item = Item {
			outputs: outputs_of(&t, outputs),
			target: t,
			checked: Some(checked.diagnostics),
		};
		Ok(self.start(BuildKind::Build, eng, version, vec![item]))
	}

	/// Builds every target of the project, one at a time in the order `installer.toml` lists
	/// them, as one job. A target the checks refuse or that fails does not stop the rest; the
	/// status ends with a summary.
	pub fn build_all(
		&self,
		version: Option<&str>,
		save_version: bool,
		source: Source,
	) -> Result<BuildStatus, StudioError> {
		let eng = self.engine_project()?;
		let targets = eng.installer.targets.clone();
		if targets.is_empty() {
			return Err(StudioError::invalid(
				"project",
				"it has no targets to build",
			));
		}
		self.refuse_if_busy(&targets)?;
		let version = self.build_version(&eng, version, save_version, source)?;
		let eng = if save_version {
			self.engine_project()?
		} else {
			eng
		};
		let items = targets
			.into_iter()
			.map(|target| Item {
				outputs: outputs_of(&target, &[]),
				target,
				checked: None,
			})
			.collect();
		Ok(self.start(BuildKind::BuildAll, eng, version, items))
	}

	fn refuse_if_busy(&self, targets: &[Target]) -> Result<(), StudioError> {
		let busy = self.builds.busy();
		match targets.iter().find(|t| busy.contains(&t.id)) {
			Some(t) => Err(StudioError::new(
				ErrorKind::Project,
				format!("a build of `{}` is already running", t.id),
			)),
			None => Ok(()),
		}
	}

	fn new_record(&self, kind: BuildKind, version: &str, targets: &[(String, String)]) -> Shared {
		let record = Arc::new(Mutex::new(Record {
			status: BuildStatus {
				job: String::new(),
				kind,
				version: version.to_owned(),
				state: BuildState::Running,
				current: None,
				phase: None,
				item: String::new(),
				done: 0,
				total: None,
				log: Vec::new(),
				results: targets
					.iter()
					.map(|(full, _)| TargetBuild {
						target: full.clone(),
						state: BuildState::Pending,
						report: None,
						causes: Vec::new(),
						message: None,
					})
					.collect(),
				message: None,
			},
			ids: targets.iter().map(|(_, id)| id.clone()).collect(),
			last_event: Instant::now() - EVENT_EVERY,
		}));
		let mut records = lock(&self.builds.records);
		// Keep the running builds and the most recent finished ones.
		let finished = records
			.iter()
			.filter(|r| lock(r).status.state.finished())
			.count();
		let mut drop = finished.saturating_sub(KEEP_BUILDS - 1);
		records.retain(|r| {
			if drop > 0 && lock(r).status.state.finished() {
				drop -= 1;
				false
			} else {
				true
			}
		});
		records.push(record.clone());
		record
	}

	/// A build that never started: the checks refused it. It still has an id, so `list_builds`
	/// shows it.
	fn record_refused(
		&self,
		targets: Vec<String>,
		kind: BuildKind,
		causes: Vec<BuildCause>,
		message: String,
	) -> BuildStatus {
		let pairs: Vec<(String, String)> = targets
			.iter()
			.map(|t| (t.clone(), t.split(':').next().unwrap_or(t).to_owned()))
			.collect();
		let record = self.new_record(kind, "", &pairs);
		let id = self
			.builds
			.table
			.start("build", |_| Ok(serde_json::Value::Null));
		{
			let mut r = lock(&record);
			r.status.job = id;
			r.status.state = BuildState::Refused;
			r.status.message = Some(message.clone());
			for result in &mut r.status.results {
				result.state = BuildState::Refused;
				result.causes = causes.clone();
				result.message = Some(message.clone());
			}
		}
		self.builds.publish(&record);
		self.builds.snapshot(&record)
	}

	fn start(
		&self,
		kind: BuildKind,
		eng: li_engine::Project,
		version: String,
		items: Vec<Item>,
	) -> BuildStatus {
		let pairs: Vec<(String, String)> = items
			.iter()
			.map(|i| (i.target.full_id(), i.target.id.clone()))
			.collect();
		let record = self.new_record(kind, &version, &pairs);
		let runtimes = self.build_runtimes();
		let builder = lock(&self.builds.builder).clone();
		let builds = self.builds.clone();
		let worker_record = record.clone();
		let id = self.builds.table.start("build", move |ctx| {
			lock(&worker_record).status.job = ctx.id().to_owned();
			let reporter = Reporter {
				ctx,
				builds: &builds,
				record: &worker_record,
			};
			let result = run_items(
				&worker_record,
				&reporter,
				ctx.cancel(),
				&eng,
				&version,
				&items,
				&runtimes,
				builder.as_ref(),
			);
			builds.publish(&worker_record);
			result.map(|()| serde_json::Value::Null)
		});
		lock(&record).status.job = id;
		self.builds.publish(&record);
		self.builds.snapshot(&record)
	}

	/// Where a build is: its state, phase, progress, log and, per target, its result.
	pub fn build_status(&self, job: &str) -> Result<BuildStatus, StudioError> {
		let record = self
			.builds
			.find(job)
			.ok_or_else(|| StudioError::NotFound(format!("build `{job}`")))?;
		Ok(self.builds.snapshot(&record))
	}

	/// Asks a running build to stop. A build all stops after the target it is on; what an
	/// earlier target wrote is kept, and what the cancelled one was writing is not.
	pub fn build_cancel(&self, job: &str) -> Result<BuildStatus, StudioError> {
		let record = self
			.builds
			.find(job)
			.ok_or_else(|| StudioError::NotFound(format!("build `{job}`")))?;
		self.builds.table.cancel(job);
		Ok(self.builds.snapshot(&record))
	}

	/// The builds of this session, newest first.
	pub fn list_builds(&self) -> Vec<BuildStatus> {
		let records: Vec<Shared> = lock(&self.builds.records).clone();
		records
			.iter()
			.rev()
			.map(|r| self.builds.snapshot(r))
			.collect()
	}
}

fn plural(n: usize, word: &str) -> String {
	if n == 1 {
		format!("1 {word}")
	} else {
		format!("{n} {word}s")
	}
}

/// The worker: each target in turn.
#[allow(clippy::too_many_arguments)]
fn run_items(
	record: &Shared,
	reporter: &Reporter,
	cancel: &li_build::Cancel,
	eng: &li_engine::Project,
	version: &str,
	items: &[Item],
	runtimes: &BuildRuntimes,
	builder: &(dyn Builder + Send + Sync),
) -> Result<(), BuildError> {
	let mut cancelled = false;
	for (i, item) in items.iter().enumerate() {
		if cancel.is_cancelled() {
			cancelled = true;
		}
		if cancelled {
			let mut r = lock(record);
			r.status.results[i].state = BuildState::Cancelled;
			continue;
		}
		{
			let mut r = lock(record);
			r.status.results[i].state = BuildState::Running;
			r.status.current = Some(item.target.full_id());
		}
		reporter.builds.publish(record);
		let outcome = build_item(reporter, cancel, eng, version, item, runtimes, builder);
		let mut r = lock(record);
		let result = &mut r.status.results[i];
		result.state = outcome.state;
		result.report = outcome.report;
		result.causes = outcome.causes;
		result.message = outcome.message;
		if outcome.state == BuildState::Cancelled {
			cancelled = true;
		}
	}
	let mut r = lock(record);
	r.status.current = None;
	let count = |s: BuildState| r.status.results.iter().filter(|x| x.state == s).count();
	let (built, failed, refused, total) = (
		count(BuildState::Done),
		count(BuildState::Failed),
		count(BuildState::Refused),
		items.len(),
	);
	let named = |s: BuildState| {
		r.status
			.results
			.iter()
			.filter(|x| x.state == s)
			.map(|x| x.target.clone())
			.collect::<Vec<_>>()
			.join(", ")
	};
	let (state, message) = if cancelled {
		(
			BuildState::Cancelled,
			format!(
				"Cancelled: {built} of {total} targets built before it stopped; the outputs of the rest are as they were"
			),
		)
	} else if failed + refused > 0 {
		let mut parts = Vec::new();
		if failed > 0 {
			parts.push(format!("failed: {}", named(BuildState::Failed)));
		}
		if refused > 0 {
			parts.push(format!(
				"refused by the checks: {}",
				named(BuildState::Refused)
			));
		}
		(
			BuildState::Failed,
			format!("Built {built} of {total} targets; {}", parts.join("; ")),
		)
	} else if total == 1 {
		(
			BuildState::Done,
			format!("Built {}", r.status.results[0].target),
		)
	} else {
		(BuildState::Done, format!("Built all {total} targets"))
	};
	r.status.state = state;
	r.status.message = Some(message.clone());
	match state {
		BuildState::Cancelled => Err(BuildError::Cancelled),
		BuildState::Failed => Err(BuildError::Other(message)),
		_ => Ok(()),
	}
}

struct Outcome {
	state: BuildState,
	report: Option<BuildReport>,
	causes: Vec<BuildCause>,
	message: Option<String>,
}

/// Builds one target the way `liminst build` does: the gate, then [`li_build::build_target`].
fn build_item(
	reporter: &Reporter,
	cancel: &li_build::Cancel,
	eng: &li_engine::Project,
	version: &str,
	item: &Item,
	runtimes: &BuildRuntimes,
	builder: &(dyn Builder + Send + Sync),
) -> Outcome {
	let target = &item.target;
	let diagnostics = match &item.checked {
		Some(d) => d.clone(),
		None => {
			reporter.phase(Phase::Check, &target.id);
			let checked = gate(eng, &target.full_id());
			if !checked.ok {
				let causes = gate_causes(&checked.diagnostics);
				let message = format!(
					"Not building {}: {} to fix first",
					target.full_id(),
					plural(causes.len(), "error")
				);
				return Outcome {
					state: BuildState::Refused,
					report: None,
					causes,
					message: Some(message),
				};
			}
			checked.diagnostics
		}
	};
	let req = BuildRequest {
		project: eng,
		target,
		version: version.to_owned(),
		out_dir: eng.root.join("build").join(&target.id),
		outputs: item.outputs.clone(),
		engine: runtimes.path(RuntimeKind::Engine),
		dos_runtime: runtimes.path(RuntimeKind::Dos),
		web_runner: runtimes.path(RuntimeKind::WebRunner),
		build_web_runner: false,
		winui_shell: runtimes.path(RuntimeKind::WinuiShell),
		canvas_runner: runtimes.path(RuntimeKind::CanvasRunner),
		canvas_host_runner: runtimes.path(RuntimeKind::CanvasHostRunner),
		win32_runtime: runtimes.path(RuntimeKind::Win32),
		win16_runtime: runtimes.path(RuntimeKind::Win16),
		allow_runtime_build: false,
	};
	match li_build::build_target(&BuilderRef(builder), &req, reporter, cancel) {
		Ok(mut report) => {
			report.diagnostics = diagnostics;
			let causes = left_out(&report, target);
			Outcome {
				state: BuildState::Done,
				report: Some(report),
				causes,
				message: None,
			}
		}
		Err(BuildError::Cancelled) => Outcome {
			state: BuildState::Cancelled,
			report: None,
			causes: Vec::new(),
			message: Some(format!("Cancelled while building {}", target.full_id())),
		},
		Err(e) => {
			let cause = cause_of(&e, target);
			Outcome {
				state: BuildState::Failed,
				report: None,
				message: Some(cause.message.clone()),
				causes: vec![cause],
			}
		}
	}
}

/// A borrowed builder, for [`li_build::build_target`]'s `&dyn Builder`.
struct BuilderRef<'a>(&'a (dyn Builder + Send + Sync));

impl Builder for BuilderRef<'_> {
	fn build(
		&self,
		req: &BuildRequest,
		progress: &dyn Progress,
		cancel: &li_build::Cancel,
	) -> Result<Vec<li_build::BuiltArtefact>, BuildError> {
		self.0.build(req, progress, cancel)
	}
}

#[cfg(test)]
mod tests {
	use std::collections::BTreeMap;
	use std::fs;
	use std::sync::atomic::{AtomicBool, Ordering};

	use li_build::{BuiltArtefact, Cancel};
	use serde_json::{Value, json};

	use sha2::{Digest, Sha256};

	use super::*;
	use crate::mcp::call_tool;
	use crate::studio::testutil::open_example;

	fn sha256_hex(data: &[u8]) -> String {
		Sha256::digest(data)
			.iter()
			.map(|b| format!("{b:02x}"))
			.collect()
	}

	fn target(id: &str, renderer: &str) -> Target {
		Target {
			id: id.into(),
			renderer: renderer.into(),
			theme: None,
			outputs: Vec::new(),
			win32: None,
			window: None,
			fallback: None,
		}
	}

	type Behaviour =
		Box<dyn Fn(&BuildRequest, &dyn Progress, &Cancel) -> Result<(), BuildError> + Send + Sync>;

	type Seen = Arc<Mutex<Vec<(BuildState, Option<Phase>)>>>;

	/// A builder that does what a test says instead of packing a project.
	struct Fake(Behaviour);

	impl Builder for Fake {
		fn build(
			&self,
			req: &BuildRequest,
			progress: &dyn Progress,
			cancel: &Cancel,
		) -> Result<Vec<BuiltArtefact>, BuildError> {
			(self.0)(req, progress, cancel)?;
			let out = req.out_dir.join("OUT.TXT");
			fs::write(&out, format!("{} {}", req.target.id, req.version)).unwrap();
			Ok(vec![BuiltArtefact {
				kind: "files".into(),
				path: Some(out),
				note: None,
			}])
		}
	}

	fn wait(studio: &Studio, job: &str) -> BuildStatus {
		let until = Instant::now() + Duration::from_secs(60);
		loop {
			let status = studio.build_status(job).unwrap();
			if status.state.finished() {
				return status;
			}
			assert!(
				Instant::now() < until,
				"the build did not finish: {status:?}"
			);
			std::thread::sleep(Duration::from_millis(10));
		}
	}

	fn stand_in(dir: &Path, name: &str) -> String {
		let path = dir.join(name);
		fs::write(&path, b"MZ stand-in runtime").unwrap();
		path.display().to_string()
	}

	/// Every file below `dir` with its bytes, by path relative to `dir`.
	fn tree(dir: &Path) -> BTreeMap<String, Vec<u8>> {
		fn walk(base: &Path, at: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
			for e in fs::read_dir(at).unwrap().flatten() {
				let path = e.path();
				if path.is_dir() {
					walk(base, &path, out);
				} else {
					let rel = path
						.strip_prefix(base)
						.unwrap()
						.to_string_lossy()
						.replace('\\', "/");
					out.insert(rel, fs::read(&path).unwrap());
				}
			}
		}
		let mut out = BTreeMap::new();
		walk(dir, dir, &mut out);
		out
	}

	#[test]
	fn a_studio_build_of_lt_fizz_dos_writes_the_bytes_the_cli_writes() {
		let (dir, studio, root) = open_example("lt-fizz");
		let runtime = stand_in(dir.path(), "DOS-SETUP.EXE");
		studio
			.set_build_runtime(RuntimeKind::Dos, Some(&runtime))
			.unwrap();
		let started = studio
			.build_target("dos-x86", Some("1.2.3"), false, &[], Source::Ui)
			.unwrap();
		assert_eq!(started.kind, BuildKind::Build);
		let done = wait(&studio, &started.job);
		assert_eq!(done.state, BuildState::Done, "{done:?}");
		let report = done.results[0].report.as_ref().unwrap();
		assert_eq!(report.target, "dos-x86:tui-retro");
		let studio_out = dir.path().join("build/dos-x86");
		assert_eq!(report.out_dir, studio_out.display().to_string());
		let studio_files = tree(&studio_out);
		assert!(
			studio_files.contains_key("dos/SETUP.EXE"),
			"{studio_files:?}"
		);
		assert!(
			!fs::read_dir(&studio_out)
				.unwrap()
				.flatten()
				.any(|e| e.file_name().to_string_lossy().starts_with(".partial")),
			"the partial folder is gone"
		);

		// What `liminst build -t dos-x86 --version 1.2.3 --dos-runtime …` runs.
		let eng = li_engine::Project::load_installer_dir(&root).unwrap();
		let target = eng.target("dos-x86").unwrap();
		let cli_out = dir.path().join("cli-out");
		let req = BuildRequest {
			project: &eng,
			target,
			version: "1.2.3".into(),
			out_dir: cli_out.clone(),
			outputs: Vec::new(),
			engine: None,
			dos_runtime: Some(PathBuf::from(&runtime)),
			web_runner: None,
			build_web_runner: false,
			winui_shell: None,
			canvas_runner: None,
			canvas_host_runner: None,
			win32_runtime: None,
			win16_runtime: None,
			allow_runtime_build: true,
		};
		li_build::build_target(&NativeBuilder, &req, &li_build::NoProgress, &Cancel::new())
			.unwrap();
		assert_eq!(studio_files, tree(&cli_out));
		// Every artefact the report names is on disk with the size and hash it says.
		for a in &report.artefacts {
			if let (Some(path), Some(bytes), Some(sha)) = (&a.path, a.bytes, &a.sha256) {
				let data = fs::read(path).unwrap();
				assert_eq!(data.len() as u64, bytes);
				assert_eq!(&sha256_hex(&data), sha);
			}
		}
	}

	#[test]
	fn a_build_reports_its_phases_to_the_listeners() {
		let (dir, studio, _root) = open_example("lt-fizz");
		studio
			.set_build_runtime(RuntimeKind::Dos, Some(&stand_in(dir.path(), "S.EXE")))
			.unwrap();
		let seen: Seen = Arc::default();
		let sink = seen.clone();
		studio.on_job(move |s| lock(&sink).push((s.state, s.phase)));
		let started = studio
			.build_target("dos-x86", Some("1.0.0"), false, &[], Source::Ui)
			.unwrap();
		wait(&studio, &started.job);
		let seen = lock(&seen).clone();
		let phases: Vec<Phase> = seen.iter().filter_map(|(_, p)| *p).collect();
		for expected in [Phase::Compile, Phase::Runtime, Phase::Write, Phase::Package] {
			assert!(phases.contains(&expected), "{expected:?} in {phases:?}");
		}
		assert_eq!(seen.last().unwrap().0, BuildState::Done);
	}

	#[test]
	fn a_missing_runtime_is_an_error_that_names_the_ways_to_supply_one() {
		let (_dir, studio, _root) = open_example("lt-fizz");
		let plan = studio.get_build_plan("dos-x86").unwrap();
		let runtime = &plan.runtimes[0];
		assert_eq!((runtime.kind, runtime.found), (RuntimeKind::Dos, false));
		assert!(runtime.required);
		let started = studio
			.build_target("dos-x86", Some("1.0.0"), false, &[], Source::Ui)
			.unwrap();
		let done = wait(&studio, &started.job);
		assert_eq!(done.state, BuildState::Failed);
		let cause = &done.results[0].causes[0];
		assert_eq!(cause.kind, CauseKind::RuntimeMissing);
		assert!(
			cause.message.contains("--dos-runtime PATH")
				&& cause.message.contains("LIMINST_DOS_RUNTIME"),
			"{}",
			cause.message
		);
		assert_eq!(
			cause.at.as_ref().unwrap().target.as_deref(),
			Some("dos-x86")
		);
		// The Studio never ran a runtime's `build.sh`.
		assert!(
			!Path::new(env!("CARGO_MANIFEST_DIR"))
				.join("../../dos/dist/SETUP.EXE")
				.exists()
		);
	}

	#[test]
	fn runtime_paths_are_checked_kept_and_used() {
		let (dir, studio, _root) = open_example("lt-fizz");
		let heard: Arc<Mutex<Vec<BuildRuntimes>>> = Arc::default();
		let sink = heard.clone();
		studio.on_build_runtimes(move |r| lock(&sink).push(r.clone()));
		let missing = dir.path().join("nope.exe").display().to_string();
		let e = studio
			.set_build_runtime(RuntimeKind::Win32, Some(&missing))
			.unwrap_err();
		assert_eq!(e.kind(), ErrorKind::InvalidInput);
		assert!(lock(&heard).is_empty(), "a refused path is not kept");
		let path = stand_in(dir.path(), "WIN32.EXE");
		let all = studio
			.set_build_runtime(RuntimeKind::Win32, Some(&path))
			.unwrap();
		let win32 = all.iter().find(|r| r.kind == RuntimeKind::Win32).unwrap();
		assert!(win32.found);
		assert_eq!(win32.source.as_deref(), Some("named"));
		assert_eq!(win32.path.as_deref(), Some(path.as_str()));
		assert_eq!(
			win32.build_id.as_deref(),
			Some(sha256_hex(b"MZ stand-in runtime").as_str())
		);
		assert_eq!(
			lock(&heard).last().unwrap().win32.as_deref(),
			Some(path.as_str())
		);
		// Loading from Preferences is quiet, and a path can be cleared.
		studio.load_build_runtimes(BuildRuntimes {
			dos: Some("/somewhere".into()),
			..BuildRuntimes::default()
		});
		assert_eq!(lock(&heard).len(), 1);
		studio.set_build_runtime(RuntimeKind::Dos, None).unwrap();
		assert_eq!(studio.build_runtimes(), BuildRuntimes::default());
		assert!(RuntimeKind::parse("amiga").is_err());
	}

	#[test]
	fn errors_in_the_checks_refuse_the_build_and_point_at_the_row() {
		let (_dir, studio, root) = open_example("lt-fizz");
		let path = root.join("installer.toml");
		let text = fs::read_to_string(&path).unwrap();
		let bad = text.replacen("theme    = \"fizz-dos\"", "theme    = \"nowhere\"", 1);
		assert_ne!(text, bad);
		fs::write(&path, bad).unwrap();
		studio.open(root.parent().unwrap()).unwrap();
		let plan = studio.get_build_plan("dos-x86").unwrap();
		assert!(!plan.blocking.is_empty());
		let status = studio
			.build_target("dos-x86", Some("1.0.0"), false, &[], Source::Ui)
			.unwrap();
		assert_eq!(status.state, BuildState::Refused);
		let causes = &status.results[0].causes;
		assert!(
			causes
				.iter()
				.all(|c| c.kind == CauseKind::CheckError && c.code.is_some())
		);
		assert!(
			causes
				.iter()
				.any(|c| c.code.as_deref() == Some("missing-theme")
					&& c.at.as_ref().and_then(|a| a.target.as_deref()) == Some("dos-x86")),
			"{causes:?}"
		);
		// It never started, so nothing was written, and it is still listed.
		assert!(!root.parent().unwrap().join("build").exists());
		assert_eq!(studio.list_builds()[0].job, status.job);
		assert_eq!(
			studio.build_status(&status.job).unwrap().state,
			BuildState::Refused
		);
	}

	#[test]
	fn a_project_that_reads_its_version_from_a_tag_asks_for_one_and_can_keep_it() {
		let (dir, studio, root) = open_example("lt-fizz");
		studio.set_builder(Arc::new(Fake(Box::new(|_, _, _| Ok(())))));
		let plan = studio.get_build_plan("dos-x86").unwrap();
		assert_eq!(plan.version_source, "git-tag");
		assert!(plan.needs_version && plan.version.is_none());
		let e = studio
			.build_target("dos-x86", None, false, &[], Source::Ui)
			.unwrap_err();
		assert_eq!(e.kind(), ErrorKind::InvalidInput);
		assert!(e.to_string().contains("enter a version"), "{e}");
		let before = fs::read_to_string(root.join("installer.toml")).unwrap();
		let started = studio
			.build_target("dos-x86", Some("v2.4.0"), true, &[], Source::Ui)
			.unwrap();
		let done = wait(&studio, &started.job);
		assert_eq!(done.state, BuildState::Done, "{done:?}");
		assert_eq!(done.version, "2.4.0");
		assert_eq!(
			fs::read_to_string(dir.path().join("build/dos-x86/OUT.TXT")).unwrap(),
			"dos-x86 2.4.0"
		);
		let after = fs::read_to_string(root.join("installer.toml")).unwrap();
		assert!(after.contains("version   = \"2.4.0\""), "{after}");
		assert!(!after.contains("git-tag"));
		assert_eq!(studio.project_summary().unwrap().version, "2.4.0");
		assert_eq!(
			studio.history().entries[0].label,
			"Set the version to 2.4.0"
		);
		studio.undo(Source::Ui).unwrap();
		assert_eq!(
			fs::read_to_string(root.join("installer.toml")).unwrap(),
			before
		);
		// Without saving, the project keeps its tag.
		studio
			.build_target("dos-x86", Some("3.0.0"), false, &[], Source::Ui)
			.unwrap();
		assert_eq!(
			fs::read_to_string(root.join("installer.toml")).unwrap(),
			before
		);
	}

	#[test]
	fn cancelling_leaves_the_last_good_outputs_and_no_partial_folder() {
		let (dir, studio, _root) = open_example("lt-fizz");
		let out = dir.path().join("build/dos-x86");
		fs::create_dir_all(&out).unwrap();
		fs::write(out.join("OUT.TXT"), "the last good build").unwrap();
		let writing = Arc::new(AtomicBool::new(false));
		let flag = writing.clone();
		studio.set_builder(Arc::new(Fake(Box::new(move |req, progress, cancel| {
			progress.phase(Phase::Compile, "dos-x86");
			// Half an output is on disk when the cancel arrives.
			fs::write(req.out_dir.join("OUT.TXT"), "half").unwrap();
			flag.store(true, Ordering::SeqCst);
			loop {
				cancel.check()?;
				std::thread::sleep(Duration::from_millis(5));
			}
		}))));
		let started = studio
			.build_target("dos-x86", Some("1.0.0"), false, &[], Source::Ui)
			.unwrap();
		while !writing.load(Ordering::SeqCst) {
			std::thread::sleep(Duration::from_millis(5));
		}
		assert_eq!(
			studio.build_status(&started.job).unwrap().state,
			BuildState::Running
		);
		assert_eq!(
			studio.build_status(&started.job).unwrap().phase,
			Some(Phase::Compile)
		);
		studio.build_cancel(&started.job).unwrap();
		let done = wait(&studio, &started.job);
		assert_eq!(done.state, BuildState::Cancelled, "{done:?}");
		assert_eq!(done.results[0].state, BuildState::Cancelled);
		assert_eq!(
			fs::read_to_string(out.join("OUT.TXT")).unwrap(),
			"the last good build"
		);
		let left: Vec<String> = fs::read_dir(&out)
			.unwrap()
			.flatten()
			.map(|e| e.file_name().to_string_lossy().into_owned())
			.collect();
		assert_eq!(left, ["OUT.TXT"], "no partial folder is left");
		// A finished build cannot be cancelled again, and it can still be read.
		assert_eq!(
			studio.build_cancel(&started.job).unwrap().state,
			BuildState::Cancelled
		);
		assert!(studio.build_status("job-999").is_err());
	}

	#[test]
	fn two_builds_of_one_target_do_not_run_together() {
		let (_dir, studio, _root) = open_example("lt-fizz");
		studio.set_builder(Arc::new(Fake(Box::new(|_, _, cancel| {
			loop {
				cancel.check()?;
				std::thread::sleep(Duration::from_millis(5));
			}
		}))));
		let first = studio
			.build_target("dos-x86", Some("1.0.0"), false, &[], Source::Ui)
			.unwrap();
		let e = studio
			.build_target("dos-x86", Some("1.0.0"), false, &[], Source::Ui)
			.unwrap_err();
		assert!(e.to_string().contains("already running"), "{e}");
		studio.build_cancel(&first.job).unwrap();
		wait(&studio, &first.job);
		assert!(
			studio
				.build_target("dos-x86", Some("1.0.0"), false, &[], Source::Ui)
				.is_ok()
		);
	}

	#[test]
	fn build_all_carries_on_after_a_failure_and_summarizes() {
		let (dir, studio, _root) = open_example("lt-fizz");
		studio.set_builder(Arc::new(Fake(Box::new(|req, _, _| {
			if req.target.id == "win16-x86" {
				Err(BuildError::RuntimeMissing(
					"no Windows 3.1 runtime: pass --win16-runtime PATH".into(),
				))
			} else {
				Ok(())
			}
		}))));
		let started = studio.build_all(Some("1.0.0"), false, Source::Ui).unwrap();
		assert_eq!(started.kind, BuildKind::BuildAll);
		let targets = studio.list_targets().unwrap();
		assert_eq!(started.results.len(), targets.len());
		let done = wait(&studio, &started.job);
		let by: Vec<(&str, BuildState)> = done
			.results
			.iter()
			.map(|r| (r.target.as_str(), r.state))
			.collect();
		let failed: Vec<&str> = by
			.iter()
			.filter(|(_, s)| *s == BuildState::Failed)
			.map(|(t, _)| *t)
			.collect();
		assert_eq!(failed, ["win16-x86:win16"], "{by:?}");
		let built = by.iter().filter(|(_, s)| *s == BuildState::Done).count();
		assert!(
			built >= 1,
			"the targets after the failure were built: {by:?}"
		);
		assert_eq!(
			by.iter()
				.filter(|(_, s)| matches!(
					s,
					BuildState::Done | BuildState::Failed | BuildState::Refused
				))
				.count(),
			targets.len(),
			"{by:?}"
		);
		assert_eq!(done.state, BuildState::Failed);
		let message = done.message.unwrap();
		assert!(message.contains("failed: win16-x86:win16"), "{message}");
		assert!(
			dir.path().join("build/windows-x86/OUT.TXT").is_file()
				|| by
					.iter()
					.any(|(t, s)| t.starts_with("windows-x86:") && *s == BuildState::Refused)
		);
	}

	#[test]
	fn cancelling_a_build_all_stops_after_the_target_it_is_on() {
		let (dir, studio, _root) = open_example("lt-fizz");
		studio.set_builder(Arc::new(Fake(Box::new(|_, _, cancel| {
			loop {
				cancel.check()?;
				std::thread::sleep(Duration::from_millis(5));
			}
		}))));
		let started = studio.build_all(Some("1.0.0"), false, Source::Ui).unwrap();
		std::thread::sleep(Duration::from_millis(100));
		studio.build_cancel(&started.job).unwrap();
		let done = wait(&studio, &started.job);
		assert_eq!(done.state, BuildState::Cancelled);
		assert!(
			done.results
				.iter()
				.all(|r| r.state == BuildState::Cancelled || r.state == BuildState::Refused),
			"{:?}",
			done.results
		);
		assert!(!dir.path().join("build/dos-x86/OUT.TXT").exists());
	}

	#[test]
	fn failures_are_mapped_to_the_row_at_fault() {
		let target = target("dos-x86", "tui-retro");
		let missing = BuildError::Package(PackageError::MissingFile {
			component: "game".into(),
			from: "dist/{target}/FIZZ.EXE".into(),
		});
		let c = cause_of(&missing, &target);
		assert_eq!(c.kind, CauseKind::MissingSource);
		let at = c.at.unwrap();
		assert_eq!(at.component.as_deref(), Some("game"));
		assert_eq!(at.rule.as_deref(), Some("dist/{target}/FIZZ.EXE"));
		assert_eq!(at.target.as_deref(), Some("dos-x86"));

		let step = BuildError::Other(
			"flow install, step welcome: the DOS runtime compares whole numbers only, not 1.5"
				.into(),
		);
		let c = cause_of(&step, &target);
		assert_eq!(c.kind, CauseKind::CompileError);
		let at = c.at.unwrap();
		assert_eq!(
			(at.flow.as_deref(), at.step.as_deref()),
			(Some("install"), Some("welcome"))
		);

		let pattern =
			BuildError::Other("component `sound`: no file matches `dist/sound/*.DRV`".into());
		let c = cause_of(&pattern, &target);
		assert_eq!(c.kind, CauseKind::MissingSource);
		assert_eq!(c.at.unwrap().rule.as_deref(), Some("dist/sound/*.DRV"));

		let floppy = BuildError::Other(
			"the floppy-1440 output needs the Windows 3.1 runtime, and none was found".into(),
		);
		let c = cause_of(&floppy, &target);
		assert_eq!(c.kind, CauseKind::RuntimeMissing);
		assert_eq!(c.at.unwrap().output.as_deref(), Some("floppy-1440"));

		let named = BuildError::Other("cannot read the DOS runtime /x/S.EXE: No such file".into());
		assert_eq!(cause_of(&named, &target).kind, CauseKind::RuntimeUnreadable);
		let tool = BuildError::Package(PackageError::ToolMissing("rpmbuild".into()));
		assert_eq!(cause_of(&tool, &target).kind, CauseKind::ToolMissing);
	}

	#[test]
	fn an_output_the_files_do_not_fit_is_a_cause_on_a_finished_build() {
		let report = BuildReport {
			target: "dos-x86:tui-retro".into(),
			version: "1".into(),
			out_dir: "/o".into(),
			artefacts: vec![
				li_build::Artefact {
					kind: "files".into(),
					path: Some("/o/dos".into()),
					bytes: Some(1),
					sha256: None,
					note: None,
				},
				li_build::Artefact {
					kind: "floppy-1440".into(),
					path: None,
					bytes: None,
					sha256: None,
					note: Some("not built: the files need 2 MB".into()),
				},
			],
			warnings: Vec::new(),
			diagnostics: Vec::new(),
			lines: Vec::new(),
		};
		let target = target("dos-x86", "tui-retro");
		let causes = left_out(&report, &target);
		assert_eq!(causes.len(), 1);
		assert_eq!(causes[0].kind, CauseKind::OutputNotBuilt);
		assert_eq!(
			causes[0].at.as_ref().unwrap().output.as_deref(),
			Some("floppy-1440")
		);
	}

	#[test]
	fn the_mcp_tools_start_poll_and_cancel_a_build() {
		let (dir, studio, _root) = open_example("lt-fizz");
		let path = stand_in(dir.path(), "SETUP.EXE");
		let tool = |name: &str, args: Value| call_tool(&studio, name, &args);
		tool("set_build_runtime", json!({"runtime": "dos", "path": path})).unwrap();
		let runtimes = tool("get_build_runtimes", json!({})).unwrap();
		assert_eq!(runtimes[0]["found"], true);
		let plan = tool("get_build_plan", json!({"target": "dos-x86"})).unwrap();
		assert_eq!(plan["needs_version"], true);
		let started = tool(
			"build_target",
			json!({"target": "dos-x86", "version": "1.0.0"}),
		)
		.unwrap();
		let job = started["job"].as_str().unwrap().to_owned();
		let mut status = started;
		let until = Instant::now() + Duration::from_secs(60);
		while status["state"] == "running" {
			assert!(Instant::now() < until);
			std::thread::sleep(Duration::from_millis(10));
			status = tool("build_status", json!({"job": job})).unwrap();
		}
		assert_eq!(status["state"], "done", "{status}");
		assert_eq!(
			status["results"][0]["report"]["target"],
			"dos-x86:tui-retro"
		);
		let artefacts = status["results"][0]["report"]["artefacts"]
			.as_array()
			.unwrap();
		assert!(
			artefacts.iter().any(|a| a["sha256"].is_string()),
			"{artefacts:?}"
		);
		assert_eq!(tool("list_builds", json!({})).unwrap()[0]["job"], job);
		// `wait` returns the finished build, and a cancelled one stays cancelled.
		let waited = tool(
			"build_target",
			json!({"target": "dos-x86", "version": "1.0.0", "wait": true}),
		)
		.unwrap();
		assert_eq!(waited["state"], "done");
		let e = tool("build_status", json!({"job": "job-404"})).unwrap_err();
		assert_eq!(e.kind(), ErrorKind::NotFound);
		let e = tool(
			"set_build_runtime",
			json!({"runtime": "dos", "path": "/no/such/file"}),
		)
		.unwrap_err();
		assert_eq!(e.kind(), ErrorKind::InvalidInput);
	}

	#[test]
	fn the_plan_names_the_runtimes_each_kind_of_target_carries() {
		let (_dir, studio, _root) = open_example("lt-fizz");
		let kinds = |target: &str| -> Vec<(RuntimeKind, bool)> {
			studio
				.get_build_plan(target)
				.unwrap()
				.runtimes
				.iter()
				.map(|r| (r.kind, r.required))
				.collect()
		};
		assert_eq!(kinds("dos-x86"), [(RuntimeKind::Dos, true)]);
		assert_eq!(kinds("win16-x86"), [(RuntimeKind::Win16, false)]);
		assert_eq!(kinds("windows-x86"), [(RuntimeKind::Win32, true)]);
		assert_eq!(kinds("linux-x86_64"), [(RuntimeKind::Engine, false)]);
		assert_eq!(
			kinds("windows-x86_64:web"),
			[(RuntimeKind::WebRunner, false)]
		);
		assert!(studio.get_build_plan("amiga").is_err());
		assert_eq!(
			studio.get_build_plan("dos-x86").unwrap().outputs,
			["floppy-1440", "zip"]
		);
	}

	#[test]
	fn a_version_is_written_over_a_tag_keeping_the_layout() {
		let text = "[product]\nid        = \"a\"\nversion   = { from = \"git-tag\" } # the tag\nname = \"x\"\n";
		let out = with_version(text, "1.0").unwrap();
		assert_eq!(
			out,
			"[product]\nid        = \"a\"\nversion   = \"1.0\" # the tag\nname = \"x\"\n"
		);
		assert!(with_version("[other]\n", "1").is_err());
	}
}
