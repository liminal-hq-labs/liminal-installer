// Planning and applying a project template: every file and its bytes first, then the disk.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::path::{Path, PathBuf};

use crate::error::{ErrorKind, Result, TemplateError};
use crate::fill::{is_text_path, render_text};
use crate::manifest::{Kind, Template, TemplateFile, safe_relative};
use crate::params::Params;

/// Options for planning and applying.
#[derive(Debug, Clone, Copy, Default)]
pub struct ApplyOptions {
	/// Write over a folder that already holds `installer.toml`.
	pub force: bool,
}

/// One file a project template will write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateWrite {
	/// The path below the destination folder, with `/` separators.
	pub path: String,
	/// The path on disk: the destination joined with `path`.
	pub full: PathBuf,
	pub bytes: Vec<u8>,
}

impl TemplateWrite {
	/// The contents as text, when they are UTF-8.
	pub fn text(&self) -> Option<&str> {
		std::str::from_utf8(&self.bytes).ok()
	}
}

/// Lists every file a project template writes into `dest` (the project's `installer/` folder) with
/// its filled contents, without writing anything. Text files are filled; any other file is copied
/// byte for byte. Refuses a `dest` that already holds `installer.toml` unless `force`.
pub fn plan(
	template: &Template,
	params: &Params,
	dest: &Path,
	options: &ApplyOptions,
) -> Result<Vec<TemplateWrite>> {
	if template.kind != Kind::Project {
		return Err(TemplateError::new(
			ErrorKind::Unsupported,
			format!(
				"{} is a {} template; the Studio applies those to an open project",
				template.id,
				template.kind.as_str()
			),
		));
	}
	let manifest = dest.join("installer.toml");
	if manifest.exists() && !options.force {
		return Err(TemplateError::new(
			ErrorKind::Exists,
			format!("{} already exists", manifest.display()),
		));
	}
	let mut writes = Vec::new();
	for file in &template.files {
		let Some(rel) = file.path.strip_prefix("files/") else {
			continue;
		};
		if !safe_relative(rel) {
			return Err(TemplateError::new(
				ErrorKind::PathEscape,
				format!("{} would be written outside the folder", file.path),
			));
		}
		let text = is_text_path(rel)
			.then(|| std::str::from_utf8(&file.bytes).ok())
			.flatten();
		let bytes = match text {
			Some(text) => match render_text(text, params, &file.path)? {
				Some(mut filled) => {
					if template.stamp && rel == "installer.toml" {
						filled.insert_str(
							0,
							&format!(
								"# Made from the Studio template {}, version {}.\n",
								template.id, template.version
							),
						);
					}
					filled.into_bytes()
				}
				None => continue,
			},
			None => file.bytes.clone(),
		};
		writes.push(TemplateWrite {
			path: rel.to_owned(),
			full: dest.join(rel),
			bytes,
		});
	}
	Ok(writes)
}

/// Fills every file of a template folder below `under` (`"files/"` for a theme, `""` for a page,
/// whose `step.json` and layouts sit at the top), with `{{name}}` replaced and `# template: when`
/// blocks applied, and returns each file's path relative to `under`. Binary files are copied byte
/// for byte; a file whose condition is false is left out. Used by the Studio for page and theme
/// templates, which it applies to an open project.
pub fn fill_files(template: &Template, params: &Params, under: &str) -> Result<Vec<TemplateFile>> {
	let mut out = Vec::new();
	for file in &template.files {
		let Some(rel) = file.path.strip_prefix(under) else {
			continue;
		};
		if rel.is_empty() || !safe_relative(rel) {
			return Err(TemplateError::new(
				ErrorKind::PathEscape,
				format!("{} would be written outside the folder", file.path),
			));
		}
		let text = is_text_path(rel)
			.then(|| std::str::from_utf8(&file.bytes).ok())
			.flatten();
		let bytes = match text {
			Some(text) => match render_text(text, params, &file.path)? {
				Some(filled) => filled.into_bytes(),
				None => continue,
			},
			None => file.bytes.clone(),
		};
		out.push(TemplateFile {
			path: rel.to_owned(),
			bytes,
		});
	}
	Ok(out)
}

/// Plans, then writes the files into `dest`, making it if needed. Nothing is written when the plan
/// fails. A symbolic link in the way is refused, so nothing lands outside `dest`. Returns the paths
/// written.
pub fn apply(
	template: &Template,
	params: &Params,
	dest: &Path,
	options: &ApplyOptions,
) -> Result<Vec<PathBuf>> {
	let writes = plan(template, params, dest, options)?;
	std::fs::create_dir_all(dest).map_err(|e| TemplateError::io(dest, e))?;
	let mut written = Vec::new();
	for w in &writes {
		let mut dir = dest.to_path_buf();
		let parts: Vec<&str> = w.path.split('/').collect();
		for part in &parts[..parts.len() - 1] {
			dir.push(part);
			match std::fs::symlink_metadata(&dir) {
				Ok(meta) if meta.file_type().is_symlink() => return Err(escape(&dir)),
				Ok(_) => {}
				Err(_) => std::fs::create_dir(&dir).map_err(|e| TemplateError::io(&dir, e))?,
			}
		}
		if std::fs::symlink_metadata(&w.full).is_ok_and(|m| m.file_type().is_symlink()) {
			return Err(escape(&w.full));
		}
		std::fs::write(&w.full, &w.bytes).map_err(|e| TemplateError::io(&w.full, e))?;
		written.push(w.full.clone());
	}
	Ok(written)
}

fn escape(path: &Path) -> TemplateError {
	TemplateError::new(
		ErrorKind::PathEscape,
		format!(
			"{} is a symbolic link; refusing to write through it",
			path.display()
		),
	)
}
