# Reads and writes the files the icon build makes: RGBA PNGs and Windows .ico containers with 4-bit, 8-bit and 32-bit BMP entries and a PNG entry.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT

"""Standard library only, so the build and its test run on any Python 3.10 or later.

An image here is an `Image`: a width, a height and `pixels`, a list of (red, green, blue, alpha)
tuples row by row from the top. The .ico layout is in docs/icons.md; in short:

    ICONDIR         6 bytes: reserved 0, type 1, entry count
    ICONDIRENTRY   16 bytes each: width, height (0 means 256), colour count (16 for 4-bit, else 0),
                   reserved 0, planes 1, bits per pixel, byte count, offset from the file's start
    images          a BMP entry is a BITMAPINFOHEADER (40 bytes, height doubled), the palette
                    (4-bit and 8-bit only, BGRX), the colour rows bottom up and the 1-bit AND mask
                    rows bottom up, every row padded to 4 bytes; a PNG entry is a whole PNG file

Every function is deterministic: the same image gives the same bytes.
"""

from __future__ import annotations

import struct
import zlib
from dataclasses import dataclass

PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"

# Below this alpha a pixel is transparent in the AND mask of a BMP entry.
MASK_ALPHA_THRESHOLD = 128

# The Windows 16-colour palette in its standard order (the VGA colours every Windows from 3.0 shows).
STANDARD_16 = [
	(0x00, 0x00, 0x00),  # 0 black (also the colour under the mask)
	(0x80, 0x00, 0x00),  # 1 maroon
	(0x00, 0x80, 0x00),  # 2 green
	(0x80, 0x80, 0x00),  # 3 olive
	(0x00, 0x00, 0x80),  # 4 navy
	(0x80, 0x00, 0x80),  # 5 purple
	(0x00, 0x80, 0x80),  # 6 teal
	(0xC0, 0xC0, 0xC0),  # 7 silver
	(0x80, 0x80, 0x80),  # 8 grey
	(0xFF, 0x00, 0x00),  # 9 red
	(0x00, 0xFF, 0x00),  # 10 lime
	(0xFF, 0xFF, 0x00),  # 11 yellow
	(0x00, 0x00, 0xFF),  # 12 blue
	(0xFF, 0x00, 0xFF),  # 13 fuchsia
	(0x00, 0xFF, 0xFF),  # 14 aqua
	(0xFF, 0xFF, 0xFF),  # 15 white
]


@dataclass
class Image:
	width: int
	height: int
	pixels: list  # (red, green, blue, alpha) tuples, row by row from the top

	def row(self, y):
		return self.pixels[y * self.width : (y + 1) * self.width]


@dataclass
class IconEntry:
	"""One image of an .ico: its size, bits per pixel, whether it is PNG-compressed, and its bytes."""

	width: int
	height: int
	bits_per_pixel: int
	is_png: bool
	data: bytes


# PNG


def read_png(data: bytes) -> Image:
	"""Decodes a non-interlaced 8-bit PNG of colour type 6 (RGBA) or 2 (RGB), what rsvg-convert and `write_png` make."""
	if data[:8] != PNG_SIGNATURE:
		raise ValueError("not a PNG")
	position = 8
	compressed = b""
	width = height = 0
	channels = 4
	while position < len(data):
		length, kind = struct.unpack(">I4s", data[position : position + 8])
		body = data[position + 8 : position + 8 + length]
		position += 12 + length
		if kind == b"IHDR":
			width, height, depth, colour_type, _, _, interlace = struct.unpack(">IIBBBBB", body)
			if depth != 8 or colour_type not in (2, 6) or interlace != 0:
				raise ValueError("need an 8-bit RGB or RGBA PNG without interlace")
			channels = 4 if colour_type == 6 else 3
		elif kind == b"IDAT":
			compressed += body
		elif kind == b"IEND":
			break
	raw = zlib.decompress(compressed)
	stride = width * channels
	if len(raw) != height * (stride + 1):
		raise ValueError("PNG data is the wrong length")
	previous = bytearray(stride)
	pixels = []
	for y in range(height):
		start = y * (stride + 1)
		filter_type = raw[start]
		line = bytearray(raw[start + 1 : start + 1 + stride])
		for index in range(stride):
			left = line[index - channels] if index >= channels else 0
			up = previous[index]
			up_left = previous[index - channels] if index >= channels else 0
			if filter_type == 1:
				line[index] = (line[index] + left) & 0xFF
			elif filter_type == 2:
				line[index] = (line[index] + up) & 0xFF
			elif filter_type == 3:
				line[index] = (line[index] + (left + up) // 2) & 0xFF
			elif filter_type == 4:
				line[index] = (line[index] + paeth(left, up, up_left)) & 0xFF
			elif filter_type != 0:
				raise ValueError("unknown PNG filter %d" % filter_type)
		for x in range(width):
			sample = line[x * channels : x * channels + channels]
			pixels.append(tuple(sample) if channels == 4 else (sample[0], sample[1], sample[2], 255))
		previous = line
	return Image(width, height, pixels)


def paeth(left, up, up_left):
	estimate = left + up - up_left
	distance_left, distance_up, distance_up_left = abs(estimate - left), abs(estimate - up), abs(estimate - up_left)
	if distance_left <= distance_up and distance_left <= distance_up_left:
		return left
	return up if distance_up <= distance_up_left else up_left


def filter_row(filter_type, line, previous, channels=4):
	out = bytearray(len(line))
	for index in range(len(line)):
		left = line[index - channels] if index >= channels else 0
		up = previous[index]
		up_left = previous[index - channels] if index >= channels else 0
		if filter_type == 0:
			predicted = 0
		elif filter_type == 1:
			predicted = left
		elif filter_type == 2:
			predicted = up
		elif filter_type == 3:
			predicted = (left + up) // 2
		else:
			predicted = paeth(left, up, up_left)
		out[index] = (line[index] - predicted) & 0xFF
	return out


def write_png(image: Image) -> bytes:
	"""An RGBA PNG with no metadata. Each row takes the filter whose output has the smallest sum of absolute values (the usual heuristic), so the bytes depend only on the pixels and zlib."""
	stride = image.width * 4
	previous = bytes(stride)
	raw = bytearray()
	for y in range(image.height):
		line = bytes(value for pixel in image.row(y) for value in pixel)
		best_type, best_row, best_cost = 0, None, None
		for filter_type in range(5):
			candidate = filter_row(filter_type, line, previous)
			cost = sum(value if value < 128 else 256 - value for value in candidate)
			if best_cost is None or cost < best_cost:
				best_type, best_row, best_cost = filter_type, candidate, cost
		raw.append(best_type)
		raw += best_row
		previous = line

	def chunk(kind, body):
		return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body) & 0xFFFFFFFF)

	header = struct.pack(">IIBBBBB", image.width, image.height, 8, 6, 0, 0, 0)
	return PNG_SIGNATURE + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(bytes(raw), 9)) + chunk(b"IEND", b"")


# Colour reduction


def is_opaque(pixel):
	return pixel[3] >= MASK_ALPHA_THRESHOLD


def squared_distance(first, second):
	return (first[0] - second[0]) ** 2 + (first[1] - second[1]) ** 2 + (first[2] - second[2]) ** 2


def nearest_index(colour, palette, first_index=0):
	"""The index of the palette colour nearest `colour`; a tie goes to the lower index."""
	best_index, best_distance = first_index, None
	for index in range(first_index, len(palette)):
		distance = squared_distance(colour, palette[index])
		if best_distance is None or distance < best_distance:
			best_index, best_distance = index, distance
	return best_index


def to_standard_16(image: Image, hints: dict) -> list:
	"""Indices into STANDARD_16, one per pixel. Each opaque pixel takes the hint colour nearest it, and the hint names the standard colour; transparent pixels are 0 (black).

	`hints` maps an (red, green, blue) master colour to a STANDARD_16 index. Plain nearest-colour
	mapping turns the Afterglow orange, the lime arrow and the cream light all into yellow, so each
	icon names, by hand, which of the 16 colours its own colours become.
	"""
	hint_colours = sorted(hints)
	cache = {}
	indices = []
	for pixel in image.pixels:
		if not is_opaque(pixel):
			indices.append(0)
			continue
		colour = pixel[:3]
		if colour not in cache:
			cache[colour] = hints[hint_colours[nearest_index(colour, hint_colours)]]
		indices.append(cache[colour])
	return indices


def median_cut_palette(image: Image, size: int = 256) -> list:
	"""A palette of at most `size` colours for the opaque pixels, with black first for the transparent ones.

	When the image has fewer distinct colours than fit, the palette is those colours, sorted.
	Otherwise the boxes of colours are split, the box holding the most pixels with a channel
	range above zero first, at the pixel-weighted median of its widest channel, and each box gives
	its pixel-weighted mean. Sorting at each step keeps the result independent of dict order.
	"""
	counts = {}
	for pixel in image.pixels:
		if is_opaque(pixel):
			counts[pixel[:3]] = counts.get(pixel[:3], 0) + 1
	colours = sorted(counts)
	room = size - 1
	if len(colours) <= room:
		return [(0, 0, 0)] + colours
	boxes = [colours]
	while len(boxes) < room:
		splittable = [box for box in boxes if len(box) > 1]
		if not splittable:
			break
		box = max(splittable, key=lambda candidate: (sum(counts[colour] for colour in candidate), candidate[0]))
		ranges = [max(colour[channel] for colour in box) - min(colour[channel] for colour in box) for channel in range(3)]
		channel = ranges.index(max(ranges))
		ordered = sorted(box, key=lambda colour: (colour[channel], colour))
		total = sum(counts[colour] for colour in ordered)
		running, cut = 0, 1
		for position, colour in enumerate(ordered):
			running += counts[colour]
			if running * 2 >= total:
				cut = min(max(position + 1, 1), len(ordered) - 1)
				break
		boxes.remove(box)
		boxes += [ordered[:cut], ordered[cut:]]
	palette = []
	for box in boxes:
		weight = sum(counts[colour] for colour in box)
		palette.append(tuple((sum(colour[channel] * counts[colour] for colour in box) + weight // 2) // weight for channel in range(3)))
	return [(0, 0, 0)] + sorted(palette)


def to_palette(image: Image, palette: list) -> list:
	"""Indices into `palette`, nearest colour for opaque pixels (never index 0, which is for the mask), 0 for transparent ones."""
	cache = {}
	indices = []
	for pixel in image.pixels:
		if not is_opaque(pixel):
			indices.append(0)
			continue
		colour = pixel[:3]
		if colour not in cache:
			cache[colour] = nearest_index(colour, palette, first_index=1) if len(palette) > 1 else 0
		indices.append(cache[colour])
	return indices


# BMP entries


def row_bytes(bits):
	"""Bytes in one DIB row of `bits` bits, padded to 4 bytes."""
	return ((bits + 31) // 32) * 4


def and_mask(image: Image) -> bytes:
	"""The 1-bit AND mask, bottom up: 1 where the pixel is transparent."""
	out = bytearray()
	for y in reversed(range(image.height)):
		row = bytearray(row_bytes(image.width))
		for x, pixel in enumerate(image.row(y)):
			if not is_opaque(pixel):
				row[x // 8] |= 0x80 >> (x % 8)
		out += row
	return bytes(out)


def bitmap_header(image: Image, bits_per_pixel: int, image_bytes: int) -> bytes:
	# biClrUsed 0 means the full 2^bits palette, which every reader since Windows 3.0 understands.
	return struct.pack("<IiiHHIIiiII", 40, image.width, image.height * 2, 1, bits_per_pixel, 0, image_bytes, 0, 0, 0, 0)


def bmp_indexed(image: Image, indices: list, palette: list, bits_per_pixel: int) -> bytes:
	"""A 4-bit or 8-bit BMP icon image: header, palette padded to 2^bits entries, colour rows and mask."""
	entries = 1 << bits_per_pixel
	if len(palette) > entries:
		raise ValueError("palette has %d colours, more than %d" % (len(palette), entries))
	padded = list(palette) + [(0, 0, 0)] * (entries - len(palette))
	palette_bytes = b"".join(bytes((blue, green, red, 0)) for red, green, blue in padded)
	colour_rows = bytearray()
	for y in reversed(range(image.height)):
		row = bytearray(row_bytes(image.width * bits_per_pixel))
		for x in range(image.width):
			index = indices[y * image.width + x]
			if bits_per_pixel == 8:
				row[x] = index
			else:
				row[x // 2] |= index << (4 if x % 2 == 0 else 0)
		colour_rows += row
	mask = and_mask(image)
	return bitmap_header(image, bits_per_pixel, len(colour_rows) + len(mask)) + palette_bytes + bytes(colour_rows) + mask


def bmp_32(image: Image) -> bytes:
	"""A 32-bit BMP icon image with straight alpha. A pixel under the mask has its colour set to black, so a Windows that ignores alpha and draws mask then colour leaves the background as it was."""
	colour_rows = bytearray()
	for y in reversed(range(image.height)):
		for red, green, blue, alpha in image.row(y):
			if alpha < MASK_ALPHA_THRESHOLD:
				red = green = blue = 0
			colour_rows += bytes((blue, green, red, alpha))
	mask = and_mask(image)
	return bitmap_header(image, 32, len(colour_rows) + len(mask)) + bytes(colour_rows) + mask


# ICO container


def write_ico(entries: list) -> bytes:
	"""An .ico holding `entries` (IconEntry) in the order given."""
	header = struct.pack("<HHH", 0, 1, len(entries))
	offset = 6 + 16 * len(entries)
	directory = b""
	for entry in entries:
		colour_count = 16 if entry.bits_per_pixel == 4 and not entry.is_png else 0
		directory += struct.pack(
			"<BBBBHHII",
			entry.width % 256,
			entry.height % 256,
			colour_count,
			0,
			1,
			entry.bits_per_pixel,
			len(entry.data),
			offset,
		)
		offset += len(entry.data)
	return header + directory + b"".join(entry.data for entry in entries)


def read_ico(data: bytes) -> list:
	"""The entries of an .ico, checking the container: the header, that each entry's bytes lie inside the file and do not overlap, and that the directory agrees with each image."""
	if len(data) < 6:
		raise ValueError("too short for an icon header")
	reserved, kind, count = struct.unpack("<HHH", data[:6])
	if reserved != 0 or kind != 1 or count == 0:
		raise ValueError("not an icon file")
	if len(data) < 6 + 16 * count:
		raise ValueError("directory runs past the end of the file")
	entries = []
	spans = []
	for number in range(count):
		width, height, colour_count, reserved_byte, planes, bits, size, offset = struct.unpack("<BBBBHHII", data[6 + 16 * number : 22 + 16 * number])
		if reserved_byte != 0:
			raise ValueError("entry %d: reserved byte is not 0" % number)
		if offset + size > len(data) or offset < 6 + 16 * count:
			raise ValueError("entry %d: data lies outside the file" % number)
		spans.append((offset, offset + size))
		body = data[offset : offset + size]
		width = width or 256
		height = height or 256
		is_png = body[:8] == PNG_SIGNATURE
		if not is_png:
			header_size, dib_width, dib_height, dib_planes, dib_bits = struct.unpack("<IiiHH", body[:16])
			if header_size != 40 or dib_width != width or dib_height != height * 2 or dib_planes != 1 or dib_bits != bits:
				raise ValueError("entry %d: the bitmap header disagrees with the directory" % number)
			expected_colours = 16 if bits == 4 else 0
			if colour_count != expected_colours:
				raise ValueError("entry %d: colour count %d for %d bits" % (number, colour_count, bits))
		entries.append(IconEntry(width, height, bits, is_png, body))
	spans.sort()
	for (_, first_end), (second_start, _) in zip(spans, spans[1:]):
		if second_start < first_end:
			raise ValueError("entries overlap")
	return entries


def decode_entry(entry: IconEntry) -> Image:
	"""The pixels of one entry as the icon shows them: a BMP entry's colours with alpha from its 32-bit data or its AND mask, or the PNG decoded."""
	if entry.is_png:
		image = read_png(entry.data)
		if (image.width, image.height) != (entry.width, entry.height):
			raise ValueError("PNG entry size disagrees with the directory")
		return image
	body = entry.data
	width, height, bits = entry.width, entry.height, entry.bits_per_pixel
	_, _, _, _, _, compression, image_bytes, _, _, colours_used, _ = struct.unpack("<IiiHHIIiiII", body[:40])
	if compression != 0:
		raise ValueError("compressed BMP entries are not supported")
	position = 40
	palette = []
	if bits in (4, 8):
		palette_size = colours_used or (1 << bits)
		for index in range(palette_size):
			blue, green, red, _ = body[position + index * 4 : position + index * 4 + 4]
			palette.append((red, green, blue))
		position += palette_size * 4
	elif bits != 32:
		raise ValueError("unsupported bit depth %d" % bits)
	colour_stride = row_bytes(width * bits)
	mask_stride = row_bytes(width)
	needed = position + colour_stride * height + mask_stride * height
	if len(body) != needed:
		raise ValueError("entry is %d bytes, expected %d" % (len(body), needed))
	if image_bytes not in (0, colour_stride * height + mask_stride * height):
		raise ValueError("biSizeImage is wrong")
	mask_start = position + colour_stride * height
	pixels = [None] * (width * height)
	for row_number in range(height):
		y = height - 1 - row_number
		colour_row = body[position + row_number * colour_stride : position + (row_number + 1) * colour_stride]
		mask_row = body[mask_start + row_number * mask_stride : mask_start + (row_number + 1) * mask_stride]
		for x in range(width):
			masked = bool(mask_row[x // 8] & (0x80 >> (x % 8)))
			if bits == 32:
				blue, green, red, alpha = colour_row[x * 4 : x * 4 + 4]
				pixel = (red, green, blue, alpha)
			else:
				if bits == 8:
					index = colour_row[x]
				else:
					index = (colour_row[x // 2] >> (4 if x % 2 == 0 else 0)) & 0x0F
				if index >= len(palette):
					raise ValueError("pixel index %d is outside the palette" % index)
				pixel = palette[index] + (0 if masked else 255,)
			pixels[y * width + x] = pixel
	return Image(width, height, pixels)
