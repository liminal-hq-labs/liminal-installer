// The colour overrides a theme may carry for the Lintel window, and the check of them.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A theme folder may hold `canvas/light.json` and `canvas/dark.json`, colour roles only:
//!
//! ```json
//! { "name": "Mine", "base": "afterglow-light", "roles": { "surface.app": "#f3f3f3" } }
//! ```
//!
//! `roles` is required; `name` and `base` are optional. No other key is read, so a file cannot
//! carry operations or layout. A role and a base are ones Lintel knows ([`CANVAS_ROLES`],
//! [`CANVAS_BASES`]) and a colour is `#rrggbb`.

use serde_json::Value;

/// The override files, below a theme's folder.
pub const CANVAS_THEME_FILES: [&str; 2] = ["canvas/light.json", "canvas/dark.json"];

/// The Lintel themes an override file may lie over.
pub const CANVAS_BASES: &[&str] = &[
	"afterglow",
	"afterglow-dark",
	"afterglow-charcoal",
	"afterglow-light",
	"afterglow-classic",
];

/// Every role Lintel accepts in an override, as `group.field`, in Lintel's order.
pub const CANVAS_ROLES: &[&str] = &[
	"surface.app",
	"surface.sidebar",
	"surface.panel",
	"surface.glass",
	"surface.card",
	"surface.card_hover",
	"surface.deep",
	"surface.faint",
	"surface.hover",
	"surface.hover_strong",
	"surface.input",
	"surface.modal",
	"surface.tooltip",
	"surface.code",
	"surface.raised",
	"surface.raised_high",
	"surface.raised_max",
	"surface.chrome",
	"surface.overlay",
	"text.bright",
	"text.primary",
	"text.secondary",
	"text.muted",
	"text.nav",
	"text.soft",
	"text.inverse",
	"text.link",
	"border.subtle",
	"border.card",
	"border.default",
	"border.strong",
	"border.focus",
	"accent.accent",
	"accent.interactive",
	"accent.focus_ring",
	"accent.brand_orange",
	"accent.brand_pink",
	"accent.brand_purple",
	"accent.brand_cyan",
	"accent.brand_blue",
	"accent.brand_green",
	"accent.brand_amber",
	"accent.brand_gold",
	"status.success",
	"status.warning",
	"status.error",
	"status.info",
	"syntax.text",
	"syntax.keyword",
	"syntax.string",
	"syntax.number",
	"syntax.comment",
	"chrome.bg_chrome",
	"chrome.bg_chrome_unfocused",
	"chrome.bg_raised",
	"chrome.bg_menu",
	"chrome.bg_shell",
	"chrome.bg_settings_pane",
	"chrome.bg_settings_nav",
	"chrome.text_primary",
	"chrome.text_secondary",
	"chrome.text_muted",
	"chrome.border_subtle",
	"chrome.accent",
	"chrome.accent_soft",
	"chrome.accent_contrast",
	"chrome.danger",
	"chrome.danger_fg",
	"chrome.focus_ring",
	"chrome.focus_ring_on_accent",
	"chrome.control_bg",
	"chrome.control_bg_hover",
	"chrome.window_close_hover_bg",
	"chrome.window_close_hover_fg",
	"chrome.scrim",
	"chrome.field_bg",
	"chrome.switch_off",
	"chrome.switch_thumb",
	"editor.keyword",
	"editor.function",
	"editor.string",
	"editor.number",
	"editor.atom",
	"editor.comment",
	"editor.definition",
	"editor.property",
	"editor.punct",
	"editor.error",
];

/// What is wrong with the text of an override file, one sentence for each problem; empty when it
/// is good.
pub fn problems(text: &str) -> Vec<String> {
	let value: Value = match serde_json::from_str(text) {
		Ok(value) => value,
		Err(e) => return vec![format!("it is not JSON: {e}")],
	};
	let Some(file) = value.as_object() else {
		return vec!["it is not a JSON object".to_owned()];
	};
	let mut out = Vec::new();
	for (key, value) in file {
		match key.as_str() {
			"name" if value.is_string() => {}
			"name" => out.push("`name` is not text".to_owned()),
			"base" => match value.as_str() {
				Some(base) if CANVAS_BASES.contains(&base) => {}
				_ => out.push(format!("`base` is {value}, which is not a Lintel theme")),
			},
			"roles" => {}
			other => out.push(format!("`{other}` is not a key of this file")),
		}
	}
	let Some(roles) = file.get("roles").and_then(Value::as_object) else {
		out.push("it has no `roles` object".to_owned());
		return out;
	};
	for (role, colour) in roles {
		if !CANVAS_ROLES.contains(&role.as_str()) {
			out.push(format!("`{role}` is not a theme role"));
		}
		if !colour.as_str().is_some_and(is_colour) {
			out.push(format!(
				"`{role}` is {colour}, which is not a `#rrggbb` colour"
			));
		}
	}
	out
}

fn is_colour(text: &str) -> bool {
	text.strip_prefix('#')
		.is_some_and(|hex| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn a_good_file_has_no_problems() {
		for text in [
			r##"{"name": "A", "base": "afterglow-light", "roles": {"surface.app": "#F3f3f3", "chrome.accent": "#005fb8"}}"##,
			r#"{"roles": {}}"#,
		] {
			assert_eq!(problems(text), Vec::<String>::new(), "{text}");
		}
	}

	#[test]
	fn bad_json_colours_roles_bases_and_keys_are_named() {
		for (text, needle) in [
			("{", "not JSON"),
			("[]", "not a JSON object"),
			("{}", "no `roles`"),
			(r#"{"roles": []}"#, "no `roles`"),
			(r#"{"roles": {"surface.app": "red"}}"#, "`#rrggbb`"),
			(r##"{"roles": {"surface.app": "#fff"}}"##, "`#rrggbb`"),
			(r#"{"roles": {"surface.app": 3}}"#, "`#rrggbb`"),
			(
				r##"{"roles": {"surface.nope": "#ffffff"}}"##,
				"not a theme role",
			),
			(r#"{"base": "mauve", "roles": {}}"#, "not a Lintel theme"),
			(r#"{"name": 1, "roles": {}}"#, "`name`"),
			(r#"{"layout": {}, "roles": {}}"#, "not a key"),
		] {
			let found = problems(text);
			assert!(
				found.iter().any(|p| p.contains(needle)),
				"{text}: {found:?}"
			);
		}
	}

	#[test]
	fn the_role_table_has_no_repeats() {
		let mut roles = CANVAS_ROLES.to_vec();
		roles.sort_unstable();
		roles.dedup();
		assert_eq!(roles.len(), CANVAS_ROLES.len());
	}
}
