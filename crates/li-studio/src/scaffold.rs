// The files of a new installer project with a neutral theme: what `liminst init` and the Studio's New project write.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::path::{Path, PathBuf};

use li_template::{ApplyOptions, Catalog, Kind, Params, Value};

use crate::error::StudioError;

pub struct InitOptions {
	pub id: String,
	pub name: String,
	pub publisher: String,
	pub force: bool,
}

/// The `neutral` project template and the answers for it.
fn neutral(o: &InitOptions) -> Result<(li_template::Template, Params), StudioError> {
	let template = Catalog::bundled()
		.get(Kind::Project, "neutral")
		.map_err(from_template)?
		.clone();
	let given = [
		("product.id", &o.id),
		("product.name", &o.name),
		("product.publisher", &o.publisher),
	]
	.into_iter()
	.map(|(k, v)| (k.to_owned(), Value::Text(v.clone())))
	.collect();
	let params = Params::resolve(&template, given).map_err(from_template)?;
	Ok((template, params))
}

/// A template failure as the Studio reports it.
pub fn from_template(e: li_template::TemplateError) -> StudioError {
	StudioError::invalid("template", format!("{}: {}", e.kind.as_str(), e.message))
}

/// Every file of the scaffold as (path under `installer/`, contents): the `neutral` template filled
/// with the answers.
pub fn files(o: &InitOptions) -> Vec<(String, String)> {
	let Ok((template, params)) = neutral(o) else {
		return Vec::new();
	};
	li_template::plan(
		&template,
		&params,
		Path::new("installer"),
		&ApplyOptions { force: true },
	)
	.map(|writes| {
		writes
			.into_iter()
			.filter_map(|w| String::from_utf8(w.bytes).ok().map(|text| (w.path, text)))
			.collect()
	})
	.unwrap_or_default()
}

/// Checks the answers of a form before anything is written: the id is reverse-DNS, and the name and
/// publisher can sit inside a TOML string.
pub fn validate(o: &InitOptions) -> Result<(), StudioError> {
	if let Err(why) = li_template::validate_product_id(&o.id) {
		return Err(StudioError::invalid("id", why));
	}
	for (what, text) in [("name", &o.name), ("publisher", &o.publisher)] {
		if let Err(why) = li_template::validate_text(text) {
			return Err(StudioError::invalid(what, why));
		}
	}
	Ok(())
}

/// Writes the scaffold into `root/installer/`, making `root` if needed. Refuses to touch an existing
/// project unless `force` is set. Returns the paths written.
pub fn init(root: &Path, o: &InitOptions) -> Result<Vec<PathBuf>, StudioError> {
	let dir = root.join("installer");
	if dir.join("installer.toml").exists() && !o.force {
		return Err(StudioError::invalid(
			"project",
			format!("{} already exists", dir.join("installer.toml").display()),
		));
	}
	validate(o)?;
	let (template, params) = neutral(o)?;
	li_template::apply(&template, &params, &dir, &ApplyOptions { force: o.force })
		.map_err(from_template)
}

#[cfg(test)]
mod tests {
	use super::*;

	fn opts(force: bool) -> InitOptions {
		InitOptions {
			id: "hq.test.demo".into(),
			name: "Demo".into(),
			publisher: "Test".into(),
			force,
		}
	}

	#[test]
	fn validation_catches_a_bad_id_and_text_that_would_break_the_toml() {
		assert!(validate(&opts(false)).is_ok());
		for id in ["demo", "a..b", "a.b c", ".a", ""] {
			let o = InitOptions {
				id: id.into(),
				..opts(false)
			};
			assert!(validate(&o).is_err(), "{id}");
		}
		for bad in ["", "  ", "Say \"hi\"", "a\\b", "two\nlines"] {
			let o = InitOptions {
				name: bad.into(),
				..opts(false)
			};
			assert!(validate(&o).is_err(), "{bad:?}");
		}
	}

	#[test]
	fn it_writes_a_project_the_studio_opens_and_refuses_to_overwrite_it() {
		let tmp = tempfile::tempdir().unwrap();
		let root = tmp.path().join("new").join("demo");
		let written = init(&root, &opts(false)).unwrap();
		assert!(
			written
				.iter()
				.any(|p| p.ends_with("flows/install.flow.json"))
		);
		let project = crate::Project::open(&root).unwrap();
		assert_eq!(project.installer.product.id, "hq.test.demo");
		assert!(init(&root, &opts(false)).is_err());
		init(&root, &opts(true)).unwrap();
	}
}
