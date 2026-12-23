// Loads an example `installer/` project into li-model types for the consistency tests.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use li_model::{ComponentsFile, Flow, InstallerFile, Layout, ThemeFile};

/// Every example project, relative to the repository root.
pub const EXAMPLES: &[&str] = &[
	"planboard",
	"lt-fizz",
	"neutral",
	"tauri-notes",
	"startup-helper",
];

/// An example project read from disk.
pub struct Example {
	pub name: String,
	pub dir: PathBuf,
	pub installer: InstallerFile,
	pub components: ComponentsFile,
	pub flows: BTreeMap<String, Flow>,
	pub layouts: BTreeMap<String, Layout>,
	pub themes: BTreeMap<String, ThemeFile>,
}

/// The `examples/` directory of the repository.
pub fn examples_root() -> PathBuf {
	Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

fn read(path: &Path) -> String {
	fs::read_to_string(path).unwrap_or_else(|e| panic!("reading {}: {e}", path.display()))
}

fn files_in(dir: &Path, suffix: &str) -> Vec<PathBuf> {
	let mut out: Vec<PathBuf> = fs::read_dir(dir)
		.unwrap_or_else(|e| panic!("listing {}: {e}", dir.display()))
		.map(|e| e.expect("directory entry").path())
		.filter(|p| {
			p.file_name()
				.and_then(|n| n.to_str())
				.is_some_and(|n| n.ends_with(suffix))
		})
		.collect();
	out.sort();
	out
}

impl Example {
	pub fn load(name: &str) -> Example {
		let dir = examples_root().join(name).join("installer");
		let installer = toml::from_str(&read(&dir.join("installer.toml")))
			.unwrap_or_else(|e| panic!("{name}: installer.toml: {e}"));
		let components = toml::from_str(&read(&dir.join("components.toml")))
			.unwrap_or_else(|e| panic!("{name}: components.toml: {e}"));
		let mut flows = BTreeMap::new();
		for path in files_in(&dir.join("flows"), ".flow.json") {
			let flow: Flow = serde_json::from_str(&read(&path))
				.unwrap_or_else(|e| panic!("{}: {e}", path.display()));
			flows.insert(flow.id.clone(), flow);
		}
		let mut layouts = BTreeMap::new();
		for path in files_in(&dir.join("layouts"), ".layout.json") {
			let layout: Layout = serde_json::from_str(&read(&path))
				.unwrap_or_else(|e| panic!("{}: {e}", path.display()));
			layouts.insert(layout.id.clone(), layout);
		}
		let mut themes = BTreeMap::new();
		for entry in fs::read_dir(dir.join("themes")).expect("themes directory") {
			let theme_dir = entry.expect("theme entry").path();
			let file: ThemeFile = toml::from_str(&read(&theme_dir.join("theme.toml")))
				.unwrap_or_else(|e| panic!("{}: theme.toml: {e}", theme_dir.display()));
			themes.insert(file.theme.id.clone(), file);
		}
		Example {
			name: name.to_owned(),
			dir,
			installer,
			components,
			flows,
			layouts,
			themes,
		}
	}

	/// The files a `dist/` rule matches for a target, supporting `*` in the file name.
	pub fn expand_source(&self, from: &str, target_id: &str) -> Vec<PathBuf> {
		let pattern = from.replace("{target}", target_id);
		let path = self.dir.join(&pattern);
		let (Some(parent), Some(file)) = (path.parent(), path.file_name().and_then(|n| n.to_str()))
		else {
			return Vec::new();
		};
		let Ok(entries) = fs::read_dir(parent) else {
			return Vec::new();
		};
		let mut out: Vec<PathBuf> = entries
			.filter_map(Result::ok)
			.map(|e| e.path())
			.filter(|p| {
				p.file_name()
					.and_then(|n| n.to_str())
					.is_some_and(|n| wildcard(file, n))
			})
			.collect();
		out.sort();
		out
	}
}

/// Matches `name` against a pattern whose only metacharacter is `*`.
pub fn wildcard(pattern: &str, name: &str) -> bool {
	let parts: Vec<&str> = pattern.split('*').collect();
	if parts.len() == 1 {
		return pattern == name;
	}
	let (first, last) = (parts[0], parts[parts.len() - 1]);
	if name.len() < first.len() + last.len() || !name.starts_with(first) || !name.ends_with(last) {
		return false;
	}
	let mut rest = &name[first.len()..name.len() - last.len()];
	for mid in &parts[1..parts.len() - 1] {
		match rest.find(mid) {
			Some(i) => rest = &rest[i + mid.len()..],
			None => return false,
		}
	}
	true
}

/// Words that belong to the end of an install, never to the end of an uninstall.
const INSTALL_WORDS: &[&str] = &[
	"is ready",
	"is installed",
	"is complete. thank",
	"setup complete",
	"installing",
	"open readme",
];

/// Why `layout` cannot be the last page of an uninstall: an empty list means it says the product
/// was removed, and shows nothing that belongs to an install (its words, a launch option or its
/// step list). Every renderer override is read as well as the page itself.
pub fn uninstall_page_problems(layout: &Layout) -> Vec<String> {
	fn visit(node: &li_model::Node, says_removed: &mut bool, problems: &mut Vec<String>) {
		for key in ["title", "label", "text"] {
			let Some(text) = node.props.get(key).and_then(|v| v.as_str()) else {
				continue;
			};
			let lower = text.to_lowercase();
			*says_removed |= key == "text" && lower.contains("removed");
			if INSTALL_WORDS.iter().any(|w| lower.contains(w)) {
				problems.push(format!("says \"{text}\""));
			}
		}
		if node.bind.as_deref() == Some("finish.launch") {
			problems.push("offers to start the product".to_owned());
		}
		if node.props.get("role").and_then(|v| v.as_str()) == Some("step-item") {
			problems.push("lists the install's steps".to_owned());
		}
		for child in &node.children {
			visit(child, says_removed, problems);
		}
	}
	let mut problems = Vec::new();
	let mut says_removed = false;
	visit(&layout.root, &mut says_removed, &mut problems);
	for (renderer, over) in &layout.root.overrides {
		let mut over_says_removed = false;
		visit(over, &mut over_says_removed, &mut problems);
		if !over_says_removed {
			problems.push(format!(
				"the `{renderer}` override does not say it was removed"
			));
		}
	}
	if !says_removed {
		problems.push("does not say the product was removed".to_owned());
	}
	problems
}

/// Words that belong to an install's progress page, never to an uninstall's.
const INSTALL_PROGRESS_WORDS: &[&str] = &[
	"install",
	"copying",
	"made room",
	"checked the download",
	"adding",
	"registering",
	"product highlights",
];

/// Why `layout` cannot be the progress page of an uninstall: an empty list means it says something
/// is being removed, and shows nothing that belongs to an install (its words, the free space it
/// leaves, its highlights or a list or count of steps). Every renderer override is read as well as
/// the page itself. "Uninstall" is not an install word.
pub fn uninstall_progress_problems(layout: &Layout) -> Vec<String> {
	fn visit(node: &li_model::Node, says_removing: &mut bool, problems: &mut Vec<String>) {
		for key in ["title", "label", "text", "caption"] {
			let Some(text) = node.props.get(key).and_then(|v| v.as_str()) else {
				continue;
			};
			let lower = text.to_lowercase().replace("uninstall", "");
			*says_removing |= lower.contains("removing");
			if INSTALL_PROGRESS_WORDS.iter().any(|w| lower.contains(w)) {
				problems.push(format!("says \"{text}\""));
			}
		}
		let prop = |key: &str| node.props.get(key).and_then(|v| v.as_str());
		if matches!(prop("role"), Some("step-item" | "task" | "steps")) {
			problems.push("lists or counts the install's steps".to_owned());
		}
		if node.kind == "billboard" {
			problems.push("shows the install's highlights".to_owned());
		}
		for child in &node.children {
			visit(child, says_removing, problems);
		}
	}
	let mut problems = Vec::new();
	let mut says_removing = false;
	visit(&layout.root, &mut says_removing, &mut problems);
	for (renderer, over) in &layout.root.overrides {
		let mut over_says_removing = false;
		visit(over, &mut over_says_removing, &mut problems);
		if !over_says_removing {
			problems.push(format!(
				"the `{renderer}` override does not say it is removing"
			));
		}
	}
	if !says_removing {
		problems.push("does not say the product is being removed".to_owned());
	}
	problems
}

#[cfg(test)]
mod tests {
	use super::wildcard;

	#[test]
	fn wildcard_matches() {
		assert!(wildcard("FIZZ*", "FIZZ.EXE"));
		assert!(wildcard("*.DRV", "SBPRO.DRV"));
		assert!(wildcard("a*b*c", "aXXbYYc"));
		assert!(!wildcard("*.DRV", "SBPRO.EXE"));
		assert!(wildcard("exact", "exact"));
		assert!(!wildcard("exact", "exact2"));
	}
}
