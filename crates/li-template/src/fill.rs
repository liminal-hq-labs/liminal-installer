// Filling a text file: `{{name}}` substitution and `# template: when` blocks. That is all the logic.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use crate::error::{ErrorKind, Result, TemplateError};
use crate::params::{Params, Value};

/// File extensions that are text: filled, not copied byte for byte.
const TEXT_EXTENSIONS: &[&str] = &["toml", "json", "lua", "txt", "md"];

pub(crate) fn is_text_path(path: &str) -> bool {
	path.rsplit_once('.')
		.is_some_and(|(_, ext)| TEXT_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
}

const MARK: &str = "# template:";

/// One condition: `name`, `not name`, `name is "value"` or `name has "value"`.
fn eval_condition(cond: &str, params: &Params, file: &str) -> Result<bool> {
	let bad = |why: &str| TemplateError::invalid(format!("{file}: `{MARK} when {cond}`: {why}"));
	let mut rest = cond.trim();
	let negate = match rest.strip_prefix("not ") {
		Some(r) => {
			rest = r.trim_start();
			true
		}
		None => false,
	};
	let (name, test) = match rest.split_once(char::is_whitespace) {
		Some((name, test)) => (name, Some(test.trim())),
		None => (rest, None),
	};
	let value = params
		.get(name)
		.ok_or_else(|| bad(&format!("there is no parameter {name}")))?;
	let result = match test {
		None => match value {
			Value::Bool(b) => *b,
			_ => return Err(bad("a bare name needs a bool parameter; use `is` or `has`")),
		},
		Some(t) => {
			let (op, arg) = t
				.split_once(char::is_whitespace)
				.ok_or_else(|| bad("expected `is` or `has` and a quoted value"))?;
			let arg = arg
				.trim()
				.strip_prefix('"')
				.and_then(|a| a.strip_suffix('"'))
				.ok_or_else(|| bad("the value must be in double quotes"))?;
			match (op, value) {
				("is", v) => !matches!(v, Value::List(_)) && v.render() == arg,
				("has", Value::List(items)) => items.iter().any(|i| i == arg),
				("has", _) => return Err(bad("`has` needs a multiple-choice parameter")),
				_ => return Err(bad("expected `is` or `has`")),
			}
		}
	};
	Ok(result != negate)
}

/// The condition after `# template: when`, if the line is that marker.
fn when_of(line: &str) -> Option<&str> {
	line.trim()
		.strip_prefix(MARK)?
		.trim_start()
		.strip_prefix("when")
		.filter(|r| r.is_empty() || r.starts_with(char::is_whitespace))
}

fn is_end(line: &str) -> bool {
	line.trim()
		.strip_prefix(MARK)
		.is_some_and(|r| r.trim() == "end")
}

fn is_header(line: &str) -> bool {
	line.trim_start().starts_with('[')
}

fn process(lines: &[&str], params: &Params, file: &str) -> Result<String> {
	let mut out = String::new();
	let mut i = 0;
	while i < lines.len() {
		let line = lines[i];
		if let Some(cond) = when_of(line) {
			let keep = eval_condition(cond, params, file)?;
			let start = i + 1;
			// A block that opens with a table header runs to the next header or marker; any other
			// block runs to the next blank line, header or marker.
			let first_header = lines.get(start).is_some_and(|l| is_header(l));
			let mut end = start + usize::from(first_header);
			while end < lines.len() {
				let l = lines[end];
				let blank = !first_header && l.trim().is_empty();
				if blank || is_header(l) || when_of(l).is_some() || is_end(l) {
					break;
				}
				end += 1;
			}
			let end = end.min(lines.len());
			if keep {
				out.push_str(&process(&lines[start.min(end)..end], params, file)?);
				i = end;
				if lines.get(i).is_some_and(|l| is_end(l)) {
					i += 1;
				}
			} else {
				i = end;
				if lines.get(i).is_some_and(|l| is_end(l)) {
					i += 1;
				}
				while lines.get(i).is_some_and(|l| l.trim().is_empty()) {
					i += 1;
				}
			}
		} else if is_end(line) {
			return Err(TemplateError::invalid(format!(
				"{file}: `{MARK} end` with no `{MARK} when` before it"
			)));
		} else if line.trim().starts_with(MARK) {
			return Err(TemplateError::invalid(format!(
				"{file}: unknown directive {:?}; only `{MARK} when …` and `{MARK} end` exist",
				line.trim()
			)));
		} else {
			out.push_str(line);
			i += 1;
		}
	}
	Ok(out)
}

/// Replaces each `{{name}}` with the parameter's value. Text that only looks like a placeholder
/// (`{{1, 2}}`) is left alone; a well-formed name with no parameter is an error, which catches typos.
pub(crate) fn substitute(text: &str, params: &Params, file: &str) -> Result<String> {
	let mut out = String::with_capacity(text.len());
	let mut rest = text;
	while let Some(at) = rest.find("{{") {
		out.push_str(&rest[..at]);
		let after = &rest[at + 2..];
		let name = after
			.find("}}")
			.map(|close| (&after[..close], close))
			.and_then(|(inner, close)| {
				let name = inner.trim();
				let ok = !name.is_empty()
					&& name
						.chars()
						.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
				ok.then_some((name, close))
			});
		match name {
			Some((name, close)) => {
				let value = params.get(name).ok_or_else(|| {
					TemplateError::new(
						ErrorKind::InvalidTemplate,
						format!("{file}: {{{{{name}}}}} names no parameter"),
					)
				})?;
				out.push_str(&value.render());
				rest = &after[close + 2..];
			}
			None => {
				out.push_str("{{");
				rest = after;
			}
		}
	}
	out.push_str(rest);
	Ok(out)
}

/// Fills one text file. `None` means a `# template: when` first line left the whole file out.
pub(crate) fn render_text(text: &str, params: &Params, file: &str) -> Result<Option<String>> {
	let lines: Vec<&str> = text.split_inclusive('\n').collect();
	let mut body: &[&str] = &lines;
	if let Some(first) = lines.first()
		&& let Some(cond) = when_of(first)
	{
		if !eval_condition(cond, params, file)? {
			return Ok(None);
		}
		body = &lines[1..];
	}
	let selected = process(body, params, file)?;
	substitute(&selected, params, file).map(Some)
}
