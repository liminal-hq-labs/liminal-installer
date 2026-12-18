// Parameter values: typed, checked against the declaration, with the derived names filled in.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::{ErrorKind, Result, TemplateError};
use crate::manifest::{Param, ParamKind, Template, validate_product_id, validate_text};

/// A parameter's value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
	Text(String),
	Bool(bool),
	List(Vec<String>),
}

impl Value {
	/// How the value reads inside a filled file: text as is, a bool as `true` or `false`, a list
	/// joined with commas.
	pub fn render(&self) -> String {
		match self {
			Value::Text(s) => s.clone(),
			Value::Bool(b) => b.to_string(),
			Value::List(items) => items.join(","),
		}
	}
}

/// Checks one value against its declaration.
pub(crate) fn check_value(p: &Param, v: &Value) -> Result<()> {
	let bad = |why: &str| Err(TemplateError::param(&p.id, why));
	match (p.kind, v) {
		(ParamKind::Id, Value::Text(s)) => validate_product_id(s).or_else(|e| bad(&e)),
		(ParamKind::Text, Value::Text(s)) => validate_text(s).or_else(|e| bad(&e)),
		(ParamKind::Path, Value::Text(s)) => {
			if s.trim().is_empty() || s.chars().any(|c| c.is_control() || c == '"') {
				bad("it must be a path with no quotes or line breaks")
			} else {
				Ok(())
			}
		}
		(ParamKind::Bool, Value::Bool(_)) => Ok(()),
		(ParamKind::Choice, Value::Text(s)) if !p.multi => {
			if p.choices.contains(s) {
				Ok(())
			} else {
				bad(&format!("{s:?} is not one of {}", p.choices.join(", ")))
			}
		}
		(ParamKind::Choice, Value::List(items)) if p.multi => {
			match items.iter().find(|i| !p.choices.contains(i)) {
				Some(i) => bad(&format!("{i:?} is not one of {}", p.choices.join(", "))),
				None => Ok(()),
			}
		}
		_ => bad(&format!("expected a value of kind {}", p.kind.as_str())),
	}
}

/// The values a template is filled with: the person's answers over the defaults, plus the derived
/// `product.slug` and `year`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Params {
	values: BTreeMap<String, Value>,
}

impl Params {
	/// Resolves typed answers against a template's declarations. Refuses an undeclared name, a value
	/// of the wrong type or outside its choices, and a missing value that has no default.
	pub fn resolve(template: &Template, given: BTreeMap<String, Value>) -> Result<Params> {
		let declared = template.all_params();
		if let Some(name) = given.keys().find(|k| !declared.iter().any(|p| &p.id == *k)) {
			return Err(TemplateError::new(
				ErrorKind::UnknownParam,
				format!("the template {} has no parameter {name}", template.id),
			));
		}
		let mut values = BTreeMap::new();
		for p in &declared {
			let v = match given.get(&p.id).or(p.default.as_ref()) {
				Some(v) => v.clone(),
				None => {
					return Err(TemplateError::new(
						ErrorKind::MissingParam,
						format!("{}: a value is needed", p.id),
					));
				}
			};
			check_value(p, &v)?;
			values.insert(p.id.clone(), v);
		}
		if let Some(Value::Text(id)) = values.get("product.id") {
			let slug = id.rsplit('.').next().unwrap_or(id).to_owned();
			values.insert("product.slug".into(), Value::Text(slug));
		}
		values.insert("year".into(), Value::Text(current_year().to_string()));
		Ok(Params { values })
	}

	/// Every problem with the answers, one per parameter, in declaration order: a name the template
	/// does not declare, a missing value that has no default and a value that does not fit. An empty
	/// list means [`Params::resolve`] would succeed.
	pub fn problems(
		template: &Template,
		given: &BTreeMap<String, Value>,
	) -> Vec<(String, TemplateError)> {
		let declared = template.all_params();
		let mut out: Vec<(String, TemplateError)> = given
			.keys()
			.filter(|k| !declared.iter().any(|p| &p.id == *k))
			.map(|k| {
				(
					k.clone(),
					TemplateError::new(
						ErrorKind::UnknownParam,
						format!("the template {} has no parameter {k}", template.id),
					),
				)
			})
			.collect();
		for p in &declared {
			match given.get(&p.id).or(p.default.as_ref()) {
				Some(v) => {
					if let Err(e) = check_value(p, v) {
						out.push((p.id.clone(), e));
					}
				}
				None => out.push((
					p.id.clone(),
					TemplateError::new(
						ErrorKind::MissingParam,
						format!("{}: a value is needed", p.id),
					),
				)),
			}
		}
		out
	}

	/// Resolves answers written as `name=value` text, as the command line gives them. A bool is
	/// `true` or `false`; a `multi` choice takes commas and may repeat.
	pub fn resolve_text(template: &Template, given: &[(String, String)]) -> Result<Params> {
		let declared = template.all_params();
		let mut typed: BTreeMap<String, Value> = BTreeMap::new();
		for (name, raw) in given {
			let Some(p) = declared.iter().find(|p| &p.id == name) else {
				return Err(TemplateError::new(
					ErrorKind::UnknownParam,
					format!("the template {} has no parameter {name}", template.id),
				));
			};
			let value = match p.kind {
				ParamKind::Bool => match raw.as_str() {
					"true" => Value::Bool(true),
					"false" => Value::Bool(false),
					_ => return Err(TemplateError::param(name, "use true or false")),
				},
				ParamKind::Choice if p.multi => {
					let mut items = match typed.remove(name) {
						Some(Value::List(items)) => items,
						_ => Vec::new(),
					};
					items.extend(
						raw.split(',')
							.map(|s| s.trim().to_owned())
							.filter(|s| !s.is_empty()),
					);
					Value::List(items)
				}
				_ => Value::Text(raw.clone()),
			};
			typed.insert(name.clone(), value);
		}
		Params::resolve(template, typed)
	}

	/// Adds a value the template did not declare, such as the open project's `product.name` for a
	/// page template. A name that is already set keeps its value.
	pub fn with_context(mut self, name: &str, value: Value) -> Params {
		self.values.entry(name.to_owned()).or_insert(value);
		self
	}

	pub fn get(&self, name: &str) -> Option<&Value> {
		self.values.get(name)
	}

	/// Every value, derived ones included, by name.
	pub fn iter(&self) -> impl Iterator<Item = (&String, &Value)> {
		self.values.iter()
	}
}

/// The year now, by civil-date arithmetic on the Unix time, so the engine needs no clock crate.
fn current_year() -> i64 {
	let secs = SystemTime::now()
		.duration_since(UNIX_EPOCH)
		.map(|d| d.as_secs() as i64)
		.unwrap_or(0);
	let z = secs.div_euclid(86_400) + 719_468;
	let era = z.div_euclid(146_097);
	let doe = z.rem_euclid(146_097);
	let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
	let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
	let mp = (5 * doy + 2) / 153;
	let month = if mp < 10 { mp + 3 } else { mp - 9 };
	yoe + era * 400 + i64::from(month <= 2)
}
