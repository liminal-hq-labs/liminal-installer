# Stamping setup programs (`li-stamp`)

The runtimes (`SETUP.EXE` for Windows 95 and later, for Windows 3.1, for DOS) are built once and copied into every installer, and the person building an installer has no linker. `li-stamp` writes a product's identity into the finished executable instead: icons, version information and a manifest. This page is its specification; where the crate and this page differ, the crate is wrong. Decisions D200 to D203.

## Table of contents

- [What is stamped](#what-is-stamped)
- [The API](#the-api)
- [PE: the resource section](#pe-the-resource-section)
- [The resource tree](#the-resource-tree)
- [Icons](#icons)
- [Version information](#version-information)
- [The manifest](#the-manifest)
- [NE: Windows 3.1 icons](#ne-windows-31-icons)
- [Reading](#reading)
- [Limits and bad input](#limits-and-bad-input)
- [Determinism and compatibility](#determinism-and-compatibility)
- [Tests](#tests)
- [Proof on the tested SETUP.EXE](#proof-on-the-tested-setupexe)
- [Not verified](#not-verified)

## What is stamped

| Target | Format | What | How |
|---|---|---|---|
| Windows 95 and later | PE32, i386 | `RT_GROUP_ICON` 1 (setup) and 2 (uninstall) with their `RT_ICON` images, `RT_VERSION` 1, `RT_MANIFEST` 1 | A whole resource section written as the last section, or replacing a last `.rsrc` |
| Windows 3.1 | NE | The 32 by 32, 16-colour image of icon groups 1 and 2 | The image's 744 bytes overwritten in place |
| DOS | MZ | Nothing: an MZ program has no resources | — |

Table 1. What is stamped.

`UNINST.EXE` is a copy of `SETUP.EXE`, so it carries the same resources: both icon groups live in one file, and its Properties say "{name} Setup" and `SETUP.EXE`. That is accepted.

## The API

The crate takes plain data and knows nothing of a project; `li-build` derives the values.

| Item | Is |
|---|---|
| `IconSet::parse(&[u8])` | An `.ico` file read into `IconImage`s (width, height, bit count, DIB or PNG, the bytes unchanged), each checked |
| `IconSet::only_sizes`, `classic_16_colour`, `to_ico`; `IconImage::to_ico` | Pick images for a group; the image Windows 3.1 shows; write a set or one image back as an `.ico` (for a preview's data URL) |
| `ExeIdentity` | The eight version strings, `Comments`, and the fixed file and product versions (`FixedVersion([u16; 4])`) |
| `ExecutionLevel` | `AsInvoker`, `HighestAvailable` or `RequireAdministrator` (the default) |
| `Stamp { identity, setup_icon, uninstall_icon, manifest, look }` | What a setup program is stamped with; every part optional, a missing part is left out |
| `Stamp::resources() -> ResourceSet` | The resources: icons numbered from 1 for group 1 and on for group 2, groups 1 and 2, version 1, manifest 1, all US English |
| `ResourceSet` | Resources by (type, id, language); `insert`, `add_icon_group`, `write(rva)` |
| `pe::stamp(exe, &Stamp)`, `pe::stamp_resources(exe, &ResourceSet)` | The stamped file as a new `Vec<u8>`, with the section's length, RVA and whether it replaced one (`Stamped`) |
| `pe::inspect(exe) -> PeInfo` | The checked headers and sections |
| `ne::stamp_icon_groups(exe, &[(group, &IconSet)])`, `ne::replace_icon(exe, id, &IconImage)` | The NE file with the images replaced |
| `read::pe_resources`, `read::icon_group`, `read::version_info`, `read::ne_resources` | Readers for tests and previews |
| `read::pe_has_icon` | Whether a PE has an `RT_GROUP_ICON`, reading only the tree's root (named entries below it are fine); the build asks it of a product's main program (D282) |
| `DEFAULT_RSRC_BUDGET` | 72 KiB: the most the default section may take |

Table 2. The public API.

Every function returns `Result<_, li_stamp::Error>`; the input is never changed.

## PE: the resource section

### What is accepted

The file must be, and `pe::inspect` checks before anything is written:

- At most 64 MiB, `MZ`, and `PE\0\0` where `e_lfanew` points.
- PE32 (magic `0x10B`) for i386 (`0x14C`), or PE32+ (magic `0x20B`) for x86-64 (`0x8664`). Another machine is `UnsupportedMachine`, and a magic that does not go with the machine is refused. The two differ only in where the data directories are (offset 96 or 112 of the optional header).
- An optional header long enough for its data directories, 3 to 16 of them (the resource directory is entry 2).
- `FileAlignment` a power of two from 512 to 64 KiB; `SectionAlignment` a power of two, at least 4 KiB and at least the file alignment; `SizeOfHeaders` a multiple of the file alignment.
- 1 to 96 sections, the table inside the headers. Each section's address aligned and above the previous section's mapped end (`VirtualSize`, or the raw size when that is 0); each non-empty raw range aligned, after the headers, inside the file and overlapping no other; `SizeOfImage` at least the last section's aligned end.
- No bytes after the last raw data: an overlay is `Overlay`. Windows never maps it, and the new section would be written over it.

### What is refused when stamping

| Refusal | When | Why |
|---|---|---|
| `Signed` | The security directory (entry 4) is set | Any change breaks an Authenticode signature |
| `ResourcesNotLast` | A resource directory that is not at the start of the last section, a `.rsrc` that is not last, a `.rsrc` with no directory, or a `.rsrc` whose data is not at the end of the file | Moving or growing a section in the middle means relocating everything after it |
| `DirectoryInResources(n)` | Another data directory points into the `.rsrc` that would be replaced | Its data would be lost |
| `NoHeaderRoom` | Adding a section, and the 40 bytes after the table run into the first section's data or `SizeOfHeaders`, or are not all zero (bound imports live there), or there are already 96 sections | The header area cannot grow without moving every section |
| `BadResourceSet` | An empty set, over 4096 resources, over 16 MiB, or past 4 GiB | Nothing to stamp, or not a setup program's resources |

Table 3. Refusals.

### What is written

1. If the last section is `.rsrc` and the resource directory points at its start, it is replaced: the new section takes its header slot and virtual address. Otherwise a header is added right after the table and the address is the last section's mapped end aligned to `SectionAlignment`.
2. The data starts at the end of every other section's raw data, aligned to `FileAlignment`; the file is cut there (dropping an old `.rsrc`) and padded with zeros.
3. The section: name `.rsrc`, `VirtualSize` the tree's length, `SizeOfRawData` that aligned to `FileAlignment`, characteristics `0x40000040` (initialised data, readable), no relocations or line numbers.
4. The headers: `NumberOfSections` one more when added; `SizeOfImage` the section's end aligned to `SectionAlignment`; `SizeOfInitializedData` less the old section's raw size, plus the new one's; data directory 2 the section's RVA and the tree's length.
5. `CheckSum` stays 0 when it was 0 (Windows checks it only for drivers and some system files) and is recomputed when it was set, as `CheckSumMappedFile` does: the 16-bit folded sum of the file with the field taken as zero, plus the length.

Nothing else changes: `TimeDateStamp`, the subsystem and its version, the characteristics, the imports and every other byte of the original sections are as they were, so `win32/tools/check-pe.sh` reads the same values. Stamping a stamped file with the same `Stamp` gives the same bytes.

## The resource tree

The layout `cvtres` and `lld-link` use, all integer ids, no names:

1. The root directory: one entry per type, ascending.
2. One directory per type: one entry per id, ascending.
3. One directory per id: one entry per language, ascending.
4. One 16-byte data entry per resource: the data's RVA, its length, code page 0.
5. The data, each blob starting on an 8-byte boundary, the tail padded to 8.

Every directory has `Characteristics`, `TimeDateStamp` and the version at zero. Offsets in directory entries are from the start of the section; data entries hold RVAs, so the tree is written for the RVA it will live at.

## Icons

An `.ico` image is stored unchanged as one `RT_ICON`; the group is the file's directory with 14-byte entries that end in the `RT_ICON` id (`docs/icons.md` has the container). `IconSet::parse` refuses: a file over 1 MiB, a reserved field or type that is not 0 and 1, no images, a directory entry outside the file or overlapping the directory, a byte count of 0, an image whose size disagrees with its entry, and an image that is neither a PNG with `IHDR` nor a 40-byte `BITMAPINFOHEADER` DIB with one plane, a bit depth of 1, 4, 8, 16, 24 or 32, no compression, a palette no larger than its depth allows and enough bytes for its colour rows and mask. The group entry is written from the image (size, bits, colour count 16 for 4-bit and 2 for 1-bit, else 0; planes 1), so a sloppy directory in the source file does not reach the executable. The committed default icons come back out byte for byte (`IconSet::to_ico` of group 1 equals `assets/icons/dist/installer.ico`).

The default groups (D202): group 1 the whole setup icon (16, 32 and 48 at 4, 8 and 32 bits, and the 256 PNG); group 2 the uninstall icon at 16 and 32 only, since Explorer never asks the uninstaller's group for more. `li-build` picks the images; this crate writes what it is given.

## Version information

`RT_VERSION` 1 is the usual tree: `VS_VERSION_INFO` with a `VS_FIXEDFILEINFO`, then `StringFileInfo` with one table `040904B0` (US English, UTF-16) and `VarFileInfo` whose `Translation` is `0x0409, 1200`. Each node is `wLength`, `wValueLength` (UTF-16 units for text, bytes for binary), `wType`, the key, padding to 32 bits, the value, then the children each on a 32-bit boundary; a node's length covers its children but not padding after its last byte.

| Field | Value |
|---|---|
| `dwStrucVersion` | 1.0 |
| `FILEVERSION`, `PRODUCTVERSION` | `fixed_file_version`, `fixed_product_version` |
| `FILEFLAGSMASK`, `FILEFLAGS` | `0x3F`, 0 |
| `FILEOS` | `VOS__WINDOWS32` (4): the 32-bit Windows API, 95 and NT alike |
| `FILETYPE`, `FILESUBTYPE` | `VFT_APP`, 0 |
| File date | 0 (deterministic) |
| Strings, in order | `CompanyName`, `FileDescription`, `FileVersion`, `InternalName`, `LegalCopyright`, `OriginalFilename`, `ProductName`, `ProductVersion`, `Comments` |

Table 4. The version block.

An empty string is left out of the table. A string with a NUL or over 1024 UTF-16 units is `BadVersionString`.

## The manifest

`RT_MANIFEST` 1 (D203, D228) is fixed text with two choices, the execution level (default `requireAdministrator`) and a `Look`: `trustInfo` in the `asm.v2` namespace, `compatibility` with the Vista, 7, 8, 8.1 and 10 `supportedOS` ids, UTF-8 without a byte order mark and CRLF line ends. The default `Look` adds no common controls 6 dependency, so the setup program keeps the Windows 95 look on every system, and no `dpiAware`, so Windows scales its fixed-pixel layout. `manifest_with_look` adds the `Microsoft.Windows.Common-Controls` 6.0 dependency (`visual_styles`) and per-monitor-v2 DPI awareness (`dpi_aware`, `PerMonitorV2,PerMonitor`), which the runtime then uses only when its project asks for a modern look; `li_build::identity::manifest_look` maps `[target.win32] look` to it (`classic` gets neither, `auto` and `modern` both). Windows 95 to Me and 2000 ignore the resource. `crates/li-stamp/tests/golden/manifest.xml.golden` is the exact classic text and `manifest-modern.xml.golden` the one with both looks (named so that the header check, which wants a licence comment in every `.xml` file, leaves the resource bytes alone). To ship without a manifest, set `Stamp::manifest` to `None`.

## NE: Windows 3.1 icons

An NE file's resource table sits in the header area before the segments, so it cannot grow without moving everything. A 32 by 32, 16-colour image is always 744 bytes (header 40, palette 64, colour 512, mask 128), so the Windows 3.1 runtime ships placeholder icons of that shape and `li-stamp` overwrites them (D201):

1. `ne::resources` reads the table: `MZ`, `NE` where `e_lfanew` points, the table between its offset (`0x24`) and the resident names (`0x26`), an alignment shift of at most 15, each type block and entry inside the table, each resource's data inside the file, after the table, and overlapping no other.
2. `ne::stamp_icon_groups` finds `RT_GROUP_ICON` (`0x800E`) with the group's id and the entry that is 32 by 32 at 4 bits (or 0 bits and 16 colours), which names the `RT_ICON` id.
3. `ne::replace_icon` checks that the `RT_ICON` (`0x8003`) entry exists, that the image in place and the new image are both 32 by 32, 16-colour DIBs of the same length, that the slot is at least that long, and that every group listing that icon gives that length, then copies the new bytes over the old. Nothing else in the file changes.

An icon without a 32 by 32, 16-colour image is refused here; `li-build` checks `IconSet::classic_16_colour` first and keeps the placeholder with a warning.

## Reading

`read::pe_resources` reads any PE's tree three levels deep into a `ResourceSet`; named entries are refused. `read::icon_group` turns a group back into an `IconSet`, checking each entry's length and size against its image. `read::version_info` reads a version block into its fixed block, `(table, key, value)` strings and translations. The tests read every stamp with these, and the Studio's preview can show a stamped file's icons and strings the same way.

## Limits and bad input

| Thing | Limit |
|---|---|
| A PE file | 64 MiB |
| An NE file | 16 MiB |
| An `.ico` file | 1 MiB; images at most 256 pixels each way |
| A resource set | 4096 resources; the section at most 16 MiB |
| A tree read | 65 536 directory entries in all, 4096 resources, 16 MiB of data |
| A version string | 1024 UTF-16 units |

Table 5. Limits.

Every structure is read through bounds-checked helpers with 64-bit arithmetic, so a damaged or hostile file is an `Error`, never a panic or an out-of-range index. Every allocation is bounded by the input's length or by a limit above: a count is checked against the bytes that would hold it before anything is reserved, and the tree reader counts entries so shared subdirectories cannot multiply the work.

## Determinism and compatibility

The same input file and `Stamp` give the same bytes on every run and machine: no time is read, every tree timestamp is zero, the set is a sorted map. The golden files in `crates/li-stamp/tests/golden/` (a stamped synthetic PE, its version block, the manifest and a stamped synthetic NE) are compared on every test run; a change to the layout must change them on purpose, with `LI_UPDATE_GOLDEN=1`, and the diff shows what moved. Re-stamping a file stamped by an older release replaces its section as long as the older section is a last `.rsrc`, which every release writes.

## Tests

`cargo nextest run -p li-stamp` runs, on the host:

- **Round trips** (`tests/roundtrip.rs`): stamp a synthetic PE laid out as `lld-link /FIXED` lays out the Win32 runtime, read it back, and compare every resource, both icon groups, the strings, the fixed block and the manifest; only the documented header bytes change; stamping twice equals once; a new stamp replaces an old one; a set checksum is recomputed; the bundled icons fit the 72 KiB budget, as does a synthetic set of the plan's frame sizes; `win32/dist/SETUP.EXE` (or `LI_STAMP_SAMPLE_EXE`) is stamped when present.
- **Bad input** (`tests/robust.rs`): every truncation; overlay, signature, no header room, resources not last, another directory in the resources, a magic that does not go with the machine, another machine, overlapping sections, huge counts; every bit of the headers and the tree flipped; random bytes and random edits (proptest), which must either fail or read back as written; random resource sets round trip. Run it under `ulimit -v`.
- **PE32+** (`tests/pe64.rs`): a synthetic x86-64 file is stamped and read back, restamped and has its checksum cleared; no room for a section header, another machine, a short optional header, an overlay and every truncation are refused.
- **NE** (`tests/ne.rs`): a synthetic NE with two groups has its images replaced and nothing else changes; wrong ids, sizes, lengths and group entries are refused; `LI_STAMP_SAMPLE_NE` names a real Windows 3.1 program to try.
- **Golden files** (`tests/golden.rs`).
- **Outside readers** (`tests/tools.rs`), each skipped with a note when the tool is not installed: `llvm-readobj --coff-resources` finds 20 resources of the four types with zero timestamps; `7z l` lists them and its `version.txt` has every string; `winedump dump -j resource` reads the tree; `win32/tools/check-pe.sh` passes.

`cargo run --release -p li-stamp --example stamp -- IN.EXE OUT.EXE SETUP.ICO UNINST.ICO NAME PUBLISHER VERSION` stamps a file by hand and times it.

## Proof on the tested SETUP.EXE

On a copy of the `SETUP.EXE` tested on ReactOS (the Quill journey project, 139,264 bytes, three sections, no resources), stamped with the default icons and Quill's identity:

- A `.rsrc` of 45,960 bytes (46,080 in the file) appended at RVA `0x25000`, file offset `0x22000`; the file grew to 185,344 bytes; `SizeOfImage` `0x31000`. Stamping the result again replaced the section and gave the same bytes.
- `llvm-readobj --coff-resources` reads 20 resources in four types; `7z l` lists `ICON/1` to `ICON/16`, `GROUP_ICON/1` and `2`, `MANIFEST/1` and a `version.txt` with every string ("Liminal HQ", "Quill Setup", "© Liminal HQ" and the rest), `FILEOS` `VOS__WINDOWS32`, `FILETYPE` `VFT_APP`; `winedump` reads the tree and the version block.
- `file`: "PE32 executable for MS Windows 4.00 (GUI), Intel i386, 4 sections"; `win32/tools/check-pe.sh` passes with the same imports.
- Under Wine on Xvfb, with the original `SETUP.LPK` beside it, the stamped `SETUP.EXE /DUMP` ran to the welcome page ("Welcome to the Quill Setup program…", geometry 506×412), and the dump is the same as the unstamped file's.
- A stamp took about 10 µs in release on the author's machine (the median of 200, icons already parsed), well under the 5 ms the plan allows.

## Not verified

The icon in a title bar (the Win32 runtime passes no icon yet), Explorer's icon and the Version tab on any Windows, Windows 95's loader on a stamped file, ReactOS on a stamped file, the manifest's effect on Vista and later, a 256-pixel PNG image on Windows 95's shell, and the NE path on a real packed Windows 3.1 runtime (it has no placeholder icons yet).
