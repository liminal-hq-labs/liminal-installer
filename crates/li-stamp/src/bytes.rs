// Checked little-endian reads: every offset is bounds-checked and returns `Truncated`, never panics.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use crate::error::{Error, Result};

/// `len` bytes at `offset`, or `Truncated` naming `what`.
pub(crate) fn slice<'a>(
	data: &'a [u8],
	offset: u64,
	len: u64,
	what: &'static str,
) -> Result<&'a [u8]> {
	let end = offset.checked_add(len);
	match end {
		Some(end) if end <= data.len() as u64 => Ok(&data[offset as usize..end as usize]),
		_ => Err(Error::Truncated {
			what,
			offset,
			need: len,
			len: data.len() as u64,
		}),
	}
}

pub(crate) fn u8_at(data: &[u8], offset: u64, what: &'static str) -> Result<u8> {
	Ok(slice(data, offset, 1, what)?[0])
}

pub(crate) fn u16_at(data: &[u8], offset: u64, what: &'static str) -> Result<u16> {
	let b = slice(data, offset, 2, what)?;
	Ok(u16::from_le_bytes([b[0], b[1]]))
}

pub(crate) fn u32_at(data: &[u8], offset: u64, what: &'static str) -> Result<u32> {
	let b = slice(data, offset, 4, what)?;
	Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

pub(crate) fn i32_at(data: &[u8], offset: u64, what: &'static str) -> Result<i32> {
	Ok(u32_at(data, offset, what)? as i32)
}

/// Writes `value` at `offset`; the caller has already checked the range.
pub(crate) fn put_u16(data: &mut [u8], offset: usize, value: u16) {
	data[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
}

/// Writes `value` at `offset`; the caller has already checked the range.
pub(crate) fn put_u32(data: &mut [u8], offset: usize, value: u32) {
	data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

/// `n` rounded up to a multiple of `align` (a power of two), or `None` on overflow.
pub(crate) fn align_up(n: u64, align: u64) -> Option<u64> {
	debug_assert!(align.is_power_of_two());
	n.checked_add(align - 1).map(|v| v & !(align - 1))
}

/// Pads `out` with zeros to a multiple of `align` (a power of two).
pub(crate) fn pad_to(out: &mut Vec<u8>, align: usize) {
	let rem = out.len() % align;
	if rem != 0 {
		out.resize(out.len() + align - rem, 0);
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn reads_past_the_end_are_errors() {
		let d = [1u8, 2, 3];
		assert_eq!(u16_at(&d, 1, "x").unwrap(), 0x0302);
		assert!(u16_at(&d, 2, "x").is_err());
		assert!(u32_at(&d, 0, "x").is_err());
		assert!(slice(&d, u64::MAX, 2, "x").is_err());
		assert!(slice(&d, 3, 0, "x").is_ok());
		assert!(slice(&d, 4, 0, "x").is_err());
	}

	#[test]
	fn align_up_overflows_to_none() {
		assert_eq!(align_up(0x1E8, 0x200), Some(0x200));
		assert_eq!(align_up(0x200, 0x200), Some(0x200));
		assert_eq!(align_up(u64::MAX, 0x200), None);
	}
}
