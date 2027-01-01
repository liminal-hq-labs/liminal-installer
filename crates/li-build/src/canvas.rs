// `liminst build` for a Windows `canvas` target: the canvas runner, the payload and what the window reads in one `setup.exe`.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A `windows-x86_64` target whose renderer is `canvas` writes `<slug>-<version>-setup.exe`, the
//! composite of `crate::composite` with the canvas runner as the modern program (D232). The runner is one
//! program with no libraries beside it, so the pack is flat and deflated:
//!
//! | In the pack | Is |
//! |---|---|
//! | `liminal-canvas.exe` (`RUN.EXE`) | the runner |
//! | `payload.lip` | the payload with the project bundled in it, as for every other renderer |
//! | `manifest.json` | what the file holds: product, target, look, window size, sizes and SHA-256 hashes |
//! | `setup.ico` | the product's icon, when it names one |
//! | `NOTICE.txt` | the licences of what the runner is built from, from beside the runner or `canvas/` |
//! | `theme-light.json`, `theme-dark.json` | the theme's `canvas/light.json` and `canvas/dark.json`, when it has them |
//!
//! `setup-exe-raw` is the runner with the same files appended under the `LISETUP1` trailer
//! (`li_runner::appended`, D151), with no first stage and no classic fallback.
//!
//! `setup-exe-x64` is the same for a person to run (D293): the runner is first stamped with the product's
//! icon, version details and manifest, and the file is named as `setup-exe` names it. It is 64-bit
//! throughout, so a 32-bit Windows refuses it itself, and it cannot carry a `fallback`.
//!
//! `liminst build --canvas-runner PATH` and `LIMINST_CANVAS_RUNNER` name the runner; a checkout's release
//! build in `canvas/target` is found too. With none, [`build`] does nothing and the outputs are skipped as
//! any output this build cannot write is. Linux `canvas` targets go to `crate::canvas_linux`.

use std::path::Path;

use li_model::Target;
use li_pack::sha256_hex;
use li_package::{PackageError, PackageInfo};
use li_render_web::look::{look_of, window_of};
use li_retro::chooser::Runtime;
use serde_json::json;

use crate::build::{BuildError, BuildRequest, BuiltArtefact};
use crate::canvas_theme::CANVAS_THEME_FILES;
use crate::composite::{self, Modern};
use crate::identity;
use crate::progress::{Cancel, Phase, Progress};
use crate::runtimes::{self, CANVAS_RUNNER_EXE, RuntimeHints};

/// The one target id whose `canvas` renderer the Windows runner draws.
pub const TARGET_ID: &str = "windows-x86_64";

/// The names the pack gives the theme's colour files, in the order of [`CANVAS_THEME_FILES`].
const PACKED_THEME_FILES: [&str; 2] = ["theme-light.json", "theme-dark.json"];

fn other(m: impl Into<String>) -> BuildError {
	BuildError::Other(m.into())
}

/// Whether `target` is one this module writes setup programs for.
pub fn is_windows_canvas(target: &Target) -> bool {
	target.renderer == "canvas" && target.id == TARGET_ID
}

/// Whether `name` is an output that needs the runner.
pub fn is_setup_output(name: &str) -> bool {
	matches!(name, "setup-exe" | "setup-exe-raw" | "setup-exe-x64")
}

pub(crate) fn warn(code: &str, text: String) -> BuiltArtefact {
	BuiltArtefact {
		kind: "warning".to_owned(),
		path: None,
		note: Some(format!("{code}: {text}")),
	}
}

/// Writes the setup outputs among `outputs`, or returns `None` when there is no runner to carry.
pub fn build(
	req: &BuildRequest,
	outputs: &[String],
	progress: &dyn Progress,
	cancel: &Cancel,
) -> Result<Option<Vec<BuiltArtefact>>, BuildError> {
	cancel.check()?;
	let hints = RuntimeHints {
		named: req.canvas_runner.clone(),
		search_from: RuntimeHints::from_environment(&req.project.root),
		..RuntimeHints::default()
	};
	let runner = match runtimes::find_canvas_runner(&hints) {
		Ok(runner) => runner,
		Err(BuildError::RuntimeMissing(_)) => return Ok(None),
		Err(e) => return Err(e),
	};
	if outputs.iter().any(|o| o == "setup-exe-x64") {
		if req.target.fallback.is_some() {
			return Err(other(
				"`setup-exe-x64` has no first stage to run a `fallback` with: remove the `fallback`, or use `setup-exe`",
			));
		}
		if outputs.iter().any(|o| o == "setup-exe") {
			return Err(other(
				"`setup-exe` and `setup-exe-x64` write the same file: name one of them",
			));
		}
	}
	progress.phase(Phase::Pack, "payload.lip");
	let lip = crate::build::lip_bytes(req)?;
	let mut notes = Vec::new();
	let files = pack_files(req, &runner.path, &runner.bytes, lip, &mut notes)?;
	let files: Vec<(&str, &[u8])> = files.iter().map(|(n, b)| (*n, b.as_slice())).collect();

	let mut built = Vec::new();
	for name in outputs.iter().filter(|o| is_setup_output(o)) {
		cancel.check()?;
		progress.phase(Phase::Package, name);
		if name == "setup-exe" {
			let modern = Modern {
				run: (CANVAS_RUNNER_EXE, &runner.bytes),
				files: files.clone(),
				runtime: Runtime::Canvas,
				deflate: true,
				label: "the canvas runner and the payload",
			};
			built.extend(composite::build_with(req, &modern, progress, cancel)?);
			continue;
		}
		let info = PackageInfo::from_project(
			&req.project.installer,
			&req.project.components,
			req.target,
			&req.version,
			&req.project.dir,
		)?;
		if name == "setup-exe-x64" {
			built.extend(build_x64(req, &info, &runner.bytes, &files)?);
			continue;
		}
		let out = req
			.out_dir
			.join(format!("{}-{}-setup-raw.exe", info.slug(), req.version));
		let setup = composite::append_to_runner(&runner.bytes, &files, true).map_err(other)?;
		std::fs::write(&out, &setup).map_err(|e| PackageError::io(&out, e))?;
		built.push(BuiltArtefact {
			kind: "setup-exe-raw".to_owned(),
			path: Some(out),
			note: Some(
				"one file: the canvas runner with the payload appended; no first stage".to_owned(),
			),
		});
	}
	built.extend(notes);
	Ok(Some(built))
}

/// `setup-exe-x64`: the stamped runner with the files appended.
fn build_x64(
	req: &BuildRequest,
	info: &PackageInfo,
	runner: &[u8],
	files: &[(&str, &[u8])],
) -> Result<Vec<BuiltArtefact>, BuildError> {
	// The identity a first stage would have had: the project's own classic one.
	let classic = li_model::Target::new("windows-x86", "win32-classic");
	let id = identity::for_target(req.project, &classic, &req.version);
	if let Some(error) = id.errors.first() {
		return Err(other(format!("{}: {}", error.code, error.message)));
	}
	let mut stamp = id
		.win32_stamp()
		.ok_or_else(|| other("there is no Windows identity to stamp"))?;
	stamp.manifest = Some(composite::execution_level(info.scope));
	// The window draws itself at the monitor's own scale, whatever look a classic setup would take.
	stamp.look.dpi_aware = true;
	// Carried without its identity it would be a nameless program, so a runner that cannot be stamped
	// is an error.
	let mut stamped = li_stamp::pe::stamp(runner, &stamp)
		.map_err(|e| other(format!("the canvas runner cannot be stamped: {e}")))?
		.bytes;
	// Data follows, so a checksum of the program alone would be wrong.
	li_stamp::pe::clear_checksum(&mut stamped)
		.map_err(|e| other(format!("the canvas runner cannot be stamped: {e}")))?;
	let setup = composite::append_to_runner(&stamped, files, true).map_err(other)?;
	let out = req
		.out_dir
		.join(format!("{}-{}-setup.exe", info.slug(), req.version));
	std::fs::write(&out, &setup).map_err(|e| PackageError::io(&out, e))?;
	let mut built = vec![BuiltArtefact {
		kind: "setup-exe-x64".to_owned(),
		path: Some(out),
		note: Some(format!(
			"one 64-bit file: the canvas runner with the payload appended; no first stage; {} bytes",
			setup.len()
		)),
	}];
	built.extend(id.warnings.iter().map(|n| warn(&n.code, n.message.clone())));
	Ok(built)
}

/// The files the runner reads beside itself, by name.
fn pack_files(
	req: &BuildRequest,
	runner_path: &Path,
	runner: &[u8],
	lip: Vec<u8>,
	notes: &mut Vec<BuiltArtefact>,
) -> Result<Vec<(&'static str, Vec<u8>)>, BuildError> {
	let manifest = manifest(req, runner, &lip)?;
	let mut files = vec![("payload.lip", lip), ("manifest.json", manifest)];

	let product = &req.project.installer.product;
	if let Some(icon) = product
		.icon
		.as_deref()
		.map(str::trim)
		.filter(|i| !i.is_empty())
	{
		match std::fs::read(req.project.dir.join(icon)) {
			Ok(bytes) => files.push(("setup.ico", bytes)),
			Err(e) => notes.push(warn(
				"canvas-icon-missing",
				format!("cannot read the product icon {icon}, so the window shows no icon: {e}"),
			)),
		}
	}

	match find_notice(runner_path) {
		Some(path) => {
			let bytes = std::fs::read(&path).map_err(|e| PackageError::io(&path, e))?;
			files.push(("NOTICE.txt", bytes));
		}
		None => notes.push(warn(
			"canvas-notice-missing",
			format!(
				"there is no NOTICE.txt beside {}, so the setup carries none; the runner's licences ask for one before a release",
				runner_path.display()
			),
		)),
	}

	if let Some(theme) = req
		.project
		.theme_id_for(req.target)
		.and_then(|id| req.project.themes.get(id))
	{
		for (name, packed) in CANVAS_THEME_FILES.iter().zip(PACKED_THEME_FILES) {
			let path = theme.dir.join(name);
			match std::fs::read(&path) {
				Ok(bytes) => files.push((packed, bytes)),
				Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
				Err(e) => return Err(PackageError::io(&path, e).into()),
			}
		}
	}
	Ok(files)
}

/// `NOTICE.txt` beside the runner, or the `canvas/NOTICE.txt` of the checkout the runner was built in.
pub(crate) fn find_notice(runner: &Path) -> Option<std::path::PathBuf> {
	let beside = runner.with_file_name("NOTICE.txt");
	if beside.is_file() {
		return Some(beside);
	}
	runner
		.ancestors()
		.map(|d| d.join("canvas/NOTICE.txt"))
		.find(|p| p.is_file())
}

/// What the file holds, in the shape of the web bundle's `manifest.json`.
fn manifest(req: &BuildRequest, runner: &[u8], lip: &[u8]) -> Result<Vec<u8>, BuildError> {
	let p = &req.project.installer.product;
	let (width, height) = window_of(req.project, req.target);
	let manifest = json!({
		"format": 1,
		"product": {
			"id": p.id,
			"name": p.name,
			"publisher": p.publisher,
			"version": req.version,
		},
		"target": req.target.full_id(),
		"renderer": req.target.renderer,
		"theme": req.project.theme_id_for(req.target),
		"look": look_of(req.project, req.target),
		"window": { "width": width, "height": height },
		"runner": { "file": CANVAS_RUNNER_EXE, "sha256": sha256_hex(runner) },
		"payload": { "file": "payload.lip", "size": lip.len(), "sha256": sha256_hex(lip) },
		"run": [CANVAS_RUNNER_EXE, "install"],
	});
	let mut text = serde_json::to_string_pretty(&manifest).map_err(|e| other(e.to_string()))?;
	text.push('\n');
	Ok(text.into_bytes())
}
