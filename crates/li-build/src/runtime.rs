// The runtime options a target can choose, and what each one needs, reaches and shows.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A **runtime option** is a renderer plus its look settings, chosen on a target (D226). This
//! module is the one table of what each option is and what it asks of a machine, beside
//! [`crate::catalogue`]'s tables of target ids and outputs. `liminst check`, `build`, the Studio
//! and the MCP tools all read it, so no screen carries a rule of its own and the web view only
//! words the codes and numbers (D239).
//!
//! - [`runtime_options`] lists every option with its measured or estimated size, what it needs,
//!   where it runs, what happens below that and the settings it reads.
//! - [`runtime_matrix`] answers, for one target of a project, what a person sees on each kind of
//!   Windows, which target runs it and how sure that is.
//! - [`option_id_for`] says which option a target's renderer and look make.
//!
//! The sizes are the spikes' numbers and are `Estimate` until a build finds the runtime file
//! itself; a size nobody has measured is `Unknown`, never a guess.

use li_model::theme::ThemeMeta;
use li_model::{Look, Target};
use serde::Serialize;

use crate::project::Project;

/// A Windows `web` or `winui3` runtime this small beside the product is the larger part of the
/// download (owner decision 14: 50 MB, decimal).
pub const RUNTIME_OUTWEIGHS_BYTES: u64 = 50_000_000;

/// Whether `check` and `build` refuse a `canvas` target for the Lintel runtime, which does not
/// exist yet (`runtime-placeholder`, D238). It is off because the bundled examples and the
/// `tauri-app` template build `canvas` targets for Linux and macOS packages and name `setup-exe`
/// on Windows, which the build already skips with a note; turning it on refuses them all.
pub const REFUSE_PLACEHOLDER_RUNTIME: bool = false;

/// How ready an option is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum OptionStatus {
	Ready,
	Experimental,
	/// Listed so a person sees it is coming; a build refuses it or only writes its inputs.
	Placeholder,
}

/// How a size was arrived at (D239).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum SizeKind {
	/// A build found the runtime file and read its size.
	Measured,
	/// The spike's number, said as such.
	Estimate,
	Unknown,
}

/// What an option's setup program weighs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Size {
	/// The setup program or runtime folder, unpacked.
	#[cfg_attr(feature = "ts", ts(type = "number | null"))]
	pub bytes: Option<u64>,
	/// Files in it, when it is a folder.
	pub files: Option<u32>,
	/// Deflated or zipped, when that was measured.
	#[cfg_attr(feature = "ts", ts(type = "number | null"))]
	pub compressed_bytes: Option<u64>,
	pub kind: SizeKind,
	/// Where the number comes from, in words an engineer reads.
	pub source: String,
}

/// Something the person's machine must have, as a code the Studio words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum NeedCode {
	/// Microsoft Edge WebView2: part of Windows 11, usually but not always on Windows 10.
	Webview2,
	/// Nobody has measured it.
	Unknown,
}

/// A fact that is not a need, as a code the Studio words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum NoteCode {
	/// The setup carries Microsoft's Windows App SDK under its licence terms (D237).
	ShipsWindowsAppSdk,
	/// The runtime may outweigh a small product (`runtime-outweighs-product`).
	RuntimeMayOutweighProduct,
	/// The runtime is the one on the target's own machine in the DOS or Windows 3.1 case, found
	/// by the build and measured then.
	SizeMeasuredAtBuild,
	/// The look needs Windows to have a feature, so older Windows keeps the classic one.
	OlderWindowsKeepsClassic,
}

/// The lowest Windows an option runs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum FloorName {
	Dos,
	Windows31,
	Windows95,
	Windows10,
	Unknown,
}

/// The lowest operating system an option runs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct OsFloor {
	pub name: FloorName,
	/// The Windows build number, such as 17763 for Windows 10 1809.
	pub build: Option<u32>,
	/// Whether 32-bit Windows is left out.
	pub x64_only: bool,
}

impl OsFloor {
	/// Where an option sits among the others, lowest first. `Unknown` has no place.
	pub fn rank(self) -> Option<u8> {
		match self.name {
			FloorName::Dos => Some(0),
			FloorName::Windows31 => Some(1),
			FloorName::Windows95 => Some(2),
			FloorName::Windows10 => Some(3),
			FloorName::Unknown => None,
		}
	}
}

/// What happens on Windows below an option's reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum BelowReach {
	/// There is no lower Windows: the option reaches back as far as the target does.
	NotApplicable,
	/// It runs and keeps the classic look.
	ClassicLook,
	/// It runs the project's fallback target, or says what is needed and stops.
	FallbackOrMessage,
	Unknown,
}

/// What the Studio draws for an option's preview (WP-RTO-4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum PreviewKind {
	DosText,
	Win31,
	Win95,
	Win32Modern,
	NativeFit,
	WinuiApproximate,
	Placeholder,
}

/// The kind of value a setting holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum FieldKind {
	/// One of `choices`.
	Choice,
	/// `true` or `false`.
	Bool,
}

/// One setting an option reads, so an editor can draw and check it without a rule of its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct FieldSpec {
	/// The table and key in `installer.toml`, such as `win32.look` or `window.backdrop`.
	pub key: String,
	pub kind: FieldKind,
	/// The words a `Choice` takes; empty for a `Bool`.
	pub choices: Vec<String>,
	/// The value used when the key is missing.
	pub default: String,
}

/// One runtime option.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct RuntimeOption {
	/// `dos-text`, `win16`, `win32-classic`, `win32-modern`, `web-native`, `winui3` or `lintel`.
	pub id: String,
	/// The renderer a target takes up with it.
	pub renderer: String,
	/// The `[target.win32] look` it writes; none for the other renderers.
	pub look: Option<Look>,
	pub status: OptionStatus,
	/// The `os-arch` ids that may choose it.
	pub target_ids: Vec<String>,
	pub size: Size,
	pub needs: Vec<NeedCode>,
	pub notes: Vec<NoteCode>,
	pub reach: OsFloor,
	pub below_reach: BelowReach,
	pub preview: PreviewKind,
	pub fields: Vec<FieldSpec>,
}

fn strings(items: &[&str]) -> Vec<String> {
	items.iter().map(|s| (*s).to_owned()).collect()
}

fn choice(key: &str, choices: &[&str], default: &str) -> FieldSpec {
	FieldSpec {
		key: key.to_owned(),
		kind: FieldKind::Choice,
		choices: strings(choices),
		default: default.to_owned(),
	}
}

fn flag(key: &str, default: bool) -> FieldSpec {
	FieldSpec {
		key: key.to_owned(),
		kind: FieldKind::Bool,
		choices: Vec::new(),
		default: default.to_string(),
	}
}

const KB: u64 = 1024;
const MB: u64 = 1_000_000;

fn estimate(bytes: u64, files: Option<u32>, compressed: Option<u64>, source: &str) -> Size {
	Size {
		bytes: Some(bytes),
		files,
		compressed_bytes: compressed,
		kind: SizeKind::Estimate,
		source: source.to_owned(),
	}
}

fn unknown(source: &str) -> Size {
	Size {
		bytes: None,
		files: None,
		compressed_bytes: None,
		kind: SizeKind::Unknown,
		source: source.to_owned(),
	}
}

fn window_fields(with_webview2: bool) -> Vec<FieldSpec> {
	let mut fields = vec![
		choice("window.titlebar", &["native", "custom"], "native"),
		choice("window.backdrop", &["mica", "acrylic", "none"], "mica"),
	];
	if with_webview2 {
		fields.push(flag("window.solid_when_unfocused", true));
	}
	fields.push(choice("window.accent", &["system", "theme"], "system"));
	if with_webview2 {
		fields.push(choice(
			"window.webview2",
			&["fallback", "bootstrap", "require"],
			"fallback when a fallback is set, else bootstrap",
		));
	}
	fields
}

fn win32_fields() -> Vec<FieldSpec> {
	vec![
		choice("win32.look", &["auto", "classic", "modern"], "classic"),
		choice("win32.accent", &["system", "theme"], "system"),
	]
}

/// Every runtime option, in the order a person is shown them.
pub fn runtime_options() -> Vec<RuntimeOption> {
	let win95 = OsFloor {
		name: FloorName::Windows95,
		build: None,
		x64_only: false,
	};
	let win10 = OsFloor {
		name: FloorName::Windows10,
		build: Some(17763),
		x64_only: true,
	};
	vec![
		RuntimeOption {
			id: "dos-text".into(),
			renderer: "tui-retro".into(),
			look: None,
			status: OptionStatus::Ready,
			target_ids: strings(&["dos-x86"]),
			size: unknown("the runtime file the build finds"),
			needs: vec![],
			notes: vec![NoteCode::SizeMeasuredAtBuild],
			reach: OsFloor {
				name: FloorName::Dos,
				build: None,
				x64_only: false,
			},
			below_reach: BelowReach::NotApplicable,
			preview: PreviewKind::DosText,
			fields: vec![],
		},
		RuntimeOption {
			id: "win16".into(),
			renderer: "win16".into(),
			look: None,
			status: OptionStatus::Ready,
			target_ids: strings(&["win16-x86"]),
			size: unknown("the runtime file the build finds"),
			needs: vec![],
			notes: vec![NoteCode::SizeMeasuredAtBuild],
			reach: OsFloor {
				name: FloorName::Windows31,
				build: None,
				x64_only: false,
			},
			below_reach: BelowReach::NotApplicable,
			preview: PreviewKind::Win31,
			fields: vec![],
		},
		RuntimeOption {
			id: "win32-classic".into(),
			renderer: "win32-classic".into(),
			look: Some(Look::Classic),
			status: OptionStatus::Ready,
			target_ids: strings(&["windows-x86", "windows-x86_64"]),
			size: estimate(
				218 * KB,
				None,
				Some(82 * KB),
				"the stamped SETUP.EXE of the Win32 runtime, 82 KB deflated, plus SETUP.LPK",
			),
			needs: vec![],
			notes: vec![],
			reach: win95,
			below_reach: BelowReach::NotApplicable,
			preview: PreviewKind::Win95,
			fields: win32_fields(),
		},
		RuntimeOption {
			id: "win32-modern".into(),
			renderer: "win32-classic".into(),
			look: Some(Look::Auto),
			status: OptionStatus::Ready,
			target_ids: strings(&["windows-x86", "windows-x86_64"]),
			size: estimate(
				221 * KB,
				None,
				None,
				"the Win32 look spike: the classic runtime plus 3 KB",
			),
			needs: vec![],
			notes: vec![NoteCode::OlderWindowsKeepsClassic],
			reach: win95,
			below_reach: BelowReach::ClassicLook,
			preview: PreviewKind::Win32Modern,
			fields: win32_fields(),
		},
		RuntimeOption {
			id: "web-native".into(),
			renderer: "web".into(),
			look: None,
			status: OptionStatus::Ready,
			target_ids: strings(&["windows-x86_64"]),
			size: estimate(
				14_100_000,
				Some(1),
				None,
				"the web runner of the native-fit spike; 15.4 MB as one file for Quill",
			),
			needs: vec![NeedCode::Webview2],
			notes: vec![],
			reach: win10,
			below_reach: BelowReach::FallbackOrMessage,
			preview: PreviewKind::NativeFit,
			fields: window_fields(true),
		},
		RuntimeOption {
			id: "winui3".into(),
			renderer: "winui3".into(),
			look: None,
			status: OptionStatus::Experimental,
			target_ids: strings(&["windows-x86_64"]),
			size: estimate(
				68 * MB,
				Some(240),
				Some(26 * MB),
				"the WinUI 3 spike: 68 MB in 240 files, 26 MB zipped",
			),
			needs: vec![],
			notes: vec![
				NoteCode::ShipsWindowsAppSdk,
				NoteCode::RuntimeMayOutweighProduct,
			],
			reach: win10,
			below_reach: BelowReach::FallbackOrMessage,
			preview: PreviewKind::WinuiApproximate,
			fields: window_fields(false),
		},
		RuntimeOption {
			id: "lintel".into(),
			renderer: "canvas".into(),
			look: None,
			status: OptionStatus::Placeholder,
			target_ids: strings(&["windows-x86_64", "linux-x86_64"]),
			size: unknown("the Lintel spike has not reported"),
			needs: vec![NeedCode::Unknown],
			notes: vec![],
			reach: OsFloor {
				name: FloorName::Unknown,
				build: None,
				x64_only: false,
			},
			below_reach: BelowReach::Unknown,
			preview: PreviewKind::Placeholder,
			fields: vec![],
		},
	]
}

/// The options a target id may choose, in display order.
pub fn options_for_target_id(target_id: &str) -> Vec<RuntimeOption> {
	runtime_options()
		.into_iter()
		.filter(|o| o.target_ids.iter().any(|t| t == target_id))
		.collect()
}

/// Renderers that read a theme's renderer-independent look (its stage, layouts, colours and
/// pages) and draw it themselves, so a theme need not list them (D252). The WinUI 3 shell
/// composes the page tree and takes its colours from the theme the way the web renderer does, and
/// draws the controls with WinUI, so a theme written for another window renderer still reads.
const READS_ANY_THEME: &[&str] = &["winui3"];

/// Whether `theme` can be drawn by `renderer`: it lists it, or the renderer reads any theme
/// (D252). The one rule `liminst check` (`renderer-not-supported`), `build` and the Studio's
/// Runtime screen (`theme-cannot-draw`) all ask, so they cannot disagree.
pub fn theme_supports_renderer(theme: &ThemeMeta, renderer: &str) -> bool {
	theme.renderers.iter().any(|r| r == renderer) || READS_ANY_THEME.contains(&renderer)
}

/// The option a target has chosen, from its renderer and its `[target.win32] look`. A renderer
/// with no option (`tui`) has none.
pub fn option_id_for(target: &Target) -> Option<&'static str> {
	Some(match target.renderer.as_str() {
		"tui-retro" => "dos-text",
		"win16" => "win16",
		"win32-classic" => match target.win32.map(|w| w.look).unwrap_or_default() {
			Look::Classic => "win32-classic",
			Look::Auto | Look::Modern => "win32-modern",
		},
		"web" => "web-native",
		"winui3" => "winui3",
		"canvas" => "lintel",
		_ => return None,
	})
}

/// The reach of what a target runs, lowest first, for the operating systems where an order
/// means something: `None` for a family without one or a renderer nobody has measured.
pub fn reach_rank(target: &Target) -> Option<u8> {
	let id = option_id_for(target)?;
	let option = runtime_options().into_iter().find(|o| o.id == id)?;
	if crate::catalogue::family_of(&target.id) == "windows" || matches!(id, "dos-text" | "win16") {
		option.reach.rank()
	} else {
		None
	}
}

/// A kind of Windows a person may run a setup on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum OsRowId {
	/// Windows 95, 98 and Me.
	Windows9x,
	/// Windows NT 4 and 2000.
	Nt4And2000,
	Xp,
	/// Windows Vista to 8.1.
	VistaTo81,
	/// Windows 10 before 1809.
	Windows10Before1809,
	/// Windows 10 1809 and later.
	Windows10From1809,
	Windows11,
	/// 32-bit Windows 10 and 11.
	Windows10And11X86,
	/// ARM64 Windows 11, which runs x64 programs in emulation.
	Windows11Arm64,
}

impl OsRowId {
	pub const ALL: [OsRowId; 9] = [
		OsRowId::Windows9x,
		OsRowId::Nt4And2000,
		OsRowId::Xp,
		OsRowId::VistaTo81,
		OsRowId::Windows10Before1809,
		OsRowId::Windows10From1809,
		OsRowId::Windows11,
		OsRowId::Windows10And11X86,
		OsRowId::Windows11Arm64,
	];
}

/// What a person sees on a kind of Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
	/// The Windows 95 look.
	ClassicLook,
	/// Themed controls with the classic layout and font.
	ThemedControlsClassicLayout,
	/// The modern Win32 look.
	ModernLook,
	/// The web window.
	WebWindow,
	/// The WinUI 3 window.
	WinuiWindow,
	/// The project's fallback target runs instead.
	RunsFallback,
	/// A plain message says what is needed and the setup stops.
	Message,
	/// Nothing: the runtime is not built.
	NotBuilt,
}

/// How sure the project is of an outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum Certainty {
	/// Run on that Windows, or an emulation the project trusts for it.
	Verified,
	/// Worked out from the documentation and the code, not run.
	ByReading,
	NotVerified,
}

/// One row of [`runtime_matrix`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct OsRow {
	pub id: OsRowId,
	pub outcome: Outcome,
	/// The target, as `os-arch:renderer`, that runs on this Windows; none when nothing does.
	pub runs: Option<String>,
	pub certainty: Certainty,
}

/// The fallback of `target`, when it names a target the project declares.
pub fn fallback_of<'a>(project: &'a Project, target: &Target) -> Option<&'a Target> {
	let name = target.fallback.as_deref()?;
	project
		.installer
		.targets
		.iter()
		.find(|t| t.full_id() == name)
}

/// What each kind of Windows shows for `target`, and which target runs it. A DOS, Windows 3.1 or
/// non-Windows target has no rows.
pub fn runtime_matrix(project: &Project, target: &Target) -> Vec<OsRow> {
	use Certainty::{ByReading, NotVerified, Verified};
	use OsRowId::*;
	use Outcome::*;
	if crate::catalogue::family_of(&target.id) != "windows" {
		return Vec::new();
	}
	let own = target.full_id();
	let row = |id, outcome, certainty| OsRow {
		id,
		outcome,
		runs: Some(own.clone()),
		certainty,
	};
	match target.renderer.as_str() {
		"win32-classic" => {
			let look = target.win32.map(|w| w.look).unwrap_or_default();
			OsRowId::ALL
				.into_iter()
				.map(|id| {
					let (outcome, certainty) = match (look, id) {
						(Look::Classic, Windows11) => (ClassicLook, Verified),
						// The Windows 95 to Me row is verified by runs on Windows Me and Windows 95 (OSR2.5, plain and IE4); no 98 image has run it.
						(Look::Classic, Windows9x) => (ClassicLook, Verified),
						(Look::Classic, Nt4And2000) => (ClassicLook, NotVerified),
						(Look::Classic, Windows10And11X86 | Windows11Arm64) => {
							(ClassicLook, NotVerified)
						}
						(Look::Classic, _) => (ClassicLook, ByReading),
						(_, Windows9x) => (ClassicLook, Verified),
						(_, Nt4And2000) => (ClassicLook, NotVerified),
						(Look::Auto, Xp | VistaTo81) => (ThemedControlsClassicLayout, ByReading),
						(_, Windows10And11X86 | Windows11Arm64 | Windows10Before1809) => {
							(ModernLook, NotVerified)
						}
						(_, Windows10From1809) => (ModernLook, NotVerified),
						(_, Windows11) => (ModernLook, ByReading),
						(_, Xp | VistaTo81) => (ModernLook, ByReading),
					};
					row(id, outcome, certainty)
				})
				.collect()
		}
		"web" | "winui3" => {
			let window = if target.renderer == "web" {
				WebWindow
			} else {
				WinuiWindow
			};
			let fallback = fallback_of(project, target).map(Target::full_id);
			OsRowId::ALL
				.into_iter()
				.map(|id| match id {
					Windows10From1809 => row(id, window, NotVerified),
					Windows11 => row(id, window, Verified),
					Windows11Arm64 => row(id, window, NotVerified),
					_ => match &fallback {
						Some(name) => OsRow {
							id,
							outcome: RunsFallback,
							runs: Some(name.clone()),
							// Only the web target's one-file setup ran on Windows Me and 95 (the 95 to Me row).
							certainty: if id == Windows9x && target.renderer == "web" {
								Verified
							} else {
								NotVerified
							},
						},
						None => OsRow {
							id,
							outcome: Message,
							runs: None,
							certainty: NotVerified,
						},
					},
				})
				.collect()
		}
		"canvas" => OsRowId::ALL
			.into_iter()
			.map(|id| OsRow {
				id,
				outcome: NotBuilt,
				runs: None,
				certainty: NotVerified,
			})
			.collect(),
		_ => Vec::new(),
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use li_model::{Accent, Win32Options};

	fn project(targets: Vec<Target>) -> Project {
		let mut installer: li_model::InstallerFile = serde_json::from_str(
			r#"{"product": {"id": "a.b", "name": "Thing", "publisher": "Pub", "version": "1.0"}}"#,
		)
		.unwrap();
		installer.targets = targets;
		Project {
			root: Default::default(),
			dir: Default::default(),
			installer,
			components: Default::default(),
			flows: Default::default(),
			flow_files: Default::default(),
			layouts: Default::default(),
			themes: Default::default(),
			scripts: Default::default(),
			tauri_snapshot: None,
		}
	}

	fn win32(look: Look) -> Target {
		let mut t = Target::new("windows-x86", "win32-classic");
		t.win32 = Some(Win32Options {
			look,
			accent: Accent::System,
		});
		t
	}

	fn outcomes(rows: &[OsRow]) -> Vec<Outcome> {
		rows.iter().map(|r| r.outcome).collect()
	}

	#[test]
	fn every_option_has_a_unique_id_and_known_renderer() {
		let options = runtime_options();
		let mut ids: Vec<&str> = options.iter().map(|o| o.id.as_str()).collect();
		ids.sort_unstable();
		ids.dedup();
		assert_eq!(ids.len(), 7);
		for o in &options {
			assert!(
				crate::catalogue::KNOWN_RENDERERS.contains(&o.renderer.as_str()),
				"{}",
				o.id
			);
		}
	}

	#[test]
	fn every_option_is_offered_only_for_ids_that_list_its_renderer() {
		for option in runtime_options() {
			for id in &option.target_ids {
				let kind = crate::catalogue::target_catalogue()
					.into_iter()
					.find(|k| &k.id == id)
					.unwrap_or_else(|| panic!("{} names {id}", option.id));
				assert!(
					kind.renderers.contains(&option.renderer),
					"{id} does not list {}",
					option.renderer
				);
			}
		}
	}

	#[test]
	fn the_spike_numbers_are_estimates_and_unknowns_say_so() {
		for o in runtime_options() {
			match o.size.kind {
				SizeKind::Unknown => assert!(o.size.bytes.is_none(), "{}", o.id),
				_ => assert!(o.size.bytes.is_some(), "{}", o.id),
			}
			assert_ne!(o.size.kind, SizeKind::Measured, "{}", o.id);
		}
		let by_id = |id: &str| runtime_options().into_iter().find(|o| o.id == id).unwrap();
		assert_eq!(by_id("win32-classic").size.compressed_bytes, Some(82 * KB));
		assert_eq!(by_id("winui3").size.files, Some(240));
		assert_eq!(by_id("winui3").status, OptionStatus::Experimental);
		assert_eq!(by_id("lintel").status, OptionStatus::Placeholder);
	}

	#[test]
	fn a_target_chooses_the_option_its_renderer_and_look_name() {
		assert_eq!(
			option_id_for(&Target::new("windows-x86", "win32-classic")),
			Some("win32-classic")
		);
		assert_eq!(option_id_for(&win32(Look::Classic)), Some("win32-classic"));
		assert_eq!(option_id_for(&win32(Look::Auto)), Some("win32-modern"));
		assert_eq!(option_id_for(&win32(Look::Modern)), Some("win32-modern"));
		assert_eq!(
			option_id_for(&Target::new("windows-x86_64", "web")),
			Some("web-native")
		);
		assert_eq!(
			option_id_for(&Target::new("windows-x86_64", "winui3")),
			Some("winui3")
		);
		assert_eq!(
			option_id_for(&Target::new("windows-x86_64", "canvas")),
			Some("lintel")
		);
		assert_eq!(
			option_id_for(&Target::new("dos-x86", "tui-retro")),
			Some("dos-text")
		);
		assert_eq!(option_id_for(&Target::new("linux-x86_64", "tui")), None);
	}

	#[test]
	fn the_options_for_an_id_follow_the_catalogue() {
		let ids = |id: &str| -> Vec<String> {
			options_for_target_id(id)
				.into_iter()
				.map(|o| o.id)
				.collect()
		};
		assert_eq!(ids("dos-x86"), ["dos-text"]);
		assert_eq!(ids("windows-x86"), ["win32-classic", "win32-modern"]);
		assert_eq!(
			ids("windows-x86_64"),
			[
				"win32-classic",
				"win32-modern",
				"web-native",
				"winui3",
				"lintel"
			]
		);
		assert!(ids("freebsd-x86_64").is_empty());
	}

	#[test]
	fn reach_orders_the_runtimes() {
		let rank = |id: &str, r: &str| reach_rank(&Target::new(id, r));
		assert!(rank("dos-x86", "tui-retro") < rank("win16-x86", "win16"));
		assert!(rank("win16-x86", "win16") < rank("windows-x86", "win32-classic"));
		assert!(rank("windows-x86", "win32-classic") < rank("windows-x86_64", "web"));
		assert_eq!(rank("windows-x86_64", "canvas"), None);
		assert_eq!(rank("linux-x86_64", "web"), None);
	}

	#[test]
	fn the_classic_look_is_classic_everywhere() {
		let t = win32(Look::Classic);
		let rows = runtime_matrix(&project(vec![t.clone()]), &t);
		assert_eq!(rows.len(), OsRowId::ALL.len());
		assert!(outcomes(&rows).iter().all(|o| *o == Outcome::ClassicLook));
		let on_11 = rows.iter().find(|r| r.id == OsRowId::Windows11).unwrap();
		assert_eq!(on_11.certainty, Certainty::Verified);
		let certainty = |id| rows.iter().find(|r| r.id == id).unwrap().certainty;
		assert_eq!(certainty(OsRowId::Windows9x), Certainty::Verified);
		assert_eq!(certainty(OsRowId::Nt4And2000), Certainty::NotVerified);
	}

	#[test]
	fn a_theme_supports_the_renderers_it_lists_and_winui_reads_any() {
		let theme = ThemeMeta {
			id: "t".into(),
			name: "T".into(),
			renderers: vec!["web".into(), "canvas".into()],
			fallback: None,
		};
		assert!(theme_supports_renderer(&theme, "web"));
		assert!(theme_supports_renderer(&theme, "winui3"));
		assert!(!theme_supports_renderer(&theme, "win32-classic"));
		assert!(!theme_supports_renderer(&theme, "tui-retro"));
	}

	#[test]
	fn auto_turns_modern_from_windows_10_and_themes_xp() {
		let t = win32(Look::Auto);
		let rows = runtime_matrix(&project(vec![t.clone()]), &t);
		let of = |id| rows.iter().find(|r| r.id == id).unwrap().outcome;
		assert_eq!(of(OsRowId::Windows9x), Outcome::ClassicLook);
		assert_eq!(of(OsRowId::Nt4And2000), Outcome::ClassicLook);
		assert_eq!(of(OsRowId::Xp), Outcome::ThemedControlsClassicLayout);
		assert_eq!(of(OsRowId::VistaTo81), Outcome::ThemedControlsClassicLayout);
		assert_eq!(of(OsRowId::Windows10Before1809), Outcome::ModernLook);
		assert_eq!(of(OsRowId::Windows11), Outcome::ModernLook);
	}

	#[test]
	fn modern_keeps_classic_only_where_windows_has_no_themes() {
		let t = win32(Look::Modern);
		let rows = runtime_matrix(&project(vec![t.clone()]), &t);
		let of = |id| rows.iter().find(|r| r.id == id).unwrap().outcome;
		assert_eq!(of(OsRowId::Windows9x), Outcome::ClassicLook);
		assert_eq!(of(OsRowId::Xp), Outcome::ModernLook);
	}

	#[test]
	fn a_web_target_runs_its_fallback_below_its_reach() {
		let classic = Target::new("windows-x86", "win32-classic");
		let mut web = Target::new("windows-x86_64", "web");
		web.fallback = Some("windows-x86:win32-classic".into());
		let p = project(vec![classic, web.clone()]);
		let rows = runtime_matrix(&p, &web);
		let xp = rows.iter().find(|r| r.id == OsRowId::Xp).unwrap();
		assert_eq!(xp.outcome, Outcome::RunsFallback);
		assert_eq!(xp.runs.as_deref(), Some("windows-x86:win32-classic"));
		let on_11 = rows.iter().find(|r| r.id == OsRowId::Windows11).unwrap();
		assert_eq!(on_11.outcome, Outcome::WebWindow);
		assert_eq!(on_11.runs.as_deref(), Some("windows-x86_64:web"));
		// Windows 11 and the Windows Me and 95 runs (the 95 to Me row) are verified; the rest nobody has run.
		let not_run = rows
			.iter()
			.filter(|r| r.certainty == Certainty::NotVerified)
			.count();
		assert_eq!(not_run, rows.len() - 2);
		let me = rows.iter().find(|r| r.id == OsRowId::Windows9x).unwrap();
		assert_eq!(me.certainty, Certainty::Verified);
	}

	#[test]
	fn a_web_target_with_no_fallback_says_a_message() {
		let web = Target::new("windows-x86_64", "web");
		let rows = runtime_matrix(&project(vec![web.clone()]), &web);
		let xp = rows.iter().find(|r| r.id == OsRowId::Xp).unwrap();
		assert_eq!((xp.outcome, xp.runs.clone()), (Outcome::Message, None));
	}

	#[test]
	fn a_winui_target_draws_its_own_window_and_a_placeholder_nothing() {
		let winui = Target::new("windows-x86_64", "winui3");
		let rows = runtime_matrix(&project(vec![winui.clone()]), &winui);
		let on_11 = rows.iter().find(|r| r.id == OsRowId::Windows11).unwrap();
		assert_eq!(on_11.outcome, Outcome::WinuiWindow);
		let lintel = Target::new("windows-x86_64", "canvas");
		let rows = runtime_matrix(&project(vec![lintel.clone()]), &lintel);
		assert!(outcomes(&rows).iter().all(|o| *o == Outcome::NotBuilt));
	}

	#[test]
	fn dos_win16_and_other_systems_have_no_rows() {
		for (id, renderer) in [
			("dos-x86", "tui-retro"),
			("win16-x86", "win16"),
			("linux-x86_64", "web"),
		] {
			let t = Target::new(id, renderer);
			assert!(
				runtime_matrix(&project(vec![t.clone()]), &t).is_empty(),
				"{id}"
			);
		}
	}
}
