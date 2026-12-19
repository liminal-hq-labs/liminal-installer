# Tests the icon files: the committed .ico and PNG files in assets/icons/dist, and the reader and writers that make them.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT

"""Run with: python3 -I -m unittest discover -s scripts/icons -p 'test_*.py'

Budgets: an .ico with 4-bit, 8-bit and 32-bit entries at 16, 32 and 48 px holds 25,064 bytes of
BMP data whatever the art (the sizes are fixed by the format), so the budget is on the 256 px PNG
entry: 32 KiB, and 64 KiB for the whole file. The art is flat shapes and two gradients, which
compress to about 9 KiB today, so the budget leaves room for richer art without letting a
photograph-like master or a lost compression step through. A Windows 3.1 .ico has one 32 by 32
4-bit entry, which is always 766 bytes.
"""

from __future__ import annotations

import os
import random
import struct
import sys
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import build_icons  # noqa: E402
from icon_files import (  # noqa: E402
	MASK_ALPHA_THRESHOLD,
	STANDARD_16,
	IconEntry,
	Image,
	bmp_32,
	bmp_indexed,
	decode_entry,
	median_cut_palette,
	read_ico,
	read_png,
	to_palette,
	write_ico,
	write_png,
)

DIST = os.path.join(HERE, "..", "..", "assets", "icons", "dist")

ICO_BUDGET = 64 * 1024
PNG_ENTRY_BUDGET = 32 * 1024
WIN31_SIZE = 766

# (size, bits per pixel, PNG) in file order: the 32 px 4-bit entry first, then by depth and size, then the PNG.
FULL_ICO_ENTRIES = [
	(32, 4, False),
	(16, 4, False),
	(48, 4, False),
	(16, 8, False),
	(32, 8, False),
	(48, 8, False),
	(16, 32, False),
	(32, 32, False),
	(48, 32, False),
	(256, 32, True),
]


def read_dist(name):
	with open(os.path.join(DIST, name), "rb") as handle:
		return handle.read()


def sample_image(size, seed):
	"""A deterministic test image: a soft disc on transparency, with noise so it has many colours."""
	generator = random.Random(seed)
	pixels = []
	centre = (size - 1) / 2
	for y in range(size):
		for x in range(size):
			distance = ((x - centre) ** 2 + (y - centre) ** 2) ** 0.5 / (size / 2)
			alpha = 255 if distance < 0.8 else (0 if distance > 1 else int(255 * (1 - distance) / 0.2))
			pixels.append((generator.randrange(256), generator.randrange(256), (x * 255) // max(size - 1, 1), alpha))
	return Image(size, size, pixels)


def mask_of(image):
	return [pixel[3] >= MASK_ALPHA_THRESHOLD for pixel in image.pixels]


class CommittedIcons(unittest.TestCase):
	def test_full_icons_hold_every_entry_and_decode(self):
		for name in build_icons.ICO_FILES:
			with self.subTest(icon=name):
				data = read_dist(name + ".ico")
				entries = read_ico(data)
				self.assertEqual([(entry.width, entry.bits_per_pixel, entry.is_png) for entry in entries], FULL_ICO_ENTRIES)
				decoded = {}
				for entry in entries:
					image = decode_entry(entry)
					self.assertEqual((image.width, image.height), (entry.width, entry.height))
					self.assertTrue(any(pixel[3] for pixel in image.pixels), "entry is empty")
					self.assertTrue(any(not pixel[3] for pixel in image.pixels), "entry has no transparency")
					decoded[(entry.width, entry.bits_per_pixel)] = image
				for size in (16, 32, 48):
					four = decoded[(size, 4)]
					self.assertTrue({pixel[:3] for pixel in four.pixels} <= set(STANDARD_16))
					# Every depth of one size shares one mask.
					self.assertEqual(mask_of(four), mask_of(decoded[(size, 8)]))
					self.assertEqual(mask_of(four), mask_of(decoded[(size, 32)]))
				png_entry = entries[-1]
				self.assertEqual(png_entry.data, read_dist(name + "-256.png"))
				self.assertLessEqual(len(png_entry.data), PNG_ENTRY_BUDGET)
				self.assertLessEqual(len(data), ICO_BUDGET)

	def test_windows_31_icons_are_one_32_px_16_colour_image(self):
		for name in build_icons.WIN31_FILES:
			with self.subTest(icon=name):
				data = read_dist(name + ".ico")
				self.assertEqual(len(data), WIN31_SIZE)
				entries = read_ico(data)
				self.assertEqual([(entry.width, entry.height, entry.bits_per_pixel, entry.is_png) for entry in entries], [(32, 32, 4, False)])
				image = decode_entry(entries[0])
				self.assertTrue({pixel[:3] for pixel in image.pixels} <= set(STANDARD_16))
				# The same image as the first entry of the full icon.
				full = read_ico(read_dist(build_icons.WIN31_FILES[name] + ".ico"))
				self.assertEqual(entries[0].data, full[0].data)

	def test_pngs_are_every_size_of_every_icon(self):
		for icon in build_icons.ICONS:
			for size in build_icons.PNG_SIZES:
				with self.subTest(icon=icon, size=size):
					image = read_png(read_dist("%s-%d.png" % (icon, size)))
					self.assertEqual((image.width, image.height), (size, size))

	def test_the_small_masters_keep_to_sixteen_colours(self):
		for icon in ("installer", "uninstaller", "document"):
			with self.subTest(icon=icon):
				image = read_png(read_dist(icon + "-16.png"))
				colours = {pixel[:3] for pixel in image.pixels if pixel[3] == 255}
				self.assertLessEqual(len(colours), 16)
				self.assertTrue(all(pixel[3] in (0, 255) for pixel in image.pixels), "16 px image has soft edges")


class Formats(unittest.TestCase):
	def test_png_round_trip(self):
		image = sample_image(37, seed=1)
		data = write_png(image)
		self.assertEqual(read_png(data), image)
		self.assertEqual(write_png(image), data)

	def test_ico_round_trip_at_every_depth(self):
		for size in (16, 32, 48, 37):
			with self.subTest(size=size):
				image = sample_image(size, seed=size)
				palette = median_cut_palette(image)
				self.assertLessEqual(len(palette), 256)
				self.assertEqual(palette[0], (0, 0, 0))
				indices = to_palette(image, palette)
				four_indices = [0 if not opaque else 15 for opaque in mask_of(image)]
				entries = [
					IconEntry(size, size, 4, False, bmp_indexed(image, four_indices, STANDARD_16, 4)),
					IconEntry(size, size, 8, False, bmp_indexed(image, indices, palette, 8)),
					IconEntry(size, size, 32, False, bmp_32(image)),
				]
				read_back = read_ico(write_ico(entries))
				self.assertEqual([entry.data for entry in read_back], [entry.data for entry in entries])
				four, eight, full = (decode_entry(entry) for entry in read_back)
				self.assertEqual(mask_of(four), mask_of(image))
				self.assertEqual([pixel[:3] for pixel in eight.pixels], [palette[index] for index in indices])
				for original, decoded in zip(image.pixels, full.pixels):
					if original[3] >= MASK_ALPHA_THRESHOLD:
						self.assertEqual(decoded, original)
					else:
						self.assertEqual(decoded, (0, 0, 0, original[3]))

	def test_a_256_px_entry_is_written_as_width_zero(self):
		png = write_png(sample_image(256, seed=2))
		data = write_ico([IconEntry(256, 256, 32, True, png)])
		self.assertEqual(data[6:8], b"\x00\x00")
		self.assertEqual(read_ico(data)[0].width, 256)

	def test_median_cut_is_deterministic(self):
		image = sample_image(48, seed=3)
		self.assertEqual(median_cut_palette(image), median_cut_palette(Image(48, 48, list(image.pixels))))

	def test_reader_refuses_broken_files(self):
		image = sample_image(16, seed=4)
		good = write_ico([IconEntry(16, 16, 32, False, bmp_32(image)), IconEntry(16, 16, 32, False, bmp_32(image))])
		with self.assertRaises(ValueError):
			read_ico(good[:20])
		with self.assertRaises(ValueError):
			read_ico(good[:-1])
		overlapping = bytearray(good)
		struct.pack_into("<I", overlapping, 6 + 16 + 12, struct.unpack_from("<I", good, 6 + 12)[0])
		with self.assertRaises(ValueError):
			read_ico(bytes(overlapping))
		wrong_size = bytearray(good)
		wrong_size[6] = 32
		with self.assertRaises(ValueError):
			read_ico(bytes(wrong_size))
		not_icon = bytearray(good)
		not_icon[2] = 2
		with self.assertRaises(ValueError):
			read_ico(bytes(not_icon))


if __name__ == "__main__":
	unittest.main()
