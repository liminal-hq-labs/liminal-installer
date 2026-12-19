// The Studio's media: the project's `[[media]]` entries, read and changed in `installer.toml`, and the plan of each.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! One state for the Media screen and the MCP tools. A medium is a `[[media]]` entry of
//! `installer.toml` (`SPEC.md` section 13). Adding, changing and removing one writes that file
//! through `li-media`'s format-keeping edit and is one undoable change ([`DocKey::Media`]).
//!
//! A plan is made from the project's real files. [`gather`] compiles each retro target with
//! `li-retro-build` (so the compiled project, `SETUP.PRJ`, and every file's bytes are the ones a
//! build would pack), measures each distinct file's chunks with `li-lpk`'s packer at the windows
//! the targets use (4 KiB for Windows 3.x, 32 KiB for the rest), looks for each target's
//! `SETUP.EXE`, and hands all of it to `li_media::plan`, which does the arithmetic. Nothing is
//! built or written. What cannot be known is not invented: a missing `SETUP.EXE` is counted at a
//! budget and a target whose files are not staged adds nothing, and the plan says both.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};

use li_lpk::writer::{FileSpec, Options, pack};
use li_lpk::{FOOTER_LEN, HEADER_LEN, crc32, entry_len};
use li_media::{
	Content, EditError, ExtraFile, MediaSeverity, MediaTarget, PlanComponent, PlanFile, PlanInput,
	PlanTarget, SetupExe, validate,
};
pub use li_media::{MediaEdit, MediaInfo, MediaKind, MediaPlan};
use li_model::project::VersionSource;
use li_retro::pack::Pack;
use li_retro_build::Flavour;

use crate::build_jobs::{BuildRuntimes, runtime_hints};
use crate::error::{ErrorKind, StudioError};
use crate::history::Source;
use crate::project::{Doc, DocKey};
use crate::realrender::Runtime;
use crate::studio::Studio;

/// What a `SETUP.EXE` is counted at when none is found, in bytes. They are the sizes of the
/// runtimes at the last builds the release plan measured (`docs/plans/release-media-plan.md`,
/// section 3), rounded; the plan says so whenever one is used.
pub const DOS_BUDGET: u64 = 165_000;
pub const WIN16_BUDGET: u64 = 206_179;
pub const WIN32_BUDGET: u64 = 140_000;

fn edit_err(e: EditError, what: &str) -> StudioError {
	match e {
		EditError::NotFound(id) => StudioError::NotFound(format!("{what} `{id}`")),
		other => StudioError::invalid("installer.toml", other),
	}
}

fn engine_err(e: li_engine::EngineError) -> StudioError {
	StudioError::new(ErrorKind::InvalidInput, e)
}

fn read_installer(root: &Path) -> Result<String, StudioError> {
	let path = root.join("installer.toml");
	fs::read_to_string(&path).map_err(|e| StudioError::io(&path, e))
}

/// The retro runtime a target's renderer names.
fn flavour_of(renderer: &str) -> Option<Flavour> {
	[Flavour::Dos, Flavour::Win16, Flavour::Win32]
		.into_iter()
		.find(|f| f.renderer() == renderer)
}

fn budget(flavour: Flavour) -> u64 {
	match flavour {
		Flavour::Dos => DOS_BUDGET,
		Flavour::Win16 => WIN16_BUDGET,
		Flavour::Win32 => WIN32_BUDGET,
	}
}

/// Where a medium's folder for a runtime is by default: DOS at the root, Windows 3.x in `WIN31`
/// and Windows 95 and later in `WIN95`.
fn default_dir(flavour: Flavour) -> &'static str {
	match flavour {
		Flavour::Dos => "",
		Flavour::Win16 => "WIN31",
		Flavour::Win32 => "WIN95",
	}
}

/// Looks for a runtime's `SETUP.EXE` without building anything: the path saved in Preferences,
/// the environment variable the CLI reads, then the folders a checkout builds it in. The hints
/// are the ones a build and the real render use (`runtime_hints`).
fn find_runtime(root: &Path, runtimes: &BuildRuntimes, flavour: Flavour) -> Option<PathBuf> {
	let hints = runtime_hints(Runtime::of(flavour).kind(), runtimes, root);
	li_build::runtimes::find(flavour.into(), &hints)
		.ok()
		.map(|found| found.path)
}

/// The product's version: a literal, or the latest git tag when it comes from one.
fn product_version(root: &Path, eng: &li_engine::Project) -> Option<String> {
	match &eng.installer.product.version {
		VersionSource::Literal(v) => Some(v.clone()),
		VersionSource::From { from } if from == "git-tag" => {
			let out = Command::new("git")
				.args(["describe", "--tags", "--abbrev=0"])
				.current_dir(root)
				.output()
				.ok()?;
			out.status.success().then(|| {
				String::from_utf8_lossy(&out.stdout)
					.trim()
					.trim_start_matches('v')
					.to_owned()
			})
		}
		VersionSource::From { .. } => None,
	}
}

/// The bytes of each chunk of `data` as the packer stores it at `chunk_log2`, headers included.
fn chunk_sizes(data: &[u8], chunk_log2: u8) -> Vec<u32> {
	if data.is_empty() {
		return Vec::new();
	}
	let opts = Options {
		chunk_log2,
		set_id: Some(0),
		..Options::default()
	};
	let Ok(packed) = pack(&[FileSpec::new("X", data.to_vec())], &opts) else {
		return Vec::new();
	};
	let volume = &packed.volumes[0];
	let end = volume.len() - FOOTER_LEN;
	let mut at = HEADER_LEN + entry_len(1, 0);
	let mut out = Vec::new();
	while at + 12 <= end {
		let stored = usize::from(u16::from_le_bytes([volume[at + 4], volume[at + 5]]));
		out.push(12 + stored as u32);
		at += 12 + stored;
	}
	out
}

/// What identifies a file's bytes: its length, its CRC-32 and a second 64-bit hash, so that two
/// different files are never taken for one.
type ContentKey = (usize, u32, u64);

fn content_key(data: &[u8]) -> ContentKey {
	let mut hash = 0xcbf2_9ce4_8422_2325u64;
	for &b in data {
		hash = (hash ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
	}
	(data.len(), crc32(data), hash)
}

/// Chunk sizes already measured, so a toggle or an edit does not compress a file again.
type ChunkCache = Mutex<HashMap<(ContentKey, u8), Vec<u32>>>;

fn chunk_cache() -> &'static ChunkCache {
	static CACHE: OnceLock<ChunkCache> = OnceLock::new();
	CACHE.get_or_init(Mutex::default)
}

fn cached_chunks(key: ContentKey, data: &[u8], log2: u8) -> Vec<u32> {
	if let Some(hit) = chunk_cache().lock().expect("chunk cache").get(&(key, log2)) {
		return hit.clone();
	}
	let sizes = chunk_sizes(data, log2);
	chunk_cache()
		.lock()
		.expect("chunk cache")
		.insert((key, log2), sizes.clone());
	sizes
}

/// Distinct files, each measured at the windows that use it.
#[derive(Default)]
struct Interner {
	index: HashMap<ContentKey, usize>,
	contents: Vec<Content>,
}

impl Interner {
	/// The index of `data`'s content, measured at each of `windows`.
	fn add(&mut self, data: &[u8], windows: &[u8]) -> usize {
		let key = content_key(data);
		let at = *self.index.entry(key).or_insert_with(|| {
			self.contents.push(Content {
				raw: data.len() as u64,
				chunks: BTreeMap::new(),
			});
			self.contents.len() - 1
		});
		let content = &mut self.contents[at];
		for &log2 in windows {
			content
				.chunks
				.entry(log2)
				.or_insert_with(|| cached_chunks(key, data, log2));
		}
		at
	}
}

fn project_path(root: &Path, name: &str) -> PathBuf {
	let p = Path::new(name);
	if p.is_absolute() {
		p.to_path_buf()
	} else {
		root.join(p)
	}
}

fn file_name_of(source: &str) -> String {
	Path::new(source)
		.file_name()
		.map(|n| n.to_string_lossy().to_uppercase())
		.unwrap_or_else(|| source.to_uppercase())
}

/// Everything `li_media::plan` needs for `info`, read from the project in `root`.
pub fn gather(
	root: &Path,
	runtimes: &BuildRuntimes,
	info: MediaInfo,
) -> Result<PlanInput, StudioError> {
	let eng = li_engine::Project::load_installer_dir(root).map_err(engine_err)?;
	let version = product_version(root, &eng);
	let compile_version = version.clone().unwrap_or_else(|| "0.0.0".to_owned());
	let mut interner = Interner::default();
	let mut targets: Vec<PlanTarget> = Vec::new();
	// A shared file is packed at the smallest window of the targets that read it, so a project
	// with both kinds of retro target has every file measured at both windows.
	let mut windows: Vec<u8> = eng
		.installer
		.targets
		.iter()
		.filter_map(|t| flavour_of(&t.renderer))
		.map(Flavour::chunk_log2)
		.collect();
	windows.sort_unstable();
	windows.dedup();
	for t in &eng.installer.targets {
		let Some(flavour) = flavour_of(&t.renderer) else {
			continue;
		};
		if targets.iter().any(|p| p.target == t.id) {
			continue;
		}
		let log2 = flavour.chunk_log2();
		let setup = match find_runtime(root, runtimes, flavour) {
			Some(path) => match fs::metadata(&path) {
				Ok(m) => SetupExe::Found {
					bytes: m.len(),
					path: path.display().to_string(),
				},
				Err(_) => SetupExe::Budget(budget(flavour)),
			},
			None => SetupExe::Budget(budget(flavour)),
		};
		let applying: Vec<&li_model::Component> = eng
			.components
			.components
			.iter()
			.filter(|c| c.applies_to(&t.id))
			.collect();
		let compiled = li_retro_build::compile_for(&eng, &t.id, &compile_version, flavour);
		let (project, files, problem) = match compiled {
			Ok(c) => {
				let prj = c
					.project
					.encode()
					.map_err(|e| StudioError::new(ErrorKind::Backend, e))?;
				let project = interner.add(&prj, &windows);
				let files = c
					.project
					.files
					.iter()
					.zip(&c.data)
					.map(|(f, data)| {
						let long = Pack::name_of(&f.dest);
						PlanFile {
							component: applying
								.get(usize::from(f.component))
								.map(|c| c.id.clone())
								.unwrap_or_default(),
							stored: f.stored.clone(),
							long: if f.stored == long {
								String::new()
							} else {
								long
							},
							name: f.dest.clone(),
							content: interner.add(data, &windows),
						}
					})
					.collect();
				(project, files, None)
			}
			Err(e) => {
				let project = interner.add(&[], &windows);
				(project, Vec::new(), Some(e.to_string()))
			}
		};
		targets.push(PlanTarget {
			target: t.id.clone(),
			flavour: flavour.name().to_owned(),
			chunk_log2: log2,
			setup,
			project,
			files,
			problem,
		});
	}
	let readme = info.readme.as_ref().map(|source| {
		let path = project_path(root, source);
		let text = fs::read(&path).ok();
		ExtraFile {
			name: "README.TXT".to_owned(),
			source: source.clone(),
			bytes: text.as_ref().map(|b| b.len() as u64),
			text: text.map(|b| String::from_utf8_lossy(&b).into_owned()),
		}
	});
	let extras = info
		.extra
		.iter()
		.map(|source| ExtraFile {
			name: file_name_of(source),
			source: source.clone(),
			bytes: fs::metadata(project_path(root, source))
				.ok()
				.filter(|m| m.is_file())
				.map(|m| m.len()),
			text: None,
		})
		.collect();
	let components = eng
		.components
		.components
		.iter()
		.map(|c| PlanComponent {
			id: c.id.clone(),
			name: c.name.clone(),
			required: c.required,
			default_on: c.on_by_default(),
			targets: c.targets.clone(),
		})
		.collect();
	Ok(PlanInput {
		info,
		version,
		product: eng.installer.product.name.clone(),
		targets,
		components,
		contents: interner.contents,
		readme,
		extras,
	})
}

/// The new entry `Add floppy` and `Add CD` make: every retro target of the project in its usual
/// folder, the product's name as the label and the usual defaults.
fn new_entry(
	root: &Path,
	kind: MediaKind,
	existing: &[MediaInfo],
) -> Result<MediaInfo, StudioError> {
	let eng = li_engine::Project::load_installer_dir(root).map_err(engine_err)?;
	let base = if kind == MediaKind::Cdrom {
		"cd"
	} else {
		"floppy"
	};
	let id = if existing.iter().all(|m| m.id != base) {
		base.to_owned()
	} else {
		(2..)
			.map(|n| format!("{base}-{n}"))
			.find(|candidate| existing.iter().all(|m| &m.id != candidate))
			.expect("an unused id")
	};
	let max = match kind {
		MediaKind::Floppy1440 => li_media::MAX_FAT_LABEL,
		MediaKind::Cdrom => li_media::MAX_JOLIET_LABEL,
	};
	let label: String = eng
		.installer
		.product
		.name
		.to_uppercase()
		.chars()
		.filter(char::is_ascii_alphanumeric)
		.take(max)
		.collect();
	let mut targets: Vec<MediaTarget> = Vec::new();
	let mut autorun = None;
	for t in &eng.installer.targets {
		let Some(flavour) = flavour_of(&t.renderer) else {
			continue;
		};
		let dir = default_dir(flavour);
		if targets.iter().any(|m| m.target == t.id || m.dir == dir) {
			continue;
		}
		if flavour == Flavour::Win32 && autorun.is_none() {
			autorun = Some(t.id.clone());
		}
		targets.push(MediaTarget {
			target: t.id.clone(),
			dir: dir.to_owned(),
		});
	}
	Ok(MediaInfo {
		id,
		kind,
		label,
		serial: "auto".to_owned(),
		common: li_media::CommonMode::Auto,
		exclude: Vec::new(),
		overflow: li_media::Overflow::Error,
		reserve: 16 * 1024,
		readme: None,
		extra: Vec::new(),
		autorun: if kind == MediaKind::Cdrom {
			autorun
		} else {
			None
		},
		targets,
	})
}

/// A path the project holds, written relative to the project and with `/`, as `installer.toml`
/// keeps it; a path outside the project stays as it was.
fn project_relative(root: &Path, path: &str) -> String {
	match Path::new(path).strip_prefix(root) {
		Ok(rest) if !rest.as_os_str().is_empty() => rest
			.components()
			.map(|c| c.as_os_str().to_string_lossy())
			.collect::<Vec<_>>()
			.join("/"),
		_ => path.to_owned(),
	}
}

/// The errors an edit would add: ones `before` did not already have. A broken `autorun` is a
/// warning in practice, as it is when `check` finds it in the file, so it never refuses.
fn new_errors(before: &MediaInfo, after: &MediaInfo) -> Option<String> {
	let had: Vec<_> = validate(before)
		.into_iter()
		.map(|w| (w.code, w.subject))
		.collect();
	validate(after)
		.into_iter()
		.find(|w| {
			w.severity == MediaSeverity::Error
				&& w.code != li_media::MediaWarningCode::AutorunTarget
				&& !had.contains(&(w.code, w.subject.clone()))
		})
		.map(|w| w.message)
}

impl Studio {
	fn media_text(&self) -> Result<(PathBuf, String), StudioError> {
		let root = self.with_project(|p| Ok(p.root.clone()))?;
		let text = read_installer(&root)?;
		Ok((root, text))
	}

	/// The project's `[[media]]` entries.
	pub fn list_media(&self) -> Result<Vec<MediaInfo>, StudioError> {
		let (_, text) = self.media_text()?;
		li_media::read_media(&text).map_err(|e| edit_err(e, "medium"))
	}

	fn find_media(text: &str, id: &str) -> Result<MediaInfo, StudioError> {
		li_media::read_media(text)
			.map_err(|e| edit_err(e, "medium"))?
			.into_iter()
			.find(|m| m.id == id)
			.ok_or_else(|| StudioError::NotFound(format!("medium `{id}`")))
	}

	/// The plan of one medium, from the project's real files. `overrides` plans it with an edit
	/// applied that is not saved; nothing is written.
	pub fn media_plan(
		&self,
		id: &str,
		overrides: Option<&MediaEdit>,
	) -> Result<MediaPlan, StudioError> {
		let (root, text) = self.media_text()?;
		let mut info = Self::find_media(&text, id)?;
		if let Some(edit) = overrides {
			info = edit.apply(&info);
		}
		Ok(li_media::plan(&gather(
			&root,
			&self.build_runtimes(),
			info,
		)?))
	}

	/// Adds a medium of `kind` with every retro target, as one undoable change.
	pub fn add_media(
		&self,
		kind: MediaKind,
		label: &str,
		source: Source,
	) -> Result<MediaInfo, StudioError> {
		let (root, text) = self.media_text()?;
		let existing = li_media::read_media(&text).map_err(|e| edit_err(e, "medium"))?;
		let entry = new_entry(&root, kind, &existing)?;
		let after = li_media::add_media(&text, &entry).map_err(|e| edit_err(e, "medium"))?;
		self.apply(DocKey::Media, Some(Doc::Media(after)), label, source)?;
		Ok(entry)
	}

	/// Changes one medium as one undoable change. An edit may not add a label, serial or folder
	/// error; one the file already had stays and can be fixed.
	pub fn set_media(
		&self,
		id: &str,
		edit: &MediaEdit,
		label: &str,
		source: Source,
	) -> Result<MediaInfo, StudioError> {
		let (root, text) = self.media_text()?;
		let mut edit = edit.clone();
		edit.readme = edit.readme.map(|r| project_relative(&root, &r));
		edit.extra = edit
			.extra
			.map(|e| e.iter().map(|x| project_relative(&root, x)).collect());
		let edit = &edit;
		let before = Self::find_media(&text, id)?;
		let after = edit.apply(&before);
		if let Some(message) = new_errors(&before, &after) {
			return Err(StudioError::invalid("medium", message));
		}
		let written = li_media::set_media(&text, id, edit).map_err(|e| edit_err(e, "medium"))?;
		self.apply(DocKey::Media, Some(Doc::Media(written)), label, source)?;
		Ok(after)
	}

	/// Removes a medium and its targets as one undoable change.
	pub fn remove_media(&self, id: &str, label: &str, source: Source) -> Result<(), StudioError> {
		let (_, text) = self.media_text()?;
		let written = li_media::remove_media(&text, id).map_err(|e| edit_err(e, "medium"))?;
		self.apply(DocKey::Media, Some(Doc::Media(written)), label, source)?;
		Ok(())
	}
}

#[cfg(test)]
mod tests {
	use std::fs;

	use serde_json::json;

	use super::*;
	use crate::mcp::call_tool;
	use crate::studio::testutil::open_example;
	use li_media::{
		CHUNK_4K, CHUNK_32K, CommonMode, EntryRole, MediaWarningCode, Overflow, PackWhich,
	};

	const MEDIA: &str = r#"
[[media]]
id = "floppy"
kind = "floppy-1440"
label = "FIZZ"
reserve = 16384

[[media.target]]
target = "dos-x86"
dir = ""

[[media.target]]
target = "win16-x86"
dir = "WIN31"

[[media.target]]
target = "windows-x86"
dir = "WIN95"
"#;

	fn with_media(name: &str) -> (tempfile::TempDir, Studio, PathBuf) {
		let (d, s, root) = open_example(name);
		let path = root.join("installer.toml");
		let mut text = fs::read_to_string(&path).unwrap();
		text.push_str(MEDIA);
		fs::write(&path, text).unwrap();
		s.open(d.path()).unwrap();
		(d, s, root)
	}

	/// The names in a disk map, folders flattened with `DIR/`.
	fn names(plan: &MediaPlan) -> Vec<String> {
		fn walk(entries: &[li_media::DiskEntry], prefix: &str, out: &mut Vec<String>) {
			for e in entries {
				if e.role == EntryRole::Folder {
					walk(&e.children, &format!("{prefix}{}/", e.name), out);
				} else {
					out.push(format!("{prefix}{}", e.name));
				}
			}
		}
		let mut out = Vec::new();
		for v in &plan.volumes {
			walk(&v.root, "", &mut out);
		}
		out
	}

	#[test]
	fn chunk_sizes_add_up_to_what_the_packer_writes() {
		let data: Vec<u8> = (0..70_000u32).map(|n| (n * 7 % 251) as u8).collect();
		for log2 in [CHUNK_4K, CHUNK_32K] {
			let sizes = chunk_sizes(&data, log2);
			let opts = Options {
				chunk_log2: log2,
				set_id: Some(0),
				..Options::default()
			};
			let packed = pack(&[FileSpec::new("X", data.clone())], &opts).unwrap();
			assert_eq!(
				sizes.iter().map(|&n| u64::from(n)).sum::<u64>(),
				packed.chunk_bytes
			);
			assert_eq!(sizes.len(), data.len().div_ceil(1 << log2));
		}
		assert!(chunk_sizes(&[], CHUNK_4K).is_empty());
	}

	#[test]
	fn a_project_with_no_media_lists_none() {
		let (_d, s, _root) = open_example("lt-fizz");
		assert!(s.list_media().unwrap().is_empty());
		let err = s.media_plan("nope", None).unwrap_err();
		assert_eq!(err.payload().kind, ErrorKind::NotFound);
	}

	#[test]
	fn the_plan_counts_the_files_of_the_project_and_the_pack_exactly() {
		let (d, s, root) = with_media("lt-fizz");
		let mut info = s.list_media().unwrap().remove(0);
		// Alone, a target's SETUP.LPK is exactly what the compiler writes.
		info.common = CommonMode::None;
		info.targets.truncate(1);
		let input = gather(&root, &BuildRuntimes::default(), info).unwrap();
		let plan = li_media::plan(&input);
		let eng = li_engine::Project::load_installer_dir(&root).unwrap();
		let compiled = li_retro_build::compile(&eng, "dos-x86", "1.0.0").unwrap();
		let lpk = plan.volumes[0]
			.root
			.iter()
			.find(|e| e.name == "SETUP.LPK")
			.unwrap();
		// The version is the one the plan used: lt-fizz takes it from a git tag.
		let again =
			li_retro_build::compile(&eng, "dos-x86", input.version.as_deref().unwrap_or("0.0.0"))
				.unwrap();
		assert_eq!(lpk.raw, again.lpk().unwrap().len() as u64);
		assert!(compiled.install_bytes() > 0);
		let total: u64 = plan.files.iter().map(|f| f.raw).sum();
		assert_eq!(total, again.install_bytes());
		drop(d);
	}

	#[test]
	fn a_runtime_named_in_preferences_replaces_the_estimate() {
		let (d, s, root) = with_media("lt-fizz");
		let info = s.list_media().unwrap().remove(0);
		let exe = d.path().join("SETUP.EXE");
		fs::write(&exe, vec![7u8; 1234]).unwrap();
		let setups = |input: &PlanInput| {
			input
				.targets
				.iter()
				.map(|t| t.setup.clone())
				.collect::<Vec<_>>()
		};
		let named = BuildRuntimes {
			dos: Some(exe.display().to_string()),
			win32: Some(exe.display().to_string()),
			win16: Some(exe.display().to_string()),
			..BuildRuntimes::default()
		};
		let with = gather(&root, &named, info.clone()).unwrap();
		assert!(!setups(&with).is_empty());
		assert!(
			setups(&with)
				.iter()
				.all(|x| matches!(x, SetupExe::Found { bytes: 1234, .. })),
			"{:?}",
			setups(&with)
		);
		let plan = li_media::plan(&with);
		assert!(
			!format!("{:?}", plan.warnings).contains("no SETUP.EXE was found"),
			"{:?}",
			plan.warnings
		);
	}

	#[test]
	fn shared_files_are_stored_once_and_the_sizes_come_from_the_files() {
		let (_d, s, _root) = with_media("lt-fizz");
		let plan = s.media_plan("floppy", None).unwrap();
		assert_eq!(plan.media_id, "floppy");
		assert_eq!(plan.capacity, li_media::FLOPPY_CAPACITY);
		assert!(plan.used > 0 && plan.used % 512 == 0);
		let n = names(&plan);
		assert!(n.contains(&"SETUP.EXE".to_owned()), "{n:?}");
		assert!(n.contains(&"WIN31/SETUP.LPK".to_owned()), "{n:?}");
		assert!(n.contains(&"WIN95/SETUP.EXE".to_owned()));
		assert!(n.contains(&"README.TXT".to_owned()));
		// No SETUP.EXE is built in a test, so each is a budget and each says so.
		assert!(plan.targets.iter().all(|t| t.estimated));
		let estimated = plan
			.warnings
			.iter()
			.filter(|w| w.code == MediaWarningCode::RuntimeEstimated)
			.count();
		assert_eq!(estimated, 3);
		// Sizes are real: every file row is a file of the project, with its raw size.
		assert!(plan.files.iter().all(|f| f.raw > 0 && f.packed > 0));
		assert!(plan.components.iter().any(|c| c.raw > 0));
		// The same plan twice is the same plan.
		assert_eq!(plan, s.media_plan("floppy", None).unwrap());
	}

	#[test]
	fn overrides_plan_an_unsaved_edit_and_write_nothing() {
		let (_d, s, root) = with_media("lt-fizz");
		let before = fs::read_to_string(root.join("installer.toml")).unwrap();
		let base = s.media_plan("floppy", None).unwrap();
		let bonus = base.components.iter().find(|c| c.id == "bonus").unwrap();
		assert!(bonus.on_medium && bonus.delta_if_toggled > 0);
		let off = s
			.media_plan(
				"floppy",
				Some(&MediaEdit {
					exclude: Some(vec!["bonus".into()]),
					..Default::default()
				}),
			)
			.unwrap();
		assert_eq!(base.used - off.used, bonus.delta_if_toggled as u64);
		assert!(
			!off.components
				.iter()
				.find(|c| c.id == "bonus")
				.unwrap()
				.on_medium
		);
		assert_eq!(
			fs::read_to_string(root.join("installer.toml")).unwrap(),
			before
		);
		assert!(!s.history().can_undo);
	}

	#[test]
	fn an_edit_writes_installer_toml_keeps_its_comments_and_undoes() {
		let (_d, s, root) = with_media("lt-fizz");
		let before = fs::read_to_string(root.join("installer.toml")).unwrap();
		let info = s
			.set_media(
				"floppy",
				&MediaEdit {
					label: Some("FIZZ ONE".into()),
					exclude: Some(vec!["bonus".into()]),
					..Default::default()
				},
				"Leave out bonus",
				Source::Ui,
			)
			.unwrap();
		assert_eq!(info.label, "FIZZ ONE");
		let after = fs::read_to_string(root.join("installer.toml")).unwrap();
		assert!(after.starts_with("# Lieutenant Fizz example project"));
		assert!(after.contains("exclude = [\"bonus\"]"));
		assert_eq!(s.history().entries[0].label, "Leave out bonus");
		assert_eq!(s.list_media().unwrap()[0].label, "FIZZ ONE");
		s.undo(Source::Ui).unwrap();
		assert_eq!(
			fs::read_to_string(root.join("installer.toml")).unwrap(),
			before
		);
		assert_eq!(s.list_media().unwrap()[0].label, "FIZZ");
		s.redo(Source::Ui).unwrap();
		assert_eq!(s.list_media().unwrap()[0].exclude, vec!["bonus".to_owned()]);
	}

	#[test]
	fn an_edit_may_not_add_a_label_error_and_a_missing_medium_is_not_found() {
		let (_d, s, root) = with_media("lt-fizz");
		let before = fs::read_to_string(root.join("installer.toml")).unwrap();
		let err = s
			.set_media(
				"floppy",
				&MediaEdit {
					label: Some("quill is too long".into()),
					..Default::default()
				},
				"x",
				Source::Ui,
			)
			.unwrap_err();
		assert_eq!(err.payload().kind, ErrorKind::InvalidInput);
		assert_eq!(
			fs::read_to_string(root.join("installer.toml")).unwrap(),
			before
		);
		assert!(!s.history().can_undo);
		let err = s
			.set_media("nope", &MediaEdit::default(), "x", Source::Ui)
			.unwrap_err();
		assert_eq!(err.payload().kind, ErrorKind::NotFound);
	}

	#[test]
	fn adding_makes_a_medium_with_every_retro_target_and_removing_takes_it_away() {
		let (_d, s, root) = open_example("lt-fizz");
		let floppy = s
			.add_media(MediaKind::Floppy1440, "Add floppy", Source::Ui)
			.unwrap();
		assert_eq!(floppy.id, "floppy");
		assert_eq!(floppy.kind, MediaKind::Floppy1440);
		assert!(
			floppy.label.len() <= 11
				&& floppy
					.label
					.chars()
					.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()),
			"{}",
			floppy.label
		);
		let by_target: Vec<(&str, &str)> = floppy
			.targets
			.iter()
			.map(|t| (t.target.as_str(), t.dir.as_str()))
			.collect();
		assert_eq!(
			by_target,
			vec![
				("dos-x86", ""),
				("win16-x86", "WIN31"),
				("windows-x86", "WIN95")
			]
		);
		assert_eq!(floppy.common, CommonMode::Auto);
		assert_eq!(floppy.overflow, Overflow::Error);
		assert_eq!(floppy.reserve, 16 * 1024);
		assert!(floppy.autorun.is_none());
		let cd = s.add_media(MediaKind::Cdrom, "Add CD", Source::Ui).unwrap();
		assert_eq!(cd.id, "cd");
		assert_eq!(cd.autorun.as_deref(), Some("windows-x86"));
		let again = s
			.add_media(MediaKind::Floppy1440, "Add floppy", Source::Ui)
			.unwrap();
		assert_eq!(again.id, "floppy-2");
		assert_eq!(s.list_media().unwrap().len(), 3);
		assert!(
			fs::read_to_string(root.join("installer.toml"))
				.unwrap()
				.contains("[[media]]")
		);

		s.remove_media("floppy-2", "Remove floppy-2", Source::Ui)
			.unwrap();
		assert_eq!(s.list_media().unwrap().len(), 2);
		s.undo(Source::Ui).unwrap();
		assert_eq!(s.list_media().unwrap().len(), 3);
		s.undo(Source::Ui).unwrap();
		s.undo(Source::Ui).unwrap();
		s.undo(Source::Ui).unwrap();
		s.undo(Source::Ui).unwrap_err();
		assert!(s.list_media().unwrap().is_empty());
		assert!(
			!fs::read_to_string(root.join("installer.toml"))
				.unwrap()
				.contains("media")
		);
	}

	#[test]
	fn the_mcp_tools_list_plan_estimate_and_change() {
		let (_d, s, _root) = with_media("lt-fizz");
		let list = call_tool(&s, "list_media", &json!({})).unwrap();
		assert_eq!(list[0]["id"], "floppy");
		let plan = call_tool(&s, "get_media_layout", &json!({"id": "floppy"})).unwrap();
		assert_eq!(plan["media_id"], "floppy");
		assert_eq!(plan["capacity"], 1_457_664);
		let est = call_tool(
			&s,
			"estimate_media",
			&json!({"id": "floppy", "overrides": {"exclude": ["bonus"]}}),
		)
		.unwrap();
		assert!(est["used"].as_u64().unwrap() < plan["used"].as_u64().unwrap());
		assert!(!s.history().can_undo);
		let set = call_tool(
			&s,
			"set_media",
			&json!({"id": "floppy", "edit": {"reserve": 4096}, "label": "Agent: smaller reserve"}),
		)
		.unwrap();
		assert_eq!(set["reserve"], 4096);
		assert_eq!(s.history().entries[0].label, "Agent: smaller reserve");
		assert_eq!(s.history().entries[0].source, Source::Mcp);
		let added = call_tool(&s, "add_media", &json!({"kind": "cdrom"})).unwrap();
		assert_eq!(added["id"], "cd");
		call_tool(&s, "remove_media", &json!({"id": "cd"})).unwrap();
		let err = call_tool(&s, "get_media_layout", &json!({"id": "nope"})).unwrap_err();
		assert_eq!(err.payload().kind, ErrorKind::NotFound);
		let err = call_tool(&s, "add_media", &json!({"kind": "tape"})).unwrap_err();
		assert_eq!(err.payload().kind, ErrorKind::InvalidInput);
	}

	/// Bytes that do not compress, the same every run: a program or a dictionary at its worst.
	fn noise(seed: u32, bytes: usize) -> Vec<u8> {
		let mut n = seed.wrapping_mul(2_654_435_761) | 1;
		(0..bytes)
			.map(|_| {
				n ^= n << 13;
				n ^= n >> 17;
				n ^= n << 5;
				(n >> 8) as u8
			})
			.collect()
	}

	/// A copy of Lt. Fizz with Quill's shape: a program for each of the three targets, a help file
	/// and the dictionaries the two Windows targets share, one of them unticked.
	fn quill_shaped() -> (tempfile::TempDir, Studio, PathBuf) {
		let (d, s, root) = open_example("lt-fizz");
		let components = r#"
[[component]]
id = "appdos"
name = "Quill"
required = true
targets = ["dos-x86"]
files = [{ from = "dist/{target}/QUILLDOS.EXE", to = "{install}/" }]

[[component]]
id = "app16"
name = "Quill"
required = true
targets = ["win16-x86"]
files = [{ from = "dist/{target}/QUILL.EXE", to = "{install}/" }]

[[component]]
id = "app32"
name = "Quill"
required = true
targets = ["windows-x86"]
files = [{ from = "dist/{target}/QUILL32.EXE", to = "{install}/" }]

[[component]]
id = "help"
name = "Quill Help"
targets = ["win16-x86", "windows-x86"]
files = [{ from = "dist/help/QUILL.HLP", to = "{install}/" }]

[[component]]
id = "dicts"
name = "Spelling dictionary"
targets = ["win16-x86", "windows-x86"]
files = [{ from = "dist/dict/EN_CA.DIC", to = "{install}/" }]

[[component]]
id = "dicts-more"
name = "More dictionaries"
default = false
targets = ["win16-x86", "windows-x86"]
files = [{ from = "dist/dict/EN_US.DIC", to = "{install}/" }, { from = "dist/dict/EN_GB.DIC", to = "{install}/" }]
"#;
		fs::write(root.join("components.toml"), components).unwrap();
		fs::remove_dir_all(root.join("dist")).unwrap();
		let stage = |path: &str, seed: u32, bytes: usize| {
			let p = root.join("dist").join(path);
			fs::create_dir_all(p.parent().unwrap()).unwrap();
			fs::write(p, noise(seed, bytes)).unwrap();
		};
		stage("dos-x86/QUILLDOS.EXE", 1, 196_608);
		stage("win16-x86/QUILL.EXE", 2, 236_802);
		stage("windows-x86/QUILL32.EXE", 3, 361_472);
		stage("help/QUILL.HLP", 4, 6_518);
		stage("dict/EN_CA.DIC", 5, 300_086);
		stage("dict/EN_US.DIC", 6, 298_454);
		stage("dict/EN_GB.DIC", 7, 298_270);
		fs::write(root.join("installer.toml"), {
			let mut t = fs::read_to_string(root.join("installer.toml")).unwrap();
			t.push_str(MEDIA);
			t
		})
		.unwrap();
		s.open(d.path()).unwrap();
		(d, s, root)
	}

	#[test]
	fn a_quill_shaped_project_shares_what_the_windows_targets_install() {
		let (_d, s, root) = quill_shaped();
		let plan = s.media_plan("floppy", None).unwrap();
		let common = plan.volumes[0]
			.root
			.iter()
			.find(|e| e.name == "COMMON.LPK")
			.expect("a common pack");
		// The help file and the three dictionaries, each stored once, in 4 KiB chunks because
		// Windows 3.x reads the pack; the unticked dictionaries are last.
		let stored: Vec<&str> = common.entries.iter().map(|e| e.stored.as_str()).collect();
		assert_eq!(stored, ["C0000001", "C0000002", "C0000003", "C0000004"]);
		assert_eq!(common.pack.as_ref().unwrap().chunk, 4096);
		let mut raws: Vec<u64> = common.entries.iter().map(|e| e.raw).collect();
		// The unticked dictionaries are the last two.
		assert!(raws[2..].contains(&298_454) && raws[2..].contains(&298_270));
		raws.sort_unstable();
		assert_eq!(raws, [6_518, 298_270, 298_454, 300_086]);
		assert!(
			common
				.entries
				.iter()
				.all(|e| e.targets == ["win16-x86", "windows-x86"])
		);
		// The size is what the packer writes for those four files, to the byte.
		let path_of = |raw: u64| match raw {
			6_518 => "help/QUILL.HLP",
			300_086 => "dict/EN_CA.DIC",
			298_454 => "dict/EN_US.DIC",
			_ => "dict/EN_GB.DIC",
		};
		let files: Vec<FileSpec> = common
			.entries
			.iter()
			.map(|e| {
				FileSpec::new(
					e.stored.clone(),
					fs::read(root.join("dist").join(path_of(e.raw))).unwrap(),
				)
			})
			.collect();
		let opts = Options {
			chunk_log2: CHUNK_4K,
			..Options::default()
		};
		let written = pack(&files, &opts).unwrap();
		assert_eq!(common.raw, written.volumes[0].len() as u64);
		assert_eq!(
			common.entries.iter().map(|e| e.packed).sum::<u64>(),
			written.chunk_bytes
		);
		// Each target's own pack is what the compiler writes less the shared files.
		let eng = li_engine::Project::load_installer_dir(&root).unwrap();
		let dos = li_retro_build::compile(&eng, "dos-x86", "0.0.0").unwrap();
		let dos_lpk = plan.volumes[0]
			.root
			.iter()
			.find(|e| e.name == "SETUP.LPK")
			.unwrap();
		assert_eq!(dos_lpk.raw, dos.lpk().unwrap().len() as u64);
		// Sharing saves what the second copy would have taken.
		assert!(plan.without_sharing > plan.used + 300_000);
		let dicts = plan.components.iter().find(|c| c.id == "dicts").unwrap();
		assert_eq!(dicts.pack, PackWhich::Common);
		assert_eq!(dicts.raw, 300_086);
		let more = plan
			.components
			.iter()
			.find(|c| c.id == "dicts-more")
			.unwrap();
		assert_eq!(more.raw, 298_454 + 298_270);
		assert!(more.delta_if_toggled > 0 && more.on_medium);
		assert!(
			plan.warnings
				.iter()
				.any(|w| w.code == MediaWarningCode::Win16Window)
		);
	}

	#[test]
	fn a_quill_shaped_floppy_that_is_too_full_names_what_to_leave_off() {
		let (_d, s, _root) = quill_shaped();
		let plan = s.media_plan("floppy", None).unwrap();
		// Three dictionaries and three programs do not fit one floppy.
		assert!(
			plan.warnings
				.iter()
				.any(|w| w.code == MediaWarningCode::DoesNotFit),
			"{:?}",
			plan.warnings
		);
		let more = plan
			.components
			.iter()
			.find(|c| c.id == "dicts-more")
			.unwrap();
		assert!(more.fits_if_toggled || plan.used > plan.capacity);
		let without = s
			.media_plan(
				"floppy",
				Some(&MediaEdit {
					exclude: Some(vec!["dicts-more".into()]),
					..Default::default()
				}),
			)
			.unwrap();
		assert!(without.used < plan.used);
		// Spanning puts the rest on a second disk instead.
		let span = s
			.media_plan(
				"floppy",
				Some(&MediaEdit {
					overflow: Some(Overflow::Span),
					reserve: Some(0),
					..Default::default()
				}),
			)
			.unwrap();
		assert_eq!(span.volumes.len(), 2, "{:?}", span.warnings);
		assert!(
			!span
				.warnings
				.iter()
				.any(|w| w.code == MediaWarningCode::DoesNotFit)
		);
		assert!(span.volumes.iter().all(|v| v.used <= span.capacity));
	}

	#[test]
	fn a_readme_picked_inside_the_project_is_kept_relative() {
		let (_d, s, root) = with_media("lt-fizz");
		fs::create_dir_all(root.join("media")).unwrap();
		fs::write(root.join("media/README.TXT"), "Read me.\r\n").unwrap();
		let picked = root.join("media/README.TXT");
		let info = s
			.set_media(
				"floppy",
				&MediaEdit {
					readme: Some(picked.display().to_string()),
					extra: Some(vec!["/elsewhere/EXTRA.TXT".into()]),
					..Default::default()
				},
				"Use my README",
				Source::Ui,
			)
			.unwrap();
		assert_eq!(info.readme.as_deref(), Some("media/README.TXT"));
		assert_eq!(info.extra, vec!["/elsewhere/EXTRA.TXT".to_owned()]);
		let plan = s.media_plan("floppy", None).unwrap();
		assert!(!plan.readme.generated);
		assert_eq!(plan.readme.text, "Read me.\r\n");
		// The extra file is not there: the plan says so and does not count it.
		let missing = plan
			.warnings
			.iter()
			.find(|w| w.code == MediaWarningCode::FileMissing)
			.expect("a missing-file warning");
		assert_eq!(missing.subject, "/elsewhere/EXTRA.TXT");
		assert!(!names(&plan).contains(&"EXTRA.TXT".to_owned()));
	}

	#[test]
	fn a_target_whose_files_are_not_staged_is_an_error_and_adds_nothing() {
		let (_d, s, root) = quill_shaped();
		fs::remove_dir_all(root.join("dist/dos-x86")).unwrap();
		let plan = s.media_plan("floppy", None).unwrap();
		let w = plan
			.warnings
			.iter()
			.find(|w| {
				w.code == MediaWarningCode::RuntimeEstimated && w.severity == MediaSeverity::Error
			})
			.expect("an error for the unstaged target");
		assert_eq!(w.subject, "dos-x86");
		assert!(
			w.message.contains("not counted") && w.message.contains("QUILLDOS.EXE"),
			"{}",
			w.message
		);
		assert!(!plan.files.iter().any(|f| f.targets == ["dos-x86"]));
	}
}
