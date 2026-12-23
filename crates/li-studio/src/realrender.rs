// Real render: the real runtime, run headless, takes a picture of one page, cached by its inputs.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The third tier of the compiled look (D146, D147). The project is compiled for a retro target
//! as `liminst build` does it, and `scripts/realshot.sh` runs the real `SETUP.EXE` of that
//! target headless (Wine on Xvfb for Windows 95 and later and Windows 3.1, DOSBox for DOS) to one
//! page and saves a PNG. It runs on a Linux host, on demand, as a job the person can cancel, and
//! never in the UI test job.
//!
//! A picture is cached under `~/.cache/liminal-installer/realshots/<key>.png`. The key is a
//! SHA-256 over what decides the picture: the compiled project bytes, the runtime's own bytes
//! (its build), the step, the page state and the script's version. So a second look is instant,
//! and an edit gives a different key: the caller asks [`Studio::real_render_key`] and shows a
//! "Stale" tag when the key it holds no longer matches, never a silent old picture.
//!
//! A `canvas` page is drawn by the Lintel runner built for this machine, `liminal-canvas --shot`,
//! run as a child program with no Wine and no display (D275): the project is bundled as a `.lip`
//! the way `liminst build` bundles it, and the picture is the frame the window draws. The Runtime
//! screen asks for one for any Windows or Linux target (`RenderOptions::lintel`), to show what the
//! Lintel window would draw.
//!
//! The work is behind [`RenderRunner`]. The real one runs the shell script or the runner; tests
//! use a fake.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use li_retro_build::Flavour;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

use crate::build_jobs::{BuildRuntimes, RuntimeKind, runtime_hints};
use crate::compiled::{
	CompiledTarget, autotype_name, compile_target, dos_keys_to, host_run, string_state,
};
use crate::error::{ErrorKind, ErrorPayload, StudioError};
use crate::studio::Studio;

/// Bump when `scripts/realshot.sh` changes what a picture shows, so old pictures are not reused.
const SCRIPT_VERSION: &str = "realshot-1";
/// Bump when the way a Lintel frame is asked for changes what it shows.
const CANVAS_VERSION: &str = "canvas-shot-1";
/// Finished jobs kept for status calls.
const KEEP_JOBS: usize = 64;

/// The runtime a picture is made with.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Runtime {
	/// Windows 95 and later (`win32-classic`), under Wine.
	Win32,
	/// Windows 3.1 (`win16`), under Wine.
	Win16,
	/// DOS (`tui-retro`), in DOSBox.
	Dos,
	/// The Lintel window (`canvas`), drawn by this machine's canvas runner.
	Canvas,
}

impl Runtime {
	pub fn of(flavour: Flavour) -> Runtime {
		match flavour {
			Flavour::Win32 => Runtime::Win32,
			Flavour::Win16 => Runtime::Win16,
			Flavour::Dos => Runtime::Dos,
		}
	}

	pub fn name(self) -> &'static str {
		match self {
			Runtime::Win32 => "win32",
			Runtime::Win16 => "win16",
			Runtime::Dos => "dos",
			Runtime::Canvas => "canvas",
		}
	}

	pub(crate) fn kind(self) -> RuntimeKind {
		match self {
			Runtime::Win32 => RuntimeKind::Win32,
			Runtime::Win16 => RuntimeKind::Win16,
			Runtime::Dos => RuntimeKind::Dos,
			Runtime::Canvas => RuntimeKind::CanvasHostRunner,
		}
	}

	/// One sentence on where to name the runtime, with the build script as the last resort.
	fn where_to_set(self) -> String {
		let (_, script) = self.built_at();
		format!(
			"Set it in Preferences > Runtimes or in {}, or as a last resort build it with {script}.",
			self.env_var()
		)
	}

	fn env_var(self) -> &'static str {
		match self.flavour() {
			Some(flavour) => flavour.env_var(),
			None => li_build::runtimes::CANVAS_HOST_RUNNER_ENV,
		}
	}

	/// The retro runtime's flavour; none for the canvas runner.
	fn flavour(self) -> Option<li_build::dos::Flavour> {
		match self {
			Runtime::Win32 => Some(li_build::dos::Flavour::Win32),
			Runtime::Win16 => Some(li_build::dos::Flavour::Win16),
			Runtime::Dos => Some(li_build::dos::Flavour::Dos),
			Runtime::Canvas => None,
		}
	}

	/// Where the repository's own build of the runtime lands, and the script that makes it.
	fn built_at(self) -> (&'static str, &'static str) {
		match self {
			Runtime::Win32 => ("win32/dist/SETUP.EXE", "win32/build.sh"),
			Runtime::Win16 => ("retro/win16/out/SETUP.EXE", "retro/win16/build.sh"),
			Runtime::Dos => ("dos/dist/SETUP.EXE", "dos/build.sh"),
			Runtime::Canvas => (
				"canvas/target/release/liminal-canvas",
				"`cargo build --release -p liminal-canvas` in canvas/",
			),
		}
	}
}

/// Light or dark, for a Lintel frame.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scheme {
	#[default]
	Light,
	Dark,
}

impl Scheme {
	fn name(self) -> &'static str {
		match self {
			Scheme::Light => "light",
			Scheme::Dark => "dark",
		}
	}
}

/// How a page is drawn, beyond the target's own runtime.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenderOptions {
	/// Draw the page with the Lintel runner whatever the target's renderer: what the target would
	/// show as a `canvas` target with the same theme (the Runtime screen's Lintel card).
	#[serde(default)]
	pub lintel: bool,
	/// Light or dark, for a Lintel frame; light when not given. The retro runtimes ignore it.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub scheme: Option<Scheme>,
}

/// Whether one runtime can be rendered here, and what to install when it cannot.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RealRenderTool {
	pub runtime: Runtime,
	pub ready: bool,
	/// What is missing, by name: `wine`, `xvfb-run`, the runtime's `SETUP.EXE`.
	pub missing: Vec<String>,
	/// A sentence for the person: what to install or run.
	pub hint: String,
}

/// Where a job is.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RenderState {
	Queued,
	Running,
	Done,
	Failed,
	Cancelled,
}

/// A finished picture.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RealRenderImage {
	pub key: String,
	pub runtime: Runtime,
	/// The PNG on disk, in the cache.
	pub path: String,
	/// The PNG itself, base64, for a webview to show without file access.
	pub png_base64: String,
	/// How long the run took when it was made (the first time, for a cached picture).
	pub elapsed_ms: u32,
	/// The run's stages and their times, as `scripts/realshot.sh` reported them.
	pub stages: Vec<String>,
	pub cached: bool,
}

/// What a start, status or cancel call returns.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RealRenderJob {
	pub job: String,
	pub key: String,
	pub target: String,
	pub step: String,
	pub state: RenderState,
	/// Milliseconds since the job started running (or the total once it is done).
	pub elapsed_ms: u32,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub error: Option<ErrorPayload>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub image: Option<RealRenderImage>,
}

/// The key a render of a page has now, and whether a picture for it is already cached.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RealRenderKey {
	pub key: String,
	pub runtime: Runtime,
	pub cached: bool,
}

/// What a runner is asked to draw.
#[derive(Debug, Clone)]
pub struct RenderSpec {
	pub runtime: Runtime,
	pub exe: PathBuf,
	pub lpk: Vec<u8>,
	pub step: String,
	/// The `/PLAY` script (Windows runtimes).
	pub play: String,
	/// Windows 3.1: the number of windows shown up to the page.
	pub page: usize,
	/// DOS: the keys to type, by DOSBox's names.
	pub keys: Vec<String>,
	/// A run that goes past the last page before copying really installs: use a throwaway prefix.
	pub fresh: bool,
	/// Canvas: the `--answer key=value` pairs, the scheme, and the theme's colour files to put
	/// beside the runner (`theme-light.json`, `theme-dark.json`). `lpk` holds the `.lip`.
	pub answers: Vec<String>,
	pub scheme: Scheme,
	pub sidecars: Vec<(String, Vec<u8>)>,
}

/// Where a render looks for a runtime: the paths saved in Preferences and the project's folder,
/// the same as a build job (see `runtime_hints`).
#[derive(Debug, Clone, Default)]
pub struct RuntimeSearch {
	pub runtimes: BuildRuntimes,
	pub root: PathBuf,
}

/// Runs one render. The real one runs the shell script; a test supplies a fake.
pub trait RenderRunner: Send + Sync {
	/// What can be rendered on this machine.
	fn tools(&self, search: &RuntimeSearch) -> Vec<RealRenderTool>;
	/// The runtime's `SETUP.EXE`, found as a build finds it.
	fn runtime_exe(&self, runtime: Runtime, search: &RuntimeSearch)
	-> Result<PathBuf, StudioError>;
	/// Draws the page into `out` (a PNG), stopping early when `cancel` becomes true. Returns the
	/// stages it went through with their times.
	fn run(
		&self,
		spec: &RenderSpec,
		out: &Path,
		cancel: &AtomicBool,
	) -> Result<Vec<String>, StudioError>;
}

fn which(name: &str) -> Option<PathBuf> {
	std::env::var_os("PATH").and_then(|paths| {
		std::env::split_paths(&paths)
			.map(|d| d.join(name))
			.find(|p| p.is_file())
	})
}

/// The repository that holds `scripts/realshot.sh` and the runtimes' sources: `LI_REPO_ROOT`, a
/// parent of the working folder or of the program, or where this crate was built.
pub fn repo_root() -> Option<PathBuf> {
	let has = |d: &Path| d.join("scripts/realshot.sh").is_file();
	if let Some(r) = std::env::var_os("LI_REPO_ROOT").map(PathBuf::from)
		&& has(&r)
	{
		return Some(r);
	}
	let starts = [
		std::env::current_dir().ok(),
		std::env::current_exe().ok(),
		Some(PathBuf::from(env!("CARGO_MANIFEST_DIR"))),
	];
	starts
		.into_iter()
		.flatten()
		.flat_map(|s| s.ancestors().map(Path::to_path_buf).collect::<Vec<_>>())
		.find(|d| has(d))
}

/// Runs `scripts/realshot.sh`.
pub struct ShellRunner {
	root: Option<PathBuf>,
}

impl ShellRunner {
	pub fn new() -> ShellRunner {
		ShellRunner { root: repo_root() }
	}

	fn have_imaging() -> bool {
		which("magick").is_some() || which("convert").is_some()
	}
}

impl Default for ShellRunner {
	fn default() -> Self {
		Self::new()
	}
}

impl RenderRunner for ShellRunner {
	fn tools(&self, search: &RuntimeSearch) -> Vec<RealRenderTool> {
		// The canvas runner draws on its own: no display, no Wine, no script.
		let canvas = {
			let found = self.runtime_exe(Runtime::Canvas, search);
			RealRenderTool {
				runtime: Runtime::Canvas,
				ready: found.is_ok(),
				missing: if found.is_ok() {
					Vec::new()
				} else {
					vec!["the canvas runner for this machine".to_owned()]
				},
				hint: if found.is_ok() {
					String::new()
				} else {
					Runtime::Canvas.where_to_set()
				},
			}
		};
		[Runtime::Win32, Runtime::Win16, Runtime::Dos]
			.into_iter()
			.map(|rt| {
				let mut missing = Vec::new();
				let mut hints: Vec<&str> = Vec::new();
				if self.root.is_none() {
					missing.push("scripts/realshot.sh".to_owned());
					hints.push(
						"Run the Studio from a Liminal Installer checkout (or set LI_REPO_ROOT).",
					);
				}
				let mut need = |name: &str, hint: &'static str| {
					if which(name).is_none() {
						missing.push(name.to_owned());
						hints.push(hint);
					}
				};
				need("xvfb-run", "Install Xvfb (xorg-server-xvfb or xvfb).");
				match rt {
					Runtime::Win32 | Runtime::Win16 => need("wine", "Install Wine."),
					Runtime::Dos | Runtime::Canvas => {}
				}
				if rt == Runtime::Win16 {
					need("xdotool", "Install xdotool.");
				}
				if rt != Runtime::Win32 && which("import").is_none() {
					missing.push("import".to_owned());
					hints.push("Install ImageMagick.");
				}
				if !Self::have_imaging() && !missing.iter().any(|m| m == "import") {
					missing.push("magick".to_owned());
					hints.push("Install ImageMagick.");
				}
				if rt == Runtime::Dos
					&& let Some(root) = &self.root
					&& !root.join("dos/vendor/cwsdpmi/bin/CWSDSTUB.EXE").is_file()
				{
					missing.push("DOSBox Staging".to_owned());
					hints.push("Run dos/tools/fetch-tools.sh.");
				}
				let runtime_hint = rt.where_to_set();
				if self.runtime_exe(rt, search).is_err() {
					missing.push(format!("the {} runtime", rt.name()));
					hints.push(&runtime_hint);
				}
				RealRenderTool {
					runtime: rt,
					ready: missing.is_empty(),
					hint: if missing.is_empty() {
						String::new()
					} else {
						hints.join(" ")
					},
					missing,
				}
			})
			.chain(std::iter::once(canvas))
			.collect()
	}

	fn runtime_exe(
		&self,
		runtime: Runtime,
		search: &RuntimeSearch,
	) -> Result<PathBuf, StudioError> {
		let mut hints = runtime_hints(runtime.kind(), &search.runtimes, &search.root);
		hints.search_from.extend(self.root.iter().cloned());
		let Some(flavour) = runtime.flavour() else {
			return li_build::runtimes::find_canvas_host_runner(&hints)
				.map(|found| found.path)
				.map_err(|e| StudioError::new(ErrorKind::NotFound, e.to_string()));
		};
		if let Ok(found) = li_build::runtimes::find(flavour, &hints) {
			return Ok(found.path);
		}
		Err(StudioError::new(
			ErrorKind::NotFound,
			format!(
				"the {} runtime (SETUP.EXE) was not found: {}",
				runtime.name(),
				runtime.where_to_set()
			),
		))
	}

	fn run(
		&self,
		spec: &RenderSpec,
		out: &Path,
		cancel: &AtomicBool,
	) -> Result<Vec<String>, StudioError> {
		if spec.runtime == Runtime::Canvas {
			return run_canvas(spec, out, cancel);
		}
		let root = self.root.as_ref().ok_or_else(|| {
			StudioError::new(
				ErrorKind::NotFound,
				"scripts/realshot.sh was not found: run the Studio from a Liminal Installer checkout, or set LI_REPO_ROOT",
			)
		})?;
		let work = tempfile::tempdir().map_err(|e| StudioError::io("temporary folder", e))?;
		let lpk = work.path().join("SETUP.LPK");
		std::fs::write(&lpk, &spec.lpk).map_err(|e| StudioError::io(&lpk, e))?;
		let play = work.path().join("play.txt");
		std::fs::write(&play, &spec.play).map_err(|e| StudioError::io(&play, e))?;
		let log = work.path().join("realshot.log");
		let log_file = std::fs::File::create(&log).map_err(|e| StudioError::io(&log, e))?;
		let mut cmd = Command::new("bash");
		cmd.arg(root.join("scripts/realshot.sh"))
			.args(["--runtime", spec.runtime.name()])
			.arg("--exe")
			.arg(&spec.exe)
			.arg("--lpk")
			.arg(&lpk)
			.args(["--step", &spec.step])
			.arg("--out")
			.arg(out)
			.arg("--play")
			.arg(&play);
		match spec.runtime {
			Runtime::Win16 => {
				cmd.args(["--page", &spec.page.to_string()]);
			}
			Runtime::Dos => {
				cmd.args(["--keys", &spec.keys.join(" ")]);
			}
			Runtime::Win32 | Runtime::Canvas => {}
		}
		if spec.fresh {
			cmd.arg("--fresh");
		}
		// Its own process group, so a cancel ends the script and what it started, by group id and
		// never by name.
		use std::os::unix::process::CommandExt;
		let mut child = cmd
			.process_group(0)
			.stdin(Stdio::null())
			.stdout(Stdio::null())
			.stderr(Stdio::from(log_file))
			.spawn()
			.map_err(|e| {
				StudioError::new(
					ErrorKind::Internal,
					format!("could not start realshot.sh: {e}"),
				)
			})?;
		let pid = child.id();
		let status = loop {
			if cancel.load(Ordering::SeqCst) {
				let _ = Command::new("kill")
					.args(["-TERM", "--", &format!("-{pid}")])
					.status();
				let _ = child.wait();
				return Err(StudioError::new(ErrorKind::Internal, "cancelled"));
			}
			match child.try_wait() {
				Ok(Some(s)) => break s,
				Ok(None) => std::thread::sleep(Duration::from_millis(50)),
				Err(e) => return Err(StudioError::new(ErrorKind::Internal, e)),
			}
		};
		let said = std::fs::read_to_string(&log).unwrap_or_default();
		let stages: Vec<String> = said
			.lines()
			.filter_map(|l| l.strip_prefix("realshot: "))
			.filter(|l| l.ends_with('s') && l.split_whitespace().count() == 2)
			.map(str::to_owned)
			.collect();
		if status.success() && out.is_file() {
			return Ok(stages);
		}
		let reason = said
			.lines()
			.rev()
			.find_map(|l| l.strip_prefix("realshot: "))
			.unwrap_or("the run failed")
			.to_owned();
		let kind = match status.code() {
			Some(3) => ErrorKind::NotFound,
			Some(2) => ErrorKind::InvalidInput,
			_ => ErrorKind::Backend,
		};
		Err(StudioError::new(kind, reason))
	}
}

/// Waits for `child`, ending it when `cancel` becomes true.
fn wait_or_cancel(
	child: &mut std::process::Child,
	cancel: &AtomicBool,
) -> Result<std::process::ExitStatus, StudioError> {
	loop {
		if cancel.load(Ordering::SeqCst) {
			let _ = child.kill();
			let _ = child.wait();
			return Err(StudioError::new(ErrorKind::Internal, "cancelled"));
		}
		match child.try_wait() {
			Ok(Some(s)) => return Ok(s),
			Ok(None) => std::thread::sleep(Duration::from_millis(10)),
			Err(e) => return Err(StudioError::new(ErrorKind::Internal, e)),
		}
	}
}

/// Runs `liminal-canvas --shot`: the `.lip` installed headless in a scratch home up to the step, that
/// page drawn to `out`. Nothing outside the scratch folder is touched, even for a step after the
/// commit. The theme's colour files are read from beside the program, so with any to carry the
/// runner is copied into the scratch folder with them.
fn run_canvas(
	spec: &RenderSpec,
	out: &Path,
	cancel: &AtomicBool,
) -> Result<Vec<String>, StudioError> {
	let began = Instant::now();
	let work = tempfile::tempdir().map_err(|e| StudioError::io("temporary folder", e))?;
	let lip = work.path().join("payload.lip");
	std::fs::write(&lip, &spec.lpk).map_err(|e| StudioError::io(&lip, e))?;
	let home = work.path().join("home");
	let tmp = work.path().join("tmp");
	for dir in [&home, &tmp] {
		std::fs::create_dir_all(dir).map_err(|e| StudioError::io(dir, e))?;
	}
	let exe = if spec.sidecars.is_empty() {
		spec.exe.clone()
	} else {
		let bin = work.path().join("bin");
		std::fs::create_dir_all(&bin).map_err(|e| StudioError::io(&bin, e))?;
		let copy = bin.join(li_build::runtimes::canvas_host_runner_name());
		std::fs::copy(&spec.exe, &copy).map_err(|e| StudioError::io(&copy, e))?;
		for (name, bytes) in &spec.sidecars {
			let path = bin.join(name);
			std::fs::write(&path, bytes).map_err(|e| StudioError::io(&path, e))?;
		}
		copy
	};
	let log = work.path().join("canvas.log");
	let log_file = std::fs::File::create(&log).map_err(|e| StudioError::io(&log, e))?;
	let mut cmd = Command::new(&exe);
	cmd.arg("--shot")
		.arg(&spec.step)
		.arg("--out")
		.arg(out)
		.args(["--theme", spec.scheme.name(), "--scale", "1"])
		.arg("--install-dir")
		.arg(work.path().join("app"));
	for answer in &spec.answers {
		cmd.arg("--answer").arg(answer);
	}
	cmd.arg("install")
		.arg("--lip")
		.arg(&lip)
		.env("HOME", &home)
		.env("XDG_DATA_HOME", home.join("data"))
		.env("XDG_CONFIG_HOME", home.join("config"))
		.env("XDG_CACHE_HOME", home.join("cache"))
		.env("TMPDIR", &tmp)
		.current_dir(work.path())
		.stdin(Stdio::null())
		.stdout(Stdio::null())
		.stderr(Stdio::from(log_file));
	let mut child = cmd.spawn().map_err(|e| {
		StudioError::new(
			ErrorKind::NotFound,
			format!("could not start the canvas runner {}: {e}", exe.display()),
		)
	})?;
	let status = wait_or_cancel(&mut child, cancel)?;
	let said = std::fs::read_to_string(&log).unwrap_or_default();
	if status.success() && out.is_file() {
		return Ok(vec![format!("shot {:.2}s", began.elapsed().as_secs_f64())]);
	}
	let reason = said
		.lines()
		.rev()
		.find_map(|l| l.strip_prefix("liminal-canvas: "))
		.unwrap_or("the canvas runner drew nothing")
		.to_owned();
	let kind = match status.code() {
		Some(2) => ErrorKind::InvalidInput,
		_ => ErrorKind::Backend,
	};
	Err(StudioError::new(kind, reason))
}

/// A render planned: what to run and the key it will be cached under.
struct Plan {
	spec: RenderSpec,
	key: String,
}

fn hex(bytes: &[u8]) -> String {
	bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn plan(
	runner: &dyn RenderRunner,
	installer_root: &Path,
	search: &RuntimeSearch,
	target: &str,
	step: &str,
	state: &Map<String, Value>,
) -> Result<Plan, StudioError> {
	let ct: CompiledTarget = compile_target(installer_root, target)?;
	let runtime = Runtime::of(ct.flavour);
	let ops = string_state(state)?;
	let lpk = ct
		.compiled
		.lpk()
		.map_err(|e| StudioError::new(ErrorKind::Backend, e))?;
	let exe = runner.runtime_exe(runtime, search)?;
	let exe_bytes = std::fs::read(&exe).map_err(|e| StudioError::io(&exe, e))?;
	let run = host_run(&ct, &lpk, step, &ops)?;
	let commit_or_later = matches!(
		run.kind,
		li_retro::model::Kind::Commit | li_retro::model::Kind::Finish
	);
	let mut keys = Vec::new();
	if runtime == Runtime::Dos {
		if !ops.is_empty() {
			return Err(StudioError::invalid(
				"page state",
				"the DOS render types keys and cannot take a page state; leave it out",
			));
		}
		if run.kind == li_retro::model::Kind::Commit {
			return Err(StudioError::invalid(
				"step",
				"the DOS runtime starts copying the moment the copying page opens, so it has no page to wait on; render another step",
			));
		}
		let found = dos_keys_to(&ct.compiled, &lpk, &run.steps, step).ok_or_else(|| {
			StudioError::new(
				ErrorKind::Backend,
				format!("no keys were found that walk the DOS flow to `{step}`"),
			)
		})?;
		keys = found
			.into_iter()
			.filter_map(|k| autotype_name(k).map(str::to_owned))
			.collect();
	}
	let spec = RenderSpec {
		runtime,
		exe,
		lpk: lpk.clone(),
		step: step.to_owned(),
		play: run.play,
		page: run.ordinal,
		keys,
		fresh: commit_or_later,
		answers: Vec::new(),
		scheme: Scheme::Light,
		sidecars: Vec::new(),
	};
	let mut h = Sha256::new();
	let mut part = |label: &str, bytes: &[u8]| {
		h.update(label.as_bytes());
		h.update((bytes.len() as u64).to_le_bytes());
		h.update(bytes);
	};
	part("script", SCRIPT_VERSION.as_bytes());
	part("runtime", runtime.name().as_bytes());
	part("runtime-build", &Sha256::digest(&exe_bytes));
	part("project", &lpk);
	part("step", step.as_bytes());
	part("play", spec.play.as_bytes());
	part("page", spec.page.to_string().as_bytes());
	part("keys", spec.keys.join(" ").as_bytes());
	let key = hex(&h.finalize());
	Ok(Plan { spec, key })
}

/// The target the `.lip` names: the `os-arch` id, or `os-arch:renderer` when the project has more
/// than one target of that id, as `liminst build` writes it.
fn bundle_target(eng: &li_engine::Project, t: &li_model::Target) -> String {
	let same = eng
		.installer
		.targets
		.iter()
		.filter(|x| x.id == t.id)
		.count();
	if same > 1 { t.full_id() } else { t.id.clone() }
}

/// Plans a Lintel frame of `step` for `target`: the project bundled as the build bundles it, drawn
/// by this machine's canvas runner. The target need not be a `canvas` one: the runner draws its
/// theme as the Lintel window would.
/// The SHA-256 of a canvas runner, remembered by its path, size and modified time: the runner is about
/// 14 MB, and hashing it for every key would cost more than the frame itself.
fn runner_digest(exe: &Path) -> Result<[u8; 32], StudioError> {
	type Seen = BTreeMap<PathBuf, (u64, SystemTime, [u8; 32])>;
	static SEEN: Mutex<Seen> = Mutex::new(BTreeMap::new());
	let meta = std::fs::metadata(exe).map_err(|e| StudioError::io(exe, e))?;
	let modified = meta.modified().unwrap_or(UNIX_EPOCH);
	let mut seen = SEEN.lock().unwrap_or_else(|e| e.into_inner());
	if let Some((len, when, digest)) = seen.get(exe)
		&& *len == meta.len()
		&& *when == modified
	{
		return Ok(*digest);
	}
	let bytes = std::fs::read(exe).map_err(|e| StudioError::io(exe, e))?;
	let digest: [u8; 32] = Sha256::digest(&bytes).into();
	seen.insert(exe.to_owned(), (meta.len(), modified, digest));
	Ok(digest)
}

fn plan_canvas(
	runner: &dyn RenderRunner,
	eng: &li_engine::Project,
	search: &RuntimeSearch,
	target: &str,
	step: &str,
	state: &Map<String, Value>,
	scheme: Scheme,
) -> Result<Plan, StudioError> {
	let t = eng
		.installer
		.targets
		.iter()
		.find(|t| t.full_id() == target)
		.or_else(|| eng.target(target))
		.ok_or_else(|| StudioError::NotFound(format!("target `{target}`")))?;
	if step.is_empty() {
		return Err(StudioError::invalid("step", "name the step to draw"));
	}
	let answers: Vec<String> = string_state(state)?
		.into_iter()
		.map(|(k, v)| format!("{k}={v}"))
		.collect();
	let payload = li_engine::pack_payload(eng, &t.id)
		.map_err(|e| StudioError::new(ErrorKind::Backend, e.to_string()))?;
	// The version the pages show: the project's, or a sample one while it is read from elsewhere.
	let version =
		li_build::build::resolve_version(eng, None).unwrap_or_else(|_| "1.0.0".to_owned());
	let lip =
		li_engine::bundle::bundle_project(eng, &payload, &bundle_target(eng, t), &version, None)
			.map_err(|e| StudioError::new(ErrorKind::Backend, e.to_string()))?;
	let mut sidecars = Vec::new();
	if let Some(theme) = eng.theme_id_for(t).and_then(|id| eng.themes.get(id)) {
		for (file, packed) in li_build::canvas_theme::CANVAS_THEME_FILES
			.iter()
			.zip(["theme-light.json", "theme-dark.json"])
		{
			if let Ok(bytes) = std::fs::read(theme.dir.join(file)) {
				sidecars.push((packed.to_owned(), bytes));
			}
		}
	}
	let exe = runner.runtime_exe(Runtime::Canvas, search)?;
	let exe_digest = runner_digest(&exe)?;
	let mut h = Sha256::new();
	let mut part = |label: &str, bytes: &[u8]| {
		h.update(label.as_bytes());
		h.update((bytes.len() as u64).to_le_bytes());
		h.update(bytes);
	};
	part("script", CANVAS_VERSION.as_bytes());
	part("runtime", Runtime::Canvas.name().as_bytes());
	part("runtime-build", &exe_digest);
	part("project", &Sha256::digest(&lip));
	part("step", step.as_bytes());
	part("answers", answers.join("\n").as_bytes());
	part("scheme", scheme.name().as_bytes());
	for (name, bytes) in &sidecars {
		part(name, bytes);
	}
	let key = hex(&h.finalize());
	Ok(Plan {
		spec: RenderSpec {
			runtime: Runtime::Canvas,
			exe,
			lpk: lip,
			step: step.to_owned(),
			play: String::new(),
			page: 0,
			keys: Vec::new(),
			fresh: true,
			answers,
			scheme,
			sidecars,
		},
		key,
	})
}

fn b64(bytes: &[u8]) -> String {
	const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
	let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
	for c in bytes.chunks(3) {
		let n = (u32::from(c[0]) << 16)
			| (u32::from(*c.get(1).unwrap_or(&0)) << 8)
			| u32::from(*c.get(2).unwrap_or(&0));
		out.push(T[(n >> 18) as usize & 63] as char);
		out.push(T[(n >> 12) as usize & 63] as char);
		out.push(if c.len() > 1 {
			T[(n >> 6) as usize & 63] as char
		} else {
			'='
		});
		out.push(if c.len() > 2 {
			T[n as usize & 63] as char
		} else {
			'='
		});
	}
	out
}

/// What is kept next to a picture.
#[derive(Serialize, Deserialize)]
struct Sidecar {
	elapsed_ms: u32,
	stages: Vec<String>,
	runtime: Runtime,
	rendered_at: u64,
}

fn image_of(
	dir: &Path,
	key: &str,
	runtime: Runtime,
	elapsed: u32,
	stages: Vec<String>,
	cached: bool,
) -> Result<RealRenderImage, StudioError> {
	let path = dir.join(format!("{key}.png"));
	let bytes = std::fs::read(&path).map_err(|e| StudioError::io(&path, e))?;
	let side: Option<Sidecar> = std::fs::read_to_string(dir.join(format!("{key}.json")))
		.ok()
		.and_then(|t| serde_json::from_str(&t).ok());
	Ok(RealRenderImage {
		key: key.to_owned(),
		runtime,
		path: path.display().to_string(),
		png_base64: b64(&bytes),
		elapsed_ms: side.as_ref().map_or(elapsed, |s| s.elapsed_ms),
		stages: side.map_or(stages, |s| s.stages),
		cached,
	})
}

struct JobEntry {
	view: RealRenderJob,
	cancel: Arc<AtomicBool>,
	started: Option<Instant>,
}

#[derive(Default)]
struct JobTable {
	next: u64,
	jobs: BTreeMap<String, JobEntry>,
}

/// The Studio's render jobs, cache folder and runner.
pub struct Renders {
	table: Arc<Mutex<JobTable>>,
	/// Jobs run one at a time: they share a display, a Wine prefix and a lot of memory.
	run_lock: Arc<Mutex<()>>,
	runner: Mutex<Arc<dyn RenderRunner>>,
	cache: Mutex<PathBuf>,
}

impl Default for Renders {
	fn default() -> Self {
		Renders {
			table: Arc::default(),
			run_lock: Arc::default(),
			runner: Mutex::new(Arc::new(ShellRunner::new())),
			cache: Mutex::new(default_cache_dir()),
		}
	}
}

/// `~/.cache/liminal-installer/realshots/`, or `LI_REALSHOT_CACHE`.
pub fn default_cache_dir() -> PathBuf {
	if let Some(d) = std::env::var_os("LI_REALSHOT_CACHE") {
		return PathBuf::from(d);
	}
	let base = std::env::var_os("XDG_CACHE_HOME")
		.map(PathBuf::from)
		.or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
		.unwrap_or_else(std::env::temp_dir);
	base.join("liminal-installer").join("realshots")
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
	m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Studio {
	/// Replaces the runner and the cache folder (tests use a fake runner and a scratch folder).
	pub fn set_real_render(&self, runner: Arc<dyn RenderRunner>, cache: PathBuf) {
		*lock(&self.renders.runner) = runner;
		*lock(&self.renders.cache) = cache;
	}

	fn render_runner(&self) -> Arc<dyn RenderRunner> {
		lock(&self.renders.runner).clone()
	}

	fn render_cache(&self) -> PathBuf {
		lock(&self.renders.cache).clone()
	}

	fn render_plan(
		&self,
		target: &str,
		step: &str,
		state: &Map<String, Value>,
		options: &RenderOptions,
	) -> Result<Plan, StudioError> {
		let runner = self.render_runner();
		let (root, eng) =
			self.with_project(|p| Ok((p.root.clone(), crate::engine::engine_project(p)?)))?;
		let search = self.runtime_search(root.clone());
		let canvas = options.lintel
			|| eng
				.installer
				.targets
				.iter()
				.find(|t| t.full_id() == target)
				.or_else(|| eng.target(target))
				.is_some_and(|t| t.renderer == "canvas");
		if canvas {
			return plan_canvas(
				runner.as_ref(),
				&eng,
				&search,
				target,
				step,
				state,
				options.scheme.unwrap_or_default(),
			);
		}
		plan(runner.as_ref(), &root, &search, target, step, state)
	}

	/// What can be rendered here, per runtime, and what to install for what cannot.
	pub fn real_render_tools(&self) -> Vec<RealRenderTool> {
		let root = self
			.with_project(|p| Ok(p.root.clone()))
			.unwrap_or_default();
		self.render_runner().tools(&self.runtime_search(root))
	}

	fn runtime_search(&self, root: PathBuf) -> RuntimeSearch {
		RuntimeSearch {
			runtimes: self.build_runtimes(),
			root,
		}
	}

	/// The key a render of this page would be cached under now, and whether it is cached. A
	/// picture the caller holds with another key is stale.
	pub fn real_render_key(
		&self,
		target: &str,
		step: &str,
		state: &Map<String, Value>,
	) -> Result<RealRenderKey, StudioError> {
		self.real_render_key_with(target, step, state, &RenderOptions::default())
	}

	/// [`Studio::real_render_key`] with the render's options: a Lintel frame, and its scheme.
	pub fn real_render_key_with(
		&self,
		target: &str,
		step: &str,
		state: &Map<String, Value>,
		options: &RenderOptions,
	) -> Result<RealRenderKey, StudioError> {
		let plan = self.render_plan(target, step, state, options)?;
		let cached = self
			.render_cache()
			.join(format!("{}.png", plan.key))
			.is_file();
		Ok(RealRenderKey {
			key: plan.key,
			runtime: plan.spec.runtime,
			cached,
		})
	}

	/// Starts a render of one page, or answers at once from the cache. The job runs on a thread;
	/// poll [`Studio::real_render_status`].
	pub fn real_render_start(
		&self,
		target: &str,
		step: &str,
		state: &Map<String, Value>,
	) -> Result<RealRenderJob, StudioError> {
		self.real_render_start_with(target, step, state, &RenderOptions::default())
	}

	/// [`Studio::real_render_start`] with the render's options: a Lintel frame, and its scheme.
	pub fn real_render_start_with(
		&self,
		target: &str,
		step: &str,
		state: &Map<String, Value>,
		options: &RenderOptions,
	) -> Result<RealRenderJob, StudioError> {
		let plan = self.render_plan(target, step, state, options)?;
		let cache = self.render_cache();
		let runner = self.render_runner();
		let tools = runner.tools(&self.runtime_search(self.with_project(|p| Ok(p.root.clone()))?));
		if let Some(t) = tools.iter().find(|t| t.runtime == plan.spec.runtime)
			&& !t.ready
			&& !cache.join(format!("{}.png", plan.key)).is_file()
		{
			return Err(StudioError::new(
				ErrorKind::NotFound,
				format!(
					"cannot render for {}: {} not found. {}",
					plan.spec.runtime.name(),
					t.missing.join(", "),
					t.hint
				),
			));
		}
		let cancel = Arc::new(AtomicBool::new(false));
		let job_id;
		let mut view = RealRenderJob {
			job: String::new(),
			key: plan.key.clone(),
			target: target.to_owned(),
			step: step.to_owned(),
			state: RenderState::Queued,
			elapsed_ms: 0,
			error: None,
			image: None,
		};
		{
			let mut t = lock(&self.renders.table);
			t.next += 1;
			job_id = format!("render-{}", t.next);
			view.job = job_id.clone();
			if cache.join(format!("{}.png", plan.key)).is_file() {
				view.state = RenderState::Done;
				view.image = Some(image_of(
					&cache,
					&plan.key,
					plan.spec.runtime,
					0,
					Vec::new(),
					true,
				)?);
			}
			t.jobs.insert(
				job_id.clone(),
				JobEntry {
					view: view.clone(),
					cancel: cancel.clone(),
					started: None,
				},
			);
			while t.jobs.len() > KEEP_JOBS {
				let oldest = t.jobs.keys().next().cloned();
				match oldest {
					Some(k) if k != job_id => {
						t.jobs.remove(&k);
					}
					_ => break,
				}
			}
		}
		if view.state == RenderState::Done {
			return Ok(view);
		}
		let table = self.renders.table.clone();
		let run_lock = self.renders.run_lock.clone();
		let spec = plan.spec;
		let key = plan.key;
		std::thread::spawn(move || {
			let _turn = lock(&run_lock);
			let update = |f: &dyn Fn(&mut JobEntry)| {
				if let Some(e) = lock(&table).jobs.get_mut(&job_id) {
					f(e);
				}
			};
			if cancel.load(Ordering::SeqCst) {
				update(&|e| e.view.state = RenderState::Cancelled);
				return;
			}
			let began = Instant::now();
			update(&|e| {
				e.view.state = RenderState::Running;
				e.started = Some(began);
			});
			let _ = std::fs::create_dir_all(&cache);
			// Written beside the picture and moved into place, so a half-made file is never read.
			let part = cache.join(format!("{key}.part.png"));
			let result = runner.run(&spec, &part, &cancel);
			let elapsed = began.elapsed().as_millis() as u32;
			match result {
				Err(_) if cancel.load(Ordering::SeqCst) => {
					let _ = std::fs::remove_file(&part);
					update(&|e| {
						e.view.state = RenderState::Cancelled;
						e.view.elapsed_ms = elapsed;
					});
				}
				Err(e) => {
					let _ = std::fs::remove_file(&part);
					let payload = e.payload();
					update(&|j| {
						j.view.state = RenderState::Failed;
						j.view.elapsed_ms = elapsed;
						j.view.error = Some(payload.clone());
					});
				}
				Ok(stages) => {
					let done = std::fs::rename(&part, cache.join(format!("{key}.png")))
						.map_err(|e| StudioError::io(&part, e))
						.and_then(|()| {
							let side = Sidecar {
								elapsed_ms: elapsed,
								stages: stages.clone(),
								runtime: spec.runtime,
								rendered_at: SystemTime::now()
									.duration_since(UNIX_EPOCH)
									.map_or(0, |d| d.as_secs()),
							};
							if let Ok(mut f) =
								std::fs::File::create(cache.join(format!("{key}.json")))
							{
								let _ = f.write_all(
									serde_json::to_string(&side).unwrap_or_default().as_bytes(),
								);
							}
							image_of(&cache, &key, spec.runtime, elapsed, stages, false)
						});
					match done {
						Ok(img) => update(&|e| {
							e.view.state = RenderState::Done;
							e.view.elapsed_ms = elapsed;
							e.view.image = Some(img.clone());
						}),
						Err(err) => {
							let payload = err.payload();
							update(&|e| {
								e.view.state = RenderState::Failed;
								e.view.error = Some(payload.clone());
							});
						}
					}
				}
			}
		});
		Ok(view)
	}

	/// Where a job is; its picture once it is done.
	pub fn real_render_status(&self, job: &str) -> Result<RealRenderJob, StudioError> {
		let t = lock(&self.renders.table);
		let e = t
			.jobs
			.get(job)
			.ok_or_else(|| StudioError::NotFound(format!("render job `{job}`")))?;
		let mut view = e.view.clone();
		if view.state == RenderState::Running
			&& let Some(s) = e.started
		{
			view.elapsed_ms = s.elapsed().as_millis() as u32;
		}
		Ok(view)
	}

	/// Asks a queued or running job to stop; the run's own processes are ended, nothing else.
	pub fn real_render_cancel(&self, job: &str) -> Result<RealRenderJob, StudioError> {
		{
			let mut t = lock(&self.renders.table);
			let e = t
				.jobs
				.get_mut(job)
				.ok_or_else(|| StudioError::NotFound(format!("render job `{job}`")))?;
			if matches!(e.view.state, RenderState::Queued | RenderState::Running) {
				e.cancel.store(true, Ordering::SeqCst);
				if e.view.state == RenderState::Queued {
					e.view.state = RenderState::Cancelled;
				}
			}
		}
		self.real_render_status(job)
	}
}

#[cfg(test)]
mod tests {
	use std::fs;
	use std::sync::atomic::AtomicUsize;

	use super::*;
	use crate::studio::testutil::open_example;

	/// A runner that draws nothing real: it writes a tiny PNG and counts its calls.
	struct Fake {
		exe: PathBuf,
		calls: AtomicUsize,
		fail: bool,
		slow: bool,
		seen: Mutex<Vec<RenderSpec>>,
		searches: Mutex<Vec<RuntimeSearch>>,
	}

	impl Fake {
		fn new(dir: &Path) -> Arc<Fake> {
			let exe = dir.join("SETUP.EXE");
			fs::write(&exe, b"runtime build one").unwrap();
			Arc::new(Fake {
				exe,
				calls: AtomicUsize::new(0),
				fail: false,
				slow: false,
				seen: Mutex::default(),
				searches: Mutex::default(),
			})
		}
	}

	const PNG: &[u8] = &[
		0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0, b'I', b'E', b'N', b'D',
	];

	impl RenderRunner for Fake {
		fn tools(&self, search: &RuntimeSearch) -> Vec<RealRenderTool> {
			lock(&self.searches).push(search.clone());
			[Runtime::Win32, Runtime::Win16, Runtime::Dos]
				.into_iter()
				.map(|runtime| RealRenderTool {
					runtime,
					ready: true,
					missing: Vec::new(),
					hint: String::new(),
				})
				.collect()
		}
		fn runtime_exe(&self, _: Runtime, search: &RuntimeSearch) -> Result<PathBuf, StudioError> {
			lock(&self.searches).push(search.clone());
			Ok(self.exe.clone())
		}
		fn run(
			&self,
			spec: &RenderSpec,
			out: &Path,
			cancel: &AtomicBool,
		) -> Result<Vec<String>, StudioError> {
			self.calls.fetch_add(1, Ordering::SeqCst);
			lock(&self.seen).push(spec.clone());
			if self.slow {
				for _ in 0..200 {
					if cancel.load(Ordering::SeqCst) {
						return Err(StudioError::new(ErrorKind::Internal, "cancelled"));
					}
					std::thread::sleep(Duration::from_millis(10));
				}
			}
			if self.fail {
				return Err(StudioError::new(ErrorKind::NotFound, "wine was not found"));
			}
			fs::write(out, PNG).unwrap();
			Ok(vec!["run 0.1s".into()])
		}
	}

	fn wait_done(s: &Studio, job: &str) -> RealRenderJob {
		for _ in 0..30000 {
			let j = s.real_render_status(job).unwrap();
			if !matches!(j.state, RenderState::Queued | RenderState::Running) {
				return j;
			}
			std::thread::sleep(Duration::from_millis(10));
		}
		panic!("the job did not finish");
	}

	const WIN32: &str = "windows-x86:win32-classic";

	#[test]
	fn a_second_render_comes_from_the_cache() {
		let (dir, s, _) = open_example("lt-fizz");
		let fake = Fake::new(dir.path());
		s.set_real_render(fake.clone(), dir.path().join("cache"));
		let first = s
			.real_render_start(WIN32, "components", &Map::new())
			.unwrap();
		let done = wait_done(&s, &first.job);
		assert_eq!(done.state, RenderState::Done, "{done:?}");
		let img = done.image.unwrap();
		assert!(!img.cached);
		assert_eq!(img.png_base64, b64(PNG));
		assert_eq!(img.runtime, Runtime::Win32);
		let second = s
			.real_render_start(WIN32, "components", &Map::new())
			.unwrap();
		assert_eq!(second.state, RenderState::Done);
		assert!(second.image.unwrap().cached);
		assert_eq!(fake.calls.load(Ordering::SeqCst), 1);
		assert!(
			s.real_render_key(WIN32, "components", &Map::new())
				.unwrap()
				.cached
		);
	}

	#[test]
	fn the_key_follows_the_step_the_state_and_the_project() {
		let (dir, s, root) = open_example("lt-fizz");
		let fake = Fake::new(dir.path());
		s.set_real_render(fake.clone(), dir.path().join("cache"));
		let key = |step: &str, state: &Map<String, Value>| {
			s.real_render_key(WIN32, step, state).unwrap().key
		};
		let base = key("components", &Map::new());
		assert_eq!(base, key("components", &Map::new()), "stable");
		assert_ne!(base, key("folder", &Map::new()), "the step");
		let mut state = Map::new();
		state.insert("install.path".into(), Value::String("C:\\FIZZ".into()));
		assert_ne!(base, key("components", &state), "the state");
		assert_ne!(
			base,
			s.real_render_key("win16-x86:win16", "components", &Map::new())
				.unwrap()
				.key,
			"the target"
		);
		// An edit to a layout the page draws makes the old picture stale.
		let layout = root.join("themes/fizz-win95/layouts/components.layout.json");
		let text = fs::read_to_string(&layout).unwrap();
		assert!(text.contains("Select the components"), "{text}");
		fs::write(
			&layout,
			text.replace("Select the components", "Pick the components"),
		)
		.unwrap();
		assert_ne!(base, key("components", &Map::new()), "the project");
		// A different build of the runtime does too.
		let edited = key("components", &Map::new());
		fs::write(&fake.exe, b"runtime build two").unwrap();
		assert_ne!(edited, key("components", &Map::new()), "the runtime");
	}

	#[test]
	fn what_the_runner_is_asked_to_run() {
		let (dir, s, _) = open_example("lt-fizz");
		let fake = Fake::new(dir.path());
		s.set_real_render(fake.clone(), dir.path().join("cache"));
		for (target, step) in [
			(WIN32, "components"),
			("win16-x86:win16", "components"),
			("dos-x86:tui-retro", "components"),
			(WIN32, "copying"),
		] {
			let j = s.real_render_start(target, step, &Map::new()).unwrap();
			assert_eq!(wait_done(&s, &j.job).state, RenderState::Done);
		}
		let seen = lock(&fake.seen).clone();
		assert_eq!(
			seen[0].play,
			"licence choose licence.accepted yes\ncomponents click cancel\n"
		);
		assert!(!seen[0].fresh);
		assert_eq!((seen[1].runtime, seen[1].page), (Runtime::Win16, 4));
		assert_eq!(
			seen[2].keys,
			["enter", "tab", "tab", "space", "enter", "enter"]
		);
		assert!(seen[3].fresh, "a run that copies needs a throwaway prefix");
	}

	#[test]
	fn a_failed_run_says_why() {
		let (dir, s, _) = open_example("lt-fizz");
		let mut fake = Fake::new(dir.path());
		Arc::get_mut(&mut fake).unwrap().fail = true;
		s.set_real_render(fake, dir.path().join("cache"));
		let j = s.real_render_start(WIN32, "folder", &Map::new()).unwrap();
		let done = wait_done(&s, &j.job);
		assert_eq!(done.state, RenderState::Failed);
		let e = done.error.unwrap();
		assert_eq!(e.kind, ErrorKind::NotFound);
		assert!(e.message.contains("wine"));
		// Nothing was cached.
		assert!(
			!s.real_render_key(WIN32, "folder", &Map::new())
				.unwrap()
				.cached
		);
	}

	#[test]
	fn a_running_job_can_be_cancelled() {
		let (dir, s, _) = open_example("lt-fizz");
		let mut fake = Fake::new(dir.path());
		Arc::get_mut(&mut fake).unwrap().slow = true;
		s.set_real_render(fake.clone(), dir.path().join("cache"));
		let j = s.real_render_start(WIN32, "folder", &Map::new()).unwrap();
		for _ in 0..200 {
			if s.real_render_status(&j.job).unwrap().state == RenderState::Running {
				break;
			}
			std::thread::sleep(Duration::from_millis(5));
		}
		s.real_render_cancel(&j.job).unwrap();
		assert_eq!(wait_done(&s, &j.job).state, RenderState::Cancelled);
		assert!(
			!s.real_render_key(WIN32, "folder", &Map::new())
				.unwrap()
				.cached
		);
		let e = s.real_render_status("render-999").unwrap_err();
		assert_eq!(e.kind(), ErrorKind::NotFound);
	}

	#[test]
	fn the_preferences_paths_reach_the_availability_check_and_the_render() {
		let (dir, s, _) = open_example("lt-fizz");
		let fake = Fake::new(dir.path());
		s.set_real_render(fake.clone(), dir.path().join("cache"));
		s.load_build_runtimes(BuildRuntimes {
			win32: Some("/saved/in/preferences/SETUP.EXE".into()),
			..BuildRuntimes::default()
		});
		let _ = s.real_render_tools();
		let job = s
			.real_render_start(WIN32, "components", &Map::new())
			.unwrap();
		wait_done(&s, &job.job);
		let searches = lock(&fake.searches).clone();
		assert!(searches.len() >= 3);
		assert!(
			searches.iter().all(|x| {
				x.runtimes.win32.as_deref() == Some("/saved/in/preferences/SETUP.EXE")
			})
		);
	}

	#[test]
	fn the_shell_runner_finds_a_runtime_named_in_preferences() {
		let dir = tempfile::tempdir().unwrap();
		let exe = dir.path().join("SETUP.EXE");
		fs::write(&exe, b"stand-in runtime").unwrap();
		let runner = ShellRunner { root: None };
		let bare = RuntimeSearch {
			root: dir.path().join("nowhere"),
			..RuntimeSearch::default()
		};
		let e = runner.runtime_exe(Runtime::Win32, &bare).unwrap_err();
		let text = e.to_string();
		assert!(text.contains("Preferences > Runtimes"), "{text}");
		assert!(text.contains("LIMINST_WIN32_RUNTIME"), "{text}");
		assert!(text.contains("win32/build.sh"), "{text}");
		assert_eq!(text.matches("Preferences").count(), 1);
		let named = RuntimeSearch {
			runtimes: BuildRuntimes {
				win32: Some(exe.display().to_string()),
				..BuildRuntimes::default()
			},
			..bare
		};
		assert_eq!(runner.runtime_exe(Runtime::Win32, &named).unwrap(), exe);
		let tools = runner.tools(&named);
		let win32 = tools.iter().find(|t| t.runtime == Runtime::Win32).unwrap();
		assert!(!win32.missing.iter().any(|m| m.contains("runtime")));
	}

	#[test]
	fn missing_tools_are_named_before_anything_runs() {
		struct Bare(Arc<Fake>);
		impl RenderRunner for Bare {
			fn tools(&self, _: &RuntimeSearch) -> Vec<RealRenderTool> {
				vec![RealRenderTool {
					runtime: Runtime::Win32,
					ready: false,
					missing: vec!["wine".into(), "xvfb-run".into()],
					hint: "Install Wine. Install Xvfb.".into(),
				}]
			}
			fn runtime_exe(
				&self,
				r: Runtime,
				search: &RuntimeSearch,
			) -> Result<PathBuf, StudioError> {
				self.0.runtime_exe(r, search)
			}
			fn run(
				&self,
				a: &RenderSpec,
				b: &Path,
				c: &AtomicBool,
			) -> Result<Vec<String>, StudioError> {
				self.0.run(a, b, c)
			}
		}
		let (dir, s, _) = open_example("lt-fizz");
		let fake = Fake::new(dir.path());
		s.set_real_render(Arc::new(Bare(fake.clone())), dir.path().join("cache"));
		let e = s
			.real_render_start(WIN32, "folder", &Map::new())
			.unwrap_err();
		assert_eq!(e.kind(), ErrorKind::NotFound);
		assert!(e.to_string().contains("wine, xvfb-run"), "{e}");
		assert_eq!(fake.calls.load(Ordering::SeqCst), 0);
	}

	/// The manual run: the real runtimes, headless. `LI_REAL_OUT` names a folder to copy the
	/// pictures to. Run with
	/// `cargo nextest run -p li-studio --run-ignored only real_runs_of_lt_fizz --no-capture`.
	#[test]
	#[ignore = "runs Wine and DOSBox; a manual or make-level check, never the UI test job"]
	fn real_runs_of_lt_fizz() {
		let (dir, s, _) = open_example("lt-fizz");
		s.set_real_render(Arc::new(ShellRunner::new()), dir.path().join("cache"));
		let out = std::env::var_os("LI_REAL_OUT").map(PathBuf::from);
		for tool in s.real_render_tools() {
			println!(
				"tool {:?}: ready {} missing {:?}",
				tool.runtime, tool.ready, tool.missing
			);
		}
		for target in [WIN32, "win16-x86:win16", "dos-x86:tui-retro"] {
			for step in ["welcome", "components"] {
				let page = s.compiled_page(target, step, &Map::new()).unwrap();
				println!(
					"compiled content {target} {step}: compile {} ms, run {} ms",
					page.compile_ms, page.run_ms
				);
			}
		}
		for (name, target, step) in [
			("win32-components", WIN32, "components"),
			("win16-components", "win16-x86:win16", "components"),
			("dos-components", "dos-x86:tui-retro", "components"),
			("win32-copying", WIN32, "copying"),
		] {
			let began = Instant::now();
			let job = s.real_render_start(target, step, &Map::new()).unwrap();
			let done = wait_done(&s, &job.job);
			assert_eq!(done.state, RenderState::Done, "{name}: {:?}", done.error);
			let img = done.image.unwrap();
			println!(
				"{name}: {} ms by the job, {} ms by the clock, stages {:?}",
				done.elapsed_ms,
				began.elapsed().as_millis(),
				img.stages
			);
			if let Some(out) = &out {
				fs::create_dir_all(out).unwrap();
				fs::copy(&img.path, out.join(format!("{name}.png"))).unwrap();
			}
			let again = Instant::now();
			let second = s.real_render_start(target, step, &Map::new()).unwrap();
			assert!(second.image.unwrap().cached);
			println!(
				"{name}: cached answer in {} ms",
				again.elapsed().as_millis()
			);
		}
	}

	/// A stand-in for `liminal-canvas`: it writes its arguments, its environment's `HOME` and the colour
	/// files beside it to `calls.txt` next to itself, and a tiny PNG to `--out`.
	fn fake_canvas(dir: &Path) -> PathBuf {
		use std::os::unix::fs::PermissionsExt;
		let bin = dir.join("canvas-bin");
		fs::create_dir_all(&bin).unwrap();
		let exe = bin.join("liminal-canvas");
		let log = bin.join("calls.txt");
		fs::write(
			&exe,
			format!(
				"#!/bin/sh\nhere=$(dirname \"$0\")\necho \"$@ HOME=$HOME light=$(cat \"$here/theme-light.json\" 2>/dev/null)\" >> {}\nout=\"\"\nwhile [ $# -gt 0 ]; do [ \"$1\" = --out ] && out=\"$2\"; [ \"$1\" = --shot ] && [ \"$2\" = nowhere ] && {{ echo 'liminal-canvas: no page for the step `nowhere`' >&2; exit 1; }}; shift; done\nprintf '\\211PNG' > \"$out\"\n",
				log.display()
			),
		)
		.unwrap();
		fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
		exe
	}

	#[test]
	fn a_lintel_frame_is_drawn_by_the_canvas_runner_and_cached_by_scheme() {
		let (dir, s, _) = open_example("planboard");
		s.set_real_render(Arc::new(ShellRunner::new()), dir.path().join("cache"));
		let exe = fake_canvas(dir.path());
		s.set_build_runtime(RuntimeKind::CanvasHostRunner, Some(exe.to_str().unwrap()))
			.unwrap();
		let canvas = s
			.real_render_tools()
			.into_iter()
			.find(|t| t.runtime == Runtime::Canvas)
			.unwrap();
		assert!(canvas.ready, "{canvas:?}");
		// A `canvas` target is drawn by the runner without asking.
		let target = "windows-x86_64:canvas";
		let key = s.real_render_key(target, "welcome", &Map::new()).unwrap();
		assert_eq!((key.runtime, key.cached), (Runtime::Canvas, false));
		let job = s.real_render_start(target, "welcome", &Map::new()).unwrap();
		let done = wait_done(&s, &job.job);
		assert_eq!(done.state, RenderState::Done, "{:?}", done.error);
		let img = done.image.unwrap();
		assert_eq!(
			(img.runtime, img.key.as_str()),
			(Runtime::Canvas, key.key.as_str())
		);
		let calls = fs::read_to_string(exe.with_file_name("calls.txt")).unwrap();
		assert!(calls.contains("--shot welcome --out"), "{calls}");
		assert!(calls.contains("--theme light --scale 1"), "{calls}");
		assert!(calls.contains("install --lip"), "{calls}");
		// A scratch home, never the person's.
		assert!(
			!calls.contains(&format!(
				"HOME={} ",
				std::env::var("HOME").unwrap_or_default()
			)),
			"{calls}"
		);
		// The second look comes from the cache; dark is another picture.
		assert!(
			s.real_render_key(target, "welcome", &Map::new())
				.unwrap()
				.cached
		);
		let again = s.real_render_start(target, "welcome", &Map::new()).unwrap();
		assert!(again.image.unwrap().cached);
		let dark = RenderOptions {
			lintel: false,
			scheme: Some(Scheme::Dark),
		};
		let dark_key = s
			.real_render_key_with(target, "welcome", &Map::new(), &dark)
			.unwrap();
		assert_ne!(dark_key.key, key.key);
		assert!(!dark_key.cached);
		// An edit to the project is another key.
		let mut state = Map::new();
		state.insert("licence.accepted".into(), Value::String("yes".into()));
		assert_ne!(
			s.real_render_key(target, "welcome", &state).unwrap().key,
			key.key
		);
	}

	#[test]
	fn any_windows_target_can_be_drawn_as_the_lintel_window_would_draw_it() {
		let (dir, s, root) = open_example("lt-fizz");
		s.set_real_render(Arc::new(ShellRunner::new()), dir.path().join("cache"));
		let exe = fake_canvas(dir.path());
		s.set_build_runtime(RuntimeKind::CanvasHostRunner, Some(exe.to_str().unwrap()))
			.unwrap();
		let web = "windows-x86_64:web";
		// Without the option, a web target is not a runtime the Studio renders.
		assert!(s.real_render_key(web, "welcome", &Map::new()).is_err());
		let lintel = RenderOptions {
			lintel: true,
			scheme: Some(Scheme::Dark),
		};
		let key = s
			.real_render_key_with(web, "welcome", &Map::new(), &lintel)
			.unwrap();
		assert_eq!(key.runtime, Runtime::Canvas);
		// The theme's colour files go beside the runner, and change the key.
		let colours = root.join("themes/fizz-modern/canvas");
		fs::create_dir_all(&colours).unwrap();
		fs::write(colours.join("light.json"), "{\"roles\":{}}").unwrap();
		let with_colours = s
			.real_render_key_with(web, "welcome", &Map::new(), &lintel)
			.unwrap();
		assert_ne!(with_colours.key, key.key);
		let job = s
			.real_render_start_with(web, "welcome", &Map::new(), &lintel)
			.unwrap();
		let done = wait_done(&s, &job.job);
		assert_eq!(done.state, RenderState::Done, "{:?}", done.error);
		let calls = fs::read_to_string(exe.with_file_name("calls.txt")).unwrap();
		assert!(calls.contains("--theme dark"), "{calls}");
		assert!(calls.contains("light={\"roles\":{}}"), "{calls}");
		// A step the flow never shows is the runner's own sentence.
		let job = s
			.real_render_start_with(web, "nowhere", &Map::new(), &lintel)
			.unwrap();
		let failed = wait_done(&s, &job.job);
		assert_eq!(failed.state, RenderState::Failed);
		assert!(
			failed
				.error
				.unwrap()
				.message
				.contains("no page for the step `nowhere`")
		);
	}

	#[test]
	fn a_missing_canvas_runner_says_where_to_name_one() {
		let (dir, s, _) = open_example("planboard");
		s.set_real_render(Arc::new(ShellRunner::new()), dir.path().join("cache"));
		s.load_build_runtimes(BuildRuntimes {
			canvas_host_runner: Some(dir.path().join("none").display().to_string()),
			..BuildRuntimes::default()
		});
		let canvas = s
			.real_render_tools()
			.into_iter()
			.find(|t| t.runtime == Runtime::Canvas)
			.unwrap();
		assert!(!canvas.ready);
		assert_eq!(canvas.missing, ["the canvas runner for this machine"]);
		assert!(
			canvas.hint.contains("Preferences > Runtimes"),
			"{}",
			canvas.hint
		);
		let e = s
			.real_render_start("windows-x86_64:canvas", "welcome", &Map::new())
			.unwrap_err();
		assert!(e.to_string().contains("canvas"), "{e}");
	}

	/// The Lintel frame's budgets with the real runner (`LIMINST_CANVAS_HOST_RUNNER` or a checkout's
	/// release build): `cargo nextest run -p li-studio --run-ignored only a_real_lintel_frame --no-capture`.
	#[test]
	#[ignore = "needs a built canvas runner; a manual check of the frame's budgets"]
	fn a_real_lintel_frame_is_quick() {
		let (dir, s, _) = open_example("planboard");
		s.set_real_render(Arc::new(ShellRunner::new()), dir.path().join("cache"));
		let target = "windows-x86_64:canvas";
		let options = RenderOptions {
			lintel: true,
			scheme: Some(Scheme::Dark),
		};
		let began = Instant::now();
		let job = s
			.real_render_start_with(target, "welcome", &Map::new(), &options)
			.unwrap();
		let done = wait_done(&s, &job.job);
		assert_eq!(done.state, RenderState::Done, "{:?}", done.error);
		let uncached = began.elapsed();
		let again = Instant::now();
		let second = s
			.real_render_start_with(target, "welcome", &Map::new(), &options)
			.unwrap();
		let cached = again.elapsed();
		assert!(second.image.unwrap().cached);
		println!(
			"Lintel frame: {} ms uncached ({} ms in the runner), {} ms cached",
			uncached.as_millis(),
			done.elapsed_ms,
			cached.as_millis()
		);
		assert!(uncached < Duration::from_secs(1), "{uncached:?}");
		assert!(cached < Duration::from_millis(100), "{cached:?}");
	}

	#[test]
	fn the_encoder_matches_the_standard_alphabet() {
		assert_eq!(b64(b""), "");
		assert_eq!(b64(b"f"), "Zg==");
		assert_eq!(b64(b"fo"), "Zm8=");
		assert_eq!(b64(b"foo"), "Zm9v");
		assert_eq!(b64(b"foobar"), "Zm9vYmFy");
	}
}
