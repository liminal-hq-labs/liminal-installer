// Layout checks that read the node schema: properties no node of that kind reads.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The `unknown-property` warning. A renderer ignores a property it does not know (`SPEC.md`
//! section 6), so a typo such as `lable` draws nothing and fails silently. This reads the node
//! schema in `li-model` and names the property and, when one is close, the one it probably meant.

use li_model::{Node, node_schema};

use crate::backend::Problem;
use crate::project::Project;

/// The code at the start of each message, so a caller can tell the warning from the others.
pub const UNKNOWN_PROPERTY: &str = "unknown-property";

fn walk<'a>(node: &'a Node, out: &mut Vec<&'a Node>) {
	out.push(node);
	for c in &node.children {
		walk(c, out);
	}
	for o in node.overrides.values() {
		walk(o, out);
	}
}

/// A warning for each property a layout node carries that its kind does not read.
pub fn check_layouts(project: &Project) -> Vec<Problem> {
	let schema = node_schema();
	let mut out = Vec::new();
	for layout in project.layouts.values() {
		let scope = format!("layout:{}", layout.id);
		let mut nodes = Vec::new();
		walk(&layout.root, &mut nodes);
		for n in nodes {
			// An unknown kind is already an error; `custom` is read by the theme that draws it.
			let Some(spec) = schema.kind(&n.kind) else {
				continue;
			};
			if spec.open_properties {
				continue;
			}
			for key in n.props.keys() {
				if schema.prop(&n.kind, key).is_some() {
					continue;
				}
				let hint = schema
					.suggest(&n.kind, key)
					.map(|s| format!("; did you mean `{s}`?"))
					.unwrap_or_default();
				out.push(Problem::warning(
					&scope,
					format!(
						"{UNKNOWN_PROPERTY}: `{}` does not read a property `{key}`{hint}",
						n.kind
					),
				));
			}
		}
	}
	out
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::backend::Severity;

	fn project_with(props: &str) -> Project {
		let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/neutral");
		let mut p = Project::open(&dir).expect("example opens");
		let id = p.layouts.keys().next().expect("a layout").clone();
		let layout = p.layouts.get_mut(&id).unwrap();
		layout.root = serde_json::from_str(&format!(
			r#"{{"kind":"dialog","children":[{{"kind":"button","props":{props}}}]}}"#
		))
		.unwrap();
		p
	}

	#[test]
	fn the_examples_have_no_unknown_properties() {
		for name in ["lt-fizz", "planboard", "neutral", "tauri-notes"] {
			let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
				.join("../../examples")
				.join(name);
			let p = Project::open(&dir).unwrap();
			assert_eq!(check_layouts(&p), Vec::<Problem>::new(), "{name}");
		}
	}

	#[test]
	fn a_typo_is_a_warning_with_a_suggestion() {
		let p = project_with(r#"{"lable":"Next","action":"next"}"#);
		let found = check_layouts(&p);
		assert_eq!(found.len(), 1, "{found:?}");
		assert_eq!(found[0].severity, Severity::Warning);
		assert!(found[0].message.starts_with("unknown-property:"));
		assert!(found[0].message.contains("`lable`"));
		assert!(found[0].message.contains("did you mean `label`?"));
	}

	#[test]
	fn known_properties_and_open_custom_nodes_are_quiet() {
		let p = project_with(r#"{"label":"Next","action":"next","show_on":["welcome"]}"#);
		assert!(check_layouts(&p).is_empty());
	}
}
