// Product metadata checks: icons, links, the readme, the licence and leftover template text.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::path::Path;

use li_model::{Node, StepType, Target};

use crate::diag::{Diagnostic, DiagnosticAt};
use crate::project::Project;

/// The largest `.ico` file a product may name. The directory is read, never the images, so this
/// is a size gate and not a decoder.
pub const ICON_MAX_BYTES: u64 = 256 * 1024;

/// The line a bundled template's licence file carries, and the one the examples' share.
const STAND_IN: &str = "This file is a stand-in.";

/// The licence file the bundled project templates write, before `{{product.name}}` is filled.
const TEMPLATE_LICENCE: &str = "{{product.name}} licence\n\nThis file is a stand-in. Replace it with your own licence text.\nIt grants no rights to any product.\n";

/// Product names the bundled templates and examples use as a sample. A layout that names one in
/// its text belongs to that sample product.
const SAMPLE_NAMES: &[&str] = &["Neutral Sample"];

/// The bind a licence page's acceptance control carries.
const LICENCE_BIND: &str = "licence.accepted";

const INSTALLER_FILE: &str = "installer/installer.toml";

/// One image in an icon file's directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IconImage {
	pub width: u32,
	pub height: u32,
	/// Bits per pixel, read from the colour count when the entry leaves it at 0.
	pub bits: u16,
}

/// Reads the directory of an `.ico` file without decoding any image. An error says what is
/// wrong in a sentence.
pub fn read_ico_directory(bytes: &[u8]) -> Result<Vec<IconImage>, String> {
	if bytes.len() < 6 {
		return Err("it is shorter than an icon header".into());
	}
	let word = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
	let long =
		|at: usize| u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
	if word(0) != 0 || word(2) != 1 {
		return Err("it is not an icon file (the header is not 0, 1)".into());
	}
	let count = usize::from(word(4));
	if count == 0 {
		return Err("it holds no images".into());
	}
	if bytes.len() < 6 + 16 * count {
		return Err("its image directory runs past the end of the file".into());
	}
	let mut images = Vec::with_capacity(count);
	for index in 0..count {
		let at = 6 + 16 * index;
		let size = long(at + 8) as usize;
		let offset = long(at + 12) as usize;
		if size == 0
			|| offset < 6 + 16 * count
			|| offset.checked_add(size).is_none_or(|end| end > bytes.len())
		{
			return Err(format!("image {} points outside the file", index + 1));
		}
		let dimension = |value: u8| if value == 0 { 256 } else { u32::from(value) };
		let bits = match (word(at + 6), bytes[at + 2]) {
			(0, 0) => 32,
			(0, 1 | 2) => 1,
			(0, 3..=16) => 4,
			(0, _) => 8,
			(bits, _) => bits,
		};
		images.push(IconImage {
			width: dimension(bytes[at]),
			height: dimension(bytes[at + 1]),
			bits,
		});
	}
	Ok(images)
}

/// Whether the icon has a 32 by 32 image at `max_bits` or fewer bits per pixel.
fn has_square_32(images: &[IconImage], max_bits: u16) -> bool {
	images
		.iter()
		.any(|i| i.width == 32 && i.height == 32 && i.bits <= max_bits)
}

pub(super) fn check_product(project: &Project, targets: &[&Target], d: &mut Vec<Diagnostic>) {
	let product = &project.installer.product;
	let f = INSTALLER_FILE;
	for (key, icon) in [
		("icon", &product.icon),
		("uninstall_icon", &product.uninstall_icon),
	] {
		if let Some(name) = icon.as_deref().filter(|n| !n.trim().is_empty()) {
			check_icon(project, targets, key, name, d);
		}
	}
	for (key, url) in [
		("homepage", &product.homepage),
		("support", &product.support),
	] {
		if let Some(url) = url.as_deref()
			&& let Err(why) = check_url(url)
		{
			d.push(
				Diagnostic::error(
					"bad-url",
					format!("product.{key} `{url}` is not usable: {why}"),
				)
				.in_file(f),
			);
		}
	}
	if let Some(readme) = product.readme.as_deref().filter(|r| !r.trim().is_empty()) {
		check_readme(project, targets, readme, d);
	}
	check_licence(project, targets, d);
	check_sample_names(project, d);
	check_uninstall_finish(project, d);
}

fn check_icon(
	project: &Project,
	targets: &[&Target],
	key: &str,
	name: &str,
	d: &mut Vec<Diagnostic>,
) {
	let f = INSTALLER_FILE;
	let path = project.dir.join(name);
	let bytes = match std::fs::read(&path) {
		Ok(b) => b,
		Err(e) => {
			d.push(
				Diagnostic::error(
					"bad-icon",
					format!("product.{key} `{name}` cannot be read: {e}"),
				)
				.in_file(f),
			);
			return;
		}
	};
	if bytes.len() as u64 > ICON_MAX_BYTES {
		d.push(
			Diagnostic::error(
				"icon-too-large",
				format!(
					"product.{key} `{name}` is {} KiB; the limit is {} KiB",
					(bytes.len() as u64).div_ceil(1024),
					ICON_MAX_BYTES / 1024
				),
			)
			.in_file(f),
		);
	}
	let images = match read_ico_directory(&bytes) {
		Ok(images) => images,
		Err(why) => {
			d.push(
				Diagnostic::error("bad-icon", format!("product.{key} `{name}`: {why}")).in_file(f),
			);
			return;
		}
	};
	for t in targets {
		if t.renderer == "win32-classic" && !has_square_32(&images, 8) {
			d.push(
				Diagnostic::error(
					"icon-no-classic",
					format!(
						"product.{key} `{name}` has no 32 by 32 image at 8 bits or fewer, which Windows 95 needs (target `{}`)",
						t.id
					),
				)
				.in_file(f)
				.at(DiagnosticAt::target(t.id.clone())),
			);
		}
		if t.renderer == "win16" && !has_square_32(&images, 4) {
			d.push(
				Diagnostic::error(
					"icon-no-16-colour",
					format!(
						"product.{key} `{name}` has no 32 by 32 image in 16 colours, which Windows 3.1 needs (target `{}`)",
						t.id
					),
				)
				.in_file(f)
				.at(DiagnosticAt::target(t.id.clone())),
			);
		}
	}
}

/// An `http` or `https` address with a host and no spaces or control characters.
fn check_url(url: &str) -> Result<(), &'static str> {
	let rest = url
		.strip_prefix("https://")
		.or_else(|| url.strip_prefix("http://"))
		.ok_or("it must start with http:// or https://")?;
	if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
		return Err("it has a space or control character");
	}
	let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
	if host.is_empty() || host.starts_with(':') || host.starts_with('@') {
		return Err("it has no host");
	}
	Ok(())
}

/// A name matched against a pattern whose `*` takes any run and `?` any one character, ignoring
/// case.
fn wildcard(pattern: &str, name: &str) -> bool {
	fn go(p: &[u8], n: &[u8]) -> bool {
		match p.split_first() {
			None => n.is_empty(),
			Some((b'*', rest)) => (0..=n.len()).any(|skip| go(rest, &n[skip..])),
			Some((b'?', rest)) => !n.is_empty() && go(rest, &n[1..]),
			Some((c, rest)) => n.first().is_some_and(|x| x == c) && go(rest, &n[1..]),
		}
	}
	go(
		pattern.to_ascii_lowercase().as_bytes(),
		name.to_ascii_lowercase().as_bytes(),
	)
}

/// The path below `{install}` a `to` names, with `/` separators and no leading slash, or `None`
/// for any other folder.
fn below_install(path: &str) -> Option<String> {
	let rest = path.strip_prefix("{install}")?;
	Some(rest.replace('\\', "/").trim_start_matches('/').to_owned())
}

fn check_readme(project: &Project, targets: &[&Target], readme: &str, d: &mut Vec<Diagnostic>) {
	let f = INSTALLER_FILE;
	let Some(wanted) = below_install(readme).filter(|w| !w.is_empty() && !w.ends_with('/')) else {
		d.push(
			Diagnostic::error(
				"readme-not-installed",
				format!(
					"product.readme `{readme}` must name a file below {{install}}, such as {{install}}/README.TXT"
				),
			)
			.in_file(f),
		);
		return;
	};
	let wanted = wanted.to_ascii_lowercase();
	for t in targets {
		let installed = project
			.components
			.components
			.iter()
			.filter(|c| c.applies_to(&t.id))
			.flat_map(|c| &c.files)
			.any(|rule| {
				let Some(to) = below_install(&rule.to) else {
					return false;
				};
				let from = rule.from.replace("{target}", &t.id);
				let source = Path::new(&from)
					.file_name()
					.map(|n| n.to_string_lossy().into_owned())
					.unwrap_or_default();
				if to.is_empty() || to.ends_with('/') {
					let (dir, file) = match wanted.rsplit_once('/') {
						Some((dir, file)) => (format!("{dir}/"), file.to_owned()),
						None => (String::new(), wanted.clone()),
					};
					dir == to.to_ascii_lowercase() && wildcard(&source, &file)
				} else {
					to.to_ascii_lowercase() == wanted
				}
			});
		if !installed {
			d.push(
				Diagnostic::error(
					"readme-not-installed",
					format!(
						"product.readme `{readme}` is not installed by any component of target `{}`",
						t.id
					),
				)
				.in_file(f)
				.at(DiagnosticAt::target(t.id.clone())),
			);
		}
	}
}

/// Whether any node in the tree is the licence page's acceptance control.
fn has_licence_control(node: &Node) -> bool {
	node.bind.as_deref() == Some(LICENCE_BIND)
		|| node.children.iter().any(has_licence_control)
		|| node.overrides.values().any(has_licence_control)
}

/// Whether the install flow shows a licence page on one of `targets`.
fn flow_has_licence_page(project: &Project, targets: &[&Target]) -> bool {
	let Some(flow) = project.flows.get("install") else {
		return false;
	};
	flow.steps
		.iter()
		.filter(|s| s.kind == StepType::Page)
		.filter_map(|s| s.layout.as_deref())
		.any(|layout| {
			targets.iter().any(|t| {
				project
					.layout_for(t, layout)
					.is_some_and(|l| has_licence_control(&l.root))
			})
		})
}

fn normalised(text: &str) -> String {
	text.replace("\r\n", "\n").trim().to_owned()
}

fn is_template_text(text: &str, product_name: &str) -> bool {
	let filled = TEMPLATE_LICENCE.replace("{{product.name}}", product_name);
	normalised(text) == normalised(&filled)
}

/// Whether the product's licence file is a bundled template's text exactly, once the product
/// name is filled in. This is what a build refuses; the looser "says it is a stand-in" test
/// (the examples' own licences) only warns.
pub fn licence_is_template_text(project: &Project) -> bool {
	let product = &project.installer.product;
	product
		.licence
		.as_deref()
		.and_then(|name| std::fs::read_to_string(project.dir.join(name)).ok())
		.is_some_and(|text| is_template_text(&text, &product.name))
}

fn check_licence(project: &Project, targets: &[&Target], d: &mut Vec<Diagnostic>) {
	let f = INSTALLER_FILE;
	let product = &project.installer.product;
	let named = product.licence.as_deref().filter(|l| !l.trim().is_empty());
	let text = named.and_then(|name| std::fs::read_to_string(project.dir.join(name)).ok());
	if flow_has_licence_page(project, targets) {
		match (named, &text) {
			(None, _) => d.push(
				Diagnostic::error(
					"licence-missing",
					"the install flow has a licence page and product.licence names no file",
				)
				.in_file(f),
			),
			(Some(name), None) => d.push(
				Diagnostic::error(
					"licence-missing",
					format!("the install flow has a licence page and `{name}` cannot be read"),
				)
				.in_file(f),
			),
			_ => {}
		}
	}
	if let (Some(name), Some(text)) = (named, &text)
		&& (is_template_text(text, &product.name) || text.contains(STAND_IN))
	{
		d.push(
			Diagnostic::warning(
				"licence-placeholder",
				format!(
					"`{name}` still holds stand-in text; write your own licence before shipping"
				),
			)
			.in_file(f),
		);
	}
}

/// Every string in a layout node's props, depth first.
fn collect_strings(value: &serde_json::Value, out: &mut Vec<String>) {
	match value {
		serde_json::Value::String(s) => out.push(s.clone()),
		serde_json::Value::Array(items) => items.iter().for_each(|v| collect_strings(v, out)),
		serde_json::Value::Object(map) => map.values().for_each(|v| collect_strings(v, out)),
		_ => {}
	}
}

fn node_strings(node: &Node, out: &mut Vec<String>) {
	for value in node.props.values() {
		collect_strings(value, out);
	}
	node.children.iter().for_each(|c| node_strings(c, out));
	node.overrides.values().for_each(|o| node_strings(o, out));
}

fn check_sample_names(project: &Project, d: &mut Vec<Diagnostic>) {
	let name = project.installer.product.name.as_str();
	let mut layouts: Vec<(String, String, &Node)> = Vec::new();
	for (id, layout) in &project.layouts {
		layouts.push((
			format!("installer/layouts/{id}.layout.json"),
			id.clone(),
			&layout.root,
		));
	}
	for theme in project.themes.values() {
		let dir = theme
			.dir
			.file_name()
			.map(|n| n.to_string_lossy().into_owned())
			.unwrap_or_default();
		for (id, layout) in &theme.layouts {
			layouts.push((
				format!("installer/themes/{dir}/layouts/{id}.layout.json"),
				id.clone(),
				&layout.root,
			));
		}
	}
	for (file, id, root) in layouts {
		let mut strings = Vec::new();
		node_strings(root, &mut strings);
		for sample in SAMPLE_NAMES.iter().filter(|s| **s != name) {
			if strings.iter().any(|s| s.contains(sample)) {
				d.push(
					Diagnostic::warning(
						"stale-product-name",
						format!(
							"layout `{id}` says \"{sample}\", a sample product's name, and this product is \"{name}\""
						),
					)
					.in_file(file.clone())
					.at(DiagnosticAt::layout(id.clone())),
				);
			}
		}
	}
}

fn finish_layout(flow: &li_model::Flow) -> Option<&str> {
	flow.steps
		.iter()
		.find(|s| s.kind == StepType::Finish)
		.and_then(|s| s.layout.as_deref())
		.filter(|l| !l.is_empty())
}

fn check_uninstall_finish(project: &Project, d: &mut Vec<Diagnostic>) {
	let (Some(install), Some(uninstall)) =
		(project.flows.get("install"), project.flows.get("uninstall"))
	else {
		return;
	};
	if let (Some(a), Some(b)) = (finish_layout(install), finish_layout(uninstall))
		&& a == b
	{
		d.push(
			Diagnostic::warning(
				"uninstall-finish-reuses-install",
				format!(
					"the uninstall flow ends on the install flow's `{a}` layout, which talks about installing"
				),
			)
			.in_file("installer/flows/uninstall.flow.json")
			.at(DiagnosticAt {
				flow: Some("uninstall".into()),
				layout: Some(b.to_owned()),
				..Default::default()
			}),
		);
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	pub(crate) fn ico(images: &[(u8, u8, u16)]) -> Vec<u8> {
		let mut out = vec![0, 0, 1, 0];
		out.extend((images.len() as u16).to_le_bytes());
		let mut offset = 6 + 16 * images.len() as u32;
		for (width, height, bits) in images {
			out.extend([*width, *height, 0, 0, 1, 0]);
			out.extend(bits.to_le_bytes());
			out.extend(4u32.to_le_bytes());
			out.extend(offset.to_le_bytes());
			offset += 4;
		}
		out.extend(std::iter::repeat_n(7u8, images.len() * 4));
		out
	}

	#[test]
	fn reads_the_directory() {
		let images = read_ico_directory(&ico(&[(16, 16, 4), (32, 32, 8), (0, 0, 32)])).unwrap();
		assert_eq!(images.len(), 3);
		assert!(has_square_32(&images, 8));
		assert!(!has_square_32(&images, 4));
		assert_eq!(images[2].width, 256);
	}

	#[test]
	fn rejects_a_bad_directory() {
		assert!(read_ico_directory(b"").is_err());
		assert!(read_ico_directory(b"PNG\x00\x00\x00\x00\x00").is_err());
		let mut cut = ico(&[(32, 32, 8)]);
		cut.truncate(cut.len() - 2);
		assert!(read_ico_directory(&cut).is_err());
		assert!(read_ico_directory(&[0, 0, 1, 0, 0, 0]).is_err());
	}

	#[test]
	fn urls() {
		assert!(check_url("https://example.org").is_ok());
		assert!(check_url("http://example.org/a?b#c").is_ok());
		assert!(check_url("ftp://example.org").is_err());
		assert!(check_url("https://").is_err());
		assert!(check_url("https://exa mple.org").is_err());
		assert!(check_url("example.org").is_err());
	}

	#[test]
	fn wildcards() {
		assert!(wildcard("*.TXT", "readme.txt"));
		assert!(wildcard("README.TXT", "readme.txt"));
		assert!(wildcard("read?e.txt", "README.TXT"));
		assert!(!wildcard("*.TXT", "readme.md"));
	}
}
