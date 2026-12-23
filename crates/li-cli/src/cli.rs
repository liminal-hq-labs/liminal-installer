// The `liminst` argument parser and command dispatch.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand, ValueEnum};
use li_render_tui::Look;

use crate::build::{BuildRequest, NativeBuilder, resolve_version};
use crate::check::{DefaultChecker, EngineChecker, ProjectChecker, check_project, gate};
use crate::lpk::LpkCommand;
use crate::plan::EnginePlanner;
use crate::preview::{Only, PreviewOptions, preview};
use crate::project::{self, Project};
use crate::scaffold::{self, InitOptions};
use crate::util::to_json_tabs;
use crate::{CliError, CliResult, feed, keygen, lpk, theme_pack};
use li_build::{Cancel, NoProgress, build_target};

#[derive(Debug, Parser)]
#[command(
	name = "liminst",
	version,
	about = "Build, check and preview themed installers from one project",
	after_help = "Exit codes: 0 success, 1 the project has errors, 2 the command could not run."
)]
pub struct Cli {
	/// The folder that holds `installer/` (default: the current folder)
	#[arg(
		short = 'C',
		long = "project",
		global = true,
		value_name = "DIR",
		default_value = "."
	)]
	pub project: PathBuf,
	/// A folder of your own templates (`project/<id>/`, `page/<id>/`, `theme/<id>/`), listed after the bundled ones
	#[arg(long, global = true, value_name = "DIR")]
	pub templates_dir: Option<PathBuf>,
	#[command(subcommand)]
	pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
	/// Create installer/ in a product repository, from a template (default: neutral)
	Init(InitArgs),
	/// List and describe the templates `init` can use
	#[command(subcommand)]
	Template(TemplateCommand),
	/// Validate the project for every target
	Check(CheckArgs),
	/// Dry run: print the plan and draw each step as text
	Preview(PreviewArgs),
	/// Write the outputs for a target
	Build(BuildArgs),
	/// Print what a target's built installer says about the product: icons, Version tab, titles, names
	Identity(IdentityArgs),
	/// Make an Ed25519 key pair for signing feeds and themes
	Keygen(KeygenArgs),
	/// Work with release feeds
	#[command(subcommand)]
	Feed(FeedCommand),
	/// Work with themes
	#[command(subcommand)]
	Theme(ThemeCommand),
	/// Serve the project to agents over MCP, without a window
	Studio(StudioArgs),
	/// Pack, list, unpack and verify Liminal Packs (.LPK)
	#[command(subcommand)]
	Lpk(LpkCommand),
	/// Fill the project from another build system's config
	#[command(subcommand)]
	Import(ImportCommand),
}

#[derive(Debug, Subcommand)]
pub enum ImportCommand {
	/// Import a Tauri 2 project's `tauri.conf.json`: identity, resources, file types, deep
	/// links, WebView2, updater. Run it again to accept a change; `check` reports a stale import
	Tauri(ImportTauriArgs),
}

#[derive(Debug, Args)]
pub struct ImportTauriArgs {
	/// The `tauri.conf.json` to read (default: the one `[tauri] config` already names)
	#[arg(value_name = "PATH")]
	pub config: Option<PathBuf>,
	/// Print the report as JSON
	#[arg(long)]
	pub json: bool,
}

#[derive(Debug, Subcommand)]
pub enum TemplateCommand {
	/// List the bundled templates and any in --templates-dir
	List,
	/// Show a template: what it is for, its parameters and the files it writes
	Show(TemplateShowArgs),
}

#[derive(Debug, Args)]
pub struct TemplateShowArgs {
	/// The template's id, or `kind/id` when two kinds share one
	pub id: String,
}

#[derive(Debug, Args)]
pub struct InitArgs {
	/// Product id in reverse-DNS form, for example hq.liminal.planboard
	#[arg(long)]
	pub id: Option<String>,
	/// Product name shown to people
	#[arg(long)]
	pub name: Option<String>,
	/// Publisher name
	#[arg(long, default_value = "Unknown publisher")]
	pub publisher: String,
	/// Overwrite an existing scaffold
	#[arg(long)]
	pub force: bool,
	/// The project template to start from (see `liminst template list`)
	#[arg(long, default_value = "neutral", value_name = "ID")]
	pub template: String,
	/// A template parameter as `name=value`; repeat it, and give a multiple choice commas or repeats
	#[arg(long = "param", value_name = "NAME=VALUE", value_parser = parse_param)]
	pub params: Vec<(String, String)>,
	/// Print the files that would be written and write nothing
	#[arg(long)]
	pub dry_run: bool,
}

fn parse_param(raw: &str) -> Result<(String, String), String> {
	raw.split_once('=')
		.map(|(k, v)| (k.trim().to_owned(), v.to_owned()))
		.filter(|(k, _)| !k.is_empty())
		.ok_or_else(|| format!("{raw:?} is not name=value"))
}

#[derive(Debug, Args)]
pub struct KeygenArgs {
	/// Where to write the pair: `<OUT>.key` (secret) and `<OUT>.pub` (public)
	#[arg(long, default_value = "feed", value_name = "OUT")]
	pub out: PathBuf,
	/// Replace existing key files
	#[arg(long)]
	pub force: bool,
}

#[derive(Debug, Args)]
pub struct CheckArgs {
	/// Check only this target (repeatable)
	#[arg(short, long = "target", value_name = "ID")]
	pub targets: Vec<String>,
	/// Print the report as JSON
	#[arg(long)]
	pub json: bool,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum ShowArg {
	Steps,
	Tree,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum OnlyArg {
	All,
	Plan,
	Screens,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum StyleArg {
	Retro,
	Plain,
}

#[derive(Debug, Args)]
pub struct PreviewArgs {
	/// The target id, for example linux-x86_64
	#[arg(short, long, value_name = "ID")]
	pub target: String,
	/// Which flow to walk
	#[arg(long, default_value = "install")]
	pub flow: String,
	/// What to print
	#[arg(long, value_enum, default_value = "all")]
	pub only: OnlyArg,
	/// How to draw the screens
	#[arg(long, value_enum, default_value = "plain")]
	pub style: StyleArg,
	/// Screen size in cells, as COLSxROWS
	#[arg(long, default_value = "80x24", value_name = "COLSxROWS")]
	pub size: String,
	/// Print JSON instead of text
	#[arg(long)]
	pub json: bool,
	/// What to show: the steps and the plan, or the install tree (what lands where, with sizes and
	/// the disks it ships on)
	#[arg(long, value_enum, default_value = "steps")]
	pub show: ShowArg,
	/// With `--show tree`: the optional components to tick, comma separated (default: the ones that
	/// start ticked; required ones are always on)
	#[arg(long, value_delimiter = ',', value_name = "ID")]
	pub components: Option<Vec<String>>,
}

#[derive(Debug, Args)]
pub struct IdentityArgs {
	/// The target id, for example windows-x86
	#[arg(short, long, value_name = "ID")]
	pub target: String,
	/// The product version (default: from installer.toml or the latest git tag)
	#[arg(long)]
	pub version: Option<String>,
	/// Print JSON instead of text
	#[arg(long)]
	pub json: bool,
}

#[derive(Debug, Args)]
pub struct BuildArgs {
	/// The target id, for example linux-x86_64
	#[arg(short, long, value_name = "ID")]
	pub target: String,
	/// Where to write outputs (default: build/<target>)
	#[arg(short, long, value_name = "DIR")]
	pub out: Option<PathBuf>,
	/// The product version (default: from installer.toml or the latest git tag)
	#[arg(long)]
	pub version: Option<String>,
	/// Build only these outputs, for example run or deb (repeatable; default: the target's outputs)
	#[arg(long = "output", value_name = "NAME")]
	pub outputs: Vec<String>,
	/// The `liminal-engine` runner to carry in the `.run`; without it the `.run` only extracts
	#[arg(long, value_name = "PATH")]
	pub engine: Option<PathBuf>,
	/// The `SETUP.EXE` DOS runtime to carry in a DOS target's outputs; without it one is found or built from `dos/`
	#[arg(long, value_name = "PATH")]
	pub dos_runtime: Option<PathBuf>,
	/// The web runner (`liminal-runner`) to carry in a `web` target's bundle; without it the bundle holds a placeholder
	#[arg(long, value_name = "PATH")]
	pub web_runner: Option<PathBuf>,
	/// Build the web runner with Tauri first (`bun run --cwd apps/runner tauri build --no-bundle`; slow, needs the Tauri system libraries)
	#[arg(long)]
	pub build_web_runner: bool,
	/// The WinUI 3 shell's folder (`winui/tools/publish.ps1` writes it, or unzip the `WinUI shell` job's artefact) to carry in a `winui3` target's `setup-exe`
	#[arg(long, value_name = "DIR")]
	pub winui_shell: Option<PathBuf>,
	/// The canvas runner (`liminal-canvas.exe`) to carry in a `windows-x86_64:canvas` target's `setup-exe`; without it `LIMINST_CANVAS_RUNNER` or a checkout's build in `canvas/target` is used, else `setup-exe` is skipped
	#[arg(long, value_name = "PATH")]
	pub canvas_runner: Option<PathBuf>,
	/// The canvas runner for Linux (`liminal-canvas`) to carry as the window of a `linux-x86_64:canvas` target's `.run`, beside `--engine`; without it `LIMINST_CANVAS_HOST_RUNNER` or a checkout's build in `canvas/target/release` is used, else the `.run` draws in the terminal
	#[arg(long, value_name = "PATH")]
	pub canvas_host_runner: Option<PathBuf>,
	/// The `SETUP.EXE` Win32 runtime to carry in a `win32-classic` target's outputs; without it one is found or built from `win32/`
	#[arg(long, value_name = "PATH")]
	pub win32_runtime: Option<PathBuf>,
	/// The `SETUP.EXE` Windows 3.1 runtime to carry in a `win16` target's outputs; without it none is carried (see docs/retro-win16.md)
	#[arg(long, value_name = "PATH")]
	pub win16_runtime: Option<PathBuf>,
	/// Print the build report as JSON (artefacts with sizes and SHA-256, warnings, findings) instead of lines
	#[arg(long)]
	pub json: bool,
}

#[derive(Debug, Subcommand)]
pub enum FeedCommand {
	/// Add a built artefact to a feed
	Add(FeedAddArgs),
}

#[derive(Debug, Args)]
pub struct FeedAddArgs {
	/// The feed file to create or update
	#[arg(long, default_value = "feed.json", value_name = "FILE")]
	pub feed: PathBuf,
	/// The target id the artefact is for
	#[arg(short, long, value_name = "ID")]
	pub target: String,
	/// The built file; its size and SHA-256 are recorded
	#[arg(long, value_name = "FILE")]
	pub file: PathBuf,
	/// Where the file will be hosted
	#[arg(long)]
	pub url: String,
	/// The release version (default: from installer.toml or the latest git tag)
	#[arg(long)]
	pub version: Option<String>,
	/// The artefact kind
	#[arg(long, default_value = "payload")]
	pub kind: String,
	/// The channel to point at this version
	#[arg(long, default_value = "stable")]
	pub channel: String,
	/// Sign the feed with this secret key (from `liminst keygen`); writes `<feed>.sig`
	#[arg(long, value_name = "FILE")]
	pub sign_key: Option<PathBuf>,
}

#[derive(Debug, Subcommand)]
pub enum ThemeCommand {
	/// Package a theme for sharing
	Pack(ThemePackArgs),
}

#[derive(Debug, Args)]
pub struct ThemePackArgs {
	/// The theme folder name under installer/themes (default: the project's default theme)
	pub theme: Option<String>,
	/// The archive to write (default: <theme id>.litheme in the project folder)
	#[arg(short, long, value_name = "FILE")]
	pub out: Option<PathBuf>,
	/// Sign the theme with this secret key (from `liminst keygen`); writes `<archive>.sig`
	#[arg(long, value_name = "FILE")]
	pub sign_key: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct StudioArgs {
	/// Serve the project over MCP on 127.0.0.1 until Ctrl+C. Prints the URL and a new token once
	#[arg(long)]
	pub mcp: bool,
	/// The port to listen on (default: any free port)
	#[arg(long, default_value_t = 0, value_name = "PORT", requires = "mcp")]
	pub port: u16,
}

fn load(cli: &Cli) -> CliResult<Project> {
	project::load(&cli.project).map_err(Into::into)
}

/// A target by its `os-arch` id, or by its `os-arch:renderer` form when a project has two targets
/// for one platform (the first of those is what a bare id finds).
fn find_target<'a>(project: &'a Project, id: &str) -> CliResult<&'a li_model::Target> {
	let by_full_id = project.installer.targets.iter().find(|t| t.full_id() == id);
	by_full_id.or_else(|| project.target(id)).ok_or_else(|| {
		let known: Vec<String> = project
			.installer
			.targets
			.iter()
			.map(|t| t.id.clone())
			.collect();
		CliError::new(format!(
			"no target named `{id}` (the project has: {})",
			if known.is_empty() {
				"none".to_owned()
			} else {
				known.join(", ")
			}
		))
	})
}

fn parse_size(s: &str) -> CliResult<(u16, u16)> {
	let bad = || {
		CliError::new(format!(
			"`{s}` is not a size; use COLSxROWS, for example 80x24"
		))
	};
	let (w, h) = s.split_once(['x', 'X']).ok_or_else(bad)?;
	let (w, h): (u16, u16) = (w.parse().map_err(|_| bad())?, h.parse().map_err(|_| bad())?);
	if !(10..=500).contains(&w) || !(4..=200).contains(&h) {
		return Err(CliError::new("the size must be between 10x4 and 500x200"));
	}
	Ok((w, h))
}

fn titleize(slug: &str) -> String {
	slug.split(['-', '_'])
		.filter(|p| !p.is_empty())
		.map(|p| {
			let mut c = p.chars();
			c.next()
				.map(|f| f.to_uppercase().collect::<String>() + c.as_str())
				.unwrap_or_default()
		})
		.collect::<Vec<_>>()
		.join(" ")
}

const CHECKERS: &[&dyn ProjectChecker] = &[&DefaultChecker, &EngineChecker];

/// Runs a parsed command line and returns its exit code.
pub fn execute(cli: &Cli) -> CliResult<u8> {
	match &cli.command {
		Command::Init(a) => {
			let dir_name = std::fs::canonicalize(&cli.project)
				.ok()
				.and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
				.unwrap_or_else(|| "product".to_owned());
			let slug: String = dir_name
				.to_lowercase()
				.chars()
				.map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
				.collect();
			let name = a.name.clone().unwrap_or_else(|| titleize(&slug));
			let id = a.id.clone().unwrap_or_else(|| format!("example.{slug}"));
			let opts = InitOptions {
				id,
				name,
				publisher: a.publisher.clone(),
				force: a.force,
			};
			let run = scaffold::InitRun {
				templates_dir: cli.templates_dir.as_deref(),
				template: &a.template,
				params: &a.params,
				dry_run: a.dry_run,
			};
			let outcome = scaffold::init(&cli.project, &opts, &run)?;
			let target = cli.project.join("installer");
			if a.dry_run {
				println!(
					"Dry run: the {} template would create {} files in {} (nothing written):",
					a.template,
					outcome.len(),
					target.display()
				);
				for (path, size) in &outcome {
					println!("  {}  ({size} bytes)", path.display());
				}
			} else {
				println!("Created {} files in {}:", outcome.len(), target.display());
				for (path, _) in &outcome {
					println!("  {}", path.display());
				}
				println!("Next: liminst check");
			}
			Ok(0)
		}
		Command::Template(TemplateCommand::List) => {
			scaffold::list_templates(cli.templates_dir.as_deref());
			Ok(0)
		}
		Command::Template(TemplateCommand::Show(a)) => {
			scaffold::show_template(cli.templates_dir.as_deref(), &a.id)?;
			Ok(0)
		}
		Command::Check(a) => {
			let project = match project::load(&cli.project) {
				Ok(p) => p,
				Err(crate::LoadError::Invalid(d)) => {
					let report = crate::diag::Report::new(vec![], vec![d]);
					print_report(&report, a.json);
					return Ok(report.exit_code());
				}
				Err(e) => return Err(e.into()),
			};
			for t in &a.targets {
				find_target(&project, t)?;
			}
			let report = check_project(&project, &a.targets, CHECKERS);
			print_report(&report, a.json);
			Ok(report.exit_code())
		}
		Command::Preview(a) if matches!(a.show, ShowArg::Tree) => {
			let project = load(cli)?;
			let target = find_target(&project, &a.target)?;
			let tree = install_tree(&cli.project, &target.full_id(), a.components.as_deref())?;
			if a.json {
				print!("{}", to_json_tabs(&tree));
			} else {
				print!("{}", tree.to_text());
			}
			Ok(0)
		}
		Command::Preview(a) => {
			let project = load(cli)?;
			let target = find_target(&project, &a.target)?;
			let (width, height) = parse_size(&a.size)?;
			let opts = PreviewOptions {
				flow: a.flow.clone(),
				only: match a.only {
					OnlyArg::All => Only::All,
					OnlyArg::Plan => Only::Plan,
					OnlyArg::Screens => Only::Screens,
				},
				look: match a.style {
					StyleArg::Retro => Look::Retro,
					StyleArg::Plain => Look::Plain,
				},
				width,
				height,
				json: a.json,
			};
			print!("{}", preview(&project, target, &EnginePlanner, &opts)?);
			Ok(0)
		}
		Command::Build(a) => {
			let project = load(cli)?;
			let target = find_target(&project, &a.target)?;
			let checked = gate(&project, &a.target);
			if !checked.ok {
				eprint!("{}", checked.render_text());
				eprintln!("Not building: fix the errors above (run `liminst check`).");
				return Ok(1);
			}
			let version = resolve_version(&project, a.version.as_deref())
				.map_err(|e| CliError::new(e.to_string()))?;
			let out_dir = a
				.out
				.clone()
				.unwrap_or_else(|| project.root.join("build").join(&target.id));
			let req = BuildRequest {
				project: &project,
				target,
				version,
				out_dir,
				outputs: a.outputs.clone(),
				engine: a.engine.clone(),
				dos_runtime: a.dos_runtime.clone(),
				web_runner: a.web_runner.clone(),
				build_web_runner: a.build_web_runner,
				winui_shell: a.winui_shell.clone(),
				canvas_runner: a.canvas_runner.clone(),
				canvas_host_runner: a.canvas_host_runner.clone(),
				win32_runtime: a.win32_runtime.clone(),
				win16_runtime: a.win16_runtime.clone(),
				allow_runtime_build: true,
			};
			let mut built = build_target(&NativeBuilder, &req, &NoProgress, &Cancel::new())
				.map_err(|e| CliError::new(e.to_string()))?;
			built.diagnostics = checked.diagnostics;
			if a.json {
				print!("{}", to_json_tabs(&built));
			} else {
				print!("{}", built.render_text());
			}
			Ok(0)
		}
		Command::Identity(a) => {
			let project = load(cli)?;
			let target = find_target(&project, &a.target)?;
			let version = resolve_version(&project, a.version.as_deref())
				.map_err(|e| CliError::new(e.to_string()))?;
			let identity = li_build::identity::for_target(&project, target, &version);
			if a.json {
				print!("{}", to_json_tabs(&identity));
			} else {
				print!("{}", identity.to_text());
			}
			Ok(if identity.errors.is_empty() { 0 } else { 1 })
		}
		Command::Keygen(a) => {
			let keys = keygen::generate(&a.out, a.force)?;
			println!(
				"Secret key: {} (keep it out of the repository)",
				keys.secret.display()
			);
			println!("Public key: {}", keys.public.display());
			println!("Public key (hex): {}", keys.public_hex);
			println!(
				"Next: copy the public key into installer/ and set `signing.feed_key` in installer.toml to its path, then `liminst feed add --sign-key {}`.",
				keys.secret.display()
			);
			Ok(0)
		}
		Command::Feed(FeedCommand::Add(a)) => {
			let project = load(cli)?;
			let target = find_target(&project, &a.target)?;
			let version = resolve_version(&project, a.version.as_deref())
				.map_err(|e| CliError::new(e.to_string()))?;
			let req = feed::AddRequest {
				feed: &a.feed,
				target: &target.full_id(),
				kind: &a.kind,
				file: &a.file,
				url: &a.url,
				version: &version,
				channel: &a.channel,
				sign_key: a.sign_key.as_deref(),
			};
			let (_, signature) = feed::add(&project, &req)?;
			println!(
				"Added {} {} ({}) to {}",
				project.installer.product.id,
				version,
				target.full_id(),
				a.feed.display()
			);
			match signature {
				feed::Signature::Signed(sig) => println!("Signed: {}", sig.display()),
				feed::Signature::Unsigned { removed_stale } => {
					println!("Note: the feed is unsigned; pass --sign-key to sign it.");
					if removed_stale {
						println!("Removed the old signature, which no longer matched.");
					}
				}
			}
			Ok(0)
		}
		Command::Theme(ThemeCommand::Pack(a)) => {
			let project = load(cli)?;
			let name = match &a.theme {
				Some(n) => n.clone(),
				None => project.installer.defaults.theme.clone().ok_or_else(|| {
					CliError::new("name a theme to pack; the project sets no default theme")
				})?,
			};
			let packed =
				theme_pack::pack(&project, &name, a.out.as_deref(), a.sign_key.as_deref())?;
			println!(
				"Packed theme `{name}`: {} files, sha256 {}\n  {}",
				packed.files,
				packed.sha256,
				packed.path.display()
			);
			match &packed.signature {
				Some(sig) => println!("Signed: {}", sig.display()),
				None => println!("Note: the theme is unsigned; pass --sign-key to sign it."),
			}
			Ok(0)
		}
		Command::Lpk(c) => {
			lpk::run(c)?;
			Ok(0)
		}
		Command::Import(ImportCommand::Tauri(a)) => import_tauri(cli, a),
		Command::Studio(a) => {
			if !a.mcp {
				return Err(CliError::new("nothing to serve; pass --mcp"));
			}
			serve_mcp(&cli.project, a.port)
		}
	}
}

fn import_tauri(cli: &Cli, a: &ImportTauriArgs) -> CliResult<u8> {
	let dir = project::installer_dir(&cli.project).ok_or_else(|| {
		CliError::new(format!(
			"no installer project found at {} (run `liminst init` first)",
			cli.project.display()
		))
	})?;
	let config = match &a.config {
		Some(p) => p.clone(),
		None => {
			let p = project::load(&cli.project)?;
			li_engine::tauri::import::config_path(&p).ok_or_else(|| {
				CliError::new("name the tauri.conf.json to import: `liminst import tauri <PATH>`")
			})?
		}
	};
	let report = li_engine::tauri::import::import(&dir, &config)
		.map_err(|e| CliError::new(e.to_string()))?;
	if a.json {
		print!("{}", to_json_tabs(&report));
		return Ok(0);
	}
	println!(
		"{} {}",
		if report.first_import {
			"Imported"
		} else {
			"Re-imported"
		},
		config.display()
	);
	println!("  snapshot: {}", report.snapshot_path.display());
	if !report.filled.is_empty() {
		println!("  filled [product]: {}", report.filled.join(", "));
	}
	if !report.kept.is_empty() {
		println!(
			"  kept (override or build-time): {}",
			report.kept.join(", ")
		);
	}
	println!("  components: {}", report.components.join(", "));
	if !report.first_import {
		if report.changes.is_empty() {
			println!("  nothing changed in the Tauri project");
		}
		for c in &report.changes {
			println!(
				"  {}: {} -> {}",
				c.field,
				c.from.as_deref().unwrap_or("(none)"),
				c.to.as_deref().unwrap_or("(none)")
			);
		}
	}
	for w in &report.warnings {
		eprintln!("warning: {w}");
	}
	println!("Next: liminst check");
	Ok(0)
}

/// The install tree of a target, as the Studio and its agents see it: the engine's plan for a modern
/// target and the real `li-retro` install on the host for a retro one.
fn install_tree(
	project: &std::path::Path,
	target: &str,
	components: Option<&[String]>,
) -> CliResult<li_studio::InstallTree> {
	use li_studio::{EngineBackend, Studio};

	let studio = Studio::new(Box::new(EngineBackend));
	studio
		.open(project)
		.map_err(|e| CliError::new(format!("cannot open the project: {e}")))?;
	studio
		.install_tree(target, components, None)
		.map_err(|e| CliError::new(e.to_string()))
}

/// Opens the project and serves it over MCP until the process is interrupted.
///
/// The first two lines of standard output are `Studio MCP server: <url>` and `Token: <token>`,
/// so a script can read them. The token is printed here once and never again, and it changes on
/// every run. Edits go to the files on disk; the undo history lives in memory for the run.
fn serve_mcp(project: &std::path::Path, port: u16) -> CliResult<u8> {
	use std::io::Write;
	use std::sync::Arc;

	use li_studio::mcp::{McpServer, wait_for_interrupt};
	use li_studio::{EngineBackend, Studio};

	let studio = Arc::new(Studio::new(Box::new(EngineBackend)));
	studio.attach_live_preview();
	studio
		.open(project)
		.map_err(|e| CliError::new(format!("cannot open the project: {e}")))?;
	let server = McpServer::start(studio, port)
		.map_err(|e| CliError::new(format!("the MCP server did not start: {e}")))?;
	let mut out = std::io::stdout().lock();
	let line = |out: &mut std::io::StdoutLock<'_>| {
		writeln!(out, "{}", server.banner())?;
		writeln!(out, "Token: {}", server.token())?;
		out.flush()
	};
	line(&mut out).map_err(|e| CliError::new(e.to_string()))?;
	drop(out);
	eprintln!("Serving until Ctrl+C. Send the token as a bearer token.");
	wait_for_interrupt().map_err(|e| CliError::new(format!("cannot wait for Ctrl+C: {e}")))?;
	Ok(0)
}

fn print_report(report: &crate::diag::Report, json: bool) {
	if json {
		print!("{}", to_json_tabs(report));
	} else {
		print!("{}", report.render_text());
	}
}

/// Parses `std::env::args`, runs the command and maps the result to an exit code.
pub fn run(cli: Cli) -> ExitCode {
	match execute(&cli) {
		Ok(code) => ExitCode::from(code),
		Err(e) => {
			eprintln!("liminst: {e}");
			ExitCode::from(2)
		}
	}
}
