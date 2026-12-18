// Moving and inserting layout nodes: which drops are legal is decided here, from the node schema, and each one is one undo entry.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The Layouts screen's drag, keys and insert palette only say where a node should go. This module
//! holds the rules: a container takes only the kinds its entry in the node schema (`li-model`)
//! lists, the root never moves, a node never goes into itself, and a refused drop says why. A move
//! or an insert is one change to the layout, so one Undo reverses the whole gesture.

use li_model::{Layout, Node, node_schema};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{ErrorKind, StudioError};
use crate::history::Source;
use crate::resolve::node_at_mut;
use crate::studio::Studio;

/// Where a node lands relative to the node it is dropped on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum Placement {
	/// As the last child of the target.
	Inside,
	/// As the sibling just before the target.
	Before,
	/// As the sibling just after the target.
	After,
	/// For an insert only: inside the target when it accepts every node, otherwise just after it.
	Auto,
}

impl Placement {
	/// Reads the wire name: `inside`, `before`, `after` or `auto`.
	pub fn parse(name: &str) -> Result<Self, StudioError> {
		match name {
			"inside" => Ok(Self::Inside),
			"before" => Ok(Self::Before),
			"after" => Ok(Self::After),
			"auto" => Ok(Self::Auto),
			other => Err(StudioError::invalid(
				"placement",
				format!("`{other}` is not `inside`, `before`, `after` or `auto`"),
			)),
		}
	}
}

/// The layout after a move or an insert, and where the node (the first one, for an insert) now is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct NodeEdit {
	pub layout: Layout,
	/// Child indexes from the root.
	pub path: Vec<usize>,
}

fn refused(message: String) -> StudioError {
	StudioError::new(ErrorKind::InvalidInput, message)
}

/// A node as a person reads it in a message: its kind and, when it has one, its label.
fn name_of(node: &Node) -> String {
	let text = ["title", "label", "text"]
		.iter()
		.find_map(|k| node.props.get(*k).and_then(Value::as_str))
		.filter(|s| !s.is_empty());
	match text {
		Some(t) => format!("{} '{t}'", node.kind),
		None => node.kind.clone(),
	}
}

fn node_at<'a>(root: &'a Node, path: &[usize]) -> Option<&'a Node> {
	let mut node = root;
	for &i in path {
		node = node.children.get(i)?;
	}
	Some(node)
}

/// Where a placement lands: the parent's path and the index among its children, before any removal.
fn destination(
	root: &Node,
	target: &[usize],
	placement: Placement,
	kinds: &[&str],
) -> Result<(Vec<usize>, usize), StudioError> {
	let target_node = node_at(root, target)
		.ok_or_else(|| StudioError::NotFound(format!("node {target:?} in the layout")))?;
	let schema = node_schema();
	let placement = match placement {
		Placement::Auto => {
			let all = kinds.iter().all(|k| schema.accepts(&target_node.kind, k));
			if all || target.is_empty() {
				Placement::Inside
			} else {
				Placement::After
			}
		}
		other => other,
	};
	let (parent, index) = match placement {
		Placement::Inside => (target.to_vec(), target_node.children.len()),
		Placement::Before | Placement::After => {
			let Some((last, parent)) = target.split_last() else {
				return Err(refused(format!(
					"Nothing goes beside the root {}: drop it inside instead.",
					target_node.kind
				)));
			};
			(
				parent.to_vec(),
				if placement == Placement::Before {
					*last
				} else {
					last + 1
				},
			)
		}
		Placement::Auto => unreachable!("resolved above"),
	};
	let parent_node = node_at(root, &parent).expect("the parent of an existing node exists");
	for kind in kinds {
		if !schema.accepts(&parent_node.kind, kind) {
			return Err(refused(
				if schema
					.kind(&parent_node.kind)
					.is_some_and(|k| k.is_container())
				{
					format!("A {} does not take a {kind} as a child.", parent_node.kind)
				} else {
					format!(
						"A {} holds no children, so a {kind} cannot go inside it.",
						parent_node.kind
					)
				},
			));
		}
	}
	Ok((parent, index))
}

/// Moves the node at `path` to `target` by `placement`. The result's path is where the node is now.
pub fn move_in_layout(
	layout: &Layout,
	path: &[usize],
	target: &[usize],
	placement: Placement,
) -> Result<NodeEdit, StudioError> {
	if placement == Placement::Auto {
		return Err(StudioError::invalid(
			"placement",
			"a move is `inside`, `before` or `after`",
		));
	}
	let Some((&from, from_parent)) = path.split_last() else {
		return Err(refused("The root cannot be moved.".into()));
	};
	let node = node_at(&layout.root, path)
		.ok_or_else(|| StudioError::NotFound(format!("node {path:?} in the layout")))?;
	if target.starts_with(path) {
		return Err(refused(format!(
			"A {} cannot go into itself.",
			name_of(node)
		)));
	}
	let (mut parent, mut index) = destination(&layout.root, target, placement, &[&node.kind])?;
	// Taking the node out shifts what lay after it among its siblings.
	if parent == from_parent {
		if index > from {
			index -= 1;
		}
	} else if parent.len() > from_parent.len()
		&& parent.starts_with(from_parent)
		&& parent[from_parent.len()] > from
	{
		parent[from_parent.len()] -= 1;
	}
	let mut out = layout.clone();
	let owner = node_at_mut(&mut out.root, from_parent).expect("checked above");
	let moved = owner.children.remove(from);
	let new_parent = node_at_mut(&mut out.root, &parent).expect("destination checked");
	new_parent.children.insert(index, moved);
	parent.push(index);
	Ok(NodeEdit {
		layout: out,
		path: parent,
	})
}

/// Inserts `nodes` at `target` by `placement`. The result's path is the first node added.
pub fn insert_in_layout(
	layout: &Layout,
	target: &[usize],
	placement: Placement,
	nodes: Vec<Node>,
) -> Result<NodeEdit, StudioError> {
	if nodes.is_empty() {
		return Err(StudioError::invalid("nodes", "there is nothing to insert"));
	}
	let kinds: Vec<&str> = nodes.iter().map(|n| n.kind.as_str()).collect();
	let (mut parent, index) = destination(&layout.root, target, placement, &kinds)?;
	let mut out = layout.clone();
	let owner = node_at_mut(&mut out.root, &parent).expect("destination checked");
	for (offset, node) in nodes.into_iter().enumerate() {
		owner.children.insert(index + offset, node);
	}
	parent.push(index);
	Ok(NodeEdit {
		layout: out,
		path: parent,
	})
}

impl Studio {
	/// Moves a node of layout `id` to `target` by `placement` as one history entry, or refuses with
	/// the reason and changes nothing.
	pub fn move_node(
		&self,
		id: &str,
		path: &[usize],
		target: &[usize],
		placement: Placement,
		label: &str,
		source: Source,
	) -> Result<NodeEdit, StudioError> {
		let layout = self.get_layout(id, None)?;
		let edit = move_in_layout(&layout, path, target, placement)?;
		let saved = self.set_layout(id, edit.layout, label, source)?;
		Ok(NodeEdit {
			layout: saved,
			path: edit.path,
		})
	}

	/// Inserts nodes into layout `id` at `target` by `placement` as one history entry, or refuses
	/// with the reason and changes nothing.
	pub fn insert_node(
		&self,
		id: &str,
		target: &[usize],
		placement: Placement,
		nodes: Vec<Node>,
		label: &str,
		source: Source,
	) -> Result<NodeEdit, StudioError> {
		let layout = self.get_layout(id, None)?;
		let edit = insert_in_layout(&layout, target, placement, nodes)?;
		let saved = self.set_layout(id, edit.layout, label, source)?;
		Ok(NodeEdit {
			layout: saved,
			path: edit.path,
		})
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use serde_json::json;

	fn node(kind: &str, children: Vec<Node>) -> Node {
		Node {
			kind: kind.into(),
			bind: None,
			props: Default::default(),
			children,
			overrides: Default::default(),
		}
	}

	fn labelled(kind: &str, label: &str) -> Node {
		let mut n = node(kind, vec![]);
		n.props.insert("label".into(), json!(label));
		n
	}

	/// window[ text, stack[ button Back, button Next ], button Cancel ]
	fn sample() -> Layout {
		Layout {
			schema: None,
			version: 1,
			id: "t".into(),
			root: node(
				"window",
				vec![
					node("text", vec![]),
					node(
						"stack",
						vec![labelled("button", "Back"), labelled("button", "Next")],
					),
					labelled("button", "Cancel"),
				],
			),
		}
	}

	fn kinds(layout: &Layout, path: &[usize]) -> Vec<String> {
		node_at(&layout.root, path)
			.unwrap()
			.children
			.iter()
			.map(|c| c.kind.clone())
			.collect()
	}

	#[test]
	fn a_button_moves_into_a_container_that_takes_it() {
		let edit = move_in_layout(&sample(), &[2], &[1], Placement::Inside).unwrap();
		assert_eq!(edit.path, vec![1, 2]);
		assert_eq!(kinds(&edit.layout, &[1]), ["button", "button", "button"]);
		assert_eq!(kinds(&edit.layout, &[]), ["text", "stack"]);
	}

	#[test]
	fn a_move_among_siblings_lands_where_the_indicator_said() {
		// Before the first sibling, and after the last, in a list the move shortens by one.
		let up = move_in_layout(&sample(), &[2], &[0], Placement::Before).unwrap();
		assert_eq!(up.path, vec![0]);
		assert_eq!(kinds(&up.layout, &[]), ["button", "text", "stack"]);
		let down = move_in_layout(&sample(), &[0], &[2], Placement::After).unwrap();
		assert_eq!(down.path, vec![2]);
		assert_eq!(kinds(&down.layout, &[]), ["stack", "button", "text"]);
	}

	#[test]
	fn a_path_into_a_later_sibling_is_corrected_for_the_removal() {
		// The text at [0] goes inside the stack at [1]; once it is gone the stack is at [0].
		let edit = move_in_layout(&sample(), &[0], &[1], Placement::Inside).unwrap();
		assert_eq!(edit.path, vec![0, 2]);
		assert_eq!(kinds(&edit.layout, &[0]), ["button", "button", "text"]);
	}

	#[test]
	fn a_drop_the_schema_refuses_says_why_and_changes_nothing() {
		let layout = sample();
		let err = move_in_layout(&layout, &[2], &[0], Placement::Inside).unwrap_err();
		assert!(err.to_string().contains("holds no children"), "{err}");
		let err = move_in_layout(&layout, &[1], &[1], Placement::Inside).unwrap_err();
		assert!(err.to_string().contains("into itself"), "{err}");
		let err = move_in_layout(&layout, &[1, 0], &[1, 0, 0], Placement::Inside).unwrap_err();
		assert!(err.to_string().contains("into itself"), "{err}");
		assert!(move_in_layout(&layout, &[], &[1], Placement::Inside).is_err());
		let err = move_in_layout(&layout, &[2], &[], Placement::Before).unwrap_err();
		assert!(err.to_string().contains("root"), "{err}");
		// A window is not a child of a stack.
		let mut odd = sample();
		odd.root.children.push(node("window", vec![]));
		assert!(move_in_layout(&odd, &[3], &[1], Placement::Inside).is_err());
	}

	#[test]
	fn an_insert_goes_inside_a_container_and_after_a_leaf() {
		let inside = insert_in_layout(
			&sample(),
			&[1],
			Placement::Auto,
			vec![labelled("button", "Help")],
		)
		.unwrap();
		assert_eq!(inside.path, vec![1, 2]);
		let after = insert_in_layout(
			&sample(),
			&[2],
			Placement::Auto,
			vec![node("text", vec![]), node("text", vec![])],
		)
		.unwrap();
		assert_eq!(after.path, vec![3]);
		assert_eq!(kinds(&after.layout, &[]).len(), 5);
		assert!(
			insert_in_layout(
				&sample(),
				&[2],
				Placement::Inside,
				vec![node("text", vec![])]
			)
			.is_err()
		);
		assert!(insert_in_layout(&sample(), &[1], Placement::Auto, vec![]).is_err());
	}

	#[test]
	fn a_move_through_the_studio_is_one_entry_and_one_undo_reverses_it() {
		use crate::studio::testutil::open_example;
		let (_d, s, _r) = open_example("neutral");
		let before = s.get_layout("welcome", None).unwrap();
		let edit = s
			.insert_node(
				"welcome",
				&[],
				Placement::Inside,
				vec![labelled("button", "Help")],
				"Insert button",
				Source::Ui,
			)
			.unwrap();
		let count = before.root.children.len();
		assert_eq!(edit.layout.root.children.len(), count + 1);
		let moved = s
			.move_node(
				"welcome",
				&edit.path,
				&[0],
				Placement::Before,
				"Move",
				Source::Ui,
			)
			.unwrap();
		assert_eq!(moved.path, vec![0]);
		let refused = s.move_node("welcome", &[], &[0], Placement::Inside, "No", Source::Ui);
		assert!(refused.is_err());
		s.undo(Source::Ui).unwrap();
		s.undo(Source::Ui).unwrap();
		assert_eq!(s.get_layout("welcome", None).unwrap(), before);
	}
}
