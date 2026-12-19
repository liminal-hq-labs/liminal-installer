// `.ico` files: read into images, validate each, and write single images or whole sets back out.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! An icon file is a 6-byte header (reserved 0, type 1, image count), one 16-byte directory
//! entry per image, then the images: each a whole PNG file or a `BITMAPINFOHEADER` DIB whose
//! height is doubled (the colour rows, then the 1-bit mask). [`IconSet::parse`] checks every
//! entry against the image it points at and keeps what the image itself says (size, bit depth),
//! so a resource group written from it describes its images truthfully.

use crate::bytes::{i32_at, slice, u8_at, u16_at, u32_at};
use crate::error::{Error, Result};

/// The largest `.ico` file read: well above any icon a setup program needs (the project's own
/// limit, `icon-too-large`, is lower), and a bound on what a hostile file can make us copy.
pub const MAX_ICO_LEN: usize = 1024 * 1024;

/// The largest image side: 256 pixels, as the directory's one-byte size field (0 meaning 256)
/// can say.
pub const MAX_SIDE: u16 = 256;

const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// Is an image a DIB (`BITMAPINFOHEADER`) or a PNG file?
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageFormat {
	Bmp,
	Png,
}

/// One image of an icon: its bytes exactly as in the file, and what they hold.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IconImage {
	/// Pixels, 1 to 256.
	pub width: u16,
	/// Pixels, 1 to 256.
	pub height: u16,
	/// Bits per pixel: 1, 4, 8, 16, 24 or 32 for a DIB; what the PNG's header works out to.
	pub bit_count: u16,
	pub format: ImageFormat,
	/// The image bytes, unchanged: what an `RT_ICON` resource holds.
	pub data: Vec<u8>,
}

impl IconImage {
	/// The directory's colour count: the palette size below 8 bits, else 0.
	pub fn colour_count(&self) -> u8 {
		match self.bit_count {
			1 => 2,
			4 => 16,
			_ => 0,
		}
	}

	/// Is this the image Windows 3.1 shows: 32 by 32 in 16 colours, as a DIB?
	pub fn is_classic_16_colour(&self) -> bool {
		self.format == ImageFormat::Bmp
			&& self.width == 32
			&& self.height == 32
			&& self.bit_count == 4
	}

	/// The size field of a directory or group entry: 0 for 256.
	pub(crate) fn dir_byte(side: u16) -> u8 {
		if side >= 256 { 0 } else { side as u8 }
	}

	/// This image alone as an `.ico` file (for a preview that draws icons as data URLs).
	pub fn to_ico(&self) -> Vec<u8> {
		IconSet {
			images: vec![self.clone()],
		}
		.to_ico()
	}
}

/// The images of one icon, in the order of the file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct IconSet {
	pub images: Vec<IconImage>,
}

impl IconSet {
	/// Reads an `.ico` file. Refuses an empty or oversized file, a bad header, a directory entry
	/// outside the file or overlapping the directory, an image whose size disagrees with its
	/// entry, a DIB with a header other than `BITMAPINFOHEADER`, compression, an odd bit depth,
	/// or fewer bytes than its pixels need, and a PNG without its signature and `IHDR`.
	pub fn parse(data: &[u8]) -> Result<IconSet> {
		if data.len() > MAX_ICO_LEN {
			return Err(Error::TooLarge {
				what: "the icon file",
				len: data.len() as u64,
				limit: MAX_ICO_LEN as u64,
			});
		}
		let reserved = u16_at(data, 0, "the icon header")?;
		let kind = u16_at(data, 2, "the icon header")?;
		let count = u16_at(data, 4, "the icon header")? as u64;
		if reserved != 0 {
			return Err(Error::NotIcon("the reserved field is not 0"));
		}
		if kind != 1 {
			return Err(Error::NotIcon("the type is not 1 (icon)"));
		}
		if count == 0 {
			return Err(Error::NoImages);
		}
		let dir_end = 6 + 16 * count;
		slice(data, 0, dir_end, "the icon directory")?;
		let mut images = Vec::with_capacity(count as usize);
		for index in 0..count as usize {
			let e = 6 + 16 * index as u64;
			let w = u8_at(data, e, "an icon entry")?;
			let h = u8_at(data, e + 1, "an icon entry")?;
			let size = u32_at(data, e + 8, "an icon entry")? as u64;
			let offset = u32_at(data, e + 12, "an icon entry")? as u64;
			let bad = |reason| Error::BadImage { index, reason };
			if size == 0 {
				return Err(bad("its byte count is 0"));
			}
			if offset < dir_end {
				return Err(bad("its data overlaps the directory"));
			}
			let bytes = slice(data, offset, size, "an icon image")?;
			let image = parse_image(bytes, index)?;
			let dir_w = if w == 0 { 256 } else { w as u16 };
			let dir_h = if h == 0 { 256 } else { h as u16 };
			if dir_w != image.width || dir_h != image.height {
				return Err(bad("its directory size disagrees with the image"));
			}
			images.push(image);
		}
		Ok(IconSet { images })
	}

	/// The images whose width is one of `sizes`, in order (for a group that skips sizes).
	pub fn only_sizes(&self, sizes: &[u16]) -> IconSet {
		IconSet {
			images: self
				.images
				.iter()
				.filter(|i| sizes.contains(&i.width))
				.cloned()
				.collect(),
		}
	}

	/// The first 32 by 32, 16-colour DIB image, if any: the one Windows 3.1 shows.
	pub fn classic_16_colour(&self) -> Option<&IconImage> {
		self.images.iter().find(|i| i.is_classic_16_colour())
	}

	/// The total bytes of the images.
	pub fn image_bytes(&self) -> usize {
		self.images.iter().map(|i| i.data.len()).sum()
	}

	/// Writes the set as an `.ico` file: header, directory, then the images in order.
	pub fn to_ico(&self) -> Vec<u8> {
		let count = self.images.len();
		let mut out = Vec::with_capacity(6 + 16 * count + self.image_bytes());
		out.extend_from_slice(&0u16.to_le_bytes());
		out.extend_from_slice(&1u16.to_le_bytes());
		out.extend_from_slice(&(count as u16).to_le_bytes());
		let mut offset = 6 + 16 * count;
		for i in &self.images {
			out.push(IconImage::dir_byte(i.width));
			out.push(IconImage::dir_byte(i.height));
			out.push(i.colour_count());
			out.push(0);
			out.extend_from_slice(&1u16.to_le_bytes());
			out.extend_from_slice(&i.bit_count.to_le_bytes());
			out.extend_from_slice(&(i.data.len() as u32).to_le_bytes());
			out.extend_from_slice(&(offset as u32).to_le_bytes());
			offset += i.data.len();
		}
		for i in &self.images {
			out.extend_from_slice(&i.data);
		}
		out
	}
}

/// Reads one image's own header and checks it is whole.
pub(crate) fn parse_image(bytes: &[u8], index: usize) -> Result<IconImage> {
	let bad = |reason| Error::BadImage { index, reason };
	if bytes.starts_with(&PNG_SIGNATURE) {
		return parse_png(bytes, index);
	}
	let header = u32_at(bytes, 0, "an icon image header")?;
	if header != 40 {
		return Err(bad("not a PNG and not a 40-byte BITMAPINFOHEADER"));
	}
	slice(bytes, 0, 40, "an icon image header")?;
	let width = i32_at(bytes, 4, "an icon image header")?;
	let height2 = i32_at(bytes, 8, "an icon image header")?;
	let planes = u16_at(bytes, 12, "an icon image header")?;
	let bits = u16_at(bytes, 14, "an icon image header")?;
	let compression = u32_at(bytes, 16, "an icon image header")?;
	let colours_used = u32_at(bytes, 32, "an icon image header")?;
	if !(1..=MAX_SIDE as i32).contains(&width) {
		return Err(bad("its width is not 1 to 256"));
	}
	if height2 <= 0 || height2 % 2 != 0 || height2 / 2 > MAX_SIDE as i32 {
		return Err(bad("its height is not twice a size of 1 to 256"));
	}
	if planes != 1 {
		return Err(bad("its plane count is not 1"));
	}
	if !matches!(bits, 1 | 4 | 8 | 16 | 24 | 32) {
		return Err(bad("its bit depth is not 1, 4, 8, 16, 24 or 32"));
	}
	if compression != 0 {
		return Err(bad("it is compressed (only BI_RGB is understood)"));
	}
	let (w, h) = (width as u64, (height2 / 2) as u64);
	let palette = if bits <= 8 {
		let full = 1u64 << bits;
		if colours_used == 0 {
			full
		} else if colours_used as u64 > full {
			return Err(bad("its palette is larger than its bit depth allows"));
		} else {
			colours_used as u64
		}
	} else {
		0
	};
	let stride = |bpp: u64| (w * bpp).div_ceil(32) * 4;
	let need = 40 + palette * 4 + stride(bits as u64) * h + stride(1) * h;
	if (bytes.len() as u64) < need {
		return Err(bad("it has fewer bytes than its pixels and mask need"));
	}
	Ok(IconImage {
		width: w as u16,
		height: h as u16,
		bit_count: bits,
		format: ImageFormat::Bmp,
		data: bytes.to_vec(),
	})
}

fn parse_png(bytes: &[u8], index: usize) -> Result<IconImage> {
	let bad = |reason| Error::BadImage { index, reason };
	// Signature, then the IHDR chunk: length 13, "IHDR", width, height, depth, colour type.
	let len = slice(bytes, 8, 4, "a PNG header")?;
	let tag = slice(bytes, 12, 4, "a PNG header")?;
	if len != [0, 0, 0, 13] || tag != b"IHDR" {
		return Err(bad("the PNG does not start with IHDR"));
	}
	let be = |o: u64| -> Result<u32> {
		let b = slice(bytes, o, 4, "a PNG header")?;
		Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
	};
	let width = be(16)?;
	let height = be(20)?;
	let depth = u8_at(bytes, 24, "a PNG header")? as u16;
	let colour = u8_at(bytes, 25, "a PNG header")?;
	if !(1..=MAX_SIDE as u32).contains(&width) || !(1..=MAX_SIDE as u32).contains(&height) {
		return Err(bad("the PNG is not 1 to 256 pixels each way"));
	}
	let channels = match colour {
		0 | 3 => 1,
		2 => 3,
		4 => 2,
		6 => 4,
		_ => return Err(bad("the PNG colour type is unknown")),
	};
	if !matches!(depth, 1 | 2 | 4 | 8 | 16) {
		return Err(bad("the PNG bit depth is unknown"));
	}
	Ok(IconImage {
		width: width as u16,
		height: height as u16,
		bit_count: depth * channels,
		format: ImageFormat::Png,
		data: bytes.to_vec(),
	})
}

#[cfg(test)]
pub(crate) mod tests {
	use super::*;

	/// A DIB icon image of the given size and depth, filled with `fill`.
	pub(crate) fn dib(side: u16, bits: u16, fill: u8) -> Vec<u8> {
		let (w, h) = (side as u32, side as u32);
		let palette = if bits <= 8 { 1u32 << bits } else { 0 };
		let stride = |bpp: u32| (w * bpp).div_ceil(32) * 4;
		let mut out = Vec::new();
		out.extend_from_slice(&40u32.to_le_bytes());
		out.extend_from_slice(&(w as i32).to_le_bytes());
		out.extend_from_slice(&((h * 2) as i32).to_le_bytes());
		out.extend_from_slice(&1u16.to_le_bytes());
		out.extend_from_slice(&bits.to_le_bytes());
		out.extend_from_slice(&[0; 24]);
		out.resize(out.len() + palette as usize * 4, 0x40);
		out.resize(out.len() + (stride(bits as u32) * h) as usize, fill);
		out.resize(out.len() + (stride(1) * h) as usize, 0);
		out
	}

	pub(crate) fn set(images: &[(u16, u16)]) -> IconSet {
		IconSet {
			images: images
				.iter()
				.enumerate()
				.map(|(n, &(side, bits))| parse_image(&dib(side, bits, n as u8 + 1), n).unwrap())
				.collect(),
		}
	}

	#[test]
	fn a_written_set_reads_back() {
		let s = set(&[(32, 4), (16, 8), (48, 32)]);
		let back = IconSet::parse(&s.to_ico()).unwrap();
		assert_eq!(back, s);
		assert_eq!(
			back.images[0].data.len(),
			744,
			"32x32x4 is the fixed Win16 size"
		);
		assert!(back.images[0].is_classic_16_colour());
		assert_eq!(back.classic_16_colour(), Some(&back.images[0]));
		assert_eq!(back.only_sizes(&[16]).images.len(), 1);
	}

	#[test]
	fn bad_directories_are_refused() {
		let good = set(&[(16, 4)]).to_ico();
		let mut v = good.clone();
		v[0] = 1;
		assert!(matches!(IconSet::parse(&v), Err(Error::NotIcon(_))));
		let mut v = good.clone();
		v[2] = 2;
		assert!(matches!(IconSet::parse(&v), Err(Error::NotIcon(_))));
		let mut v = good.clone();
		v[4] = 0;
		assert_eq!(IconSet::parse(&v), Err(Error::NoImages));
		let mut v = good.clone();
		v[4] = 0xFF;
		v[5] = 0xFF;
		assert!(matches!(IconSet::parse(&v), Err(Error::Truncated { .. })));
		let mut v = good.clone();
		v[6] = 32; // directory says 32, image is 16
		assert!(matches!(IconSet::parse(&v), Err(Error::BadImage { .. })));
		let mut v = good.clone();
		v[18..22].copy_from_slice(&4u32.to_le_bytes()); // offset inside the directory
		assert!(matches!(IconSet::parse(&v), Err(Error::BadImage { .. })));
		let mut v = good.clone();
		v[14..18].copy_from_slice(&u32::MAX.to_le_bytes()); // size past the end
		assert!(matches!(IconSet::parse(&v), Err(Error::Truncated { .. })));
		assert!(IconSet::parse(&vec![0; MAX_ICO_LEN + 1]).is_err());
	}

	#[test]
	fn png_images_take_their_size_and_depth_from_ihdr() {
		let mut png = PNG_SIGNATURE.to_vec();
		png.extend_from_slice(&13u32.to_be_bytes());
		png.extend_from_slice(b"IHDR");
		png.extend_from_slice(&256u32.to_be_bytes());
		png.extend_from_slice(&256u32.to_be_bytes());
		png.extend_from_slice(&[8, 6, 0, 0, 0]);
		png.extend_from_slice(&[0; 4]);
		let i = parse_image(&png, 0).unwrap();
		assert_eq!(
			(i.width, i.height, i.bit_count, i.format),
			(256, 256, 32, ImageFormat::Png)
		);
		assert_eq!(i.colour_count(), 0);
		let back = IconSet::parse(&i.to_ico()).unwrap();
		assert_eq!(back.images[0], i);
	}
}
