#!/usr/bin/env python3
# Writes a tiny 32-bit Windows program that ends with a given exit code, a stand-in for the modern program in the Wine tests.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: python3 -I win32/tools/exit-code-exe.py CODE OUT.exe
#
# One section holds the code (`push CODE; call [ExitProcess]`), the import table for kernel32's ExitProcess and the strings, so the file is valid
# for Wine and for Windows without a compiler.
import struct
import sys

code, out = int(sys.argv[1]), sys.argv[2]
IMAGE_BASE, TEXT_RVA, FILE_ALIGN = 0x400000, 0x1000, 0x200
IAT_RVA = TEXT_RVA + 0x140

text = bytearray(0x200)
text[0:8] = bytes([0x6A, code & 0xFF, 0xFF, 0x15]) + struct.pack("<I", IMAGE_BASE + IAT_RVA)
# The import directory: one descriptor for kernel32.dll, then a null one.
struct.pack_into("<IIIII", text, 0x100, TEXT_RVA + 0x130, 0, 0, TEXT_RVA + 0x170, IAT_RVA)
struct.pack_into("<II", text, 0x130, TEXT_RVA + 0x150, 0)  # the import lookup table
struct.pack_into("<II", text, 0x140, TEXT_RVA + 0x150, 0)  # the import address table
text[0x150:0x150 + 14] = b"\0\0ExitProcess\0"
text[0x170:0x170 + 13] = b"kernel32.dll\0"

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
