// Resource sets and the `.rsrc` section writer: a deterministic resource tree for a given RVA.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A [`ResourceSet`] is a sorted map from (type, id, language) to bytes; only integer types and
//! ids are used. [`ResourceSet::write`] lays out the section the way `cvtres` and `lld-link` do:
//! the root directory (types), one directory per type (ids), one per id (languages), then the
//! 16-byte data entries, then the data, each blob on an 8-byte boundary. Every directory's
//! `TimeDateStamp` and version are zero and the order is the map's, so the same set at the same
//! RVA is the same bytes.
//!
//! [`Stamp`] is the plan's set for a setup program: icon group 1 (setup), icon group 2
//! (uninstall), `VERSIONINFO` 1 and the manifest 1.

use std::collections::BTreeMap;

use crate::error::{Error, Result};
use crate::ico::{IconImage, IconSet};
use crate::manifest::{ExecutionLevel, Look, manifest_with_look};
use crate::version::{ExeIdentity, version_resource};

/// `RT_ICON`: one image of an icon.
pub const RT_ICON: u16 = 3;
/// `RT_GROUP_ICON`: the directory of an icon's images.
pub const RT_GROUP_ICON: u16 = 14;
/// `RT_VERSION`: the version block.
pub const RT_VERSION: u16 = 16;
/// `RT_MANIFEST`: the application manifest.
pub const RT_MANIFEST: u16 = 24;
/// US English, the language of every resource stamped.
pub const LANG_EN_US: u16 = 0x0409;

/// Icon group 1: the setup program's icon (Explorer, `AUTORUN.INF`, the install window).
pub const GROUP_SETUP: u16 = 1;
/// Icon group 2: the uninstaller's icon (`UNINST.EXE,1`, the uninstall window).
pub const GROUP_UNINSTALL: u16 = 2;

/// The most resources in one set.
pub const MAX_RESOURCES: usize = 4096;
/// The largest resource section written or read: far above any setup program's, and a bound on
/// what a hostile input can make the reader allocate.
pub const MAX_RSRC_LEN: usize = 16 * 1024 * 1024;
/// The budget for the default resource section (two icon groups of the default sizes, version
/// and manifest): 72 KiB. A test holds the bundled icons to it.
pub const DEFAULT_RSRC_BUDGET: usize = 72 * 1024;

const DIR_LEN: usize = 16;
const DIR_ENTRY_LEN: usize = 8;
const DATA_ENTRY_LEN: usize = 16;
const DATA_ALIGN: usize = 8;
/// The high bit of a directory entry's offset: the entry points at another directory.
pub(crate) const SUBDIR: u32 = 0x8000_0000;

/// type -> id -> [(language, data)], the shape of the section.
type Tree<'a> = BTreeMap<u16, BTreeMap<u16, Vec<(u16, &'a [u8])>>>;

/// (type, id, language).
pub type ResourceKey = (u16, u16, u16);

/// Resources by (type, id, language), in that order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct ResourceSet {
	entries: BTreeMap<ResourceKey, Vec<u8>>,
}

impl ResourceSet {
	pub fn new() -> ResourceSet {
		ResourceSet::default()
	}

	/// Adds or replaces one resource.
	pub fn insert(&mut self, kind: u16, id: u16, lang: u16, data: Vec<u8>) {
		self.entries.insert((kind, id, lang), data);
	}

	/// One resource's bytes.
	pub fn get(&self, kind: u16, id: u16, lang: u16) -> Option<&[u8]> {
		self.entries.get(&(kind, id, lang)).map(Vec::as_slice)
	}

	/// The first resource of `kind` and `id` in any language.
	pub fn get_any_lang(&self, kind: u16, id: u16) -> Option<&[u8]> {
		self.entries
			.range((kind, id, 0)..=(kind, id, u16::MAX))
			.next()
			.map(|(_, v)| v.as_slice())
	}

	/// Every resource, in order.
	pub fn iter(&self) -> impl Iterator<Item = (ResourceKey, &[u8])> {
		self.entries.iter().map(|(k, v)| (*k, v.as_slice()))
	}

	/// The ids of every resource of `kind`, ascending, once each.
	pub fn ids(&self, kind: u16) -> Vec<u16> {
		let mut ids: Vec<u16> = self
			.entries
			.range((kind, 0, 0)..=(kind, u16::MAX, u16::MAX))
			.map(|(k, _)| k.1)
			.collect();
		ids.dedup();
		ids
	}

	pub fn len(&self) -> usize {
		self.entries.len()
	}

	pub fn is_empty(&self) -> bool {
		self.entries.is_empty()
	}

	/// Adds an icon: one `RT_ICON` per image with ids from `first_icon_id`, and the
	/// `RT_GROUP_ICON` `group_id` listing them. Returns the next free icon id.
	pub fn add_icon_group(
		&mut self,
		group_id: u16,
		icon: &IconSet,
		first_icon_id: u16,
	) -> Result<u16> {
		if icon.images.is_empty() {
			return Err(Error::NoImages);
		}
		let mut next = first_icon_id;
		let mut ids = Vec::with_capacity(icon.images.len());
		for image in &icon.images {
			if next == 0 {
				return Err(Error::BadResourceSet("icon ids run past 65535"));
			}
			ids.push(next);
			self.insert(RT_ICON, next, LANG_EN_US, image.data.clone());
			next = next.wrapping_add(1);
		}
		self.insert(
			RT_GROUP_ICON,
			group_id,
			LANG_EN_US,
			group_icon(&icon.images, &ids)?,
		);
		Ok(next)
	}

	/// Writes the resource section for a section that will start at `rva`. The result is the
	/// section's data (its virtual size); the caller pads it to the file alignment.
	pub fn write(&self, rva: u32) -> Result<Vec<u8>> {
		if self.entries.len() > MAX_RESOURCES {
			return Err(Error::BadResourceSet("more than 4096 resources"));
		}
		// The tree: type -> id -> [(lang, data)].
		let mut tree: Tree<'_> = BTreeMap::new();
		for (&(t, i, l), d) in &self.entries {
			tree.entry(t)
				.or_default()
				.entry(i)
				.or_default()
				.push((l, d));
		}
		let root_len = DIR_LEN + DIR_ENTRY_LEN * tree.len();
		let type_len: usize = tree
			.values()
			.map(|ids| DIR_LEN + DIR_ENTRY_LEN * ids.len())
			.sum();
		let id_count: usize = tree.values().map(BTreeMap::len).sum();
		let lang_len = DIR_LEN * id_count + DIR_ENTRY_LEN * self.entries.len();
		let entries_at = root_len + type_len + lang_len;
		let data_at =
			(entries_at + DATA_ENTRY_LEN * self.entries.len()).next_multiple_of(DATA_ALIGN);

		let mut total = data_at;
		for d in self.entries.values() {
			total = total
				.checked_add(d.len().next_multiple_of(DATA_ALIGN))
				.filter(|&t| t <= MAX_RSRC_LEN)
				.ok_or(Error::BadResourceSet("the section would be over 16 MiB"))?;
		}
		if (rva as u64) + (total as u64) > u32::MAX as u64 {
			return Err(Error::BadResourceSet("the section would end past 4 GiB"));
		}

		let mut out = Vec::with_capacity(total);
		let dir = |out: &mut Vec<u8>, n: usize| {
			out.extend_from_slice(&[0; 14]);
			out.extend_from_slice(&(n as u16).to_le_bytes());
		};
		let entry = |out: &mut Vec<u8>, id: u16, target: u32| {
			out.extend_from_slice(&u32::from(id).to_le_bytes());
			out.extend_from_slice(&target.to_le_bytes());
		};
		// Root.
		dir(&mut out, tree.len());
		let mut at = root_len;
		for (&t, ids) in &tree {
			entry(&mut out, t, SUBDIR | at as u32);
			at += DIR_LEN + DIR_ENTRY_LEN * ids.len();
		}
		// Types.
		let mut at = root_len + type_len;
		for ids in tree.values() {
			dir(&mut out, ids.len());
			for (&i, langs) in ids {
				entry(&mut out, i, SUBDIR | at as u32);
				at += DIR_LEN + DIR_ENTRY_LEN * langs.len();
			}
		}
		// Ids: one language directory each.
		let mut leaf = 0usize;
		for ids in tree.values() {
			for langs in ids.values() {
				dir(&mut out, langs.len());
				for &(l, _) in langs {
					entry(&mut out, l, (entries_at + DATA_ENTRY_LEN * leaf) as u32);
					leaf += 1;
				}
			}
		}
		// Data entries, then the data.
		let mut pos = data_at;
		for ids in tree.values() {
			for langs in ids.values() {
				for &(_, d) in langs {
					out.extend_from_slice(&(rva + pos as u32).to_le_bytes());
					out.extend_from_slice(&(d.len() as u32).to_le_bytes());
					out.extend_from_slice(&[0; 8]);
					pos += d.len().next_multiple_of(DATA_ALIGN);
				}
			}
		}
		out.resize(data_at, 0);
		for ids in tree.values() {
			for langs in ids.values() {
				for &(_, d) in langs {
					out.extend_from_slice(d);
					crate::bytes::pad_to(&mut out, DATA_ALIGN);
				}
			}
		}
		debug_assert_eq!(out.len(), total);
		Ok(out)
	}
}

/// An `RT_GROUP_ICON` resource: the icon directory with 14-byte entries that end in the
/// `RT_ICON` id instead of a file offset.
pub fn group_icon(images: &[IconImage], ids: &[u16]) -> Result<Vec<u8>> {
	if images.len() != ids.len() || images.is_empty() || images.len() > u16::MAX as usize {
		return Err(Error::BadResourceSet(
			"an icon group needs one id per image",
		));
	}
	let mut out = Vec::with_capacity(6 + 14 * images.len());
	out.extend_from_slice(&0u16.to_le_bytes());
	out.extend_from_slice(&1u16.to_le_bytes());
	out.extend_from_slice(&(images.len() as u16).to_le_bytes());
	for (image, &id) in images.iter().zip(ids) {
		out.push(IconImage::dir_byte(image.width));
		out.push(IconImage::dir_byte(image.height));
		out.push(image.colour_count());
		out.push(0);
		out.extend_from_slice(&1u16.to_le_bytes());
		out.extend_from_slice(&image.bit_count.to_le_bytes());
		let len = u32::try_from(image.data.len())
			.map_err(|_| Error::BadResourceSet("an icon image is over 4 GiB"))?;
		out.extend_from_slice(&len.to_le_bytes());
		out.extend_from_slice(&id.to_le_bytes());
	}
	Ok(out)
}

/// What a setup program is stamped with. Every part is optional; a missing one is left out of
/// the section (a missing icon group shows Windows' generic program icon).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Stamp {
	/// The Version tab's strings and the fixed version.
	pub identity: Option<ExeIdentity>,
	/// Icon group 1.
	pub setup_icon: Option<IconSet>,
	/// Icon group 2.
	pub uninstall_icon: Option<IconSet>,
	/// The manifest's execution level; `None` writes no manifest.
	pub manifest: Option<ExecutionLevel>,
	/// What the manifest asks of Windows for the look (common controls 6 and DPI awareness); the
	/// default asks for neither.
	pub look: Look,
}

impl Stamp {
	/// The resource set: icons numbered from 1 for group 1, then on for group 2; group ids 1 and
	/// 2; `VERSIONINFO` 1; manifest 1; all US English.
	pub fn resources(&self) -> Result<ResourceSet> {
		let mut set = ResourceSet::new();
		let mut next = 1;
		if let Some(icon) = &self.setup_icon {
			next = set.add_icon_group(GROUP_SETUP, icon, next)?;
		}
		if let Some(icon) = &self.uninstall_icon {
			set.add_icon_group(GROUP_UNINSTALL, icon, next)?;
		}
		if let Some(id) = &self.identity {
			set.insert(RT_VERSION, 1, LANG_EN_US, version_resource(id)?);
		}
		if let Some(level) = self.manifest {
			set.insert(
				RT_MANIFEST,
				1,
				LANG_EN_US,
				manifest_with_look(level, self.look),
			);
		}
		Ok(set)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::ico::tests::set;

	#[test]
	fn the_layout_is_directories_then_entries_then_aligned_data() {
		let mut s = ResourceSet::new();
		s.insert(RT_MANIFEST, 1, LANG_EN_US, vec![1, 2, 3]);
		s.insert(RT_ICON, 1, LANG_EN_US, vec![4; 9]);
		let out = s.write(0x25000).unwrap();
		// Root 16+16, two type dirs 2*(16+8), two lang dirs 2*(16+8), two entries 2*16 = 160.
		assert_eq!(out.len(), 160 + 16 + 8);
		// The first data entry (RT_ICON sorts first) points at data_at.
		assert_eq!(&out[128..132], &(0x25000u32 + 160).to_le_bytes());
		assert_eq!(&out[132..136], &9u32.to_le_bytes());
		assert_eq!(&out[160..169], &[4; 9]);
		assert_eq!(&out[144..148], &(0x25000u32 + 176).to_le_bytes());
	}

	#[test]
	fn the_stamp_numbers_icons_across_both_groups() {
		let stamp = Stamp {
			setup_icon: Some(set(&[(32, 4), (16, 4)])),
			uninstall_icon: Some(set(&[(32, 4)])),
			manifest: Some(ExecutionLevel::default()),
			look: Look::default(),
			identity: Some(ExeIdentity::default()),
		};
		let r = stamp.resources().unwrap();
		assert_eq!(r.ids(RT_ICON), vec![1, 2, 3]);
		assert_eq!(r.ids(RT_GROUP_ICON), vec![1, 2]);
		let g2 = r.get(RT_GROUP_ICON, 2, LANG_EN_US).unwrap();
		assert_eq!(&g2[18..20], &3u16.to_le_bytes());
		assert_eq!(r.len(), 7);
	}

	#[test]
	fn an_empty_group_is_refused() {
		let stamp = Stamp {
			setup_icon: Some(IconSet::default()),
			..Stamp::default()
		};
		assert_eq!(stamp.resources(), Err(Error::NoImages));
	}

	#[test]
	fn too_much_is_refused() {
		let mut s = ResourceSet::new();
		s.insert(RT_ICON, 1, 0, vec![0; MAX_RSRC_LEN]);
		assert!(s.write(0x1000).is_err());
		let mut s = ResourceSet::new();
		for i in 0..=MAX_RESOURCES as u16 {
			s.insert(RT_ICON, i, 0, Vec::new());
		}
		assert!(s.write(0x1000).is_err());
		let mut s = ResourceSet::new();
		s.insert(RT_ICON, 1, 0, vec![0; 64]);
		assert!(s.write(u32::MAX - 8).is_err());
	}
}
