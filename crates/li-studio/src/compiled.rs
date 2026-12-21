// Compiled content: what a retro runtime will put on one page, read from the real flow on the host.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The second tier of the compiled look (D146). A retro target (`tui-retro`, `win16`,
//! `win32-classic`) is compiled with `li-retro-build`, the code `liminst build` runs, and the
//! real `li-retro` flow runs on `HostPlatform` with a [`ScriptGui`] up to the step. The page the
//! runtime would show is read back as it is: its title, "Step n of m", every widget's text and
//! kind, check and radio states, field values and which buttons are enabled. Beside it come the
//! differences from the layout the person edits: nodes the runtime does not draw and text it
//! dropped. No emulator runs, so this takes milliseconds.
//!
//! The Windows 95 runtime's window geometry (the D131 closer rows, the one-time window growth)
//! lives in `win32/setup/src/gui.rs`, not in `li-retro`, so the host cannot say whether a page
//! will grow the window; only the real render shows that.

use std::path::Path;
use std::time::Instant;

use li_model::{Node, Target};
use li_retro::Key;
use li_retro::app;
use li_retro::sim::{GuiOp, HostPlatform, ScriptGui};
use li_retro_build::{Compiled, Flavour};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::{ErrorKind, StudioError};
use crate::resolve::resolve_for_renderer;

/// One entry of a checklist or radio group on a compiled page.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledItem {
	pub label: String,
	pub on: bool,
}

/// One thing the runtime puts on the page, in reading order.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledWidget {
	/// `text`, `doc`, `check`, `radio`, `field`, `meter`, `billboard` or `button`.
	pub kind: String,
	/// The text: a paragraph, a label, a button's caption, the first slide.
	pub text: String,
	/// The value a field holds, or the size of a `doc`.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub value: Option<String>,
	/// The entries of a checklist or radio group.
	pub items: Vec<CompiledItem>,
	/// False for a button the page leaves disabled (the licence's Next until it is accepted).
	pub enabled: bool,
}

/// Something the layout shows that the runtime will not.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompiledDifference {
	/// Where the node is, as `window > dialog > text`.
	pub node: String,
	/// The node's kind.
	pub kind: String,
	/// Why the runtime does not draw it, in a sentence.
	pub reason: String,
}

/// One page of a retro target as the real runtime flow would show it.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompiledPage {
	pub target: String,
	pub step: String,
	/// `page`, `commit` or `finish`.
	pub kind: String,
	/// The dialog's heading with its placeholders filled in.
	pub title: String,
	/// "Step `number` of `total`": from 1.
	pub number: u32,
	pub total: u32,
	pub widgets: Vec<CompiledWidget>,
	/// The page as plain text, as the runtime's own `/DUMP` writes it (the golden format).
	pub text: String,
	/// DOS only: the 80 by 25 character cells the runtime draws, one string per row. `None` when
	/// the page has no cells to show (a commit page, or a state was set).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub cells: Option<Vec<String>>,
	pub differences: Vec<CompiledDifference>,
	/// What the compiler said about this page's layout.
	pub warnings: Vec<String>,
	/// How long the compile and the run took, for the "under a second" claim.
	pub compile_ms: u32,
	pub run_ms: u32,
}

/// The runtime a retro target renders with.
pub(crate) fn flavour_of(renderer: &str) -> Option<Flavour> {
	match renderer {
		"tui-retro" => Some(Flavour::Dos),
		"win32-classic" => Some(Flavour::Win32),
		"win16" => Some(Flavour::Win16),
		_ => None,
	}
}

impl crate::studio::Studio {
	/// What the retro runtime of `target` puts on `step`'s page, read from the real flow run on
	/// the host (no emulator). `state` holds text values for the page's controls.
	pub fn compiled_page(
		&self,
		target: &str,
		step: &str,
		state: &Map<String, Value>,
	) -> Result<CompiledPage, StudioError> {
		let root = self.with_project(|p| Ok(p.root.clone()))?;
		compile_page(&root, target, step, state)
	}
}

/// What a step is, in the words the plan uses.
fn kind_name(kind: li_retro::model::Kind) -> &'static str {
	use li_retro::model::Kind;
	match kind {
		Kind::Page => "page",
		Kind::Action => "action",
		Kind::Branch => "branch",
		Kind::Commit => "commit",
		Kind::Finish => "finish",
	}
}

/// A target by its `os-arch:renderer` id or its short id.
pub(crate) fn find_target<'a>(
	project: &'a li_engine::Project,
	id: &str,
) -> Result<&'a Target, StudioError> {
	project
		.installer
		.targets
		.iter()
		.find(|t| t.full_id() == id)
		.or_else(|| project.installer.targets.iter().find(|t| t.id == id))
		.ok_or_else(|| StudioError::NotFound(format!("target `{id}`")))
}

/// A page state the retro runtimes can take: strings by bind name.
pub(crate) fn string_state(
	state: &Map<String, Value>,
) -> Result<Vec<(String, String)>, StudioError> {
	state
		.iter()
		.map(|(k, v)| match v {
			Value::String(s) => Ok((k.clone(), s.clone())),
			Value::Bool(b) => Ok((k.clone(), b.to_string())),
			Value::Number(n) => Ok((k.clone(), n.to_string())),
			_ => Err(StudioError::invalid(
				"page state",
				format!("`{k}` is not a string; the retro runtimes take text values"),
			)),
		})
		.collect()
}

/// The project at `installer_root` compiled for `target`, the way `liminst build` does it.
pub(crate) struct CompiledTarget {
	pub eng: li_engine::Project,
	pub target: Target,
	pub flavour: Flavour,
	pub compiled: Compiled,
}

pub(crate) fn compile_target(
	installer_root: &Path,
	target: &str,
) -> Result<CompiledTarget, StudioError> {
	let root = installer_root
		.canonicalize()
		.unwrap_or_else(|_| installer_root.to_owned());
	let eng = li_engine::Project::load_installer_dir(&root)
		.map_err(|e| StudioError::new(ErrorKind::Backend, e))?;
	let target = find_target(&eng, target)?.clone();
	let flavour = flavour_of(&target.renderer).ok_or_else(|| {
		StudioError::invalid(
			"target",
			format!(
				"`{}` uses the `{}` renderer; compiled content and real renders are for the retro targets (tui-retro, win16, win32-classic)",
				target.full_id(),
				target.renderer
			),
		)
	})?;
	let version = match &eng.installer.product.version {
		li_model::project::VersionSource::Literal(v) => v.clone(),
		_ => "1.0.0".to_owned(),
	};
	let compiled = li_retro_build::compile_for(&eng, &target.id, &version, flavour)
		.map_err(|e| StudioError::new(ErrorKind::Backend, e))?;
	Ok(CompiledTarget {
		eng,
		target,
		flavour,
		compiled,
	})
}

/// Compiles the project for `target` and runs the real flow on the host to `step`, returning the
/// page the runtime would show there.
///
/// `state` is applied to the page's own controls first, as a person typing would; it needs a
/// page before this one to come back from, so the first page cannot take one.
pub fn compile_page(
	installer_root: &Path,
	target: &str,
	step: &str,
	state: &Map<String, Value>,
) -> Result<CompiledPage, StudioError> {
	let t0 = Instant::now();
	let ct = compile_target(installer_root, target)?;
	let compile_ms = t0.elapsed().as_millis() as u32;
	let ops = string_state(state)?;
	let t1 = Instant::now();
	let lpk = ct
		.compiled
		.lpk()
		.map_err(|e| StudioError::new(ErrorKind::Backend, e))?;
	let run = host_run(&ct, &lpk, step, &ops)?;
	let (text, number, total, buttons) =
		(run.text.clone(), run.number, run.total, run.buttons.clone());
	let title = text
		.lines()
		.next()
		.and_then(|l| l.split_once(" | "))
		.map(|(_, t)| t.to_owned())
		.unwrap_or_default();
	let is_commit = run.kind == li_retro::model::Kind::Commit;
	let kind = kind_name(run.kind).to_owned();
	let widgets = widgets_of(&text, &buttons);
	let step_names: Vec<String> = run.steps.clone();
	let cells = if ct.flavour == Flavour::Dos && ops.is_empty() && !is_commit {
		dos_cells(&ct.compiled, &lpk, &step_names, step)
	} else {
		None
	};
	let run_ms = t1.elapsed().as_millis() as u32;

	let (differences, warnings) = differences_of(&ct, step, &text, cells.as_deref());
	Ok(CompiledPage {
		target: ct.target.full_id(),
		step: step.to_owned(),
		kind,
		title,
		number,
		total,
		widgets,
		text,
		cells,
		differences,
		warnings,
		compile_ms,
		run_ms,
	})
}

/// What the host run of the flow to one step found.
pub(crate) struct HostRun {
	/// The pages visited, in order (a page shown again after a Back is listed again).
	pub steps: Vec<String>,
	/// How many windows a native runtime has shown by the last time the step was: the step's
	/// place in the run, from 1.
	pub ordinal: usize,
	/// `GuiPage::describe` of the step's last showing.
	pub text: String,
	pub number: u32,
	pub total: u32,
	pub buttons: Vec<(String, bool)>,
	pub kind: li_retro::model::Kind,
	/// The play script that gets a real runtime to the same page, in the `/PLAY` format.
	pub play: String,
}

/// Runs the real flow on the host to `step` and reads the page it shows there. `ops` are
/// applied to the page's own controls.
pub(crate) fn host_run(
	ct: &CompiledTarget,
	lpk: &[u8],
	step: &str,
	ops: &[(String, String)],
) -> Result<HostRun, StudioError> {
	let flow = ct
		.compiled
		.project
		.flow("install")
		.ok_or_else(|| StudioError::NotFound("the `install` flow".into()))?;
	let flow_step = flow
		.steps
		.iter()
		.find(|s| s.id == step)
		.ok_or_else(|| StudioError::NotFound(format!("step `{step}` in the install flow")))?;
	if flow_step.screen.is_none() {
		return Err(StudioError::invalid(
			"step",
			format!(
				"`{step}` shows no page on the {} runtime",
				ct.flavour.name()
			),
		));
	}
	let first_page = flow
		.steps
		.iter()
		.find(|s| s.screen.is_some())
		.map(|s| s.id.as_str());
	if !ops.is_empty() && first_page == Some(step) {
		return Err(StudioError::invalid(
			"page state",
			"the first page cannot take a state: nothing comes before it to go back from",
		));
	}
	let is_commit = flow_step.kind == li_retro::model::Kind::Commit;
	let tmp = tempfile::tempdir().map_err(|e| StudioError::io("temporary folder", e))?;
	let mut gui = ScriptGui::new();
	let mut play = String::new();
	if step != "licence" {
		gui.on(
			"licence",
			vec![GuiOp::Choose("licence.accepted".into(), "yes".into())],
		);
		play.push_str("licence choose licence.accepted yes\n");
	}
	if is_commit {
		gui.cancel_after = Some(0);
	} else {
		let mut at_step: Vec<GuiOp> = ops
			.iter()
			.map(|(b, v)| GuiOp::Set(b.clone(), v.clone()))
			.collect();
		for (b, v) in ops {
			play.push_str(&format!("{step} set {b} {v}\n"));
		}
		if !at_step.is_empty() {
			// The page is described when it is first shown, so go back and come forward again
			// to read it with the state in place.
			at_step.push(GuiOp::Click("back".into()));
			play.push_str(&format!("{step} click back\n"));
		}
		at_step.push(GuiOp::Click("cancel".into()));
		play.push_str(&format!("{step} click cancel\n"));
		gui.on(step, at_step);
	}
	let mut p = HostPlatform::new(tmp.path(), lpk.to_vec());
	p.native = ct.flavour == Flavour::Win32;
	p.gui = Some(gui);
	let _ = app::run(&mut p, "");
	let gui = p.gui.as_ref().expect("the gui stays");
	let mark = format!("== {step} |");
	let shown = gui
		.described
		.iter()
		.rposition(|d| d.starts_with(&mark))
		.ok_or_else(|| {
			StudioError::NotFound(format!(
				"step `{step}` on the {} runtime: the flow skips it with the default state",
				ct.flavour.name()
			))
		})?;
	let (number, total) = gui
		.numbers
		.iter()
		.rev()
		.find(|(s, _, _)| s == step)
		.map_or((0, 0), |(_, n, t)| (*n as u32, *t as u32));
	let buttons = gui
		.buttons
		.iter()
		.rev()
		.find(|(s, _)| s == step)
		.map(|(_, b)| b.clone())
		.unwrap_or_default();
	Ok(HostRun {
		steps: p.steps.clone(),
		ordinal: shown + 1,
		text: gui.described[shown].clone(),
		number,
		total,
		buttons,
		kind: flow_step.kind,
		play,
	})
}

/// Reads the widgets back out of `GuiPage::describe`'s text, which is the format the runtimes'
/// own `/DUMP` writes. A line that starts no widget continues the one before it.
fn widgets_of(text: &str, buttons: &[(String, bool)]) -> Vec<CompiledWidget> {
	let mut out: Vec<CompiledWidget> = Vec::new();
	let mut button = 0usize;
	for line in text.lines().skip(1) {
		if let Some(item) = line.strip_prefix("  ")
			&& let Some(last) = out.last_mut()
			&& matches!(last.kind.as_str(), "check" | "radio")
			&& let Some((mark, label)) = item.split_once(' ')
		{
			last.items.push(CompiledItem {
				label: label.to_owned(),
				on: mark == "[x]" || mark == "(o)",
			});
			continue;
		}
		let Some((kind, rest)) = line.split_once(": ") else {
			if let Some(last) = out.last_mut() {
				last.text.push('\n');
				last.text.push_str(line);
			}
			continue;
		};
		if !matches!(
			kind,
			"text" | "doc" | "check" | "radio" | "field" | "meter" | "billboard" | "button"
		) {
			if let Some(last) = out.last_mut() {
				last.text.push('\n');
				last.text.push_str(line);
			}
			continue;
		}
		let mut widget = CompiledWidget {
			kind: kind.to_owned(),
			text: rest.to_owned(),
			value: None,
			items: Vec::new(),
			enabled: true,
		};
		match kind {
			"field" => {
				if let Some((label, value)) = rest.split_once(" = ") {
					widget.text = label.to_owned();
					widget.value = Some(value.to_owned());
				}
			}
			"doc" => {
				widget.value = Some(rest.to_owned());
				widget.text = String::new();
			}
			"button" => {
				let label = rest.strip_suffix(" [disabled]").unwrap_or(rest);
				widget.text = label.to_owned();
				widget.enabled = buttons
					.get(button)
					.map_or(!rest.ends_with(" [disabled]"), |(_, on)| *on);
				button += 1;
			}
			_ => {}
		}
		out.push(widget);
	}
	out
}

/// The 80 by 25 cells the DOS runtime draws for `step`: the flow is run as a person would run
/// it, with the keys that get to the page, and the last frame is the page on show.
fn dos_cells(compiled: &Compiled, lpk: &[u8], order: &[String], step: &str) -> Option<Vec<String>> {
	let keys = dos_keys_to(compiled, lpk, order, step)?;
	let tmp = tempfile::tempdir().ok()?;
	let mut p = HostPlatform::new(tmp.path(), lpk.to_vec());
	let mut all = keys;
	all.push(Key::F(3));
	p.keys(&all);
	let _ = app::run(&mut p, "");
	if p.steps.last().map(String::as_str) != Some(step) {
		return None;
	}
	let frame = p.frames.last()?.clone();
	Some(frame.lines().map(str::to_owned).collect())
}

/// The keys that walk the DOS flow to `step`, found a page at a time: each page is left with the
/// first of a few key groups that really moves on (Enter, or Tab Tab Space Enter to tick the
/// licence first).
pub(crate) fn dos_keys_to(
	_compiled: &Compiled,
	lpk: &[u8],
	order: &[String],
	step: &str,
) -> Option<Vec<Key>> {
	let until = order.iter().position(|s| s == step)?;
	let groups: [&[Key]; 2] = [
		&[Key::Enter],
		&[Key::Tab, Key::Tab, Key::Char(b' '), Key::Enter],
	];
	let mut keys: Vec<Key> = Vec::new();
	let mut seen: Vec<&str> = Vec::new();
	for want in order[..=until].iter().map(String::as_str) {
		if seen.last() == Some(&want) {
			continue;
		}
		seen.push(want);
	}
	// `seen` is the pages in order, ending at `step`; leave each but the last.
	for i in 0..seen.len().saturating_sub(1) {
		let mut moved = false;
		for g in groups {
			let mut trial = keys.clone();
			trial.extend_from_slice(g);
			trial.push(Key::F(3));
			let tmp = tempfile::tempdir().ok()?;
			let mut p = HostPlatform::new(tmp.path(), lpk.to_vec());
			p.keys(&trial);
			let _ = app::run(&mut p, "");
			if p.steps.get(i + 1).map(String::as_str) == Some(seen[i + 1]) {
				keys.extend_from_slice(g);
				moved = true;
				break;
			}
		}
		if !moved {
			return None;
		}
	}
	Some(keys)
}

/// Names a key the way DOSBox's `AUTOTYPE` does.
pub(crate) fn autotype_name(key: Key) -> Option<&'static str> {
	match key {
		Key::Enter => Some("enter"),
		Key::Tab => Some("tab"),
		Key::Char(b' ') => Some("space"),
		_ => None,
	}
}

/// The nodes of the step's layout the runtime leaves out, and the compiler's own warnings.
fn differences_of(
	ct: &CompiledTarget,
	step: &str,
	text: &str,
	cells: Option<&[String]>,
) -> (Vec<CompiledDifference>, Vec<String>) {
	let mut out = Vec::new();
	let mut warnings = Vec::new();
	let Some(flow_step) = ct
		.eng
		.flows
		.get("install")
		.and_then(|f| f.steps.iter().find(|s| s.id == step))
	else {
		return (out, warnings);
	};
	let Some(layout_id) = flow_step.layout.as_deref() else {
		return (out, warnings);
	};
	let kind = serde_json::to_value(flow_step.kind)
		.ok()
		.and_then(|v| v.as_str().map(str::to_owned))
		.unwrap_or_else(|| "page".into());
	let Some(layout) = ct.eng.screen_for(&ct.target, layout_id, step, &kind) else {
		return (out, warnings);
	};
	let root = resolve_for_renderer(&layout.root, &ct.target.renderer);
	let native = ct.flavour != Flavour::Dos;
	let haystack = match cells {
		Some(rows) => rows.join("\n"),
		None => text.to_owned(),
	};
	walk(
		&root,
		&mut Vec::new(),
		native,
		&kind,
		&haystack,
		cells.is_some(),
		&mut out,
	);
	let own = format!("layout {layout_id}");
	warnings.extend(
		ct.compiled
			.warnings
			.iter()
			.filter(|w| w.starts_with(&own))
			.cloned(),
	);
	(out, warnings)
}

fn prop<'a>(n: &'a Node, key: &str) -> Option<&'a str> {
	n.props.get(key).and_then(Value::as_str)
}

fn squash(text: &str) -> String {
	text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn walk(
	n: &Node,
	path: &mut Vec<String>,
	native: bool,
	step_kind: &str,
	haystack: &str,
	is_cells: bool,
	out: &mut Vec<CompiledDifference>,
) {
	path.push(n.kind.clone());
	let here = path.join(" > ");
	let mut diff = |reason: &str| {
		out.push(CompiledDifference {
			node: here.clone(),
			kind: n.kind.clone(),
			reason: reason.to_owned(),
		});
	};
	let region = prop(n, "region");
	let mut descend = true;
	if native {
		match region {
			Some("side" | "hints") => {
				diff("a native window has no side column or hint bar; the runtime leaves it out");
				descend = false;
			}
			Some("status") if step_kind != "commit" => {
				diff("the status meters are drawn on the copying page only");
				descend = false;
			}
			_ => {}
		}
		if descend && n.kind == "image" {
			diff("the runtime draws no pictures in the page body");
		} else if descend && n.kind == "custom" {
			diff("a custom node has no drawing in the runtime; only its children are drawn");
		}
	}
	if descend
		&& !is_cells
		&& n.kind == "text"
		&& let Some(template) = prop(n, "text")
	{
		// Each literal piece around the placeholders must be somewhere on the page.
		let flat = squash(haystack);
		let mut rest = template;
		let mut missing = false;
		while !rest.is_empty() {
			let (lit, tail) = match rest.find('{') {
				Some(i) => {
					let after = &rest[i..];
					let end = after.find('}').map_or(after.len(), |e| e + 1);
					(&rest[..i], &after[end..])
				}
				None => (rest, ""),
			};
			let lit = squash(lit);
			if !lit.is_empty() && !flat.contains(&lit) {
				missing = true;
			}
			rest = tail;
		}
		if missing {
			diff("this text is not on the page the runtime draws");
		}
	}
	if descend {
		for c in &n.children {
			walk(c, path, native, step_kind, haystack, is_cells, out);
		}
	}
	path.pop();
}

#[cfg(test)]
mod tests {
	use std::path::PathBuf;

	use super::*;

	fn example(name: &str) -> PathBuf {
		Path::new(env!("CARGO_MANIFEST_DIR"))
			.join("../../examples")
			.join(name)
			.join("installer")
	}

	/// The sections of a golden pages file, by step id.
	fn sections(golden: &str) -> Vec<(String, String)> {
		let mut out: Vec<(String, String)> = Vec::new();
		for line in golden.lines() {
			if let Some(rest) = line.strip_prefix("== ") {
				let id = rest.split(" | ").next().unwrap().to_owned();
				out.push((id, String::new()));
			}
			if let Some(last) = out.last_mut()
				&& !line.is_empty()
			{
				last.1.push_str(line);
				last.1.push('\n');
			}
		}
		out
	}

	fn golden(name: &str) -> String {
		std::fs::read_to_string(
			Path::new(env!("CARGO_MANIFEST_DIR"))
				.join("../li-retro-build/tests/golden")
				.join(name),
		)
		.unwrap()
	}

	fn check_goldens(target: &str, golden_name: &str) {
		let root = example("lt-fizz");
		let mut checked = 0;
		for (step, want) in sections(&golden(golden_name)) {
			// The commit page shows meters whose values the golden does not carry.
			if matches!(step.as_str(), "copying" | "done") {
				continue;
			}
			let page = compile_page(&root, target, &step, &Map::new())
				.unwrap_or_else(|e| panic!("{step}: {e}"));
			assert_eq!(page.text, want, "step {step} on {target}");
			checked += 1;
		}
		assert!(checked >= 5, "only {checked} pages were checked");
	}

	#[test]
	fn win32_pages_match_the_golden() {
		check_goldens("windows-x86:win32-classic", "win32/lt-fizz.pages.txt");
	}

	#[test]
	fn win16_pages_match_the_golden() {
		check_goldens("win16-x86:win16", "win16/lt-fizz.pages.txt");
	}

	#[test]
	fn the_widgets_are_listed_with_their_states() {
		let page = compile_page(
			&example("lt-fizz"),
			"windows-x86:win32-classic",
			"licence",
			&Map::new(),
		)
		.unwrap();
		assert_eq!(page.title, "Software Licence Agreement");
		assert_eq!(page.kind, "page");
		assert_eq!((page.number, page.total), (2, 6));
		let radio = page.widgets.iter().find(|w| w.kind == "radio").unwrap();
		assert_eq!(radio.text, "Licence acceptance");
		assert!(radio.items.iter().all(|i| !i.on));
		let next = page
			.widgets
			.iter()
			.find(|w| w.kind == "button" && w.text == "Next")
			.unwrap();
		assert!(!next.enabled, "Next waits for the licence");
		assert!(page.run_ms < 1000, "{} ms", page.run_ms);
	}

	#[test]
	fn a_state_is_applied_to_the_page() {
		let mut state = Map::new();
		state.insert("licence.accepted".into(), Value::String("yes".into()));
		let page = compile_page(
			&example("lt-fizz"),
			"windows-x86:win32-classic",
			"licence",
			&state,
		)
		.unwrap();
		let radio = page.widgets.iter().find(|w| w.kind == "radio").unwrap();
		assert_eq!(
			radio.items.iter().map(|i| i.on).collect::<Vec<_>>(),
			[true, false]
		);
		let next = page
			.widgets
			.iter()
			.find(|w| w.kind == "button" && w.text == "Next")
			.unwrap();
		assert!(next.enabled);
	}

	#[test]
	fn the_dos_page_has_its_cells() {
		let page = compile_page(
			&example("lt-fizz"),
			"dos-x86:tui-retro",
			"welcome",
			&Map::new(),
		)
		.unwrap();
		let cells = page.cells.expect("cells");
		assert_eq!(cells.len(), 25);
		assert!(
			cells
				.iter()
				.any(|r| r.contains("Welcome to the Lieutenant Fizz setup.")),
			"{cells:#?}"
		);
		let components = compile_page(
			&example("lt-fizz"),
			"dos-x86:tui-retro",
			"components",
			&Map::new(),
		)
		.unwrap();
		assert!(
			components
				.cells
				.unwrap()
				.iter()
				.any(|r| r.contains("Choose what to install."))
		);
	}

	#[test]
	fn the_dos_cells_match_the_goldens() {
		for step in ["welcome", "components"] {
			let page =
				compile_page(&example("lt-fizz"), "dos-x86:tui-retro", step, &Map::new()).unwrap();
			let mut got = page.cells.unwrap().join("\n");
			got.push('\n');
			assert_eq!(got, golden(&format!("{step}.txt")), "{step}");
		}
	}

	#[test]
	fn failures_say_what_is_wrong() {
		let root = example("lt-fizz");
		let e = compile_page(&root, "windows-x86:win32-classic", "nope", &Map::new()).unwrap_err();
		assert_eq!(e.kind(), ErrorKind::NotFound);
		let e = compile_page(&root, "nowhere", "welcome", &Map::new()).unwrap_err();
		assert_eq!(e.kind(), ErrorKind::NotFound);
		let e = compile_page(&root, "windows-x86:win32-classic", "welcome", &{
			let mut m = Map::new();
			m.insert("a".into(), Value::String("b".into()));
			m
		})
		.unwrap_err();
		assert_eq!(e.kind(), ErrorKind::InvalidInput);
	}
}
