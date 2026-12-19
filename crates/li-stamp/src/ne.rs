// NE (Windows 3.1) icons: replace a 32 by 32, 16-colour icon image in place, after checking its slot.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! An NE file's resource table sits in the header area before the segments, so it cannot grow
//! without moving everything after it. A 32 by 32, 16-colour icon image is always the same
//! length (40-byte header, 64-byte palette, 512 bytes of colour, 128 of mask: 744 bytes), so
//! the Windows 3.1 runtime ships placeholder icons of that shape and [`replace_icon`] overwrites
//! one image's bytes after checking the table entry's type, id and length and the image already
//! there. Nothing else in the file changes.

use crate::bytes::{slice, u16_at};
use crate::error::{Error, Result};
use crate::ico::{IconImage, IconSet, parse_image};

/// The NE type id of `RT_ICON` (integer ids have the high bit set).
pub const NE_RT_ICON: u16 = 0x8003;
/// The NE type id of `RT_GROUP_ICON`.
pub const NE_RT_GROUP_ICON: u16 = 0x800E;
/// The length of a 32 by 32, 16-colour icon image with a full palette.
pub const CLASSIC_ICON_LEN: usize = 744;

/// The largest NE file read.
pub const MAX_NE_LEN: usize = 16 * 1024 * 1024;
const INT_ID: u16 = 0x8000;

/// One entry of an NE resource table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NeResource {
	/// The type id as stored: an integer type has the high bit set (`0x8003` is `RT_ICON`).
	pub kind: u16,
	/// The id as stored: an integer id has the high bit set.
	pub id: u16,
	pub flags: u16,
	/// The data's file offset.
	pub offset: u64,
	/// The data's length in the file (a multiple of the table's alignment).
	pub length: u64,
}

impl NeResource {
	/// The integer id without its high bit, or `None` for a named resource.
	pub fn int_id(&self) -> Option<u16> {
		(self.id & INT_ID != 0).then_some(self.id & !INT_ID)
	}
}

/// Reads an NE file's resource table. Refuses a file that is not NE, a table outside the header
/// area, an alignment shift over 15, and an entry whose data is outside the file.
pub fn resources(exe: &[u8]) -> Result<Vec<NeResource>> {
	if exe.len() > MAX_NE_LEN {
		return Err(Error::TooLarge {
			what: "the executable",
			len: exe.len() as u64,
			limit: MAX_NE_LEN as u64,
		});
	}
	if slice(exe, 0, 2, "the MZ header")? != b"MZ" {
		return Err(Error::NotNe("no MZ signature"));
	}
	let ne = crate::bytes::u32_at(exe, 0x3C, "the MZ header")? as u64;
	if slice(exe, ne, 2, "the NE header")? != b"NE" {
		return Err(Error::NotNe("no NE signature where the MZ header points"));
	}
	slice(exe, ne, 0x40, "the NE header")?;
	let table = ne + u16_at(exe, ne + 0x24, "the NE header")? as u64;
	let names = ne + u16_at(exe, ne + 0x26, "the NE header")? as u64;
	if table == names {
		return Ok(Vec::new());
	}
	if table > names {
		return Err(Error::BadNeResources(
			"the table starts after the resident names",
		));
	}
	let shift = u16_at(exe, table, "the NE resource table")?;
	if shift > 15 {
		return Err(Error::BadNeResources("the alignment shift is over 15"));
	}
	let mut out = Vec::new();
	let mut at = table + 2;
	loop {
		if at + 2 > names {
			return Err(Error::BadNeResources(
				"the table runs into the resident names",
			));
		}
		let kind = u16_at(exe, at, "the NE resource table")?;
		if kind == 0 {
			break;
		}
		let count = u16_at(exe, at + 2, "the NE resource table")? as u64;
		let end = at + 8 + 12 * count;
		if end > names {
			return Err(Error::BadNeResources(
				"a type's entries run into the resident names",
			));
		}
		for n in 0..count {
			let e = at + 8 + 12 * n;
			let offset = (u16_at(exe, e, "an NE resource")? as u64) << shift;
			let length = (u16_at(exe, e + 2, "an NE resource")? as u64) << shift;
			let flags = u16_at(exe, e + 4, "an NE resource")?;
			let id = u16_at(exe, e + 6, "an NE resource")?;
			if offset + length > exe.len() as u64 {
				return Err(Error::BadNeResources(
					"a resource's data is past the end of the file",
				));
			}
			if offset < names && length > 0 {
				return Err(Error::BadNeResources(
					"a resource's data overlaps the header",
				));
			}
			out.push(NeResource {
				kind,
				id,
				flags,
				offset,
				length,
			});
		}
		at = end;
	}
	let mut ranges: Vec<(u64, u64)> = out
		.iter()
		.filter(|r| r.length > 0)
		.map(|r| (r.offset, r.length))
		.collect();
	ranges.sort_unstable();
	if ranges.windows(2).any(|w| w[0].0 + w[0].1 > w[1].0) {
		return Err(Error::BadNeResources("two resources' data overlap"));
	}
	Ok(out)
}

fn find(table: &[NeResource], kind: u16, id: u16) -> Result<NeResource> {
	table
		.iter()
		.copied()
		.find(|r| r.kind == kind && r.id == (id | INT_ID))
		.ok_or(Error::NoSuchResource {
			kind: if kind == NE_RT_ICON {
				"RT_ICON"
			} else {
				"RT_GROUP_ICON"
			},
			id,
		})
}

/// The image's own length (header, palette, colour rows, mask rows), from its header.
fn natural_len(image: &IconImage) -> usize {
	let (w, h) = (image.width as usize, image.height as usize);
	let bits = image.bit_count as usize;
	let colours_used = u32::from_le_bytes([
		image.data[32],
		image.data[33],
		image.data[34],
		image.data[35],
	]) as usize;
	let palette = if bits <= 8 {
		if colours_used == 0 {
			1 << bits
		} else {
			colours_used
		}
	} else {
		0
	};
	let stride = |bpp: usize| (w * bpp).div_ceil(32) * 4;
	40 + palette * 4 + stride(bits) * h + stride(1) * h
}

/// Overwrites the `RT_ICON` resource `icon_id` with `image`. Both the image in place and the new
/// one must be 32 by 32, 16-colour DIBs of the same length, and the slot must hold it; a group
/// entry that lists the icon must give that length. Only the image's bytes change.
pub fn replace_icon(exe: &[u8], icon_id: u16, image: &IconImage) -> Result<Vec<u8>> {
	let table = resources(exe)?;
	let slot = find(&table, NE_RT_ICON, icon_id)?;
	let mismatch = |reason| Error::IconSlotMismatch {
		id: icon_id,
		reason,
	};
	let in_place = slice(exe, slot.offset, slot.length, "an NE icon")?;
	let old = parse_image(in_place, 0)
		.map_err(|_| mismatch("the image in place is not an icon image"))?;
	if !old.is_classic_16_colour() {
		return Err(mismatch("the image in place is not 32 by 32 in 16 colours"));
	}
	// The new image is parsed again here so a hand-made `IconImage` cannot lie about its shape.
	let new =
		parse_image(&image.data, 0).map_err(|_| mismatch("the new image is not an icon image"))?;
	if !new.is_classic_16_colour() {
		return Err(mismatch("the new image is not 32 by 32 in 16 colours"));
	}
	let old_len = natural_len(&old);
	if new.data.len() != natural_len(&new) || new.data.len() != old_len {
		return Err(mismatch(
			"the new image's length differs from the one in place",
		));
	}
	if old_len as u64 > slot.length {
		return Err(mismatch("the slot is shorter than the image"));
	}
	for g in table.iter().filter(|r| r.kind == NE_RT_GROUP_ICON) {
		check_group(exe, g, icon_id, new.data.len())?;
	}
	let mut out = exe.to_vec();
	let at = slot.offset as usize;
	out[at..at + new.data.len()].copy_from_slice(&new.data);
	Ok(out)
}

/// One entry of an icon group.
#[derive(Debug, Clone, Copy)]
struct GroupEntry {
	width: u8,
	height: u8,
	colours: u8,
	bit_count: u16,
	bytes: u32,
	id: u16,
}

impl GroupEntry {
	fn is_classic(&self) -> bool {
		self.width == 32
			&& self.height == 32
			&& (self.bit_count == 4 || (self.bit_count == 0 && self.colours == 16))
	}
}

/// The entries of an NE group.
fn group_entries(exe: &[u8], g: &NeResource) -> Result<Vec<GroupEntry>> {
	let data = slice(exe, g.offset, g.length, "an NE icon group")?;
	let bad = Error::BadNeResources("an icon group is malformed");
	if u16_at(data, 0, "an NE icon group")? != 0 || u16_at(data, 2, "an NE icon group")? != 1 {
		return Err(bad);
	}
	let count = u16_at(data, 4, "an NE icon group")? as u64;
	slice(data, 6, 14 * count, "an NE icon group")?;
	let mut out = Vec::with_capacity(count as usize);
	for n in 0..count {
		let e = (6 + 14 * n) as usize;
		out.push(GroupEntry {
			width: data[e],
			height: data[e + 1],
			colours: data[e + 2],
			bit_count: u16::from_le_bytes([data[e + 6], data[e + 7]]),
			bytes: u32::from_le_bytes([data[e + 8], data[e + 9], data[e + 10], data[e + 11]]),
			id: u16::from_le_bytes([data[e + 12], data[e + 13]]),
		});
	}
	Ok(out)
}

fn check_group(exe: &[u8], g: &NeResource, icon_id: u16, len: usize) -> Result<()> {
	for e in group_entries(exe, g)? {
		if e.id == icon_id && (e.width != 32 || e.height != 32 || e.bytes as usize != len) {
			return Err(Error::IconSlotMismatch {
				id: icon_id,
				reason: "an icon group lists it with another size or length",
			});
		}
	}
	Ok(())
}

/// For each (group id, icon), replaces the 32 by 32, 16-colour image that the NE icon group
/// lists with the icon's own such image. An icon with no such image is refused; check
/// [`IconSet::classic_16_colour`] first to keep the placeholder instead.
pub fn stamp_icon_groups(exe: &[u8], groups: &[(u16, &IconSet)]) -> Result<Vec<u8>> {
	let mut out = exe.to_vec();
	for &(group_id, icon) in groups {
		let table = resources(&out)?;
		let g = find(&table, NE_RT_GROUP_ICON, group_id)?;
		let icon_id = group_entries(&out, &g)?
			.into_iter()
			.find(GroupEntry::is_classic)
			.map(|e| e.id)
			.ok_or(Error::IconSlotMismatch {
				id: group_id,
				reason: "the group lists no 32 by 32, 16-colour image",
			})?;
		let image = icon.classic_16_colour().ok_or(Error::IconSlotMismatch {
			id: icon_id,
			reason: "the icon has no 32 by 32, 16-colour image",
		})?;
		out = replace_icon(&out, icon_id, image)?;
	}
	Ok(out)
}
