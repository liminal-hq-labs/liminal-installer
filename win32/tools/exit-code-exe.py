#!/usr/bin/env python3
# Writes a tiny 32-bit Windows program that ends with a given exit code, a stand-in for the modern program and for a launched product in the Wine tests.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: python3 -I win32/tools/exit-code-exe.py CODE OUT.exe [MARKER]
#
# One section holds the code, the import table for kernel32 and the strings, so the file is valid for Wine and for Windows without a compiler.
# The code is `push CODE; call [ExitProcess]`; with MARKER (a path, at most 100 bytes) it first creates that file, empty, with CreateFileA and
# CloseHandle, so a test can see the program ran.
import struct
import sys

code, out = int(sys.argv[1]), sys.argv[2]
marker = sys.argv[3].encode("ascii") if len(sys.argv) > 3 else b""
assert len(marker) <= 100, "the marker path is too long"
IMAGE_BASE, TEXT_RVA, FILE_ALIGN = 0x400000, 0x1000, 0x200
ILT, IAT, NAMES, DLL, MARKER = 0x130, 0x140, 0x150, 0x180, 0x190
FUNCTIONS = [b"ExitProcess", b"CreateFileA", b"CloseHandle"]


def call(index):
	"""`call [IAT entry]` for the function at `index` of FUNCTIONS."""
	return bytes([0xFF, 0x15]) + struct.pack("<I", IMAGE_BASE + TEXT_RVA + IAT + 4 * index)


body = b""
if marker:
	body += bytes([0x6A, 0x00])  # no template
	body += bytes([0x68]) + struct.pack("<I", 0x80)  # FILE_ATTRIBUTE_NORMAL
	body += bytes([0x6A, 0x02])  # CREATE_ALWAYS
	body += bytes([0x6A, 0x00, 0x6A, 0x00])  # no security attributes, no sharing
	body += bytes([0x68]) + struct.pack("<I", 0x40000000)  # GENERIC_WRITE
	body += bytes([0x68]) + struct.pack("<I", IMAGE_BASE + TEXT_RVA + MARKER)
	body += call(1) + bytes([0x50]) + call(2)  # CreateFileA, then CloseHandle on what it returned
body += bytes([0x6A, code & 0xFF]) + call(0)
assert len(body) < 0x100

text = bytearray(0x200)
text[0:len(body)] = body
# The import directory: one descriptor for kernel32.dll, then a null one.
struct.pack_into("<IIIII", text, 0x100, TEXT_RVA + ILT, 0, 0, TEXT_RVA + DLL, TEXT_RVA + IAT)
for index, name in enumerate(FUNCTIONS):
	hint = NAMES + 0x10 * index
	text[hint:hint + len(name) + 3] = b"\0\0" + name + b"\0"
	struct.pack_into("<I", text, ILT + 4 * index, TEXT_RVA + hint)  # the import lookup table
	struct.pack_into("<I", text, IAT + 4 * index, TEXT_RVA + hint)  # the import address table
text[DLL:DLL + 13] = b"kernel32.dll\0"
text[MARKER:MARKER + len(marker)] = marker

dos = bytearray(0x40)
dos[0:2] = b"MZ"
struct.pack_into("<I", dos, 0x3C, 0x40)
coff = struct.pack("<HHIIIHH", 0x14C, 1, 0, 0, 0, 0xE0, 0x0102)
optional = struct.pack(
	"<HBBIIIIIIIIIHHHHHHIIIIHHIIIIII",
	0x10B, 0, 0,  # magic and linker version
	FILE_ALIGN, 0, 0, TEXT_RVA, TEXT_RVA, TEXT_RVA, IMAGE_BASE,  # sizes, entry point, base of code and data, image base
	0x1000, FILE_ALIGN,  # alignments
	4, 0, 0, 0, 4, 0,  # operating system, image and subsystem versions
	0, 0x2000, FILE_ALIGN, 0,  # Win32 version, size of image, size of headers, checksum
	3, 0,  # console subsystem, no DLL characteristics
	0x100000, 0x1000, 0x100000, 0x1000, 0, 16,  # stack and heap, loader flags, number of data directories
)
directories = bytearray(16 * 8)
struct.pack_into("<II", directories, 8, TEXT_RVA + 0x100, 40)
section = struct.pack("<8sIIIIIIHHI", b".text", 0x200, TEXT_RVA, 0x200, FILE_ALIGN, 0, 0, 0, 0, 0xE0000020)
headers = bytes(dos) + b"PE\0\0" + coff + optional + bytes(directories) + section
headers += bytes(FILE_ALIGN - len(headers))
open(out, "wb").write(headers + bytes(text))
