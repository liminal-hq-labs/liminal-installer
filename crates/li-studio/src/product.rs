// The product's identity: its name, links and icons, edited in `installer.toml`, and what a built setup program will show.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The Overview's Product card and "What SETUP.EXE will show" panel read and write through here.
//! The fields are the `[product]` table's; each edit rewrites that one key with `toml_edit`, so the
//! file's comments and spacing stay, and is one undo entry. An icon is an `.ico` copied beside
//! `installer.toml` (unless it is already there) and named by its field, in the same entry.
//! The identity is `li_build::identity::for_target`, the one place that derives what a build
//! stamps (D212): this module only puts it in a form the UI draws, with every icon image as a PNG.

use std::path::Path;

use li_build::identity::{self, IconChoice, IconSource, InstallerIdentity};
use li_model::project::VersionSource;
use serde::{Deserialize, Serialize};
use toml_edit::{DocumentMut, Item, Value};

use crate::backend::Problem;
use crate::error::StudioError;
use crate::history::Source;
use crate::icon_png::png_of;
use crate::project::{Doc, DocKey, Project, is_icon_name};
use crate::studio::Studio;

/// The `[product]` fields the Studio edits as text. `id` and `version` are not among them: the id
/// is the product's key everywhere, and the version has the Build panel.
pub const FIELDS: [&str; 9] = [
	"name",
	"publisher",
	"description",
	"homepage",
	"support",
	"copyright",
	"licence",
	"licence_id",
	"readme",
];

/// The two icon fields.
pub const ICON_FIELDS: [&str; 2] = ["icon", "uninstall_icon"];

/// The largest `.ico` the Studio copies in. The check `icon-too-large` has the project's own limit
/// and reports a file over it; this bounds what a hostile file can make the Studio read.
const COPY_LIMIT: u64 = 1024 * 1024;

/// The sizes the picker shows, in pixels.
const SHOWN_SIZES: [u16; 3] = [16, 32, 48];

/// The `[product]` fields as the UI reads them. A text field is empty when `installer.toml` has no key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct ProductData {
	pub id: String,
	pub name: String,
	pub publisher: String,
	/// The version as the Summary shows it (`from git-tag` when it comes from a tag).
	pub version: String,
	pub description: String,
	pub homepage: String,
	pub support: String,
	pub copyright: String,
	/// The licence file the licence page shows, beside `installer.toml`.
	pub licence: String,
	/// An SPDX licence expression for package metadata.
	pub licence_id: String,
	pub readme: String,
	/// The setup icon's path as written.
	pub icon: String,
	/// The uninstall icon's path as written.
	pub uninstall_icon: String,
}

/// One image of an icon, as the `.ico` stores it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct IconImageView {
	pub width: u16,
	pub height: u16,
	pub bits: u16,
	/// The image is stored as a PNG in the `.ico`, not a bitmap.
	pub png: bool,
	pub bytes: u32,
}

/// An image to draw: a PNG data URL of one of the icon's images.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct IconPreview {
	/// Pixels on a side.
	pub size: u16,
	/// The stored image's bit depth.
	pub bits: u16,
	pub data_url: String,
}

/// An icon: where it comes from and the images the UI draws.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct IconView {
	/// `icon` or `uninstall_icon`.
	pub field: String,
	/// The project's own file, as written, or none for the bundled Liminal icon.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub path: Option<String>,
	/// The icon is the bundled Liminal one and no field names it.
	pub is_default: bool,
	/// The file could be read as an `.ico` (always true for the bundled icon).
	pub readable: bool,
	/// Every image in the icon, for the list of what it holds.
	pub images: Vec<IconImageView>,
	/// The best image at 16, 32 and 48 pixels, in that order, where the icon has one.
	pub previews: Vec<IconPreview>,
	/// The 32 by 32, 16-colour image that Windows 3.1 and 16-colour displays use, when the icon has one.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub sixteen_colour: Option<IconPreview>,
}

/// A check's finding about one product field.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct FieldProblem {
	/// The `[product]` key the message names, such as `homepage` or `icon`.
	pub field: String,
	pub problem: Problem,
}

/// The Product card: the fields, the two icons, the checks about them and the targets that get a setup program.
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ProductView {
	pub product: ProductData,
	pub setup_icon: IconView,
	pub uninstall_icon: IconView,
	pub problems: Vec<FieldProblem>,
	/// The `os-arch:renderer` ids of the targets whose build makes a setup program that carries an identity.
	pub identity_targets: Vec<String>,
}

/// A name and a value, in order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct NamedValue {
	pub name: String,
	pub value: String,
}

/// A Start menu or Program Manager entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct StartEntry {
	pub name: String,
	pub target: String,
	/// A component's id, or `runtime` for the entries the setup program adds.
	pub from: String,
}

/// A note about the identity with its stable code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct IdentityNote {
	pub code: String,
	pub message: String,
}

/// What the Version tab shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct VersionTabView {
	pub strings: Vec<NamedValue>,
	pub fixed_version: String,
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub execution_level: Option<String>,
}

/// The file names a build writes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct OutputNames {
	pub zip: String,
	pub floppy: String,
	pub readme: String,
	pub setup: String,
}

/// Everything a built setup program says about its product, for one target (`li_build::identity::for_target`).
#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct IdentityView {
	/// The `os-arch:renderer` target.
	pub target: String,
	/// `win32`, `win16`, `dos` or `package`.
	pub kind: String,
	pub name: String,
	pub publisher: String,
	pub version: String,
	/// The version came from a git tag that was found; false when the tag is missing and `0.0.0` stands in.
	pub version_known: bool,
	pub description: String,
	pub copyright: String,
	/// What no field sets and a default fills: any of `description`, `copyright`, `icon`, `uninstall_icon`.
	pub from_default: Vec<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub version_tab: Option<VersionTabView>,
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub setup_icon: Option<IconView>,
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub uninstall_icon: Option<IconView>,
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub title_install: Option<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub title_uninstall: Option<String>,
	/// The Add or Remove Programs values known at build time.
	pub arp: Vec<NamedValue>,
	pub start_menu: Vec<StartEntry>,
	pub names: OutputNames,
	pub warnings: Vec<IdentityNote>,
	pub errors: Vec<IdentityNote>,
}

fn bad(what: &str, why: impl ToString) -> StudioError {
	StudioError::invalid(what, why)
}

fn installer_text(project: &Project) -> String {
	match project.get(&DocKey::Installer) {
		Some(Doc::Installer(text)) => text,
		_ => String::new(),
	}
}

/// The text with `[product] key` set to `value`, or taken out when `value` is `None`. The key's
/// spacing and the comment after its value stay.
pub fn set_product_text(text: &str, key: &str, value: Option<&str>) -> Result<String, StudioError> {
	let mut doc: DocumentMut = text.parse().map_err(|e| bad("installer.toml", e))?;
	let product = doc
		.get_mut("product")
		.and_then(Item::as_table_like_mut)
		.ok_or_else(|| bad("installer.toml", "it has no [product] table"))?;
	match value {
		Some(v) => {
			let mut new = Value::from(v);
			match product.get_mut(key) {
				Some(slot) => {
					if let Some(old) = slot.as_value() {
						*new.decor_mut() = old.decor().clone();
					}
					*slot = Item::Value(new);
				}
				None => {
					new.decor_mut().set_prefix(" ");
					product.insert(key, Item::Value(new));
				}
			}
		}
		None => {
			product.remove(key);
		}
	}
	Ok(doc.to_string())
}

fn clean(text: &str) -> String {
	text.trim().to_owned()
}

fn field_of(message: &str) -> Option<String> {
	let rest = message.strip_prefix("product.")?;
	let key: String = rest
		.chars()
		.take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
		.collect();
	(!key.is_empty()).then_some(key)
}

fn preview_of(image: &li_stamp::IconImage) -> Option<IconPreview> {
	Some(IconPreview {
		size: image.width,
		bits: image.bit_count,
		data_url: format!("data:image/png;base64,{}", base64(&png_of(image)?)),
	})
}

fn images_of(set: &li_stamp::IconSet) -> Vec<IconImageView> {
	set.images
		.iter()
		.map(|i| IconImageView {
			width: i.width,
			height: i.height,
			bits: i.bit_count,
			png: i.format == li_stamp::ImageFormat::Png,
			bytes: i.data.len() as u32,
		})
		.collect()
}

/// The best (deepest) image at each shown size.
fn previews_of(set: &li_stamp::IconSet) -> Vec<IconPreview> {
	SHOWN_SIZES
		.iter()
		.filter_map(|size| {
			set.images
				.iter()
				.filter(|i| i.width == *size && i.height == *size)
				.max_by_key(|i| i.bit_count)
				.and_then(preview_of)
		})
		.collect()
}

fn sixteen_colour_of(set: &li_stamp::IconSet) -> Option<IconPreview> {
	set.classic_16_colour().and_then(preview_of)
}

fn base64(bytes: &[u8]) -> String {
	const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
	let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
	for group in bytes.chunks(3) {
		let n = group
			.iter()
			.enumerate()
			.fold(0u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
		for i in 0..4 {
			if i <= group.len() {
				out.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char);
			} else {
				out.push('=');
			}
		}
	}
	out
}

fn bundled_for(field: &str) -> &'static [u8] {
	if field == "icon" {
		identity::DEFAULT_SETUP_ICON
	} else {
		identity::DEFAULT_UNINSTALL_ICON
	}
}

/// The icon a product field gives: its file, or the bundled Liminal icon when no field names one.
fn icon_view(root: &Path, field: &str, written: &str) -> IconView {
	let own = written.trim();
	if own.is_empty() {
		let set = li_stamp::IconSet::parse(bundled_for(field)).expect("a bundled icon parses");
		return IconView {
			field: field.to_owned(),
			path: None,
			is_default: true,
			readable: true,
			images: images_of(&set),
			previews: previews_of(&set),
			sixteen_colour: sixteen_colour_of(&set),
		};
	}
	let set = std::fs::read(root.join(own))
		.ok()
		.and_then(|bytes| li_stamp::IconSet::parse(&bytes).ok());
	IconView {
		field: field.to_owned(),
		path: Some(own.to_owned()),
		is_default: false,
		readable: set.is_some(),
		images: set.as_ref().map(images_of).unwrap_or_default(),
		previews: set.as_ref().map(previews_of).unwrap_or_default(),
		sixteen_colour: set.as_ref().and_then(sixteen_colour_of),
	}
}

/// The icon a build stamps, as the identity chose it.
fn choice_view(field: &str, c: &IconChoice) -> IconView {
	IconView {
		field: field.to_owned(),
		path: match &c.source {
			IconSource::File(p) => Some(p.clone()),
			IconSource::Bundled => None,
		},
		is_default: c.is_default,
		readable: true,
		images: images_of(&c.set),
		previews: previews_of(&c.set),
		sixteen_colour: sixteen_colour_of(&c.set),
	}
}

fn data_of(project: &Project) -> ProductData {
	let p = &project.installer.product;
	let text = |o: &Option<String>| o.clone().unwrap_or_default();
	ProductData {
		id: p.id.clone(),
		name: p.name.clone(),
		publisher: p.publisher.clone(),
		version: match &p.version {
			VersionSource::Literal(v) => v.clone(),
			VersionSource::From { from } => format!("from {from}"),
		},
		description: text(&p.description),
		homepage: text(&p.homepage),
		support: text(&p.support),
		copyright: text(&p.copyright),
		licence: text(&p.licence),
		licence_id: text(&p.licence_id),
		readme: text(&p.readme),
		icon: text(&p.icon),
		uninstall_icon: text(&p.uninstall_icon),
	}
}

fn view_of(identity: &InstallerIdentity, version_known: bool, project: &Project) -> IdentityView {
	let p = &project.installer.product;
	let blank = |o: &Option<String>| o.as_deref().is_none_or(|s| s.trim().is_empty());
	let mut from_default = Vec::new();
	if blank(&p.description) {
		from_default.push("description".to_owned());
	}
	if blank(&p.copyright) {
		from_default.push("copyright".to_owned());
	}
	if identity.setup_icon.as_ref().is_some_and(|i| i.is_default) {
		from_default.push("icon".to_owned());
	}
	if identity
		.uninstall_icon
		.as_ref()
		.is_some_and(|i| i.is_default)
	{
		from_default.push("uninstall_icon".to_owned());
	}
	let pairs = |v: &[li_build::identity::Field]| {
		v.iter()
			.map(|f| NamedValue {
				name: f.name.clone(),
				value: f.value.clone(),
			})
			.collect()
	};
	let notes = |v: &[li_build::identity::Note]| {
		v.iter()
			.map(|n| IdentityNote {
				code: n.code.clone(),
				message: n.message.clone(),
			})
			.collect()
	};
	IdentityView {
		target: identity.target.clone(),
		kind: match identity.kind {
			identity::Kind::Win32 => "win32",
			identity::Kind::Win16 => "win16",
			identity::Kind::Dos => "dos",
			identity::Kind::Package => "package",
		}
		.to_owned(),
		name: identity.name.clone(),
		publisher: identity.publisher.clone(),
		version: identity.version.clone(),
		version_known,
		description: identity.description.clone(),
		copyright: identity.copyright.clone(),
		from_default,
		version_tab: identity.version_tab.as_ref().map(|t| VersionTabView {
			strings: t
				.strings
				.iter()
				.map(|(name, value)| NamedValue {
					name: name.clone(),
					value: value.clone(),
				})
				.collect(),
			fixed_version: t.fixed_version.clone(),
			execution_level: t.execution_level.clone(),
		}),
		setup_icon: identity.setup_icon.as_ref().map(|c| choice_view("icon", c)),
		uninstall_icon: identity
			.uninstall_icon
			.as_ref()
			.map(|c| choice_view("uninstall_icon", c)),
		title_install: identity.title_install.clone(),
		title_uninstall: identity.title_uninstall.clone(),
		arp: pairs(&identity.arp),
		start_menu: identity
			.start_menu
			.iter()
			.map(|e| StartEntry {
				name: e.name.clone(),
				target: e.target.clone(),
				from: e.from.clone(),
			})
			.collect(),
		names: OutputNames {
			zip: identity.names.zip.clone(),
			floppy: identity.names.floppy.clone(),
			readme: identity.names.readme.clone(),
			setup: identity.names.setup.clone(),
		},
		warnings: notes(&identity.warnings),
		errors: notes(&identity.errors),
	}
}

/// A name for the copy of an icon in `installer/`: the file's own name made safe, `.ico` in
/// lower case, and `-2`, `-3` and so on when another file with other bytes is already there.
fn copy_name(root: &Path, source: &Path, bytes: &[u8], other_in_use: Option<&str>) -> String {
	let stem: String = source
		.file_stem()
		.map(|s| s.to_string_lossy().into_owned())
		.unwrap_or_default()
		.chars()
		.map(|c| {
			if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') {
				c
			} else {
				'-'
			}
		})
		.collect();
	let stem = stem.trim_matches('-');
	let stem = if stem.is_empty() { "icon" } else { stem };
	for n in 1.. {
		let name = if n == 1 {
			format!("{stem}.ico")
		} else {
			format!("{stem}-{n}.ico")
		};
		if other_in_use == Some(name.as_str()) {
			continue;
		}
		match std::fs::read(root.join(&name)) {
			Ok(existing) if existing != bytes => continue,
			_ => return name,
		}
	}
	unreachable!()
}

impl Studio {
	/// The Product card: the fields, both icons, the checks about them and the targets that get an identity.
	pub fn get_product(&self) -> Result<ProductView, StudioError> {
		let problems = self.check_project()?;
		self.with_project(|p| {
			let data = data_of(p);
			let problems = problems
				.into_iter()
				.filter_map(|problem| {
					field_of(&problem.message).map(|field| FieldProblem { field, problem })
				})
				.collect();
			// The targets with the most to show first: Windows 95 and later, then Windows 3.1, then DOS.
			let mut ranked: Vec<(u8, String)> = p
				.installer
				.targets
				.iter()
				.filter_map(|t| {
					let rank = match li_build::dos::flavour_for(t)? {
						li_build::dos::Flavour::Win32 => 0,
						li_build::dos::Flavour::Win16 => 1,
						li_build::dos::Flavour::Dos => 2,
					};
					Some((rank, t.full_id()))
				})
				.collect();
			ranked.sort_by_key(|(rank, _)| *rank);
			let identity_targets = ranked.into_iter().map(|(_, id)| id).collect();
			Ok(ProductView {
				setup_icon: icon_view(&p.root, "icon", &data.icon),
				uninstall_icon: icon_view(&p.root, "uninstall_icon", &data.uninstall_icon),
				product: data,
				problems,
				identity_targets,
			})
		})
	}

	/// Sets one `[product]` text field, as one undoable change. An empty value takes the key out
	/// (not for `name` and `publisher`, which a product needs). The value is one line.
	pub fn set_product_field(
		&self,
		field: &str,
		value: &str,
		label: &str,
		source: Source,
	) -> Result<ProductView, StudioError> {
		if !FIELDS.contains(&field) {
			return Err(bad(
				"product field",
				format!(
					"`{field}` is not one the Studio edits; the fields are {}",
					FIELDS.join(", ")
				),
			));
		}
		let value = clean(value);
		if value.contains(['\n', '\r']) {
			return Err(bad(field, "it is one line"));
		}
		if value.is_empty() && matches!(field, "name" | "publisher") {
			return Err(bad(field, "a product needs one"));
		}
		let text = self.with_project(|p| {
			set_product_text(
				&installer_text(p),
				field,
				(!value.is_empty()).then_some(value.as_str()),
			)
		})?;
		self.apply(DocKey::Installer, Some(Doc::Installer(text)), label, source)?;
		self.get_product()
	}

	/// Chooses an icon file for `icon` or `uninstall_icon`, or clears the field with `None`, as one
	/// undoable change. A file outside `installer/` is copied beside `installer.toml`; one inside is
	/// only named. A file that is not a good `.ico` is accepted and the checks say what is wrong.
	pub fn set_product_icon(
		&self,
		field: &str,
		from: Option<&Path>,
		label: &str,
		source: Source,
	) -> Result<ProductView, StudioError> {
		if !ICON_FIELDS.contains(&field) {
			return Err(bad(
				"icon field",
				format!("`{field}` is not an icon field; they are icon and uninstall_icon"),
			));
		}
		let Some(from) = from else {
			let text = self.with_project(|p| set_product_text(&installer_text(p), field, None))?;
			self.apply(DocKey::Installer, Some(Doc::Installer(text)), label, source)?;
			return self.get_product();
		};
		if !from
			.extension()
			.is_some_and(|e| e.eq_ignore_ascii_case("ico"))
		{
			return Err(bad("icon", "it must be an .ico file"));
		}
		let meta = std::fs::metadata(from).map_err(|e| StudioError::io(from, e))?;
		if !meta.is_file() {
			return Err(bad("icon", "it is not a file"));
		}
		if meta.len() > COPY_LIMIT {
			return Err(bad(
				"icon",
				format!("it is larger than {} KiB", COPY_LIMIT / 1024),
			));
		}
		let bytes = std::fs::read(from).map_err(|e| StudioError::io(from, e))?;
		let (root, other) = self.with_project(|p| {
			let other = if field == "icon" {
				p.installer.product.uninstall_icon.clone()
			} else {
				p.installer.product.icon.clone()
			};
			Ok((p.root.clone(), other))
		})?;
		// Already inside the project: name it, copy nothing.
		let inside = from
			.canonicalize()
			.ok()
			.zip(root.canonicalize().ok())
			.and_then(|(f, r)| f.strip_prefix(&r).ok().map(Path::to_path_buf))
			.map(|rel| rel.to_string_lossy().replace('\\', "/"));
		let (name, copy) = match inside {
			Some(rel) => (rel, false),
			None => (copy_name(&root, from, &bytes, other.as_deref()), true),
		};
		let text =
			self.with_project(|p| set_product_text(&installer_text(p), field, Some(&name)))?;
		let mut changes = vec![(DocKey::Installer, Some(Doc::Installer(text)))];
		if copy {
			debug_assert!(is_icon_name(&name));
			changes.insert(0, (DocKey::Icon(name), Some(Doc::Asset(bytes))));
		}
		self.apply_group(changes, label, source)?;
		self.get_product()
	}

	/// What a build of `target` will show: the identity `li_build::identity::for_target` derives,
	/// with each icon's images as PNG data URLs.
	pub fn installer_identity(&self, target: &str) -> Result<IdentityView, StudioError> {
		let (root, full) = self.with_project(|p| {
			let t = crate::targets_edit::find(p, target)?;
			Ok((p.root.clone(), t.full_id()))
		})?;
		let eng = li_engine::Project::load_installer_dir(&root)
			.map_err(|e| StudioError::Backend(crate::backend::BackendError(e.to_string())))?;
		let t = eng
			.installer
			.targets
			.iter()
			.find(|t| t.full_id() == full)
			.ok_or_else(|| StudioError::NotFound(format!("target `{full}`")))?
			.clone();
		let (version, known) = match li_build::build::resolve_version(&eng, None) {
			Ok(v) => (v, true),
			Err(_) => ("0.0.0".to_owned(), false),
		};
		let identity = identity::for_target(&eng, &t, &version);
		Ok(view_of(&identity, known, &Project::open(&root)?))
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::studio::testutil::open_example;

	/// An example opened with the engine's checks, as the Studio runs.
	fn engine_example() -> (tempfile::TempDir, Studio, std::path::PathBuf) {
		let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/lt-fizz");
		let dir = tempfile::tempdir().unwrap();
		crate::studio::testutil::copy_dir(&src, dir.path());
		let studio = Studio::new(Box::new(crate::engine::EngineBackend));
		studio.open(dir.path()).unwrap();
		let root = dir.path().join("installer");
		(dir, studio, root)
	}

	fn read(root: &Path, name: &str) -> String {
		std::fs::read_to_string(root.join(name)).unwrap()
	}

	#[test]
	fn a_field_edit_keeps_the_files_comments_and_is_one_undo() {
		let (_d, s, root) = open_example("lt-fizz");
		let before = read(&root, "installer.toml");
		let view = s
			.set_product_field(
				"description",
				"A very fizzy game",
				"Description",
				Source::Ui,
			)
			.unwrap();
		assert_eq!(view.product.description, "A very fizzy game");
		let after = read(&root, "installer.toml");
		assert!(
			after.contains("description = \"A very fizzy game\""),
			"{after}"
		);
		// Everything else is byte for byte what it was.
		assert_eq!(
			after.replace("description = \"A very fizzy game\"\n", ""),
			before
		);
		let view = s
			.set_product_field("name", "Lt. Fizz", "Name", Source::Ui)
			.unwrap();
		assert_eq!(view.product.name, "Lt. Fizz");
		assert!(read(&root, "installer.toml").starts_with("# Lieutenant Fizz example project"));
		// Two edits, two undo entries, and the first undo puts back only the name.
		s.undo(Source::Ui).unwrap();
		assert!(read(&root, "installer.toml").contains("A very fizzy game"));
		s.undo(Source::Ui).unwrap();
		assert_eq!(read(&root, "installer.toml"), before);
	}

	#[test]
	fn an_existing_value_keeps_its_spacing_and_trailing_comment() {
		let text = "[product]\nid        = \"a\"\nname      = \"Old\" # shown in the title\npublisher = \"P\"\nversion   = \"1\"\n";
		let out = set_product_text(text, "name", Some("New")).unwrap();
		assert_eq!(
			out,
			"[product]\nid        = \"a\"\nname      = \"New\" # shown in the title\npublisher = \"P\"\nversion   = \"1\"\n"
		);
		let out = set_product_text(&out, "name", None).unwrap();
		assert!(!out.contains("name"));
	}

	#[test]
	fn an_empty_value_takes_the_key_out_and_name_cannot_be_empty() {
		let (_d, s, root) = open_example("lt-fizz");
		s.set_product_field("homepage", "https://example.org", "Home", Source::Ui)
			.unwrap();
		assert!(read(&root, "installer.toml").contains("homepage"));
		let view = s
			.set_product_field("homepage", "  ", "Home", Source::Ui)
			.unwrap();
		assert_eq!(view.product.homepage, "");
		assert!(!read(&root, "installer.toml").contains("homepage"));
		assert!(
			s.set_product_field("name", "", "x", Source::Ui)
				.unwrap_err()
				.to_string()
				.contains("needs one")
		);
		assert!(
			s.set_product_field("id", "x", "x", Source::Ui)
				.unwrap_err()
				.to_string()
				.contains("not one the Studio edits")
		);
		assert!(
			s.set_product_field("description", "a\nb", "x", Source::Ui)
				.is_err()
		);
	}

	#[test]
	fn a_change_that_changes_nothing_records_nothing() {
		let (_d, s, _root) = open_example("lt-fizz");
		let name = s.get_product().unwrap().product.name;
		s.set_product_field("name", &name, "Same", Source::Ui)
			.unwrap();
		assert!(!s.history().can_undo);
	}

	#[test]
	fn the_product_names_its_checks_by_field() {
		let (_d, s, _root) = engine_example();
		let view = s
			.set_product_field("homepage", "example.org", "Home", Source::Ui)
			.unwrap();
		let found: Vec<_> = view
			.problems
			.iter()
			.filter(|p| p.problem.code.as_deref() == Some("bad-url"))
			.collect();
		assert_eq!(found.len(), 1, "{:?}", view.problems);
		assert_eq!(found[0].field, "homepage");
	}

	fn an_ico(dir: &Path, name: &str) -> std::path::PathBuf {
		let path = dir.join(name);
		std::fs::write(&path, identity::DEFAULT_SETUP_ICON).unwrap();
		path
	}

	#[test]
	fn an_icon_is_copied_beside_installer_toml_in_one_undo_with_the_field() {
		let (d, s, root) = open_example("lt-fizz");
		let before = read(&root, "installer.toml");
		let picked = an_ico(d.path(), "My Game.ico");
		let view = s
			.set_product_icon("icon", Some(&picked), "Icon", Source::Ui)
			.unwrap();
		assert_eq!(view.product.icon, "My-Game.ico");
		assert!(!view.setup_icon.is_default);
		assert!(view.setup_icon.readable);
		assert!(root.join("My-Game.ico").is_file());
		assert!(read(&root, "installer.toml").contains("icon = \"My-Game.ico\""));
		assert!(view.uninstall_icon.is_default);
		// One undo takes back the field and the copy.
		s.undo(Source::Ui).unwrap();
		assert_eq!(read(&root, "installer.toml"), before);
		assert!(!root.join("My-Game.ico").exists());
		s.redo(Source::Ui).unwrap();
		assert!(root.join("My-Game.ico").is_file());
	}

	#[test]
	fn two_icons_with_one_name_and_other_bytes_do_not_overwrite_each_other() {
		let (d, s, root) = open_example("lt-fizz");
		let one = an_ico(d.path(), "app.ico");
		s.set_product_icon("icon", Some(&one), "Icon", Source::Ui)
			.unwrap();
		let other = d.path().join("elsewhere");
		std::fs::create_dir_all(&other).unwrap();
		let two = other.join("app.ico");
		std::fs::write(&two, identity::DEFAULT_UNINSTALL_ICON).unwrap();
		let view = s
			.set_product_icon("uninstall_icon", Some(&two), "Icon", Source::Ui)
			.unwrap();
		assert_eq!(view.product.icon, "app.ico");
		assert_eq!(view.product.uninstall_icon, "app-2.ico");
		assert_eq!(
			std::fs::read(root.join("app.ico")).unwrap(),
			identity::DEFAULT_SETUP_ICON
		);
	}

	#[test]
	fn an_icon_already_in_the_project_is_named_and_not_copied() {
		let (_d, s, root) = open_example("lt-fizz");
		let inside = an_ico(&root, "mine.ico");
		let view = s
			.set_product_icon("icon", Some(&inside), "Icon", Source::Ui)
			.unwrap();
		assert_eq!(view.product.icon, "mine.ico");
		assert!(!root.join("mine-2.ico").exists());
	}

	#[test]
	fn clearing_an_icon_leaves_the_file_and_goes_back_to_the_default() {
		let (d, s, root) = open_example("lt-fizz");
		let picked = an_ico(d.path(), "x.ico");
		s.set_product_icon("icon", Some(&picked), "Icon", Source::Ui)
			.unwrap();
		let view = s
			.set_product_icon("icon", None, "Clear", Source::Ui)
			.unwrap();
		assert_eq!(view.product.icon, "");
		assert!(view.setup_icon.is_default);
		assert!(root.join("x.ico").is_file());
	}

	#[test]
	fn a_wrong_file_is_refused_and_a_bad_ico_is_accepted_with_the_checks_saying_why() {
		let (d, s, root) = engine_example();
		let txt = d.path().join("a.txt");
		std::fs::write(&txt, b"x").unwrap();
		assert!(
			s.set_product_icon("icon", Some(&txt), "x", Source::Ui)
				.unwrap_err()
				.to_string()
				.contains(".ico")
		);
		assert!(s.set_product_icon("nope", None, "x", Source::Ui).is_err());
		let bad = d.path().join("bad.ico");
		std::fs::write(&bad, b"not an icon").unwrap();
		let view = s
			.set_product_icon("icon", Some(&bad), "x", Source::Ui)
			.unwrap();
		assert!(!view.setup_icon.readable);
		assert!(
			view.problems
				.iter()
				.any(|p| p.field == "icon" && p.problem.code.as_deref() == Some("bad-icon")),
			"{:?}",
			view.problems
		);
		assert!(root.join("bad.ico").is_file());
	}

	#[test]
	fn the_default_icons_are_the_bundled_ones_with_png_previews() {
		let (_d, s, _root) = open_example("lt-fizz");
		let view = s.get_product().unwrap();
		for icon in [&view.setup_icon, &view.uninstall_icon] {
			assert!(icon.is_default && icon.path.is_none());
			assert_eq!(
				icon.previews.iter().map(|p| p.size).collect::<Vec<_>>(),
				[16, 32, 48]
			);
			// The deepest image of each size is the one drawn.
			assert!(icon.previews.iter().all(|p| p.bits == 32));
			assert!(
				icon.previews
					.iter()
					.all(|p| p.data_url.starts_with("data:image/png;base64,"))
			);
			let classic = icon.sixteen_colour.as_ref().unwrap();
			assert_eq!((classic.size, classic.bits), (32, 4));
		}
		// Windows 95 and later come first, then Windows 3.1, then DOS; the other targets are left out.
		assert_eq!(
			view.identity_targets,
			[
				"windows-x86:win32-classic",
				"windows-x86_64:win32-classic",
				"win16-x86:win16",
				"dos-x86:tui-retro"
			]
		);
	}

	#[test]
	fn the_identity_of_a_target_with_no_fields_says_default_and_names_no_template() {
		let (_d, s, _root) = open_example("lt-fizz");
		let id = s.installer_identity("windows-x86:win32-classic").unwrap();
		assert_eq!(id.kind, "win32");
		for key in ["description", "copyright", "icon", "uninstall_icon"] {
			assert!(id.from_default.iter().any(|k| k == key), "{key}");
		}
		let tab = id.version_tab.as_ref().unwrap();
		let string = |n: &str| {
			tab.strings
				.iter()
				.find(|s| s.name == n)
				.map(|s| s.value.clone())
				.unwrap()
		};
		assert_eq!(string("FileDescription"), format!("{} Setup", id.name));
		assert_eq!(string("LegalCopyright"), format!("\u{a9} {}", id.publisher));
		assert_eq!(
			id.title_install.as_deref(),
			Some(format!("{} Setup", id.name).as_str())
		);
		assert!(id.setup_icon.as_ref().unwrap().is_default);
		let json = serde_json::to_string(&id).unwrap();
		assert!(!json.contains("Neutral Sample"));
		assert!(
			id.start_menu
				.iter()
				.any(|e| e.name == format!("Uninstall {}", id.name))
		);
	}

	#[test]
	fn the_identity_follows_the_fields_and_their_edits() {
		let (d, s, _root) = open_example("lt-fizz");
		s.set_product_field("copyright", "(c) 2026 Fizz Co", "c", Source::Ui)
			.unwrap();
		s.set_product_field("description", "Fizzes", "d", Source::Ui)
			.unwrap();
		s.set_product_field("readme", "{install}/README.TXT", "r", Source::Ui)
			.unwrap();
		let picked = an_ico(d.path(), "fizz.ico");
		s.set_product_icon("icon", Some(&picked), "i", Source::Ui)
			.unwrap();
		let id = s.installer_identity("windows-x86:win32-classic").unwrap();
		assert!(
			!id.from_default
				.iter()
				.any(|k| k == "copyright" || k == "description" || k == "icon")
		);
		assert!(id.from_default.iter().any(|k| k == "uninstall_icon"));
		let icon = id.setup_icon.unwrap();
		assert_eq!(icon.path.as_deref(), Some("fizz.ico"));
		assert!(!icon.is_default);
		assert!(id.start_menu.iter().any(|e| e.name == "Read me"));
		assert!(id.arp.iter().any(|f| f.name == "Readme"));
		assert_eq!(id.copyright, "(c) 2026 Fizz Co");
	}

	#[test]
	fn a_package_target_has_no_icons_and_an_unknown_target_is_refused() {
		let (_d, s, _root) = open_example("lt-fizz");
		let id = s.installer_identity("linux-x86_64:tui").unwrap();
		assert_eq!(id.kind, "package");
		assert!(id.setup_icon.is_none() && id.version_tab.is_none());
		assert!(s.installer_identity("beos-ppc").is_err());
	}

	#[test]
	fn the_identity_answers_quickly() {
		let (_d, s, _root) = open_example("lt-fizz");
		let start = std::time::Instant::now();
		s.installer_identity("windows-x86:win32-classic").unwrap();
		assert!(start.elapsed().as_millis() < 500, "{:?}", start.elapsed());
	}

	#[test]
	fn an_agent_sets_a_field_and_reads_the_identity_without_pictures_unless_it_asks() {
		use serde_json::json;
		let (_d, s, root) = open_example("lt-fizz");
		let call = |name: &str, args: serde_json::Value| {
			crate::mcp_authoring::call(&s, name, &args)
				.expect("a tool of the module")
				.unwrap()
		};
		let view = call(
			"set_product_field",
			json!({"field": "support", "value": "https://example.org/help"}),
		);
		assert_eq!(view["product"]["support"], "https://example.org/help");
		assert!(read(&root, "installer.toml").contains("support"));
		let plain = call("installer_identity", json!({"target": "windows-x86"}));
		assert!(!plain.to_string().contains("data:image/png"));
		assert_eq!(plain["setup_icon"]["is_default"], true);
		let with = call(
			"installer_identity",
			json!({"target": "windows-x86", "images": true}),
		);
		assert!(with.to_string().contains("data:image/png"));
		assert!(
			!call("get_product", json!({}))
				.to_string()
				.contains("data:image/png")
		);
		s.undo(Source::Mcp).unwrap();
		assert!(!read(&root, "installer.toml").contains("support"));
	}

	#[test]
	fn base64_matches_the_standard_examples() {
		assert_eq!(base64(b""), "");
		assert_eq!(base64(b"f"), "Zg==");
		assert_eq!(base64(b"fo"), "Zm8=");
		assert_eq!(base64(b"foo"), "Zm9v");
		assert_eq!(base64(b"foobar"), "Zm9vYmFy");
	}
}
