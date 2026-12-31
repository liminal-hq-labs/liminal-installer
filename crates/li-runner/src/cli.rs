// The `liminal-engine` argument parser and lifecycle commands.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::collections::BTreeMap;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand, ValueEnum};
use li_engine::bundle::{bundled_target, bundled_version, extract_project, pinned_key};
use li_engine::{
	CommitFn, EngineError, FlowEnv, FlowOutcome, FlowRunner, InstallRequest, LaunchOutcome,
	LipPayload, Machine, Payload, Progress, Project, ProjectScripts, RealMachine, RunOptions,
	State, Ui,
};
use li_model::{Layout, Node, Receipt, Scope, Step, StepType, Target};
use li_pack::Lip;
use li_render_tui::Look;
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::data;
use crate::ui::{ConsoleUi, TuiUi};
use crate::words::Words;
use crate::{RunnerError, RunnerResult, feedsrc};
use crate::{appended, stash};

#[derive(Debug, Parser)]
#[command(
	name = "liminal-engine",
	version,
	about = "Install, update, modify, repair, uninstall and launch a product from its bundled project",
	after_help = "Exit codes: 0 success, 1 failure (changes rolled back), 2 bad arguments, 3 cancelled."
)]
pub struct Cli {
	/// Answer every page from `--answer` values instead of drawing it (the default when there
	/// is no terminal)
	#[arg(long, global = true)]
	pub headless: bool,
	/// A flow answer, such as `install_dir=/opt/app` or `components=app,sound` (repeatable)
	#[arg(long = "answer", value_name = "KEY=VALUE", global = true)]
	pub answers: Vec<String>,
	/// The install directory (default: the `.run`'s own, or where this runner lives)
	#[arg(long, alias = "prefix", value_name = "DIR", global = true)]
	pub install_dir: Option<PathBuf>,
	/// How to draw pages (default: `retro` for `tui-retro` targets, else `plain`)
	#[arg(long, value_enum, global = true)]
	pub look: Option<LookArg>,
	#[command(subcommand)]
	pub command: Command,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum LookArg {
	Retro,
	Plain,
}

#[derive(Debug, Subcommand)]
pub enum Command {
	/// Run the install flow
	Install(InstallArgs),
	/// Update to the release a signed feed points at
	Update(UpdateArgs),
	/// Add or remove components
	Modify(ModifyArgs),
	/// Restore files that are missing or changed
	Repair,
	/// Undo the install and remove the receipt
	Uninstall(UninstallArgs),
	/// Start the installed product
	Launch(LaunchArgs),
}

#[derive(Debug, Args)]
pub struct InstallArgs {
	/// The folder the `.run` extracted to; it holds `payload.lip`
	#[arg(long, value_name = "DIR")]
	pub from: Option<PathBuf>,
	/// A `.lip` to install from, instead of `<from>/payload.lip`
	#[arg(long, value_name = "FILE")]
	pub lip: Option<PathBuf>,
	/// Install only these components, plus the required ones (repeatable)
	#[arg(long = "component", value_name = "ID")]
	pub components: Vec<String>,
	/// The feed to remember for later updates
	#[arg(long, value_name = "URL|PATH")]
	pub feed: Option<String>,
	/// The channel to remember with the feed
	#[arg(long, value_name = "NAME")]
	pub channel: Option<String>,
}

#[derive(Debug, Args)]
pub struct UpdateArgs {
	/// The feed: a URL, a `feed.json` or the folder that holds it (default: the receipt's)
	#[arg(long, value_name = "URL|PATH")]
	pub feed: Option<String>,
	/// Verify the feed with this public key instead of the one pinned at install
	#[arg(long, value_name = "FILE")]
	pub feed_key: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct ModifyArgs {
	/// The components to have installed afterwards (repeatable; default: those installed now)
	#[arg(long = "component", value_name = "ID")]
	pub components: Vec<String>,
}

#[derive(Debug, Default, Args)]
pub struct UninstallArgs {
	/// Also delete the settings and saved games the product names, which cannot be undone;
	/// only with `--headless`
	#[arg(long, requires = "headless")]
	pub remove_data: bool,
}

#[derive(Debug, Args)]
pub struct LaunchArgs {
	/// A feed to check for a newer release first
	#[arg(long, value_name = "URL|PATH")]
	pub feed: Option<String>,
	/// Verify the feed with this public key instead of the one pinned at install
	#[arg(long, value_name = "FILE")]
	pub feed_key: Option<PathBuf>,
}

/// Parses `key=value` answers. A value is read as JSON when it parses (`true`, `3`, `["a"]`)
/// and as text otherwise.
pub fn parse_answers(answers: &[String]) -> RunnerResult<State> {
	let mut state = State::new();
	for a in answers {
		let (k, v) = a
			.split_once('=')
			.filter(|(k, _)| !k.is_empty())
			.ok_or_else(|| RunnerError::new(format!("`{a}` is not an answer; use KEY=VALUE")))?;
		let value = serde_json::from_str(v).unwrap_or_else(|_| Value::String(v.to_owned()));
		state.insert(k.to_owned(), value);
	}
	Ok(state)
}

/// The components a state selects: a list of ids, or one comma-separated string.
pub fn components_from(state: &State) -> Option<Vec<String>> {
	match state.get("components")? {
		Value::Array(a) => Some(
			a.iter()
				.filter_map(|v| v.as_str().map(str::to_owned))
				.collect(),
		),
		Value::String(s) => Some(
			s.split(',')
				.map(str::trim)
				.filter(|s| !s.is_empty())
				.map(str::to_owned)
				.collect(),
		),
		_ => None,
	}
}

fn absolute(p: &Path) -> PathBuf {
	std::path::absolute(p).unwrap_or_else(|_| p.to_owned())
}

/// Loads the project bundled in a `.lip`. A build that says which renderer it is for (the
/// `os-arch:renderer` form) leaves only that target, so a project with several targets of one
/// `os-arch` runs the right one.
fn load_project(lip: &Lip, target: Option<&str>) -> RunnerResult<(TempDir, Project)> {
	let tmp = tempfile::tempdir().map_err(|e| RunnerError::new(e.to_string()))?;
	extract_project(lip, tmp.path())?;
	let mut project = Project::load(tmp.path())?;
	if let Some(full) = target.filter(|t| t.contains(':')) {
		project.installer.targets.retain(|t| t.full_id() == full);
	}
	Ok((tmp, project))
}

fn script_env(
	m: &dyn Machine,
	target: &str,
	install: &Path,
	version: &str,
) -> BTreeMap<String, String> {
	BTreeMap::from([
		("os".to_owned(), m.os().to_owned()),
		("arch".to_owned(), m.arch().to_owned()),
		("target".to_owned(), target.to_owned()),
		("install".to_owned(), install.to_string_lossy().into_owned()),
		("version".to_owned(), version.to_owned()),
	])
}

/// Everything a flow needs besides the work its commit step does.
struct Drive<'a> {
	project: &'a Project,
	target: &'a Target,
	scripts: &'a ProjectScripts,
	env: FlowEnv,
	/// Whether a page may offer to start the product.
	offers_launch: bool,
	/// Whether a failed run ends on the project's own page, when it has one.
	screens: bool,
	/// What the confirming page of an uninstall shows about settings and saved games.
	data: data::Page,
}

/// The layout ids of a project's own pages for a run that failed and a repair that is done.
const FAILED_SCREEN: &str = "failed";
const REPAIRED_SCREEN: &str = "repaired";

/// Shows the project's layout `id` as a last page, when it has one, and waits for it to be left.
fn project_screen(project: &Project, target: &Target, ui: &mut dyn Ui, id: &str, mut state: State) {
	let Some(layout) = project.screen_for(target, id, id, "finish") else {
		return;
	};
	let step = Step {
		id: id.to_owned(),
		kind: StepType::Finish,
		layout: Some(id.to_owned()),
		when: None,
		on_enter: None,
		next: None,
		branches: Vec::new(),
	};
	ui.page(&step, Some(&layout), &mut state);
}

/// Takes the "after setup" boxes off a page that cannot act on them.
fn without_launch(node: &mut Node) {
	node.children
		.retain(|c| c.bind.as_deref() != Some(LAUNCH_BIND));
	node.children.iter_mut().for_each(without_launch);
	node.overrides.values_mut().for_each(without_launch);
}

/// The finish page's "after setup" list, and its one item with a meaning.
const LAUNCH_BIND: &str = "finish.launch";

fn wants_launch(state: &State) -> bool {
	match state.get(LAUNCH_BIND) {
		Some(Value::Array(items)) => items.iter().any(|i| i == "launch"),
		Some(Value::String(item)) => item == "launch",
		_ => false,
	}
}

impl<'a> Drive<'a> {
	fn new(
		project: &'a Project,
		target: &'a Target,
		scripts: &'a ProjectScripts,
		m: &dyn Machine,
		install_dir: &Path,
	) -> Self {
		Drive {
			project,
			target,
			scripts,
			env: FlowEnv {
				target: json!({
					"id": target.id,
					"renderer": target.renderer,
					"os": m.os(),
					"arch": m.arch(),
				}),
				system: li_engine::system_info(m, install_dir),
			},
			offers_launch: false,
			screens: false,
			data: data::Page::Nothing,
		}
	}

	fn layouts(&self, flow_id: &str) -> BTreeMap<String, Layout> {
		let mut out = BTreeMap::new();
		if let Some(flow) = self.project.flows.get(flow_id) {
			for step in &flow.steps {
				let Some(id) = step.layout.as_deref() else {
					continue;
				};
				let kind = format!("{:?}", step.kind).to_lowercase();
				if let Some(mut l) = self.project.screen_for(self.target, id, &step.id, &kind) {
					if !self.offers_launch {
						without_launch(&mut l.root);
					}
					data::draw_box(&mut l.root, &self.data);
					out.insert(id.to_owned(), l);
				}
			}
		}
		out
	}

	/// Walks the flow named `flow_id`, handing its pages to `ui`; `work` runs at the commit
	/// step. A project with no such flow just runs `work`, reporting progress to `ui`. A run that
	/// fails ends on the project's `failed` page, when it has one.
	fn run(
		&self,
		flow_id: &str,
		state: State,
		ui: &mut dyn Ui,
		work: &mut dyn FnMut(&State, &mut RunOptions<'_>) -> Result<(), EngineError>,
	) -> RunnerResult<State> {
		let result = self.walk(flow_id, state, ui, work);
		if let Err(RunnerError::Failed(message)) = &result
			&& self.screens
		{
			let mut state = State::new();
			state.insert("failure.message".into(), json!(message));
			project_screen(self.project, self.target, ui, FAILED_SCREEN, state);
		}
		result
	}

	fn walk(
		&self,
		flow_id: &str,
		state: State,
		ui: &mut dyn Ui,
		work: &mut dyn FnMut(&State, &mut RunOptions<'_>) -> Result<(), EngineError>,
	) -> RunnerResult<State> {
		let product = &self.project.installer.product.name;
		let Some(flow) = self.project.flows.get(flow_id) else {
			let mut report = |p: &Progress| ui.progress(p);
			let mut opts = RunOptions {
				cancel: None,
				on_progress: Some(&mut report),
			};
			work(&state, &mut opts).map_err(|e| failed(e, product))?;
			return Ok(state);
		};
		let layouts = self.layouts(flow_id);
		let mut runner = FlowRunner::new(flow, self.env.clone())
			.with_layouts(&layouts)
			.with_scripts(self.scripts)
			.with_state(state);
		let mut commit: Box<CommitFn<'_>> = Box::new(|st, report| {
			let mut opts = RunOptions {
				cancel: None,
				on_progress: Some(report),
			};
			work(st, &mut opts)
		});
		match runner
			.run(ui, &mut *commit)
			.map_err(|e| failed(e, product))?
		{
			FlowOutcome::Finished => Ok(std::mem::take(&mut runner.state)),
			FlowOutcome::Cancelled => Err(RunnerError::Cancelled),
		}
	}
}

/// An engine error as the runner reports it, worded for the person.
fn failed(error: EngineError, product: &str) -> RunnerError {
	match error {
		EngineError::Cancelled => RunnerError::Cancelled,
		other => RunnerError::new(crate::plain::failure(&other, product)),
	}
}

/// What a lifecycle command does, so a renderer can say so.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
	Install,
	Update,
	Modify,
	Repair,
	Uninstall,
}

impl Mode {
	pub fn as_str(self) -> &'static str {
		match self {
			Mode::Install => "install",
			Mode::Update => "update",
			Mode::Modify => "modify",
			Mode::Repair => "repair",
			Mode::Uninstall => "uninstall",
		}
	}
}

/// What a renderer is told about the run before its first page.
pub struct UiContext<'a> {
	pub mode: Mode,
	pub project: &'a Project,
	pub target: &'a Target,
	/// The install directory the run starts with: the one chosen, or the receipt's.
	pub install_dir: &'a Path,
	pub version: &'a str,
	/// The files the run installs from, when there are any to read.
	pub payload: Option<&'a dyn Payload>,
	pub machine: &'a dyn Machine,
	pub cli: &'a Cli,
}

/// Where a lifecycle command gets its pages from: the terminal, or another renderer such as the
/// web runner's window.
pub trait UiProvider {
	/// Whether the product can be started from this window once setup is done. A provider that
	/// says no never draws the finish page's "Start" box.
	fn starts_programs(&self) -> bool {
		false
	}

	/// Whether this window can offer to delete a person's settings and saved games at uninstall.
	fn offers_data_removal(&self) -> bool {
		false
	}

	/// Whether a project's own `failed` and `repaired` layouts are shown here.
	fn shows_project_screens(&self) -> bool {
		false
	}

	/// The `Ui` for a flow's pages and its progress.
	fn page_ui(&mut self, cx: &UiContext) -> RunnerResult<Box<dyn Ui>>;

	/// The `Ui` for work that has no flow (`repair`): it only reports progress.
	fn status_ui(&mut self, _cx: &UiContext) -> RunnerResult<Box<dyn Ui>> {
		Ok(Box::new(ConsoleUi::new(State::new())))
	}
}

/// The default provider: `tui` pages in a terminal, answers from `--answer` without one.
pub struct TerminalUis;

impl UiProvider for TerminalUis {
	fn page_ui(&mut self, cx: &UiContext) -> RunnerResult<Box<dyn Ui>> {
		make_ui(cx)
	}
}

fn use_tui(cli: &Cli) -> bool {
	!cli.headless && std::io::stdin().is_terminal() && std::io::stdout().is_terminal()
}

fn make_ui(cx: &UiContext) -> RunnerResult<Box<dyn Ui>> {
	let (cli, target) = (cx.cli, cx.target);
	if use_tui(cli) {
		let look = match cli.look {
			Some(LookArg::Retro) => Look::Retro,
			Some(LookArg::Plain) => Look::Plain,
			None if target.renderer == "tui-retro" => Look::Retro,
			None => Look::Plain,
		};
		Ok(Box::new(TuiUi::new(look, Words::new(cx))))
	} else {
		Ok(Box::new(ConsoleUi::new(parse_answers(&cli.answers)?)))
	}
}

fn detect_target(project: &Project, m: &dyn Machine) -> Option<String> {
	let id = format!("{}-{}", m.os(), m.arch());
	project.target(&id).map(|t| t.id.clone()).or_else(|| {
		match project.installer.targets.as_slice() {
			[only] => Some(only.id.clone()),
			_ => None,
		}
	})
}

/// Where the payload is when none is named: beside the runner (a staged bundle), or one folder up
/// from it (the `.run`'s `engine/` folder).
fn default_from() -> Option<PathBuf> {
	let exe = std::env::current_exe().ok()?;
	let beside = exe.parent()?.to_path_buf();
	[beside.clone(), beside.parent()?.to_path_buf()]
		.into_iter()
		.find(|d| d.join(stash::PAYLOAD).is_file())
}

fn plain_target(full: &str) -> &str {
	full.split(':').next().unwrap_or(full)
}

fn scope_of(project: &Project) -> Scope {
	match project.installer.defaults.scope {
		Scope::Ask => Scope::User,
		s => s,
	}
}

/// The machine for an install `scope`. A machine scope on Windows needs an elevated process: when
/// this one is not, the runner starts itself again with the `runas` verb (the elevation prompt),
/// waits, and exits with the elevated run's exit code, so nothing here runs twice.
fn machine_for(scope: Scope) -> RunnerResult<RealMachine> {
	let m = RealMachine::from_environment_scoped(scope);
	if scope == Scope::Machine && !m.is_elevated() {
		eprintln!("this install is machine-wide; asking Windows for administrator rights");
		let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
		let relaunched = m.relaunch_elevated(&args).map_err(|e| {
			RunnerError::new(format!(
				"a machine-wide install needs administrator rights: {e}"
			))
		})?;
		if let Some(code) = relaunched {
			appended::remove_staged();
			std::process::exit(code);
		}
	}
	Ok(m)
}

fn install(cli: &Cli, a: &InstallArgs, ui: &mut dyn UiProvider) -> RunnerResult<()> {
	// A one-file setup carries its pack; it goes into a temporary folder that lives as long as this run.
	let staged = if a.from.is_none() && a.lip.is_none() {
		appended::stage()?
	} else {
		None
	};
	let from = a
		.from
		.clone()
		.map(|p| absolute(&p))
		.or_else(|| staged.as_ref().map(|s| s.path().to_path_buf()))
		.or_else(default_from);
	let lip_path = a
		.lip
		.clone()
		.or_else(|| from.as_ref().map(|f| f.join(stash::PAYLOAD)))
		.ok_or_else(|| RunnerError::new("nothing to install; pass --from DIR or --lip FILE"))?;
	let bytes = std::fs::read(&lip_path)
		.map_err(|e| RunnerError::new(format!("{}: {e}", lip_path.display())))?;
	let lip = Lip::parse(&bytes)?;
	let (_tmp, project) = load_project(&lip, bundled_target(&lip).as_deref())?;
	let mut m = machine_for(scope_of(&project))?;
	let target_id = bundled_target(&lip)
		.map(|t| plain_target(&t).to_owned())
		.or_else(|| detect_target(&project, &m))
		.ok_or_else(|| RunnerError::new("the payload does not say which target it is for"))?;
	let target = project
		.target(&target_id)
		.ok_or_else(|| RunnerError::new(format!("the project has no target `{target_id}`")))?
		.clone();
	let version = bundled_version(&lip);
	let key = pinned_key(&lip)?;
	let default_dir = cli
		.install_dir
		.clone()
		.or_else(|| {
			(staged.is_some() || is_first_stage_copy()).then(|| {
				appended::default_install_dir(
					&project.installer.product.name,
					scope_of(&project) == Scope::Machine,
				)
			})
		})
		.or_else(|| from.clone())
		.map(|p| absolute(&p))
		.ok_or_else(|| RunnerError::new("say where to install with --install-dir DIR"))?;

	let mut state = State::new();
	state.insert("install_dir".into(), json!(default_dir.to_string_lossy()));
	if !a.components.is_empty() {
		state.insert("components".into(), json!(a.components));
	}
	let env = script_env(
		&m,
		&target.id,
		&default_dir,
		version.as_deref().unwrap_or("0.0.0"),
	);
	let scripts = ProjectScripts::load(&project, env, m.script_fs())?;
	// Never from a run with administrator rights, which the product would inherit; and only when
	// there is a program to start and a window that can.
	let draws_launch = ui.starts_programs()
		&& !m.has_admin_rights()
		&& project
			.components
			.components
			.iter()
			.any(|c| !c.shortcut.is_empty());
	// A silent run keeps the box on its pages, which nobody sees, and never acts on it.
	let offers_launch = draws_launch && !cli.headless;
	let screens = ui.shows_project_screens() && !cli.headless;
	let mut drive = Drive::new(&project, &target, &scripts, &m, &default_dir);
	drive.offers_launch = draws_launch;
	drive.screens = screens;
	let payload = LipPayload(lip.clone());
	let mut ui = ui.page_ui(&UiContext {
		mode: Mode::Install,
		project: &project,
		target: &target,
		install_dir: &default_dir,
		version: version.as_deref().unwrap_or("0.0.0"),
		payload: Some(&payload),
		machine: &m,
		cli,
	})?;
	let feed = a.feed.clone();
	let channel = a
		.channel
		.clone()
		.or_else(|| feed.as_ref().map(|_| "stable".to_owned()));
	let mut done: Option<(Receipt, PathBuf)> = None;
	let mut work = |st: &State, opts: &mut RunOptions<'_>| -> Result<(), EngineError> {
		let dir = st
			.get("install_dir")
			.and_then(Value::as_str)
			.map_or_else(|| default_dir.clone(), |s| absolute(Path::new(s)));
		let req = InstallRequest {
			target: target.id.clone(),
			install_dir: dir.clone(),
			scope: scope_of(&project),
			components: components_from(st),
			version: version.clone(),
			feed: feed.clone(),
			channel: channel.clone(),
			uninstaller: Some(stash::kept_program()),
		};
		let receipt = data::noted(&project, scope_of(&project), &dir, || {
			li_engine::install(&mut m, &project, &payload, &req, opts)
		})?;
		done = Some((receipt, dir));
		Ok(())
	};
	let flow = project
		.flows
		.contains_key("install")
		.then_some("install")
		.ok_or_else(|| RunnerError::new("the project has no install flow"))?;
	let answers = drive.run(flow, state, &mut *ui, &mut work)?;
	let (receipt, dir) =
		done.ok_or_else(|| RunnerError::new("the install flow ended without installing"))?;
	stash::save(&dir, &bytes, key.as_ref())?;
	if let Some(from) = &from {
		stash::clean_bootstrap(from, &dir);
	}
	drop(ui);
	println!(
		"Installed {} {} to {}",
		receipt.product,
		receipt.installed,
		dir.display()
	);
	// The install stands whether or not the program starts.
	if offers_launch
		&& wants_launch(&answers)
		&& let Err(e) = li_engine::launch(&mut m, &dir, None, true)
	{
		eprintln!(
			"liminal-engine: {} could not be started: {e}",
			receipt.product
		);
	}
	Ok(())
}

/// An existing install, opened from the runner's stash.
struct Installed {
	dir: PathBuf,
	lip: Lip,
	_tmp: TempDir,
	project: Project,
	receipt: Receipt,
	target: Target,
}

impl Installed {
	fn context<'a>(
		&'a self,
		mode: Mode,
		payload: Option<&'a dyn Payload>,
		machine: &'a dyn Machine,
		cli: &'a Cli,
	) -> UiContext<'a> {
		UiContext {
			mode,
			project: &self.project,
			target: &self.target,
			install_dir: &self.dir,
			version: &self.receipt.installed,
			payload,
			machine,
			cli,
		}
	}
}

fn open(cli: &Cli, m: &dyn Machine) -> RunnerResult<Installed> {
	let dir = cli
		.install_dir
		.clone()
		.map(|p| absolute(&p))
		.or_else(stash::install_dir_of_current_exe)
		.ok_or_else(|| RunnerError::new("say which install with --install-dir DIR"))?;
	let receipt = li_engine::read_receipt(m, &dir)?;
	let bytes = stash::read(&dir, stash::PAYLOAD)?;
	let lip = Lip::parse(&bytes)?;
	let (tmp, project) = load_project(&lip, Some(&receipt.target))?;
	let target = project
		.target(plain_target(&receipt.target))
		.ok_or_else(|| RunnerError::new(format!("the project has no target `{}`", receipt.target)))?
		.clone();
	Ok(Installed {
		dir,
		lip,
		_tmp: tmp,
		project,
		receipt,
		target,
	})
}

fn feed_key(inst: &Installed, file: Option<&Path>) -> RunnerResult<li_pack::VerifyingKey> {
	if let Some(f) = file {
		return Ok(li_pack::read_public_key(f)?);
	}
	stash::pinned_key(&inst.dir)?.ok_or_else(|| {
		RunnerError::new(
			"this install pins no feed key (set `signing.feed_key` in installer.toml) so the feed cannot be trusted; pass --feed-key FILE to choose one",
		)
	})
}

fn update(cli: &Cli, a: &UpdateArgs, ui: &mut dyn UiProvider) -> RunnerResult<()> {
	let inst = open(cli, &RealMachine::from_environment())?;
	let mut m = machine_for(inst.receipt.scope)?;
	if !li_engine::tauri::updates::installer_owns(&inst.receipt) {
		println!(
			"{} is updated by the app itself (updates mode `{}`); the installer has nothing to do",
			inst.receipt.product,
			li_engine::tauri::updates::mode_of(&inst.receipt).as_str()
		);
		return Ok(());
	}
	let spec = a
		.feed
		.clone()
		.or_else(|| inst.receipt.feed.clone())
		.ok_or_else(|| RunnerError::new("no feed to update from; pass --feed URL|PATH"))?;
	let key = feed_key(&inst, a.feed_key.as_deref())?;
	let (feed, feed_json) = feedsrc::load_feed(&spec, &key, stash::last_feed(&inst.dir).as_ref())?;
	let Some(info) = li_engine::find_update(&inst.receipt, &feed) else {
		println!(
			"{} {} is up to date",
			inst.receipt.product, inst.receipt.installed
		);
		stash::write(&inst.dir, stash::FEED_SEEN, &feed_json)?;
		return Ok(());
	};
	let loc = feedsrc::artefact_location(&feedsrc::feed_location(&spec), &info.artefact.url);
	let bytes = feedsrc::fetch(&loc)?;
	li_pack::verify_artefact(&bytes, &info.artefact)?;
	let new_lip = Lip::parse(&bytes)?;
	let (_tmp, project) = load_project(&new_lip, Some(&inst.receipt.target))?;
	let target = project
		.target(plain_target(&inst.receipt.target))
		.ok_or_else(|| RunnerError::new("the new release no longer has this target"))?
		.clone();
	let env = script_env(&m, &target.id, &inst.dir, &info.version);
	let scripts = ProjectScripts::load(&project, env, m.script_fs())?;
	let mut drive = Drive::new(&project, &target, &scripts, &m, &inst.dir);
	drive.screens = ui.shows_project_screens() && !cli.headless;
	let new_payload = LipPayload(new_lip.clone());
	let mut ui = ui.page_ui(&UiContext {
		mode: Mode::Update,
		project: &project,
		target: &target,
		install_dir: &inst.dir,
		version: &info.version,
		payload: Some(&new_payload),
		machine: &m,
		cli,
	})?;
	let mut state = State::new();
	state.insert("components".into(), json!(inst.receipt.components));
	// What the `builtin:check-feed` step finds, for the flow's branch and the offer page.
	state.insert(
		"update".into(),
		json!({ "available": true, "version": info.version, "current": inst.receipt.installed }),
	);
	let mut updated: Option<Receipt> = None;
	let mut work = |_: &State, opts: &mut RunOptions<'_>| -> Result<(), EngineError> {
		// A copy from before the product named its folders goes on the list here.
		updated = Some(data::noted(
			&project,
			inst.receipt.scope,
			&inst.dir,
			|| li_engine::update(&mut m, &project, &inst.dir, &feed, &bytes, opts),
		)?);
		Ok(())
	};
	drive.run("update", state, &mut *ui, &mut work)?;
	let receipt =
		updated.ok_or_else(|| RunnerError::new("the update flow ended without updating"))?;
	stash::write(&inst.dir, stash::PAYLOAD, &bytes)?;
	stash::write(&inst.dir, stash::FEED_SEEN, &feed_json)?;
	drop(ui);
	println!(
		"Updated {} from {} to {}",
		receipt.product, inst.receipt.installed, receipt.installed
	);
	Ok(())
}

fn modify(cli: &Cli, a: &ModifyArgs, ui: &mut dyn UiProvider) -> RunnerResult<()> {
	let inst = open(cli, &RealMachine::from_environment())?;
	let mut m = machine_for(inst.receipt.scope)?;
	let env = script_env(&m, &inst.target.id, &inst.dir, &inst.receipt.installed);
	let scripts = ProjectScripts::load(&inst.project, env, m.script_fs())?;
	let mut drive = Drive::new(&inst.project, &inst.target, &scripts, &m, &inst.dir);
	drive.screens = ui.shows_project_screens() && !cli.headless;
	let payload = LipPayload(inst.lip.clone());
	let mut ui = ui.page_ui(&inst.context(Mode::Modify, Some(&payload), &m, cli))?;
	let mut state = State::new();
	let wanted = if a.components.is_empty() {
		inst.receipt.components.clone()
	} else {
		a.components.clone()
	};
	state.insert("components".into(), json!(wanted));
	let mut result: Option<Receipt> = None;
	let mut work = |st: &State, opts: &mut RunOptions<'_>| -> Result<(), EngineError> {
		let comps = components_from(st).unwrap_or_else(|| wanted.clone());
		result = Some(data::noted(
			&inst.project,
			inst.receipt.scope,
			&inst.dir,
			|| li_engine::modify(&mut m, &inst.project, &payload, &inst.dir, &comps, opts),
		)?);
		Ok(())
	};
	drive.run("modify", state, &mut *ui, &mut work)?;
	let receipt =
		result.ok_or_else(|| RunnerError::new("the modify flow ended without changes"))?;
	drop(ui);
	println!("Components now: {}", receipt.components.join(", "));
	Ok(())
}

fn repair(cli: &Cli, ui: &mut dyn UiProvider) -> RunnerResult<()> {
	let inst = open(cli, &RealMachine::from_environment())?;
	let mut m = machine_for(inst.receipt.scope)?;
	let payload = LipPayload(inst.lip.clone());
	let screens = ui.shows_project_screens() && !cli.headless;
	let mut ui = ui.status_ui(&inst.context(Mode::Repair, Some(&payload), &m, cli))?;
	let mut report = |p: &Progress| ui.progress(p);
	let mut opts = RunOptions {
		cancel: None,
		on_progress: Some(&mut report),
	};
	let r = li_engine::repair(&mut m, &payload, &inst.dir, &mut opts)
		.map_err(|e| failed(e, &inst.project.installer.product.name));
	if screens {
		let (id, state) = match &r {
			Ok(_) => (REPAIRED_SCREEN, State::new()),
			Err(e) => {
				let message = json!(e.to_string());
				(
					FAILED_SCREEN,
					State::from_iter([("failure.message".to_owned(), message)]),
				)
			}
		};
		project_screen(&inst.project, &inst.target, &mut *ui, id, state);
	}
	let r = r?;
	println!("Checked {} items; restored {}", r.checked, r.restored.len());
	for s in &r.restored {
		println!("  restored {s}");
	}
	Ok(())
}

fn uninstall(cli: &Cli, a: &UninstallArgs, ui: &mut dyn UiProvider) -> RunnerResult<()> {
	let inst = open(cli, &RealMachine::from_environment())?;
	let mut m = machine_for(inst.receipt.scope)?;
	let env = script_env(&m, &inst.target.id, &inst.dir, &inst.receipt.installed);
	let scripts = ProjectScripts::load(&inst.project, env, m.script_fs())?;
	let mut drive = Drive::new(&inst.project, &inst.target, &scripts, &m, &inst.dir);
	drive.screens = ui.shows_project_screens() && !cli.headless;
	if cli
		.answers
		.iter()
		.any(|a| a.split('=').next() == Some(data::BIND))
	{
		return Err(RunnerError::new(format!(
			"`{}` cannot be answered; use `uninstall --headless --remove-data`",
			data::BIND
		)));
	}
	// Looked at only when there is a way to ask for it.
	let offered = a.remove_data || (ui.offers_data_removal() && !cli.headless);
	let offer = if offered {
		data::Offer::look(&inst.project, &inst.receipt, &inst.dir)
	} else {
		data::Offer::Nothing
	};
	if a.remove_data {
		if let Some(why) = offer.refusal(&inst.receipt.product) {
			return Err(RunnerError::new(format!(
				"--remove-data is refused and nothing was changed: {why}"
			)));
		}
	} else {
		drive.data = offer.page(&inst.receipt.product);
	}
	// Asked for while the folder is there, to match what was noted.
	let listed = li_engine::userdata::listed_as(&inst.dir);
	let payload = LipPayload(inst.lip.clone());
	let ui = ui.page_ui(&inst.context(Mode::Uninstall, Some(&payload), &m, cli))?;
	let box_state = data::BoxState::default();
	let mut ui = data::DataUi::new(ui, &inst.target.renderer, box_state.clone());
	let mut work = |st: &State, opts: &mut RunOptions<'_>| -> Result<(), EngineError> {
		li_engine::uninstall(&mut m, Some(&inst.project), &inst.dir, opts)?;
		// The program is gone and cannot be brought back from here on, so this is the time.
		if let data::Offer::Folders(folders) = &offer
			&& (a.remove_data || box_state.ticked() && data::ticked(st.get(data::BIND)))
		{
			box_state.report(folders.delete(&inst.dir, cli.headless));
		} else if a.remove_data {
			println!("There were no settings or saved games to delete.");
		}
		data::forget_copy(&inst.receipt, listed.as_deref());
		Ok(())
	};
	drive.run("uninstall", State::new(), &mut ui, &mut work)?;
	ui.last_word(&inst.project);
	drop(ui);
	if is_uninstall_copy() {
		stash::remove_after_exit(&inst.dir);
	} else {
		stash::remove(&inst.dir);
	}
	println!(
		"Uninstalled {} from {}",
		inst.receipt.product,
		inst.dir.display()
	);
	Ok(())
}

/// The start of the name of the temporary folder an uninstall runs from.
const UNINSTALL_COPY: &str = "liminal-uninstall-";

/// The start of the name of the temporary folder the Win32 first stage unpacks a modern program into.
const FIRST_STAGE_COPY: &str = "liminal-setup-";

/// Whether this program was unpacked by the one-file setup's first stage (D232): its folder is temporary and goes when
/// the run ends, so what it installs must not default to a place beside it.
fn is_first_stage_copy() -> bool {
	std::env::current_exe().is_ok_and(|exe| {
		exe.parent()
			.and_then(Path::file_name)
			.is_some_and(|n| n.to_string_lossy().starts_with(FIRST_STAGE_COPY))
	})
}

/// Whether this process is the temporary copy an uninstall runs from.
fn is_uninstall_copy() -> bool {
	std::env::current_exe().is_ok_and(|exe| {
		exe.parent()
			.and_then(Path::file_name)
			.is_some_and(|n| n.to_string_lossy().starts_with(UNINSTALL_COPY))
	})
}

/// Windows will not delete a program that is running, so an uninstall started from the runner kept
/// in the install (`.liminal/runner`) could never remove it. When `cli` is such an uninstall, this
/// copies the program to a temporary folder, runs the same command line from the copy (naming the
/// install with `--install-dir`), waits, and returns its exit code; the copy removes the stash
/// and its own folder once both processes have gone. Anything else returns `None` and the caller
/// carries on. `LIMINAL_UNINSTALL_FROM_TEMP=1` does the same on other systems, which tests use.
pub fn rerun_uninstall_from_temp(cli: &Cli) -> Option<ExitCode> {
	rerun_uninstall_status(cli).map(|code| ExitCode::from(u8::try_from(code).unwrap_or(1)))
}

/// [`rerun_uninstall_from_temp`] with the exit code as a number, for a caller that is a library
/// and returns a code to its host (the WinUI shell's `li_run`).
pub fn rerun_uninstall_status(cli: &Cli) -> Option<i32> {
	if !matches!(cli.command, Command::Uninstall(_))
		|| !(cfg!(windows) || std::env::var_os("LIMINAL_UNINSTALL_FROM_TEMP").is_some())
	{
		return None;
	}
	let install = stash::install_dir_of_current_exe()?;
	let exe = std::env::current_exe().ok()?;
	let copy = match copy_to_temp(&exe) {
		Ok(c) => c,
		Err(e) => {
			eprintln!("liminal-engine: cannot copy the uninstaller to a temporary folder: {e}");
			return Some(1);
		}
	};
	let mut args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
	if cli.install_dir.is_none() {
		args.push("--install-dir".into());
		args.push(install.into_os_string());
	}
	let status = std::process::Command::new(&copy).args(args).status();
	// The copy is gone from unix at once; on Windows it schedules its own folder's removal.
	if !cfg!(windows) {
		let _ = std::fs::remove_dir_all(copy.parent().unwrap_or(&copy));
	}
	Some(match status {
		Ok(s) => s.code().unwrap_or(1),
		Err(e) => {
			eprintln!("liminal-engine: cannot start the uninstaller from a temporary folder: {e}");
			1
		}
	})
}

/// Copies the program to a new temporary folder and returns where its copy is. A program that has `li_setup.dll`
/// beside it is the WinUI 3 shell, which cannot start from its executable alone: its whole folder is copied.
fn copy_to_temp(exe: &Path) -> std::io::Result<PathBuf> {
	let dir = tempfile::Builder::new()
		.prefix(UNINSTALL_COPY)
		.tempdir()?
		.keep();
	let dest = dir.join(exe.file_name().unwrap_or_else(|| "liminal-runner".as_ref()));
	match exe.parent().filter(|p| p.join("li_setup.dll").is_file()) {
		Some(shell) => copy_tree(shell, &dir)?,
		None => {
			std::fs::copy(exe, &dest)?;
			stash::make_writable(&dest)?;
		}
	}
	Ok(dest)
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
	std::fs::create_dir_all(to)?;
	for entry in std::fs::read_dir(from)? {
		let entry = entry?;
		let target = to.join(entry.file_name());
		if entry.file_type()?.is_dir() {
			copy_tree(&entry.path(), &target)?;
		} else {
			std::fs::copy(entry.path(), &target)?;
			stash::make_writable(&target)?;
		}
	}
	Ok(())
}

fn launch(cli: &Cli, a: &LaunchArgs) -> RunnerResult<()> {
	let mut m = RealMachine::from_environment();
	let mut inst = open(cli, &m)?;
	// The app may have updated itself since the receipt was written; start from what is installed.
	if let Ok(Some(next)) = li_engine::reconcile_receipt(&mut m, &inst.dir) {
		inst.receipt = next;
	}
	let now = std::time::SystemTime::now()
		.duration_since(std::time::UNIX_EPOCH)
		.map_or(0, |d| d.as_secs());
	let interval = inst
		.receipt
		.updates
		.as_ref()
		.and_then(|u| u.check_interval_hours);
	let due = li_engine::tauri::updates::check_due(&m, &inst.dir, interval, now);
	let spec = a
		.feed
		.clone()
		.or_else(|| inst.receipt.feed.clone())
		.filter(|_| due && li_engine::tauri::updates::installer_owns(&inst.receipt));
	if spec.is_some() {
		let _ = li_engine::tauri::updates::record_check(&mut m, &inst.dir, now);
	}
	let feed = match (&spec, feed_key(&inst, a.feed_key.as_deref())) {
		(Some(spec), Ok(key)) => {
			feedsrc::load_feed(spec, &key, stash::last_feed(&inst.dir).as_ref())
				.map(|(f, _)| f)
				.map_err(|e| eprintln!("liminal-engine: not checking for updates: {e}"))
				.ok()
		}
		_ => None,
	};
	if let LaunchOutcome::UpdateAvailable(v) =
		li_engine::launch(&mut m, &inst.dir, feed.as_ref(), false)?
	{
		println!(
			"Version {v} is available; run `liminal-engine update` to install it. Starting {} anyway.",
			inst.receipt.installed
		);
		li_engine::launch(&mut m, &inst.dir, None, true)?;
	}
	Ok(())
}

/// Runs a parsed command line, taking each page from `ui`.
pub fn execute(cli: &Cli, ui: &mut dyn UiProvider) -> RunnerResult<()> {
	match &cli.command {
		Command::Install(a) => install(cli, a, ui),
		Command::Update(a) => update(cli, a, ui),
		Command::Modify(a) => modify(cli, a, ui),
		Command::Repair => repair(cli, ui),
		Command::Uninstall(a) => uninstall(cli, a, ui),
		Command::Launch(a) => launch(cli, a),
	}
}

/// Maps the result of [`execute`] to an exit code, saying why on standard error.
pub fn exit_code(result: RunnerResult<()>) -> ExitCode {
	match result {
		Ok(()) => ExitCode::SUCCESS,
		Err(RunnerError::Cancelled) => {
			eprintln!("liminal-engine: cancelled; every change was rolled back");
			ExitCode::from(3)
		}
		Err(e) => {
			eprintln!("liminal-engine: {e}");
			ExitCode::from(1)
		}
	}
}

/// Runs a parsed command line with the terminal for a front end and maps the result to an exit code.
pub fn run(cli: Cli) -> ExitCode {
	if let Some(code) = rerun_uninstall_from_temp(&cli) {
		return code;
	}
	exit_code(execute(&cli, &mut TerminalUis))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_uninstall_copy_of_a_winui_shell_is_its_whole_folder_and_of_a_runner_only_the_program() {
		let tmp = tempfile::tempdir().unwrap();
		let shell = tmp.path().join("shell");
		std::fs::create_dir_all(shell.join("Microsoft.UI/Assets")).unwrap();
		std::fs::write(shell.join("LiminalSetup.exe"), b"shell").unwrap();
		std::fs::write(shell.join("li_setup.dll"), b"dll").unwrap();
		std::fs::write(shell.join("Microsoft.UI/Assets/a.bin"), b"asset").unwrap();
		let copy = copy_to_temp(&shell.join("LiminalSetup.exe")).unwrap();
		let dir = copy.parent().unwrap().to_path_buf();
		assert_eq!(std::fs::read(&copy).unwrap(), b"shell");
		assert_eq!(std::fs::read(dir.join("li_setup.dll")).unwrap(), b"dll");
		assert_eq!(
			std::fs::read(dir.join("Microsoft.UI/Assets/a.bin")).unwrap(),
			b"asset"
		);
		std::fs::remove_dir_all(&dir).unwrap();

		let runner = tmp.path().join("runner");
		std::fs::create_dir_all(&runner).unwrap();
		std::fs::write(runner.join("liminal-runner.exe"), b"runner").unwrap();
		std::fs::write(runner.join("other.txt"), b"not carried").unwrap();
		let copy = copy_to_temp(&runner.join("liminal-runner.exe")).unwrap();
		let dir = copy.parent().unwrap().to_path_buf();
		assert_eq!(std::fs::read(&copy).unwrap(), b"runner");
		assert!(!dir.join("other.txt").exists());
		std::fs::remove_dir_all(&dir).unwrap();
	}

	#[test]
	fn answers_are_json_or_text() {
		let s = parse_answers(&[
			"install_dir=/opt/app".into(),
			"accepted=true".into(),
			"n=3".into(),
			"components=[\"a\",\"b\"]".into(),
		])
		.unwrap();
		assert_eq!(s["install_dir"], json!("/opt/app"));
		assert_eq!(s["accepted"], json!(true));
		assert_eq!(s["n"], json!(3));
		assert_eq!(components_from(&s), Some(vec!["a".into(), "b".into()]));
		assert!(parse_answers(&["nope".into()]).is_err());
		assert!(parse_answers(&["=x".into()]).is_err());
	}

	#[test]
	fn components_may_be_a_comma_list() {
		let s = parse_answers(&["components=app, sound".into()]).unwrap();
		assert_eq!(
			components_from(&s),
			Some(vec!["app".into(), "sound".into()])
		);
		assert_eq!(components_from(&State::new()), None);
	}
}
