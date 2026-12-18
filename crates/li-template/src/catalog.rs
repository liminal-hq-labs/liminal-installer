// The templates a build knows: the bundled set and, optionally, a folder of a person's own.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::collections::BTreeMap;
use std::path::Path;

use crate::bundled::BUNDLED;
use crate::error::{ErrorKind, Result, TemplateError};
use crate::manifest::{Kind, Template, TemplateFile};

/// Every template this build can use. Bundled ones come first; a folder of the person's own
/// (`<kind>/<id>/template.toml`) is listed after them. A template that does not parse is left out
/// of the list and named in [`Catalog::problems`], so one bad folder never hides the rest.
#[derive(Debug, Clone, Default)]
pub struct Catalog {
	templates: Vec<Template>,
	problems: Vec<TemplateError>,
}

impl Catalog {
	/// The templates embedded in the binary.
	pub fn bundled() -> Catalog {
		let mut groups: BTreeMap<String, Vec<TemplateFile>> = BTreeMap::new();
		for (path, bytes) in BUNDLED {
			// `<kind>/<id>/<rest>`
			let mut parts = path.splitn(3, '/');
			if let (Some(kind), Some(id), Some(rest)) = (parts.next(), parts.next(), parts.next()) {
				groups
					.entry(format!("{kind}/{id}"))
					.or_default()
					.push(TemplateFile {
						path: rest.to_owned(),
						bytes: bytes.to_vec(),
					});
			}
		}
		let mut catalog = Catalog::default();
		for (key, files) in groups {
			catalog.add(&key, files);
		}
		catalog
	}

	/// The bundled templates followed by those in `dir`. A missing `dir` adds nothing.
	pub fn with_dir(dir: &Path) -> Catalog {
		let mut catalog = Catalog::bundled();
		catalog.add_dir(dir);
		catalog
	}

	fn add(&mut self, key: &str, files: Vec<TemplateFile>) {
		match Template::parse(files) {
			Ok(t) if format!("{}/{}", t.kind.as_str(), t.id) != key => {
				self.problems.push(TemplateError::invalid(format!(
					"{key}: the folder is named for a different template ({}/{})",
					t.kind.as_str(),
					t.id
				)));
			}
			Ok(t)
				if self
					.templates
					.iter()
					.any(|o| o.kind == t.kind && o.id == t.id) =>
			{
				self.problems.push(TemplateError::invalid(format!(
					"{key}: the id is already taken by an earlier template"
				)));
			}
			Ok(t) => self.templates.push(t),
			Err(e) => self
				.problems
				.push(TemplateError::new(e.kind, format!("{key}: {}", e.message))),
		}
	}

	fn add_dir(&mut self, dir: &Path) {
		for kind in ["project", "page", "theme"] {
			let Ok(read) = std::fs::read_dir(dir.join(kind)) else {
				continue;
			};
			let mut ids: Vec<_> = read.filter_map(std::result::Result::ok).collect();
			ids.sort_by_key(|e| e.file_name());
			for entry in ids {
				let folder = entry.path();
				let key = format!("{kind}/{}", entry.file_name().to_string_lossy());
				match read_folder(&folder, &folder) {
					Ok(files) => self.add(&key, files),
					Err(e) => self
						.problems
						.push(TemplateError::new(e.kind, format!("{key}: {}", e.message))),
				}
			}
		}
	}

	/// Every template, bundled first.
	pub fn list(&self) -> &[Template] {
		&self.templates
	}

	/// The templates that failed to load, each naming its folder.
	pub fn problems(&self) -> &[TemplateError] {
		&self.problems
	}

	/// The template of that kind and id.
	pub fn get(&self, kind: Kind, id: &str) -> Result<&Template> {
		self.templates
			.iter()
			.find(|t| t.kind == kind && t.id == id)
			.ok_or_else(|| {
				TemplateError::new(
					ErrorKind::UnknownTemplate,
					format!(
						"no {} template named {id}; `liminst template list` shows them",
						kind.as_str()
					),
				)
			})
	}
}

/// Reads a template folder from disk. A symbolic link anywhere inside is refused, so a template
/// cannot pull in files from elsewhere.
fn read_folder(root: &Path, dir: &Path) -> Result<Vec<TemplateFile>> {
	let mut out = Vec::new();
	let read = std::fs::read_dir(dir).map_err(|e| TemplateError::io(dir, e))?;
	for entry in read {
		let entry = entry.map_err(|e| TemplateError::io(dir, e))?;
		let path = entry.path();
		let meta = std::fs::symlink_metadata(&path).map_err(|e| TemplateError::io(&path, e))?;
		if meta.file_type().is_symlink() {
			return Err(TemplateError::new(
				ErrorKind::PathEscape,
				format!("{} is a symbolic link", path.display()),
			));
		}
		if meta.is_dir() {
			out.extend(read_folder(root, &path)?);
		} else if meta.is_file() {
			let rel = path
				.strip_prefix(root)
				.expect("an entry below the folder")
				.components()
				.map(|c| c.as_os_str().to_string_lossy().into_owned())
				.collect::<Vec<_>>()
				.join("/");
			let bytes = std::fs::read(&path).map_err(|e| TemplateError::io(&path, e))?;
			out.push(TemplateFile { path: rel, bytes });
		}
	}
	Ok(out)
}
