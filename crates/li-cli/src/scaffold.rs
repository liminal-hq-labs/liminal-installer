// `liminst init` and `liminst template`: a project template applied to `installer/`, and the template catalogue.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::path::{Path, PathBuf};

use li_template::{
	ApplyOptions, Catalog, Kind, Param, Params, Template, TemplateError, apply, plan,
};

pub use li_studio::scaffold::{InitOptions, files};

use crate::{CliError, CliResult};

/// What `init` was asked beyond the product's three answers.
pub struct InitRun<'a> {
	pub templates_dir: Option<&'a Path>,
	pub template: &'a str,
	pub params: &'a [(String, String)],
	pub dry_run: bool,
}

fn catalog(dir: Option<&Path>) -> Catalog {
	match dir {
		Some(dir) => Catalog::with_dir(dir),
		None => Catalog::bundled(),
	}
}

/// A template failure as the command line prints it: the kind, then the message.
fn refuse(e: TemplateError) -> CliError {
	CliError::new(format!("{}: {}", e.kind.as_str(), e.message))
}

/// Writes (or, with `dry_run`, only lists) the template's files into `root/installer/`. Refuses to
/// touch an existing project unless `force` is set. Returns each file's path and size.
pub fn init(root: &Path, o: &InitOptions, run: &InitRun) -> CliResult<Vec<(PathBuf, usize)>> {
	let dest = root.join("installer");
	let manifest = dest.join("installer.toml");
	if manifest.exists() && !o.force {
		return Err(CliError::new(format!(
			"{} already exists; pass --force to overwrite the scaffold files",
			manifest.display()
		)));
	}
	let catalog = catalog(run.templates_dir);
	let template = catalog.get(Kind::Project, run.template).map_err(refuse)?;
	let mut given = vec![
		("product.id".to_owned(), o.id.clone()),
		("product.name".to_owned(), o.name.clone()),
		("product.publisher".to_owned(), o.publisher.clone()),
	];
	given.extend(run.params.iter().cloned());
	let params = Params::resolve_text(template, &given).map_err(refuse)?;
	let options = ApplyOptions { force: o.force };
	if run.dry_run {
		let writes = plan(template, &params, &dest, &options).map_err(refuse)?;
		return Ok(writes
			.into_iter()
			.map(|w| (w.full, w.bytes.len()))
			.collect());
	}
	let written = apply(template, &params, &dest, &options).map_err(refuse)?;
	Ok(written
		.into_iter()
		.map(|p| {
			let size = std::fs::metadata(&p).map(|m| m.len() as usize).unwrap_or(0);
			(p, size)
		})
		.collect())
}

fn describe_param(p: &Param) -> String {
	let mut s = format!("  {}  {}", p.id, p.kind.as_str());
	if p.multi {
		s.push_str(" (several)");
	}
	if !p.choices.is_empty() {
		s.push_str(&format!("  one of {}", p.choices.join(", ")));
	}
	match &p.default {
		Some(d) => s.push_str(&format!("  default {}", d.render())),
		None => s.push_str("  required"),
	}
	if p.label != p.id {
		s.push_str(&format!("  — {}", p.label));
	}
	s
}

/// Prints the catalogue: one line per template, bundled first.
pub fn list_templates(dir: Option<&Path>) {
	let catalog = catalog(dir);
	for t in catalog.list() {
		let mut line = format!(
			"{:<8} {:<20} v{}  {}",
			t.kind.as_str(),
			t.id,
			t.version,
			t.name
		);
		if !t.description.is_empty() {
			line.push_str(&format!(" — {}", t.description));
		}
		println!("{line}");
	}
	for problem in catalog.problems() {
		eprintln!(
			"skipped a template: {}: {}",
			problem.kind.as_str(),
			problem.message
		);
	}
}

fn find<'a>(catalog: &'a Catalog, id: &str) -> CliResult<&'a Template> {
	if let Some((kind, name)) = id.split_once('/') {
		let kind = match kind {
			"project" => Kind::Project,
			"page" => Kind::Page,
			"theme" => Kind::Theme,
			other => {
				return Err(CliError::new(format!(
					"{other:?} is not a template kind (project, page, theme)"
				)));
			}
		};
		return catalog.get(kind, name).map_err(refuse);
	}
	let mut found = catalog.list().iter().filter(|t| t.id == id);
	match (found.next(), found.next()) {
		(Some(t), None) => Ok(t),
		(Some(_), Some(_)) => Err(CliError::new(format!(
			"more than one template is named {id}; say project/{id}, page/{id} or theme/{id}"
		))),
		_ => Err(refuse(
			catalog
				.get(Kind::Project, id)
				.expect_err("no template has this id"),
		)),
	}
}

/// Prints one template: its identity, parameters and files.
pub fn show_template(dir: Option<&Path>, id: &str) -> CliResult<()> {
	let catalog = catalog(dir);
	let t = find(&catalog, id)?;
	println!(
		"{} ({} template, version {}, format {})",
		t.id,
		t.kind.as_str(),
		t.version,
		t.format
	);
	println!("{}", t.name);
	if !t.description.is_empty() {
		println!("{}", t.description);
	}
	if !t.renderers.is_empty() {
		println!("Made for: {}", t.renderers.join(", "));
	}
	println!("Parameters:");
	for p in t.all_params() {
		println!("{}", describe_param(&p));
	}
	println!("Files:");
	for f in &t.files {
		println!("  {}  ({} bytes)", f.path, f.bytes.len());
	}
	Ok(())
}
