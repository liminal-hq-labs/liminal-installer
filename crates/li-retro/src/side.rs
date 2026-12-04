// The side image of the Win32 wizard: a Windows bitmap the project carries, checked once.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A theme may name a picture for the left of the Win32 wizard (`[win32] side_image` in its
//! `theme.toml`). The compiler checks it here and carries the file's bytes in the compiled project
//! ([`crate::model::Project::side`]); the runtime reads the same bytes to draw it with
//! `SetDIBitsToDevice`, which takes the header, the palette and the pixels straight out of the
//! file. Only an uncompressed bottom-up 8-bit or 24-bit bitmap is accepted, which is what every
//! Windows from 95 on draws without help.

use alloc::string::String;

/// The largest file the project carries, in bytes.
pub const MAX_BYTES: usize = 256 * 1024;
/// The widest and tallest picture, in pixels.
pub const MAX_WIDTH: u32 = 320;
pub const MAX_HEIGHT: u32 = 600;

/// Where the parts of a checked bitmap file are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Side {
	pub width: i32,
	pub height: i32,
	pub bit_count: u16,
	/// The offset of the `BITMAPINFOHEADER` (and the palette after it): always 14, after the file header.
	pub info: usize,
	/// The offset of the pixels.
	pub bits: usize,
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
	Some(u16::from_le_bytes([*b.get(at)?, *b.get(at + 1)?]))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
	Some(u32::from(u16_at(b, at)?) | (u32::from(u16_at(b, at + 2)?) << 16))
}

impl Side {
	/// Checks `file` and finds its parts, or says what is wrong with it.
	pub fn parse(file: &[u8]) -> Result<Side, String> {
		let bad = |m: &str| Err(String::from(m));
		if file.len() > MAX_BYTES {
			return bad("the side image is too big");
		}
		if file.get(..2) != Some(b"BM") {
			return bad("the side image is not a Windows bitmap (.bmp)");
		}
		let (Some(bits), Some(header)) = (u32_at(file, 10), u32_at(file, 14)) else {
			return bad("the side image is cut short");
		};
		if header != 40 {
			return bad("the side image must have a 40-byte bitmap header");
		}
		let (Some(w), Some(h), Some(planes), Some(depth), Some(compression), Some(used)) = (
			u32_at(file, 18),
			u32_at(file, 22),
			u16_at(file, 26),
			u16_at(file, 28),
			u32_at(file, 30),
			u32_at(file, 46),
		) else {
			return bad("the side image is cut short");
		};
		if planes != 1 || compression != 0 {
			return bad("the side image must be uncompressed");
		}
		if depth != 8 && depth != 24 {
			return bad("the side image must have 8 or 24 bits a pixel");
		}
		if w == 0 || h == 0 || w > MAX_WIDTH || h > MAX_HEIGHT {
			return bad("the side image must be a bitmap of at most 320 by 600 pixels");
		}
		let palette = if depth == 8 {
			if used == 0 { 256 } else { used as usize }
		} else {
			0
		};
		if palette > 256 {
			return bad("the side image has too many colours");
		}
		let stride = ((w as usize * usize::from(depth)).div_ceil(32)) * 4;
		let bits = bits as usize;
		if bits < 14 + 40 + palette * 4 || bits + stride * h as usize > file.len() {
			return bad("the side image is cut short");
		}
		Ok(Side {
			width: w as i32,
			height: h as i32,
			bit_count: depth,
			info: 14,
			bits,
		})
	}

	/// The colour (red, green, blue) of the pixel at the top left of the bottom row of an 8-bit
	/// picture, or of the first pixel of a 24-bit one: the colour the area below a taller window
	/// is filled with. The bottom row of the file is the first one stored.
	pub fn base_colour(&self, file: &[u8]) -> (u8, u8, u8) {
		let first = file.get(self.bits..).unwrap_or(&[]);
		if self.bit_count == 8 {
			let at = self.info + 40 + usize::from(*first.first().unwrap_or(&0)) * 4;
			match file.get(at..at + 3) {
				Some(c) => (c[2], c[1], c[0]),
				None => (0, 0, 0),
			}
		} else {
			match first.get(..3) {
				Some(c) => (c[2], c[1], c[0]),
				None => (0, 0, 0),
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use alloc::vec::Vec;

	/// A 4 by 2 bitmap of 8 bits with a two-colour palette.
	fn eight() -> Vec<u8> {
		let mut f = Vec::new();
		f.extend_from_slice(b"BM");
		let bits = 14 + 40 + 2 * 4;
		f.extend_from_slice(&((bits + 8) as u32).to_le_bytes());
		f.extend_from_slice(&[0; 4]);
		f.extend_from_slice(&(bits as u32).to_le_bytes());
		for v in [40u32, 4, 2] {
			f.extend_from_slice(&v.to_le_bytes());
		}
		f.extend_from_slice(&1u16.to_le_bytes());
		f.extend_from_slice(&8u16.to_le_bytes());
		f.extend_from_slice(&[0; 4]);
		f.extend_from_slice(&8u32.to_le_bytes());
		f.extend_from_slice(&[0; 8]);
		f.extend_from_slice(&2u32.to_le_bytes());
		f.extend_from_slice(&0u32.to_le_bytes());
		f.extend_from_slice(&[0x10, 0x20, 0x30, 0, 0xc0, 0xb0, 0xa0, 0]);
		f.extend_from_slice(&[1, 1, 1, 1, 0, 0, 0, 0]);
		f
	}

	#[test]
	fn reads_an_eight_bit_bitmap() {
		let f = eight();
		let s = Side::parse(&f).unwrap();
		assert_eq!((s.width, s.height, s.bit_count), (4, 2, 8));
		assert_eq!(s.base_colour(&f), (0xa0, 0xb0, 0xc0));
	}

	#[test]
	fn refuses_what_it_cannot_draw() {
		let mut f = eight();
		assert!(Side::parse(&f[..40]).is_err());
		f[28] = 4;
		assert!(Side::parse(&f).is_err());
		let mut f = eight();
		f[30] = 1;
		assert!(Side::parse(&f).is_err());
		assert!(Side::parse(b"PNG").is_err());
		assert!(Side::parse(&[]).is_err());
	}
}
