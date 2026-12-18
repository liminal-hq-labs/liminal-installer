// A finished build as data: the artefacts with their sizes and hashes, the warnings and the findings.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use li_pack::sha256_hex;
use li_package::PackageError;
use serde::Serialize;

use crate::build::{BuildError, BuildRequest, Builder, BuiltArtefact};
use crate::diag::Diagnostic;
use crate::progress::{Cancel, Phase, Progress};

/// One thing a build wrote, or an output it did not write.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Artefact {
	/// The output name, such as `run`, `deb` or `floppy-1440`.
	pub kind: String,
	/// Where it is now; absent for an output that was skipped.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[cfg_attr(feature = "ts", ts(optional))]
	pub path: Option<String>,
	/// A file's size, or the total of a folder's files.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[cfg_attr(feature = "ts", ts(optional))]
	pub bytes: Option<u64>,
	/// A file's SHA-256; a folder has none.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[cfg_attr(feature = "ts", ts(optional))]
	pub sha256: Option<String>,
	/// What was skipped or is left to do.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[cfg_attr(feature = "ts", ts(optional))]
	pub note: Option<String>,
}

/// What `liminst build --json` prints and the Studio shows after a build.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct BuildReport {
	/// The target's `os-arch:renderer` id.
	pub target: String,
	pub version: String,
	pub out_dir: String,
	pub artefacts: Vec<Artefact>,
	/// What the compiler or a build step warned about.
	pub warnings: Vec<String>,
	/// The findings of the checks the build ran, when the caller ran them.
	pub diagnostics: Vec<Diagnostic>,
	/// What the build produced in the order it was produced, as `liminst build` prints it.
	#[serde(skip)]
	#[cfg_attr(feature = "ts", ts(skip))]
	pub lines: Vec<BuiltArtefact>,
}

impl BuildReport {
	/// The lines `liminst build` prints: `kind: path (note)`, `kind: path` or `kind: note`.
	pub fn render_text(&self) -> String {
		let mut out = String::new();
		for b in &self.lines {
			let line = match (&b.path, &b.note) {
				(Some(p), None) => format!("{}: {}", b.kind, p.display()),
				(Some(p), Some(n)) => format!("{}: {} ({n})", b.kind, p.display()),
				(None, n) => format!("{}: {}", b.kind, n.as_deref().unwrap_or("skipped")),
			};
			out.push_str(&line);
			out.push('\n');
		}
		out
	}
}

static PARTIAL: AtomicU64 = AtomicU64::new(0);

/// Builds one target into `req.out_dir` through `builder`.
///
/// The outputs are written to `<out>/.partial-<n>/` and moved into `<out>` only when the build
/// has finished, so a failed or cancelled build leaves the last good outputs as they were. The
/// artefact paths and the notes that name them are those of the final place.
pub fn build_target(
	builder: &dyn Builder,
	req: &BuildRequest,
	progress: &dyn Progress,
	cancel: &Cancel,
) -> Result<BuildReport, BuildError> {
	cancel.check()?;
	let out = req.out_dir.clone();
	let partial = out.join(format!(
		".partial-{}-{}",
		std::process::id(),
		PARTIAL.fetch_add(1, Ordering::Relaxed)
	));
	std::fs::create_dir_all(&partial).map_err(|e| PackageError::io(&partial, e))?;
	let staged = BuildRequest {
		out_dir: partial.clone(),
		..req.clone()
	};
	let built = match builder
		.build(&staged, progress, cancel)
		.and_then(|b| cancel.check().map(|()| b))
	{
		Ok(b) => b,
		Err(e) => {
			let _ = std::fs::remove_dir_all(&partial);
			return Err(e);
		}
	};
	progress.phase(Phase::Write, "outputs");
	let moved = promote(&partial, &out);
	let _ = std::fs::remove_dir_all(&partial);
	moved?;

	let from = partial.to_string_lossy().into_owned();
	let to = out.to_string_lossy().into_owned();
	let lines: Vec<BuiltArtefact> = built
		.into_iter()
		.map(|b| BuiltArtefact {
			kind: b.kind,
			path: b.path.map(|p| match p.strip_prefix(&partial) {
				Ok(rel) => out.join(rel),
				Err(_) => p,
			}),
			note: b.note.map(|n| n.replace(&from, &to)),
		})
		.collect();
	let mut artefacts = Vec::new();
	let mut warnings = Vec::new();
	for b in &lines {
		if b.kind == "warning" {
			warnings.extend(b.note.clone());
			continue;
		}
		let (bytes, sha256) = match &b.path {
			Some(p) => measure(p),
			None => (None, None),
		};
		artefacts.push(Artefact {
			kind: b.kind.clone(),
			path: b.path.as_ref().map(|p| p.to_string_lossy().into_owned()),
			bytes,
			sha256,
			note: b.note.clone(),
		});
	}
	Ok(BuildReport {
		target: req.target.full_id(),
		version: req.version.clone(),
		out_dir: to,
		artefacts,
		warnings,
		diagnostics: Vec::new(),
		lines,
	})
}

/// Moves each top-level entry of `partial` into `out`, replacing one of the same name.
fn promote(partial: &Path, out: &Path) -> Result<(), BuildError> {
	let entries = std::fs::read_dir(partial).map_err(|e| PackageError::io(partial, e))?;
	for entry in entries {
		let entry = entry.map_err(|e| PackageError::io(partial, e))?;
		let dest: PathBuf = out.join(entry.file_name());
		match std::fs::symlink_metadata(&dest) {
			Ok(m) if m.is_dir() => {
				std::fs::remove_dir_all(&dest).map_err(|e| PackageError::io(&dest, e))?;
			}
			Ok(_) => std::fs::remove_file(&dest).map_err(|e| PackageError::io(&dest, e))?,
			Err(_) => {}
		}
		std::fs::rename(entry.path(), &dest).map_err(|e| PackageError::io(&dest, e))?;
	}
	Ok(())
}

/// A file's size and SHA-256, or a folder's total size.
fn measure(path: &Path) -> (Option<u64>, Option<String>) {
	if path.is_file() {
		return match std::fs::read(path) {
			Ok(bytes) => (Some(bytes.len() as u64), Some(sha256_hex(&bytes))),
			Err(_) => (None, None),
		};
	}
	if path.is_dir() {
		return (Some(dir_size(path)), None);
	}
	(None, None)
}

fn dir_size(dir: &Path) -> u64 {
	let Ok(entries) = std::fs::read_dir(dir) else {
		return 0;
	};
	entries
		.flatten()
		.map(|e| match e.metadata() {
			Ok(m) if m.is_dir() => dir_size(&e.path()),
			Ok(m) if m.is_file() => m.len(),
			_ => 0,
		})
		.sum()
}
