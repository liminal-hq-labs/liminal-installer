// The values a run's pages may name in `{placeholders}`, for the terminal.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use li_engine::{State, expand_sources, select_components};
use serde_json::{Value, json};

use crate::cli::{UiContext, components_from};

/// A size as a person reads it, such as `61 MB`.
pub fn human(bytes: u64) -> String {
	const KB: f64 = 1024.0;
	let b = bytes as f64;
	if b < KB * KB {
		format!("{:.0} KB", (b / KB).max(if bytes > 0 { 1.0 } else { 0.0 }))
	} else if b < KB * KB * KB {
		let mb = b / (KB * KB);
		if mb < 10.0 {
			format!("{mb:.1} MB")
		} else {
			format!("{mb:.0} MB")
		}
	} else {
		format!("{:.1} GB", b / (KB * KB * KB))
	}
}

/// What the pages of one run may name: the product, the target, and the size of what is ticked.
#[derive(Debug, Clone, Default)]
pub struct Words {
	fixed: Vec<(String, String)>,
	install_dir: String,
	/// Per component of the target: its id, whether it is in without a word from the person,
	/// whether it always is, and its bytes.
	components: Vec<(String, bool, bool, u64)>,
}

impl Words {
	pub fn new(cx: &UiContext) -> Self {
		let p = &cx.project.installer.product;
		let on = select_components(cx.project, &cx.target.id, None).unwrap_or_default();
		let components = cx
			.project
			.components
			.components
			.iter()
			.filter(|c| c.applies_to(&cx.target.id))
			.map(|c| {
				let bytes = cx.payload.map_or(0, |payload| {
					c.files
						.iter()
						.flat_map(|rule| {
							expand_sources(payload, &rule.from.replace("{target}", &cx.target.id))
						})
						.map(|(from, _)| payload.size(&from).unwrap_or(0))
						.sum()
				});
				(c.id.clone(), on.contains(&c.id), c.required, bytes)
			})
			.collect();
		Words {
			fixed: [
				("product.id", p.id.clone()),
				("product.name", p.name.clone()),
				("product.publisher", p.publisher.clone()),
				("product.version", cx.version.to_owned()),
				("target.id", cx.target.full_id()),
				("target.renderer", cx.target.renderer.clone()),
			]
			.map(|(k, v)| (k.to_owned(), v))
			.to_vec(),
			install_dir: cx.install_dir.to_string_lossy().into_owned(),
			components,
		}
	}

	/// The values for a page shown with `state`, and what its controls are bound to under the
	/// names every window uses: `install.path` for the flow's `install_dir`, and
	/// `components.selected` for its `components`.
	pub fn values(&self, state: &State) -> Vec<(String, Value)> {
		let chosen = components_from(state);
		let selected: Vec<_> = self
			.components
			.iter()
			.filter(|(id, on, required, _)| {
				*required || chosen.as_ref().map_or(*on, |ids| ids.contains(id))
			})
			.collect();
		let mut out: Vec<(String, Value)> = self
			.fixed
			.iter()
			.map(|(k, v)| (k.clone(), json!(v)))
			.collect();
		let dir = state
			.get("install_dir")
			.cloned()
			.unwrap_or_else(|| json!(self.install_dir));
		out.push(("install.path".into(), dir));
		out.push((
			"install.size".into(),
			json!(human(selected.iter().map(|c| c.3).sum())),
		));
		if !self.components.is_empty() {
			out.push((
				"components.selected".into(),
				json!(selected.iter().map(|c| &c.0).collect::<Vec<_>>()),
			));
		}
		out
	}
}

/// Takes the names the windows use back into the names the flow reads, once a page is answered.
pub fn settle(state: &mut State) {
	for (shown, meant) in [
		("components.selected", "components"),
		("install.path", "install_dir"),
	] {
		if let Some(v) = state.get(shown).cloned() {
			state.insert(meant.into(), v);
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn words() -> Words {
		Words {
			fixed: vec![("product.name".into(), "Thing".into())],
			install_dir: "/a".into(),
			components: vec![
				("main".into(), true, true, 60 << 20),
				("more".into(), false, false, 5 << 20),
			],
		}
	}

	fn value(state: &State, name: &str) -> Value {
		words()
			.values(state)
			.into_iter()
			.find(|(k, _)| k == name)
			.unwrap()
			.1
	}

	#[test]
	fn the_size_is_that_of_what_is_ticked() {
		let mut state = State::new();
		assert_eq!(value(&state, "product.name"), json!("Thing"));
		assert_eq!(value(&state, "install.size"), json!("60 MB"));
		assert_eq!(value(&state, "components.selected"), json!(["main"]));
		state.insert("components".into(), json!(["more"]));
		assert_eq!(value(&state, "install.size"), json!("65 MB"));
		assert_eq!(
			value(&state, "components.selected"),
			json!(["main", "more"])
		);
	}

	#[test]
	fn a_tick_and_a_folder_reach_the_names_the_flow_reads() {
		let mut state = State::new();
		state.insert("install_dir".into(), json!("/a"));
		state.insert("components.selected".into(), json!(["main", "more"]));
		state.insert("install.path".into(), json!("/b"));
		settle(&mut state);
		assert_eq!(state["components"], json!(["main", "more"]));
		assert_eq!(state["install_dir"], json!("/b"));
	}
}
