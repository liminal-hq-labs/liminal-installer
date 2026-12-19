// Getting the product's files into the project: copying them under `installer/dist/` and pointing rules at them.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A source has to be a regular file below `installer/` (D162), so a person's files are copied in
//! and the rule is pointed at the copy. The rule edit is the undo entry; the copied bytes are not
//! kept in the history and are listed in [`Studio::list_staged`], where they can be removed. A copy
//! runs as a job on the shared [`JobTable`] with progress and cancel: every file is written to a
//! temporary name first and the names are moved into place together, so a cancelled copy leaves
//! `dist/` as it was. Where each file came from is remembered per machine, keyed by project root,
//! so [`Studio::refresh_staged`] can copy again after the product is rebuilt.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

use li_build::{BuildError, JobTable, Phase, Progress};
use li_model::Component;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::checks::MISSING_SOURCE;
use crate::components_edit::update_component_text;
use crate::error::StudioError;
use crate::history::Source;
use crate::project::{Doc, DocKey, Project};
use crate::sources::{SourceKind, Sources, check_from};
use crate::studio::Studio;

/// Where staged files go, below `installer/`.
pub const DIST: &str = "dist";

/// What a person picks for a rule that matches nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
#[serde(rename_all = "lowercase")]
pub enum PickKind {
	/// One file.
	File,
	/// Several files, such as everything a `*.DRV` names.
	Files,
	/// A folder, for a rule that names a whole tree.
	Folder,
}

/// One rule and target that matches nothing yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct UnstagedRow {
	pub component: String,
	pub component_name: String,
	/// The rule's index in the component's `files`.
	pub rule: usize,
	/// The rule's `from` as written.
	pub from: String,
	/// What the rule needs for this target, with `{target}` filled.
	pub source: String,
	pub target: String,
	pub pick: PickKind,
	/// Whether the target is a retro one, whose file names have to be 8.3.
	pub retro: bool,
	/// The other targets that get this rule from the same component, when a file picked under another
	/// name would rename the rule for them too (an exact source with no `{target}` in its name). Empty
	/// when the pick touches only this target. `split_component_for_target` gives this target its own copy.
	pub shared_with: Vec<String>,
}

/// How a picked file's name is kept when it differs from an exact source's.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum StageMode {
	/// Keep the product's name and point the rule, the shortcuts and the file types at it.
	#[default]
	KeepName,
	/// Copy under the rule's own name, whatever the picked file is called.
	RuleName,
}

/// A request to stage files for one rule and target.
#[derive(Debug, Clone, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct StageRequest {
	pub component: String,
	pub rule: usize,
	pub target: String,
	/// Absolute paths of the picked files, or of one folder for a tree.
	pub paths: Vec<String>,
	#[serde(default)]
	pub mode: StageMode,
	/// Overwrite a file that is already there and differs.
	#[serde(default)]
	pub replace: bool,
}

/// One file the copy wrote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct StagedWrite {
	/// Below `installer/`.
	pub path: String,
	#[ts(type = "number")]
	pub bytes: u64,
	pub sha256: String,
}

/// A rule edit that went with staging.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct RuleChange {
	pub from_before: String,
	pub from_after: String,
	/// The shortcuts and file types that followed, such as `shortcut Quill`.
	pub followed: Vec<String>,
}

/// What a staging job answers when it is done.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct StageResult {
	pub written: Vec<StagedWrite>,
	/// Files that were already there with the same bytes.
	pub unchanged: Vec<String>,
	pub warnings: Vec<String>,
}

/// What `stage_files` answers at once: the job, and the rule edit it made before the copy began.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct StageStarted {
	pub job: String,
	pub rule_change: Option<RuleChange>,
	pub warnings: Vec<String>,
}

/// One rule that uses a staged file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct StagedUse {
	pub component: String,
	pub rule: String,
	pub target: String,
}

/// A file below `installer/dist/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct StagedFile {
	/// Below `installer/`.
	pub path: String,
	/// The file's absolute path, for the asset protocol and the file manager.
	pub absolute: String,
	#[ts(type = "number")]
	pub bytes: u64,
	pub users: Vec<StagedUse>,
	/// No rule uses it.
	pub unused: bool,
	/// Where it was copied from on this machine, when that is known.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub origin: Option<String>,
	/// The origin is still there.
	pub origin_found: bool,
	/// The origin's bytes differ from the staged copy, so a refresh would change it.
	pub origin_changed: bool,
}

/// The staged files, and a note about git when it applies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct StagedList {
	pub files: Vec<StagedFile>,
	#[ts(type = "number")]
	pub bytes: u64,
	/// Said once: `installer/dist/` is in a git checkout and not ignored.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub git_note: Option<GitNote>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct GitNote {
	/// The line to add to `.gitignore`.
	pub line: String,
	pub message: String,
}

/// What `unstage_files` removed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct UnstageResult {
	pub removed: Vec<String>,
	/// Left alone because a rule uses them and `force` was not given.
	pub kept: Vec<String>,
}

/// Where staged files came from, per project root.
#[derive(Default)]
struct Origins {
	file: Option<PathBuf>,
	by_root: BTreeMap<String, BTreeMap<String, String>>,
}

impl Origins {
	fn load(file: &Path) -> BTreeMap<String, BTreeMap<String, String>> {
		fs::read_to_string(file)
			.ok()
			.and_then(|t| serde_json::from_str(&t).ok())
			.unwrap_or_default()
	}

	fn save(&self) {
		let Some(file) = &self.file else { return };
		if let Some(dir) = file.parent() {
			let _ = fs::create_dir_all(dir);
		}
		if let Ok(text) = serde_json::to_string_pretty(&self.by_root) {
			let _ = fs::write(file, text + "\n");
		}
	}
}

/// The staging state of a Studio: the job table and the remembered origins.
#[derive(Default)]
pub struct StagingState {
	pub jobs: JobTable,
	origins: Mutex<Origins>,
}

impl StagingState {
	/// Ends the running jobs, for a project that closed.
	pub fn reset(&self) {
		self.jobs.clear();
	}

	fn remember(&self, root: &Path, copies: &[(String, String)]) {
		let mut o = self.origins.lock().expect("origins");
		let key = root.display().to_string();
		let entry = o.by_root.entry(key).or_default();
		for (dest, origin) in copies {
			entry.insert(dest.clone(), origin.clone());
		}
		o.save();
	}

	fn forget(&self, root: &Path, paths: &[String]) {
		let mut o = self.origins.lock().expect("origins");
		if let Some(entry) = o.by_root.get_mut(&root.display().to_string()) {
			for p in paths {
				entry.remove(p);
			}
		}
		o.save();
	}

	fn origins_of(&self, root: &Path) -> BTreeMap<String, String> {
		self.origins
			.lock()
			.expect("origins")
			.by_root
			.get(&root.display().to_string())
			.cloned()
			.unwrap_or_default()
	}
}

/// Whether `name` is an 8.3 name: a base of at most eight characters, an extension of at most
/// three, upper-case letters, digits and a few punctuation marks.
pub fn is_8_3(name: &str) -> bool {
	let (base, ext) = name.rsplit_once('.').unwrap_or((name, ""));
	let ok = |s: &str, max: usize| {
		s.len() <= max
			&& s.chars().all(|c| {
				c.is_ascii_uppercase() || c.is_ascii_digit() || "!#$%&'()-@^_`{}~".contains(c)
			})
	};
	!base.is_empty() && ok(base, 8) && ok(ext, 3)
}

fn retro(renderer: &str) -> bool {
	matches!(renderer, "tui-retro" | "win16")
}

/// Whether the name `file` is one a rule's last segment `pattern` matches, by the engine's own
/// expansion.
fn glob_hits(pattern: &str, file: &str) -> bool {
	let mut one = li_engine::MemPayload::new();
	one.insert(&format!("d/{file}"), b"", false);
	!li_engine::expand_sources(&one, &format!("d/{pattern}")).is_empty()
}

fn sha256_of(path: &Path) -> std::io::Result<(String, u64)> {
	let mut file = fs::File::open(path)?;
	let mut hasher = Sha256::new();
	let mut buf = vec![0u8; 64 * 1024];
	let mut total = 0u64;
	loop {
		let n = file.read(&mut buf)?;
		if n == 0 {
			break;
		}
		hasher.update(&buf[..n]);
		total += n as u64;
	}
	Ok((format!("{:x}", hasher.finalize()), total))
}

/// One file to copy: where from, where to (below `installer/`), and how big.
struct Copy {
	from: PathBuf,
	to: String,
	bytes: u64,
}

/// Every regular file below `dir` as `(relative path, path)`, skipping symbolic links.
fn walk_files(dir: &Path, prefix: &str, out: &mut Vec<(String, PathBuf)>, skipped: &mut usize) {
	let Ok(rd) = fs::read_dir(dir) else { return };
	let mut entries: Vec<_> = rd.filter_map(Result::ok).collect();
	entries.sort_by_key(|e| e.file_name());
	for entry in entries {
		let name = entry.file_name().to_string_lossy().into_owned();
		let rel = if prefix.is_empty() {
			name.clone()
		} else {
			format!("{prefix}/{name}")
		};
		match entry.file_type() {
			Ok(t) if t.is_dir() => walk_files(&entry.path(), &rel, out, skipped),
			Ok(t) if t.is_file() => out.push((rel, entry.path())),
			_ => *skipped += 1,
		}
	}
}

/// The ids of the other targets `component` also serves, which a change to its rule reaches too.
fn sharing_targets(project: &Project, component: &Component, target_id: &str) -> Vec<String> {
	let mut ids: Vec<String> = Vec::new();
	for t in &project.installer.targets {
		if t.id != target_id && component.applies_to(&t.id) && !ids.contains(&t.id) {
			ids.push(t.id.clone());
		}
	}
	ids
}

fn bad(what: &str, why: impl ToString) -> StudioError {
	StudioError::invalid(what, why)
}

/// What a rule edit and a copy plan come to, worked out before anything is written.
struct Plan {
	copies: Vec<Copy>,
	/// The components to rewrite (before, after) and what to tell the person.
	change: Option<(Vec<(Component, Component)>, RuleChange)>,
	warnings: Vec<String>,
}

fn plan_stage(project: &Project, req: &StageRequest) -> Result<Plan, StudioError> {
	let component = project
		.components
		.components
		.iter()
		.find(|c| c.id == req.component)
		.ok_or_else(|| StudioError::NotFound(format!("component `{}`", req.component)))?;
	let rule = component.files.get(req.rule).ok_or_else(|| {
		StudioError::NotFound(format!(
			"rule {} of component `{}`",
			req.rule, req.component
		))
	})?;
	let target = project
		.installer
		.targets
		.iter()
		.find(|t| t.full_id() == req.target)
		.or_else(|| {
			project
				.installer
				.targets
				.iter()
				.find(|t| t.id == req.target)
		})
		.ok_or_else(|| StudioError::NotFound(format!("target `{}`", req.target)))?;
	if req.paths.is_empty() {
		return Err(bad("files", "no file was given"));
	}
	let kind = SourceKind::of(&rule.from);
	let pattern = rule.from.replace("{target}", &target.id);
	check_from(&pattern).map_err(|e| bad("file source", e))?;
	let mut warnings = Vec::new();
	let picked: Vec<PathBuf> = req.paths.iter().map(PathBuf::from).collect();
	for p in &picked {
		if !p.exists() {
			return Err(StudioError::NotFound(format!("`{}`", p.display())));
		}
	}
	let mut copies = Vec::new();
	let mut change = None;
	let is_retro = project
		.installer
		.targets
		.iter()
		.filter(|t| component.applies_to(&t.id))
		.any(|t| retro(&t.renderer));
	let mut skipped = 0;
	match kind {
		SourceKind::File => {
			let [file] = picked.as_slice() else {
				return Err(bad(
					"files",
					format!(
						"`{}` names one file, and {} were given",
						rule.from,
						picked.len()
					),
				));
			};
			if !file.is_file() {
				return Err(bad("files", format!("`{}` is not a file", file.display())));
			}
			let picked_name = file
				.file_name()
				.map(|n| n.to_string_lossy().into_owned())
				.unwrap_or_default();
			let (dir, rule_name) = pattern.rsplit_once('/').unwrap_or(("", pattern.as_str()));
			let from_last = rule.from.rsplit('/').next().unwrap_or(&rule.from);
			let renamable = picked_name != rule_name
				&& req.mode == StageMode::KeepName
				&& !from_last.contains("{target}");
			let mut dest_name = rule_name.to_owned();
			if renamable {
				// Another target already holding a file under the old name would lose it.
				let sources = Sources::open(&project.root)?;
				let other = project
					.installer
					.targets
					.iter()
					.filter(|t| t.id != target.id && component.applies_to(&t.id))
					.find(|t| !sources.matches(&rule.from, &t.id).matches.is_empty());
				match other {
					Some(t) => warnings.push(format!(
						"kept the rule's name `{rule_name}` because target `{}` already has its file under that name",
						t.id
					)),
					None => {
						dest_name = picked_name.clone();
						let from_dir = rule.from.rsplit_once('/').map_or("", |(d, _)| d);
						let new_from = if from_dir.is_empty() {
							picked_name.clone()
						} else {
							format!("{from_dir}/{picked_name}")
						};
						let shared = sharing_targets(project, component, &target.id);
						if !shared.is_empty() {
							let names: Vec<String> =
								shared.iter().map(|t| format!("`{t}`")).collect();
							warnings.push(format!(
								"the rule `{}` of component `{}` is shared, so renaming it to `{picked_name}` also renames it for target{} {}; \
								 `split_component_for_target` gives `{}` a copy of its own",
								rule.from,
								component.id,
								if shared.len() == 1 { "" } else { "s" },
								names.join(", "),
								target.id
							));
						}
						let mut after = component.clone();
						let mut followed = Vec::new();
						after.files[req.rule].from = new_from.clone();
						let mut edits = Vec::new();
						if rule.to.ends_with('/') {
							// What the product installs is named by this rule's folder and the file's
							// name; every shortcut and file type of a component this target gets that
							// names the old installed file follows, the rule's own component or not.
							let old_dest = format!("{}{}", rule.to, rule_name);
							let new_dest = format!("{}{}", rule.to, picked_name);
							let follow = |c: &mut Component, followed: &mut Vec<String>| {
								let label = if c.id == component.id {
									String::new()
								} else {
									format!("component `{}`: ", c.id)
								};
								for s in &mut c.shortcut {
									if s.target == old_dest {
										s.target = new_dest.clone();
										followed.push(format!("{label}shortcut `{}`", s.name));
									}
								}
								for f in &mut c.file_types {
									if f.open_with.as_deref() == Some(old_dest.as_str()) {
										f.open_with = Some(new_dest.clone());
										followed
											.push(format!("{label}file type `{}`", f.extension));
									}
								}
							};
							follow(&mut after, &mut followed);
							for other in project
								.components
								.components
								.iter()
								.filter(|o| o.id != component.id && o.applies_to(&target.id))
							{
								let mut changed = other.clone();
								follow(&mut changed, &mut followed);
								if changed != *other {
									edits.push((other.clone(), changed));
								}
							}
						}
						edits.insert(0, (component.clone(), after));
						change = Some((
							edits,
							RuleChange {
								from_before: rule.from.clone(),
								from_after: new_from,
								followed,
							},
						));
					}
				}
			} else if picked_name != rule_name {
				warnings.push(format!(
					"copied `{picked_name}` as `{rule_name}`, the name the rule asks for"
				));
			}
			if is_retro && !is_8_3(&dest_name) {
				warnings.push(format!(
					"`{dest_name}` is not an 8.3 name, which a DOS or Windows 3.x target needs"
				));
			}
			let to = if dir.is_empty() {
				dest_name
			} else {
				format!("{dir}/{dest_name}")
			};
			copies.push(Copy {
				bytes: fs::metadata(file).map(|m| m.len()).unwrap_or(0),
				from: file.clone(),
				to,
			});
		}
		SourceKind::Pattern => {
			let (dir, name_pattern) = pattern.rsplit_once('/').unwrap_or(("", pattern.as_str()));
			for file in &picked {
				if !file.is_file() {
					return Err(bad(
						"files",
						format!(
							"`{}` is not a file; `{}` takes files",
							file.display(),
							rule.from
						),
					));
				}
				let name = file
					.file_name()
					.map(|n| n.to_string_lossy().into_owned())
					.unwrap_or_default();
				if !glob_hits(name_pattern, &name) {
					return Err(bad(
						"files",
						format!(
							"`{name}` does not match `{name_pattern}`, so the rule would not find it"
						),
					));
				}
				if is_retro && !is_8_3(&name) {
					warnings.push(format!(
						"`{name}` is not an 8.3 name, which a DOS or Windows 3.x target needs"
					));
				}
				copies.push(Copy {
					bytes: fs::metadata(file).map(|m| m.len()).unwrap_or(0),
					from: file.clone(),
					to: if dir.is_empty() {
						name
					} else {
						format!("{dir}/{name}")
					},
				});
			}
		}
		SourceKind::Tree => {
			let dir = pattern.trim_end_matches('/');
			for p in &picked {
				if p.is_dir() {
					let mut files = Vec::new();
					walk_files(p, "", &mut files, &mut skipped);
					for (rel, path) in files {
						copies.push(Copy {
							bytes: fs::metadata(&path).map(|m| m.len()).unwrap_or(0),
							from: path,
							to: format!("{dir}/{rel}"),
						});
					}
				} else if p.is_file() {
					let name = p
						.file_name()
						.map(|n| n.to_string_lossy().into_owned())
						.unwrap_or_default();
					copies.push(Copy {
						bytes: fs::metadata(p).map(|m| m.len()).unwrap_or(0),
						from: p.clone(),
						to: format!("{dir}/{name}"),
					});
				} else {
					skipped += 1;
				}
			}
			if is_retro {
				for c in &copies {
					let name = c.to.rsplit('/').next().unwrap_or(&c.to);
					if !is_8_3(name) {
						warnings.push(format!("`{}` is not an 8.3 name", c.to));
						break;
					}
				}
			}
		}
	}
	if skipped > 0 {
		warnings.push(format!(
			"{skipped} symbolic link{} or special file{} left out: only regular files are installed",
			if skipped == 1 { "" } else { "s" },
			if skipped == 1 { "" } else { "s" }
		));
	}
	if copies.is_empty() {
		return Err(bad("files", "there is nothing to copy"));
	}
	// A destination must stay below `installer/`.
	for c in &copies {
		check_from(&c.to).map_err(|e| bad("destination", e))?;
	}
	Ok(Plan {
		copies,
		change,
		warnings,
	})
}

/// Copies `copies` below `root`, writing every file to a temporary name first and moving them into
/// place together, so a cancel or a failure leaves what was there as it was.
fn run_copy(
	root: &Path,
	copies: Vec<Copy>,
	replace: bool,
	ctx: &dyn Progress,
	cancel: &li_build::Cancel,
) -> Result<StageResult, BuildError> {
	let other = |m: String| BuildError::Other(m);
	let canonical_root = root
		.canonicalize()
		.map_err(|e| other(format!("{}: {e}", root.display())))?;
	let total: u64 = copies.iter().map(|c| c.bytes).sum();
	let mut done = 0u64;
	let mut staged: Vec<(PathBuf, PathBuf, String, u64, String)> = Vec::new();
	let mut unchanged = Vec::new();
	let mut conflicts = Vec::new();
	let cleanup = |staged: &[(PathBuf, PathBuf, String, u64, String)]| {
		for (tmp, ..) in staged {
			let _ = fs::remove_file(tmp);
		}
	};
	ctx.phase(Phase::Write, "copying");
	for c in &copies {
		if let Err(e) = cancel.check() {
			cleanup(&staged);
			return Err(e);
		}
		let dest = root.join(&c.to);
		let (src_sha, _) =
			sha256_of(&c.from).map_err(|e| other(format!("{}: {e}", c.from.display())))?;
		if dest.is_file() {
			let (have, _) =
				sha256_of(&dest).map_err(|e| other(format!("{}: {e}", dest.display())))?;
			if have == src_sha {
				unchanged.push(c.to.clone());
				done += c.bytes;
				ctx.bytes(done, Some(total));
				continue;
			}
			if !replace {
				conflicts.push(c.to.clone());
				continue;
			}
		}
		if let Some(parent) = dest.parent() {
			fs::create_dir_all(parent).map_err(|e| other(format!("{}: {e}", parent.display())))?;
			// A folder that is a link out of the project would put the file elsewhere.
			let real = parent
				.canonicalize()
				.map_err(|e| other(format!("{}: {e}", parent.display())))?;
			if !real.starts_with(&canonical_root) {
				cleanup(&staged);
				return Err(other(format!(
					"`{}` leaves `installer/` through a link",
					c.to
				)));
			}
		}
		let tmp = dest.with_file_name(format!(
			".{}.partial-{}",
			dest.file_name()
				.map(|n| n.to_string_lossy())
				.unwrap_or_default(),
			ctx_id(ctx)
		));
		let mut copy_one = || -> std::io::Result<()> {
			let mut input = fs::File::open(&c.from)?;
			let mut output = fs::File::create(&tmp)?;
			let mut buf = vec![0u8; 256 * 1024];
			loop {
				if cancel.is_cancelled() {
					return Err(std::io::Error::other("cancelled"));
				}
				let n = input.read(&mut buf)?;
				if n == 0 {
					break;
				}
				output.write_all(&buf[..n])?;
				done += n as u64;
				ctx.bytes(done, Some(total));
			}
			output.flush()
		};
		if let Err(e) = copy_one() {
			let _ = fs::remove_file(&tmp);
			cleanup(&staged);
			if cancel.is_cancelled() {
				return Err(BuildError::Cancelled);
			}
			return Err(other(format!("{}: {e}", c.from.display())));
		}
		staged.push((tmp, dest, c.to.clone(), c.bytes, src_sha));
	}
	if !conflicts.is_empty() {
		cleanup(&staged);
		let shown: Vec<_> = conflicts.iter().take(5).cloned().collect();
		return Err(other(format!(
			"{} file{} already there and differ{}: {}{}; replace them to overwrite",
			conflicts.len(),
			if conflicts.len() == 1 { " is" } else { "s are" },
			if conflicts.len() == 1 { "s" } else { "" },
			shown.join(", "),
			if conflicts.len() > 5 {
				", and more"
			} else {
				""
			}
		)));
	}
	if let Err(e) = cancel.check() {
		cleanup(&staged);
		return Err(e);
	}
	ctx.phase(Phase::Write, "moving into place");
	let mut written = Vec::new();
	for (tmp, dest, to, bytes, sha) in staged {
		if dest.exists() {
			fs::remove_file(&dest).map_err(|e| other(format!("{}: {e}", dest.display())))?;
		}
		fs::rename(&tmp, &dest).map_err(|e| other(format!("{}: {e}", dest.display())))?;
		written.push(StagedWrite {
			path: to,
			bytes,
			sha256: sha,
		});
	}
	Ok(StageResult {
		written,
		unchanged,
		warnings: Vec::new(),
	})
}

fn ctx_id(ctx: &dyn Progress) -> String {
	// The temporary name only has to differ between two jobs at once; the thread id does that.
	let _ = ctx;
	format!("{:?}", std::thread::current().id())
		.chars()
		.filter(char::is_ascii_alphanumeric)
		.collect()
}

fn git_note(root: &Path) -> Option<GitNote> {
	let probe = root.join(DIST).join(".probe");
	let ignored = Command::new("git")
		.arg("-C")
		.arg(root)
		.args(["check-ignore", "-q"])
		.arg(&probe)
		.output()
		.ok()?;
	match ignored.status.code() {
		Some(0) => return None,
		Some(1) => {}
		// Not a checkout, or no git.
		_ => return None,
	}
	let prefix = Command::new("git")
		.arg("-C")
		.arg(root)
		.args(["rev-parse", "--show-prefix"])
		.output()
		.ok()
		.filter(|o| o.status.success())
		.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
		.unwrap_or_default();
	let line = format!("{prefix}{DIST}/");
	Some(GitNote {
		message: format!(
			"`{line}` holds copies of the product's build output and is not in `.gitignore`; add `{line}` to it if the project should not keep them"
		),
		line,
	})
}

impl Studio {
	/// Where the places each staged file came from are kept on this machine, so a restart keeps
	/// them. Without a file they last for the session.
	pub fn set_origins_file(&self, file: Option<PathBuf>) {
		let mut o = self.staging.origins.lock().expect("origins");
		o.by_root = file.as_deref().map(Origins::load).unwrap_or_default();
		o.file = file;
	}

	/// One row per rule and target that matches nothing, from the unified checks (D161).
	pub fn list_unstaged(&self) -> Result<Vec<UnstagedRow>, StudioError> {
		let problems = self.check_project()?;
		self.with_project(|p| {
			let mut rows: Vec<UnstagedRow> = Vec::new();
			for problem in problems
				.iter()
				.filter(|x| x.code.as_deref() == Some(MISSING_SOURCE))
			{
				let Some(at) = &problem.at else { continue };
				let (Some(cid), Some(from), Some(tid)) = (&at.component, &at.rule, &at.target)
				else {
					continue;
				};
				let Some(c) = p.components.components.iter().find(|c| &c.id == cid) else {
					continue;
				};
				let Some(rule) = c.files.iter().position(|f| &f.from == from) else {
					continue;
				};
				let Some(t) = p.installer.targets.iter().find(|t| &t.id == tid) else {
					continue;
				};
				if rows
					.iter()
					.any(|r| r.component == *cid && r.rule == rule && r.target == *tid)
				{
					continue;
				}
				rows.push(UnstagedRow {
					component: c.id.clone(),
					component_name: c.name.clone(),
					rule,
					from: from.clone(),
					source: from.replace("{target}", tid),
					target: tid.clone(),
					pick: match SourceKind::of(from) {
						SourceKind::File => PickKind::File,
						SourceKind::Pattern => PickKind::Files,
						SourceKind::Tree => PickKind::Folder,
					},
					retro: retro(&t.renderer),
					shared_with: if SourceKind::of(from) == SourceKind::File
						&& !from.rsplit('/').next().unwrap_or(from).contains("{target}")
					{
						sharing_targets(p, c, &t.id)
					} else {
						Vec::new()
					},
				});
			}
			Ok(rows)
		})
	}

	/// Copies the picked files into `installer/dist/` on a job and, for an exact source whose
	/// name differs, points the rule (and the shortcuts and file types that name it) at the
	/// product's name first, as one undoable change. Poll [`Studio::stage_status`].
	pub fn stage_files(
		&self,
		req: &StageRequest,
		label: &str,
		source: Source,
	) -> Result<StageStarted, StudioError> {
		let (root, plan) = self.with_project(|p| Ok((p.root.clone(), plan_stage(p, req)?)))?;
		let Plan {
			copies,
			change,
			warnings,
		} = plan;
		let mut rule_change = None;
		if let Some((edits, rc)) = change {
			let text = self.with_project(|p| {
				let mut text = match p.get(&DocKey::Components) {
					Some(Doc::Components(t)) => t,
					_ => String::new(),
				};
				for (before, after) in &edits {
					if before.origin.as_deref() == Some("tauri") {
						return Err(bad(
							"component",
							format!("`{}` was made by the Tauri import", before.id),
						));
					}
					text = update_component_text(&text, before, after)?;
				}
				Ok(text)
			})?;
			// The copy is checked before the rule changes, so a refusal leaves both as they were.
			self.apply(
				DocKey::Components,
				Some(Doc::Components(text)),
				label,
				source,
			)?;
			rule_change = Some(rc);
		}
		let origins: Vec<(String, String)> = copies
			.iter()
			.map(|c| (c.to.clone(), c.from.display().to_string()))
			.collect();
		let replace = req.replace;
		let run_root = root.clone();
		let warn = warnings.clone();
		let notify = self.files_notifier(label, source);
		let job = self.staging.jobs.start("stage", move |ctx| {
			let copied = run_copy(&run_root, copies, replace, ctx, ctx.cancel());
			// The files are in place (or taken back) before anyone is told, so the checks they run read the end state.
			notify();
			let mut result = copied?;
			result.warnings = warn;
			serde_json::to_value(&result).map_err(|e| BuildError::Other(e.to_string()))
		});
		// Where the files came from is remembered once the job is under way; a failed copy leaves
		// an origin for a file that is not there, which a refresh simply skips.
		self.staging.remember(&root, &origins);
		Ok(StageStarted {
			job,
			rule_change,
			warnings,
		})
	}

	/// Where a staging job is.
	pub fn stage_status(&self, job: &str) -> Result<li_build::JobProgress, StudioError> {
		self.with_project(|_| Ok(()))?;
		self.staging
			.jobs
			.status(job)
			.ok_or_else(|| StudioError::NotFound(format!("job `{job}`")))
	}

	/// Asks a running staging job to stop; what it wrote is taken back.
	pub fn stage_cancel(&self, job: &str) -> Result<bool, StudioError> {
		self.with_project(|_| Ok(()))?;
		Ok(self.staging.jobs.cancel(job))
	}

	/// Every file below `installer/dist/`, the rules that use it, where it came from, and the git
	/// note when `installer/dist/` is not ignored.
	pub fn list_staged(&self) -> Result<StagedList, StudioError> {
		let origins = self.with_project(|p| Ok(self.staging.origins_of(&p.root)))?;
		self.with_project(|p| {
			let sources = Sources::open(&p.root)?;
			let mut files: BTreeMap<String, StagedFile> = BTreeMap::new();
			let mut all = Vec::new();
			let mut skipped = 0;
			walk_files(&p.root.join(DIST), DIST, &mut all, &mut skipped);
			for (rel, path) in all {
				if rel
					.rsplit('/')
					.next()
					.is_some_and(|n| n.starts_with('.') && n.contains(".partial-"))
				{
					continue;
				}
				let origin = origins.get(&rel).cloned();
				let origin_path = origin.as_deref().map(Path::new);
				let bytes = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
				let origin_found = origin_path.is_some_and(Path::is_file);
				let origin_changed = origin_found
					&& origin_path.is_some_and(|o| {
						fs::metadata(o).map(|m| m.len()).ok() != Some(bytes)
							|| matches!(
								(sha256_of(o), sha256_of(&path)),
								(Ok((a, _)), Ok((b, _))) if a != b
							)
					});
				files.insert(
					rel.clone(),
					StagedFile {
						path: rel,
						absolute: path.display().to_string(),
						bytes,
						users: Vec::new(),
						unused: true,
						origin,
						origin_found,
						origin_changed,
					},
				);
			}
			for c in &p.components.components {
				for t in p.installer.targets.iter().filter(|t| c.applies_to(&t.id)) {
					for rule in &c.files {
						for m in sources.matches(&rule.from, &t.id).matches {
							if let Some(f) = files.get_mut(&m.path) {
								f.unused = false;
								f.users.push(StagedUse {
									component: c.id.clone(),
									rule: rule.from.clone(),
									target: t.id.clone(),
								});
							}
						}
					}
				}
			}
			let files: Vec<StagedFile> = files.into_values().collect();
			Ok(StagedList {
				bytes: files.iter().map(|f| f.bytes).sum(),
				git_note: if files.is_empty() {
					None
				} else {
					git_note(&p.root)
				},
				files,
			})
		})
	}

	/// Removes staged files. A file a rule still uses is kept unless `force` says otherwise. The
	/// removal is not in the undo history, because the bytes are not.
	pub fn unstage_files(
		&self,
		paths: &[String],
		force: bool,
		label: &str,
		source: Source,
	) -> Result<UnstageResult, StudioError> {
		let list = self.list_staged()?;
		let root = self.with_project(|p| Ok(p.root.clone()))?;
		let mut removed = Vec::new();
		let mut kept = Vec::new();
		for path in paths {
			let Some(file) = list.files.iter().find(|f| &f.path == path) else {
				return Err(StudioError::NotFound(format!("staged file `{path}`")));
			};
			if !file.unused && !force {
				kept.push(path.clone());
				continue;
			}
			let full = root.join(path);
			fs::remove_file(&full).map_err(|e| StudioError::io(&full, e))?;
			removed.push(path.clone());
			// An emptied folder goes too, up to `dist/`.
			let mut dir = full.parent().map(Path::to_path_buf);
			while let Some(d) = dir {
				if d == root.join(DIST) || !d.starts_with(root.join(DIST)) {
					break;
				}
				if fs::remove_dir(&d).is_err() {
					break;
				}
				dir = d.parent().map(Path::to_path_buf);
			}
		}
		self.staging.forget(&root, &removed);
		if !removed.is_empty() {
			self.files_notifier(label, source)();
		}
		Ok(UnstageResult { removed, kept })
	}

	/// Copies again from where the staged files came from, on a job. `paths` names the files to
	/// refresh; none means every file whose origin changed.
	pub fn refresh_staged(
		&self,
		paths: Option<&[String]>,
		label: &str,
		source: Source,
	) -> Result<StageStarted, StudioError> {
		let list = self.list_staged()?;
		let root = self.with_project(|p| Ok(p.root.clone()))?;
		let mut copies = Vec::new();
		let mut warnings = Vec::new();
		for f in &list.files {
			let wanted = match paths {
				Some(p) => p.contains(&f.path),
				None => f.origin_changed,
			};
			if !wanted {
				continue;
			}
			match (&f.origin, f.origin_found) {
				(Some(origin), true) => copies.push(Copy {
					from: PathBuf::from(origin),
					to: f.path.clone(),
					bytes: fs::metadata(origin).map(|m| m.len()).unwrap_or(0),
				}),
				(Some(origin), false) => {
					warnings.push(format!("`{}`: `{origin}` is not there any more", f.path));
				}
				(None, _) => warnings.push(format!("`{}`: its origin is not known", f.path)),
			}
		}
		let run_root = root;
		let warn = warnings.clone();
		let notify = self.files_notifier(label, source);
		let job = self.staging.jobs.start("stage", move |ctx| {
			let copied = run_copy(&run_root, copies, true, ctx, ctx.cancel());
			notify();
			let mut result = copied?;
			result.warnings = warn;
			serde_json::to_value(&result).map_err(|e| BuildError::Other(e.to_string()))
		});
		Ok(StageStarted {
			job,
			rule_change: None,
			warnings,
		})
	}
}

/// Waits for a staging job to end, for callers that want the answer in one call.
pub fn wait_for(
	studio: &Studio,
	job: &str,
	seconds: u64,
) -> Result<li_build::JobProgress, StudioError> {
	let end = std::time::Instant::now() + std::time::Duration::from_secs(seconds);
	loop {
		let s = studio
			.staging
			.jobs
			.list()
			.into_iter()
			.find(|j| j.id == job)
			.ok_or_else(|| StudioError::NotFound(format!("job `{job}`")))?;
		if s.state != li_build::JobState::Running || std::time::Instant::now() >= end {
			return studio.stage_status(job);
		}
		std::thread::sleep(std::time::Duration::from_millis(20));
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::components_edit::{ComponentData, FileRuleData, FileTypeData, ShortcutData};
	use crate::engine::EngineBackend;
	use crate::studio::testutil::open_example;

	fn data_file(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
		let path = dir.join(name);
		fs::create_dir_all(dir).unwrap();
		fs::write(&path, bytes).unwrap();
		path
	}

	/// Adds a component with an exact source, a shortcut and a file type that name its file.
	fn add_app(s: &Studio, targets: &[&str]) {
		s.add_component(
			ComponentData {
				id: "app".into(),
				name: "App".into(),
				required: false,
				default: true,
				targets: targets.iter().map(|t| (*t).to_owned()).collect(),
				files: vec![FileRuleData {
					from: "dist/{target}/APP.EXE".into(),
					to: "{install}/".into(),
				}],
				shortcut: vec![ShortcutData {
					name: "App".into(),
					target: "{install}/APP.EXE".into(),
					place: "start_menu".into(),
					args: None,
				}],
				file_types: vec![FileTypeData {
					extension: ".app".into(),
					name: "App file".into(),
					open_with: Some("{install}/APP.EXE".into()),
				}],
				url_schemes: vec![],
				path: vec![],
			},
			"Add app",
			Source::Ui,
		)
		.unwrap();
	}

	fn finish(s: &Studio, started: &StageStarted) -> li_build::JobProgress {
		let done = wait_for(s, &started.job, 20).unwrap();
		assert_ne!(done.state, li_build::JobState::Running);
		done
	}

	fn read(root: &Path, name: &str) -> String {
		fs::read_to_string(root.join(name)).unwrap()
	}

	fn request(rule: usize, target: &str, paths: &[&Path]) -> StageRequest {
		StageRequest {
			component: "app".into(),
			rule,
			target: target.into(),
			paths: paths.iter().map(|p| p.display().to_string()).collect(),
			mode: StageMode::KeepName,
			replace: false,
		}
	}

	#[test]
	fn a_new_rule_is_listed_then_staged_by_name() {
		let (_d, s, root) = open_example("lt-fizz");
		let scratch = tempfile::tempdir().unwrap();
		add_app(&s, &["dos-x86"]);
		let rows = s.list_unstaged().unwrap();
		assert_eq!(rows.len(), 1, "{rows:?}");
		assert_eq!(rows[0].source, "dist/dos-x86/APP.EXE");
		assert_eq!(rows[0].pick, PickKind::File);
		assert!(rows[0].retro);
		let file = data_file(scratch.path(), "APP.EXE", b"MZ one");
		let before_history = s.history().entries.len();
		let started = s
			.stage_files(&request(0, "dos-x86", &[&file]), "Stage", Source::Ui)
			.unwrap();
		assert!(started.rule_change.is_none());
		let done = finish(&s, &started);
		assert_eq!(done.state, li_build::JobState::Done, "{:?}", done.error);
		assert_eq!(read(&root, "dist/dos-x86/APP.EXE"), "MZ one");
		assert_eq!(
			s.history().entries.len(),
			before_history,
			"the copy is not in the history"
		);
		assert!(s.list_unstaged().unwrap().is_empty());
		// Where it came from is remembered, so a rebuilt product can be copied again.
		let staged = s.list_staged().unwrap();
		let f = staged
			.files
			.iter()
			.find(|f| f.path == "dist/dos-x86/APP.EXE")
			.unwrap();
		assert_eq!(
			f.origin.as_deref(),
			Some(file.display().to_string().as_str())
		);
		assert!(!f.unused && !f.origin_changed);
		assert_eq!(f.users[0].component, "app");
		fs::write(&file, b"MZ two, rebuilt").unwrap();
		let staged = s.list_staged().unwrap();
		assert!(
			staged
				.files
				.iter()
				.find(|f| f.path == "dist/dos-x86/APP.EXE")
				.unwrap()
				.origin_changed
		);
		let refresh = s.refresh_staged(None, "Refresh", Source::Ui).unwrap();
		assert_eq!(finish(&s, &refresh).state, li_build::JobState::Done);
		assert_eq!(read(&root, "dist/dos-x86/APP.EXE"), "MZ two, rebuilt");
	}

	#[test]
	fn the_products_own_name_is_kept_and_the_rule_its_shortcuts_and_file_types_follow() {
		let (_d, s, root) = open_example("lt-fizz");
		let scratch = tempfile::tempdir().unwrap();
		add_app(&s, &["dos-x86"]);
		// A second component opens its files with the program: it follows too.
		s.add_component(
			ComponentData {
				id: "assoc".into(),
				name: "Associations".into(),
				required: false,
				default: true,
				targets: vec![],
				files: vec![],
				shortcut: vec![],
				file_types: vec![FileTypeData {
					extension: ".txt".into(),
					name: "Text".into(),
					open_with: Some("{install}/APP.EXE".into()),
				}],
				url_schemes: vec![],
				path: vec![],
			},
			"Add assoc",
			Source::Ui,
		)
		.unwrap();
		let before = read(&root, "components.toml");
		let file = data_file(scratch.path(), "SPARROW.EXE", b"MZ sparrow");
		let started = s
			.stage_files(
				&request(0, "dos-x86", &[&file]),
				"Stage SPARROW",
				Source::Ui,
			)
			.unwrap();
		let change = started.rule_change.clone().unwrap();
		assert_eq!(change.from_after, "dist/{target}/SPARROW.EXE");
		assert_eq!(
			change.followed,
			[
				"shortcut `App`",
				"file type `.app`",
				"component `assoc`: file type `.txt`"
			]
		);
		assert_eq!(finish(&s, &started).state, li_build::JobState::Done);
		assert!(root.join("dist/dos-x86/SPARROW.EXE").is_file());
		let text = read(&root, "components.toml");
		assert!(text.contains("dist/{target}/SPARROW.EXE"), "{text}");
		assert!(
			text.contains("target = \"{install}/SPARROW.EXE\""),
			"{text}"
		);
		assert!(
			text.contains("open_with = \"{install}/SPARROW.EXE\""),
			"{text}"
		);
		assert!(!text.contains("APP.EXE"), "{text}");
		// The rule edit is the one undo entry; the bytes stay.
		let n = s.history().entries.len();
		s.undo(Source::Ui).unwrap();
		assert_eq!(s.history().entries.len(), n);
		assert!(root.join("dist/dos-x86/SPARROW.EXE").is_file());
		assert_eq!(
			read(&root, "components.toml"),
			before,
			"undo took back the staging edit only"
		);
		// The leftover is listed as unused, and can be removed.
		let staged = s.list_staged().unwrap();
		assert!(
			staged
				.files
				.iter()
				.find(|f| f.path == "dist/dos-x86/SPARROW.EXE")
				.unwrap()
				.unused
		);
		let gone = s
			.unstage_files(
				&["dist/dos-x86/SPARROW.EXE".into()],
				false,
				"Unstage",
				Source::Ui,
			)
			.unwrap();
		assert_eq!(gone.removed.len(), 1);
		assert!(!root.join("dist/dos-x86/SPARROW.EXE").exists());
	}

	#[test]
	fn the_name_stays_the_rules_when_asked_and_when_another_target_holds_a_file() {
		let (_d, s, root) = open_example("lt-fizz");
		let scratch = tempfile::tempdir().unwrap();
		add_app(&s, &["dos-x86", "win16-x86"]);
		let file = data_file(scratch.path(), "SPARROW.EXE", b"MZ");
		// With `rule_name` the file is copied under the rule's name and the rule stays.
		let mut req = request(0, "dos-x86", &[&file]);
		req.mode = StageMode::RuleName;
		let started = s.stage_files(&req, "Stage", Source::Ui).unwrap();
		assert!(started.rule_change.is_none());
		assert_eq!(finish(&s, &started).state, li_build::JobState::Done);
		assert!(root.join("dist/dos-x86/APP.EXE").is_file());
		assert!(
			started.warnings.iter().any(|w| w.contains("as `APP.EXE`")),
			"{started:?}"
		);
		// win16 now would lose dos-x86's file by a rename, so the rule keeps its name.
		let started = s
			.stage_files(&request(0, "win16-x86", &[&file]), "Stage", Source::Ui)
			.unwrap();
		assert!(started.rule_change.is_none());
		assert!(
			started
				.warnings
				.iter()
				.any(|w| w.contains("already has its file")),
			"{started:?}"
		);
		finish(&s, &started);
		assert!(root.join("dist/win16-x86/APP.EXE").is_file());
	}

	#[test]
	fn a_name_that_is_not_8_3_is_warned_about_on_a_retro_target() {
		let (_d, s, _root) = open_example("lt-fizz");
		let scratch = tempfile::tempdir().unwrap();
		add_app(&s, &["dos-x86"]);
		let file = data_file(scratch.path(), "Sparrow Notes.exe", b"MZ");
		let started = s
			.stage_files(&request(0, "dos-x86", &[&file]), "Stage", Source::Ui)
			.unwrap();
		assert!(
			started
				.warnings
				.iter()
				.any(|w| w.contains("not an 8.3 name")),
			"{started:?}"
		);
		assert!(is_8_3("SPARROW.EXE") && is_8_3("A.B") && is_8_3("NOEXT"));
		assert!(!is_8_3("sparrow.exe") && !is_8_3("TOOLONGNAME.EXE") && !is_8_3("A.LONG"));
		finish(&s, &started);
	}

	#[test]
	fn a_pattern_takes_files_and_a_tree_takes_a_folder() {
		let (_d, s, root) = open_example("lt-fizz");
		let scratch = tempfile::tempdir().unwrap();
		for (id, from, to) in [
			("drv", "dist/extra/*.DRV", "{install}/DRV/"),
			("help", "dist/help/", "{install}/HELP/"),
		] {
			s.add_component(
				ComponentData {
					id: id.into(),
					name: id.into(),
					required: false,
					default: true,
					targets: vec![],
					files: vec![FileRuleData {
						from: from.into(),
						to: to.into(),
					}],
					shortcut: vec![],
					file_types: vec![],
					url_schemes: vec![],
					path: vec![],
				},
				"Add",
				Source::Ui,
			)
			.unwrap();
		}
		let rows = s.list_unstaged().unwrap();
		let drv = rows.iter().find(|r| r.component == "drv").unwrap();
		let help = rows.iter().find(|r| r.component == "help").unwrap();
		assert_eq!((drv.pick, help.pick), (PickKind::Files, PickKind::Folder));
		let a = data_file(scratch.path(), "A.DRV", b"a");
		let b = data_file(scratch.path(), "B.DRV", b"bb");
		let wrong = data_file(scratch.path(), "C.TXT", b"c");
		let mut req = request(0, "dos-x86", &[&a, &b]);
		req.component = "drv".into();
		let started = s.stage_files(&req, "Stage", Source::Ui).unwrap();
		assert_eq!(finish(&s, &started).state, li_build::JobState::Done);
		assert!(root.join("dist/extra/A.DRV").is_file() && root.join("dist/extra/B.DRV").is_file());
		req.paths = vec![wrong.display().to_string()];
		assert!(
			s.stage_files(&req, "Stage", Source::Ui)
				.unwrap_err()
				.to_string()
				.contains("does not match")
		);
		// A tree: a folder's contents, with a link left out.
		let tree = scratch.path().join("docs");
		data_file(&tree, "INDEX.TXT", b"i");
		data_file(&tree.join("sub"), "DEEP.TXT", b"d");
		#[cfg(unix)]
		std::os::unix::fs::symlink(scratch.path().join("A.DRV"), tree.join("LINK.TXT")).unwrap();
		let mut req = request(0, "dos-x86", &[&tree]);
		req.component = "help".into();
		let started = s.stage_files(&req, "Stage", Source::Ui).unwrap();
		let done = finish(&s, &started);
		assert_eq!(done.state, li_build::JobState::Done, "{:?}", done.error);
		assert!(
			root.join("dist/help/INDEX.TXT").is_file()
				&& root.join("dist/help/sub/DEEP.TXT").is_file()
		);
		#[cfg(unix)]
		{
			assert!(!root.join("dist/help/LINK.TXT").exists());
			assert!(
				started.warnings.iter().any(|w| w.contains("symbolic link")),
				"{started:?}"
			);
		}
		assert!(s.list_unstaged().unwrap().is_empty());
		let landing = s.expand_component("help", "dos-x86").unwrap();
		assert_eq!(landing.rows.len(), 2);
		assert!(
			landing
				.rows
				.iter()
				.any(|r| r.destination == "{install}/HELP/sub/DEEP.TXT")
		);
	}

	#[test]
	fn a_different_file_is_not_overwritten_without_replace() {
		let (_d, s, root) = open_example("lt-fizz");
		let scratch = tempfile::tempdir().unwrap();
		add_app(&s, &["dos-x86"]);
		let one = data_file(scratch.path(), "APP.EXE", b"first");
		finish(
			&s,
			&s.stage_files(&request(0, "dos-x86", &[&one]), "Stage", Source::Ui)
				.unwrap(),
		);
		let two = data_file(&scratch.path().join("v2"), "APP.EXE", b"second");
		let started = s
			.stage_files(&request(0, "dos-x86", &[&two]), "Stage", Source::Ui)
			.unwrap();
		let done = finish(&s, &started);
		assert_eq!(done.state, li_build::JobState::Failed);
		assert!(
			done.error.unwrap().contains("already there and differ"),
			"overwrite refused"
		);
		assert_eq!(read(&root, "dist/dos-x86/APP.EXE"), "first");
		// The same bytes are not a conflict.
		let same = data_file(&scratch.path().join("v3"), "APP.EXE", b"first");
		let done = finish(
			&s,
			&s.stage_files(&request(0, "dos-x86", &[&same]), "Stage", Source::Ui)
				.unwrap(),
		);
		assert_eq!(done.state, li_build::JobState::Done);
		assert_eq!(done.result.unwrap()["unchanged"][0], "dist/dos-x86/APP.EXE");
		let mut req = request(0, "dos-x86", &[&two]);
		req.replace = true;
		let done = finish(&s, &s.stage_files(&req, "Stage", Source::Ui).unwrap());
		assert_eq!(done.state, li_build::JobState::Done);
		assert_eq!(read(&root, "dist/dos-x86/APP.EXE"), "second");
		// No temporary file is left.
		let names: Vec<_> = fs::read_dir(root.join("dist/dos-x86"))
			.unwrap()
			.map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
			.collect();
		assert!(names.iter().all(|n| !n.contains(".partial-")), "{names:?}");
	}

	/// Cancels the copy as soon as it reports its first bytes.
	struct CancelOnBytes(li_build::Cancel);
	impl Progress for CancelOnBytes {
		fn phase(&self, _: Phase, _: &str) {}
		fn bytes(&self, _: u64, _: Option<u64>) {
			self.0.cancel();
		}
	}

	#[test]
	fn a_cancelled_copy_leaves_dist_as_it_was() {
		let dir = tempfile::tempdir().unwrap();
		let root = dir.path().join("installer");
		fs::create_dir_all(root.join("dist/x")).unwrap();
		fs::write(root.join("dist/x/KEEP.BIN"), b"old").unwrap();
		let src = data_file(dir.path(), "src.bin", &vec![7u8; 3 * 256 * 1024]);
		let src2 = data_file(dir.path(), "src2.bin", b"two");
		let copies = vec![
			Copy {
				from: src,
				to: "dist/x/KEEP.BIN".into(),
				bytes: 3 * 256 * 1024,
			},
			Copy {
				from: src2,
				to: "dist/x/NEW.BIN".into(),
				bytes: 3,
			},
		];
		let cancel = li_build::Cancel::new();
		let err =
			run_copy(&root, copies, true, &CancelOnBytes(cancel.clone()), &cancel).unwrap_err();
		assert!(matches!(err, BuildError::Cancelled), "{err}");
		assert_eq!(fs::read(root.join("dist/x/KEEP.BIN")).unwrap(), b"old");
		assert!(!root.join("dist/x/NEW.BIN").exists());
		let left: Vec<_> = fs::read_dir(root.join("dist/x")).unwrap().collect();
		assert_eq!(left.len(), 1, "no temporary file stays");
	}

	#[test]
	fn a_source_that_leaves_the_project_is_never_a_destination() {
		let (_d, s, _root) = open_example("lt-fizz");
		let scratch = tempfile::tempdir().unwrap();
		let file = data_file(scratch.path(), "A.DRV", b"a");
		s.add_component(
			ComponentData {
				id: "app".into(),
				name: "App".into(),
				required: false,
				default: true,
				targets: vec![],
				files: vec![FileRuleData {
					from: "dist/{target}/APP.EXE".into(),
					to: "{install}/".into(),
				}],
				shortcut: vec![],
				file_types: vec![],
				url_schemes: vec![],
				path: vec![],
			},
			"Add",
			Source::Ui,
		)
		.unwrap();
		let mut req = request(0, "dos-x86", &[&file]);
		req.target = "nope".into();
		assert!(matches!(
			s.stage_files(&req, "x", Source::Ui),
			Err(StudioError::NotFound(_))
		));
		req = request(9, "dos-x86", &[&file]);
		assert!(matches!(
			s.stage_files(&req, "x", Source::Ui),
			Err(StudioError::NotFound(_))
		));
		req = request(0, "dos-x86", &[&file, &file]);
		assert!(
			s.stage_files(&req, "x", Source::Ui)
				.unwrap_err()
				.to_string()
				.contains("names one file")
		);
		req = request(0, "dos-x86", &[]);
		assert!(s.stage_files(&req, "x", Source::Ui).is_err());
		assert!(
			s.unstage_files(
				&["dist/dos-x86/NOPE.EXE".into()],
				false,
				"Unstage",
				Source::Ui
			)
			.is_err()
		);
	}

	#[test]
	fn the_guided_list_is_the_unified_checks() {
		let dir = tempfile::tempdir().unwrap();
		crate::studio::testutil::copy_dir(
			&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/lt-fizz"),
			dir.path(),
		);
		let s = Studio::new(Box::new(EngineBackend));
		s.open(dir.path()).unwrap();
		let root = dir.path().join("installer");
		assert!(s.list_unstaged().unwrap().is_empty());
		fs::remove_dir_all(root.join("dist/win16-x86")).unwrap();
		let rows = s.list_unstaged().unwrap();
		assert_eq!(rows.len(), 1, "{rows:?}");
		assert_eq!(
			(rows[0].component.as_str(), rows[0].target.as_str()),
			("game", "win16-x86")
		);
		assert_eq!(rows[0].pick, PickKind::Files);
		assert!(rows[0].retro);
	}

	#[test]
	fn git_is_told_once_when_dist_is_not_ignored() {
		if Command::new("git").arg("--version").output().is_err() {
			return;
		}
		let dir = tempfile::tempdir().unwrap();
		crate::studio::testutil::copy_dir(
			&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/lt-fizz"),
			dir.path(),
		);
		let s = Studio::new(Box::new(crate::mock::MockBackend));
		s.open(dir.path()).unwrap();
		assert!(
			s.list_staged().unwrap().git_note.is_none(),
			"not a checkout"
		);
		assert!(
			Command::new("git")
				.arg("-C")
				.arg(dir.path())
				.args(["init", "-q"])
				.status()
				.unwrap()
				.success()
		);
		let note = s
			.list_staged()
			.unwrap()
			.git_note
			.expect("a checkout that does not ignore dist/");
		assert_eq!(note.line, "installer/dist/");
		fs::write(dir.path().join(".gitignore"), "installer/dist/\n").unwrap();
		assert!(s.list_staged().unwrap().git_note.is_none());
	}
	/// Collects every change event the Studio raises.
	fn record(s: &Studio) -> std::sync::Arc<std::sync::Mutex<Vec<(String, Source)>>> {
		let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
		let sink = std::sync::Arc::clone(&seen);
		s.on_change(move |e| sink.lock().unwrap().push((e.kind.to_owned(), e.source)));
		seen
	}

	#[test]
	fn a_stage_through_the_agent_path_raises_a_files_event_after_the_copy() {
		let (_d, s, root) = open_example("lt-fizz");
		let scratch = tempfile::tempdir().unwrap();
		add_app(&s, &["dos-x86"]);
		let seen = record(&s);
		let file = data_file(scratch.path(), "APP.EXE", b"MZ");
		// The name already fits the rule, so no document changes: only the copy says anything.
		let answer = crate::mcp::handle_rpc(
			&s,
			&serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {
				"name": "stage_files",
				"arguments": {"component": "app", "rule": 0, "target": "dos-x86", "paths": [file.display().to_string()]}
			}}),
		)
		.unwrap();
		assert_eq!(answer["result"]["isError"], false, "{answer}");
		assert!(root.join("dist/dos-x86/APP.EXE").is_file());
		assert_eq!(
			*seen.lock().unwrap(),
			[("files".to_owned(), Source::Mcp)],
			"one event, from the agent, once the file is in place"
		);
		// Taking the file away says so too.
		let gone = crate::mcp::handle_rpc(
			&s,
			&serde_json::json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {
				"name": "unstage_files", "arguments": {"paths": ["dist/dos-x86/APP.EXE"], "force": true}
			}}),
		)
		.unwrap();
		assert_eq!(gone["result"]["isError"], false, "{gone}");
		assert_eq!(seen.lock().unwrap().len(), 2);
	}

	#[test]
	fn a_shared_rule_is_named_before_and_after_a_rename() {
		let (_d, s, root) = open_example("lt-fizz");
		let scratch = tempfile::tempdir().unwrap();
		add_app(&s, &["dos-x86", "win16-x86"]);
		let rows = s.list_unstaged().unwrap();
		let dos = rows.iter().find(|r| r.target == "dos-x86").unwrap();
		assert_eq!(dos.shared_with, ["win16-x86"]);
		let file = data_file(scratch.path(), "SPARROW.EXE", b"MZ");
		let started = s
			.stage_files(&request(0, "dos-x86", &[&file]), "Stage", Source::Ui)
			.unwrap();
		finish(&s, &started);
		let warning = started
			.warnings
			.iter()
			.find(|w| w.contains("is shared"))
			.unwrap_or_else(|| panic!("{started:?}"));
		assert!(warning.contains("`win16-x86`"), "{warning}");
		assert!(warning.contains("split_component_for_target"), "{warning}");
		assert!(root.join("dist/dos-x86/SPARROW.EXE").is_file());
	}

	#[test]
	fn a_component_with_one_target_has_nothing_shared() {
		let (_d, s, _root) = open_example("lt-fizz");
		add_app(&s, &["dos-x86"]);
		let rows = s.list_unstaged().unwrap();
		assert!(rows[0].shared_with.is_empty());
	}
}
