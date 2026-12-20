// The messages between the flow session and the webview, and the headless driver's report.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::collections::BTreeMap;

use li_model::{Accent, Backdrop, Node, Titlebar};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// What the run does, as the runner's subcommand names it.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunMode {
	Install,
	Update,
	Modify,
	Repair,
	Uninstall,
}

impl From<li_runner::Mode> for RunMode {
	fn from(m: li_runner::Mode) -> Self {
		match m {
			li_runner::Mode::Install => RunMode::Install,
			li_runner::Mode::Update => RunMode::Update,
			li_runner::Mode::Modify => RunMode::Modify,
			li_runner::Mode::Repair => RunMode::Repair,
			li_runner::Mode::Uninstall => RunMode::Uninstall,
		}
	}
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunProduct {
	pub id: String,
	pub name: String,
	pub publisher: String,
	pub version: String,
}

/// A component the flow may offer.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunComponent {
	pub id: String,
	pub name: String,
	pub required: bool,
}

/// How the window opens: the size in CSS pixels of the area the page fills, and the settings of
/// its title bar, backdrop and accent. Every setting has a default, so a project that sets none
/// gets the system's own title bar over Mica.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunWindow {
	pub width: u32,
	pub height: u32,
	pub titlebar: Titlebar,
	pub backdrop: Backdrop,
	/// Whether the page turns solid while the window is not the active one. Windows flattens Mica
	/// and Acrylic then anyway, so this only keeps the page and the system's colour in step.
	pub solid_when_unfocused: bool,
	pub accent: Accent,
}

impl RunWindow {
	/// A window of this size with the settings of the target's `[target.window]`, or the defaults
	/// when it has none.
	pub fn from_target(width: u32, height: u32, options: Option<li_model::WindowOptions>) -> Self {
		let o = options.unwrap_or_default();
		Self {
			width,
			height,
			titlebar: o.titlebar,
			backdrop: o.backdrop,
			solid_when_unfocused: o.solid_when_unfocused,
			accent: o.accent,
		}
	}

	/// A window of this size with every setting at its default.
	pub fn sized(width: u32, height: u32) -> Self {
		Self {
			width,
			height,
			titlebar: Titlebar::default(),
			backdrop: Backdrop::default(),
			solid_when_unfocused: true,
			accent: Accent::default(),
		}
	}
}

/// What the webview learns first: who is being installed, how, and how large the window should be.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunInfo {
	pub mode: RunMode,
	pub product: RunProduct,
	/// The full target id, such as `windows-x86_64:web`.
	pub target: String,
	pub renderer: String,
	pub theme: Option<String>,
	/// The look the renderer draws: `afterglow`, `neutral`, `win11`, `win95` or `dos`.
	pub look: String,
	pub window: RunWindow,
	pub install_dir: String,
	pub components: Vec<RunComponent>,
	/// The root of the theme's `stage` layout (its `slot` marks where a page goes), for the screens
	/// the renderer makes itself: progress with no flow, the end of a run, an error.
	#[cfg_attr(feature = "ts", ts(optional))]
	pub stage: Option<Node>,
}

/// What kind of screen a page is. A `commit` page does not wait for an answer: progress events
/// move its meters until the work is done.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PageKind {
	Page,
	Commit,
	Finish,
}

/// One screen of the flow: the page's layout tree (overrides applied, lists expanded, the theme's
/// stage composed around it) and the values it shows.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PageView {
	pub step: String,
	pub kind: PageKind,
	/// How many pages the flow has shown, counting this one; the first is 1.
	pub index: u32,
	#[cfg_attr(feature = "ts", ts(optional))]
	pub layout: Option<Node>,
	/// The page's values under the keys its controls bind, such as `install.path`.
	#[cfg_attr(feature = "ts", ts(type = "Record<string, unknown>"))]
	pub state: Map<String, Value>,
	/// The `{placeholder}` values: `product.name`, `install.path`, `install.size` and so on.
	pub vars: BTreeMap<String, String>,
	/// What validation rejected the last time the person pressed Next.
	pub problems: Vec<String>,
	/// The paths of the nodes switched off by `enabled_when`, as child indexes from the root joined
	/// by `.` (the root is the empty string).
	pub disabled: Vec<String>,
}

/// Where the commit is: the readings a `meter` or `progress` node draws.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProgressView {
	pub phase: String,
	/// The file being copied, relative to the install directory.
	#[cfg_attr(feature = "ts", ts(optional))]
	pub file: Option<String>,
	pub files_done: u32,
	pub files_total: u32,
	/// Overall progress, 0 to 1.
	pub total: f64,
	/// Files copied out of the files to copy, 0 to 1.
	pub file_fraction: f64,
	/// Free space left on the volume, as a fraction of what it started with.
	pub free_fraction: f64,
	pub low_space: bool,
	pub vars: BTreeMap<String, String>,
}

/// What the webview is told, in order.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RunEvent {
	/// First: the run's product, mode and window.
	Info { info: RunInfo },
	/// A screen to show. Waits for a [`PageAnswer`] unless it is a `commit` page.
	Page { page: PageView },
	/// Progress during the commit, or the work of a run with no flow.
	Progress { progress: ProgressView },
	/// The flow finished and the work is done.
	Done,
	/// The person cancelled; every change was rolled back.
	Cancelled,
	/// The run failed; the engine rolled every change back.
	Failed { message: String },
}

/// What the person did on a page: the button they pressed and the values their controls hold.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PageAnswer {
	/// `next`, `back` or `cancel`; `commit`, `finish`, `skip` and anything else mean `next`.
	pub action: String,
	#[cfg_attr(feature = "ts", ts(type = "Record<string, unknown>"))]
	pub state: Map<String, Value>,
}

/// The answer to a change on the page: which nodes are switched off now, and the values that follow.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PageUpdate {
	pub disabled: Vec<String>,
	pub vars: BTreeMap<String, String>,
}

/// Why a runner command failed.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShellErrorKind {
	/// A command that needs the run came before `runner_start`.
	NotStarted,
	/// The webview sent something the command cannot use.
	InvalidInput,
	Internal,
}

/// What every runner command returns on failure, as `{ kind, message }`.
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShellError {
	pub kind: ShellErrorKind,
	pub message: String,
}

impl ShellError {
	pub fn new(kind: ShellErrorKind, message: impl ToString) -> Self {
		ShellError {
			kind,
			message: message.to_string(),
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_target_window_fills_the_run_window() {
		let none = RunWindow::from_target(680, 480, None);
		assert_eq!(none, RunWindow::sized(680, 480));
		let set = RunWindow::from_target(
			720,
			500,
			Some(li_model::WindowOptions {
				titlebar: Titlebar::Custom,
				backdrop: Backdrop::Acrylic,
				solid_when_unfocused: false,
				accent: Accent::Theme,
				webview2: None,
			}),
		);
		assert_eq!(
			(
				set.width,
				set.height,
				set.titlebar,
				set.backdrop,
				set.solid_when_unfocused,
				set.accent
			),
			(
				720,
				500,
				Titlebar::Custom,
				Backdrop::Acrylic,
				false,
				Accent::Theme
			)
		);
	}
}
