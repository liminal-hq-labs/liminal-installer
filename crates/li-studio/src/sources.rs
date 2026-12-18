// What a file rule matches and where each file lands, over the engine's own expansion.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! One expansion of sources (D163). A rule's `from` is expanded by the engine's
//! `expand_sources` over the files under `installer/`, the same call the plan, the pack, the
//! build and the checks make, so the editor, `check` and a build agree on what a rule matches.
//! [`match_sources`] answers for one rule and one target, [`expand_component`] for a component and
//! [`expand_target`] for a target, with the destination of each file as the plan writes it. The
//! catalogues of what a destination and a shortcut may name ([`list_dest_placeholders`],
//! [`list_shortcut_places`]) live here too, because they read the same tables `check` does.

use std::path::{Path, PathBuf};

use li_engine::check::SYSTEM_FOLDER_RENDERERS;
use li_engine::{DirPayload, Payload, expand_sources};
use li_model::project::FileRule;
use li_model::{Component, Target};
use serde::Serialize;

use crate::error::StudioError;
use crate::project::Project;
use crate::studio::Studio;

/// How a rule's `from` is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
#[serde(rename_all = "lowercase")]
pub enum SourceKind {
	/// One named file.
	File,
	/// A `*` or `?` in the last segment.
	Pattern,
	/// A trailing `/`: a whole folder.
	Tree,
}

impl SourceKind {
	pub fn of(from: &str) -> SourceKind {
		if from.ends_with('/') {
			SourceKind::Tree
		} else if from.contains(['*', '?']) {
			SourceKind::Pattern
		} else {
			SourceKind::File
		}
	}
}

/// One file a rule matches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct SourceMatch {
	/// The file's path below `installer/`, with `/` separators.
	pub path: String,
	/// What is appended to a folder destination.
	pub relative: String,
	#[ts(type = "number")]
	pub bytes: u64,
}

/// What a rule matches for one target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct SourceMatches {
	/// The rule's `from` as written.
	pub from: String,
	/// `from` with `{target}` replaced.
	pub pattern: String,
	pub target: String,
	pub kind: SourceKind,
	pub matches: Vec<SourceMatch>,
	#[ts(type = "number")]
	pub bytes: u64,
	/// Why the pattern cannot be used, such as a path that leaves `installer/`.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub problem: Option<String>,
}

/// One file a component installs, or one rule that matches nothing yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct LandingRow {
	pub component: String,
	/// The rule's `from` as written.
	pub rule: String,
	pub target: String,
	/// The file's path below `installer/`; for a rule that matches nothing, the pattern.
	pub source: String,
	/// True when the file is in the project.
	pub staged: bool,
	/// Where it lands, as written in the plan: `{install}/APP.EXE`.
	pub destination: String,
	/// The destination with the target's sample folders put in.
	pub sample: String,
	#[ts(type = "number")]
	pub bytes: u64,
}

/// What a target installs: its rows and the totals.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct TargetLanding {
	pub target: String,
	pub rows: Vec<LandingRow>,
	/// Bytes per placeholder root, such as `{install}`, in the order first met.
	pub roots: Vec<RootTotal>,
	#[ts(type = "number")]
	pub bytes: u64,
	pub staged: usize,
	pub missing: usize,
	/// Media of the project that carry this target.
	pub media: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct RootTotal {
	pub root: String,
	pub files: usize,
	#[ts(type = "number")]
	pub bytes: u64,
}

/// A component's landing for one target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ComponentLanding {
	pub component: String,
	pub target: String,
	pub rows: Vec<LandingRow>,
	#[ts(type = "number")]
	pub bytes: u64,
	pub missing: usize,
}

/// A `{placeholder}` a destination may start with, for one target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct Placeholder {
	/// With the braces: `{install}`.
	pub name: String,
	pub description: String,
	/// What it is on that target, as a person would see it.
	pub sample: String,
	pub allowed: bool,
	/// The `check` code that refuses it, when it is not allowed.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub code: Option<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub reason: Option<String>,
	/// True when a file may go directly in it only, never in a folder below it.
	pub flat: bool,
}

/// A place a shortcut may go, for one target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct ShortcutPlace {
	/// The name as `in = "..."` writes it.
	pub name: String,
	pub description: String,
	pub allowed: bool,
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub code: Option<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub reason: Option<String>,
	/// Whether the target's launcher takes a fixed command line (`args`).
	pub args_allowed: bool,
}

/// Renderers whose runtimes make no Startup shortcut and take no fixed command line, as the
/// engine's `check` reports with `startup-unsupported` and `shortcut-args-unsupported`.
const NO_SHELL_EXTRAS: &[&str] = &["tui-retro", "win16"];

/// Whether a `from` is a path the payload can hold: relative, under `installer/`, no `..`.
pub fn check_from(from: &str) -> Result<(), String> {
	if from.trim().is_empty() {
		return Err("the source is empty".to_owned());
	}
	if from.starts_with('/') || from.contains('\\') || from.contains(':') {
		return Err(format!(
			"`{from}` is not a path below `installer/`: write it with `/` and no drive or leading `/`"
		));
	}
	if from.split('/').any(|part| part == "..") {
		return Err(format!(
			"`{from}` leaves `installer/`; a source has to be a file below it, so stage the file into `dist/`"
		));
	}
	Ok(())
}

/// The files below `installer/`, read once for as many expansions as are wanted.
pub struct Sources {
	payload: DirPayload,
}

impl Sources {
	pub fn open(root: &Path) -> Result<Sources, StudioError> {
		DirPayload::new(root)
			.map(|payload| Sources { payload })
			.map_err(|e| StudioError::io(root, e))
	}

	/// What `from` matches for `target_id`.
	pub fn matches(&self, from: &str, target_id: &str) -> SourceMatches {
		let pattern = from.replace("{target}", target_id);
		let kind = SourceKind::of(from);
		let problem = check_from(&pattern).err();
		let matches: Vec<SourceMatch> = if problem.is_some() {
			Vec::new()
		} else {
			expand_sources(&self.payload, &pattern)
				.into_iter()
				.map(|(path, relative)| SourceMatch {
					bytes: self.payload.size(&path).unwrap_or(0),
					path,
					relative,
				})
				.collect()
		};
		SourceMatches {
			from: from.to_owned(),
			pattern,
			target: target_id.to_owned(),
			kind,
			bytes: matches.iter().map(|m| m.bytes).sum(),
			matches,
			problem,
		}
	}

	/// The absolute paths `from` matches, for callers that read the files.
	pub fn paths(&self, root: &Path, from: &str, target_id: &str) -> Vec<PathBuf> {
		self.matches(from, target_id)
			.matches
			.into_iter()
			.map(|m| root.join(m.path))
			.collect()
	}

	/// The rows one rule of a component installs on `target`.
	pub fn rule_rows(
		&self,
		component: &str,
		rule: &FileRule,
		target: &Target,
		sample: &Sample,
	) -> Vec<LandingRow> {
		let found = self.matches(&rule.from, &target.id);
		let row = |source: &str, staged: bool, destination: String, bytes: u64| LandingRow {
			component: component.to_owned(),
			rule: rule.from.clone(),
			target: target.id.clone(),
			source: source.to_owned(),
			staged,
			sample: sample.resolve(&destination),
			destination,
			bytes,
		};
		if found.matches.is_empty() {
			let to = match found.kind {
				SourceKind::File => destination_of(&rule.to, &found, &base_name(&found.pattern)),
				_ => rule.to.trim_end_matches('/').to_owned() + "/",
			};
			return vec![row(&found.pattern, false, to, 0)];
		}
		found
			.matches
			.iter()
			.map(|m| {
				row(
					&m.path,
					true,
					destination_of(&rule.to, &found, &m.relative),
					m.bytes,
				)
			})
			.collect()
	}

	/// Every row of a component on `target`.
	pub fn component_rows(
		&self,
		component: &Component,
		target: &Target,
		sample: &Sample,
	) -> Vec<LandingRow> {
		component
			.files
			.iter()
			.flat_map(|rule| self.rule_rows(&component.id, rule, target, sample))
			.collect()
	}
}

fn base_name(path: &str) -> String {
	path.rsplit('/').next().unwrap_or(path).to_owned()
}

/// A rule's destination for one matched file, as the engine's plan writes it.
fn destination_of(to: &str, found: &SourceMatches, relative: &str) -> String {
	if to.ends_with('/') {
		format!("{to}{relative}")
	} else if found.kind != SourceKind::File {
		format!("{to}/{relative}")
	} else {
		to.to_owned()
	}
}

/// The sample folders of a target, so a destination reads as a person would see it.
pub struct Sample {
	pub dirs: Vec<(String, String)>,
	separator: char,
}

impl Sample {
	/// The sample for `target` of `project`.
	pub fn of(project: &Project, target: &Target) -> Sample {
		let name = project.installer.product.name.clone();
		let slug = project
			.installer
			.product
			.id
			.rsplit('.')
			.next()
			.unwrap_or("app")
			.to_owned();
		let short: String = slug
			.chars()
			.filter(char::is_ascii_alphanumeric)
			.take(8)
			.collect::<String>()
			.to_uppercase();
		let family = li_build::catalogue::family_of(&target.id);
		let owned = |pairs: &[(&str, &str)]| -> Vec<(String, String)> {
			pairs
				.iter()
				.map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
				.collect()
		};
		let (dirs, separator) = match family {
			"dos" => (vec![("{install}".to_owned(), format!("C:\\{short}"))], '\\'),
			"win16" => {
				let mut v = vec![("{install}".to_owned(), format!("C:\\{short}"))];
				v.extend(owned(&[
					("{windows}", "C:\\WINDOWS"),
					("{system}", "C:\\WINDOWS\\SYSTEM"),
					("{start_menu}", "Program Manager"),
				]));
				(v, '\\')
			}
			"windows" => {
				let mut v = vec![("{install}".to_owned(), format!("C:\\Program Files\\{name}"))];
				v.extend(owned(&[
					("{windows}", "C:\\Windows"),
					("{system}", "C:\\Windows\\System32"),
					("{user_data}", "C:\\Users\\You\\AppData\\Local"),
					("{system_data}", "C:\\ProgramData"),
					(
						"{start_menu}",
						"C:\\ProgramData\\Microsoft\\Windows\\Start Menu\\Programs",
					),
					("{desktop}", "C:\\Users\\You\\Desktop"),
					(
						"{startup}",
						"C:\\ProgramData\\Microsoft\\Windows\\Start Menu\\Programs\\Startup",
					),
					("{temp}", "C:\\Users\\You\\AppData\\Local\\Temp"),
				]));
				(v, '\\')
			}
			"macos" => {
				let mut v = vec![("{install}".to_owned(), format!("/Applications/{name}.app"))];
				v.extend(owned(&[
					("{user_data}", "~/Library/Application Support"),
					("{system_data}", "/Library/Application Support"),
					("{start_menu}", "/Applications"),
					("{desktop}", "~/Desktop"),
					("{startup}", "~/Library/LaunchAgents"),
					("{temp}", "/tmp"),
				]));
				(v, '/')
			}
			_ => {
				let mut v = vec![("{install}".to_owned(), format!("/opt/{slug}"))];
				v.extend(owned(&[
					("{user_data}", "~/.local/share"),
					("{system_data}", "/var/lib"),
					("{start_menu}", "~/.local/share/applications"),
					("{desktop}", "~/Desktop"),
					("{startup}", "~/.config/autostart"),
					("{temp}", "/tmp"),
				]));
				(v, '/')
			}
		};
		Sample { dirs, separator }
	}

	/// `text` with its leading placeholder put in, and `/` as the target writes it.
	pub fn resolve(&self, text: &str) -> String {
		let Some(end) = text.find('}').filter(|_| text.starts_with('{')) else {
			return text.to_owned();
		};
		let (name, rest) = text.split_at(end + 1);
		match self.dirs.iter().find(|(k, _)| k == name) {
			Some((_, dir)) => {
				let rest = rest.replace('/', &self.separator.to_string());
				format!("{dir}{rest}")
			}
			None => text.to_owned(),
		}
	}

	pub fn get(&self, name: &str) -> Option<&str> {
		self.dirs
			.iter()
			.find(|(k, _)| k == name)
			.map(|(_, v)| v.as_str())
	}
}

fn find_target<'a>(project: &'a Project, target: &str) -> Result<&'a Target, StudioError> {
	project
		.installer
		.targets
		.iter()
		.find(|t| t.full_id() == target)
		.or_else(|| project.installer.targets.iter().find(|t| t.id == target))
		.ok_or_else(|| StudioError::NotFound(format!("target `{target}`")))
}

/// What a destination may start with, for `target`: every placeholder the engine knows, with what it
/// is on that target and the `check` code that refuses it where it is not available.
pub fn placeholders_for(project: &Project, target: &Target) -> Vec<Placeholder> {
	let sample = Sample::of(project, target);
	let has_system = SYSTEM_FOLDER_RENDERERS.contains(&target.renderer.as_str());
	const ALL: &[(&str, &str)] = &[
		("{install}", "The product's own folder"),
		("{windows}", "The Windows folder"),
		("{system}", "The Windows system folder"),
		("{user_data}", "The person's application data"),
		("{system_data}", "Application data shared by every person"),
		(
			"{start_menu}",
			"The Start menu, or the Program Manager group",
		),
		("{desktop}", "The desktop"),
		("{startup}", "The Startup folder"),
		("{temp}", "A folder for temporary files"),
	];
	ALL.iter()
		.map(|(name, description)| {
			let system = matches!(*name, "{windows}" | "{system}");
			let (allowed, code, reason) = if system && !has_system {
				(
					false,
					Some("system-folder-unsupported".to_owned()),
					Some(format!(
						"target `{}` (`{}`) has no Windows folder; only Windows 3.x and Windows 95 and later do",
						target.id, target.renderer
					)),
				)
			} else if !system && sample.get(name).is_none() && *name != "{install}" {
				(
					false,
					None,
					Some(format!("target `{}` has no such folder", target.id)),
				)
			} else {
				(true, None, None)
			};
			Placeholder {
				name: (*name).to_owned(),
				description: (*description).to_owned(),
				sample: sample.get(name).unwrap_or_default().to_owned(),
				allowed,
				code,
				reason,
				flat: system,
			}
		})
		.collect()
}

/// The places a shortcut may go on `target`, from the engine's list and its per-target codes.
pub fn shortcut_places_for(target: &Target) -> Vec<ShortcutPlace> {
	let retro = NO_SHELL_EXTRAS.contains(&target.renderer.as_str());
	li_engine::check::SHORTCUT_PLACES
		.iter()
		.map(|name| {
			let description = match *name {
				"start_menu" => "The Start menu (the Program Manager group on Windows 3.x)",
				"desktop" => "The desktop",
				_ => "The Startup folder, so the program starts when the person logs in",
			};
			let blocked = retro && *name == "startup";
			ShortcutPlace {
				name: (*name).to_owned(),
				description: description.to_owned(),
				allowed: !blocked,
				code: blocked.then(|| "startup-unsupported".to_owned()),
				reason: blocked.then(|| {
					format!(
						"target `{}` (`{}`) has no place for it; the shortcut is left out of that build",
						target.id, target.renderer
					)
				}),
				args_allowed: !retro,
			}
		})
		.collect()
}

impl Studio {
	/// What `from` matches for `target` (an `os-arch` id or `os-arch:renderer`), with sizes.
	pub fn match_sources(&self, from: &str, target: &str) -> Result<SourceMatches, StudioError> {
		self.with_project(|p| {
			let t = find_target(p, target)?;
			Ok(Sources::open(&p.root)?.matches(from, &t.id))
		})
	}

	/// Where each file of `component` lands on `target`.
	pub fn expand_component(
		&self,
		component: &str,
		target: &str,
	) -> Result<ComponentLanding, StudioError> {
		self.with_project(|p| {
			let t = find_target(p, target)?;
			let c = p
				.components
				.components
				.iter()
				.find(|c| c.id == component)
				.ok_or_else(|| StudioError::NotFound(format!("component `{component}`")))?;
			let sample = Sample::of(p, t);
			let rows = Sources::open(&p.root)?.component_rows(c, t, &sample);
			Ok(ComponentLanding {
				component: c.id.clone(),
				target: t.id.clone(),
				bytes: rows.iter().map(|r| r.bytes).sum(),
				missing: rows.iter().filter(|r| !r.staged).count(),
				rows,
			})
		})
	}

	/// Where each file every applicable component installs on `target` lands, with totals per root.
	pub fn expand_target(&self, target: &str) -> Result<TargetLanding, StudioError> {
		self.with_project(|p| {
			let t = find_target(p, target)?;
			let sample = Sample::of(p, t);
			let sources = Sources::open(&p.root)?;
			let mut rows = Vec::new();
			for c in p
				.components
				.components
				.iter()
				.filter(|c| c.applies_to(&t.id))
			{
				rows.extend(sources.component_rows(c, t, &sample));
			}
			let mut roots: Vec<RootTotal> = Vec::new();
			for r in rows.iter().filter(|r| r.staged) {
				let root = r
					.destination
					.split_once('/')
					.map_or(r.destination.as_str(), |(a, _)| a)
					.to_owned();
				match roots.iter_mut().find(|t| t.root == root) {
					Some(total) => {
						total.files += 1;
						total.bytes += r.bytes;
					}
					None => roots.push(RootTotal {
						root,
						files: 1,
						bytes: r.bytes,
					}),
				}
			}
			let media = li_media::read_media(
				&std::fs::read_to_string(p.root.join("installer.toml")).unwrap_or_default(),
			)
			.unwrap_or_default()
			.into_iter()
			.filter(|m| m.targets.iter().any(|mt| mt.target == t.id))
			.map(|m| m.id)
			.collect();
			Ok(TargetLanding {
				target: t.id.clone(),
				bytes: rows.iter().map(|r| r.bytes).sum(),
				staged: rows.iter().filter(|r| r.staged).count(),
				missing: rows.iter().filter(|r| !r.staged).count(),
				roots,
				rows,
				media,
			})
		})
	}

	/// The placeholders a destination may start with on `target`.
	pub fn list_dest_placeholders(&self, target: &str) -> Result<Vec<Placeholder>, StudioError> {
		self.with_project(|p| Ok(placeholders_for(p, find_target(p, target)?)))
	}

	/// The places a shortcut may go on `target`.
	pub fn list_shortcut_places(&self, target: &str) -> Result<Vec<ShortcutPlace>, StudioError> {
		self.with_project(|p| Ok(shortcut_places_for(find_target(p, target)?)))
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::studio::testutil::open_example;

	#[test]
	fn a_source_that_leaves_the_project_is_refused() {
		assert!(check_from("dist/a.exe").is_ok());
		assert!(check_from("../target/a.exe").is_err());
		assert!(check_from("/usr/bin/a").is_err());
		assert!(check_from("C:/a.exe").is_err());
		assert!(check_from("dist\\a.exe").is_err());
		assert!(check_from("  ").is_err());
	}

	#[test]
	fn kinds_follow_the_engine() {
		assert_eq!(SourceKind::of("dist/a/APP.EXE"), SourceKind::File);
		assert_eq!(SourceKind::of("dist/a/*.DRV"), SourceKind::Pattern);
		assert_eq!(SourceKind::of("dist/help/"), SourceKind::Tree);
	}

	#[test]
	fn the_engine_and_the_studio_agree_on_the_placeholders() {
		let (_d, s, _root) = open_example("lt-fizz");
		for t in s.list_targets().unwrap() {
			let list = s.list_dest_placeholders(&t.full_id).unwrap();
			let system = list.iter().find(|p| p.name == "{windows}").unwrap();
			assert_eq!(
				system.allowed,
				SYSTEM_FOLDER_RENDERERS.contains(&t.renderer.as_str()),
				"{}",
				t.id
			);
			assert!(list.iter().any(|p| p.name == "{install}" && p.allowed));
		}
	}

	#[test]
	fn the_rows_equal_the_engines_plan_for_every_example_target() {
		use li_model::Operation;
		for name in ["lt-fizz", "planboard", "neutral", "startup-helper"] {
			let (_d, s, root) = open_example(name);
			let eng = li_engine::Project::load_installer_dir(&root).unwrap();
			let payload = DirPayload::new(&root).unwrap();
			for t in &eng.installer.targets {
				// Every component that applies, the optional ones too, as the editor lists them.
				let ids: Vec<String> = eng
					.components
					.components
					.iter()
					.filter(|c| c.applies_to(&t.id))
					.map(|c| c.id.clone())
					.collect();
				let plan = li_engine::build_plan(&eng, &payload, &t.id, &ids, None).unwrap();
				let mut expected: Vec<(String, String)> = plan
					.ops
					.iter()
					.filter_map(|op| match op {
						Operation::Copy { from, to, .. } => Some((from.clone(), to.clone())),
						_ => None,
					})
					.collect();
				expected.sort();
				let landing = s.expand_target(&t.full_id()).unwrap();
				let mut got: Vec<(String, String)> = landing
					.rows
					.iter()
					.map(|r| (r.source.clone(), r.destination.clone()))
					.collect();
				got.sort();
				assert_eq!(got, expected, "{name} {}", t.full_id());
				assert_eq!(landing.missing, 0, "{name} {}", t.full_id());
				assert_eq!(
					landing.bytes,
					landing.rows.iter().map(|r| r.bytes).sum::<u64>()
				);
			}
		}
	}

	#[test]
	fn a_rule_that_matches_nothing_is_one_row_that_is_not_staged() {
		let (_d, s, root) = open_example("lt-fizz");
		std::fs::remove_dir_all(root.join("dist/dos-x86")).unwrap();
		let landing = s.expand_component("game", "dos-x86").unwrap();
		assert_eq!(landing.missing, 1);
		let row = &landing.rows[0];
		assert!(!row.staged);
		assert_eq!(row.source, "dist/dos-x86/FIZZ*");
		assert_eq!(row.destination, "{install}/");
		assert_eq!(row.sample, "C:\\LTFIZZ\\");
		let m = s.match_sources("dist/{target}/FIZZ*", "dos-x86").unwrap();
		assert!(m.matches.is_empty());
		assert_eq!(m.pattern, "dist/dos-x86/FIZZ*");
		assert_eq!(m.kind, SourceKind::Pattern);
		let m = s.match_sources("../outside", "dos-x86").unwrap();
		assert!(m.problem.is_some());
	}

	#[test]
	fn the_sample_folders_follow_the_target() {
		let (_d, s, _root) = open_example("lt-fizz");
		let win = s.expand_component("screensaver", "win16-x86").unwrap();
		assert_eq!(win.rows[0].destination, "{windows}/FIZZ.SCR");
		assert_eq!(win.rows[0].sample, "C:\\WINDOWS\\FIZZ.SCR");
		let game = s.expand_component("game", "windows-x86_64:web").unwrap();
		assert!(
			game.rows[0]
				.sample
				.starts_with("C:\\Program Files\\Lieutenant Fizz"),
			"{:?}",
			game.rows[0]
		);
		let linux = s.expand_component("game", "linux-x86_64").unwrap();
		assert!(
			linux.rows[0].sample.starts_with("/opt/lt-fizz/"),
			"{:?}",
			linux.rows[0]
		);
		let places = s.list_shortcut_places("dos-x86").unwrap();
		let startup = places.iter().find(|p| p.name == "startup").unwrap();
		assert!(!startup.allowed);
		assert_eq!(startup.code.as_deref(), Some("startup-unsupported"));
		assert!(!startup.args_allowed);
		assert!(
			s.list_shortcut_places("linux-x86_64")
				.unwrap()
				.iter()
				.all(|p| p.allowed)
		);
		let system = s.list_dest_placeholders("dos-x86").unwrap();
		let windows = system.iter().find(|p| p.name == "{windows}").unwrap();
		assert_eq!(windows.code.as_deref(), Some("system-folder-unsupported"));
	}

	#[test]
	fn the_shortcut_table_agrees_with_the_engines_check() {
		let (_d, s, root) = open_example("lt-fizz");
		// A startup shortcut with arguments on every target, then ask the engine what it reports.
		let path = root.join("components.toml");
		let mut text = std::fs::read_to_string(&path).unwrap();
		text.push_str("\n[[component]]\nid = \"helper\"\nname = \"Helper\"\nshortcut = [{ name = \"H\", target = \"{install}/H.EXE\", in = \"startup\", args = \"/x\" }]\n");
		std::fs::write(&path, text).unwrap();
		s.open(&root).unwrap();
		let eng = li_engine::Project::load_installer_dir(&root).unwrap();
		let found = li_engine::check(&eng);
		for t in s.list_targets().unwrap() {
			let place = s
				.list_shortcut_places(&t.full_id)
				.unwrap()
				.into_iter()
				.find(|p| p.name == "startup")
				.unwrap();
			let engine_says_no = found.iter().any(|d| {
				d.code == "startup-unsupported"
					&& d.message
						.contains(&format!("target `{}` (`{}`)", t.id, t.renderer))
			});
			assert_eq!(!place.allowed, engine_says_no, "{}", t.full_id);
			let args_no = found.iter().any(|d| {
				d.code == "shortcut-args-unsupported"
					&& d.message
						.contains(&format!("target `{}` (`{}`)", t.id, t.renderer))
			});
			let args_allowed = s.list_shortcut_places(&t.full_id).unwrap()[0].args_allowed;
			assert_eq!(!args_allowed, args_no, "{}", t.full_id);
		}
	}
}
