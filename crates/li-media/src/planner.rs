// The planner: what is on each disk of a medium, how big it is and what a change would do.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! [`plan`] turns what a medium holds ([`PlanInput`]) into the [`MediaPlan`] the Media screen
//! draws. It does no input or output. The caller compiles each target, reads the staged files
//! and measures each file's chunks (see `li-studio`'s `media` module), so a plan is built from
//! real bytes and is the same for the Studio, the MCP tools and the CLI.
//!
//! The layout it works out (`SPEC.md` section 13):
//!
//! - each target on the medium has its own folder (`dir`, empty for the root) holding its
//!   `SETUP.EXE` and `SETUP.LPK`;
//! - with `common = "auto"`, a file that two or more of the medium's targets install with the
//!   same bytes is stored once in `COMMON.LPK` at the root, under a name like `C0000001`, in
//!   chunks as small as the smallest window of the targets that read it;
//! - a pack's size is exact: the 48-byte header, one directory entry per file, every chunk
//!   (header included) and the 32-byte footer. A file's size on disk is rounded up to whole
//!   clusters (512 bytes on a floppy, 2048 on a CD) and each folder takes one;
//! - with `overflow = "span"`, `COMMON.LPK` continues in `COMMON.L02` and on, as the packer
//!   splits it: whole chunks, a next-volume marker (a chunk header) at the end of each volume.
//!
//! What it cannot know it does not invent: a `SETUP.EXE` that is not found is counted at the
//! budget the caller names and said so ([`MediaWarningCode::RuntimeEstimated`]); a target
//! whose files are not staged adds nothing but is reported as an error; the ISO 9660 structures
//! of a CD (the system area, the descriptors, the path tables) are not counted.

use std::collections::{BTreeMap, BTreeSet};

use li_lpk::{CHUNK_HEADER_LEN, FOOTER_LEN, HEADER_LEN, entry_len};

use crate::plan::{
	ComponentSize, DiskEntry, EntryDest, EntryRole, FileSize, MediaFit, MediaPlan, MediaTargetPlan,
	PackEntryPlan, PackSummary, PackWhich, ReadmePlan, VolumePlan,
};
use crate::types::{CommonMode, MediaInfo, MediaKind, Overflow};
use crate::validate::{Serial, check_serial, format_serial, validate};
use crate::warning::{MediaWarning, MediaWarningCode};

/// The bytes of data on a 1.44 MB floppy.
pub const FLOPPY_CAPACITY: u64 = 1_457_664;
/// The bytes of a floppy's cluster.
pub const FLOPPY_CLUSTER: u32 = 512;
/// The bytes of a 650 MB CD-ROM (650 MiB).
pub const CD_CAPACITY: u64 = 650 * 1024 * 1024;
/// The bytes of a CD's sector.
pub const CD_SECTOR: u32 = 2048;
/// A pack's chunk size as a power of two for a Windows 3.x reader (4 KiB).
pub const CHUNK_4K: u8 = 12;
/// A pack's chunk size as a power of two for the other readers (32 KiB).
pub const CHUNK_32K: u8 = 15;

/// The serial `auto` falls back to when the version is not known or does not fit: the one the
/// floppy writer has always written.
pub const LEGACY_SERIAL: u32 = 0x4c49_5253;

/// The bytes of one file's contents, as measured by the caller.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Content {
	/// The file's size.
	pub raw: u64,
	/// For each chunk size (a power of two) a pack may use: the bytes of each chunk as stored,
	/// its 12-byte header included. Both [`CHUNK_4K`] and [`CHUNK_32K`] are wanted.
	pub chunks: BTreeMap<u8, Vec<u32>>,
}

impl Content {
	/// The bytes the file takes in a pack with chunks of `log2`, headers included.
	pub fn packed(&self, log2: u8) -> u64 {
		self.chunks
			.get(&log2)
			.map_or(0, |c| c.iter().map(|&n| u64::from(n)).sum())
	}
}

/// Where a target's `SETUP.EXE` came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetupExe {
	/// A file that was found.
	Found { bytes: u64, path: String },
	/// None was found, so this many bytes are budgeted.
	Budget(u64),
}

/// One file a target installs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanFile {
	pub component: String,
	/// The name it has in the target's own pack (an 8.3 path).
	pub stored: String,
	/// The long name the pack records, or empty when `stored` is the name.
	pub long: String,
	/// What it is called when installed.
	pub name: String,
	/// Index into [`PlanInput::contents`].
	pub content: usize,
}

/// A target that could be on the medium.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanTarget {
	pub target: String,
	/// What the runtime is called in a message: `DOS`, `Windows 3.1` or `Windows`.
	pub flavour: String,
	/// The chunk size its own pack uses.
	pub chunk_log2: u8,
	pub setup: SetupExe,
	/// Index into [`PlanInput::contents`] of the compiled project (`SETUP.PRJ`).
	pub project: usize,
	pub files: Vec<PlanFile>,
	/// Why the target could not be compiled (its files are not staged); it then adds nothing.
	pub problem: Option<String>,
}

/// A component of the project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanComponent {
	pub id: String,
	pub name: String,
	pub required: bool,
	pub default_on: bool,
	/// The targets it applies to; empty means all.
	pub targets: Vec<String>,
}

/// A loose file for the root of the medium; `bytes` is `None` when it is not on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtraFile {
	/// The name it has on the medium.
	pub name: String,
	/// Where the project names it.
	pub source: String,
	pub bytes: Option<u64>,
	/// The text, for a README.
	pub text: Option<String>,
}

/// What a medium holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanInput {
	/// The `[[media]]` entry, with any unsaved edit already applied.
	pub info: MediaInfo,
	/// The product's version when it is known, for `serial = "auto"` and the README.
	pub version: Option<String>,
	pub product: String,
	/// The project's targets that have a runtime to read a medium.
	pub targets: Vec<PlanTarget>,
	pub components: Vec<PlanComponent>,
	pub contents: Vec<Content>,
	/// The file `readme` names, read.
	pub readme: Option<ExtraFile>,
	/// The files `extra` names.
	pub extras: Vec<ExtraFile>,
}

/// The serial `auto` stands for: `4C49` (the first letters of the Liminal Installer's own serial)
/// then the major version as one hexadecimal digit, the minor as two and the patch as one, so
/// 0.1.0 is `4C49-0010` and 1.12.3 is `4C49-10C3`. A suffix such as `-rc.2` is ignored. A
/// version that does not fit (a major or a patch over 15, a minor over 255) or is not known gives
/// `None`.
pub fn auto_serial(version: &str) -> Option<u32> {
	let core = version
		.trim_start_matches('v')
		.split(['-', '+'])
		.next()
		.unwrap_or_default();
	let mut parts = core.split('.').map(|p| p.parse::<u32>().ok());
	let (major, minor, patch) = (parts.next()??, parts.next()??, parts.next()??);
	if parts.next().is_some() || major > 15 || minor > 255 || patch > 15 {
		return None;
	}
	Some(0x4c49_0000 | (major << 12) | (minor << 4) | patch)
}

/// The text of `README.TXT` when `readme` names no file: the product and version, then how to
/// start each target's installer.
pub fn generated_readme(
	product: &str,
	version: Option<&str>,
	targets: &[(String, String)],
) -> String {
	let mut out = match version {
		Some(v) => format!("{product} {v}\r\n\r\n"),
		None => format!("{product}\r\n\r\n"),
	};
	for (flavour, dir) in targets {
		let setup = |exe: &str| {
			if dir.is_empty() {
				exe.to_owned()
			} else {
				format!("{dir}\\{exe}")
			}
		};
		let line = match flavour.as_str() {
			"DOS" => format!(
				"For DOS, type {} at the prompt and press Enter.",
				setup("SETUP")
			),
			"Windows 3.1" => format!(
				"For Windows 3.1, choose File, Run in Program Manager and run {}.",
				setup("SETUP.EXE")
			),
			_ => format!(
				"For Windows 95 and later, run {} from this disk.",
				setup("SETUP.EXE")
			),
		};
		out.push_str(&line);
		out.push_str("\r\n");
	}
	out
}

fn kind_geometry(kind: MediaKind) -> (u64, u32) {
	match kind {
		MediaKind::Floppy1440 => (FLOPPY_CAPACITY, FLOPPY_CLUSTER),
		MediaKind::Cdrom => (CD_CAPACITY, CD_SECTOR),
	}
}

fn round_up(bytes: u64, unit: u32) -> u64 {
	let unit = u64::from(unit);
	bytes.div_ceil(unit) * unit
}

/// One file in a pack, as the plan sees it.
struct Entry {
	stored: String,
	name: String,
	dest: Vec<EntryDest>,
	raw: u64,
	packed: u64,
	targets: Vec<String>,
	components: Vec<String>,
	/// The disk it ends on.
	volume: u32,
	short_len: usize,
	long_len: usize,
	/// The chunk sizes, for laying a spanning pack out.
	chunks: Vec<u32>,
	/// Index into [`PlanInput::contents`].
	content: usize,
}

struct Pack {
	entries: Vec<Entry>,
	log2: u8,
}

impl Pack {
	fn dir_len(&self) -> u64 {
		self.entries
			.iter()
			.map(|e| entry_len(e.short_len, e.long_len) as u64)
			.sum()
	}

	/// The size of the pack as one volume.
	fn single_len(&self) -> u64 {
		HEADER_LEN as u64
			+ self.dir_len()
			+ self.entries.iter().map(|e| e.packed).sum::<u64>()
			+ FOOTER_LEN as u64
	}
}

/// The result of laying `COMMON.LPK` out: the bytes of each volume file.
struct CommonLayout {
	volumes: Vec<u64>,
}

/// Lays the chunks of `pack` out across volumes of at most `caps` bytes each (the last repeats),
/// the way the packer does, and records on each entry the disk its last chunk is on. `None` when
/// a chunk fits no volume.
fn span_layout(pack: &mut Pack, caps: &[u64]) -> Option<CommonLayout> {
	let cap = |v: usize| caps.get(v).or(caps.last()).copied().unwrap_or(u64::MAX);
	let mut cur = vec![HEADER_LEN as u64 + pack.dir_len()];
	let (header, footer, marker) = (
		HEADER_LEN as u64,
		FOOTER_LEN as u64,
		CHUNK_HEADER_LEN as u64,
	);
	for entry in &mut pack.entries {
		let mut first = true;
		for &chunk in &entry.chunks {
			let chunk = u64::from(chunk);
			let mut v = cur.len() - 1;
			if cur[v] + chunk + marker + footer > cap(v) {
				if !first {
					cur[v] += marker;
				}
				cur.push(header);
				v += 1;
				if cur[v] + chunk + marker + footer > cap(v) {
					return None;
				}
			}
			cur[v] += chunk;
			first = false;
		}
		entry.volume = cur.len() as u32;
	}
	Some(CommonLayout {
		volumes: cur.into_iter().map(|c| c + footer).collect(),
	})
}

/// What one build of the layout worked out.
struct Built {
	volumes: Vec<VolumePlan>,
	targets: Vec<MediaTargetPlan>,
	own_packs: Vec<(String, Pack)>,
	common: Option<Pack>,
	/// Every disk's used bytes added together.
	used: u64,
	capacity: u64,
	cluster: u32,
	/// A disk is over capacity.
	over: bool,
	/// The largest things on the medium, for a message.
	largest: Vec<(String, u64)>,
	spanned: bool,
	/// The bytes `COMMON.LPK` would save... filled by the caller.
	win16_cost: u64,
	readme: ReadmePlan,
	autorun_text: Option<String>,
	warnings: Vec<MediaWarning>,
	/// The lowest `reserve` check: the free bytes of the last disk.
	last_free: u64,
}

fn effective_exclude(input: &PlanInput, info: &MediaInfo) -> BTreeSet<String> {
	info.exclude
		.iter()
		.filter(|id| !input.components.iter().any(|c| &c.id == *id && c.required))
		.cloned()
		.collect()
}

fn build(input: &PlanInput, info: &MediaInfo, exclude: &BTreeSet<String>, share: bool) -> Built {
	use MediaWarningCode as Code;
	let (capacity, cluster) = kind_geometry(info.kind);
	let mut warnings: Vec<MediaWarning> = Vec::new();

	let mut known: Vec<(&PlanTarget, &str)> = Vec::new();
	let mut target_plans: Vec<MediaTargetPlan> = Vec::new();
	for pt in &input.targets {
		let placed = info.targets.iter().find(|t| t.target == pt.target);
		let (setup_bytes, runtime, estimated) = match &pt.setup {
			SetupExe::Found { bytes, path } => (*bytes, Some(path.clone()), false),
			SetupExe::Budget(b) => (*b, None, true),
		};
		target_plans.push(MediaTargetPlan {
			target: pt.target.clone(),
			dir: placed.map(|t| t.dir.clone()).unwrap_or_default(),
			on_medium: placed.is_some(),
			setup_bytes,
			runtime,
			estimated,
		});
		if let Some(p) = placed {
			known.push((pt, p.dir.as_str()));
		}
	}
	for t in &info.targets {
		if !input.targets.iter().any(|p| p.target == t.target) {
			warnings.push(MediaWarning::error(
				Code::RuntimeLacks,
				t.target.clone(),
				format!(
					"{} has no runtime that installs from a disk or disc, so it cannot be on this medium",
					t.target
				),
			));
		}
	}

	let component = |id: &str| input.components.iter().find(|c| c.id == id);
	fn kept_of<'a>(pt: &'a PlanTarget, exclude: &BTreeSet<String>) -> Vec<&'a PlanFile> {
		if pt.problem.is_some() {
			return Vec::new();
		}
		pt.files
			.iter()
			.filter(|f| !exclude.contains(&f.component))
			.collect()
	}

	// Which contents two or more targets install.
	let mut users: BTreeMap<usize, BTreeSet<&str>> = BTreeMap::new();
	if share && info.common == CommonMode::Auto {
		for (pt, _) in &known {
			for f in kept_of(pt, exclude) {
				users
					.entry(f.content)
					.or_default()
					.insert(pt.target.as_str());
			}
		}
	}
	users.retain(|_, t| t.len() >= 2);
	let common_log2 = known
		.iter()
		.filter(|(pt, _)| {
			kept_of(pt, exclude)
				.iter()
				.any(|f| users.contains_key(&f.content))
		})
		.map(|(pt, _)| pt.chunk_log2)
		.min();

	let chunks_of = |content: usize, log2: u8| -> Vec<u32> {
		input
			.contents
			.get(content)
			.and_then(|c| c.chunks.get(&log2))
			.cloned()
			.unwrap_or_default()
	};
	let raw_of = |content: usize| input.contents.get(content).map_or(0, |c| c.raw);
	let packed_of =
		|content: usize, log2: u8| input.contents.get(content).map_or(0, |c| c.packed(log2));

	// The common pack: one entry per shared content, the components that start ticked first.
	let mut common_entries: Vec<(bool, Entry)> = Vec::new();
	let mut index_of: BTreeMap<usize, usize> = BTreeMap::new();
	if let Some(log2) = common_log2 {
		for (pt, _) in &known {
			for f in kept_of(pt, exclude) {
				if !users.contains_key(&f.content) {
					continue;
				}
				let on_by_default = component(&f.component).is_none_or(|c| c.default_on);
				let i = *index_of.entry(f.content).or_insert_with(|| {
					let n = common_entries.len() + 1;
					let stored = format!("C{n:07}");
					common_entries.push((
						on_by_default,
						Entry {
							short_len: stored.len(),
							stored,
							name: f.name.clone(),
							dest: Vec::new(),
							raw: raw_of(f.content),
							packed: packed_of(f.content, log2),
							targets: Vec::new(),
							components: Vec::new(),
							volume: 1,
							long_len: 0,
							chunks: chunks_of(f.content, log2),
							content: f.content,
						},
					));
					n - 1
				});
				let e = &mut common_entries[i].1;
				e.dest.push(EntryDest {
					target: pt.target.clone(),
					path: f.name.clone(),
				});
				if !e.targets.contains(&pt.target) {
					e.targets.push(pt.target.clone());
				}
				if !e.components.contains(&f.component) {
					e.components.push(f.component.clone());
				}
			}
		}
	}
	// Components that start unticked go last, so a person who leaves them off never needs the
	// later disks. The names keep the order they were first met in.
	common_entries.sort_by_key(|(on, _)| !*on);
	let mut common = common_entries
		.into_iter()
		.map(|(_, e)| e)
		.collect::<Vec<_>>();
	for (i, e) in common.iter_mut().enumerate() {
		e.stored = format!("C{:07}", i + 1);
	}
	let mut common_pack = common_log2.map(|log2| Pack {
		entries: common,
		log2,
	});

	// Each target's own pack: the compiled project, then what is not shared.
	let mut own_packs: Vec<(String, Pack)> = Vec::new();
	for (pt, _) in &known {
		let mut entries = Vec::new();
		if let Some(c) = input.contents.get(pt.project) {
			entries.push(Entry {
				stored: "SETUP.PRJ".into(),
				name: "SETUP.PRJ".into(),
				dest: Vec::new(),
				raw: c.raw,
				packed: packed_of(pt.project, pt.chunk_log2),
				targets: vec![pt.target.clone()],
				components: Vec::new(),
				volume: 1,
				short_len: "SETUP.PRJ".len(),
				long_len: 0,
				chunks: chunks_of(pt.project, pt.chunk_log2),
				content: pt.project,
			});
		}
		for f in kept_of(pt, exclude) {
			if users.contains_key(&f.content) {
				continue;
			}
			entries.push(Entry {
				stored: f.stored.clone(),
				name: f.name.clone(),
				dest: vec![EntryDest {
					target: pt.target.clone(),
					path: f.name.clone(),
				}],
				raw: raw_of(f.content),
				packed: packed_of(f.content, pt.chunk_log2),
				targets: vec![pt.target.clone()],
				components: vec![f.component.clone()],
				volume: 1,
				short_len: f.stored.len(),
				long_len: f.long.len(),
				chunks: Vec::new(),
				content: f.content,
			});
		}
		own_packs.push((
			pt.target.clone(),
			Pack {
				entries,
				log2: pt.chunk_log2,
			},
		));
	}

	// What the 4 KiB window of Windows 3.x costs against 32 KiB for the common pack.
	let mut win16_cost = 0;
	if let (Some(pack), Some(CHUNK_4K)) = (&common_pack, common_log2) {
		let at32: u64 = pack
			.entries
			.iter()
			.map(|e| packed_of(e.content, CHUNK_32K))
			.sum();
		win16_cost = pack
			.entries
			.iter()
			.map(|e| e.packed)
			.sum::<u64>()
			.saturating_sub(at32);
	}

	// The readme, autorun and loose files.
	let readme_text;
	let readme_bytes;
	let mut readme_generated = true;
	match &input.readme {
		Some(r) if r.bytes.is_some() => {
			readme_generated = false;
			readme_text = r.text.clone().unwrap_or_default();
			readme_bytes = r.bytes.unwrap_or(0);
		}
		other => {
			if let Some(r) = other {
				warnings.push(MediaWarning::error(
					Code::FileMissing,
					r.source.clone(),
					format!(
						"the README file {} is not there, so the generated text is counted",
						r.source
					),
				));
			}
			let list: Vec<(String, String)> = known
				.iter()
				.map(|(pt, dir)| (pt.flavour.clone(), (*dir).to_owned()))
				.collect();
			readme_text = generated_readme(&input.product, input.version.as_deref(), &list);
			readme_bytes = readme_text.len() as u64;
		}
	}
	let autorun_text = match (&info.autorun, info.kind) {
		(Some(a), MediaKind::Cdrom) => {
			known
				.iter()
				.find(|(pt, _)| &pt.target == a)
				.map(|(_, dir)| {
					let exe = if dir.is_empty() {
						"SETUP.EXE".to_owned()
					} else {
						format!("{dir}\\SETUP.EXE")
					};
					format!("[autorun]\r\nopen={exe}\r\nicon={exe},0\r\n")
				})
		}
		_ => None,
	};

	// Disk 1: folders, runtimes, own packs, the readme, autorun, loose files, then the common pack.
	let node = |name: &str, role: EntryRole, raw: u64| DiskEntry {
		name: name.to_owned(),
		role,
		raw,
		on_disk: round_up(raw, cluster),
		targets: Vec::new(),
		component: None,
		pack: None,
		entries: Vec::new(),
		children: Vec::new(),
	};
	let pack_entries = |pack: &Pack| -> Vec<PackEntryPlan> {
		pack.entries
			.iter()
			.map(|e| PackEntryPlan {
				stored: e.stored.clone(),
				name: e.name.clone(),
				dest: e.dest.clone(),
				raw: e.raw,
				packed: e.packed,
				targets: e.targets.clone(),
				component: e.components.first().cloned().unwrap_or_default(),
			})
			.collect()
	};
	let mut root: Vec<DiskEntry> = Vec::new();
	let mut folders: Vec<(String, usize)> = Vec::new();
	for (pt, dir) in &known {
		let setup_bytes = match &pt.setup {
			SetupExe::Found { bytes, .. } => *bytes,
			SetupExe::Budget(b) => *b,
		};
		let pack = own_packs
			.iter()
			.find(|(t, _)| t == &pt.target)
			.map(|(_, p)| p)
			.expect("an own pack for every target on the medium");
		let mut exe = node("SETUP.EXE", EntryRole::Setup, setup_bytes);
		exe.targets = vec![pt.target.clone()];
		let mut lpk = node("SETUP.LPK", EntryRole::OwnPack, pack.single_len());
		lpk.targets = vec![pt.target.clone()];
		lpk.pack = Some(PackSummary {
			which: PackWhich::Own,
			chunk: 1 << pack.log2,
			set_id: None,
		});
		lpk.entries = pack_entries(pack);
		if dir.is_empty() {
			root.push(exe);
			root.push(lpk);
		} else {
			let at = match folders.iter().find(|(d, _)| d.eq_ignore_ascii_case(dir)) {
				Some((_, i)) => *i,
				None => {
					let mut folder = node(dir, EntryRole::Folder, u64::from(cluster));
					folder.on_disk = u64::from(cluster);
					root.push(folder);
					folders.push(((*dir).to_owned(), root.len() - 1));
					root.len() - 1
				}
			};
			root[at].targets.push(pt.target.clone());
			root[at].children.push(exe);
			root[at].children.push(lpk);
		}
	}
	let mut readme_node = node("README.TXT", EntryRole::Readme, readme_bytes);
	readme_node.targets = known.iter().map(|(pt, _)| pt.target.clone()).collect();
	root.push(readme_node);
	if let Some(text) = &autorun_text {
		root.push(node("AUTORUN.INF", EntryRole::Autorun, text.len() as u64));
	}
	for x in &input.extras {
		match x.bytes {
			Some(bytes) => root.push(node(&x.name, EntryRole::Extra, bytes)),
			None => warnings.push(MediaWarning::error(
				Code::FileMissing,
				x.source.clone(),
				format!(
					"the extra file {} is not there, so it is not counted",
					x.source
				),
			)),
		}
	}
	fn disk_bytes(entries: &[DiskEntry]) -> u64 {
		entries
			.iter()
			.map(|e| e.on_disk + disk_bytes(&e.children))
			.sum()
	}
	let first_used = disk_bytes(&root);

	// The common pack, in one volume or spread over several.
	let mut volumes: Vec<VolumePlan> = Vec::new();
	let mut extra_roots: Vec<Vec<DiskEntry>> = Vec::new();
	let mut spanned = false;
	let mut common_first = 0u64;
	let mut over = first_used > capacity;
	if let Some(pack) = common_pack.as_mut() {
		let single = pack.single_len();
		let first_room =
			capacity.saturating_sub(first_used) / u64::from(cluster) * u64::from(cluster);
		let lens: Vec<u64> = if info.overflow == Overflow::Span && single > first_room {
			let caps = [
				first_room,
				capacity / u64::from(cluster) * u64::from(cluster),
			];
			match span_layout(pack, &caps) {
				Some(layout) => layout.volumes,
				None => {
					over = true;
					vec![single]
				}
			}
		} else {
			vec![single]
		};
		spanned = lens.len() > 1;
		for (i, len) in lens.iter().enumerate() {
			let name = if i == 0 {
				"COMMON.LPK".to_owned()
			} else {
				format!("COMMON.L{:02}", i + 1)
			};
			let mut n = node(&name, EntryRole::CommonPack, *len);
			n.targets = known.iter().map(|(pt, _)| pt.target.clone()).collect();
			n.pack = Some(PackSummary {
				which: PackWhich::Common,
				chunk: 1 << pack.log2,
				set_id: None,
			});
			if i == 0 {
				n.entries = pack_entries(pack);
				common_first = n.on_disk;
				root.push(n);
			} else {
				extra_roots.push(vec![n]);
			}
		}
	}
	let serial = match check_serial(&info.serial) {
		Ok(Serial::Fixed(n)) => format_serial(n),
		_ => match input.version.as_deref().and_then(auto_serial) {
			Some(n) => format_serial(n),
			None => {
				warnings.push(MediaWarning::warning(
					Code::Label,
					"serial",
					"the project has no version that fits a serial (major and patch up to 15, minor up to 255), so `auto` is the fixed serial the floppy writer has always used; set the version to follow it",
				));
				format_serial(LEGACY_SERIAL)
			}
		},
	};
	let used_first = disk_bytes(&root);
	over |= used_first > capacity;
	let mut largest: Vec<(String, u64)> = Vec::new();
	fn walk(entries: &[DiskEntry], prefix: &str, out: &mut Vec<(String, u64)>) {
		for e in entries {
			if e.role == EntryRole::Folder {
				walk(&e.children, &format!("{prefix}{}\\", e.name), out);
			} else {
				out.push((format!("{prefix}{}", e.name), e.on_disk));
			}
		}
	}
	walk(&root, "", &mut largest);
	largest.sort_by_key(|a| std::cmp::Reverse(a.1));
	largest.truncate(3);

	let common_total = common_first
		+ extra_roots
			.iter()
			.map(|r| r.iter().map(|e| e.on_disk).sum::<u64>())
			.sum::<u64>();
	let total_used = used_first + extra_roots.iter().flatten().map(|e| e.on_disk).sum::<u64>();
	volumes.push(VolumePlan {
		number: 1,
		label: info.label.clone(),
		serial: Some(serial.clone()),
		capacity,
		used: used_first,
		free: capacity.saturating_sub(used_first),
		common: if spanned { common_first } else { common_total },
		root,
	});
	for (i, r) in extra_roots.into_iter().enumerate() {
		let used = r.iter().map(|e| e.on_disk).sum::<u64>();
		volumes.push(VolumePlan {
			number: i as u32 + 2,
			label: format!("{} {}", info.label, i + 2),
			serial: None,
			capacity,
			used,
			free: capacity.saturating_sub(used),
			common: used,
			root: r,
		});
	}
	let last_free = volumes.last().map_or(capacity, |v| v.free);
	Built {
		volumes,
		targets: target_plans,
		own_packs,
		common: common_pack,
		used: total_used,
		capacity,
		cluster,
		over,
		largest,
		spanned,
		win16_cost,
		readme: ReadmePlan {
			generated: readme_generated,
			text: readme_text,
		},
		autorun_text,
		warnings,
		last_free,
	}
}

/// Whether a build leaves the medium usable: it fits and keeps its reserve.
fn fits(b: &Built, reserve: u64) -> bool {
	!b.over && b.last_free >= reserve
}

/// Plans one medium: the disks and what is on them, how big every component and file is, what
/// each component's switch would change and what is wrong.
pub fn plan(input: &PlanInput) -> MediaPlan {
	use MediaWarningCode as Code;
	let info = &input.info;
	let exclude = effective_exclude(input, info);
	let mut built = build(input, info, &exclude, true);
	let (capacity, cluster) = (built.capacity, built.cluster);
	let mut warnings = validate(info);
	warnings.append(&mut built.warnings);

	// What the medium would need if nothing were shared.
	let unshared = build(input, info, &exclude, false);
	let without_sharing = unshared.used;

	// Sizes of every component as if it were on the medium, then what each switch changes.
	let none = BTreeSet::new();
	let full = build(input, info, &none, true);
	let current = &built;
	let mut components = Vec::new();
	for c in &input.components {
		let on_targets: Vec<&MediaTargetPlan> = full
			.targets
			.iter()
			.filter(|t| {
				t.on_medium && (c.targets.is_empty() || c.targets.iter().any(|x| x == &t.target))
			})
			.collect();
		if on_targets.is_empty() {
			continue;
		}
		let mut raw = 0;
		let mut packed = 0;
		let mut pack = PackWhich::Own;
		let mut targets: Vec<String> = Vec::new();
		let mut add = |e: &Entry, which: PackWhich| {
			if e.components.first() == Some(&c.id) {
				raw += e.raw;
				packed += e.packed;
				if which == PackWhich::Common {
					pack = PackWhich::Common;
				}
				for t in &e.targets {
					if !targets.contains(t) {
						targets.push(t.clone());
					}
				}
			}
		};
		for (_, p) in &full.own_packs {
			for e in &p.entries {
				add(e, PackWhich::Own);
			}
		}
		if let Some(p) = &full.common {
			for e in &p.entries {
				add(e, PackWhich::Common);
			}
		}
		// A component with no files still applies to its targets.
		if targets.is_empty() {
			targets = on_targets.iter().map(|t| t.target.clone()).collect();
		}
		let on_medium = !exclude.contains(&c.id);
		// The last disk any of its files is on; its own files are always on the first.
		let volume = if on_medium {
			current
				.common
				.as_ref()
				.and_then(|p| {
					p.entries
						.iter()
						.filter(|e| e.components.first() == Some(&c.id))
						.map(|e| e.volume)
						.max()
				})
				.unwrap_or(1)
		} else {
			0
		};
		let (delta, fit) = if c.required {
			(0, fits(current, info.reserve))
		} else {
			let mut flipped = exclude.clone();
			if on_medium {
				flipped.insert(c.id.clone());
			} else {
				flipped.remove(&c.id);
			}
			let other = build(input, info, &flipped, true);
			(
				current.used as i64 - other.used as i64,
				fits(&other, info.reserve),
			)
		};
		components.push(ComponentSize {
			id: c.id.clone(),
			name: c.name.clone(),
			required: c.required,
			default_on: c.default_on,
			on_medium,
			raw,
			packed,
			pack,
			targets,
			volume,
			delta_if_toggled: delta,
			fits_if_toggled: fit,
		});
	}

	// The per-file table: every stored entry once.
	let mut files = Vec::new();
	let entry_files = |entries: &[Entry], which: PackWhich, out: &mut Vec<FileSize>| {
		for e in entries {
			if e.stored == "SETUP.PRJ" {
				continue;
			}
			out.push(FileSize {
				path: e.name.clone(),
				component: e.components.first().cloned().unwrap_or_default(),
				raw: e.raw,
				packed: e.packed,
				pack: which,
				targets: e.targets.clone(),
				volume: e.volume,
			});
		}
	};
	for (_, p) in &current.own_packs {
		entry_files(&p.entries, PackWhich::Own, &mut files);
	}
	if let Some(p) = &current.common {
		entry_files(&p.entries, PackWhich::Common, &mut files);
	}

	// The set id ties each target's project to the common pack; it is a checksum the build
	// writes, so the plan leaves it out.
	let used = current.used;
	let free = current.last_free;
	let reserve = info.reserve;

	if current.over {
		let over_by = if current.volumes.len() == 1 {
			current.volumes[0].used.saturating_sub(capacity)
		} else {
			current
				.volumes
				.iter()
				.map(|v| v.used.saturating_sub(capacity))
				.sum()
		};
		let largest = current
			.largest
			.iter()
			.map(|(n, b)| format!("{n} ({b} bytes)"))
			.collect::<Vec<_>>()
			.join(", ");
		warnings.push(MediaWarning::error(
			Code::DoesNotFit,
			info.id.clone(),
			format!(
				"the files are {over_by} bytes more than the disk holds ({} bytes used of {capacity}); the largest are {largest}",
				current.volumes.iter().map(|v| v.used).max().unwrap_or(0)
			),
		));
	} else if current.last_free < reserve {
		warnings.push(MediaWarning::error(
			Code::BelowReserve,
			info.id.clone(),
			format!(
				"{free} bytes would be free and the reserve is {reserve}, which is {} short",
				reserve - free
			),
		));
	}
	for c in &components {
		if c.on_medium && c.volume > 1 && (c.default_on || c.required) {
			warnings.push(MediaWarning::warning(
				Code::DefaultOnLaterDisk,
				c.id.clone(),
				format!(
					"{} starts ticked and is on disk {}, so everyone is asked for that disk",
					c.name, c.volume
				),
			));
		}
	}
	if current.win16_cost > 0 {
		warnings.push(MediaWarning::warning(
			Code::Win16Window,
			"COMMON.LPK",
			format!(
				"COMMON.LPK uses 4 KiB chunks because Windows 3.x reads it; that costs {} bytes against 32 KiB",
				current.win16_cost
			),
		));
	}
	if current.spanned {
		warnings.push(MediaWarning::warning(
			Code::RuntimeLacks,
			info.id.clone(),
			"this medium continues on more than one disk, and no SETUP.EXE yet asks for the next disk",
		));
	}
	for pt in &input.targets {
		if !info.targets.iter().any(|t| t.target == pt.target) {
			continue;
		}
		if let Some(why) = &pt.problem {
			warnings.push(MediaWarning::error(
				Code::RuntimeEstimated,
				pt.target.clone(),
				format!(
					"{} cannot be compiled, so its files are not counted: {why}",
					pt.target
				),
			));
		} else if let SetupExe::Budget(b) = pt.setup {
			warnings.push(MediaWarning::warning(
				Code::RuntimeEstimated,
				pt.target.clone(),
				format!(
					"no SETUP.EXE was found for {}, so {b} bytes are budgeted for it",
					pt.target
				),
			));
		}
	}

	let (fit, fit_because) = MediaFit::of(&warnings);
	MediaPlan {
		media_id: info.id.clone(),
		kind: info.kind,
		label: info.label.clone(),
		serial: current
			.volumes
			.first()
			.and_then(|v| v.serial.clone())
			.unwrap_or_default(),
		capacity,
		cluster,
		used,
		free,
		reserve,
		without_sharing,
		volumes: current.volumes.clone(),
		targets: current.targets.clone(),
		components,
		files,
		warnings,
		fit,
		fit_because,
		readme: current.readme.clone(),
		autorun_text: current.autorun_text.clone(),
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::types::MediaTarget;
	use crate::warning::MediaSeverity;

	/// A file whose chunks are the given sizes at both windows, and whose raw size is their sum
	/// less the headers.
	fn content(chunks4: &[u32], chunks32: &[u32]) -> Content {
		let raw = chunks32
			.iter()
			.map(|&c| u64::from(c) - CHUNK_HEADER_LEN as u64)
			.sum();
		let mut map = BTreeMap::new();
		map.insert(CHUNK_4K, chunks4.to_vec());
		map.insert(CHUNK_32K, chunks32.to_vec());
		Content { raw, chunks: map }
	}

	fn file(component: &str, stored: &str, content: usize) -> PlanFile {
		PlanFile {
			component: component.into(),
			stored: stored.into(),
			long: String::new(),
			name: stored.into(),
			content,
		}
	}

	fn target(id: &str, flavour: &str, log2: u8, files: Vec<PlanFile>) -> PlanTarget {
		PlanTarget {
			target: id.into(),
			flavour: flavour.into(),
			chunk_log2: log2,
			setup: SetupExe::Found {
				bytes: 100_000,
				path: format!("/rt/{id}/SETUP.EXE"),
			},
			project: 0,
			files,
			problem: None,
		}
	}

	fn component(id: &str, required: bool, default_on: bool) -> PlanComponent {
		PlanComponent {
			id: id.into(),
			name: id.to_uppercase(),
			required,
			default_on,
			targets: vec![],
		}
	}

	fn info(targets: &[(&str, &str)]) -> MediaInfo {
		MediaInfo {
			id: "floppy".into(),
			kind: MediaKind::Floppy1440,
			label: "TEST".into(),
			serial: "auto".into(),
			common: CommonMode::Auto,
			exclude: vec![],
			overflow: Overflow::Error,
			reserve: 16 * 1024,
			readme: None,
			extra: vec![],
			autorun: None,
			targets: targets
				.iter()
				.map(|(t, d)| MediaTarget {
					target: (*t).into(),
					dir: (*d).into(),
				})
				.collect(),
		}
	}

	/// DOS and Windows 3.x targets that both install `dict` (a shared content), each with its own `app`.
	fn two_targets() -> PlanInput {
		let contents = vec![
			content(&[112], &[112]),               // 0: SETUP.PRJ
			content(&[5012], &[5012]),             // 1: dos app
			content(&[6012], &[6012]),             // 2: win16 app
			content(&[40_012, 40_012], &[78_000]), // 3: dict, shared
		];
		PlanInput {
			info: info(&[("dos-x86", ""), ("win16-x86", "WIN31")]),
			version: Some("0.1.0".into()),
			product: "Test".into(),
			targets: vec![
				target(
					"dos-x86",
					"DOS",
					CHUNK_32K,
					vec![file("app", "APP.EXE", 1), file("dict", "EN.DIC", 3)],
				),
				target(
					"win16-x86",
					"Windows 3.1",
					CHUNK_4K,
					vec![file("app", "APP16.EXE", 2), file("dict", "EN.DIC", 3)],
				),
			],
			components: vec![component("app", true, true), component("dict", false, true)],
			contents,
			readme: None,
			extras: vec![],
		}
	}

	fn codes(p: &MediaPlan) -> Vec<MediaWarningCode> {
		p.warnings.iter().map(|w| w.code).collect()
	}

	#[test]
	fn a_pack_is_the_header_the_directory_the_chunks_and_the_footer() {
		let mut input = two_targets();
		input.info.common = CommonMode::None;
		let p = plan(&input);
		let dos = &p.volumes[0].root[0];
		assert_eq!(dos.name, "SETUP.EXE");
		let lpk = &p.volumes[0].root[1];
		assert_eq!(lpk.name, "SETUP.LPK");
		let want = 48 + (26 + 9) + (26 + 7) + (26 + 6) + 112 + 5012 + 78_000 + 32;
		assert_eq!(lpk.raw, want);
		assert_eq!(lpk.on_disk, want.div_ceil(512) * 512);
		assert_eq!(lpk.entries.len(), 3);
		assert!(p.volumes[0].root.iter().all(|e| e.name != "COMMON.LPK"));
		assert_eq!(p.without_sharing, p.used);
	}

	#[test]
	fn a_file_two_targets_install_is_stored_once_at_the_smaller_window() {
		let p = plan(&two_targets());
		let root = &p.volumes[0].root;
		let common = root.iter().find(|e| e.name == "COMMON.LPK").unwrap();
		// One entry named C0000001, in 4 KiB chunks because Windows 3.x reads it.
		assert_eq!(common.entries.len(), 1);
		assert_eq!(common.entries[0].stored, "C0000001");
		assert_eq!(common.entries[0].packed, 80_024);
		assert_eq!(common.entries[0].targets, vec!["dos-x86", "win16-x86"]);
		assert_eq!(common.pack.as_ref().unwrap().chunk, 4096);
		assert_eq!(common.raw, 48 + (26 + 8) + 80_024 + 32);
		// Neither own pack holds the dictionary now.
		let dos = root.iter().find(|e| e.name == "SETUP.LPK").unwrap();
		assert_eq!(dos.entries.len(), 2);
		let win16 = &root.iter().find(|e| e.name == "WIN31").unwrap().children[1];
		assert_eq!(win16.entries.len(), 2);
		assert!(p.without_sharing > p.used);
		// 4 KiB chunks cost 80,024 less 78,000.
		let w = p
			.warnings
			.iter()
			.find(|w| w.code == MediaWarningCode::Win16Window)
			.unwrap();
		assert!(w.message.contains("2024 bytes"), "{}", w.message);
		let dict = p.components.iter().find(|c| c.id == "dict").unwrap();
		assert_eq!(dict.pack, PackWhich::Common);
		assert_eq!(
			dict.raw,
			p.files
				.iter()
				.find(|f| f.pack == PackWhich::Common)
				.unwrap()
				.raw
		);
	}

	#[test]
	fn the_folder_takes_a_cluster_and_the_size_is_in_whole_clusters() {
		let p = plan(&two_targets());
		let folder = p.volumes[0]
			.root
			.iter()
			.find(|e| e.name == "WIN31")
			.unwrap();
		assert_eq!(folder.role, EntryRole::Folder);
		assert_eq!(folder.on_disk, 512);
		let sum: u64 = p.volumes[0]
			.root
			.iter()
			.map(|e| e.on_disk + e.children.iter().map(|c| c.on_disk).sum::<u64>())
			.sum();
		assert_eq!(p.used, sum);
		assert!(p.used.is_multiple_of(512));
		assert_eq!(p.free, FLOPPY_CAPACITY - p.used);
		assert_eq!(p.capacity, FLOPPY_CAPACITY);
		assert_eq!(p.cluster, 512);
	}

	#[test]
	fn the_switch_of_a_component_says_what_it_frees() {
		let mut input = two_targets();
		input.info.exclude = vec![];
		let on = plan(&input);
		let dict = on.components.iter().find(|c| c.id == "dict").unwrap();
		assert!(dict.on_medium && dict.delta_if_toggled > 0);
		assert!(dict.fits_if_toggled);
		let mut off_input = two_targets();
		off_input.info.exclude = vec!["dict".into()];
		let off = plan(&off_input);
		let dict_off = off.components.iter().find(|c| c.id == "dict").unwrap();
		assert!(!dict_off.on_medium);
		assert_eq!(dict_off.volume, 0);
		assert_eq!(dict_off.delta_if_toggled, -dict.delta_if_toggled);
		assert_eq!(on.used - off.used, dict.delta_if_toggled as u64);
		assert!(!off.volumes[0].root.iter().any(|e| e.name == "COMMON.LPK"));
		// A required component stays on whatever `exclude` says.
		let mut req = two_targets();
		req.info.exclude = vec!["app".into()];
		let kept = plan(&req);
		let app = kept.components.iter().find(|c| c.id == "app").unwrap();
		assert!(app.on_medium);
		assert_eq!(app.delta_if_toggled, 0);
		assert_eq!(kept.used, on.used);
	}

	#[test]
	fn a_medium_that_is_too_full_does_not_fit_and_names_the_largest_files() {
		let mut input = two_targets();
		input.contents[3] = content(&[32_780; 60], &[32_780; 60]);
		let p = plan(&input);
		assert!(codes(&p).contains(&MediaWarningCode::DoesNotFit));
		let w = p
			.warnings
			.iter()
			.find(|w| w.code == MediaWarningCode::DoesNotFit)
			.unwrap();
		assert_eq!(w.severity, MediaSeverity::Error);
		assert!(w.message.contains("COMMON.LPK"), "{}", w.message);
		assert!(p.volumes.len() == 1);
	}

	#[test]
	fn the_fit_is_the_planners_not_a_guess_from_severities() {
		let mut input = two_targets();
		let p = plan(&input);
		assert_eq!(p.fit, MediaFit::Fits);
		assert!(p.fit_because.is_empty());

		// Under the reserve is tight, though the warning is an error.
		input.info.reserve = p.free + 1;
		let tight = plan(&input);
		assert_eq!(tight.fit, MediaFit::Tight);
		assert_eq!(tight.fit_because, vec![MediaWarningCode::BelowReserve]);

		// Over the disk does not fit.
		let mut big = two_targets();
		big.contents[3] = content(&[32_780; 60], &[32_780; 60]);
		let over = plan(&big);
		assert_eq!(over.fit, MediaFit::DoesNotFit);

		// A program that is not built cannot be planned, even with free space showing, and even
		// when the rest is over the disk.
		let mut missing = two_targets();
		missing.targets[1].problem = Some("component `app`: no file matches `dist/x`".into());
		let cannot = plan(&missing);
		assert!(cannot.free > 0);
		assert_eq!(cannot.fit, MediaFit::CannotPlan);
		assert_eq!(cannot.fit_because, vec![MediaWarningCode::RuntimeEstimated]);
		big.targets[1].problem = Some("no file matches".into());
		assert_eq!(plan(&big).fit, MediaFit::CannotPlan);
	}

	#[test]
	fn a_medium_that_leaves_less_than_the_reserve_says_so() {
		let mut input = two_targets();
		input.contents[3] = content(&[32_780; 35], &[32_780; 35]);
		let free = plan(&input).free;
		input.info.reserve = free + 1;
		let p = plan(&input);
		assert!(!codes(&p).contains(&MediaWarningCode::DoesNotFit));
		assert!(codes(&p).contains(&MediaWarningCode::BelowReserve));
		input.info.reserve = free;
		assert!(!codes(&plan(&input)).contains(&MediaWarningCode::BelowReserve));
	}

	#[test]
	fn a_spanning_medium_continues_the_common_pack_on_a_second_disk() {
		let mut input = two_targets();
		input.contents[3] = content(&[32_780; 60], &[32_780; 60]);
		input.info.overflow = Overflow::Span;
		input.info.reserve = 0;
		let p = plan(&input);
		assert_eq!(p.volumes.len(), 2, "{:?}", codes(&p));
		assert!(!codes(&p).contains(&MediaWarningCode::DoesNotFit));
		assert!(codes(&p).contains(&MediaWarningCode::RuntimeLacks));
		assert_eq!(p.volumes[1].number, 2);
		assert_eq!(p.volumes[1].root[0].name, "COMMON.L02");
		assert!(p.volumes[0].used <= FLOPPY_CAPACITY);
		assert!(p.volumes[1].used <= FLOPPY_CAPACITY);
		assert_eq!(p.used, p.volumes[0].used + p.volumes[1].used);
		assert_eq!(p.free, p.volumes[1].free);
		// The dictionary starts ticked, so its disk 2 is a warning.
		let dict = p.components.iter().find(|c| c.id == "dict").unwrap();
		assert_eq!(dict.volume, 2);
		assert!(codes(&p).contains(&MediaWarningCode::DefaultOnLaterDisk));
		// The directory entry is on disk 2 only when it ends there; unticked components go last.
		input.components[1].default_on = false;
		let p = plan(&input);
		assert!(!codes(&p).contains(&MediaWarningCode::DefaultOnLaterDisk));
	}

	#[test]
	fn the_serial_follows_the_version() {
		assert_eq!(auto_serial("0.1.0"), Some(0x4c49_0010));
		assert_eq!(auto_serial("1.12.3"), Some(0x4c49_10c3));
		assert_eq!(auto_serial("v2.0.0-rc.2"), Some(0x4c49_2000));
		assert_eq!(auto_serial("16.0.0"), None);
		assert_eq!(auto_serial("1.256.0"), None);
		assert_eq!(auto_serial("1.0.16"), None);
		assert_eq!(auto_serial("one"), None);
		assert_eq!(auto_serial("1.2"), None);
		let p = plan(&two_targets());
		assert_eq!(p.serial, "4C49-0010");
		let mut fixed = two_targets();
		fixed.info.serial = "dead-beef".into();
		assert_eq!(plan(&fixed).serial, "DEAD-BEEF");
		let mut unknown = two_targets();
		unknown.version = None;
		let p = plan(&unknown);
		assert_eq!(p.serial, "4C49-5253");
		assert!(p.warnings.iter().any(|w| w.subject == "serial"));
	}

	#[test]
	fn a_missing_runtime_is_budgeted_and_said_so_and_an_unstaged_target_adds_nothing() {
		let mut input = two_targets();
		input.targets[0].setup = SetupExe::Budget(165_000);
		input.targets[1].problem = Some("component `app`: no file matches `dist/x`".into());
		let p = plan(&input);
		let dos = p.targets.iter().find(|t| t.target == "dos-x86").unwrap();
		assert!(dos.estimated && dos.runtime.is_none() && dos.setup_bytes == 165_000);
		let w16 = p.targets.iter().find(|t| t.target == "win16-x86").unwrap();
		assert!(!w16.estimated && w16.runtime.is_some());
		let estimated: Vec<_> = p
			.warnings
			.iter()
			.filter(|w| w.code == MediaWarningCode::RuntimeEstimated)
			.collect();
		assert_eq!(estimated.len(), 2);
		assert!(
			estimated
				.iter()
				.any(|w| w.severity == MediaSeverity::Warning
					&& w.subject == "dos-x86"
					&& w.message.contains("165000"))
		);
		assert!(estimated.iter().any(|w| w.severity == MediaSeverity::Error
			&& w.subject == "win16-x86"
			&& w.message.contains("not counted")));
		// With one target left staged, nothing is shared.
		assert!(!p.volumes[0].root.iter().any(|e| e.name == "COMMON.LPK"));
	}

	#[test]
	fn a_target_off_the_medium_is_listed_but_not_counted() {
		let mut input = two_targets();
		input.info.targets.truncate(1);
		let p = plan(&input);
		assert_eq!(p.targets.len(), 2);
		assert!(p.targets[0].on_medium && !p.targets[1].on_medium);
		assert!(!p.volumes[0].root.iter().any(|e| e.name == "WIN31"));
		input.info.targets.push(MediaTarget {
			target: "beos-ppc".into(),
			dir: "BEOS".into(),
		});
		let p = plan(&input);
		assert!(
			p.warnings
				.iter()
				.any(|w| w.code == MediaWarningCode::RuntimeLacks && w.subject == "beos-ppc")
		);
	}

	#[test]
	fn the_readme_is_generated_or_read_and_extra_files_are_counted() {
		let mut input = two_targets();
		let p = plan(&input);
		assert!(p.readme.generated);
		assert!(p.readme.text.starts_with("Test 0.1.0\r\n"));
		assert!(p.readme.text.contains("type SETUP at the prompt"));
		assert!(p.readme.text.contains("WIN31\\SETUP.EXE"));
		let readme = p.volumes[0]
			.root
			.iter()
			.find(|e| e.name == "README.TXT")
			.unwrap();
		assert_eq!(readme.raw, p.readme.text.len() as u64);
		input.readme = Some(ExtraFile {
			name: "README.TXT".into(),
			source: "media/README.TXT".into(),
			bytes: Some(1234),
			text: Some("mine".into()),
		});
		input.extras = vec![
			ExtraFile {
				name: "LICENCE.TXT".into(),
				source: "LICENCE.TXT".into(),
				bytes: Some(5000),
				text: None,
			},
			ExtraFile {
				name: "GONE.TXT".into(),
				source: "gone.txt".into(),
				bytes: None,
				text: None,
			},
		];
		let p = plan(&input);
		assert!(!p.readme.generated && p.readme.text == "mine");
		let root = &p.volumes[0].root;
		assert_eq!(
			root.iter().find(|e| e.name == "README.TXT").unwrap().raw,
			1234
		);
		assert_eq!(
			root.iter()
				.find(|e| e.name == "LICENCE.TXT")
				.unwrap()
				.on_disk,
			5120
		);
		assert!(root.iter().all(|e| e.name != "GONE.TXT"));
		let missing: Vec<_> = p
			.warnings
			.iter()
			.filter(|w| w.code == MediaWarningCode::FileMissing)
			.collect();
		assert_eq!(missing.len(), 1);
		assert_eq!(missing[0].subject, "gone.txt");
		input.readme.as_mut().unwrap().bytes = None;
		let p = plan(&input);
		assert!(p.readme.generated);
		assert_eq!(
			p.warnings
				.iter()
				.filter(|w| w.code == MediaWarningCode::FileMissing)
				.count(),
			2
		);
	}

	#[test]
	fn a_cd_has_its_own_geometry_and_an_autorun() {
		let mut input = two_targets();
		input.info.kind = MediaKind::Cdrom;
		input.info.autorun = Some("win16-x86".into());
		let p = plan(&input);
		assert_eq!(p.capacity, CD_CAPACITY);
		assert_eq!(p.cluster, 2048);
		assert!(p.used.is_multiple_of(2048));
		assert_eq!(
			p.autorun_text.as_deref(),
			Some("[autorun]\r\nopen=WIN31\\SETUP.EXE\r\nicon=WIN31\\SETUP.EXE,0\r\n")
		);
		assert!(p.volumes[0].root.iter().any(|e| e.name == "AUTORUN.INF"));
		input.info.autorun = Some("dos-x86".into());
		let p = plan(&input);
		assert!(p.autorun_text.unwrap().contains("open=SETUP.EXE"));
	}

	#[test]
	fn the_plan_is_valid_json_the_ui_reads() {
		let p = plan(&two_targets());
		let text = serde_json::to_string(&p).unwrap();
		let back: MediaPlan = serde_json::from_str(&text).unwrap();
		assert_eq!(back, p);
	}
}
