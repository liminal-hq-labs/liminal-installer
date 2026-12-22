// Reads one picture out of an `.ico` file, for the window and taskbar icon.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

/// A picture: straight RGBA, row by row from the top.
#[derive(Debug, PartialEq, Eq)]
pub struct Image {
	pub width: u32,
	pub height: u32,
	pub rgba: Vec<u8>,
}

/// The size a window's icon is drawn from: large enough for the taskbar at 200 percent.
const WANTED: u32 = 48;

fn u16_at(bytes: &[u8], at: usize) -> Option<u32> {
	Some(u32::from(u16::from_le_bytes(
		bytes.get(at..at + 2)?.try_into().ok()?,
	)))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
	Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

/// The 32-bit or PNG entry nearest 48 pixels. Palette entries are passed over, and a file with none
/// that can be read gives `None`.
pub fn decode(bytes: &[u8]) -> Option<Image> {
	if bytes.get(..4)? != [0, 0, 1, 0] {
		return None;
	}
	let count = u16_at(bytes, 4)? as usize;
	let mut entries: Vec<(u32, &[u8])> = (0..count.min(64))
		.filter_map(|i| {
			let at = 6 + i * 16;
			let size = match *bytes.get(at)? {
				0 => 256,
				n => u32::from(n),
			};
			let len = u32_at(bytes, at + 8)? as usize;
			let from = u32_at(bytes, at + 12)? as usize;
			Some((size, bytes.get(from..from.checked_add(len)?)?))
		})
		.collect();
	entries.sort_by_key(|(size, _)| (size.abs_diff(WANTED), u32::MAX - size));
	entries.into_iter().find_map(|(_, data)| {
		if data.starts_with(b"\x89PNG") {
			png_image(data)
		} else {
			dib_image(data)
		}
	})
}

fn png_image(data: &[u8]) -> Option<Image> {
	let mut reader = png::Decoder::new(std::io::Cursor::new(data))
		.read_info()
		.ok()?;
	if reader.info().width > 1024 || reader.info().height > 1024 {
		return None;
	}
	let mut rgba = vec![0; reader.output_buffer_size()];
	let info = reader.next_frame(&mut rgba).ok()?;
	if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
		return None;
	}
	rgba.truncate(info.buffer_size());
	Some(Image {
		width: info.width,
		height: info.height,
		rgba,
	})
}

/// A 32-bit bitmap with no compression: BGRA rows from the bottom, the mask after them unused.
fn dib_image(data: &[u8]) -> Option<Image> {
	let header = u32_at(data, 0)? as usize;
	let width = u32_at(data, 4)?;
	// The height counts the mask as well as the picture.
	let height = u32_at(data, 8)? / 2;
	if header < 40 || u16_at(data, 14)? != 32 || u32_at(data, 16)? != 0 {
		return None;
	}
	if width == 0 || height == 0 || width > 256 || height > 256 {
		return None;
	}
	let row = width as usize * 4;
	let pixels = data.get(header..header + row * height as usize)?;
	let mut rgba = Vec::with_capacity(pixels.len());
	for line in pixels.chunks_exact(row).rev() {
		for p in line.as_chunks::<4>().0 {
			rgba.extend_from_slice(&[p[2], p[1], p[0], p[3]]);
		}
	}
	Some(Image {
		width,
		height,
		rgba,
	})
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_bundled_setup_icon_gives_a_48_pixel_picture() {
		let bytes = include_bytes!("../../../assets/icons/dist/installer.ico");
		let image = decode(bytes).expect("a picture");
		assert_eq!((image.width, image.height), (48, 48));
		assert_eq!(image.rgba.len(), 48 * 48 * 4);
		assert!(image.rgba.as_chunks::<4>().0.iter().any(|p| p[3] == 255));
	}

	#[test]
	fn a_damaged_file_gives_nothing() {
		assert_eq!(decode(b""), None);
		assert_eq!(
			decode(&[0, 0, 1, 0, 9, 0, 32, 32, 0, 0, 0, 0, 0, 0, 0, 0]),
			None
		);
	}
}
