// PE stamping: append a resource section as the last section, or replace a last `.rsrc`.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! [`stamp`] reads and checks the headers of a PE32 i386 or PE32+ x86-64 image, then writes the resource section
//! as its last section. If the last section is already `.rsrc` and the resource directory points
//! at its start, the file is cut where that section's data starts and the new section reuses its
//! virtual address, so stamping a stamped file replaces what was there; otherwise a section
//! header is added after the last one. Everything it does not understand is refused before a
//! byte is written: another machine, overlay data, a signature, no room for a header, a
//! `.rsrc` that is not last, overlapping sections. `docs/stamp.md` gives the rules and why.

use crate::bytes::{align_up, put_u16, put_u32, slice, u16_at, u32_at};
use crate::error::{Error, Result};
use crate::rsrc::{ResourceSet, Stamp};

/// The largest executable read: a setup program is a few hundred KiB.
pub const MAX_EXE_LEN: usize = 64 * 1024 * 1024;

/// The characteristics of the section written: initialised data, readable.
pub const RSRC_CHARACTERISTICS: u32 = 0x4000_0040;

const MACHINE_I386: u16 = 0x014C;
const MACHINE_AMD64: u16 = 0x8664;
const MAGIC_PE32: u16 = 0x010B;
const MAGIC_PE32_PLUS: u16 = 0x020B;
const SECTION_HEADER_LEN: u64 = 40;
const MAX_SECTIONS: u16 = 96;
const DIR_RESOURCE: usize = 2;
const DIR_SECURITY: usize = 4;

// Offsets in the optional header.
const OPT_SIZE_OF_INIT_DATA: u64 = 8;
const OPT_SECTION_ALIGN: u64 = 32;
const OPT_FILE_ALIGN: u64 = 36;
const OPT_OS_VERSION: u64 = 40;
const OPT_SUBSYSTEM_VERSION: u64 = 48;
const OPT_SIZE_OF_IMAGE: u64 = 56;
const OPT_SIZE_OF_HEADERS: u64 = 60;
const OPT_CHECKSUM: u64 = 64;
const OPT_SUBSYSTEM: u64 = 68;
// The two formats differ, for what is used here, only in where the data directories are: PE32+
// drops `BaseOfData` and widens the image base and the four stack and heap sizes.
const OPT_NUM_DIRS: u64 = 92;
const OPT_DIRS: u64 = 96;
const OPT_NUM_DIRS_PLUS: u64 = 108;
const OPT_DIRS_PLUS: u64 = 112;

/// One section header, as read.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Section {
	/// The name, trailing NULs removed (lossy if not ASCII).
	pub name: String,
	pub virtual_size: u32,
	pub virtual_address: u32,
	pub raw_size: u32,
	pub raw_pointer: u32,
	pub characteristics: u32,
	/// Where this header is in the file.
	pub header_offset: u32,
}

impl Section {
	/// How far the loader maps it: the virtual size, or the raw size when that is 0.
	pub fn extent(&self) -> u32 {
		if self.virtual_size == 0 {
			self.raw_size
		} else {
			self.virtual_size
		}
	}

	/// Does the section's mapped range contain `rva`?
	pub fn contains_rva(&self, rva: u32) -> bool {
		rva >= self.virtual_address
			&& (rva as u64) < self.virtual_address as u64 + self.extent() as u64
	}
}

/// The checked headers of a PE32 i386 or PE32+ x86-64 image: what the stamp needs and what the checks
/// compare.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PeInfo {
	pub pe_offset: u32,
	pub machine: u16,
	pub time_date_stamp: u32,
	pub characteristics: u16,
	pub size_of_initialized_data: u32,
	pub section_alignment: u32,
	pub file_alignment: u32,
	pub os_version: (u16, u16),
	pub subsystem_version: (u16, u16),
	pub subsystem: u16,
	pub size_of_image: u32,
	pub size_of_headers: u32,
	pub checksum: u32,
	/// (RVA, size) of each data directory.
	pub directories: Vec<(u32, u32)>,
	pub sections: Vec<Section>,
	/// Where the section table ends in the file.
	pub section_table_end: u32,
	/// The end of the last section's raw data (or of the headers): the file's length, since an
	/// overlay is refused.
	pub data_end: u32,
	pub(crate) opt_offset: u32,
	/// A PE32+ image.
	pub plus: bool,
}

impl PeInfo {
	/// The resource directory's (RVA, size).
	pub fn resource_directory(&self) -> (u32, u32) {
		self.directories[DIR_RESOURCE]
	}

	/// The file offset of an RVA inside a section's raw data, with `len` bytes available there.
	/// Only the part of a section both in the file and mapped counts.
	pub fn rva_to_offset(&self, rva: u32, len: u32) -> Option<u32> {
		let s = self.sections.iter().find(|s| {
			rva >= s.virtual_address
				&& (rva - s.virtual_address) as u64 + len as u64
					<= s.raw_size.min(s.extent()) as u64
		})?;
		Some(s.raw_pointer + (rva - s.virtual_address))
	}
}

/// What [`stamp`] wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stamped {
	/// The stamped file.
	pub bytes: Vec<u8>,
	/// The resource section's data length (its virtual size).
	pub rsrc_len: usize,
	/// The resource section's length in the file (aligned to the file alignment).
	pub rsrc_raw_len: usize,
	/// The section's RVA.
	pub rsrc_rva: u32,
	/// Did it replace a `.rsrc` already there, rather than add a section?
	pub replaced: bool,
}

/// Reads and checks the headers and section table of a PE32 i386 or PE32+ x86-64 image. Refuses anything outside the
/// rules in `docs/stamp.md`; never panics.
pub fn inspect(exe: &[u8]) -> Result<PeInfo> {
	if exe.len() > MAX_EXE_LEN {
		return Err(Error::TooLarge {
			what: "the executable",
			len: exe.len() as u64,
			limit: MAX_EXE_LEN as u64,
		});
	}
	if slice(exe, 0, 2, "the MZ header")? != b"MZ" {
		return Err(Error::NotPe("no MZ signature"));
	}
	let pe = u32_at(exe, 0x3C, "the MZ header")? as u64;
	if slice(exe, pe, 4, "the PE signature")? != b"PE\0\0" {
		return Err(Error::NotPe("no PE signature where the MZ header points"));
	}
	let machine = u16_at(exe, pe + 4, "the COFF header")?;
	let nsec = u16_at(exe, pe + 6, "the COFF header")?;
	let time_date_stamp = u32_at(exe, pe + 8, "the COFF header")?;
	let opt_size = u16_at(exe, pe + 20, "the COFF header")? as u64;
	let characteristics = u16_at(exe, pe + 22, "the COFF header")?;
	let opt = pe + 24;
	let magic = u16_at(exe, opt, "the optional header")?;
	let plus = match magic {
		MAGIC_PE32 => false,
		MAGIC_PE32_PLUS => true,
		_ => {
			return Err(Error::BadPeHeader(
				"the optional header magic is neither PE32 nor PE32+",
			));
		}
	};
	if machine != if plus { MACHINE_AMD64 } else { MACHINE_I386 } {
		return Err(Error::UnsupportedMachine(machine));
	}
	let (num_dirs_at, dirs_at) = directory_offsets(plus);
	if opt_size < dirs_at {
		return Err(Error::BadPeHeader("the optional header is too short"));
	}
	slice(exe, opt, opt_size, "the optional header")?;
	let rd = |o: u64| u32_at(exe, opt + o, "the optional header");
	let rd16 = |o: u64| u16_at(exe, opt + o, "the optional header");
	let num_dirs = rd(num_dirs_at)? as u64;
	if num_dirs > 16 || dirs_at + 8 * num_dirs > opt_size {
		return Err(Error::BadPeHeader(
			"the data directory count does not fit the optional header",
		));
	}
	if num_dirs <= DIR_RESOURCE as u64 {
		return Err(Error::BadPeHeader("there is no resource directory entry"));
	}
	let mut directories = Vec::with_capacity(num_dirs as usize);
	for i in 0..num_dirs {
		directories.push((rd(dirs_at + 8 * i)?, rd(dirs_at + 8 * i + 4)?));
	}
	let section_alignment = rd(OPT_SECTION_ALIGN)?;
	let file_alignment = rd(OPT_FILE_ALIGN)?;
	if !file_alignment.is_power_of_two() || !(512..=65536).contains(&file_alignment) {
		return Err(Error::BadPeHeader(
			"the file alignment is not a power of two from 512 to 64 KiB",
		));
	}
	if !section_alignment.is_power_of_two()
		|| section_alignment < 4096
		|| section_alignment < file_alignment
	{
		return Err(Error::BadPeHeader(
			"the section alignment is not a power of two of at least 4 KiB and the file alignment",
		));
	}
	let size_of_headers = rd(OPT_SIZE_OF_HEADERS)?;
	if !size_of_headers.is_multiple_of(file_alignment) || size_of_headers as usize > exe.len() {
		return Err(Error::BadPeHeader(
			"the size of the headers is not aligned or is past the end",
		));
	}
	if nsec == 0 || nsec > MAX_SECTIONS {
		return Err(Error::BadPeHeader("the section count is not 1 to 96"));
	}
	let table = opt + opt_size;
	let table_end = table + SECTION_HEADER_LEN * nsec as u64;
	if table_end > size_of_headers as u64 {
		return Err(Error::BadPeHeader(
			"the section table runs past the headers",
		));
	}

	let mut sections: Vec<Section> = Vec::with_capacity(nsec as usize);
	let first_va = align_up(size_of_headers as u64, section_alignment as u64).unwrap_or(u64::MAX);
	let mut next_va = first_va;
	let mut data_end = size_of_headers as u64;
	for index in 0..nsec as usize {
		let h = table + SECTION_HEADER_LEN * index as u64;
		let raw = slice(exe, h, SECTION_HEADER_LEN, "a section header")?;
		let name_bytes = &raw[..8];
		let name_len = name_bytes.iter().position(|&b| b == 0).unwrap_or(8);
		let le = |o: usize| u32::from_le_bytes([raw[o], raw[o + 1], raw[o + 2], raw[o + 3]]);
		let s = Section {
			name: String::from_utf8_lossy(&name_bytes[..name_len]).into_owned(),
			virtual_size: le(8),
			virtual_address: le(12),
			raw_size: le(16),
			raw_pointer: le(20),
			characteristics: le(36),
			header_offset: h as u32,
		};
		let bad = |reason| Error::BadSection { index, reason };
		if !s.virtual_address.is_multiple_of(section_alignment) {
			return Err(bad("its address is not aligned to the section alignment"));
		}
		if (s.virtual_address as u64) < next_va {
			return Err(bad(
				"it overlaps the headers or the section before it in memory",
			));
		}
		next_va = align_up(
			s.virtual_address as u64 + s.extent() as u64,
			section_alignment as u64,
		)
		.ok_or(bad("it ends past 4 GiB"))?;
		if next_va > u32::MAX as u64 {
			return Err(bad("it ends past 4 GiB"));
		}
		if s.raw_size > 0 {
			if !s.raw_pointer.is_multiple_of(file_alignment)
				|| !s.raw_size.is_multiple_of(file_alignment)
			{
				return Err(bad("its data is not aligned to the file alignment"));
			}
			if (s.raw_pointer as u64) < size_of_headers as u64 {
				return Err(bad("its data overlaps the headers"));
			}
			let end = s.raw_pointer as u64 + s.raw_size as u64;
			if end > exe.len() as u64 {
				return Err(bad("its data runs past the end of the file"));
			}
			let overlaps = sections.iter().filter(|o| o.raw_size > 0).any(|o| {
				(s.raw_pointer as u64) < o.raw_pointer as u64 + o.raw_size as u64
					&& (o.raw_pointer as u64) < end
			});
			if overlaps {
				return Err(bad("its data overlaps another section's"));
			}
			data_end = data_end.max(end);
		}
		sections.push(s);
	}
	let size_of_image = rd(OPT_SIZE_OF_IMAGE)?;
	if (size_of_image as u64) < next_va {
		return Err(Error::BadPeHeader(
			"the size of the image is smaller than its sections",
		));
	}
	if (exe.len() as u64) > data_end {
		return Err(Error::Overlay {
			len: exe.len() as u64 - data_end,
		});
	}
	Ok(PeInfo {
		pe_offset: pe as u32,
		machine,
		time_date_stamp,
		characteristics,
		size_of_initialized_data: rd(OPT_SIZE_OF_INIT_DATA)?,
		section_alignment,
		file_alignment,
		os_version: (rd16(OPT_OS_VERSION)?, rd16(OPT_OS_VERSION + 2)?),
		subsystem_version: (
			rd16(OPT_SUBSYSTEM_VERSION)?,
			rd16(OPT_SUBSYSTEM_VERSION + 2)?,
		),
		subsystem: rd16(OPT_SUBSYSTEM)?,
		size_of_image,
		size_of_headers,
		checksum: rd(OPT_CHECKSUM)?,
		directories,
		sections,
		section_table_end: table_end as u32,
		data_end: data_end as u32,
		opt_offset: opt as u32,
		plus,
	})
}

/// Where the optional header has the number of data directories and the first of them.
fn directory_offsets(plus: bool) -> (u64, u64) {
	if plus {
		(OPT_NUM_DIRS_PLUS, OPT_DIRS_PLUS)
	} else {
		(OPT_NUM_DIRS, OPT_DIRS)
	}
}

/// Sets the checksum of a stamped or inspected image to 0, which Windows accepts for an ordinary
/// program. For a file that is about to have data appended, where a checksum of the image alone would
/// be wrong.
pub fn clear_checksum(exe: &mut [u8]) -> Result<()> {
	let at = inspect(exe)?.opt_offset as usize + OPT_CHECKSUM as usize;
	put_u32(exe, at, 0);
	Ok(())
}

/// Stamps `exe` with the resources of `stamp`. See [`stamp_resources`].
pub fn stamp(exe: &[u8], stamp: &Stamp) -> Result<Stamped> {
	stamp_resources(exe, &stamp.resources()?)
}

/// Writes `set` as the resource section of `exe`: appended as a new last section, or replacing a
/// last `.rsrc`. The input is not changed; the result is a new file.
pub fn stamp_resources(exe: &[u8], set: &ResourceSet) -> Result<Stamped> {
	if set.is_empty() {
		return Err(Error::BadResourceSet("there is nothing to stamp"));
	}
	let info = inspect(exe)?;
	if info
		.directories
		.get(DIR_SECURITY)
		.is_some_and(|&d| d != (0, 0))
	{
		return Err(Error::Signed);
	}
	let replace = existing_rsrc(&info)?;
	let falign = info.file_alignment as u64;
	let salign = info.section_alignment as u64;

	// Where the new section's data starts: after every other section's data.
	let others_end = info
		.sections
		.iter()
		.enumerate()
		.filter(|&(i, _)| Some(i) != replace)
		.filter(|(_, s)| s.raw_size > 0)
		.map(|(_, s)| s.raw_pointer as u64 + s.raw_size as u64)
		.fold(info.size_of_headers as u64, u64::max);
	let header_at: u64;
	let rva: u64;
	match replace {
		Some(i) => {
			let s = &info.sections[i];
			if s.raw_size > 0 && (s.raw_pointer as u64) < others_end {
				return Err(Error::ResourcesNotLast(
					"its data is not at the end of the file",
				));
			}
			header_at = s.header_offset as u64;
			rva = s.virtual_address as u64;
		}
		None => {
			header_at = info.section_table_end as u64;
			let first_data = info
				.sections
				.iter()
				.filter(|s| s.raw_size > 0)
				.map(|s| s.raw_pointer as u64)
				.fold(info.size_of_headers as u64, u64::min);
			let room = header_at + SECTION_HEADER_LEN <= first_data
				&& info.sections.len() < MAX_SECTIONS as usize
				&& exe[header_at as usize..(header_at + SECTION_HEADER_LEN) as usize]
					.iter()
					.all(|&b| b == 0);
			if !room {
				return Err(Error::NoHeaderRoom {
					table_end: header_at,
					limit: first_data,
				});
			}
			let last = info
				.sections
				.last()
				.ok_or(Error::BadPeHeader("no sections"))?;
			rva = align_up(last.virtual_address as u64 + last.extent() as u64, salign)
				.ok_or(Error::BadPeHeader("the image ends past 4 GiB"))?;
		}
	}
	let rva = u32::try_from(rva).map_err(|_| Error::BadPeHeader("the image ends past 4 GiB"))?;
	let raw_pointer =
		align_up(others_end, falign).ok_or(Error::BadPeHeader("the file is too long"))?;

	let body = set.write(rva)?;
	let raw_len = align_up(body.len() as u64, falign).ok_or(Error::BadResourceSet("too large"))?;
	let size_of_image = align_up(rva as u64 + body.len() as u64, salign)
		.filter(|&v| v <= u32::MAX as u64)
		.ok_or(Error::BadResourceSet("the image would end past 4 GiB"))?;
	let total = raw_pointer + raw_len;
	if total > MAX_EXE_LEN as u64 {
		return Err(Error::TooLarge {
			what: "the stamped executable",
			len: total,
			limit: MAX_EXE_LEN as u64,
		});
	}
	let old_raw = replace.map_or(0, |i| info.sections[i].raw_size);
	let init = info
		.size_of_initialized_data
		.saturating_sub(old_raw)
		.checked_add(raw_len as u32)
		.ok_or(Error::BadPeHeader("the size of initialised data overflows"))?;

	let mut out = Vec::with_capacity(total as usize);
	out.extend_from_slice(&exe[..others_end as usize]);
	out.resize(raw_pointer as usize, 0);
	out.extend_from_slice(&body);
	out.resize(total as usize, 0);

	let h = header_at as usize;
	out[h..h + 8].copy_from_slice(b".rsrc\0\0\0");
	put_u32(&mut out, h + 8, body.len() as u32);
	put_u32(&mut out, h + 12, rva);
	put_u32(&mut out, h + 16, raw_len as u32);
	put_u32(&mut out, h + 20, raw_pointer as u32);
	out[h + 24..h + 36].fill(0);
	put_u32(&mut out, h + 36, RSRC_CHARACTERISTICS);

	let pe = info.pe_offset as usize;
	let opt = info.opt_offset as usize;
	if replace.is_none() {
		put_u16(&mut out, pe + 6, info.sections.len() as u16 + 1);
	}
	put_u32(&mut out, opt + OPT_SIZE_OF_INIT_DATA as usize, init);
	put_u32(
		&mut out,
		opt + OPT_SIZE_OF_IMAGE as usize,
		size_of_image as u32,
	);
	let dir = opt + (directory_offsets(info.plus).1 as usize) + 8 * DIR_RESOURCE;
	put_u32(&mut out, dir, rva);
	put_u32(&mut out, dir + 4, body.len() as u32);
	let sum_at = opt + OPT_CHECKSUM as usize;
	if info.checksum != 0 {
		let sum = checksum(&out, sum_at);
		put_u32(&mut out, sum_at, sum);
	}
	Ok(Stamped {
		bytes: out,
		rsrc_len: body.len(),
		rsrc_raw_len: raw_len as usize,
		rsrc_rva: rva,
		replaced: replace.is_some(),
	})
}

/// The index of a last `.rsrc` that may be replaced, `None` when there are no resources, or the
/// refusal when resources are somewhere a stamp cannot safely touch.
fn existing_rsrc(info: &PeInfo) -> Result<Option<usize>> {
	let (dir_rva, dir_len) = info.resource_directory();
	let last = info.sections.len() - 1;
	let named: Vec<usize> = (0..info.sections.len())
		.filter(|&i| info.sections[i].name == ".rsrc")
		.collect();
	if (dir_rva, dir_len) == (0, 0) {
		return if named.is_empty() {
			Ok(None)
		} else {
			Err(Error::ResourcesNotLast(
				"a `.rsrc` section with no resource directory",
			))
		};
	}
	if named != [last] {
		return Err(Error::ResourcesNotLast(
			"the last section is not the only `.rsrc`",
		));
	}
	let s = &info.sections[last];
	if dir_rva != s.virtual_address {
		return Err(Error::ResourcesNotLast(
			"the resource directory is not at the start of the last section",
		));
	}
	if dir_len as u64 > s.extent() as u64 {
		return Err(Error::ResourcesNotLast(
			"the resource directory runs past its section",
		));
	}
	for (i, &(rva, len)) in info.directories.iter().enumerate() {
		if i != DIR_RESOURCE && (rva, len) != (0, 0) && s.contains_rva(rva) {
			return Err(Error::DirectoryInResources(i));
		}
	}
	Ok(Some(last))
}

/// The PE checksum (as `CheckSumMappedFile` computes it): the 16-bit one's-complement-style sum
/// of the file with the checksum field taken as zero, plus the file's length.
pub fn checksum(file: &[u8], checksum_offset: usize) -> u32 {
	let mut sum: u64 = 0;
	let mut i = 0;
	while i < file.len() {
		let lo = file[i] as u64;
		let hi = file.get(i + 1).copied().unwrap_or(0) as u64;
		let mut word = lo | (hi << 8);
		if i >= checksum_offset && i < checksum_offset + 4 {
			word = 0;
		}
		sum += word;
		sum = (sum & 0xFFFF) + (sum >> 16);
		i += 2;
	}
	sum = (sum & 0xFFFF) + (sum >> 16);
	(sum as u32).wrapping_add(file.len() as u32)
}
