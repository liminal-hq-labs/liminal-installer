// Lifecycle commands: install, update, modify, repair, uninstall and launch.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use li_model::{Artefact, Feed, Operation, Plan, Receipt, Scope, Updates};
use serde_json::{Value, json};

use crate::error::{EngineError, Result};
use crate::exec::{Session, Step, Totals};
use crate::machine::{Machine, Resolver};
use crate::payload::{LipPayload, Payload};
use crate::plan::{build_plan_scoped, finish_registration, op_key, same_plan, select_components};
use crate::progress::RunOptions;
use crate::project::Project;
use crate::scripts::ProjectScripts;

/// What to install and where.
#[derive(Debug, Clone)]
pub struct InstallRequest {
	/// The `os-arch` target id, such as `linux-x86_64`.
	pub target: String,
	pub install_dir: PathBuf,
	pub scope: Scope,
	/// `None` selects the components that start ticked (`default`); required components are always
	/// included.
	pub components: Option<Vec<String>>,
	/// The version being installed; falls back to the project's literal version.
	pub version: Option<String>,
	/// The feed URL and channel to remember in the receipt for later updates.
	pub feed: Option<String>,
	pub channel: Option<String>,
	/// The program kept in the install that removes it again, as a placeholder path (such as
	/// `{install}/.liminal/runner/liminal-canvas.exe`). A Windows install names it in its Installed
	/// apps entry; with none, the entry has no uninstall command. An install over an earlier one
	/// keeps the earlier one's.
	pub uninstaller: Option<String>,
}

/// The Installed apps entry an install recorded: its values and the entry it took the place of.
fn registration(receipt: Option<&Receipt>) -> Option<(&[String], &[String])> {
	receipt?.operations.iter().find_map(|o| match o {
		Operation::OsRegister {
			hive: Some(_),
			values,
			replaced,
			..
		} => Some((values.as_slice(), replaced.as_slice())),
		_ => None,
	})
}

/// What `uninstall` did beyond removing files.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UninstallReport {
	/// Files (and the folders that held them) still in use, which the machine will remove the
	/// next time it restarts. The person should be told: the uninstall is finished only then.
	pub restart_pending: Vec<PathBuf>,
}

/// What `repair` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepairReport {
	pub checked: usize,
	/// A short description of each operation that was redone.
	pub restored: Vec<String>,
}

/// A newer release a feed offers.
#[derive(Debug, Clone, PartialEq)]
pub struct UpdateInfo {
	pub version: String,
	pub artefact: Artefact,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchOutcome {
	Launched,
	/// The feed has a newer release; nothing was started. Call again with `skip_update_offer`.
	UpdateAvailable(String),
}

/// Reads `{install}/.liminal/receipt.json`.
pub fn read_receipt(m: &dyn Machine, install_dir: &Path) -> Result<Receipt> {
	let path = install_dir.join(Receipt::PATH);
	let bytes = m
		.read(&path)
		.map_err(|_| EngineError::NotInstalled(install_dir.to_owned()))?;
	serde_json::from_slice(&bytes).map_err(|e| EngineError::Parse {
		path,
		message: e.to_string(),
	})
}

/// The `system` values conditions can read: `os`, `arch`, `free_space` and `installed`.
pub fn system_info(m: &dyn Machine, install_dir: &Path) -> Value {
	json!({
		"os": m.os(),
		"arch": m.arch(),
		"free_space": m.free_space(install_dir),
		"installed": m.kind(&install_dir.join(Receipt::PATH)).is_some(),
	})
}

/// Brings the receipt up to what the machine has, when the app updated itself (see
/// [`crate::tauri::updates`]). Does nothing unless the product's updates mode lets the app do so.
fn refresh_receipt(
	m: &mut dyn Machine,
	install_dir: &Path,
	receipt: Receipt,
	opts: &mut RunOptions<'_>,
) -> Result<Receipt> {
	if !crate::tauri::updates::mode_of(&receipt).app_updates() {
		return Ok(receipt);
	}
	let Some(next) = crate::tauri::updates::refreshed(&*m, &receipt) else {
		return Ok(receipt);
	};
	let res = Resolver::new(install_dir, m.dirs());
	let written = next.clone();
	run_steps(
		m,
		&res,
		None,
		&next.product,
		&[],
		move |_, _| Some(written),
		opts,
	)?;
	Ok(next)
}

/// For a product the app updates itself: notes the version on the machine in the receipt, so a
/// feed check and a repair work from what is really installed. Returns the new receipt, or `None`
/// when nothing had changed.
pub fn reconcile_receipt(m: &mut dyn Machine, install_dir: &Path) -> Result<Option<Receipt>> {
	let old = read_receipt(m, install_dir)?;
	let next = refresh_receipt(m, install_dir, old.clone(), &mut RunOptions::default())?;
	Ok((next != old).then_some(next))
}

fn plain_target(full: &str) -> &str {
	full.split(':').next().unwrap_or(full)
}

fn full_target(project: &Project, id: &str) -> Result<String> {
	Ok(project
		.target(id)
		.ok_or_else(|| EngineError::UnknownTarget(id.to_owned()))?
		.full_id())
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

fn request_version(project: &Project, req: &InstallRequest) -> String {
	req.version
		.clone()
		.or_else(|| project.literal_version().map(str::to_owned))
		.unwrap_or_else(|| "0.0.0".to_owned())
}

/// The Plan phase on its own: the plan an install would run, with no changes made. The plan
/// holds placeholders, so it is the same on every machine.
pub fn preview(
	project: &Project,
	payload: &dyn Payload,
	req: &InstallRequest,
	m: &dyn Machine,
) -> Result<Plan> {
	let selected = select_components(project, &req.target, req.components.as_deref())?;
	let version = request_version(project, req);
	let env = script_env(m, &req.target, &req.install_dir, &version);
	let scripts = ProjectScripts::load(project, env, m.script_fs())?;
	let mut plan = build_plan_scoped(
		project,
		payload,
		&req.target,
		&selected,
		Some(&scripts),
		req.scope,
	)?;
	finish_registration(&mut plan.ops, &version, req.uninstaller.as_deref(), &[]);
	// A dry run answers for WebView2 from the machine it is given: a runtime already there means
	// the step finds it and does nothing.
	let found = crate::tauri::webview2::detect(m);
	for op in &mut plan.ops {
		if let Operation::PrereqWebview2 {
			min_version,
			found: slot,
			..
		} = op && !crate::tauri::webview2::needs_install(found.as_ref(), min_version.as_deref())
		{
			*slot = found.as_ref().map(|d| d.version.clone());
		}
	}
	Ok(plan)
}

/// The Stage phase: checks every source against the plan's hashes and the free space.
fn stage(
	m: &dyn Machine,
	res: &Resolver,
	payload: Option<&dyn Payload>,
	steps: &[Step],
) -> Result<Totals> {
	let mut totals = Totals { files: 0, bytes: 0 };
	for step in steps {
		match step {
			Step::Apply(Operation::Copy { from, to, sha256 }) => {
				res.resolve(to)?;
				let payload = payload.ok_or_else(|| EngineError::MissingSource(from.clone()))?;
				let data = payload.read(from)?;
				if let Some(expected) = sha256 {
					let actual = li_pack::sha256_hex(&data);
					if !actual.eq_ignore_ascii_case(expected) {
						return Err(EngineError::HashMismatch {
							what: from.clone(),
							expected: expected.clone(),
							actual,
						});
					}
				}
				totals.files += 1;
				totals.bytes += data.len() as u64;
			}
			Step::Apply(op) | Step::Revert(op) => match op {
				Operation::Mkdir { path }
				| Operation::WriteFile { path, .. }
				| Operation::WriteIni { path, .. }
				| Operation::WriteJson { path, .. } => {
					res.resolve(path)?;
				}
				Operation::Copy { to, .. } => {
					res.resolve(to)?;
				}
				_ => {}
			},
			_ => {}
		}
	}
	let have = m.free_space(&res.install);
	if totals.bytes > have {
		return Err(EngineError::InsufficientSpace {
			need: totals.bytes,
			have,
		});
	}
	Ok(totals)
}

/// Runs `steps` as one transaction, then writes the receipt that `receipt_from` builds from the
/// operations the steps effectively performed.
fn run_steps(
	m: &mut dyn Machine,
	res: &Resolver,
	payload: Option<&dyn Payload>,
	product: &str,
	steps: &[Step],
	receipt_from: impl FnOnce(&[Operation], &dyn Machine) -> Option<Receipt>,
	opts: &mut RunOptions<'_>,
) -> Result<(Option<Receipt>, Vec<PathBuf>)> {
	let totals = stage(m, res, payload, steps)?;
	let mut session = Session::begin(m, res, payload, product, totals, opts)?;
	let mut effective = Vec::new();
	let run = (|| -> Result<Option<Receipt>> {
		// The programs a product asks to have stopped come first, and then everything that is
		// about to be replaced or removed is looked at, before any of it changes.
		let hooks = steps
			.iter()
			.take_while(|s| matches!(s, Step::Hook(_)))
			.count();
		for step in &steps[..hooks] {
			effective.extend(session.step(step)?);
		}
		session.look(&steps[hooks..])?;
		for step in &steps[hooks..] {
			effective.extend(session.step(step)?);
		}
		let receipt = receipt_from(&effective, session.machine());
		if let Some(r) = &receipt {
			session.step(&Step::WriteReceipt(Box::new(r.clone())))?;
		}
		Ok(receipt)
	})();
	match run {
		Ok(receipt) => Ok((receipt, session.finish())),
		// Found by looking: there is nothing to roll back, and nothing to say was rolled back.
		Err(e @ EngineError::InUse { .. }) if session.unchanged() => {
			session.finish();
			Err(e)
		}
		Err(e) => Err(session.abort(e)),
	}
}

struct Reconcile<'a> {
	project: &'a Project,
	payload: &'a dyn Payload,
	target: &'a str,
	install_dir: &'a Path,
	scope: Scope,
	selected: Vec<String>,
	version: String,
	feed: Option<String>,
	channel: Option<String>,
	updates: Option<Updates>,
	old: Option<Receipt>,
	/// The program the Installed apps entry names; the old receipt's when this run has none.
	uninstaller: Option<String>,
}

/// Brings an install directory to the planned state: installs afresh, or adds, replaces and
/// removes what differs from the old receipt.
fn reconcile(m: &mut dyn Machine, r: Reconcile<'_>, opts: &mut RunOptions<'_>) -> Result<Receipt> {
	let res = Resolver::new(r.install_dir, m.dirs());
	let env = script_env(m, r.target, r.install_dir, &r.version);
	let scripts = ProjectScripts::load(r.project, env, m.script_fs())?;
	let mut plan = build_plan_scoped(
		r.project,
		r.payload,
		r.target,
		&r.selected,
		Some(&scripts),
		r.scope,
	)?;
	// The entry an earlier install took the place of stays recorded until the uninstall puts it back.
	let (recorded, earlier) = registration(r.old.as_ref()).unwrap_or_default();
	let uninstaller = r
		.uninstaller
		.clone()
		.or_else(|| crate::apps::uninstaller(recorded).map(str::to_owned));
	finish_registration(&mut plan.ops, &r.version, uninstaller.as_deref(), earlier);
	let planned: Vec<Operation> = plan
		.ops
		.into_iter()
		.filter(|o| !matches!(o, Operation::ReceiptWrite { .. }))
		.collect();
	let keys: BTreeSet<String> = planned.iter().map(op_key).collect();

	let old_ops: &[Operation] = r.old.as_ref().map_or(&[], |o| &o.operations);
	let mut steps = Vec::new();
	let mut stale_keys = BTreeSet::new();
	for op in old_ops.iter().rev() {
		let key = op_key(op);
		if !keys.contains(&key) {
			stale_keys.insert(key);
			steps.push(Step::Revert(op.clone()));
		}
	}
	for op in &planned {
		// The recorded operation is the one that says what the machine should look like now: a
		// wrapped installer's uninstall entry is only in it.
		let unchanged = old_ops
			.iter()
			.any(|o| same_plan(o, op) && crate::exec::is_intact(m, &res, o));
		if !unchanged {
			steps.push(Step::Apply(op.clone()));
		}
	}

	hooks_first(old_ops, &mut steps);

	let product = r.project.installer.product.id.clone();
	let full = full_target(r.project, r.target)?;
	let base = Receipt {
		version: Receipt::VERSION,
		product: product.clone(),
		installed: r.version,
		target: full,
		scope: r.scope,
		feed: r.feed,
		channel: r.channel,
		components: r.selected,
		operations: Vec::new(),
		updates: r.updates,
		data: r.project.installer.uninstall.data.clone(),
	};
	// Directories are recorded when something created them, and other operations (a shortcut in
	// a new menu directory) may depend on them without the plan naming them. A directory the
	// plan no longer names stays in the receipt unless reverting it really removed it.
	let old_kept: Vec<Operation> = old_ops.to_vec();
	let (receipt, _) = run_steps(
		m,
		&res,
		Some(r.payload),
		&product,
		&steps,
		|effective, machine| {
			let mut ops: Vec<Operation> = old_kept
				.into_iter()
				.filter(|o| match o {
					Operation::Mkdir { path } if stale_keys.contains(&op_key(o)) => {
						res.resolve(path).is_ok_and(|p| machine.kind(&p).is_some())
					}
					_ => !stale_keys.contains(&op_key(o)),
				})
				.collect();
			for op in effective {
				let key = op_key(op);
				match ops.iter().position(|o| op_key(o) == key) {
					Some(i) => ops[i] = op.clone(),
					None => ops.push(op.clone()),
				}
			}
			Some(Receipt {
				operations: ops,
				..base
			})
		},
		opts,
	)?;
	receipt.ok_or_else(|| EngineError::Other("no receipt was written".into()))
}

/// Puts the recorded `uninstall.pre` programs ahead of `steps` when those steps replace or remove
/// a file, so a program that holds one lets go first. They run in the order the plan names them.
fn hooks_first(recorded: &[Operation], steps: &mut Vec<Step>) {
	let touches_files = steps.iter().any(|s| {
		matches!(
			s,
			Step::Apply(Operation::Copy { .. } | Operation::WriteFile { .. })
				| Step::Revert(Operation::Copy { .. } | Operation::WriteFile { .. })
		)
	});
	if !touches_files {
		return;
	}
	let hooks = recorded
		.iter()
		.filter(|o| matches!(o, Operation::UninstallPre { .. }))
		.map(|o| Step::Hook(o.clone()));
	steps.splice(0..0, hooks);
}

/// Installs a product, or reinstalls over an older receipt (keeping what has not changed).
/// Plan, Stage, Commit and Record run in order; a failure or cancel leaves the machine as it was.
pub fn install(
	m: &mut dyn Machine,
	project: &Project,
	payload: &dyn Payload,
	req: &InstallRequest,
	opts: &mut RunOptions<'_>,
) -> Result<Receipt> {
	let selected = select_components(project, &req.target, req.components.as_deref())?;
	let old = read_receipt(m, &req.install_dir).ok();
	let updates = project.installer.updates.clone();
	reconcile(
		m,
		Reconcile {
			project,
			payload,
			target: &req.target,
			install_dir: &req.install_dir,
			scope: req.scope,
			selected,
			version: request_version(project, req),
			feed: req
				.feed
				.clone()
				.or_else(|| updates.as_ref().and_then(|u| u.feed.clone())),
			channel: req
				.channel
				.clone()
				.or_else(|| updates.as_ref().and_then(|u| u.channel.clone())),
			updates,
			old,
			uninstaller: req.uninstaller.clone(),
		},
		opts,
	)
}

/// Adds or removes components. Everything else about the install is kept.
pub fn modify(
	m: &mut dyn Machine,
	project: &Project,
	payload: &dyn Payload,
	install_dir: &Path,
	components: &[String],
	opts: &mut RunOptions<'_>,
) -> Result<Receipt> {
	let old = read_receipt(m, install_dir)?;
	let target = plain_target(&old.target).to_owned();
	let selected = select_components(project, &target, Some(components))?;
	reconcile(
		m,
		Reconcile {
			project,
			payload,
			target: &target,
			install_dir,
			scope: old.scope,
			selected,
			version: old.installed.clone(),
			feed: old.feed.clone(),
			channel: old.channel.clone(),
			updates: project
				.installer
				.updates
				.clone()
				.or_else(|| old.updates.clone()),
			old: Some(old),
			uninstaller: None,
		},
		opts,
	)
}

fn version_parts(v: &str) -> Vec<u64> {
	v.split(['.', '-', '+'])
		.map_while(|p| p.parse().ok())
		.collect()
}

/// The release a verified feed offers for an installed product, if it is newer.
pub fn find_update(receipt: &Receipt, feed: &Feed) -> Option<UpdateInfo> {
	if !crate::tauri::updates::installer_owns(receipt) {
		return None;
	}
	let product = feed.products.iter().find(|p| p.id == receipt.product)?;
	let channel = receipt.channel.as_deref().unwrap_or("stable");
	let version = product.channels.get(channel)?;
	if version == &receipt.installed || version_parts(version) < version_parts(&receipt.installed) {
		return None;
	}
	let release = product.releases.iter().find(|r| &r.version == version)?;
	let artefact = release.artefacts.iter().find(|a| {
		a.kind == "payload"
			&& (a.target == receipt.target || a.target == plain_target(&receipt.target))
	})?;
	Some(UpdateInfo {
		version: version.clone(),
		artefact: artefact.clone(),
	})
}

/// Updates to the release a verified feed points at, keeping the installed components, scope and
/// channel. `payload_bytes` is the `.lip` the feed's artefact names; its size and SHA-256 are
/// checked against the feed before anything runs. Callers verify the feed itself with
/// `li_pack::verify_feed`.
pub fn update(
	m: &mut dyn Machine,
	project: &Project,
	install_dir: &Path,
	feed: &Feed,
	payload_bytes: &[u8],
	opts: &mut RunOptions<'_>,
) -> Result<Receipt> {
	let old = read_receipt(m, install_dir)?;
	let owned = project
		.installer
		.updates
		.as_ref()
		.map(|u| u.mode)
		.unwrap_or_else(|| crate::tauri::updates::mode_of(&old));
	if !owned.installer_updates() {
		return Err(EngineError::UpdatesNotOwned(owned));
	}
	// The app may have updated itself since the receipt was written: the version on the machine
	// is the one to compare the feed with.
	let mut old = refresh_receipt(m, install_dir, old, opts)?;
	let prior_updates = old.updates.clone();
	old.updates = Some(project.installer.updates.clone().unwrap_or_default());
	let info =
		find_update(&old, feed).ok_or_else(|| EngineError::UpToDate(old.installed.clone()))?;
	li_pack::verify_artefact(payload_bytes, &info.artefact)?;
	let payload = LipPayload::from_bytes(payload_bytes)?;
	let target = plain_target(&old.target).to_owned();
	let selected = select_components(project, &target, Some(&old.components))?;
	reconcile(
		m,
		Reconcile {
			project,
			payload: &payload,
			target: &target,
			install_dir,
			scope: old.scope,
			selected,
			version: info.version,
			feed: old.feed.clone(),
			channel: old.channel.clone(),
			updates: project.installer.updates.clone().or(prior_updates),
			old: Some(old),
			uninstaller: None,
		},
		opts,
	)
}

/// Checks every recorded operation against the machine and redoes the ones that are missing or
/// changed, using `payload` for file contents. The receipt is left as it was.
pub fn repair(
	m: &mut dyn Machine,
	payload: &dyn Payload,
	install_dir: &Path,
	opts: &mut RunOptions<'_>,
) -> Result<RepairReport> {
	let receipt = read_receipt(m, install_dir)?;
	let receipt = refresh_receipt(m, install_dir, receipt, opts)?;
	let res = Resolver::new(install_dir, m.dirs());
	let mut steps = Vec::new();
	let mut restored = Vec::new();
	let mut checked = 0;
	for op in &receipt.operations {
		if matches!(op, Operation::ReceiptWrite { .. }) {
			continue;
		}
		checked += 1;
		if !crate::exec::is_intact(m, &res, op) {
			restored.push(op_key(op));
			steps.push(Step::Apply(op.clone()));
		}
	}
	hooks_first(&receipt.operations, &mut steps);
	if !steps.is_empty() {
		run_steps(
			m,
			&res,
			Some(payload),
			&receipt.product,
			&steps,
			|_, _| None,
			opts,
		)?;
	}
	Ok(RepairReport { checked, restored })
}

/// Undoes the recorded operations in reverse and removes the receipt, leaving nothing behind
/// that the install created. Files and directories the user added are left alone. If
/// `project` has `on_uninstall` hooks, their operations run first.
pub fn uninstall(
	m: &mut dyn Machine,
	project: Option<&Project>,
	install_dir: &Path,
	opts: &mut RunOptions<'_>,
) -> Result<UninstallReport> {
	let receipt = read_receipt(m, install_dir)?;
	let res = Resolver::new(install_dir, m.dirs());
	let mut steps = Vec::new();
	// First of all: a program the product asked to be stopped holds its files until it is.
	for op in receipt
		.operations
		.iter()
		.filter(|o| matches!(o, Operation::UninstallPre { .. }))
	{
		steps.push(Step::Hook(op.clone()));
	}
	if let Some(project) = project {
		let env = script_env(
			m,
			plain_target(&receipt.target),
			install_dir,
			&receipt.installed,
		);
		let scripts = ProjectScripts::load(project, env, m.script_fs())?;
		let plan = Plan {
			ops: receipt.operations.clone(),
		};
		for op in scripts.on_uninstall(&plan)? {
			steps.push(Step::Apply(op));
		}
	}
	steps.push(Step::RemoveReceipt);
	for op in receipt.operations.iter().rev() {
		if !matches!(op, Operation::ReceiptWrite { .. }) {
			steps.push(Step::Revert(op.clone()));
		}
	}
	let (_, restart_pending) =
		run_steps(m, &res, None, &receipt.product, &steps, |_, _| None, opts)?;
	Ok(UninstallReport { restart_pending })
}

/// Starts the installed product: the target of the first recorded shortcut. With a verified
/// `feed`, a newer release is offered first unless `skip_update_offer` is set.
pub fn launch(
	m: &mut dyn Machine,
	install_dir: &Path,
	feed: Option<&Feed>,
	skip_update_offer: bool,
) -> Result<LaunchOutcome> {
	let receipt = read_receipt(m, install_dir)?;
	if !skip_update_offer && let Some(info) = feed.and_then(|f| find_update(&receipt, f)) {
		return Ok(LaunchOutcome::UpdateAvailable(info.version));
	}
	let res = Resolver::new(install_dir, m.dirs());
	let target = receipt
		.operations
		.iter()
		.find_map(|o| match o {
			Operation::Shortcut { target, .. } => Some(target.clone()),
			_ => None,
		})
		.or_else(|| {
			// A wrapped install has no shortcut of ours: Tauri's installer made them.
			receipt.external().map(|e| {
				Path::new(&e.install_location)
					.join(e.main_binary.as_deref().unwrap_or_default())
					.to_string_lossy()
					.into_owned()
			})
		})
		.ok_or_else(|| EngineError::Other("the receipt records nothing to launch".into()))?;
	let path = res.resolve(&target)?;
	m.launch(&path, &[]).map_err(|e| EngineError::io(path, e))?;
	Ok(LaunchOutcome::Launched)
}
