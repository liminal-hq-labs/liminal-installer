// Turns an icon image into a PNG the web view can always draw.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! An `.ico` holds DIB images (4, 8 and 32 bits with a 1-bit mask) and PNG files. Whether a web
//! view draws an `image/x-icon` data URL depends on the engine, so the Studio draws every image
//! as PNG: a PNG entry is passed through, a DIB is decoded to RGBA and written as an uncompressed
//! PNG (an icon is at most 48 by 48 here, so the size does not matter). No dependency.

use li_stamp::{IconImage, ImageFormat};

/// The PNG bytes of one icon image, or `None` when a DIB is not one the decoder knows.
pub fn png_of(image: &IconImage) -> Option<Vec<u8>> {
	match image.format {
		ImageFormat::Png => Some(image.data.clone()),
		ImageFormat::Bmp => {
			let (width, height, rgba) = decode_dib(&image.data)?;
			Some(encode_png(width, height, &rgba))
		}
	}
}

fn le16(b: &[u8], at: usize) -> Option<usize> {
	Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?) as usize)
}

fn le32(b: &[u8], at: usize) -> Option<i64> {
	Some(i64::from(i32::from_le_bytes(
		b.get(at..at + 4)?.try_into().ok()?,
	)))
}

/// Width, height and RGBA rows (top down) of an icon DIB: a `BITMAPINFOHEADER` with a doubled
/// height, the palette for 8 bits or fewer, the colour rows and the 1-bit mask, bottom up.
fn decode_dib(data: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
	let header = le32(data, 0)? as usize;
	if header < 40 {
		return None;
	}
	let width = usize::try_from(le32(data, 4)?).ok()?;
	let height = usize::try_from(le32(data, 8)?).ok()? / 2;
	let bits = le16(data, 14)?;
	if width == 0 || height == 0 || width > 256 || height > 256 || le32(data, 16)? != 0 {
		return None;
	}
	let palette_len = match bits {
		1 | 4 | 8 => match le32(data, 32)? {
			0 => 1usize << bits,
			n => usize::try_from(n).ok()?.min(1 << bits),
		},
		24 | 32 => 0,
		_ => return None,
	};
	let palette: Vec<[u8; 3]> = (0..palette_len)
		.map(|i| {
			let at = header + i * 4;
			Some([*data.get(at + 2)?, *data.get(at + 1)?, *data.get(at)?])
		})
		.collect::<Option<_>>()?;
	let colour_at = header + palette_len * 4;
	let stride = (width * bits).div_ceil(32) * 4;
	let mask_at = colour_at + stride * height;
	let mask_stride = width.div_ceil(32) * 4;
	let mut rgba = vec![0u8; width * height * 4];
	let mut any_alpha = false;
	for y in 0..height {
		let row = colour_at + (height - 1 - y) * stride;
		let mask_row = mask_at + (height - 1 - y) * mask_stride;
		for x in 0..width {
			let (rgb, alpha) = match bits {
				32 => {
					let p = data.get(row + x * 4..row + x * 4 + 4)?;
					any_alpha |= p[3] != 0;
					([p[2], p[1], p[0]], p[3])
				}
				24 => {
					let p = data.get(row + x * 3..row + x * 3 + 3)?;
					([p[2], p[1], p[0]], 255)
				}
				_ => {
					let byte = *data.get(row + x * bits / 8)?;
					let shift = 8 - bits - (x * bits) % 8;
					let index = usize::from(byte >> shift) & ((1 << bits) - 1);
					(*palette.get(index)?, 255)
				}
			};
			let transparent = data
				.get(mask_row + x / 8)
				.is_some_and(|m| m & (0x80 >> (x % 8)) != 0);
			let at = (y * width + x) * 4;
			rgba[at..at + 3].copy_from_slice(&rgb);
			rgba[at + 3] = if transparent { 0 } else { alpha };
		}
	}
	// A 32-bit image whose alpha is all zero is one an old tool wrote: the mask says what shows.
	if bits == 32 && !any_alpha {
		for y in 0..height {
			let mask_row = mask_at + (height - 1 - y) * mask_stride;
			for x in 0..width {
				let clear = data
					.get(mask_row + x / 8)
					.is_some_and(|m| m & (0x80 >> (x % 8)) != 0);
				rgba[(y * width + x) * 4 + 3] = if clear { 0 } else { 255 };
			}
		}
	}
	Some((width as u32, height as u32, rgba))
}

fn crc32(bytes: &[u8]) -> u32 {
	let mut crc = !0u32;
	for &byte in bytes {
		crc ^= u32::from(byte);
		for _ in 0..8 {
			crc = if crc & 1 != 0 {
				(crc >> 1) ^ 0xEDB8_8320
			} else {
				crc >> 1
			};
		}
	}
	!crc
}

fn adler32(bytes: &[u8]) -> u32 {
	let (mut a, mut b) = (1u32, 0u32);
	for &byte in bytes {
		a = (a + u32::from(byte)) % 65521;
		b = (b + a) % 65521;
	}
	(b << 16) | a
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], body: &[u8]) {
	out.extend_from_slice(&(body.len() as u32).to_be_bytes());
	let start = out.len();
	out.extend_from_slice(kind);
	out.extend_from_slice(body);
	let crc = crc32(&out[start..]);
	out.extend_from_slice(&crc.to_be_bytes());
}

/// An 8-bit RGBA PNG whose pixel data is stored, not compressed.
pub fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
	let mut raw = Vec::with_capacity(rgba.len() + height as usize);
	for row in rgba.chunks(width as usize * 4) {
		raw.push(0);
		raw.extend_from_slice(row);
	}
	let mut zlib = vec![0x78, 0x01];
	let mut blocks = raw.chunks(65535).peekable();
	while let Some(block) = blocks.next() {
		zlib.push(u8::from(blocks.peek().is_none()));
		zlib.extend_from_slice(&(block.len() as u16).to_le_bytes());
		zlib.extend_from_slice(&(!(block.len() as u16)).to_le_bytes());
		zlib.extend_from_slice(block);
	}
	zlib.extend_from_slice(&adler32(&raw).to_be_bytes());
	let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
	let mut ihdr = Vec::new();
	ihdr.extend_from_slice(&width.to_be_bytes());
	ihdr.extend_from_slice(&height.to_be_bytes());
	ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
	chunk(&mut out, b"IHDR", &ihdr);
	chunk(&mut out, b"IDAT", &zlib);
	chunk(&mut out, b"IEND", &[]);
	out
}

#[cfg(test)]
mod tests {
	use super::*;
	use li_stamp::IconSet;

	fn bundled(bytes: &[u8]) -> IconSet {
		IconSet::parse(bytes).unwrap()
	}

	#[test]
	fn every_bundled_image_becomes_a_png_of_its_size() {
		let set = bundled(li_build::identity::DEFAULT_SETUP_ICON);
		assert!(set.images.len() >= 9);
		for image in &set.images {
			let png = png_of(image).unwrap_or_else(|| panic!("{}x{}", image.width, image.height));
			assert_eq!(&png[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
			if image.format == ImageFormat::Bmp {
				assert_eq!(
					u32::from_be_bytes(png[16..20].try_into().unwrap()),
					u32::from(image.width)
				);
				assert_eq!(
					u32::from_be_bytes(png[20..24].try_into().unwrap()),
					u32::from(image.height)
				);
			}
		}
	}

	#[test]
	fn a_bundled_image_has_opaque_and_transparent_pixels() {
		let set = bundled(li_build::identity::DEFAULT_SETUP_ICON);
		for image in set.images.iter().filter(|i| i.format == ImageFormat::Bmp) {
			let (_, _, rgba) = decode_dib(&image.data).unwrap();
			let opaque = rgba.chunks(4).filter(|p| p[3] == 255).count();
			let clear = rgba.chunks(4).filter(|p| p[3] == 0).count();
			assert!(
				opaque > 20,
				"{}x{} {}-bit",
				image.width,
				image.height,
				image.bit_count
			);
			assert!(
				clear > 0,
				"{}x{} {}-bit",
				image.width,
				image.height,
				image.bit_count
			);
		}
	}

	#[test]
	fn the_checksums_match_known_values() {
		assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
		assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
	}

	#[test]
	fn a_truncated_image_is_refused_not_a_panic() {
		let set = bundled(li_build::identity::DEFAULT_SETUP_ICON);
		let mut image = set.images[0].clone();
		image.data.truncate(60);
		assert!(png_of(&image).is_none());
	}
}
