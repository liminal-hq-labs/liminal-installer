// The template folder format: `template.toml`, its typed parameters and the files beside it.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use serde::Deserialize;

use crate::error::{ErrorKind, Result, TemplateError};
use crate::params::Value;

/// The template file format this build reads. A template that asks for a newer one is refused.
pub const FORMAT: u32 = 1;

/// What a template makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
	Project,
	Page,
	Theme,
}

impl Kind {
	pub fn as_str(self) -> &'static str {
		match self {
			Kind::Project => "project",
			Kind::Page => "page",
			Kind::Theme => "theme",
		}
	}
}

/// The type of a parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ParamKind {
	/// Free text that can sit inside a TOML or JSON string.
	Text,
	/// A reverse-DNS product id.
	Id,
	/// One of `choices`, or several with `multi`.
	Choice,
	/// `true` or `false`.
	Bool,
	/// A file path chosen by the person.
	Path,
}

impl ParamKind {
	pub fn as_str(self) -> &'static str {
		match self {
			ParamKind::Text => "text",
			ParamKind::Id => "id",
			ParamKind::Choice => "choice",
			ParamKind::Bool => "bool",
			ParamKind::Path => "path",
		}
	}
}

/// One declared parameter. `default` is `None` for a parameter the person must give.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Param {
	pub id: String,
	pub label: String,
	pub kind: ParamKind,
	pub multi: bool,
	pub choices: Vec<String>,
	pub default: Option<Value>,
}

/// A file of the template folder, its path relative to the folder and its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateFile {
	pub path: String,
	pub bytes: Vec<u8>,
}

/// A parsed template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
	pub format: u32,
	pub kind: Kind,
	pub id: String,
	pub version: u32,
	pub name: String,
	pub description: String,
	pub renderers: Vec<String>,
	/// Whether a project made from this template records it in a comment line of `installer.toml`.
	pub stamp: bool,
	/// Where a gallery lists the template: lower first, and those without one after, by id.
	pub order: Option<u32>,
	/// The declared parameters, not counting a project template's fixed three.
	pub params: Vec<Param>,
	/// Every other file of the folder, sorted by path.
	pub files: Vec<TemplateFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawFile {
	template: RawTemplate,
	#[serde(default, rename = "param")]
	params: Vec<RawParam>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTemplate {
	format: u32,
	kind: Kind,
	id: String,
	version: u32,
	name: String,
	#[serde(default)]
	description: String,
	#[serde(default)]
	renderers: Vec<String>,
	#[serde(default = "yes")]
	stamp: bool,
	#[serde(default)]
	order: Option<u32>,
}

fn yes() -> bool {
	true
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawParam {
	id: String,
	#[serde(default)]
	label: String,
	kind: ParamKind,
	#[serde(default)]
	multi: bool,
	#[serde(default)]
	choices: Vec<String>,
	default: Option<toml::Value>,
}

/// Names the engine fills itself, which a template cannot declare.
const RESERVED: &[&str] = &[
	"product.id",
	"product.name",
	"product.publisher",
	"product.slug",
	"theme.id",
	"theme.name",
	"year",
];

fn valid_name(id: &str) -> bool {
	let mut chars = id.chars();
	matches!(chars.next(), Some(c) if c.is_ascii_lowercase() || c.is_ascii_digit())
		&& chars
			.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '-' | '_'))
}

/// Checks a reverse-DNS product id: dotted parts of letters, digits, `-` and `_`.
pub fn validate_product_id(id: &str) -> std::result::Result<(), String> {
	let ok = id.contains('.')
		&& id.split('.').all(|part| {
			!part.is_empty()
				&& part
					.chars()
					.all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
		});
	if ok {
		Ok(())
	} else {
		Err(
			"use reverse-DNS form with letters, digits, `-` and `_`, such as hq.liminal.planboard"
				.into(),
		)
	}
}

/// Checks text that is written inside a TOML or JSON string: not empty, no control characters, no
/// quotes and no backslashes.
pub fn validate_text(text: &str) -> std::result::Result<(), String> {
	if text.trim().is_empty() {
		return Err("it cannot be empty".into());
	}
	if text
		.chars()
		.any(|c| c.is_control() || c == '"' || c == '\\')
	{
		return Err("it cannot hold quotes, backslashes or line breaks".into());
	}
	Ok(())
}

fn to_value(id: &str, v: &toml::Value) -> Result<Value> {
	match v {
		toml::Value::String(s) => Ok(Value::Text(s.clone())),
		toml::Value::Boolean(b) => Ok(Value::Bool(*b)),
		toml::Value::Array(items) => items
			.iter()
			.map(|i| {
				i.as_str().map(str::to_owned).ok_or_else(|| {
					TemplateError::invalid(format!(
						"parameter {id}: a default list holds only strings"
					))
				})
			})
			.collect::<Result<Vec<_>>>()
			.map(Value::List),
		_ => Err(TemplateError::invalid(format!(
			"parameter {id}: the default is not text, a bool or a list of text"
		))),
	}
}

impl Template {
	/// Parses a template from the files of its folder (paths relative to it, `template.toml`
	/// included). Never panics: any problem is an error naming it.
	pub fn parse(mut files: Vec<TemplateFile>) -> Result<Template> {
		let at = files
			.iter()
			.position(|f| f.path == "template.toml")
			.ok_or_else(|| TemplateError::invalid("the folder has no template.toml"))?;
		let manifest = files.remove(at);
		let text = String::from_utf8(manifest.bytes)
			.map_err(|_| TemplateError::invalid("template.toml is not UTF-8"))?;
		let table: toml::Table = text
			.parse()
			.map_err(|e| TemplateError::invalid(format!("template.toml: {e}")))?;
		// The format number is read first, so a newer file that adds fields still gets the right message.
		let format = table
			.get("template")
			.and_then(|t| t.get("format"))
			.and_then(toml::Value::as_integer)
			.ok_or_else(|| {
				TemplateError::invalid("template.toml: [template] needs an integer `format`")
			})?;
		if format > i64::from(FORMAT) {
			return Err(TemplateError::new(
				ErrorKind::NewerFormat,
				format!(
					"this template uses format {format}, and this version reads format {FORMAT}; update the app to use it"
				),
			));
		}
		let raw: RawFile = toml::from_str(&text)
			.map_err(|e| TemplateError::invalid(format!("template.toml: {}", e.message())))?;
		let t = raw.template;
		if format < 1 || t.format != FORMAT {
			return Err(TemplateError::invalid("template.toml: `format` must be 1"));
		}
		if !valid_name(&t.id) {
			return Err(TemplateError::invalid(format!(
				"template id {:?}: use lowercase letters, digits, `.`, `-` and `_`",
				t.id
			)));
		}
		if t.name.trim().is_empty() {
			return Err(TemplateError::invalid(
				"template.toml: `name` cannot be empty",
			));
		}
		let mut params: Vec<Param> = Vec::new();
		for p in raw.params {
			if !valid_name(&p.id) {
				return Err(TemplateError::invalid(format!(
					"parameter id {:?}: use lowercase letters, digits, `.`, `-` and `_`",
					p.id
				)));
			}
			if RESERVED.contains(&p.id.as_str()) {
				return Err(TemplateError::invalid(format!(
					"parameter {}: the name is reserved",
					p.id
				)));
			}
			if params.iter().any(|q| q.id == p.id) {
				return Err(TemplateError::invalid(format!(
					"parameter {} is declared twice",
					p.id
				)));
			}
			if p.kind == ParamKind::Choice && p.choices.is_empty() {
				return Err(TemplateError::invalid(format!(
					"parameter {}: a choice needs `choices`",
					p.id
				)));
			}
			if p.kind != ParamKind::Choice && (p.multi || !p.choices.is_empty()) {
				return Err(TemplateError::invalid(format!(
					"parameter {}: `multi` and `choices` belong to a choice",
					p.id
				)));
			}
			let default = p.default.as_ref().map(|d| to_value(&p.id, d)).transpose()?;
			let param = Param {
				label: if p.label.is_empty() {
					p.id.clone()
				} else {
					p.label
				},
				id: p.id,
				kind: p.kind,
				multi: p.multi,
				choices: p.choices,
				default,
			};
			if let Some(d) = &param.default {
				crate::params::check_value(&param, d)
					.map_err(|e| TemplateError::invalid(format!("the default of {}", e.message)))?;
			}
			params.push(param);
		}
		let mut files = files;
		files.sort_by(|a, b| a.path.cmp(&b.path));
		for f in &files {
			if !safe_relative(&f.path) {
				return Err(TemplateError::new(
					ErrorKind::PathEscape,
					format!(
						"the template holds a path that leaves its folder: {:?}",
						f.path
					),
				));
			}
		}
		Ok(Template {
			format: t.format,
			kind: t.kind,
			id: t.id,
			version: t.version,
			name: t.name,
			description: t.description,
			renderers: t.renderers,
			stamp: t.stamp,
			order: t.order,
			params,
			files,
		})
	}

	/// Every parameter a person fills in: a project template's fixed three (a theme template's
	/// `theme.id` and `theme.name`), then the declared ones.
	pub fn all_params(&self) -> Vec<Param> {
		let mut out = Vec::new();
		if self.kind == Kind::Project {
			let fixed = |id: &str, label: &str, kind| Param {
				id: id.to_owned(),
				label: label.to_owned(),
				kind,
				multi: false,
				choices: Vec::new(),
				default: None,
			};
			out.push(fixed("product.id", "Product id", ParamKind::Id));
			out.push(fixed("product.name", "Product name", ParamKind::Text));
			out.push(fixed("product.publisher", "Publisher", ParamKind::Text));
		}
		if self.kind == Kind::Theme {
			let fixed = |id: &str, label: &str, kind| Param {
				id: id.to_owned(),
				label: label.to_owned(),
				kind,
				multi: false,
				choices: Vec::new(),
				default: None,
			};
			out.push(fixed("theme.id", "Theme id", ParamKind::Text));
			out.push(fixed("theme.name", "Theme name", ParamKind::Text));
		}
		out.extend(self.params.iter().cloned());
		out
	}
}

/// A relative path with no empty, `.` or `..` part, no backslash, colon or NUL, and no leading slash.
pub(crate) fn safe_relative(path: &str) -> bool {
	!path.is_empty()
		&& !path.starts_with('/')
		&& !path.contains(['\\', ':', '\0'])
		&& path
			.split('/')
			.all(|part| !part.is_empty() && part != "." && part != "..")
}
