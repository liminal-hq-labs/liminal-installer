// `liminst build`: writes a target's outputs through a `Builder`.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::path::{Path, PathBuf};
use std::process::Command;

use li_model::project::VersionSource;
use li_model::{Scope, Target};
use li_package::{
	Content, Entry, PackageError, PackageInfo, arch, deb, freebsd, macos, msix, rpm, run, wix,
};

use crate::catalogue::is_native_output;
use crate::progress::{Cancel, Phase, Progress};
use crate::project::Project;

#[derive(Debug, thiserror::Error)]
pub enum BuildError {
	#[error("{0}")]
	Package(#[from] PackageError),
	#[error("{0}")]
	Other(String),
	/// The build was stopped by its [`Cancel`] token. Nothing it wrote is left in the output
	/// folder.
	#[error("the build was cancelled")]
	Cancelled,
	/// No runtime `SETUP.EXE` was found, and the message names the ways to supply one.
	#[error("{0}")]
	RuntimeMissing(String),
}

/// Everything a builder needs to write one target.
#[derive(Clone)]
pub struct BuildRequest<'a> {
	pub project: &'a Project,
	pub target: &'a Target,
	pub version: String,
	pub out_dir: PathBuf,
	/// Output names to build; empty means the target's `outputs`, else the platform defaults.
	pub outputs: Vec<String>,
	/// The `liminal-engine` runner to carry in the `.run`. With it the `.run` is themed: it
	/// extracts the runner and the `.lip`, and the runner walks the install flow. Without it the
	/// `.run` only extracts the files and a receipt.
	pub engine: Option<PathBuf>,
	/// The `SETUP.EXE` to carry in a DOS target's outputs; without it one is found or built (see
	/// `crate::dos`).
	pub dos_runtime: Option<PathBuf>,
	/// The web runner to carry in a `web` target's bundle; without it the bundle holds a placeholder.
	pub web_runner: Option<PathBuf>,
	/// Build the web runner with Tauri first, when none is named (slow; see `crate::web`).
	pub build_web_runner: bool,
	/// The WinUI 3 shell's folder to carry in a `winui3` target's `setup-exe` (`winui/tools/publish.ps1` writes it);
	/// without it one is looked for as `crate::runtimes::find_winui_shell` says, and `setup-exe` is skipped when
	/// there is none.
	pub winui_shell: Option<PathBuf>,
	/// The canvas runner to carry in a Windows `canvas` target's `setup-exe`; without it one is looked for as
	/// `crate::runtimes::find_canvas_runner` says, and `setup-exe` is skipped when there is none.
	pub canvas_runner: Option<PathBuf>,
	/// The canvas runner built for Linux to carry as the window of a `linux-x86_64:canvas` target's `.run`; without it
	/// one is looked for as `crate::runtimes::find_canvas_host_runner` says. It needs `engine`, which is the window's
	/// fallback; see `crate::canvas_linux`.
	pub canvas_host_runner: Option<PathBuf>,
	/// The `SETUP.EXE` to carry in a `win32-classic` target's outputs (see `crate::dos`).
	pub win32_runtime: Option<PathBuf>,
	/// The `SETUP.EXE` to carry in a `win16` target's outputs (see `crate::dos`).
	pub win16_runtime: Option<PathBuf>,
	/// Whether a missing runtime may be built from a checkout's `build.sh`. The CLI sets it; the
	/// Studio does not, and a missing runtime is an error that names the ways to supply one.
	pub allow_runtime_build: bool,
}

/// One file (or tree) a build wrote, or an output it could not write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuiltArtefact {
	/// The output name, such as `run` or `deb`.
	pub kind: String,
	pub path: Option<PathBuf>,
	/// What was skipped or left to do, if anything.
	pub note: Option<String>,
}

/// Writes a target's outputs. [`NativeBuilder`] is the implementation: it packs the payload with
/// the engine and uses `li-package` for the formats.
///
/// A build reports its stages to `progress`, stops with [`BuildError::Cancelled`] when `cancel`
/// is set (checked between stages and between files), and ends the process group of any child
/// tool it started. [`crate::build_target`] adds the partial folder and the report.
pub trait Builder {
	fn build(
		&self,
		req: &BuildRequest,
		progress: &dyn Progress,
		cancel: &Cancel,
	) -> Result<Vec<BuiltArtefact>, BuildError>;
}

/// Writes the `.lip` payload, the self-extracting `.run` and the native package outputs. Outputs
/// that need another toolchain (floppy images, `setup.exe`, signing) are reported as skipped.
pub struct NativeBuilder;

/// The outputs built for a target that lists none.
pub fn default_outputs(target_id: &str) -> Vec<String> {
	let os = target_id.split('-').next().unwrap_or_default();
	match os {
		"linux" => vec!["run", "deb"],
		"windows" => vec!["msi", "msix"],
		"macos" => vec!["pkg"],
		"freebsd" => vec!["run", "pkg"],
		_ => vec![],
	}
	.into_iter()
	.map(str::to_owned)
	.collect()
}

/// Reads the product version: an explicit value, a literal, or the latest git tag.
pub fn resolve_version(project: &Project, explicit: Option<&str>) -> Result<String, BuildError> {
	if let Some(v) = explicit {
		return Ok(v.trim_start_matches('v').to_owned());
	}
	match &project.installer.product.version {
		VersionSource::Literal(v) => Ok(v.clone()),
		VersionSource::From { from } if from == "git-tag" => {
			let out = Command::new("git")
				.args(["describe", "--tags", "--abbrev=0"])
				.current_dir(&project.root)
				.output();
			match out {
				Ok(o) if o.status.success() => Ok(String::from_utf8_lossy(&o.stdout)
					.trim()
					.trim_start_matches('v')
					.to_owned()),
				_ => Err(BuildError::Other(
					"the version comes from a git tag, but none was found; pass --version".into(),
				)),
			}
		}
		VersionSource::From { from } => Err(BuildError::Other(format!(
			"cannot read the version from `{from}`; pass --version"
		))),
	}
}

impl Builder for NativeBuilder {
	fn build(
		&self,
		req: &BuildRequest,
		progress: &dyn Progress,
		cancel: &Cancel,
	) -> Result<Vec<BuiltArtefact>, BuildError> {
		cancel.check()?;
		if let Some(flavour) = crate::dos::flavour_for(req.target) {
			let outputs = if !req.outputs.is_empty() {
				req.outputs.clone()
			} else {
				req.target.outputs.clone()
			};
			std::fs::create_dir_all(&req.out_dir).map_err(|e| PackageError::io(&req.out_dir, e))?;
			return crate::dos::build_for(req, &outputs, &req.out_dir, flavour, progress, cancel);
		}
		if req.target.renderer == "web" {
			let outputs = if !req.outputs.is_empty() {
				req.outputs.clone()
			} else {
				// The runner bundle is what a `web` target is; the others are the packaging around it.
				let mut all = vec!["web".to_owned()];
				all.extend(req.target.outputs.iter().filter(|o| *o != "web").cloned());
				all
			};
			let setups = |o: &String| matches!(o.as_str(), "setup-exe" | "setup-exe-raw");
			if outputs.iter().any(|o| o == "web" || setups(o)) {
				std::fs::create_dir_all(&req.out_dir)
					.map_err(|e| PackageError::io(&req.out_dir, e))?;
				let mut built = crate::web::build(req, &outputs, progress, cancel)?;
				let rest: Vec<String> = outputs
					.into_iter()
					.filter(|o| o != "web" && !setups(o))
					.collect();
				if !rest.is_empty() {
					let again = BuildRequest {
						outputs: rest,
						..req.clone()
					};
					built.extend(NativeBuilder.build(&again, progress, cancel)?);
				}
				return Ok(built);
			}
		}
		if req.target.renderer == "winui3" {
			let outputs = if !req.outputs.is_empty() {
				req.outputs.clone()
			} else if !req.target.outputs.is_empty() {
				req.target.outputs.clone()
			} else {
				vec!["setup-exe".to_owned()]
			};
			if outputs.iter().any(|o| o == "setup-exe") {
				std::fs::create_dir_all(&req.out_dir)
					.map_err(|e| PackageError::io(&req.out_dir, e))?;
				let mut built = crate::winui::build(req, &outputs, progress, cancel)?;
				let rest: Vec<String> = outputs.into_iter().filter(|o| o != "setup-exe").collect();
				if !rest.is_empty() {
					let again = BuildRequest {
						outputs: rest,
						..req.clone()
					};
					built.extend(NativeBuilder.build(&again, progress, cancel)?);
				}
				return Ok(built);
			}
		}
		if crate::canvas::is_windows_canvas(req.target) {
			let outputs = if !req.outputs.is_empty() {
				req.outputs.clone()
			} else {
				req.target.outputs.clone()
			};
			if outputs.iter().any(|o| crate::canvas::is_setup_output(o)) {
				std::fs::create_dir_all(&req.out_dir)
					.map_err(|e| PackageError::io(&req.out_dir, e))?;
				// With no runner the setup outputs fall through and are skipped like any other output
				// this build cannot write.
				if let Some(mut built) = crate::canvas::build(req, &outputs, progress, cancel)? {
					let rest: Vec<String> = outputs
						.into_iter()
						.filter(|o| !crate::canvas::is_setup_output(o))
						.collect();
					if !rest.is_empty() {
						let again = BuildRequest {
							outputs: rest,
							..req.clone()
						};
						built.extend(NativeBuilder.build(&again, progress, cancel)?);
					}
					return Ok(built);
				}
			}
		}
		let info = PackageInfo::from_project(
			&req.project.installer,
			&req.project.components,
			req.target,
			&req.version,
			&req.project.dir,
		)?;
		let outputs = if !req.outputs.is_empty() {
			req.outputs.clone()
		} else if !req.target.outputs.is_empty() {
			req.target.outputs.clone()
		} else {
			default_outputs(&req.target.id)
		};
		let dir = &req.out_dir;
		std::fs::create_dir_all(dir).map_err(|e| PackageError::io(dir, e))?;
		let mut built = Vec::new();
		for name in &outputs {
			cancel.check()?;
			progress.phase(Phase::Package, name);
			built.extend(build_one(name, &info, req, dir)?);
		}
		Ok(built)
	}
}

fn write(path: &Path, text: &str) -> Result<(), BuildError> {
	std::fs::write(path, text).map_err(|e| PackageError::io(path, e).into())
}

fn done(kind: &str, path: PathBuf, note: Option<&str>) -> BuiltArtefact {
	BuiltArtefact {
		kind: kind.to_owned(),
		path: Some(path),
		note: note.map(str::to_owned),
	}
}

/// The pinned feed key from `signing.feed_key`: a path relative to `installer/`, else to the
/// project folder.
fn pinned_key(project: &Project) -> Result<Option<li_pack::VerifyingKey>, BuildError> {
	let Some(rel) = &project.installer.signing.feed_key else {
		return Ok(None);
	};
	let path = [project.dir.join(rel), project.root.join(rel)]
		.into_iter()
		.find(|p| p.is_file())
		.ok_or_else(|| {
			BuildError::Other(format!(
				"signing.feed_key `{rel}` does not exist (looked beside installer.toml and in the project folder); run `liminst keygen`"
			))
		})?;
	li_pack::read_public_key(&path)
		.map(Some)
		.map_err(|e| BuildError::Other(format!("{}: {e}", path.display())))
}

/// The target the `.lip` says it is for: the `os-arch` id, or `os-arch:renderer` when the project
/// has more than one target of that id, so the runner knows which one to run.
fn bundle_target(req: &BuildRequest) -> String {
	let same = req
		.project
		.installer
		.targets
		.iter()
		.filter(|t| t.id == req.target.id)
		.count();
	if same > 1 {
		req.target.full_id()
	} else {
		req.target.id.clone()
	}
}

/// The `.lip` for the target: the payload files and the bundled project.
pub(crate) fn lip_bytes(req: &BuildRequest) -> Result<Vec<u8>, BuildError> {
	let plain = li_engine::pack_payload(req.project, &req.target.id)
		.map_err(|e| BuildError::Other(e.to_string()))?;
	let bundled = li_engine::bundle::bundle_project(
		req.project,
		&plain,
		&bundle_target(req),
		&req.version,
		pinned_key(req.project)?.as_ref(),
	)
	.map_err(|e| BuildError::Other(e.to_string()))?;
	// A Windows product whose main program has no icon gets the product's in its Installed apps row (D282).
	match crate::apps_icon::icon_for(req, &plain) {
		Some(icon) => li_engine::bundle::add_icon(&bundled, &icon)
			.map_err(|e| BuildError::Other(e.to_string())),
		None => Ok(bundled),
	}
}

fn write_lip(info: &PackageInfo, req: &BuildRequest, dir: &Path) -> Result<PathBuf, BuildError> {
	let out = dir.join(format!(
		"{}-{}-{}.lip",
		info.slug(),
		info.version,
		req.target.id
	));
	std::fs::write(&out, lip_bytes(req)?).map_err(|e| PackageError::io(&out, e))?;
	Ok(out)
}

fn build_one(
	name: &str,
	info: &PackageInfo,
	req: &BuildRequest,
	dir: &Path,
) -> Result<Vec<BuiltArtefact>, BuildError> {
	if !is_native_output(name) {
		return Ok(vec![not_available(name)]);
	}
	if matches!(name, "lip" | "payload") {
		let out = write_lip(info, req, dir)?;
		return Ok(vec![done(
			"lip",
			out,
			Some("the payload and project; publish it with `liminst feed add`"),
		)]);
	}
	if matches!(name, "run" | "self-extracting")
		&& let Some(engine) = &req.engine
	{
		return themed_run(info, req, engine, dir);
	}
	if matches!(name, "run" | "self-extracting")
		&& let Some(named) = &req.canvas_host_runner
		&& crate::canvas_linux::is_linux_canvas(req.target)
	{
		let mut built = vec![build_native(name, info, req, dir)?];
		built.push(crate::canvas_linux::needs_engine(named));
		return Ok(built);
	}
	build_native(name, info, req, dir).map(|b| vec![b])
}

/// The themed `.run`: the runner and the `.lip`, and for a Linux `canvas` target the window too
/// (`crate::canvas_linux`). The runner makes the install, so the receipt records what it did.
fn themed_run(
	info: &PackageInfo,
	req: &BuildRequest,
	engine: &Path,
	dir: &Path,
) -> Result<Vec<BuiltArtefact>, BuildError> {
	let lip = write_lip(info, req, dir)?;
	let bytes = std::fs::read(&lip).map_err(|e| PackageError::io(&lip, e))?;
	let mut themed = info.clone();
	themed.engine = Some("engine/liminal-engine".into());
	let mut entries = vec![
		Entry {
			dest: "engine/liminal-engine".into(),
			content: Content::File(engine.to_owned()),
			executable: true,
		},
		Entry::bytes("payload.lip", &bytes, false),
	];
	let mut note = "themed; runs the install flow".to_owned();
	let mut warnings = Vec::new();
	if crate::canvas_linux::is_linux_canvas(req.target)
		&& let Some(window) = crate::canvas_linux::window(req, &mut warnings)?
	{
		themed.engine = Some(window.engine.to_owned());
		entries.extend(window.entries);
		note = window.note;
	}
	let out = dir.join(format!(
		"{}-{}-{}.run",
		info.slug(),
		info.version,
		req.target.id
	));
	run::build_engine(&themed, &entries, &out)?;
	let mut built = vec![
		done("run", out, Some(&note)),
		done("lip", lip, Some("publish it with `liminst feed add`")),
	];
	built.extend(warnings);
	Ok(built)
}

fn build_native(
	name: &str,
	info: &PackageInfo,
	req: &BuildRequest,
	dir: &Path,
) -> Result<BuiltArtefact, BuildError> {
	let slug = info.slug();
	let v = &info.version;
	let os = req.target.id.split('-').next().unwrap_or_default();
	let mut native = info.clone();
	match name {
		"run" | "self-extracting" => {
			native.scope = if info.scope == Scope::Ask {
				Scope::User
			} else {
				info.scope
			};
			native.receipt_target = format!("{}:{}", req.target.id, req.target.renderer);
			let out = dir.join(format!("{slug}-{v}-{}.run", req.target.id));
			run::build(&native, &out)?;
			Ok(done("run", out, None))
		}
		"deb" => {
			native.scope = Scope::Machine;
			let tree = dir.join(format!("{slug}_{v}_{}-tree", info.arch.deb()));
			let out = dir.join(format!("{slug}_{v}_{}.deb", info.arch.deb()));
			if tree.exists() {
				std::fs::remove_dir_all(&tree).map_err(|e| PackageError::io(&tree, e))?;
			}
			match deb::build(&native, &tree, &out) {
				Ok(()) => Ok(done("deb", out, None)),
				Err(PackageError::ToolMissing(t)) => Ok(done(
					"deb",
					tree,
					Some(&format!(
						"`{t}` is not installed; wrote the package tree only. Run `dpkg-deb --root-owner-group --build <tree> <out>.deb`"
					)),
				)),
				Err(e) => Err(e.into()),
			}
		}
		"rpm" => {
			native.scope = Scope::Machine;
			let spec = dir.join(format!("{slug}.spec"));
			let tarball = dir.join(format!("{}.tar.gz", info.source_dir()));
			write(&spec, &rpm::spec(&native))?;
			std::fs::write(&tarball, rpm::source_tarball(&native)?)
				.map_err(|e| PackageError::io(&tarball, e))?;
			Ok(done(
				"rpm",
				spec,
				Some(&format!(
					"wrote the spec and {}; run `rpmbuild -bb` with the tarball in SOURCES",
					tarball.display()
				)),
			))
		}
		"arch" | "pkgbuild" => {
			native.scope = Scope::Machine;
			let (bytes, sum) = arch::source_tarball(&native)?;
			let tarball = dir.join(format!("{}.tar.gz", native.source_dir()));
			std::fs::write(&tarball, bytes).map_err(|e| PackageError::io(&tarball, e))?;
			let pkgbuild = dir.join("PKGBUILD");
			write(&pkgbuild, &arch::pkgbuild(&native, &sum))?;
			Ok(done(
				"arch",
				pkgbuild,
				Some("wrote PKGBUILD and the source tarball; run `makepkg` in this folder"),
			))
		}
		"msi" | "wix" | "wxs" => {
			let out = dir.join(format!("{slug}.wxs"));
			write(&out, &wix::wxs(info)?)?;
			Ok(done(
				"msi",
				out,
				Some("wrote WiX source; compile with `wix build -d SourceDir=<files> <file>.wxs`"),
			))
		}
		"msix" => {
			let out = dir.join("AppxManifest.xml");
			write(&out, &msix::manifest(info))?;
			Ok(done(
				"msix",
				out,
				Some("wrote the manifest; package and sign with `makeappx` and `signtool`"),
			))
		}
		"pkg" if os == "freebsd" => {
			let out = dir.join("+MANIFEST");
			write(&out, &freebsd::manifest(info, 14)?)?;
			Ok(done(
				"pkg",
				out,
				Some("wrote +MANIFEST; run `pkg create -M +MANIFEST`"),
			))
		}
		"pkg" | "app" => {
			let xml = dir.join("distribution.xml");
			write(&xml, &macos::distribution_xml(info))?;
			let plist = dir.join("Info.plist");
			write(&plist, &macos::info_plist(info))?;
			Ok(done(
				"pkg",
				xml,
				Some(
					"wrote distribution.xml and Info.plist; build with `pkgbuild` and `productbuild`",
				),
			))
		}
		other => Ok(not_available(other)),
	}
}

/// What a build says for an output name it does not make (see [`is_native_output`]).
fn not_available(name: &str) -> BuiltArtefact {
	BuiltArtefact {
		kind: name.to_owned(),
		path: None,
		note: Some(format!("`{name}` is not available yet; skipped")),
	}
}
