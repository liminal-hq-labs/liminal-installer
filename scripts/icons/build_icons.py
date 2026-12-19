#!/usr/bin/env python3
# Turns the rendered icon PNGs into the committed rasters and .ico files, and draws review sheets of what each .ico holds.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT

"""Usage:
    build_icons.py build RENDERS OUT     RENDERS holds <icon>-<size>.png from rsvg-convert; writes OUT
    build_icons.py sheet OUT.png ICO...  each .ico's entries, decoded and enlarged with no smoothing,
                                         on the light, dark and Afterglow grounds

scripts/render-icons.sh runs both; see docs/icons.md for what each file is for.
"""

from __future__ import annotations

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from icon_files import (  # noqa: E402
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
	to_standard_16,
	write_ico,
	write_png,
)

PNG_SIZES = [16, 32, 48, 64, 128, 256]
ICONS = ["installer", "uninstaller", "document", "studio"]

# The .ico files: which icon each holds. The studio icon is PNG only; Tauri makes its own .ico.
ICO_FILES = {"installer": "installer", "uninstaller": "uninstaller", "document": "document"}
WIN31_FILES = {"installer-win31": "installer", "uninstaller-win31": "uninstaller"}

BLACK, MAROON, GREEN, OLIVE, RED, LIME, YELLOW, SILVER, GREY, WHITE = 0, 1, 2, 3, 9, 10, 11, 7, 8, 15


def hex_colour(text):
	return (int(text[0:2], 16), int(text[2:4], 16), int(text[4:6], 16))


def hints_from(table):
	return {hex_colour(key): value for key, value in table.items()}


# Which of the 16 standard colours each master colour becomes in the 4-bit entries (see to_standard_16).
BOX_HINTS = {
	"1a1410": BLACK,  # outline
	"2a1a10": MAROON,  # inside the box
	"3a1e14": MAROON,
	"5a2a1c": MAROON,
	"7a2a1c": MAROON,  # the doorway's outline
	"ffd8a0": YELLOW,  # the front, its top light and its gradient
	"ffd096": YELLOW,
	"ffc36e": YELLOW,
	"ffaa40": YELLOW,
	"d9862c": YELLOW,
	"c47a26": OLIVE,  # the front's shade at 16 px, and the flaps
	"e89a3c": OLIVE,
	"b8722a": OLIVE,
	"f43f5e": RED,  # the doorway
	"ffb08a": RED,
	"b82e48": MAROON,
}
HINTS = {
	"installer": hints_from(dict(BOX_HINTS, d9f99d=LIME, a3e635=LIME, **{"65a30d": GREEN, "4d7c0f": GREEN})),
	"uninstaller": hints_from(dict(BOX_HINTS, fecdd3=RED, **{"9e2a3f": MAROON})),
	"document": hints_from(
		{"1a1410": BLACK, "ffffff": WHITE, "f4f4f8": WHITE, "e0e0e8": WHITE, "b4bfce": SILVER, "8d97a8": GREY, "ffaa40": RED}
	),
}

# Review grounds: Adwaita light, Adwaita dark and the Afterglow Dusk taskbar.
GROUNDS = [(0xF6, 0xF5, 0xF4), (0x24, 0x24, 0x24), (0x12, 0x12, 0x1F)]


def load(renders, icon, size):
	with open(os.path.join(renders, "%s-%d.png" % (icon, size)), "rb") as handle:
		image = read_png(handle.read())
	if (image.width, image.height) != (size, size):
		raise SystemExit("%s-%d.png is %dx%d" % (icon, size, image.width, image.height))
	return image


def bmp_entries(image, hints):
	"""The 4-bit, 8-bit and 32-bit BMP entries for one image."""
	size = image.width
	four = bmp_indexed(image, to_standard_16(image, hints), STANDARD_16, 4)
	palette = median_cut_palette(image)
	eight = bmp_indexed(image, to_palette(image, palette), palette, 8)
	return {
		4: IconEntry(size, size, 4, False, four),
		8: IconEntry(size, size, 8, False, eight),
		32: IconEntry(size, size, 32, False, bmp_32(image)),
	}


def build_ico(renders, icon, png_256):
	"""The 32x32 4-bit entry first (what Windows 3.x and naive readers take), then 4, 8 and 32 bits at 16, 32 and 48 px, then the 256 px PNG."""
	by_size = {size: bmp_entries(load(renders, icon, size), HINTS[icon]) for size in (16, 32, 48)}
	entries = [by_size[32][4]]
	for bits in (4, 8, 32):
		for size in (16, 32, 48):
			if (size, bits) != (32, 4):
				entries.append(by_size[size][bits])
	entries.append(IconEntry(256, 256, 32, True, png_256))
	return write_ico(entries)


def build(renders, out):
	os.makedirs(out, exist_ok=True)
	written = {}
	for icon in ICONS:
		for size in PNG_SIZES:
			data = write_png(load(renders, icon, size))
			written["%s-%d.png" % (icon, size)] = data
	for name, icon in ICO_FILES.items():
		written[name + ".ico"] = build_ico(renders, icon, written["%s-256.png" % icon])
	for name, icon in WIN31_FILES.items():
		image = load(renders, icon, 32)
		entry = IconEntry(32, 32, 4, False, bmp_indexed(image, to_standard_16(image, HINTS[icon]), STANDARD_16, 4))
		written[name + ".ico"] = write_ico([entry])
	for name in sorted(written):
		with open(os.path.join(out, name), "wb") as handle:
			handle.write(written[name])
	print("build_icons: wrote %d files to %s" % (len(written), out))


def blend(pixel, ground):
	alpha = pixel[3]
	return tuple((pixel[channel] * alpha + ground[channel] * (255 - alpha) + 127) // 255 for channel in range(3)) + (255,)


def sheet(out_path, ico_paths):
	"""One band per .ico and ground; each entry is enlarged to a 192 px cell (16 px by 12, 32 by 6, 48 by 4, 256 halved)."""
	cell, gap = 192, 16
	rows = []
	for path in ico_paths:
		with open(path, "rb") as handle:
			entries = read_ico(handle.read())
		decoded = [decode_entry(entry) for entry in entries]
		rows.append(decoded)
	columns = max(len(row) for row in rows)
	width = gap + columns * (cell + gap)
	band = cell + 2 * gap
	height = band * len(rows) * len(GROUNDS)
	canvas = []
	for row in rows:
		for ground in GROUNDS:
			band_pixels = [[ground + (255,)] * width for _ in range(band)]
			for column, image in enumerate(row):
				left = gap + column * (cell + gap)
				for y in range(cell):
					source_y = y * image.height // cell
					for x in range(cell):
						pixel = image.pixels[source_y * image.width + x * image.width // cell]
						band_pixels[gap + y][left + x] = blend(pixel, ground)
			canvas += band_pixels
	flat = [pixel for line in canvas for pixel in line]
	with open(out_path, "wb") as handle:
		handle.write(write_png(Image(width, height, flat)))
	print("build_icons: drew %s" % out_path)


def main(arguments):
	if len(arguments) == 3 and arguments[0] == "build":
		build(arguments[1], arguments[2])
	elif len(arguments) >= 3 and arguments[0] == "sheet":
		sheet(arguments[1], arguments[2:])
	else:
		raise SystemExit(__doc__)


if __name__ == "__main__":
	main(sys.argv[1:])
