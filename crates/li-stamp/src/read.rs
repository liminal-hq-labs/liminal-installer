// Readers: the resources of a PE file, icon groups back into icons, and version blocks into strings.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The tests read what the writer makes with these, and a preview (the Studio's "what
//! `SETUP.EXE` will show") reads a stamped file the same way. Each reader is bounded: a tree is
//! three levels deep, at most [`MAX_RESOURCES`] leaves and [`MAX_TREE_ENTRIES`] directory
//! entries in all, at most [`MAX_RSRC_LEN`] bytes of data, so a hostile file cannot make it loop
//! or allocate without limit.

use crate::bytes::{slice, u16_at, u32_at};
use crate::error::{Error, Result};
use crate::ico::{IconImage, IconSet, parse_image};
use crate::pe::inspect;
use crate::rsrc::{MAX_RESOURCES, MAX_RSRC_LEN, RT_GROUP_ICON, RT_ICON, ResourceSet, SUBDIR};
use crate::version::{FIXED_SIGNATURE, FixedVersion};

pub use crate::ne::{NeResource, resources as ne_resources};

/// The most directory entries read in one tree, at every level together.
pub const MAX_TREE_ENTRIES: usize = 65536;

/// The resource section's tree of a PE file, from its root directory to the section's end, or
/// `None` for a file with no resource directory.
fn resource_tree<'a>(exe: &'a [u8], info: &crate::pe::PeInfo) -> Result<Option<&'a [u8]>> {
	let (rva, len) = info.resource_directory();
	if (rva, len) == (0, 0) {
		return Ok(None);
	}
	let section =
		info.sections
			.iter()
			.find(|s| s.contains_rva(rva))
			.ok_or(Error::BadResourceTree(
				"the resource directory is in no section",
			))?;
	let start = rva - section.virtual_address;
	if start >= section.raw_size {
		return Err(Error::BadResourceTree(
			"the resource directory is outside its section's data",
		));
	}
	let base = section.raw_pointer as u64 + start as u64;
	slice(
		exe,
		base,
		(section.raw_size - start) as u64,
		"the resource section",
	)
	.map(Some)
}

/// Whether a PE file has an `RT_GROUP_ICON`, the icon Explorer and Installed apps show for
/// `file.exe,0`. Only the tree's root is read, so a file whose resources below it are named, which
/// [`pe_resources`] refuses, is read too.
pub fn pe_has_icon(exe: &[u8]) -> Result<bool> {
	let info = inspect(exe)?;
	// A 64-bit program is not looked into: what an install shows for one is the product's own icon.
	if info.plus {
		return Err(Error::Pe32Plus);
	}
	let Some(tree) = resource_tree(exe, &info)? else {
		return Ok(false);
	};
	let named = u16_at(tree, 12, "a resource directory")? as u64;
	let ids = u16_at(tree, 14, "a resource directory")? as u64;
	for n in named..named + ids {
		if u32_at(tree, 16 + 8 * n, "a resource directory entry")? == RT_GROUP_ICON as u32 {
			return Ok(true);
		}
	}
	Ok(false)
}

/// The resources of a PE file. A file with no resource directory gives an empty set. Named
/// types, ids or languages are refused: nothing this crate writes or reads uses them.
pub fn pe_resources(exe: &[u8]) -> Result<ResourceSet> {
	let info = inspect(exe)?;
	let mut set = ResourceSet::new();
	let Some(tree) = resource_tree(exe, &info)? else {
		return Ok(set);
	};
	let mut budget = Budget::default();
	for (kind, kind_at) in directory(tree, 0, true, &mut budget)? {
		for (id, id_at) in directory(tree, kind_at, true, &mut budget)? {
			for (lang, entry_at) in directory(tree, id_at, false, &mut budget)? {
				let data_rva = u32_at(tree, entry_at as u64, "a resource data entry")?;
				let data_len = u32_at(tree, entry_at as u64 + 4, "a resource data entry")?;
				let offset =
					info.rva_to_offset(data_rva, data_len)
						.ok_or(Error::BadResourceTree(
							"a resource's data is outside every section's data",
						))?;
				budget.leaves += 1;
				budget.bytes = budget.bytes.saturating_add(data_len as usize);
				if budget.leaves > MAX_RESOURCES || budget.bytes > MAX_RSRC_LEN {
					return Err(Error::BadResourceTree(
						"the tree holds more than this reader takes",
					));
				}
				let data = slice(exe, offset as u64, data_len as u64, "a resource's data")?;
				set.insert(kind, id, lang, data.to_vec());
			}
		}
	}
	Ok(set)
}

#[derive(Default)]
struct Budget {
	entries: usize,
	leaves: usize,
	bytes: usize,
}

/// The (id, offset) pairs of the directory at `at`; `subdir` says whether the entries must point
/// at further directories (true) or at data entries (false).
fn directory(tree: &[u8], at: u32, subdir: bool, budget: &mut Budget) -> Result<Vec<(u16, u32)>> {
	let at = at as u64;
	let named = u16_at(tree, at + 12, "a resource directory")? as u64;
	let ids = u16_at(tree, at + 14, "a resource directory")? as u64;
	if named != 0 {
		return Err(Error::BadResourceTree("named entries are not read"));
	}
	slice(tree, at + 16, 8 * ids, "a resource directory")?;
	budget.entries += ids as usize;
	if budget.entries > MAX_TREE_ENTRIES {
		return Err(Error::BadResourceTree("the tree has too many entries"));
	}
	let mut out = Vec::with_capacity(ids as usize);
	for n in 0..ids {
		let e = at + 16 + 8 * n;
		let name = u32_at(tree, e, "a resource directory entry")?;
		let target = u32_at(tree, e + 4, "a resource directory entry")?;
		if name > u16::MAX as u32 {
			return Err(Error::BadResourceTree("an id is over 65535 or named"));
		}
		if (target & SUBDIR != 0) != subdir {
			return Err(Error::BadResourceTree(
				"an entry points at the wrong kind of node",
			));
		}
		out.push((name as u16, target & !SUBDIR));
	}
	Ok(out)
}

/// The icon of the `RT_GROUP_ICON` `group_id` in `set`: each image the group lists, checked
/// against its entry. A preview can turn the result into an `.ico` with [`IconSet::to_ico`].
pub fn icon_group(set: &ResourceSet, group_id: u16) -> Result<IconSet> {
	let g = set
		.get_any_lang(RT_GROUP_ICON, group_id)
		.ok_or(Error::NoSuchResource {
			kind: "RT_GROUP_ICON",
			id: group_id,
		})?;
	if u16_at(g, 0, "an icon group")? != 0 || u16_at(g, 2, "an icon group")? != 1 {
		return Err(Error::BadResourceTree("an icon group's header is wrong"));
	}
	let count = u16_at(g, 4, "an icon group")? as u64;
	slice(g, 6, 14 * count, "an icon group")?;
	let mut images: Vec<IconImage> = Vec::with_capacity(count as usize);
	for index in 0..count as usize {
		let e = 6 + 14 * index as u64;
		let w = g[e as usize];
		let h = g[e as usize + 1];
		let bytes = u32_at(g, e + 8, "an icon group")?;
		let id = u16_at(g, e + 12, "an icon group")?;
		let data = set.get_any_lang(RT_ICON, id).ok_or(Error::NoSuchResource {
			kind: "RT_ICON",
			id,
		})?;
		if data.len() != bytes as usize {
			return Err(Error::BadImage {
				index,
				reason: "its group entry gives another length",
			});
		}
		let image = parse_image(data, index)?;
		if IconImage::dir_byte(image.width) != w || IconImage::dir_byte(image.height) != h {
			return Err(Error::BadImage {
				index,
				reason: "its group entry gives another size",
			});
		}
		images.push(image);
	}
	Ok(IconSet { images })
}

/// The fixed block of a version resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FixedInfo {
	pub file_version: FixedVersion,
	pub product_version: FixedVersion,
	pub flags_mask: u32,
	pub flags: u32,
	pub file_os: u32,
	pub file_type: u32,
	pub file_subtype: u32,
}

/// A version resource, read.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct VersionInfo {
	pub fixed: Option<FixedInfo>,
	/// (table key such as `040904B0`, string key, value), in order.
	pub strings: Vec<(String, String, String)>,
	/// (language, code page) pairs of `VarFileInfo\Translation`.
	pub translations: Vec<(u16, u16)>,
}

impl VersionInfo {
	/// The first string named `key` in any table.
	pub fn string(&self, key: &str) -> Option<&str> {
		self.strings
			.iter()
			.find(|s| s.1 == key)
			.map(|s| s.2.as_str())
	}
}

struct Node<'a> {
	key: String,
	value: &'a [u8],
	value_len: u16,
	text: bool,
	children: &'a [u8],
}

/// Reads one node at the start of `data`; returns it and its length.
fn node(data: &[u8]) -> Result<(Node<'_>, usize)> {
	let bad = Error::BadVersionBlock;
	let len = u16_at(data, 0, "a version node")? as usize;
	let value_len = u16_at(data, 2, "a version node")?;
	let kind = u16_at(data, 4, "a version node")?;
	if len < 6 || len > data.len() {
		return Err(bad("a node's length is outside its parent"));
	}
	if kind > 1 {
		return Err(bad("a node's type is not 0 or 1"));
	}
	let body = &data[..len];
	let mut at: usize = 6;
	let mut units = Vec::new();
	loop {
		let u = u16_at(body, at as u64, "a version node key")
			.map_err(|_| bad("a key has no terminator"))?;
		at += 2;
		if u == 0 {
			break;
		}
		units.push(u);
	}
	let key = String::from_utf16(&units).map_err(|_| bad("a key is not UTF-16"))?;
	at = at.next_multiple_of(4).min(len);
	let text = kind == 1;
	let value_bytes = if text {
		value_len as usize * 2
	} else {
		value_len as usize
	};
	let value_end = (at + value_bytes).min(len);
	if !text && at + value_bytes > len {
		return Err(bad("a binary value runs past its node"));
	}
	let value = &body[at..value_end];
	let children_at = value_end.next_multiple_of(4).min(len);
	Ok((
		Node {
			key,
			value,
			value_len,
			text,
			children: &body[children_at..],
		},
		len,
	))
}

/// The nodes in `data`, each on a 32-bit boundary.
fn children(mut data: &[u8]) -> Result<Vec<Node<'_>>> {
	let mut out = Vec::new();
	while data.len() >= 6 {
		let (n, len) = node(data)?;
		out.push(n);
		let next = len.next_multiple_of(4).min(data.len());
		data = &data[next..];
	}
	Ok(out)
}

fn text_value(n: &Node<'_>) -> Result<String> {
	let units: Vec<u16> = n
		.value
		.as_chunks::<2>()
		.0
		.iter()
		.map(|&c| u16::from_le_bytes(c))
		.take_while(|&u| u != 0)
		.collect();
	String::from_utf16(&units).map_err(|_| Error::BadVersionBlock("a string is not UTF-16"))
}

/// Reads a `VS_VERSIONINFO` resource.
pub fn version_info(data: &[u8]) -> Result<VersionInfo> {
	let (root, _) = node(data)?;
	if root.key != "VS_VERSION_INFO" {
		return Err(Error::BadVersionBlock("the root is not VS_VERSION_INFO"));
	}
	let mut info = VersionInfo::default();
	if root.value_len != 0 {
		let v = root.value;
		if v.len() < 52 || u32_at(v, 0, "the fixed block")? != FIXED_SIGNATURE {
			return Err(Error::BadVersionBlock(
				"the fixed block's signature is wrong",
			));
		}
		let r = |n: u64| u32_at(v, 4 * n, "the fixed block");
		info.fixed = Some(FixedInfo {
			file_version: FixedVersion::from_ms_ls(r(2)?, r(3)?),
			product_version: FixedVersion::from_ms_ls(r(4)?, r(5)?),
			flags_mask: r(6)?,
			flags: r(7)?,
			file_os: r(8)?,
			file_type: r(9)?,
			file_subtype: r(10)?,
		});
	}
	for child in children(root.children)? {
		match child.key.as_str() {
			"StringFileInfo" => {
				for table in children(child.children)? {
					for s in children(table.children)? {
						let value = if s.text {
							text_value(&s)?
						} else {
							String::new()
						};
						info.strings.push((table.key.clone(), s.key, value));
					}
				}
			}
			"VarFileInfo" => {
				for var in children(child.children)? {
					if var.key == "Translation" {
						for pair in var.value.as_chunks::<4>().0 {
							info.translations.push((
								u16::from_le_bytes([pair[0], pair[1]]),
								u16::from_le_bytes([pair[2], pair[3]]),
							));
						}
					}
				}
			}
			_ => {
				return Err(Error::BadVersionBlock(
					"an unknown child of VS_VERSION_INFO",
				));
			}
		}
	}
	Ok(info)
}
