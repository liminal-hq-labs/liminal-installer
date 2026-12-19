// Flow edits that need the flow's rules: the steps in walk order, and moving a step.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The Flow screen's Steps list shows a flow in the order a person walks it, and reorders a step
//! by rewiring `next` links (D142). Both are rules about the flow's graph, so they live here and
//! the screen only asks: [`walk_rows`] orders the steps, [`move_step`] returns the rewired flow or
//! the reason a move is refused. A move is allowed inside one linear run of steps and refused
//! across a branch, across the commit step, or for a step that several steps lead to.

use std::collections::BTreeSet;

use li_model::{Flow, Step, StepType};
use serde::Serialize;

use crate::error::StudioError;
use crate::history::Source;
use crate::studio::{FlowView, Studio};

/// One row of the Steps list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct FlowRow {
	pub id: String,
	/// 0 for the main path; a step reached through a branch is one deeper than the branch step.
	pub depth: u32,
	/// False for a step no path from the start reaches; those come last.
	pub reachable: bool,
	/// The condition of the branch this step was reached through, when it was.
	#[ts(optional)]
	pub via: Option<String>,
}

fn step<'a>(flow: &'a Flow, id: &str) -> Option<&'a Step> {
	flow.steps.iter().find(|s| s.id == id)
}

fn start_of(flow: &Flow) -> Option<&str> {
	flow.start
		.as_deref()
		.or_else(|| flow.steps.first().map(|s| s.id.as_str()))
}

fn has_branches(s: &Step) -> bool {
	s.kind == StepType::Branch || !s.branches.is_empty()
}

/// Every reference to `id`: `(from, through a branch)`, with the start counted as `("", false)`.
fn incoming<'a>(flow: &'a Flow, id: &str) -> Vec<(&'a str, bool)> {
	let mut out = Vec::new();
	if start_of(flow) == Some(id) {
		out.push(("", false));
	}
	for s in &flow.steps {
		if s.next.as_deref() == Some(id) {
			out.push((s.id.as_str(), false));
		}
		for b in &s.branches {
			if b.next == id {
				out.push((s.id.as_str(), true));
			}
		}
	}
	out
}

/// The steps in the order a person walks them: from the start along `next`, a branch step's
/// branches nested one deeper after it, then steps nothing reaches.
pub fn walk_rows(flow: &Flow) -> Vec<FlowRow> {
	let mut rows = Vec::new();
	let mut seen = BTreeSet::new();
	/// The steps a plain `next` chain from `id` passes through.
	fn chain(flow: &Flow, id: &str) -> BTreeSet<String> {
		let mut out = BTreeSet::new();
		let mut at = step(flow, id);
		while let Some(s) = at {
			if !out.insert(s.id.clone()) {
				break;
			}
			at = s.next.as_deref().and_then(|n| step(flow, n));
		}
		out
	}
	/// Adds the chain from `id`, each branch's steps nested below their branch step and cut off
	/// where they rejoin the main path (`stop`).
	fn visit(
		flow: &Flow,
		id: &str,
		depth: u32,
		via: Option<String>,
		stop: &BTreeSet<String>,
		seen: &mut BTreeSet<String>,
		rows: &mut Vec<FlowRow>,
	) {
		let mut cursor = Some((id.to_owned(), via));
		while let Some((current, via)) = cursor.take() {
			let Some(s) = step(flow, &current) else {
				return;
			};
			if stop.contains(&current) || !seen.insert(current.clone()) {
				return;
			}
			rows.push(FlowRow {
				id: current.clone(),
				depth,
				reachable: true,
				via,
			});
			if !s.branches.is_empty() {
				let mut arm_stop = stop.clone();
				if let Some(n) = &s.next {
					arm_stop.extend(chain(flow, n));
				}
				for b in &s.branches {
					visit(
						flow,
						&b.next,
						depth + 1,
						Some(b.when.clone()),
						&arm_stop,
						seen,
						rows,
					);
				}
			}
			cursor = s.next.clone().map(|n| (n, None));
		}
	}
	if let Some(start) = start_of(flow) {
		visit(flow, start, 0, None, &BTreeSet::new(), &mut seen, &mut rows);
	}
	for s in &flow.steps {
		if seen.insert(s.id.clone()) {
			rows.push(FlowRow {
				id: s.id.clone(),
				depth: 0,
				reachable: false,
				via: None,
			});
		}
	}
	rows
}

fn refuse(why: impl ToString) -> StudioError {
	StudioError::invalid("move", why)
}

/// Whether following `next` from `id` reaches the commit step.
fn before_commit(flow: &Flow, id: &str) -> bool {
	let mut seen = BTreeSet::new();
	let mut at = step(flow, id);
	while let Some(s) = at {
		if s.kind == StepType::Commit {
			return true;
		}
		if !seen.insert(s.id.as_str()) {
			return false;
		}
		at = s.next.as_deref().and_then(|n| step(flow, n));
	}
	false
}

/// Whether `to` can be reached from `from` by plain `next` links through steps that neither
/// branch nor have a second way in, which is what makes both ends one linear run.
fn same_run(flow: &Flow, from: &str, to: &str) -> bool {
	let mut at = from;
	let mut seen = BTreeSet::new();
	loop {
		if at == to {
			return true;
		}
		let Some(s) = step(flow, at) else {
			return false;
		};
		if has_branches(s) || !seen.insert(at.to_owned()) {
			return false;
		}
		let Some(next) = s.next.as_deref() else {
			return false;
		};
		if incoming(flow, next).len() != 1 {
			return false;
		}
		at = next;
	}
}

/// Moves `id` to just before (`after` false) or after the step `anchor`, rewiring the `next`
/// links of the run it leaves and the run it joins. Refused with a reason when the move would
/// cross a branch or the commit step, or when the step or its new neighbour is not part of one
/// linear run.
pub fn move_step(flow: &Flow, id: &str, anchor: &str, after: bool) -> Result<Flow, StudioError> {
	let moving = step(flow, id).ok_or_else(|| StudioError::NotFound(format!("step `{id}`")))?;
	let target =
		step(flow, anchor).ok_or_else(|| StudioError::NotFound(format!("step `{anchor}`")))?;
	if id == anchor {
		return Err(refuse("a step cannot move next to itself"));
	}
	if matches!(moving.kind, StepType::Commit | StepType::Finish) {
		return Err(refuse(format!(
			"the {} step `{id}` keeps its place",
			if moving.kind == StepType::Commit {
				"commit"
			} else {
				"finish"
			}
		)));
	}
	if has_branches(moving) {
		return Err(refuse(format!(
			"`{id}` is a branch step; move the steps around it instead"
		)));
	}
	if has_branches(target) && after {
		return Err(refuse(format!(
			"`{anchor}` is a branch step, so nothing can follow it in one line"
		)));
	}
	if target.kind == StepType::Finish && after {
		return Err(refuse(format!(
			"nothing can follow the finish step `{anchor}`"
		)));
	}
	let in_refs = incoming(flow, id);
	if in_refs.len() != 1 || in_refs[0].1 {
		return Err(refuse(format!(
			"`{id}` is reached from more than one place or through a branch, so moving it would change another path"
		)));
	}
	let Some(next_of_moving) = moving.next.clone() else {
		return Err(refuse(format!(
			"`{id}` has no next step to join its neighbours"
		)));
	};
	if !(same_run(flow, id, anchor) || same_run(flow, anchor, id)) {
		return Err(refuse(format!(
			"`{id}` and `{anchor}` are not in one line of steps; a move cannot cross a branch"
		)));
	}
	let crossing_before = before_commit(flow, id);

	let mut out = flow.clone();
	// Take the step out of its run.
	let (pred, _) = in_refs[0];
	if pred.is_empty() {
		out.start = Some(next_of_moving.clone());
	} else if let Some(p) = out.steps.iter_mut().find(|s| s.id == pred) {
		p.next = Some(next_of_moving.clone());
	}
	// Put it in beside the anchor.
	if after {
		let anchor_next = out
			.steps
			.iter()
			.find(|s| s.id == anchor)
			.and_then(|s| s.next.clone());
		let Some(anchor_next) = anchor_next else {
			return Err(refuse(format!("`{anchor}` has no next step")));
		};
		out.steps
			.iter_mut()
			.find(|s| s.id == id)
			.expect("moving step")
			.next = Some(anchor_next);
		out.steps
			.iter_mut()
			.find(|s| s.id == anchor)
			.expect("anchor step")
			.next = Some(id.to_owned());
	} else {
		let refs = incoming(&out, anchor);
		if refs.len() != 1 || refs[0].1 {
			return Err(refuse(format!(
				"`{anchor}` is reached from more than one place or through a branch, so nothing can go in front of it in one line"
			)));
		}
		let anchor_pred = refs[0].0.to_owned();
		out.steps
			.iter_mut()
			.find(|s| s.id == id)
			.expect("moving step")
			.next = Some(anchor.to_owned());
		if anchor_pred.is_empty() {
			out.start = Some(id.to_owned());
		} else if let Some(p) = out.steps.iter_mut().find(|s| s.id == anchor_pred) {
			p.next = Some(id.to_owned());
		}
	}
	if before_commit(&out, id) != crossing_before {
		return Err(refuse(format!("`{id}` cannot move across the commit step")));
	}
	// A flow whose start was only implied keeps it implied when nothing changed there.
	if out.start.as_deref() == out.steps.first().map(|s| s.id.as_str()) && flow.start.is_none() {
		out.start = None;
	}
	Ok(out)
}

impl Studio {
	/// Moves a step of a flow next to another (see [`move_step`]) as one history entry.
	pub fn move_step(
		&self,
		flow_id: &str,
		id: &str,
		anchor: &str,
		after: bool,
		label: &str,
		source: Source,
	) -> Result<FlowView, StudioError> {
		let current = self.get_flow(flow_id)?.flow;
		let moved = move_step(&current, id, anchor, after)?;
		self.set_flow(flow_id, moved, label, source)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use serde_json::json;

	fn flow(steps: serde_json::Value) -> Flow {
		serde_json::from_value(json!({ "version": 1, "id": "install", "steps": steps })).unwrap()
	}

	fn linear() -> Flow {
		flow(json!([
			{ "id": "welcome", "type": "page", "layout": "welcome", "next": "licence" },
			{ "id": "licence", "type": "page", "layout": "licence", "next": "folder" },
			{ "id": "folder", "type": "page", "layout": "folder", "next": "copy" },
			{ "id": "copy", "type": "commit", "next": "done" },
			{ "id": "done", "type": "page", "layout": "done", "next": "end" },
			{ "id": "end", "type": "finish" }
		]))
	}

	fn order(f: &Flow) -> Vec<String> {
		walk_rows(f).into_iter().map(|r| r.id).collect()
	}

	#[test]
	fn rows_follow_the_walk_with_branches_nested_and_strays_last() {
		let f = flow(json!([
			{ "id": "a", "type": "page", "next": "pick" },
			{ "id": "pick", "type": "branch", "branches": [{ "when": "state.x", "next": "extra" }], "next": "c" },
			{ "id": "extra", "type": "page", "next": "c" },
			{ "id": "c", "type": "commit", "next": "z" },
			{ "id": "z", "type": "finish" },
			{ "id": "lost", "type": "page", "next": "z" }
		]));
		let rows = walk_rows(&f);
		let shape: Vec<_> = rows
			.iter()
			.map(|r| (r.id.as_str(), r.depth, r.reachable))
			.collect();
		assert_eq!(
			shape,
			[
				("a", 0, true),
				("pick", 0, true),
				("extra", 1, true),
				("c", 0, true),
				("z", 0, true),
				("lost", 0, false)
			]
		);
		assert_eq!(rows[2].via.as_deref(), Some("state.x"));
	}

	#[test]
	fn moving_down_rewires_both_runs() {
		let out = move_step(&linear(), "licence", "folder", true).unwrap();
		assert_eq!(order(&out)[..4], ["welcome", "folder", "licence", "copy"]);
		assert!(out.validate().is_empty());
	}

	#[test]
	fn moving_up_before_the_start_changes_the_start() {
		let out = move_step(&linear(), "folder", "welcome", false).unwrap();
		assert_eq!(out.start.as_deref(), Some("folder"));
		assert_eq!(order(&out)[..3], ["folder", "welcome", "licence"]);
		assert!(out.validate().is_empty());
	}

	#[test]
	fn the_commit_step_and_the_finish_step_stay_put_and_nothing_crosses_commit() {
		let f = linear();
		assert!(move_step(&f, "copy", "folder", false).is_err());
		assert!(move_step(&f, "end", "done", false).is_err());
		let err = move_step(&f, "folder", "done", false).unwrap_err();
		assert!(err.to_string().contains("commit"), "{err}");
		assert!(move_step(&f, "welcome", "done", true).is_err());
	}

	fn branched() -> Flow {
		flow(json!([
			{ "id": "a", "type": "page", "next": "pick" },
			{ "id": "pick", "type": "branch", "branches": [{ "when": "state.x", "next": "extra" }], "next": "b" },
			{ "id": "extra", "type": "page", "next": "c" },
			{ "id": "b", "type": "page", "next": "c" },
			{ "id": "c", "type": "commit", "next": "z" },
			{ "id": "z", "type": "finish" }
		]))
	}

	#[test]
	fn a_move_is_refused_across_a_branch() {
		let f = branched();
		// `extra` is reached through a branch.
		assert!(move_step(&f, "extra", "b", true).is_err());
		// `a` and `b` are on either side of the branch step.
		let err = move_step(&f, "a", "b", true).unwrap_err();
		assert!(err.to_string().contains("branch"), "{err}");
		// Nothing follows a branch step in one line, and a branch step does not move.
		assert!(move_step(&f, "b", "pick", true).is_err());
		assert!(move_step(&f, "pick", "a", false).is_err());
	}

	#[test]
	fn a_step_with_two_ways_in_is_refused() {
		let f = flow(json!([
			{ "id": "a", "type": "page", "next": "b" },
			{ "id": "side", "type": "page", "next": "b" },
			{ "id": "b", "type": "page", "next": "c" },
			{ "id": "c", "type": "commit", "next": "z" },
			{ "id": "z", "type": "finish" }
		]));
		let err = move_step(&f, "b", "a", false).unwrap_err();
		assert!(err.to_string().contains("more than one place"), "{err}");
	}

	#[test]
	fn unknown_steps_are_not_found() {
		let f = linear();
		assert!(matches!(
			move_step(&f, "nope", "welcome", true),
			Err(StudioError::NotFound(_))
		));
		assert!(move_step(&f, "welcome", "welcome", true).is_err());
	}
}

#[cfg(test)]
mod engine_tests {
	use std::path::Path;

	use crate::engine::EngineBackend;
	use crate::studio::testutil::copy_dir;

	use super::*;

	/// A studio on the real engine, open on a scratch copy of `lt-fizz` (which has DOS targets).
	fn engine_studio() -> (tempfile::TempDir, Studio) {
		let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/lt-fizz");
		let dir = tempfile::tempdir().unwrap();
		copy_dir(&src, dir.path());
		let studio = Studio::new(Box::new(EngineBackend));
		studio.open(dir.path()).unwrap();
		(dir, studio)
	}

	#[test]
	fn a_new_page_starts_with_a_layout_no_step_uses_and_an_empty_one_is_found() {
		let (_dir, s) = engine_studio();
		let view = s.get_flow("install").unwrap();
		let first = view.new_page_layout.clone();
		if let Some(id) = &first {
			let used = s
				.with_project(|p| {
					Ok(p.flows
						.values()
						.any(|f| f.steps.iter().any(|x| x.layout.as_deref() == Some(id))))
				})
				.unwrap();
			assert!(!used, "{id} is used");
		}
		// A page saved with an empty layout (the editor's "(none)") is reported.
		let mut flow = view.flow;
		flow.steps[0].layout = Some(String::new());
		let view = s
			.set_flow("install", flow, "No layout", Source::Ui)
			.unwrap();
		let hit = view
			.errors
			.iter()
			.find(|p| p.code.as_deref() == Some("page-without-layout"))
			.unwrap_or_else(|| panic!("{:?}", view.errors));
		assert_eq!(hit.step.as_deref(), Some(view.flow.steps[0].id.as_str()));
	}

	#[test]
	fn the_flow_view_carries_the_engines_problems_with_their_step() {
		let (_dir, s) = engine_studio();
		let view = s.get_flow("install").unwrap();
		assert!(view.errors.is_empty(), "{:?}", view.errors);
		assert_eq!(view.rows.len(), view.flow.steps.len());

		let mut flow = view.flow;
		flow.steps[0].when = Some("state.x ==".into());
		let sound = flow
			.steps
			.iter_mut()
			.find(|x| x.id == "sound-card")
			.unwrap();
		sound.on_enter = Some("scripts/sound-setup.lua#detect".into());
		sound.when = Some("'nope' in components".into());
		let view = s.set_flow("install", flow, "Break it", Source::Ui).unwrap();
		let at = |step: &str| -> Vec<&str> {
			view.errors
				.iter()
				.filter(|p| p.step.as_deref() == Some(step))
				.map(|p| p.message.as_str())
				.collect()
		};
		assert!(
			at("welcome").iter().any(|m| m.contains("state.x ==")),
			"{:?}",
			view.errors
		);
		let on_sound = at("sound-card");
		assert!(on_sound.iter().any(|m| m.contains("nope")), "{on_sound:?}");
		assert!(
			on_sound.iter().any(|m| m.contains("no Lua")),
			"{on_sound:?}"
		);
		// One problem per message and step, not one per target.
		let mut seen = std::collections::BTreeSet::new();
		assert!(
			view.errors
				.iter()
				.all(|p| seen.insert((&p.message, &p.step)))
		);
	}

	#[test]
	fn a_move_is_one_undo_and_a_refusal_changes_nothing() {
		let (_dir, s) = engine_studio();
		let before = s.get_flow("install").unwrap();
		let first = before.rows[0].id.clone();
		let second = before.rows[1].id.clone();
		let moved = s
			.move_step("install", &second, &first, false, "Move", Source::Ui)
			.unwrap();
		assert_eq!(moved.rows[0].id, second);
		assert!(moved.errors.is_empty(), "{:?}", moved.errors);
		s.undo(Source::Ui).unwrap();
		assert_eq!(s.get_flow("install").unwrap().flow, before.flow);

		let commit = before
			.flow
			.steps
			.iter()
			.find(|x| x.kind == StepType::Commit)
			.unwrap();
		let history = s.history().entries.len();
		assert!(
			s.move_step("install", &commit.id, &first, false, "Move", Source::Ui)
				.is_err()
		);
		assert_eq!(s.history().entries.len(), history);
	}
}
