// What lands where: the install tree of a target, with sizes, registrations and the disks it ships on.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The tree of what is on the machine after an install (D171).
//!
//! - **Modern targets** show the engine's own plan (`li_engine::build_plan_scoped`, the plan
//!   `liminst preview` prints), whose paths already hold placeholders, with sizes read from the
//!   `copy` sources on disk.
//! - **Retro targets** (`tui-retro`, `win16`, `win32-classic`) install the compiled project, so the
//!   tree comes from running the real `li-retro` install of it on [`HostPlatform`] in a fresh
//!   temporary folder, read back from the receipt the install writes. An operation the engine plans
//!   that the retro build leaves out stays in the list, struck through, with the check's code.
//!
//! A source that is not staged (no `dist/` yet) is stood in by an empty file so the plan can be
//! made; its row says "not staged" and counts as unknown in the totals, never an estimate.
//! `{windows}`, `{system}`, shortcuts, Program Manager groups, file types and uninstall entries
//! come from the same run. Nothing here writes to the project or to the person's files: the retro
//! install's root is a new temporary folder, and `HostPlatform` keeps every path below it.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use li_engine::plan::same_plan;
use li_engine::{
	DirPayload, Machine, Payload, ProjectScripts, SimMachine, build_plan_scoped, expand_sources,
	select_components,
};
use li_model::{Component, Operation, Plan, Target};
use li_retro::install::{RECEIPT, Receipt, install};
use li_retro::pack::Pack;
use li_retro::sim::HostPlatform;
use li_retro::ui::Values;
use li_retro_build::{Flavour, dos_rel, rooted_rel, win_rel};
use serde::{Deserialize, Serialize};

use crate::compiled::{compile_target, find_target, flavour_of};
use crate::engine::display_path;
use crate::error::{ErrorKind, StudioError};
use crate::studio::Studio;
use crate::walk::{script_env, slug_of};

/// The free space the tree is measured against, in bytes: the preview's `system.free_space` sample
/// (12.4 GB), so the totals and the Dry run's space line agree.
pub const FREE_SAMPLE: u64 = 12_400_000_000;

/// The label of an operation the retro build leaves out for a reason no check names. A check's own
/// code is used when there is one (`startup-unsupported`, `shortcut-args-unsupported`,
/// `uninstall-pre-unsupported`).
pub const NOT_COMPILED: &str = "not-compiled";

/// A payload above this many bytes is not copied into the retro install's stand-in project: the
/// run needs the names and the layout, not the bytes, and the sizes come from the sources.
const MIRROR_LIMIT: u64 = 64 * 1024 * 1024;

/// Where the tree came from.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TreeSource {
	/// The engine's plan, for a modern target.
	Plan,
	/// The real `li-retro` install of the compiled project, run on the host, for a retro target.
	Compiled,
}

/// A component of the target and what it brings.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TreeComponent {
	pub id: String,
	pub name: String,
	pub required: bool,
	/// The install includes it in this tree.
	pub on: bool,
	/// It starts ticked when the person chooses nothing.
	pub default_on: bool,
	/// The files its rules match (a pattern that matches nothing counts one, not staged).
	pub files: u32,
	/// The bytes of its staged files.
	#[ts(type = "number")]
	pub bytes: u64,
	/// Its files that are not staged, so their size is unknown.
	pub unknown: u32,
}

/// One disk a file ships on.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreeDiskLink {
	/// The medium's id and label.
	pub medium: String,
	pub label: String,
	/// The disk, from 1.
	pub volume: u32,
	/// The folder of the disk the pack is in (`WIN31`), with `/`; empty at the root.
	pub folder: String,
	/// The pack file it is in (`SETUP.LPK`, `COMMON.LPK`) and the name it is stored under there.
	pub pack: String,
	pub stored: String,
}

#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TreeEntryKind {
	Folder,
	File,
}

/// What a different component choice did to a row.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TreeChange {
	Added,
	Removed,
}

/// A folder or file below one of the roots.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TreeEntry {
	/// Below the root, with `/`.
	pub path: String,
	pub kind: TreeEntryKind,
	/// The bytes, or null when the source is not staged.
	#[ts(type = "number | null")]
	pub size: Option<u64>,
	pub staged: bool,
	pub component: Option<String>,
	/// The file in the project's payload it is copied from, or the pattern that matched nothing.
	pub source: Option<String>,
	/// Where a file the install replaced is kept, below the install folder (`O` in the receipt).
	pub backup: Option<String>,
	/// A retro file's name in the compiled project (`SOUND\ADLIB.DRV`, `%WINDIR%\FIZZ.SCR`), which is
	/// how a disk map names where it is installed.
	pub dest: Option<String>,
	/// A script's `on_commit` added it.
	pub from_script: bool,
	pub change: Option<TreeChange>,
	/// The disks it ships on (retro targets, when the project has media).
	pub disks: Vec<TreeDiskLink>,
	/// Its size is a stand-in the dry run's own sample writes (the uninstaller the install keeps),
	/// not the size a build produces.
	#[serde(default)]
	pub estimate: bool,
}

/// One root of the tree, by its placeholder.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TreeRoot {
	/// `{install}`, `{start_menu}`, `{desktop}`, `{startup}`, `{windows}`, `{system}`, `{user_data}`,
	/// `{system_data}`, or `(other)` for a path with no placeholder.
	pub placeholder: String,
	/// What it is on the sample machine, such as `C:\FIZZ`.
	pub sample: String,
	#[ts(type = "number")]
	pub bytes: u64,
	pub unknown: u32,
	pub entries: Vec<TreeEntry>,
}

#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TreeRegKind {
	Shortcut,
	FileType,
	UrlScheme,
	Registry,
	Path,
	Service,
	UninstallPre,
	Ini,
	Json,
	File,
	Group,
	Register,
	Prerequisite,
	Wrapper,
	Receipt,
}

/// The reason the retro build leaves out an operation the engine plans.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreeDropped {
	/// The check's code, or [`NOT_COMPILED`].
	pub code: String,
	/// The whole row is left out; false when only its arguments are.
	pub whole: bool,
	pub reason: String,
}

/// Something the install registers: a shortcut, a file type, a registry value, a program to run
/// before an uninstall, and the receipt the uninstall reads.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TreeRegistration {
	pub kind: TreeRegKind,
	pub label: String,
	pub detail: String,
	/// Where a shortcut goes, as the placeholder or the Program Manager group.
	pub place: Option<String>,
	pub component: Option<String>,
	pub dropped: Option<TreeDropped>,
	pub from_script: bool,
	pub change: Option<TreeChange>,
}

#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TreeTotals {
	pub files: u32,
	pub folders: u32,
	/// The bytes of the staged files.
	#[ts(type = "number")]
	pub bytes: u64,
	/// Files that are not staged, so not in `bytes`.
	pub unknown: u32,
	/// The free space the sample machine has.
	#[ts(type = "number")]
	pub free_sample: u64,
	/// `bytes` fits in the free space (the unknown files may not).
	pub fits: bool,
	pub registrations: u32,
	/// Operations the retro build leaves out.
	pub dropped: u32,
}

/// What lands where for one target and one choice of components.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InstallTree {
	/// The `os-arch:renderer` target.
	pub target: String,
	pub renderer: String,
	pub product: String,
	pub source: TreeSource,
	pub components: Vec<TreeComponent>,
	pub roots: Vec<TreeRoot>,
	pub registrations: Vec<TreeRegistration>,
	pub totals: TreeTotals,
	/// What the compiler or the plan said that the person should know.
	pub notes: Vec<String>,
	/// The tree was compared with another choice of components, so rows carry `change`.
	pub compared: bool,
}

/// A stand-in for a payload file that is not staged.
struct StandIn {
	/// The made-up path in the payload.
	path: String,
	/// What the component's rule asked for.
	pattern: String,
}

/// A payload with empty files added where a rule's pattern matches nothing.
struct StandInPayload {
	inner: DirPayload,
	made: Vec<StandIn>,
}

impl StandInPayload {
	fn is_standin(&self, path: &str) -> bool {
		self.made.iter().any(|s| s.path == path)
	}
}

impl Payload for StandInPayload {
	fn list(&self) -> Vec<String> {
		let mut files = self.inner.list();
		files.extend(self.made.iter().map(|s| s.path.clone()));
		files.sort();
		files
	}

	fn read(&self, path: &str) -> li_engine::Result<Vec<u8>> {
		if self.is_standin(path) {
			Ok(Vec::new())
		} else {
			self.inner.read(path)
		}
	}

	fn size(&self, path: &str) -> Option<u64> {
		if self.is_standin(path) {
			None
		} else {
			self.inner.size(path)
		}
	}

	fn executable(&self, path: &str) -> bool {
		!self.is_standin(path) && self.inner.executable(path)
	}
}

/// The path of the empty file that stands for a pattern: the pattern with each wildcard a letter
/// (`FIZZ*` is `FIZZX`, `dist/levels/*` is `dist/levels/X`), a name that is valid on every runtime.
fn standin_path(pattern: &str) -> String {
	let named = pattern.replace(['*', '?'], "X");
	match named.strip_suffix('/') {
		Some(dir) => format!("{dir}/X"),
		None => named,
	}
}

/// Everything the engine says about a target and a choice of components.
struct Intent {
	eng: li_engine::Project,
	target: Target,
	selected: Vec<String>,
	payload: StandInPayload,
	plan: Plan,
	/// The plan without the scripts' `on_commit` additions.
	base: Plan,
	notes: Vec<String>,
	install_sample: String,
}

fn backend(e: impl ToString) -> StudioError {
	StudioError::new(ErrorKind::Backend, e.to_string())
}

fn sim_for(target: &Target) -> SimMachine {
	SimMachine::for_target(&target.id)
}

fn intent(
	root: &Path,
	target_id: &str,
	components: Option<&[String]>,
) -> Result<Intent, StudioError> {
	let root = root.canonicalize().unwrap_or_else(|_| root.to_owned());
	let eng = li_engine::Project::load_installer_dir(&root).map_err(backend)?;
	let target = find_target(&eng, target_id)?.clone();
	let selected = select_components(&eng, &target.id, components)
		.map_err(|e| StudioError::invalid("components", e))?;
	let inner = DirPayload::new(&eng.dir).map_err(backend)?;
	// A rule that matches nothing is stood in by an empty file so the plan can be made. Every
	// component that applies is covered, not only the ticked ones: the retro compiler reads them all.
	let mut made: Vec<StandIn> = Vec::new();
	for c in eng
		.components
		.components
		.iter()
		.filter(|c| c.applies_to(&target.id))
	{
		for rule in &c.files {
			let pattern = rule.from.replace("{target}", &target.id);
			if expand_sources(&inner, &pattern).is_empty()
				&& !made.iter().any(|m| m.pattern == pattern)
			{
				made.push(StandIn {
					path: standin_path(&pattern),
					pattern,
				});
			}
		}
	}
	let payload = StandInPayload { inner, made };
	let sim = sim_for(&target);
	let slug = slug_of(&eng);
	let install_sample = display_path(&target, &slug);
	let version = eng.literal_version().unwrap_or("0.0.0").to_owned();
	let mut notes = Vec::new();
	let scripts = match ProjectScripts::load(
		&eng,
		script_env(&target, Path::new(&install_sample), &version),
		sim.script_fs(),
	) {
		Ok(s) => Some(s),
		Err(e) => {
			notes.push(format!(
				"scripts did not load, so their additions are not shown: {e}"
			));
			None
		}
	};
	let scope = eng.installer.defaults.scope;
	let plan = build_plan_scoped(
		&eng,
		&payload,
		&target.id,
		&selected,
		scripts.as_ref(),
		scope,
	)
	.map_err(backend)?;
	let base =
		build_plan_scoped(&eng, &payload, &target.id, &selected, None, scope).map_err(backend)?;
	Ok(Intent {
		eng,
		target,
		selected,
		payload,
		plan,
		base,
		notes,
		install_sample,
	})
}

/// `{install}/SOUND/A.DRV` as (`{install}`, `SOUND/A.DRV`).
fn split_root(path: &str) -> (String, String) {
	if let Some(rest) = path.strip_prefix('{')
		&& let Some((name, tail)) = rest.split_once('}')
	{
		return (
			format!("{{{name}}}"),
			tail.trim_start_matches('/').to_owned(),
		);
	}
	("(other)".to_owned(), path.to_owned())
}

/// A place as a placeholder: `start_menu` and `{start_menu}` both give `{start_menu}`.
fn place_name(place: &str) -> String {
	format!("{{{}}}", place.trim_matches(['{', '}']))
}

const ROOT_ORDER: [&str; 8] = [
	"{install}",
	"{start_menu}",
	"{desktop}",
	"{startup}",
	"{windows}",
	"{system}",
	"{user_data}",
	"{system_data}",
];

/// The files and shortcuts that each component's rules produce, by what they are keyed on.
#[derive(Default)]
struct Owners {
	files: HashMap<String, String>,
	shortcuts: HashMap<(String, String), String>,
	file_types: HashMap<String, String>,
	schemes: HashMap<String, String>,
	paths: HashMap<String, String>,
}

fn owners_of(i: &Intent) -> Owners {
	let mut o = Owners::default();
	for id in &i.selected {
		let Some(c) = i.eng.component(id) else {
			continue;
		};
		for rule in &c.files {
			let pattern = rule.from.replace("{target}", &i.target.id);
			for (src, _) in expand_sources(&i.payload, &pattern) {
				o.files.entry(src).or_insert_with(|| c.id.clone());
			}
		}
		for s in &c.shortcut {
			o.shortcuts
				.entry((s.name.clone(), s.target.clone()))
				.or_insert_with(|| c.id.clone());
		}
		for f in &c.file_types {
			o.file_types
				.entry(f.extension.clone())
				.or_insert_with(|| c.id.clone());
		}
		for s in &c.url_schemes {
			o.schemes.entry(s.clone()).or_insert_with(|| c.id.clone());
		}
		for p in &c.path {
			o.paths.entry(p.clone()).or_insert_with(|| c.id.clone());
		}
	}
	o
}

/// What each component's rules match: files, staged bytes and files not staged.
fn component_sizes(i: &Intent, c: &Component) -> (u32, u64, u32) {
	let (mut files, mut bytes, mut unknown) = (0u32, 0u64, 0u32);
	for rule in &c.files {
		let pattern = rule.from.replace("{target}", &i.target.id);
		for (src, _) in expand_sources(&i.payload, &pattern) {
			files += 1;
			match i.payload.size(&src) {
				Some(n) => bytes += n,
				None => unknown += 1,
			}
		}
	}
	(files, bytes, unknown)
}

fn tree_components(i: &Intent) -> Vec<TreeComponent> {
	i.eng
		.components
		.components
		.iter()
		.filter(|c| c.applies_to(&i.target.id))
		.map(|c| {
			let (files, bytes, unknown) = component_sizes(i, c);
			TreeComponent {
				id: c.id.clone(),
				name: c.name.clone(),
				required: c.required,
				on: i.selected.contains(&c.id),
				default_on: c.on_by_default(),
				files,
				bytes,
				unknown,
			}
		})
		.collect()
}

/// An operation of `plan` that the scripts added: the base plan has no match for it.
fn script_added(plan: &Plan, base: &Plan) -> Vec<bool> {
	let mut left: Vec<&Operation> = base.ops.iter().collect();
	plan.ops
		.iter()
		.map(|op| match left.iter().position(|b| same_plan(b, op)) {
			Some(at) => {
				left.remove(at);
				false
			}
			None => true,
		})
		.collect()
}

fn registration(
	kind: TreeRegKind,
	label: impl Into<String>,
	detail: impl Into<String>,
	place: Option<String>,
	component: Option<String>,
	from_script: bool,
) -> TreeRegistration {
	TreeRegistration {
		kind,
		label: label.into(),
		detail: detail.into(),
		place,
		component,
		dropped: None,
		from_script,
		change: None,
	}
}

/// The registrations an operation of the plan is, or none for a file or folder.
fn registration_of(op: &Operation, o: &Owners, from_script: bool) -> Option<TreeRegistration> {
	use Operation as Op;
	Some(match op {
		Op::Mkdir { .. } | Op::Copy { .. } => return None,
		Op::WriteFile { path, .. } => {
			registration(TreeRegKind::File, path, "", None, None, from_script)
		}
		Op::WriteIni {
			path,
			section,
			key,
			value,
		} => registration(
			TreeRegKind::Ini,
			path,
			format!("[{section}] {key} = {value}"),
			None,
			None,
			from_script,
		),
		Op::WriteJson {
			path,
			pointer,
			value,
		} => registration(
			TreeRegKind::Json,
			path,
			format!("{pointer} = {value}"),
			None,
			None,
			from_script,
		),
		Op::Shortcut {
			name,
			target,
			place,
			args,
			..
		} => registration(
			TreeRegKind::Shortcut,
			name,
			match args {
				Some(a) => format!("{target} {a}"),
				None => target.clone(),
			},
			Some(place_name(place)),
			o.shortcuts.get(&(name.clone(), target.clone())).cloned(),
			from_script,
		),
		Op::FileType {
			extension,
			name,
			open_with,
		} => registration(
			TreeRegKind::FileType,
			extension,
			match open_with {
				Some(w) => format!("{name} · {w}"),
				None => name.clone(),
			},
			None,
			o.file_types.get(extension).cloned(),
			from_script,
		),
		Op::UrlScheme { scheme, open_with } => registration(
			TreeRegKind::UrlScheme,
			format!("{scheme}:"),
			open_with,
			None,
			o.schemes.get(scheme).cloned(),
			from_script,
		),
		Op::RegistrySet { key, name, value } => registration(
			TreeRegKind::Registry,
			format!("{key}\\{name}"),
			value,
			None,
			None,
			from_script,
		),
		Op::PathAdd { entry } => registration(
			TreeRegKind::Path,
			entry,
			"",
			None,
			o.paths.get(entry).cloned(),
			from_script,
		),
		Op::ServiceInstall { name, command } => {
			registration(TreeRegKind::Service, name, command, None, None, from_script)
		}
		Op::OsRegister {
			product,
			version,
			hive,
			..
		} => registration(
			TreeRegKind::Register,
			product,
			match hive {
				Some(hive) => format!("Installed apps ({hive})"),
				None => version.clone(),
			},
			None,
			None,
			from_script,
		),
		Op::PrereqWebview2 { mode, .. } => registration(
			TreeRegKind::Prerequisite,
			"WebView2",
			format!("{mode:?}"),
			None,
			None,
			from_script,
		),
		Op::TauriWrap { installer, .. } => {
			registration(TreeRegKind::Wrapper, installer, "", None, None, from_script)
		}
		Op::UninstallPre { run, args, .. } => registration(
			TreeRegKind::UninstallPre,
			run,
			args,
			None,
			None,
			from_script,
		),
		Op::ReceiptWrite { path } => {
			registration(TreeRegKind::Receipt, path, "", None, None, from_script)
		}
	})
}

/// The tree as the engine's plan lays it out, for a modern target.
fn modern(i: &Intent) -> (Vec<TreeRoot>, Vec<TreeRegistration>) {
	let o = owners_of(i);
	let added = script_added(&i.plan, &i.base);
	let mut by_root: BTreeMap<String, Vec<TreeEntry>> = BTreeMap::new();
	let mut registrations = Vec::new();
	for (op, from_script) in i.plan.ops.iter().zip(added) {
		match op {
			Operation::Mkdir { path } => {
				let (root, rel) = split_root(path);
				if !rel.is_empty() {
					by_root.entry(root).or_default().push(TreeEntry {
						path: rel,
						kind: TreeEntryKind::Folder,
						size: None,
						staged: true,
						component: None,
						source: None,
						backup: None,
						dest: None,
						from_script,
						change: None,
						disks: Vec::new(),
						estimate: false,
					});
				} else {
					by_root.entry(root).or_default();
				}
			}
			Operation::Copy { from, to, .. } => {
				let (root, rel) = split_root(to);
				let standin = i.payload.made.iter().find(|m| &m.path == from);
				by_root.entry(root).or_default().push(TreeEntry {
					path: rel,
					kind: TreeEntryKind::File,
					size: if standin.is_some() {
						None
					} else {
						i.payload.size(from)
					},
					staged: standin.is_none(),
					component: o.files.get(from).cloned(),
					source: Some(standin.map_or_else(|| from.clone(), |m| m.pattern.clone())),
					backup: None,
					dest: None,
					from_script,
					change: None,
					disks: Vec::new(),
					estimate: false,
				});
			}
			Operation::WriteFile { path, contents } => {
				let (root, rel) = split_root(path);
				by_root.entry(root).or_default().push(TreeEntry {
					path: rel,
					kind: TreeEntryKind::File,
					size: Some(contents.len() as u64),
					staged: true,
					component: None,
					source: None,
					backup: None,
					dest: None,
					from_script,
					change: None,
					disks: Vec::new(),
					estimate: false,
				});
			}
			other => {
				if let Some(r) = registration_of(other, &o, from_script) {
					registrations.push(r);
				}
			}
		}
	}
	by_root.entry("{install}".to_owned()).or_default();
	let sim = sim_for(&i.target);
	let resolver = li_engine::Resolver::new(Path::new(&i.install_sample), sim.dirs());
	let roots = finish_roots(by_root, |name| {
		if name == "{install}" {
			return i.install_sample.clone();
		}
		resolver
			.resolve(name)
			.map(|p| p.to_string_lossy().into_owned())
			.unwrap_or_default()
	});
	(roots, registrations)
}

fn sort_key(path: &str) -> Vec<String> {
	path.split('/').map(str::to_lowercase).collect()
}

/// Orders the roots, sorts and totals each.
fn finish_roots(
	mut by_root: BTreeMap<String, Vec<TreeEntry>>,
	sample: impl Fn(&str) -> String,
) -> Vec<TreeRoot> {
	let mut names: Vec<String> = ROOT_ORDER
		.iter()
		.filter(|n| by_root.contains_key(**n))
		.map(|n| (*n).to_owned())
		.collect();
	names.extend(
		by_root
			.keys()
			.filter(|k| !ROOT_ORDER.contains(&k.as_str()))
			.cloned(),
	);
	names
		.into_iter()
		.map(|name| {
			let mut entries = by_root.remove(&name).unwrap_or_default();
			entries.sort_by_key(|e| sort_key(&e.path));
			entries.dedup_by(|a, b| a.path == b.path && a.kind == b.kind);
			let files = || entries.iter().filter(|e| e.kind == TreeEntryKind::File);
			let bytes = files().filter_map(|e| e.size).sum();
			let unknown = files().filter(|e| !e.staged).count() as u32;
			TreeRoot {
				sample: sample(&name),
				placeholder: name,
				bytes,
				unknown,
				entries,
			}
		})
		.collect()
}

// ---- Retro targets ----

/// The folders a Windows machine of the host run has, as DOS paths.
const WINDOWS_DIR: &str = "C:\\WINDOWS";
const SYSTEM_DIR: &str = "C:\\WINDOWS\\SYSTEM";
const PROGRAMS_DIR: &str = "C:\\WINDOWS\\Start Menu\\Programs";
const STARTUP_DIR: &str = "C:\\WINDOWS\\Start Menu\\Programs\\StartUp";

/// The destination the compiler gives a file the plan copies to `to`, as the compiled project
/// names it.
fn retro_dest(to: &str, flavour: Flavour) -> Option<String> {
	match rooted_rel(to, flavour) {
		Ok(Some(rooted)) => Some(rooted),
		Ok(None) => match flavour {
			Flavour::Dos | Flavour::Win16 => dos_rel(to).ok(),
			Flavour::Win32 => win_rel(to).ok(),
		},
		Err(_) => None,
	}
}

/// A compiled destination as the full DOS path the receipt records for it.
fn full_path(dest: &str, install_dir: &str) -> String {
	if let Some(rest) = dest.strip_prefix("%WINDIR%\\") {
		format!("{WINDOWS_DIR}\\{rest}")
	} else if let Some(rest) = dest.strip_prefix("%SYSDIR%\\") {
		format!("{SYSTEM_DIR}\\{rest}")
	} else {
		format!("{install_dir}\\{dest}")
	}
}

/// A full DOS path as (root, path below it with `/`).
fn classify(path: &str, install_dir: &str) -> (String, String) {
	let upper = path.to_ascii_uppercase();
	let below = |dir: &str| -> Option<String> {
		let prefix = format!("{}\\", dir.to_ascii_uppercase());
		upper
			.starts_with(&prefix)
			.then(|| path[prefix.len()..].replace('\\', "/"))
	};
	for (dir, name) in [
		(install_dir, "{install}"),
		(STARTUP_DIR, "{startup}"),
		(PROGRAMS_DIR, "{start_menu}"),
		(SYSTEM_DIR, "{system}"),
		(WINDOWS_DIR, "{windows}"),
	] {
		if let Some(rest) = below(dir) {
			return (name.to_owned(), rest);
		}
	}
	("(other)".to_owned(), path.replace('\\', "/"))
}

/// A temporary folder on disk (under the cache), so a large payload never fills the RAM disk.
fn scratch(prefix: &str) -> Result<tempfile::TempDir, StudioError> {
	let base = std::env::var_os("XDG_CACHE_HOME")
		.map(PathBuf::from)
		.or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
		.map(|b| b.join("liminal-installer").join("install-tree"));
	let made = base.as_ref().and_then(|b| {
		fs::create_dir_all(b).ok()?;
		tempfile::Builder::new().prefix(prefix).tempdir_in(b).ok()
	});
	match made {
		Some(d) => Ok(d),
		None => tempfile::Builder::new()
			.prefix(prefix)
			.tempdir()
			.map_err(|e| StudioError::io("temporary folder", e)),
	}
}

/// Copies the project's folder with the payload's big files left empty and an empty file where a
/// pattern matches nothing, so the compiler can run without the bytes.
fn mirror(src: &Path, made: &[StandIn]) -> Result<tempfile::TempDir, StudioError> {
	fn walk(from: &Path, to: &Path) -> std::io::Result<()> {
		fs::create_dir_all(to)?;
		for e in fs::read_dir(from)? {
			let e = e?;
			let kind = e.file_type()?;
			let target = to.join(e.file_name());
			if kind.is_dir() {
				walk(&e.path(), &target)?;
			} else if kind.is_file() {
				if e.metadata()?.len() <= 4 * 1024 * 1024 {
					fs::copy(e.path(), &target)?;
				} else {
					fs::File::create(&target)?;
				}
			}
		}
		Ok(())
	}
	let dir = scratch("mirror-")?;
	let out = dir.path().join("installer");
	walk(src, &out).map_err(|e| StudioError::io(src, e))?;
	for m in made {
		let file = out.join(&m.path);
		if let Some(parent) = file.parent() {
			fs::create_dir_all(parent).map_err(|e| StudioError::io(parent, e))?;
		}
		fs::write(&file, b"").map_err(|e| StudioError::io(&file, e))?;
	}
	Ok(dir)
}

/// What the real install did, read back from its receipt and the machine.
struct Installed {
	receipt: Receipt,
	/// Program Manager items made: group, name, command.
	groups: Vec<(String, String, String)>,
	/// The size of each file the install wrote, by its full DOS path (upper case).
	written: HashMap<String, u64>,
	ops: Vec<li_retro::model::Op>,
	files: Vec<(String, String)>,
	component_ids: Vec<String>,
	file_components: Vec<u16>,
}

/// Installs the compiled project of `target` on a host machine in a fresh folder and reads the
/// receipt back. `existing` are files (full DOS paths, for example `C:\WINDOWS\FIZZ.SCR`) that
/// the machine already holds, which the install must back up.
fn run_install(
	i: &Intent,
	flavour: Flavour,
	existing: &[String],
) -> Result<Installed, StudioError> {
	let known: u64 = i
		.plan
		.ops
		.iter()
		.filter_map(|op| match op {
			Operation::Copy { from, .. } => i.payload.size(from),
			_ => None,
		})
		.sum();
	let keep;
	let (compile_root, _mirror): (PathBuf, Option<tempfile::TempDir>) =
		if !i.payload.made.is_empty() || known > MIRROR_LIMIT {
			keep = mirror(&i.eng.dir, &i.payload.made)?;
			(keep.path().join("installer"), None)
		} else {
			(i.eng.dir.clone(), None)
		};
	let ct = compile_target(&compile_root, &i.target.full_id())?;
	let lpk = ct.compiled.lpk().map_err(backend)?;
	let scratch_root = scratch("install-")?;
	let mut p = HostPlatform::new(scratch_root.path(), lpk);
	p.capacity = FREE_SAMPLE;
	match flavour {
		Flavour::Dos => {}
		Flavour::Win16 => {
			p.program_manager = true;
			p.with_windows();
		}
		Flavour::Win32 => {
			p.native = true;
			p.with_windows();
		}
	}
	if flavour == Flavour::Win16 || flavour == Flavour::Win32 {
		for path in existing {
			let at = p.host(path);
			if let Some(parent) = at.parent() {
				let _ = fs::create_dir_all(parent);
			}
			let _ = fs::write(&at, b"before");
		}
	}
	let dir = ct
		.compiled
		.project
		.default_dir
		.replace("%PROGRAMFILES%", "C:\\Program Files");
	let mut pack = Pack::open(&mut p).map_err(backend)?;
	install(
		&mut p,
		&ct.compiled.project,
		&mut pack,
		&dir,
		&i.selected,
		&Values::default(),
		&mut |_, _| true,
	)
	.map_err(backend)?;
	let receipt_path = p.host(&format!("{dir}\\{RECEIPT}"));
	let text = fs::read_to_string(&receipt_path).map_err(|e| StudioError::io(&receipt_path, e))?;
	let receipt = Receipt::parse(&text).map_err(backend)?;
	let mut written = HashMap::new();
	for (name, _, _) in &receipt.files {
		let full = if name.contains(':') {
			name.clone()
		} else {
			format!("{}\\{name}", receipt.dir)
		};
		if let Ok(m) = fs::metadata(p.host(&full)) {
			written.insert(full.to_ascii_uppercase(), m.len());
		}
	}
	for x in receipt.extras.iter().chain(&receipt.others) {
		let full = format!("{}\\{x}", receipt.dir);
		if let Ok(m) = fs::metadata(p.host(&full)) {
			written.insert(full.to_ascii_uppercase(), m.len());
		}
	}
	for full in &receipt.shortcuts {
		if let Ok(m) = fs::metadata(p.host(full)) {
			written.insert(full.to_ascii_uppercase(), m.len());
		}
	}
	Ok(Installed {
		groups: p.groups.clone(),
		receipt,
		written,
		ops: ct.compiled.project.ops.clone(),
		files: ct
			.compiled
			.project
			.files
			.iter()
			.map(|f| (f.dest.clone(), f.stored.clone()))
			.collect(),
		component_ids: ct
			.compiled
			.project
			.components
			.iter()
			.map(|c| c.id.clone())
			.collect(),
		file_components: ct
			.compiled
			.project
			.files
			.iter()
			.map(|f| f.component)
			.collect(),
	})
}

/// The tree of a retro target, from the real install.
fn retro(
	i: &Intent,
	flavour: Flavour,
	existing: &[String],
) -> Result<(Vec<TreeRoot>, Vec<TreeRegistration>), StudioError> {
	let installed = run_install(i, flavour, existing)?;
	let r = &installed.receipt;
	let install_dir = r.dir.clone();
	let o = owners_of(i);
	// The source of each file the plan copies, by the destination the compiler gives it.
	let mut sources: HashMap<String, String> = HashMap::new();
	for op in &i.plan.ops {
		if let Operation::Copy { from, to, .. } = op
			&& let Some(dest) = retro_dest(to, flavour)
		{
			sources.insert(dest.to_ascii_lowercase(), from.clone());
		}
	}
	let mut by_root: BTreeMap<String, Vec<TreeEntry>> = BTreeMap::new();
	by_root.entry("{install}".to_owned()).or_default();
	for d in &r.dirs {
		let full = if d.contains(':') {
			d.clone()
		} else {
			format!("{install_dir}\\{d}")
		};
		let (root, rel) = classify(&full, &install_dir);
		// A folder of the machine itself (`C:\Program Files`) is not the install's.
		if !rel.is_empty() && rel != "." && root != "(other)" {
			by_root.entry(root).or_default().push(TreeEntry {
				path: rel.trim_start_matches("./").to_owned(),
				kind: TreeEntryKind::Folder,
				size: None,
				staged: true,
				component: None,
				source: None,
				backup: None,
				dest: None,
				from_script: false,
				change: None,
				disks: Vec::new(),
				estimate: false,
			});
		}
	}
	for (name, _, _) in &r.files {
		let full = if name.contains(':') {
			name.clone()
		} else {
			format!("{install_dir}\\{name}")
		};
		let at = installed
			.files
			.iter()
			.position(|(dest, _)| full_path(dest, &install_dir).eq_ignore_ascii_case(&full));
		let dest = at.map(|n| installed.files[n].0.clone());
		let source = dest
			.as_ref()
			.and_then(|d| sources.get(&d.to_ascii_lowercase()))
			.cloned();
		let standin = source
			.as_ref()
			.and_then(|s| i.payload.made.iter().find(|m| &m.path == s));
		let component = at
			.and_then(|n| installed.file_components.get(n))
			.and_then(|c| installed.component_ids.get(usize::from(*c)))
			.cloned();
		let (root, mut rel) = classify(&full, &install_dir);
		if let Some(m) = standin {
			// The row says what the rule matches, not the stand-in's made-up name.
			let shown = m.pattern.rsplit('/').next().unwrap_or(&m.pattern);
			rel = match rel.rsplit_once('/') {
				Some((dir, _)) => format!("{dir}/{shown}"),
				None => shown.to_owned(),
			};
		}
		let backup = r
			.overwritten
			.iter()
			.find(|(orig, _)| orig.eq_ignore_ascii_case(&full))
			.map(|(_, b)| b.replace('\\', "/"));
		by_root.entry(root).or_default().push(TreeEntry {
			path: rel,
			kind: TreeEntryKind::File,
			size: match (&source, standin) {
				(_, Some(_)) => None,
				(Some(s), None) => i.payload.size(s),
				(None, None) => installed.written.get(&full.to_ascii_uppercase()).copied(),
			},
			staged: standin.is_none(),
			component,
			source: source.map(|s| standin.map_or(s, |m| m.pattern.clone())),
			backup,
			dest,
			from_script: false,
			change: None,
			disks: Vec::new(),
			estimate: false,
		});
	}
	for x in &r.extras {
		let full = format!("{install_dir}\\{x}");
		let (root, rel) = classify(&full, &install_dir);
		by_root.entry(root).or_default().push(TreeEntry {
			path: rel,
			kind: TreeEntryKind::File,
			size: installed.written.get(&full.to_ascii_uppercase()).copied(),
			staged: true,
			component: None,
			source: None,
			backup: None,
			dest: None,
			from_script: false,
			change: None,
			disks: Vec::new(),
			estimate: true,
		});
	}
	// The launchers (`B`) and INI files (`I`) the install wrote below the install folder, and the
	// shortcut files (`S`) it made.
	let written_files = r
		.others
		.iter()
		.map(|o| format!("{install_dir}\\{o}"))
		.chain(r.shortcuts.iter().cloned());
	for full in written_files {
		let (root, rel) = classify(&full, &install_dir);
		by_root.entry(root).or_default().push(TreeEntry {
			path: rel,
			kind: TreeEntryKind::File,
			size: installed.written.get(&full.to_ascii_uppercase()).copied(),
			staged: true,
			component: None,
			source: None,
			backup: None,
			dest: None,
			from_script: false,
			change: None,
			disks: Vec::new(),
			estimate: false,
		});
	}
	let registrations = retro_registrations(i, flavour, &installed, &o);
	let sample = |name: &str| match name {
		"{install}" => install_dir.clone(),
		"{windows}" => WINDOWS_DIR.to_owned(),
		"{system}" => SYSTEM_DIR.to_owned(),
		"{start_menu}" => {
			if flavour == Flavour::Win32 {
				PROGRAMS_DIR.to_owned()
			} else {
				String::new()
			}
		}
		"{startup}" => STARTUP_DIR.to_owned(),
		_ => String::new(),
	};
	let roots = finish_roots(by_root, sample);
	Ok((roots, registrations))
}

/// The registrations of a retro install: each operation the engine plans, kept or struck through,
/// and what the real install added beside it.
fn retro_registrations(
	i: &Intent,
	flavour: Flavour,
	installed: &Installed,
	o: &Owners,
) -> Vec<TreeRegistration> {
	use li_retro::model::Op as RetroOp;
	let r = &installed.receipt;
	let lacks_shell_extras = matches!(flavour, Flavour::Dos | Flavour::Win16);
	let added = script_added(&i.plan, &i.base);
	let mut out = Vec::new();
	for (op, from_script) in i.plan.ops.iter().zip(added) {
		match op {
			// A Windows runtime writes its own Add/Remove Programs key, listed after the plan's rows.
			Operation::Mkdir { .. }
			| Operation::Copy { .. }
			| Operation::ReceiptWrite { .. }
			| Operation::OsRegister { .. } => {}
			Operation::Shortcut {
				name,
				target,
				place,
				args,
				..
			} => {
				let mut row = registration_of(op, o, from_script).expect("a shortcut is one");
				let compiled = installed.ops.iter().find_map(|c| match c {
					RetroOp::Shortcut { name: n, batch, .. } if n == name => {
						Some((false, false, batch.clone()))
					}
					RetroOp::Link {
						name: n, startup, ..
					} if n == name => Some((true, *startup, String::new())),
					_ => None,
				});
				let startup = place.trim_matches(['{', '}']) == "startup";
				match compiled {
					None => {
						row.dropped = Some(if startup && lacks_shell_extras {
							TreeDropped {
								code: "startup-unsupported".into(),
								whole: true,
								reason: format!(
									"{} has no Startup folder, so the shortcut is left out of the build",
									flavour.name()
								),
							}
						} else {
							TreeDropped {
								code: NOT_COMPILED.into(),
								whole: true,
								reason: "the retro build does not make this shortcut".into(),
							}
						});
					}
					Some((is_link, startup_link, batch)) => {
						if args.as_deref().is_some_and(|a| !a.is_empty()) && !is_link {
							row.dropped = Some(TreeDropped {
								code: "shortcut-args-unsupported".into(),
								whole: false,
								reason: format!(
									"{}'s launcher takes no fixed command line, so the arguments are left out",
									flavour.name()
								),
							});
						}
						row.place = Some(if startup_link {
							"{startup}".to_owned()
						} else if flavour == Flavour::Win16 {
							match installed.groups.iter().find(|(_, n, _)| n == name) {
								Some((group, _, _)) => format!("Program Manager · {group}"),
								None => "Program Manager".to_owned(),
							}
						} else if flavour == Flavour::Dos {
							format!("launcher {{install}}/{}", batch.replace('\\', "/"))
						} else {
							"{start_menu}".to_owned()
						});
					}
				}
				let _ = target;
				out.push(row);
			}
			Operation::FileType {
				extension,
				name,
				open_with,
			} => {
				let mut row = registration_of(op, o, from_script).expect("a file type is one");
				let ext = extension.trim_start_matches('.').to_ascii_lowercase();
				if !r.file_types.iter().any(|t| t.ext == ext) {
					row.dropped = Some(TreeDropped {
						code: NOT_COMPILED.into(),
						whole: true,
						reason: "the retro build does not register this file type".into(),
					});
				} else if let Some(t) = r.file_types.iter().find(|t| t.ext == ext) {
					row.detail = format!(
						"{name} · {}{}",
						t.exe,
						t.previous
							.as_ref()
							.map_or(String::new(), |p| format!(" · was {p}"))
					);
					let _ = open_with;
				}
				out.push(row);
			}
			Operation::UninstallPre { run, args, .. } => {
				let mut row = registration_of(op, o, from_script).expect("an entry is one");
				let kept = installed
					.ops
					.iter()
					.any(|c| matches!(c, RetroOp::PreUninstall { .. }));
				if !kept {
					row.dropped = Some(if lacks_shell_extras {
						TreeDropped {
							code: "uninstall-pre-unsupported".into(),
							whole: true,
							reason: format!(
								"{}'s runtime cannot start a program, so the entry is left out of the build",
								flavour.name()
							),
						}
					} else {
						TreeDropped {
							code: NOT_COMPILED.into(),
							whole: true,
							reason: "the retro build does not carry this entry".into(),
						}
					});
				}
				let _ = (run, args);
				out.push(row);
			}
			other => {
				if let Some(mut row) = registration_of(other, o, from_script) {
					row.dropped = Some(TreeDropped {
						code: NOT_COMPILED.into(),
						whole: true,
						reason: "the retro runtimes do not make this registration".into(),
					});
					out.push(row);
				}
			}
		}
	}
	for key in &r.keys {
		out.push(registration(
			TreeRegKind::Registry,
			key,
			"Add/Remove Programs",
			None,
			None,
			false,
		));
	}
	for (group, name, command) in &installed.groups {
		if !out
			.iter()
			.any(|g| g.kind == TreeRegKind::Shortcut && &g.label == name)
		{
			out.push(registration(
				TreeRegKind::Group,
				name,
				command,
				Some(format!("Program Manager · {group}")),
				None,
				false,
			));
		}
	}
	out.push(registration(
		TreeRegKind::Receipt,
		RECEIPT,
		format!("{}\\{RECEIPT}", r.dir),
		None,
		None,
		false,
	));
	out
}

// ---- Totals, changes and links ----

fn totals(roots: &[TreeRoot], registrations: &[TreeRegistration]) -> TreeTotals {
	let live = |e: &&TreeEntry| e.change != Some(TreeChange::Removed);
	let mut t = TreeTotals {
		files: 0,
		folders: 0,
		bytes: 0,
		unknown: 0,
		free_sample: FREE_SAMPLE,
		fits: true,
		registrations: 0,
		dropped: 0,
	};
	for e in roots.iter().flat_map(|r| r.entries.iter()).filter(live) {
		match e.kind {
			TreeEntryKind::Folder => t.folders += 1,
			TreeEntryKind::File => {
				t.files += 1;
				match e.size {
					Some(n) if e.staged => t.bytes += n,
					_ => t.unknown += 1,
				}
			}
		}
	}
	for r in registrations
		.iter()
		.filter(|r| r.change != Some(TreeChange::Removed))
	{
		t.registrations += 1;
		if r.dropped.is_some() {
			t.dropped += 1;
		}
	}
	t.fits = t.bytes <= FREE_SAMPLE;
	t
}

/// Builds the tree of `target` for a choice of components. `existing` names files (full DOS
/// paths) the retro machine already holds in the Windows folder. No links to disks yet.
fn build(
	root: &Path,
	target: &str,
	components: Option<&[String]>,
	existing: &[String],
) -> Result<InstallTree, StudioError> {
	let i = intent(root, target, components)?;
	let flavour = flavour_of(&i.target.renderer);
	let (roots, registrations, source) = match flavour {
		Some(f) => {
			let (r, g) = retro(&i, f, existing)?;
			(r, g, TreeSource::Compiled)
		}
		None => {
			let (r, g) = modern(&i);
			(r, g, TreeSource::Plan)
		}
	};
	let components = tree_components(&i);
	let totals = totals(&roots, &registrations);
	Ok(InstallTree {
		target: i.target.full_id(),
		renderer: i.target.renderer.clone(),
		product: i.eng.installer.product.name.clone(),
		source,
		components,
		roots,
		registrations,
		totals,
		notes: i.notes.clone(),
		compared: false,
	})
}

/// Marks `tree` against `before`: rows only in `tree` are added, and rows only in `before` are
/// kept in the list as removed (and left out of the totals).
fn compare(mut tree: InstallTree, before: &InstallTree) -> InstallTree {
	let key = |root: &str, e: &TreeEntry| (root.to_owned(), e.path.clone(), e.kind);
	let had: std::collections::HashSet<_> = before
		.roots
		.iter()
		.flat_map(|r| r.entries.iter().map(|e| key(&r.placeholder, e)))
		.collect();
	let has: std::collections::HashSet<_> = tree
		.roots
		.iter()
		.flat_map(|r| r.entries.iter().map(|e| key(&r.placeholder, e)))
		.collect();
	for r in &mut tree.roots {
		for e in &mut r.entries {
			if !had.contains(&key(&r.placeholder, e)) {
				e.change = Some(TreeChange::Added);
			}
		}
	}
	for b in &before.roots {
		for e in b
			.entries
			.iter()
			.filter(|e| !has.contains(&key(&b.placeholder, e)))
		{
			let mut gone = e.clone();
			gone.change = Some(TreeChange::Removed);
			match tree
				.roots
				.iter_mut()
				.find(|r| r.placeholder == b.placeholder)
			{
				Some(r) => r.entries.push(gone),
				None => tree.roots.push(TreeRoot {
					placeholder: b.placeholder.clone(),
					sample: b.sample.clone(),
					bytes: 0,
					unknown: 0,
					entries: vec![gone],
				}),
			}
		}
	}
	for r in &mut tree.roots {
		r.entries.sort_by_key(|e| sort_key(&e.path));
	}
	let rk = |g: &TreeRegistration| (g.kind, g.label.clone(), g.detail.clone());
	let had: std::collections::HashSet<_> = before.registrations.iter().map(rk).collect();
	let has: std::collections::HashSet<_> = tree.registrations.iter().map(rk).collect();
	for g in &mut tree.registrations {
		if !had.contains(&rk(g)) {
			g.change = Some(TreeChange::Added);
		}
	}
	for g in before
		.registrations
		.iter()
		.filter(|g| !has.contains(&rk(g)))
	{
		let mut gone = g.clone();
		gone.change = Some(TreeChange::Removed);
		tree.registrations.push(gone);
	}
	tree.compared = true;
	tree.totals = totals(&tree.roots, &tree.registrations);
	tree
}

impl Studio {
	/// What lands where for `target` (its `os-arch:renderer` or short id) with `components` ticked
	/// (required ones are always on; `None` is the default choice). `against` is another choice to
	/// compare with: rows it lacks are marked added, rows only it has are listed as removed.
	/// Rows of a retro target name the disks they ship on when the project has media.
	pub fn install_tree(
		&self,
		target: &str,
		components: Option<&[String]>,
		against: Option<&[String]>,
	) -> Result<InstallTree, StudioError> {
		let root = self.with_project(|p| Ok(p.root.clone()))?;
		let mut tree = build(&root, target, components, &[])?;
		if let Some(other) = against {
			let before = build(&root, target, Some(other), &[])?;
			tree = compare(tree, &before);
		}
		self.attach_disks(&mut tree, &root, target)?;
		Ok(tree)
	}

	/// Names, on each file of a retro tree, the disks it ships on, from the media plans (the one
	/// planner, `li-media`). Nothing is planned a second time.
	fn attach_disks(
		&self,
		tree: &mut InstallTree,
		root: &Path,
		target: &str,
	) -> Result<(), StudioError> {
		if tree.source != TreeSource::Compiled {
			return Ok(());
		}
		let media = self.list_media()?;
		if media.is_empty() {
			return Ok(());
		}
		let eng = li_engine::Project::load_installer_dir(root).map_err(backend)?;
		let short = find_target(&eng, target)?.id.clone();
		let mut links: HashMap<String, Vec<TreeDiskLink>> = HashMap::new();
		for info in media
			.iter()
			.filter(|m| m.targets.iter().any(|t| t.target == short))
		{
			let Ok(plan) = self.media_plan(&info.id, None) else {
				continue;
			};
			for volume in &plan.volumes {
				for entry in &volume.root {
					collect_links(
						&plan.label,
						&info.id,
						volume.number,
						"",
						entry,
						&short,
						&mut links,
					);
				}
			}
		}
		for r in &mut tree.roots {
			for e in r.entries.iter_mut() {
				if let Some(found) = e
					.dest
					.as_ref()
					.and_then(|d| links.get(&d.to_ascii_lowercase()))
				{
					e.disks = found.clone();
				}
			}
		}
		Ok(())
	}
}

fn collect_links(
	label: &str,
	medium: &str,
	volume: u32,
	folder: &str,
	entry: &li_media::DiskEntry,
	target: &str,
	out: &mut HashMap<String, Vec<TreeDiskLink>>,
) {
	for p in &entry.entries {
		for d in p.dest.iter().filter(|d| d.target == target) {
			out.entry(d.path.to_ascii_lowercase())
				.or_default()
				.push(TreeDiskLink {
					medium: medium.to_owned(),
					label: label.to_owned(),
					volume,
					folder: folder.to_owned(),
					pack: entry.name.clone(),
					stored: p.stored.clone(),
				});
		}
	}
	let inside = if folder.is_empty() {
		entry.name.clone()
	} else {
		format!("{folder}/{}", entry.name)
	};
	for c in &entry.children {
		collect_links(label, medium, volume, &inside, c, target, out);
	}
}

// ---- The same tree as text, for `liminst preview --show tree` ----

fn thousands(n: u64) -> String {
	let digits = n.to_string();
	let mut out = String::new();
	for (at, c) in digits.chars().enumerate() {
		if at > 0 && (digits.len() - at).is_multiple_of(3) {
			out.push(',');
		}
		out.push(c);
	}
	out
}

fn mark(change: Option<TreeChange>) -> &'static str {
	match change {
		Some(TreeChange::Added) => "+ ",
		Some(TreeChange::Removed) => "- ",
		None => "  ",
	}
}

impl InstallTree {
	/// The tree as plain text: the golden format of the tests and what `liminst preview --show tree`
	/// prints. Struck-through operations are `~~text~~` with their code.
	pub fn to_text(&self) -> String {
		let mut out = String::new();
		out.push_str(&format!(
			"What lands where: {} on {}\n",
			self.product, self.target
		));
		out.push_str(match self.source {
			TreeSource::Plan => "From the engine's plan.\n",
			TreeSource::Compiled => {
				"From the real li-retro install of the compiled project, run on the host.\n"
			}
		});
		let comps: Vec<String> = self
			.components
			.iter()
			.map(|c| format!("{}{}", c.id, if c.on { "" } else { " (off)" }))
			.collect();
		out.push_str(&format!("Components: {}\n", comps.join(", ")));
		for r in &self.roots {
			out.push('\n');
			if r.sample.is_empty() {
				out.push_str(&format!("{}\n", r.placeholder));
			} else {
				out.push_str(&format!("{}  {}\n", r.placeholder, r.sample));
			}
			for e in &r.entries {
				let depth = e.path.matches('/').count();
				let name = e.path.rsplit('/').next().unwrap_or(&e.path);
				let mut line = format!(
					"{}{}{}",
					mark(e.change),
					"  ".repeat(depth + 1),
					if e.kind == TreeEntryKind::Folder {
						format!("{name}/")
					} else {
						name.to_owned()
					}
				);
				if e.kind == TreeEntryKind::File {
					line.push_str(&match (e.size, e.staged) {
						(_, false) => "  not staged".to_owned(),
						(Some(n), true) if e.estimate => {
							format!("  {} bytes (estimate)", thousands(n))
						}
						(Some(n), true) => format!("  {} bytes", thousands(n)),
						(None, true) => String::new(),
					});
					if let Some(c) = &e.component {
						line.push_str(&format!("  [{c}]"));
					}
					if e.from_script {
						line.push_str("  (added by a script)");
					}
					if let Some(b) = &e.backup {
						line.push_str(&format!("  (replaces a file, kept as {b})"));
					}
					for d in &e.disks {
						line.push_str(&format!(
							"  on {} disk {} in {}",
							d.medium, d.volume, d.pack
						));
					}
				}
				out.push_str(line.trim_end());
				out.push('\n');
			}
		}
		if !self.registrations.is_empty() {
			out.push_str("\nRegistrations\n");
			for g in &self.registrations {
				let kind = serde_json::to_value(g.kind)
					.ok()
					.and_then(|v| v.as_str().map(str::to_owned))
					.unwrap_or_default();
				let mut text = format!("{kind} {}", g.label);
				if !g.detail.is_empty() {
					text.push_str(&format!(" -> {}", g.detail));
				}
				if let Some(p) = &g.place {
					text.push_str(&format!(" in {p}"));
				}
				let mut line = match &g.dropped {
					Some(d) if d.whole => format!("{}~~{text}~~ [{}]", mark(g.change), d.code),
					Some(d) => format!("{}{text} (arguments dropped: {})", mark(g.change), d.code),
					None => format!("{}{text}", mark(g.change)),
				};
				if let Some(c) = &g.component {
					line.push_str(&format!("  [{c}]"));
				}
				if g.from_script {
					line.push_str("  (added by a script)");
				}
				out.push_str("  ");
				out.push_str(&line);
				out.push('\n');
			}
		}
		let t = &self.totals;
		out.push_str(&format!(
			"\nTotals: {} files, {} folders, {} bytes{}; {} registrations{}\n",
			t.files,
			t.folders,
			thousands(t.bytes),
			if t.unknown > 0 {
				format!(" known, {} not staged", t.unknown)
			} else {
				String::new()
			},
			t.registrations,
			if t.dropped > 0 {
				format!(", {} left out of the build", t.dropped)
			} else {
				String::new()
			},
		));
		out.push_str(&format!(
			"Free space on the sample machine: {} bytes{}\n",
			thousands(t.free_sample),
			if t.fits { "" } else { " (not enough)" }
		));
		for n in &self.notes {
			out.push_str(&format!("Note: {n}\n"));
		}
		out
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::studio::testutil::open_example;

	fn example(name: &str) -> PathBuf {
		Path::new(env!("CARGO_MANIFEST_DIR"))
			.join("../../examples")
			.join(name)
			.join("installer")
	}

	fn golden_path(name: &str) -> PathBuf {
		Path::new(env!("CARGO_MANIFEST_DIR"))
			.join("tests/install-tree")
			.join(format!("{name}.txt"))
	}

	fn check_golden(name: &str, text: &str) {
		let path = golden_path(name);
		if std::env::var_os("LI_UPDATE_GOLDEN").is_some() {
			fs::create_dir_all(path.parent().unwrap()).unwrap();
			fs::write(&path, text).unwrap();
		}
		let want = fs::read_to_string(&path).unwrap_or_default();
		assert_eq!(text, want, "{name}: run with LI_UPDATE_GOLDEN=1 to update");
	}

	fn text(root: &Path, target: &str) -> String {
		build(root, target, None, &[]).unwrap().to_text()
	}

	fn entry<'a>(t: &'a InstallTree, root: &str, path: &str) -> Option<&'a TreeEntry> {
		t.roots
			.iter()
			.find(|r| r.placeholder == root)?
			.entries
			.iter()
			.find(|e| e.path.eq_ignore_ascii_case(path))
	}

	fn row<'a>(t: &'a InstallTree, kind: TreeRegKind, label: &str) -> Option<&'a TreeRegistration> {
		t.registrations
			.iter()
			.find(|g| g.kind == kind && g.label == label)
	}

	/// Appends to a project file of a scratch copy.
	fn append(root: &Path, file: &str, more: &str) {
		let path = root.join(file);
		let mut body = fs::read_to_string(&path).unwrap();
		body.push_str(more);
		fs::write(path, body).unwrap();
	}

	/// The trees of Lieutenant Fizz on every target are the goldens.
	#[test]
	fn lt_fizz_trees_match_the_goldens() {
		let root = example("lt-fizz");
		for (target, name) in [
			("dos-x86", "dos-x86"),
			("win16-x86", "win16-x86"),
			("windows-x86", "windows-x86"),
			(
				"windows-x86_64:win32-classic",
				"windows-x86_64-win32-classic",
			),
			("windows-x86_64:web", "windows-x86_64-web"),
			("linux-x86_64", "linux-x86_64"),
		] {
			check_golden(name, &text(&root, target));
		}
	}

	#[test]
	fn a_modern_tree_is_the_engine_plan_with_sizes_from_the_sources() {
		let t = build(&example("lt-fizz"), "linux-x86_64", None, &[]).unwrap();
		assert_eq!(t.source, TreeSource::Plan);
		let levels = entry(&t, "{install}", "LEVELS/EP1.LVL").unwrap();
		assert_eq!(
			levels.size,
			Some(
				fs::metadata(example("lt-fizz").join("dist/levels/EP1.LVL"))
					.unwrap()
					.len()
			)
		);
		assert_eq!(levels.component.as_deref(), Some("levels"));
		assert!(row(&t, TreeRegKind::Shortcut, "Lieutenant Fizz").is_some());
		assert_eq!(t.totals.unknown, 0);
	}

	#[test]
	fn files_that_are_not_staged_are_unknown_never_estimated() {
		let (_d, _s, root) = open_example("lt-fizz");
		fs::remove_dir_all(root.join("dist")).unwrap();
		for target in ["linux-x86_64", "dos-x86", "win16-x86", "windows-x86"] {
			let t = build(&root, target, None, &[]).unwrap();
			let files: Vec<&TreeEntry> = t
				.roots
				.iter()
				.flat_map(|r| &r.entries)
				.filter(|e| e.kind == TreeEntryKind::File && e.component.is_some())
				.collect();
			assert!(!files.is_empty(), "{target}");
			assert!(
				files.iter().all(|e| !e.staged && e.size.is_none()),
				"{target}: {files:?}"
			);
			assert!(t.totals.unknown >= files.len() as u32, "{target}");
			assert!(
				t.to_text().contains("not staged"),
				"{target}: {}",
				t.to_text()
			);
			// A rule that matches many files is one row named by its pattern.
			if target == "dos-x86" {
				assert!(
					entry(&t, "{install}", "LEVELS/*").is_some(),
					"{}",
					t.to_text()
				);
			}
		}
		// A partly staged project: what is there has its size, what is not is unknown.
		let (_d, _s, root) = open_example("lt-fizz");
		fs::remove_dir_all(root.join("dist/levels")).unwrap();
		let t = build(&root, "dos-x86", None, &[]).unwrap();
		assert!(entry(&t, "{install}", "FIZZ.EXE").unwrap().staged);
		assert!(!entry(&t, "{install}", "LEVELS/*").unwrap().staged);
		assert_eq!(t.totals.unknown, 1, "{}", t.to_text());
	}

	#[test]
	fn the_uninstaller_a_retro_install_keeps_is_an_estimate() {
		let (_d, _s, root) = open_example("lt-fizz");
		let t = build(&root, "win16-x86", None, &[]).unwrap();
		let rows: Vec<_> = t
			.roots
			.iter()
			.flat_map(|r| &r.entries)
			.filter(|e| e.path.to_ascii_uppercase().starts_with("UNINST."))
			.collect();
		assert!(!rows.is_empty(), "{}", t.to_text());
		assert!(rows.iter().all(|e| e.estimate), "{rows:?}");
		// A file copied from the payload is the size it is, not an estimate.
		assert!(!entry(&t, "{install}", "FIZZ.EXE").unwrap().estimate);
	}

	const PRE: &str = r#"
[[uninstall.pre]]
run  = "{install}/STOP.EXE"
args = "/quit"
"#;

	/// A scratch Fizz whose game component has a Startup shortcut, one with arguments and an
	/// `uninstall.pre` entry, to see what each retro build drops.
	fn extras_project() -> (tempfile::TempDir, Studio, PathBuf) {
		let (d, s, root) = open_example("lt-fizz");
		append(
			&root,
			"components.toml",
			r#"
[[component]]
id       = "shell"
name     = "Shell extras"
required = true
files    = [{ from = "dist/levels/EP1.PAL", to = "{install}/EXTRA.PAL" }]
shortcut = [
	{ name = "Helper at login", target = "{install}/FIZZ.EXE", in = "startup", args = "/background" },
	{ name = "Stop helper", target = "{install}/FIZZ.EXE", in = "start_menu", args = "/quit" },
]
"#,
		);
		let installer = fs::read_to_string(root.join("installer.toml")).unwrap();
		fs::write(
			root.join("installer.toml"),
			format!("capabilities = [\"run\"]\n{installer}{PRE}"),
		)
		.unwrap();
		(d, s, root)
	}

	/// The check's own warnings for a target, by code.
	fn check_codes(root: &Path, target: &str) -> Vec<&'static str> {
		let eng = li_engine::Project::load_installer_dir(root).unwrap();
		let id = find_target(&eng, target).unwrap().id.clone();
		li_engine::check(&eng)
			.into_iter()
			.filter(|d| {
				d.message.contains(&format!("target `{id}`"))
					|| d.location == format!("target {id}")
			})
			.map(|d| d.code)
			.collect()
	}

	#[test]
	fn what_the_retro_build_drops_is_struck_through_with_the_checks_code() {
		let (_d, _s, root) = extras_project();
		for (target, startup, args, pre) in [
			("dos-x86", true, true, true),
			("win16-x86", true, true, true),
			("windows-x86", false, false, false),
		] {
			let t = build(&root, target, None, &[]).unwrap();
			let login = row(&t, TreeRegKind::Shortcut, "Helper at login").unwrap();
			let stop = row(&t, TreeRegKind::Shortcut, "Stop helper").unwrap();
			let program = row(&t, TreeRegKind::UninstallPre, "{install}/STOP.EXE").unwrap();
			assert_eq!(
				login.dropped.as_ref().map(|d| (d.code.as_str(), d.whole)),
				startup.then_some(("startup-unsupported", true)),
				"{target}"
			);
			assert_eq!(
				stop.dropped.as_ref().map(|d| (d.code.as_str(), d.whole)),
				args.then_some(("shortcut-args-unsupported", false)),
				"{target}"
			);
			assert_eq!(
				program.dropped.as_ref().map(|d| d.code.as_str()),
				pre.then_some("uninstall-pre-unsupported"),
				"{target}"
			);
			// Each code the tree shows is one the check reports for the same target.
			let codes = check_codes(&root, target);
			for d in t.registrations.iter().filter_map(|g| g.dropped.as_ref()) {
				assert!(codes.contains(&d.code.as_str()), "{target}: {codes:?}");
			}
			let text = t.to_text();
			assert_eq!(
				text.contains("~~shortcut Helper at login"),
				startup,
				"{text}"
			);
			assert_eq!(text.contains("[startup-unsupported]"), startup, "{text}");
		}
		// Windows 95 and later keep the Startup shortcut, in the Startup folder.
		let t = build(&root, "windows-x86", None, &[]).unwrap();
		assert_eq!(
			row(&t, TreeRegKind::Shortcut, "Helper at login")
				.unwrap()
				.place
				.as_deref(),
			Some("{startup}")
		);
		assert!(
			entry(&t, "{startup}", "Helper at login.lnk").is_some(),
			"{}",
			t.to_text()
		);
	}

	#[test]
	fn windows_folder_files_show_and_a_file_that_was_there_has_its_backup() {
		let root = example("lt-fizz");
		let on = vec!["screensaver".to_owned()];
		let t = build(&root, "windows-x86", Some(&on), &[]).unwrap();
		let scr = entry(&t, "{windows}", "FIZZ.SCR").expect("a {windows} file");
		assert_eq!(scr.component.as_deref(), Some("screensaver"));
		assert!(scr.backup.is_none());
		let t = build(
			&root,
			"windows-x86",
			Some(&on),
			&["C:\\WINDOWS\\FIZZ.SCR".to_owned()],
		)
		.unwrap();
		let scr = entry(&t, "{windows}", "FIZZ.SCR").unwrap();
		assert!(
			scr.backup.as_deref().is_some_and(|b| b.contains("BACKUP")),
			"{scr:?}"
		);
		assert!(t.to_text().contains("replaces a file"));
		// Windows 3.1 has the same folder, with 8.3 names.
		let t = build(&root, "win16-x86", Some(&on), &[]).unwrap();
		assert!(entry(&t, "{windows}", "FIZZ.SCR").is_some());
		// DOS has no Windows folder, so the build refuses and says so.
		let err = build(&root, "dos-x86", Some(&on), &[]);
		assert!(err.is_err() || entry(&err.unwrap(), "{windows}", "FIZZ.SCR").is_none());
	}

	#[test]
	fn file_types_and_program_manager_groups_are_listed() {
		let root = example("lt-fizz");
		let on = vec!["savegames".to_owned()];
		let t = build(&root, "win16-x86", Some(&on), &[]).unwrap();
		let ft = row(&t, TreeRegKind::FileType, ".fzs").expect("a file type");
		assert!(ft.dropped.is_none(), "{ft:?}");
		assert!(
			row(&t, TreeRegKind::Shortcut, "Lieutenant Fizz")
				.unwrap()
				.place
				.as_deref()
				.is_some_and(|p| p.starts_with("Program Manager")),
			"{}",
			t.to_text()
		);
	}

	#[test]
	fn a_component_toggle_marks_what_came_and_went() {
		let (_d, s, _root) = open_example("lt-fizz");
		let on = vec!["bonus".to_owned()];
		let t = s.install_tree("windows-x86", Some(&on), Some(&[])).unwrap();
		assert!(t.compared);
		assert_eq!(
			entry(&t, "{install}", "BONUS/BONUS1.LVL").unwrap().change,
			Some(TreeChange::Added)
		);
		assert_eq!(entry(&t, "{install}", "FIZZ.EXE").unwrap().change, None);
		// The other way round, the bonus level is listed as removed and not counted.
		let t = s.install_tree("windows-x86", Some(&[]), Some(&on)).unwrap();
		let gone = entry(&t, "{install}", "BONUS/BONUS1.LVL").unwrap();
		assert_eq!(gone.change, Some(TreeChange::Removed));
		let plain = s.install_tree("windows-x86", Some(&[]), None).unwrap();
		assert_eq!(t.totals.bytes, plain.totals.bytes);
		assert_eq!(t.totals.files, plain.totals.files);
	}

	#[test]
	fn a_required_component_cannot_be_turned_off_and_an_unknown_one_is_refused() {
		let (_d, s, _root) = open_example("lt-fizz");
		let t = s.install_tree("dos-x86", Some(&[]), None).unwrap();
		assert!(t.components.iter().find(|c| c.id == "game").unwrap().on);
		let err = s
			.install_tree("dos-x86", Some(&["nope".to_owned()]), None)
			.unwrap_err();
		assert_eq!(err.payload().kind, ErrorKind::InvalidInput);
		let err = s.install_tree("dos-x86:nope", None, None).unwrap_err();
		assert_eq!(err.payload().kind, ErrorKind::NotFound);
	}

	#[test]
	fn a_retro_tree_names_the_disks_its_files_ship_on() {
		let (d, s, root) = open_example("lt-fizz");
		append(
			&root,
			"installer.toml",
			r#"
[[media]]
id = "floppy"
kind = "floppy-1440"
label = "FIZZ"

[[media.target]]
target = "dos-x86"
dir = ""

[[media.target]]
target = "win16-x86"
dir = "WIN31"
"#,
		);
		s.open(d.path()).unwrap();
		let t = s.install_tree("win16-x86", None, None).unwrap();
		let exe = entry(&t, "{install}", "FIZZ.EXE").unwrap();
		assert_eq!(exe.disks.len(), 1, "{exe:?}");
		assert_eq!(exe.disks[0].medium, "floppy");
		assert_eq!(exe.disks[0].volume, 1);
		assert_eq!(exe.disks[0].folder, "WIN31");
		assert_eq!(exe.dest.as_deref(), Some("FIZZ.EXE"));
		assert!(exe.disks[0].pack.ends_with(".LPK"), "{exe:?}");
		assert!(t.to_text().contains("on floppy disk 1"));
		// A target that is on no medium has no links, and neither has a modern one.
		let t = s.install_tree("windows-x86", None, None).unwrap();
		assert!(
			t.roots
				.iter()
				.flat_map(|r| &r.entries)
				.all(|e| e.disks.is_empty())
		);
		let t = s.install_tree("linux-x86_64", None, None).unwrap();
		assert!(
			t.roots
				.iter()
				.flat_map(|r| &r.entries)
				.all(|e| e.disks.is_empty())
		);
	}

	#[test]
	fn the_run_leaves_the_project_unchanged() {
		let (_d, s, root) = open_example("lt-fizz");
		let before = fs::read_to_string(root.join("installer.toml")).unwrap();
		let history = s.history().entries.len();
		s.install_tree("win16-x86", None, None).unwrap();
		fs::remove_dir_all(root.join("dist")).unwrap();
		s.install_tree("dos-x86", None, None).unwrap();
		assert_eq!(
			fs::read_to_string(root.join("installer.toml")).unwrap(),
			before
		);
		assert_eq!(s.history().entries.len(), history, "no history entry");
	}
}
