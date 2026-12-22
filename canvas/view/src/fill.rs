// A layout node's properties, `{name}` placeholders and the paths the engine names nodes by.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::collections::BTreeMap;

use li_model::Node;
use serde_json::Value;

/// A property, if the node has it.
pub fn prop<'a>(node: &'a Node, key: &str) -> Option<&'a Value> {
	node.props.get(key)
}

/// A string property, or the empty string.
pub fn text<'a>(node: &'a Node, key: &str) -> &'a str {
	prop(node, key).and_then(Value::as_str).unwrap_or("")
}

/// A number property, or `fallback`.
pub fn number(node: &Node, key: &str, fallback: f64) -> f64 {
	prop(node, key).and_then(Value::as_f64).unwrap_or(fallback)
}

/// Whether a boolean property is true.
pub fn flag(node: &Node, key: &str) -> bool {
	prop(node, key).and_then(Value::as_bool).unwrap_or(false)
}

/// The node's `region`: `side`, `footer`, `status`, or the empty string for the body.
pub fn region(node: &Node) -> &str {
	text(node, "region")
}

/// Replaces `{name}` with its value, leaving a name with no value as it is (the renderer's rule).
pub fn placeholders(template: &str, vars: &BTreeMap<String, String>) -> String {
	let mut out = String::with_capacity(template.len());
	let mut rest = template;
	while let Some(open) = rest.find('{') {
		out.push_str(&rest[..open]);
		let after = &rest[open + 1..];
		let close = after.find('}');
		let name = close.map(|end| &after[..end]);
		match name {
			Some(name) if is_name(name) => {
				match vars.get(name) {
					Some(value) => out.push_str(value),
					None => {
						out.push('{');
						out.push_str(name);
						out.push('}');
					}
				}
				rest = &after[name.len() + 1..];
			}
			_ => {
				out.push('{');
				rest = after;
			}
		}
	}
	out.push_str(rest);
	out
}

fn is_name(name: &str) -> bool {
	!name.is_empty()
		&& name
			.chars()
			.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

/// The path of the child at `index` under the node at `parent`: child indexes from the root
/// joined by `.`, the root being the empty string (`PageView::disabled` names nodes this way).
pub fn child_path(parent: &str, index: usize) -> String {
	if parent.is_empty() {
		index.to_string()
	} else {
		format!("{parent}.{index}")
	}
}

/// Every node under `root` with its path, in tree order.
pub fn paths(root: &Node) -> Vec<(&Node, String)> {
	fn walk<'a>(node: &'a Node, path: String, out: &mut Vec<(&'a Node, String)>) {
		for (index, child) in node.children.iter().enumerate() {
			walk(child, child_path(&path, index), out);
		}
		out.push((node, path));
	}
	let mut out = Vec::new();
	walk(root, String::new(), &mut out);
	out
}

#[cfg(test)]
mod tests {
	use super::*;

	fn vars() -> BTreeMap<String, String> {
		BTreeMap::from([
			("product.name".to_string(), "Lt. Fizz".to_string()),
			("install.size".to_string(), "12 MB".to_string()),
		])
	}

	#[test]
	fn placeholders_fill_known_names_and_keep_the_rest() {
		assert_eq!(
			placeholders("Welcome to {product.name}", &vars()),
			"Welcome to Lt. Fizz"
		);
		assert_eq!(
			placeholders("{nope} {install.size}", &vars()),
			"{nope} 12 MB"
		);
		assert_eq!(placeholders("a { b } {", &vars()), "a { b } {");
		assert_eq!(placeholders("", &vars()), "");
	}

	#[test]
	fn paths_are_child_indexes_joined_by_dots() {
		let tree: Node = serde_json::from_value(serde_json::json!({
			"kind": "window",
			"children": [{ "kind": "stack", "children": [{ "kind": "text" }, { "kind": "button" }] }]
		}))
		.unwrap();
		let found: Vec<(String, String)> = paths(&tree)
			.into_iter()
			.map(|(node, path)| (node.kind.clone(), path))
			.collect();
		assert!(found.contains(&("window".into(), String::new())));
		assert!(found.contains(&("button".into(), "0.1".into())));
	}
}
