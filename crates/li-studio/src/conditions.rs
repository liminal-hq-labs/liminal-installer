// Checking a condition as it is typed: the engine's parse, the span of the error and what to offer.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A `when`, a branch's `when` or a button's `enabled_when` is an expression the engine's `cond`
//! parser reads. [`check_condition`] parses it with that parser and says where it went wrong, which
//! components it names that the project lacks, and what a person could type next: the fields of
//! `target`, the project's components, the state the flow's layouts bind and the facts in `system`.
//! The page holds no copy of the grammar.

use std::collections::BTreeSet;

use li_engine::CondError;
use li_engine::cond;
use serde::Serialize;

use crate::error::StudioError;
use crate::layouts::list_binds;
use crate::project::Project;
use crate::studio::Studio;

/// Where a condition went wrong, in UTF-16 units as a page counts text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ConditionSpan {
	pub start: u32,
	pub end: u32,
}

/// One thing a person could type in a condition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ConditionCompletion {
	/// The text to put in, such as `state.licence.accepted` or `'sound' in components`.
	pub text: String,
	/// `target`, `component`, `state` or `system`.
	pub group: String,
	/// One line, in English.
	pub detail: String,
}

/// What checking a condition found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ConditionCheck {
	/// Whether the engine can read the condition.
	pub ok: bool,
	/// Why it cannot, in the engine's words.
	#[ts(optional)]
	pub message: Option<String>,
	/// The part of the text at fault.
	#[ts(optional)]
	pub span: Option<ConditionSpan>,
	/// Components the condition names that `components.toml` does not define.
	pub unknown_components: Vec<String>,
	pub completions: Vec<ConditionCompletion>,
}

fn is_word(c: char) -> bool {
	c.is_ascii_alphanumeric() || c == '_' || c == '-'
}

/// Characters of `chars[..at]` as UTF-16 units.
fn units(chars: &[char], at: usize) -> u32 {
	chars[..at].iter().map(|c| c.len_utf16() as u32).sum()
}

fn span_of(chars: &[char], from: usize, to: usize) -> ConditionSpan {
	ConditionSpan {
		start: units(chars, from),
		end: units(chars, to),
	}
}

/// The run of word characters around `at`, or the one character there.
fn token_at(chars: &[char], at: usize) -> (usize, usize) {
	if !chars.get(at).copied().is_some_and(is_word) {
		return (at, (at + 1).min(chars.len()));
	}
	let mut start = at;
	while start > 0 && is_word(chars[start - 1]) {
		start -= 1;
	}
	let mut end = at + 1;
	while end < chars.len() && is_word(chars[end]) {
		end += 1;
	}
	(start, end)
}

/// Where the text stops making sense. The engine's error names what it met, not where, so the span
/// is found from the shortest whole-token prefix the parser already refuses.
fn error_span(src: &str, err: &CondError) -> ConditionSpan {
	let chars: Vec<char> = src.chars().collect();
	let len = chars.len();
	match err {
		CondError::End if len == 0 => span_of(&chars, 0, 0),
		CondError::End => {
			let last = chars.iter().rposition(|c| !c.is_whitespace()).unwrap_or(0);
			let start = if is_word(chars[last]) {
				token_at(&chars, last).0
			} else if last > 0 && chars[last] == '=' && matches!(chars[last - 1], '=' | '!') {
				last - 1
			} else {
				last
			};
			span_of(&chars, start, (last + 1).min(len))
		}
		CondError::Unterminated => {
			let mut open: Option<(usize, char)> = None;
			for (i, &c) in chars.iter().enumerate() {
				match open {
					Some((_, q)) if c == q => open = None,
					None if c == '\'' || c == '"' => open = Some((i, c)),
					_ => {}
				}
			}
			span_of(&chars, open.map_or(0, |(i, _)| i), len)
		}
		CondError::BadChar(c) => {
			let at = chars.iter().position(|x| x == c).unwrap_or(0);
			span_of(&chars, at, (at + 1).min(len))
		}
		CondError::FunctionCall(name) | CondError::UnknownRoot(name) => {
			let needle: Vec<char> = name.chars().collect();
			let at = (0..len)
				.find(|&i| chars[i..].starts_with(&needle))
				.unwrap_or(0);
			span_of(&chars, at, (at + needle.len()).min(len))
		}
		CondError::Unexpected(_) => {
			for i in 1..=len {
				let on_boundary = i == len || !(is_word(chars[i - 1]) && is_word(chars[i]));
				if !on_boundary {
					continue;
				}
				let prefix: String = chars[..i].iter().collect();
				if matches!(
					cond::parse(&prefix),
					Err(CondError::Unexpected(_)
						| CondError::UnknownRoot(_)
						| CondError::FunctionCall(_))
				) {
					let (start, end) = token_at(&chars, i - 1);
					return span_of(&chars, start, end);
				}
			}
			span_of(&chars, 0, len)
		}
	}
}

const TARGET_FIELDS: &[(&str, &str)] = &[
	("target.id", "The target's id, such as windows-x86."),
	(
		"target.renderer",
		"The renderer the target uses, such as tui-retro.",
	),
	("target.os", "The target's operating system."),
	("target.arch", "The target's processor family."),
];

const SYSTEM_FIELDS: &[(&str, &str)] = &[
	("system.os", "The operating system the installer runs on."),
	("system.arch", "The processor family the installer runs on."),
	("system.free_space", "Free bytes on the install drive."),
	(
		"system.installed",
		"Whether the product is already installed.",
	),
];

/// What a person could type, for the flow `flow` (its layouts' binds) or, without one, every layout.
fn completions(project: &Project, flow: Option<&str>) -> Vec<ConditionCompletion> {
	let mut out = Vec::new();
	let mut add = |text: String, group: &str, detail: String| {
		out.push(ConditionCompletion {
			text,
			group: group.to_owned(),
			detail,
		});
	};
	for (text, detail) in TARGET_FIELDS {
		add((*text).to_owned(), "target", (*detail).to_owned());
	}
	for c in &project.components.components {
		add(
			format!("'{}' in components", c.id),
			"component",
			c.name.clone(),
		);
	}
	let layouts: std::collections::BTreeMap<_, _> = match flow.and_then(|f| project.flows.get(f)) {
		Some(f) => f
			.steps
			.iter()
			.filter_map(|s| s.layout.as_deref())
			.filter_map(|id| project.find_layout(id).map(|l| (id.to_owned(), l.clone())))
			.collect(),
		None => project.layouts.clone(),
	};
	let mut seen = BTreeSet::new();
	for kind in ["checklist", "radio", "field", "path"] {
		for s in list_binds(&layouts, kind) {
			if seen.insert(s.bind.clone()) {
				add(format!("state.{}", s.bind), "state", s.description);
			}
		}
	}
	for (text, detail) in SYSTEM_FIELDS {
		add((*text).to_owned(), "system", (*detail).to_owned());
	}
	out
}

/// Parses `text` with the engine's condition parser.
pub fn check_condition(project: &Project, text: &str, flow: Option<&str>) -> ConditionCheck {
	let completions = completions(project, flow);
	match cond::parse(text) {
		Err(e) => ConditionCheck {
			ok: false,
			message: Some(e.to_string()),
			span: Some(error_span(text, &e)),
			unknown_components: Vec::new(),
			completions,
		},
		Ok(expr) => {
			let mut mentioned = Vec::new();
			expr.component_mentions(&mut mentioned);
			let mut unknown: Vec<String> = mentioned
				.into_iter()
				.filter(|id| !project.components.components.iter().any(|c| &c.id == id))
				.collect();
			unknown.dedup();
			ConditionCheck {
				ok: true,
				message: None,
				span: None,
				unknown_components: unknown,
				completions,
			}
		}
	}
}

impl Studio {
	/// Checks a condition as it is typed. An empty text is fine: the step always runs.
	pub fn check_condition(
		&self,
		text: &str,
		flow: Option<&str>,
	) -> Result<ConditionCheck, StudioError> {
		self.with_project(|p| {
			if let Some(id) = flow
				&& !p.flows.contains_key(id)
			{
				return Err(StudioError::NotFound(format!("flow `{id}`")));
			}
			if text.trim().is_empty() {
				return Ok(ConditionCheck {
					ok: true,
					message: None,
					span: None,
					unknown_components: Vec::new(),
					completions: completions(p, flow),
				});
			}
			Ok(check_condition(p, text, flow))
		})
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn example() -> Project {
		let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/lt-fizz");
		Project::open(&dir).expect("example opens")
	}

	fn slice(text: &str, c: &ConditionCheck) -> String {
		let s = c.span.expect("a span");
		let units: Vec<u16> = text.encode_utf16().collect();
		String::from_utf16(&units[s.start as usize..s.end as usize]).unwrap()
	}

	#[test]
	fn a_good_condition_is_ok_and_names_unknown_components() {
		let p = example();
		let ok = check_condition(&p, "state.licence.accepted and system.installed", None);
		assert!(ok.ok && ok.span.is_none() && ok.unknown_components.is_empty());
		let unknown = check_condition(&p, "'nope' in components", None);
		assert!(unknown.ok);
		assert_eq!(unknown.unknown_components, ["nope"]);
		let known_id = &p.components.components[0].id;
		let known = check_condition(&p, &format!("'{known_id}' in components"), None);
		assert!(known.unknown_components.is_empty());
	}

	#[test]
	fn the_span_marks_what_the_parser_refused() {
		let p = example();
		let cases = [
			("state.x == ", "=="),
			("state.x and )", ")"),
			("state.x $ 1", "$"),
			("state.x == 'abc", "'abc"),
			("flavour.x", "flavour"),
			("state.x b", "b"),
			("state.f(1)", "f"),
		];
		for (text, want) in cases {
			let c = check_condition(&p, text, None);
			assert!(!c.ok, "{text}");
			assert!(c.message.is_some());
			assert_eq!(slice(text, &c), want, "{text}");
		}
	}

	#[test]
	fn completions_cover_target_components_state_and_system() {
		let p = example();
		let c = check_condition(&p, "", Some("install"));
		let groups: BTreeSet<&str> = c.completions.iter().map(|x| x.group.as_str()).collect();
		assert_eq!(
			groups,
			BTreeSet::from(["target", "component", "state", "system"])
		);
		assert!(c.completions.iter().any(|x| x.text == "state.install.path"));
		assert!(c.completions.iter().any(|x| x.text == "system.installed"));
	}
}
