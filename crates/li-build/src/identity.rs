// The installer's identity for one target: every name, icon and version a built setup program shows.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! [`for_target`] is the one place that derives what a built installer says about its product:
//! the Version tab's strings and the fixed version, the two icon sets and where each came from,
//! the window titles, the Add or Remove Programs values known at build time, the Start menu
//! entries, and the names of the outputs. `build_for` stamps the setup program from it, and
//! `liminst identity` prints it, so neither keeps its own copy of the rules (D212).
//!
//! The rules, from `docs/stamp.md` and the metadata plan:
//!
//! - Icon group 1 is the project's `icon`, else the bundled Liminal installer icon; group 2 is
//!   `uninstall_icon`, else the bundled Liminal uninstaller icon (reduced to 16 and 32 pixels, as
//!   Explorer asks for nothing larger of the uninstaller). Windows 3.1 takes the 32 by 32,
//!   16-colour image of each.
//! - `FileDescription` is `{name} Setup`; `OriginalFilename` is `SETUP.EXE`; `InternalName` is
//!   `SETUP`; `LegalCopyright` is `copyright`, else `\u{a9} {publisher}` with no year.
//! - The fixed version is the first four numbers of the version: `1.2.3-beta.1` is 1.2.3.0;
//!   a part over 65535 clamps; a version with no number is 0.0.0.0 with a `version-not-numeric`
//!   warning. The strings keep the full text.
//! - A missing field gives its default and never a template leftover.

use std::path::{Path, PathBuf};

use li_model::project::Product;
use li_model::{Look, Target};
use li_stamp::{ExeIdentity, ExecutionLevel, FixedVersion, IconImage, IconSet, Stamp};
use serde::Serialize;

use crate::dos::{Flavour, flavour_for, slug_of};
use crate::project::Project;

/// The bundled Liminal installer icon (`assets/icons/dist`), shown when a product has none.
pub const DEFAULT_SETUP_ICON: &[u8] = include_bytes!("../../../assets/icons/dist/installer.ico");
/// The bundled Liminal uninstaller icon.
pub const DEFAULT_UNINSTALL_ICON: &[u8] =
	include_bytes!("../../../assets/icons/dist/uninstaller.ico");
/// The Windows 3.1 form of the installer icon: a 32 by 32, 16-colour image.
pub const DEFAULT_SETUP_ICON_WIN31: &[u8] =
	include_bytes!("../../../assets/icons/dist/installer-win31.ico");
/// The Windows 3.1 form of the uninstaller icon.
pub const DEFAULT_UNINSTALL_ICON_WIN31: &[u8] =
	include_bytes!("../../../assets/icons/dist/uninstaller-win31.ico");

/// The sizes the uninstaller's icon group keeps (D198): Explorer never asks for more.
pub const UNINSTALL_SIZES: [u16; 2] = [16, 32];

/// What `Comments` says in the Version tab.
pub const COMMENTS: &str = "Made with Liminal Installer";

/// The execution level the Win32 setup program asks for (D203; owner decision 6 of the metadata plan): the one place
/// to change it, or `None` to ship no manifest.
pub const EXECUTION_LEVEL: Option<ExecutionLevel> = Some(ExecutionLevel::RequireAdministrator);

/// What the manifest asks of Windows for a look: nothing for `classic` (D203's manifest, byte for
/// byte), themed controls and per-monitor DPI for `auto` and `modern` (D228). The runtime decides at
/// run time whether to use them; Windows 95 to Me and 2000 ignore both.
pub fn manifest_look(look: Look) -> li_stamp::Look {
	let modern = look != Look::Classic;
	li_stamp::Look {
		visual_styles: modern,
		dpi_aware: modern,
	}
}

/// Which kind of setup program a target gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
	/// `SETUP.EXE` for Windows 95 and later: icons, version strings and a manifest.
	Win32,
	/// `SETUP.EXE` for Windows 3.1: the two 32 by 32 icons.
	Win16,
	/// `SETUP.EXE` for DOS: nothing to stamp.
	Dos,
	/// Not a retro setup program: native packages, the web runner.
	Package,
}

/// Where an icon came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "path", rename_all = "kebab-case")]
pub enum IconSource {
	/// The product's own file, relative to the project's `installer/` folder.
	File(String),
	/// The bundled Liminal icon.
	Bundled,
}

/// One image of an icon, for the identity's text and JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ImageSummary {
	pub width: u16,
	pub height: u16,
	pub bits: u16,
	pub png: bool,
	pub bytes: usize,
}

/// One icon group: its source and the images that will be stamped.
#[derive(Debug, Clone, Serialize)]
pub struct IconChoice {
	pub source: IconSource,
	/// Whether this is the bundled Liminal icon, not the product's.
	pub is_default: bool,
	pub images: Vec<ImageSummary>,
	#[serde(skip)]
	pub set: IconSet,
}

/// How the uninstaller's icon is chosen. Today the owner's default applies (owner decision 1):
/// `uninstall_icon` when set, else the bundled uninstaller icon. [`UninstallIconSource::Derived`]
/// is the hook for a removal badge composited onto the product's icon; nothing produces it yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum UninstallIconSource {
	/// The product's `uninstall_icon`.
	ProductFile,
	/// The bundled Liminal uninstaller icon.
	Bundled,
	/// The product's icon with a removal badge. Reserved: not produced yet.
	Derived,
}

/// The Version tab's values for a Win32 setup program.
#[derive(Debug, Clone, Serialize)]
pub struct VersionTab {
	pub strings: Vec<(String, String)>,
	/// The fixed `FILEVERSION` and `PRODUCTVERSION`, `a.b.c.d`.
	pub fixed_version: String,
	/// The manifest's execution level, or `None` for no manifest.
	pub execution_level: Option<String>,
	/// The Win32 look the target asks for (`[target.win32] look`): `auto` and `modern` add common
	/// controls 6 and per-monitor DPI awareness to the manifest; `classic` adds nothing.
	pub look: Look,
}

/// A value Add or Remove Programs shows, known at build time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Field {
	pub name: String,
	pub value: String,
}

/// A shortcut in the product's Start menu folder or Program Manager group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
	pub name: String,
	pub target: String,
	/// Where it comes from: a component's id, or `runtime` for the ones the setup program adds.
	pub from: String,
}

/// The file names a build writes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Names {
	pub zip: String,
	pub floppy: String,
	/// The floppy's volume label.
	pub floppy_label: String,
	/// Setup's own readme, in the output folder.
	pub readme: String,
	/// What the setup program is called on disk.
	pub setup: String,
	pub pack: String,
}

/// A problem or a note about the identity, with a stable code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Note {
	pub code: String,
	pub message: String,
}

impl Note {
	fn new(code: &str, message: impl Into<String>) -> Note {
		Note {
			code: code.to_owned(),
			message: message.into(),
		}
	}
}

/// Everything a built installer says about its product, for one target.
#[derive(Debug, Clone, Serialize)]
pub struct InstallerIdentity {
	pub target: String,
	pub kind: Kind,
	pub product_id: String,
	pub name: String,
	pub publisher: String,
	pub version: String,
	pub description: String,
	pub copyright: String,
	pub homepage: Option<String>,
	pub support: Option<String>,
	pub licence_id: Option<String>,
	pub readme: Option<String>,
	/// The Version tab, for Win32.
	pub version_tab: Option<VersionTab>,
	/// Icon group 1.
	pub setup_icon: Option<IconChoice>,
	/// Icon group 2.
	pub uninstall_icon: Option<IconChoice>,
	pub uninstall_icon_source: UninstallIconSource,
	/// The window title to install and to remove.
	pub title_install: Option<String>,
	pub title_uninstall: Option<String>,
	/// The Add or Remove Programs values known at build time (Windows 95 and later).
	pub arp: Vec<Field>,
	/// The Start menu (Win32) or Program Manager (Win16) entries.
	pub start_menu: Vec<Entry>,
	pub names: Names,
	/// Things to tell the author; the build goes on.
	pub warnings: Vec<Note>,
	/// Things that stop a build: an icon file that cannot be read.
	pub errors: Vec<Note>,
}

impl InstallerIdentity {
	/// The stamp for a Win32 setup program, or `None` for another target.
	pub fn win32_stamp(&self) -> Option<Stamp> {
		if self.kind != Kind::Win32 {
			return None;
		}
		Some(Stamp {
			identity: Some(self.exe_identity()),
			setup_icon: self.setup_icon.as_ref().map(|i| i.set.clone()),
			uninstall_icon: self.uninstall_icon.as_ref().map(|i| i.set.clone()),
			manifest: EXECUTION_LEVEL,
			look: self
				.version_tab
				.as_ref()
				.map_or_else(Default::default, |t| manifest_look(t.look)),
		})
	}

	/// The icon sets for a Windows 3.1 setup program, as (group id, set).
	pub fn win16_groups(&self) -> Vec<(u16, &IconSet)> {
		if self.kind != Kind::Win16 {
			return vec![];
		}
		let mut groups = Vec::new();
		if let Some(i) = &self.setup_icon {
			groups.push((li_stamp::GROUP_SETUP, &i.set));
		}
		if let Some(i) = &self.uninstall_icon {
			groups.push((li_stamp::GROUP_UNINSTALL, &i.set));
		}
		groups
	}

	fn exe_identity(&self) -> ExeIdentity {
		let fixed = fixed_version(&self.version);
		ExeIdentity {
			company_name: self.publisher.clone(),
			file_description: format!("{} Setup", self.name),
			file_version: self.version.clone(),
			internal_name: "SETUP".into(),
			legal_copyright: self.copyright.clone(),
			original_filename: "SETUP.EXE".into(),
			product_name: self.name.clone(),
			product_version: self.version.clone(),
			comments: COMMENTS.into(),
			fixed_file_version: fixed,
			fixed_product_version: fixed,
		}
	}

	/// The identity as text, for `liminst identity`.
	pub fn to_text(&self) -> String {
		use std::fmt::Write;
		let mut o = String::new();
		let w = &mut o;
		let _ = writeln!(w, "{} {} for {}", self.name, self.version, self.target);
		let _ = writeln!(w, "  Publisher: {}", self.publisher);
		let _ = writeln!(w, "  Description: {}", self.description);
		let _ = writeln!(w, "  Copyright: {}", self.copyright);
		for (label, v) in [
			("Home page", &self.homepage),
			("Support", &self.support),
			("Licence id", &self.licence_id),
			("Read me", &self.readme),
		] {
			let _ = writeln!(w, "  {label}: {}", v.as_deref().unwrap_or("(none)"));
		}
		if let Some(tab) = &self.version_tab {
			let _ = writeln!(w, "\nVersion tab of {}", self.names.setup);
			for (k, v) in &tab.strings {
				let _ = writeln!(w, "  {k}: {v}");
			}
			let _ = writeln!(w, "  Fixed version: {}", tab.fixed_version);
			let _ = writeln!(
				w,
				"  Manifest: {}",
				tab.execution_level.as_deref().unwrap_or("none")
			);
			if tab.look != Look::Classic {
				let _ = writeln!(
					w,
					"  Look: {} (common controls 6 and per-monitor DPI in the manifest; the setup program decides at run time)",
					tab.look.name()
				);
			}
		}
		for (label, icon) in [
			("Setup icon (group 1)", &self.setup_icon),
			("Uninstall icon (group 2)", &self.uninstall_icon),
		] {
			let Some(icon) = icon else { continue };
			let from = match &icon.source {
				IconSource::File(p) => p.clone(),
				IconSource::Bundled => "the bundled Liminal icon".to_owned(),
			};
			let _ = writeln!(w, "\n{label}: {from}");
			for i in &icon.images {
				let _ = writeln!(
					w,
					"  {}x{}, {}",
					i.width,
					i.height,
					if i.png {
						"PNG".to_owned()
					} else {
						format!("{} bits", i.bits)
					}
				);
			}
		}
		if let (Some(a), Some(b)) = (&self.title_install, &self.title_uninstall) {
			let _ = writeln!(w, "\nWindow titles: {a:?} to install, {b:?} to remove");
		}
		if !self.arp.is_empty() {
			let _ = writeln!(w, "\nAdd or Remove Programs");
			for f in &self.arp {
				let _ = writeln!(w, "  {}: {}", f.name, f.value);
			}
		}
		if !self.start_menu.is_empty() {
			let _ = writeln!(w, "\nShortcuts");
			for e in &self.start_menu {
				let _ = writeln!(w, "  {} -> {} ({})", e.name, e.target, e.from);
			}
		}
		let _ = writeln!(w, "\nFiles");
		let n = &self.names;
		for (label, v) in [
			("Setup program", &n.setup),
			("Pack", &n.pack),
			("Readme", &n.readme),
			("Zip", &n.zip),
			("Floppy image", &n.floppy),
			("Floppy label", &n.floppy_label),
		] {
			let _ = writeln!(w, "  {label}: {v}");
		}
		for (label, notes) in [("Error", &self.errors), ("Warning", &self.warnings)] {
			for note in notes {
				let _ = writeln!(w, "{label} [{}]: {}", note.code, note.message);
			}
		}
		o
	}
}

/// The first four numbers of a version (D197): each dot-separated part contributes its leading
/// digits, and the first part with anything after its digits, or with none, is the last.
/// A part over 65535 clamps. `None` when the version has no number at all.
pub fn fixed_version_parts(version: &str) -> Option<FixedVersion> {
	let mut parts = [0u16; 4];
	let mut count = 0;
	for part in version.trim().trim_start_matches(['v', 'V']).split('.') {
		if count == 4 {
			break;
		}
		let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
		if digits.is_empty() {
			break;
		}
		parts[count] = digits.parse::<u64>().map_or(u16::MAX, |n| {
			u16::try_from(n.min(u64::from(u16::MAX))).unwrap_or(u16::MAX)
		});
		count += 1;
		if digits.len() != part.len() {
			break;
		}
	}
	(count > 0).then_some(FixedVersion(parts))
}

/// The fixed version, 0.0.0.0 when the version has no number.
pub fn fixed_version(version: &str) -> FixedVersion {
	fixed_version_parts(version).unwrap_or_default()
}

/// The icon file a target uses for its setup program. The model has one `icon` for the whole
/// product, so this is the single place a per-target override would go (owner decision: see
/// `docs/decisions.md`, D214).
fn setup_icon_file<'a>(product: &'a Product, _target: &Target) -> Option<&'a str> {
	product
		.icon
		.as_deref()
		.map(str::trim)
		.filter(|p| !p.is_empty())
}

fn uninstall_icon_file(product: &Product) -> Option<&str> {
	product
		.uninstall_icon
		.as_deref()
		.map(str::trim)
		.filter(|p| !p.is_empty())
}

/// How the uninstaller's icon is chosen for a product (the hook for a derived icon).
pub fn uninstall_icon_source(product: &Product) -> UninstallIconSource {
	if uninstall_icon_file(product).is_some() {
		UninstallIconSource::ProductFile
	} else {
		UninstallIconSource::Bundled
	}
}

fn summarise(set: &IconSet) -> Vec<ImageSummary> {
	set.images
		.iter()
		.map(|i: &IconImage| ImageSummary {
			width: i.width,
			height: i.height,
			bits: i.bit_count,
			png: i.format == li_stamp::ImageFormat::Png,
			bytes: i.data.len(),
		})
		.collect()
}

fn choice(source: IconSource, set: IconSet) -> IconChoice {
	IconChoice {
		is_default: source == IconSource::Bundled,
		images: summarise(&set),
		source,
		set,
	}
}

fn bundled(bytes: &'static [u8]) -> IconSet {
	// The files are committed and checked by li-stamp's tests; a failure here is a bad checkout.
	IconSet::parse(bytes).expect("a bundled icon parses")
}

/// Reads a product's icon file, or says why not.
fn read_icon(dir: &Path, rel: &str) -> Result<IconSet, String> {
	let path: PathBuf = dir.join(rel);
	let bytes = std::fs::read(&path).map_err(|e| format!("cannot read {rel}: {e}"))?;
	IconSet::parse(&bytes).map_err(|e| format!("{rel}: {e}"))
}

/// One icon group to fill: the product's file if it names one, and the bundled fallbacks.
struct Slot<'a> {
	file: Option<&'a str>,
	bundled: &'static [u8],
	bundled_win31: &'static [u8],
	/// The sizes the group keeps on Win32 (the whole set when `None`).
	sizes: Option<&'static [u16]>,
	what: &'static str,
}

/// Group 1 or 2 for a flavour: the product's file (or the bundled icon), reduced to what the
/// flavour shows. Notes go to `warnings`, a file that cannot be read to `errors`.
fn pick(
	project: &Project,
	flavour: Flavour,
	slot: &Slot,
	warnings: &mut Vec<Note>,
	errors: &mut Vec<Note>,
) -> IconChoice {
	let reduced = |set: IconSet| match slot.sizes {
		Some(sizes) if flavour == Flavour::Win32 => reduce(set, sizes),
		_ => set,
	};
	let fallback = || {
		let bytes = if flavour == Flavour::Win16 {
			slot.bundled_win31
		} else {
			slot.bundled
		};
		choice(IconSource::Bundled, reduced(bundled(bytes)))
	};
	let Some(rel) = slot.file else {
		return fallback();
	};
	let set = match read_icon(&project.dir, rel) {
		Ok(set) => set,
		Err(e) => {
			errors.push(Note::new("bad-icon", format!("{}: {e}", slot.what)));
			return fallback();
		}
	};
	if flavour == Flavour::Win16 && set.classic_16_colour().is_none() {
		warnings.push(Note::new(
			"icon-no-16-colour",
			format!(
				"{} {rel} has no 32 by 32, 16-colour image, which Windows 3.1 needs; the bundled Liminal icon is used for Windows 3.1",
				slot.what
			),
		));
		return fallback();
	}
	choice(IconSource::File(rel.to_owned()), reduced(set))
}

/// Keeps the images of the given sizes, or the whole set when none match.
fn reduce(set: IconSet, sizes: &[u16]) -> IconSet {
	let kept = set.only_sizes(sizes);
	if kept.images.is_empty() { set } else { kept }
}

/// The identity of the installer built for `target` at `version`.
pub fn for_target(project: &Project, target: &Target, version: &str) -> InstallerIdentity {
	let product = &project.installer.product;
	let flavour = flavour_for(target);
	let kind = match flavour {
		Some(Flavour::Win32) => Kind::Win32,
		Some(Flavour::Win16) => Kind::Win16,
		Some(Flavour::Dos) => Kind::Dos,
		None => Kind::Package,
	};
	let version = version.trim().trim_start_matches('v').to_owned();
	let (mut warnings, mut errors) = (Vec::new(), Vec::new());
	let name = product.name.clone();
	let slug = slug_of(&product.id);
	let base = format!("{slug}-{version}-{}", target.id);

	let (setup_icon, uninstall_icon) = match flavour {
		Some(f @ (Flavour::Win32 | Flavour::Win16)) => {
			let setup = Slot {
				file: setup_icon_file(product, target),
				bundled: DEFAULT_SETUP_ICON,
				bundled_win31: DEFAULT_SETUP_ICON_WIN31,
				sizes: None,
				what: "the setup icon",
			};
			let uninstall = Slot {
				file: uninstall_icon_file(product),
				bundled: DEFAULT_UNINSTALL_ICON,
				bundled_win31: DEFAULT_UNINSTALL_ICON_WIN31,
				sizes: Some(&UNINSTALL_SIZES),
				what: "the uninstall icon",
			};
			(
				Some(pick(project, f, &setup, &mut warnings, &mut errors)),
				Some(pick(project, f, &uninstall, &mut warnings, &mut errors)),
			)
		}
		_ => (None, None),
	};

	let mut version_tab = None;
	if flavour == Some(Flavour::Win32) {
		if fixed_version_parts(&version).is_none() {
			warnings.push(Note::new(
				"version-not-numeric",
				format!(
					"the version `{version}` has no number, so the fixed version is 0.0.0.0; the Version tab still shows the text"
				),
			));
		}
		let copyright = product.copyright_or_default();
		let fixed = fixed_version(&version);
		version_tab = Some(VersionTab {
			strings: vec![
				("CompanyName".into(), product.publisher.clone()),
				("FileDescription".into(), format!("{name} Setup")),
				("FileVersion".into(), version.clone()),
				("InternalName".into(), "SETUP".into()),
				("LegalCopyright".into(), copyright),
				("OriginalFilename".into(), "SETUP.EXE".into()),
				("ProductName".into(), name.clone()),
				("ProductVersion".into(), version.clone()),
				("Comments".into(), COMMENTS.into()),
			],
			fixed_version: fixed.to_string(),
			execution_level: EXECUTION_LEVEL.map(|l| format!("{l:?}")),
			look: target.win32.map_or(Look::Classic, |w| w.look),
		});
	}

	let homepage = clean(&product.homepage);
	let support = clean(&product.support);
	let readme = clean(&product.readme);
	let retro = matches!(flavour, Some(Flavour::Win32 | Flavour::Win16));
	let mut arp = Vec::new();
	if flavour == Some(Flavour::Win32) {
		let mut add = |n: &str, v: &str| {
			arp.push(Field {
				name: n.into(),
				value: v.into(),
			})
		};
		add("DisplayName", &name);
		add("DisplayVersion", &version);
		add("Publisher", &product.publisher);
		if let Some(h) = &homepage {
			add("URLInfoAbout", h);
		}
		if let Some(s) = &support {
			add("HelpLink", s);
		}
		if let Some(r) = &readme {
			add("Readme", r);
		}
	}

	let mut start_menu = Vec::new();
	if retro {
		for c in project
			.components
			.components
			.iter()
			.filter(|c| c.applies_to(&target.id))
		{
			for s in c.shortcut.iter().filter(|s| s.place == "start_menu") {
				start_menu.push(Entry {
					name: s.name.clone(),
					target: s.target.clone(),
					from: c.id.clone(),
				});
			}
		}
		start_menu.push(Entry {
			name: format!("Uninstall {name}"),
			target: "UNINST.EXE /U".into(),
			from: "runtime".into(),
		});
		if let Some(r) = &readme {
			start_menu.push(Entry {
				name: "Read me".into(),
				target: r.clone(),
				from: "readme".into(),
			});
		}
	}

	let label: String = slug
		.chars()
		.filter(char::is_ascii_alphanumeric)
		.collect::<String>()
		.to_ascii_uppercase()
		.chars()
		.take(11)
		.collect();
	let names = Names {
		zip: format!("{base}.zip"),
		floppy: format!("{base}-1440.img"),
		floppy_label: label,
		readme: "README.TXT".into(),
		setup: if flavour.is_some() {
			"SETUP.EXE".into()
		} else {
			String::new()
		},
		pack: if flavour.is_some() {
			"SETUP.LPK".into()
		} else {
			format!("{base}.lip")
		},
	};

	InstallerIdentity {
		target: target.id.clone(),
		kind,
		product_id: product.id.clone(),
		publisher: product.publisher.clone(),
		description: product.description_or_name().to_owned(),
		copyright: product.copyright_or_default(),
		homepage,
		support,
		licence_id: clean(&product.licence_id),
		readme,
		version_tab,
		title_install: retro.then(|| format!("{name} Setup")),
		title_uninstall: retro.then(|| format!("{name} Uninstall")),
		setup_icon,
		uninstall_icon,
		uninstall_icon_source: uninstall_icon_source(product),
		arp,
		start_menu,
		names,
		warnings,
		errors,
		name,
		version,
	}
}

fn clean(v: &Option<String>) -> Option<String> {
	v.as_deref()
		.map(str::trim)
		.filter(|s| !s.is_empty())
		.map(str::to_owned)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_fixed_version_is_the_first_four_numbers() {
		let f = |v| fixed_version_parts(v).map(|f| f.0);
		assert_eq!(f("1.2.3.4"), Some([1, 2, 3, 4]));
		assert_eq!(f("1.2.3-beta.1"), Some([1, 2, 3, 0]));
		assert_eq!(f("2026.12"), Some([2026, 12, 0, 0]));
		assert_eq!(f("v1.2.3+build5"), Some([1, 2, 3, 0]));
		assert_eq!(f("1.2.3.4.5"), Some([1, 2, 3, 4]));
		assert_eq!(f("70000.1"), Some([65535, 1, 0, 0]));
		assert_eq!(f("99999999999999999999.1"), Some([65535, 1, 0, 0]));
		assert_eq!(f("beta"), None);
		assert_eq!(f(""), None);
		assert_eq!(f(".1"), None);
		assert_eq!(fixed_version("beta").to_string(), "0.0.0.0");
	}

	#[test]
	fn the_bundled_icons_parse() {
		for bytes in [
			DEFAULT_SETUP_ICON,
			DEFAULT_UNINSTALL_ICON,
			DEFAULT_SETUP_ICON_WIN31,
			DEFAULT_UNINSTALL_ICON_WIN31,
		] {
			let set = IconSet::parse(bytes).unwrap();
			assert!(!set.images.is_empty());
		}
		assert!(
			IconSet::parse(DEFAULT_SETUP_ICON_WIN31)
				.unwrap()
				.classic_16_colour()
				.is_some()
		);
	}
}
