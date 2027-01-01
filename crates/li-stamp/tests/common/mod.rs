// Shared test fixtures: a synthetic PE shaped like the Win32 runtime, a synthetic NE, icons and a stamp.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

#![allow(dead_code)]

use std::path::PathBuf;

use li_stamp::{ExeIdentity, ExecutionLevel, FixedVersion, IconSet, Stamp};

pub const PE_AT: usize = 0x80;
pub const OPT_AT: usize = PE_AT + 24;
pub const TABLE_AT: usize = OPT_AT + 0xE0;

pub fn put16(v: &mut [u8], at: usize, x: u16) {
	v[at..at + 2].copy_from_slice(&x.to_le_bytes());
}

pub fn put32(v: &mut [u8], at: usize, x: u32) {
	v[at..at + 4].copy_from_slice(&x.to_le_bytes());
}

pub fn get16(v: &[u8], at: usize) -> u16 {
	u16::from_le_bytes([v[at], v[at + 1]])
}

pub fn get32(v: &[u8], at: usize) -> u32 {
	u32::from_le_bytes([v[at], v[at + 1], v[at + 2], v[at + 3]])
}

/// The PE32+ x86-64 counterpart of [`synthetic_pe`]: the same sections and data, an optional header of
/// 0xF0 bytes with 64-bit image base, stack and heap, and a checksum, as MinGW writes one.
pub fn synthetic_pe64() -> Vec<u8> {
	let narrow = synthetic_pe();
	let mut v = narrow.clone();
	let table = OPT_AT + 0xF0;
	v[OPT_AT..0x400].fill(0);
	v[table..table + 3 * 40].copy_from_slice(&narrow[TABLE_AT..TABLE_AT + 3 * 40]);
	put16(&mut v, PE_AT + 4, 0x8664);
	put16(&mut v, PE_AT + 20, 0xF0);
	put16(&mut v, PE_AT + 22, 0x0022); // executable, large addresses
	let o = OPT_AT;
	put16(&mut v, o, 0x020B);
	v[o + 4..o + 24].copy_from_slice(&narrow[o + 4..o + 24]);
	put32(&mut v, o + 24, 0x4000_0000); // ImageBase, 64 bits
	put32(&mut v, o + 28, 0x0000_0001);
	v[o + 32..o + 72].copy_from_slice(&narrow[o + 32..o + 72]);
	put32(&mut v, o + 64, 0x0000_ADA9); // CheckSum
	put32(&mut v, o + 72, 0x10_0000); // stack and heap, 64 bits each
	put32(&mut v, o + 80, 0x1000);
	put32(&mut v, o + 88, 0x10_0000);
	put32(&mut v, o + 96, 0x1000);
	put32(&mut v, o + 108, 16);
	v
}

/// A PE32 i386 GUI image laid out as `lld-link /FIXED` lays out the Win32 runtime: `.text`,
/// `.rdata`, then `.data` with no raw data; section alignment 0x1000, file alignment 0x200,
/// headers 0x400, checksum 0, relocations stripped, subsystem 4.0, no data after the last
/// section's raw data. Code and data are patterned so a stray write shows in a comparison.
pub fn synthetic_pe() -> Vec<u8> {
	let mut v = vec![0u8; 0xA00];
	v[0..2].copy_from_slice(b"MZ");
	put32(&mut v, 0x3C, PE_AT as u32);
	v[PE_AT..PE_AT + 4].copy_from_slice(b"PE\0\0");
	put16(&mut v, PE_AT + 4, 0x014C);
	put16(&mut v, PE_AT + 6, 3);
	put32(&mut v, PE_AT + 8, 0x6766_0000); // a fixed TimeDateStamp
	put16(&mut v, PE_AT + 20, 0xE0);
	put16(&mut v, PE_AT + 22, 0x010F); // relocs stripped, executable, 32-bit, no line numbers
	let o = OPT_AT;
	put16(&mut v, o, 0x010B);
	put32(&mut v, o + 4, 0x400); // SizeOfCode
	put32(&mut v, o + 8, 0x200); // SizeOfInitializedData
	put32(&mut v, o + 16, 0x1000); // AddressOfEntryPoint
	put32(&mut v, o + 28, 0x0040_0000); // ImageBase
	put32(&mut v, o + 32, 0x1000);
	put32(&mut v, o + 36, 0x200);
	put16(&mut v, o + 40, 4); // OS 4.0
	put16(&mut v, o + 48, 4); // subsystem 4.0
	put32(&mut v, o + 56, 0x4000); // SizeOfImage
	put32(&mut v, o + 60, 0x400); // SizeOfHeaders
	put16(&mut v, o + 68, 2); // GUI
	put32(&mut v, o + 72, 0x10_0000);
	put32(&mut v, o + 76, 0x1000);
	put32(&mut v, o + 80, 0x10_0000);
	put32(&mut v, o + 84, 0x1000);
	put32(&mut v, o + 92, 16);
	// (name, virtual size, address, raw size, raw pointer, characteristics)
	type Row = (&'static [u8], u32, u32, u32, u32, u32);
	let sections: [Row; 3] = [
		(b".text", 0x300, 0x1000, 0x400, 0x400, 0x6000_0020),
		(b".rdata", 0x100, 0x2000, 0x200, 0x800, 0x4000_0040),
		(b".data", 0x80, 0x3000, 0, 0, 0xC000_0040),
	];
	for (i, (name, vsize, va, raw_size, raw_ptr, chars)) in sections.into_iter().enumerate() {
		let h = TABLE_AT + 40 * i;
		v[h..h + name.len()].copy_from_slice(name);
		put32(&mut v, h + 8, vsize);
		put32(&mut v, h + 12, va);
		put32(&mut v, h + 16, raw_size);
		put32(&mut v, h + 20, raw_ptr);
		put32(&mut v, h + 36, chars);
	}
	for (i, b) in v[0x400..0xA00].iter_mut().enumerate() {
		*b = (i * 7 + 3) as u8;
	}
	v
}

pub fn fixture(name: &str) -> Vec<u8> {
	std::fs::read(
		PathBuf::from(env!("CARGO_MANIFEST_DIR"))
			.join("tests/fixtures")
			.join(name),
	)
	.unwrap()
}

/// A committed default icon from `assets/icons/dist`.
pub fn bundled(name: &str) -> Vec<u8> {
	let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
		.join("../../assets/icons/dist")
		.join(name);
	std::fs::read(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

pub fn quill_identity() -> ExeIdentity {
	ExeIdentity {
		company_name: "Liminal HQ".into(),
		file_description: "Quill Setup".into(),
		file_version: "1.0.0-beta.1".into(),
		internal_name: "SETUP".into(),
		legal_copyright: "© Liminal HQ".into(),
		original_filename: "SETUP.EXE".into(),
		product_name: "Quill".into(),
		product_version: "1.0.0-beta.1".into(),
		comments: "Made with Liminal Installer".into(),
		fixed_file_version: FixedVersion([1, 0, 0, 0]),
		fixed_product_version: FixedVersion([1, 0, 0, 0]),
	}
}

/// A small stamp: the two Windows 3.1 icons (one 744-byte image each), version and manifest.
pub fn small_stamp() -> Stamp {
	Stamp {
		identity: Some(quill_identity()),
		setup_icon: Some(IconSet::parse(&fixture("installer-win31.ico")).unwrap()),
		uninstall_icon: Some(IconSet::parse(&fixture("uninstaller-win31.ico")).unwrap()),
		manifest: Some(ExecutionLevel::RequireAdministrator),
		look: Default::default(),
	}
}

/// The default stamp of the plan: group 1 the whole setup icon, group 2 the uninstall icon at
/// 16 and 32 pixels.
pub fn default_stamp() -> Stamp {
	Stamp {
		identity: Some(quill_identity()),
		setup_icon: Some(IconSet::parse(&bundled("installer.ico")).unwrap()),
		uninstall_icon: Some(
			IconSet::parse(&bundled("uninstaller.ico"))
				.unwrap()
				.only_sizes(&[16, 32]),
		),
		manifest: Some(ExecutionLevel::RequireAdministrator),
		look: Default::default(),
	}
}

pub const NE_AT: usize = 0x40;
pub const NE_TABLE_AT: usize = NE_AT + 0x40;
/// Icon images in the synthetic NE: (icon id, file offset).
pub const NE_ICONS: [(u16, usize); 2] = [(1, 0x200), (2, 0x500)];
/// Icon groups 1 and 2 in the synthetic NE: file offsets.
pub const NE_GROUPS: [usize; 2] = [0x800, 0x820];

/// A minimal NE file with a resource table (shift 4) holding two icon groups (ids 1 and 2), each
/// listing one 32 by 32, 16-colour icon (ids 1 and 2), the images filled with `0x11` and `0x22`.
pub fn synthetic_ne() -> Vec<u8> {
	let mut v = vec![0u8; 0x880];
	v[0..2].copy_from_slice(b"MZ");
	put32(&mut v, 0x3C, NE_AT as u32);
	v[NE_AT..NE_AT + 2].copy_from_slice(b"NE");
	v[NE_AT + 2] = 5;
	put16(&mut v, NE_AT + 0x24, (NE_TABLE_AT - NE_AT) as u16);
	let mut t = Vec::new();
	t.extend_from_slice(&4u16.to_le_bytes());
	let groups = [(1u16, NE_GROUPS[0]), (2, NE_GROUPS[1])];
	t.extend_from_slice(&0x800Eu16.to_le_bytes());
	t.extend_from_slice(&2u16.to_le_bytes());
	t.extend_from_slice(&[0; 4]);
	for (id, at) in groups {
		for x in [(at >> 4) as u16, 2, 0x1C30, 0x8000 | id, 0, 0] {
			t.extend_from_slice(&x.to_le_bytes());
		}
	}
	t.extend_from_slice(&0x8003u16.to_le_bytes());
	t.extend_from_slice(&2u16.to_le_bytes());
	t.extend_from_slice(&[0; 4]);
	for (id, at) in NE_ICONS {
		for x in [(at >> 4) as u16, 47, 0x1C10, 0x8000 | id, 0, 0] {
			t.extend_from_slice(&x.to_le_bytes());
		}
	}
	t.extend_from_slice(&0u16.to_le_bytes());
	v[NE_TABLE_AT..NE_TABLE_AT + t.len()].copy_from_slice(&t);
	let names = NE_TABLE_AT + t.len();
	put16(&mut v, NE_AT + 0x26, (names - NE_AT) as u16);
	for ((_, at), fill) in NE_ICONS.into_iter().zip([0x11u8, 0x22]) {
		v[at..at + 744].copy_from_slice(&classic_image(fill));
	}
	for ((_, at), (icon, _)) in groups.into_iter().zip(NE_ICONS) {
		let mut g = vec![0, 0, 1, 0, 1, 0, 32, 32, 16, 0, 1, 0, 4, 0];
		g.extend_from_slice(&744u32.to_le_bytes());
		g.extend_from_slice(&icon.to_le_bytes());
		v[at..at + g.len()].copy_from_slice(&g);
	}
	v
}

/// A 32 by 32, 16-colour DIB icon image (744 bytes) filled with `fill`.
pub fn classic_image(fill: u8) -> Vec<u8> {
	let mut d = Vec::with_capacity(744);
	d.extend_from_slice(&40u32.to_le_bytes());
	d.extend_from_slice(&32i32.to_le_bytes());
	d.extend_from_slice(&64i32.to_le_bytes());
	d.extend_from_slice(&1u16.to_le_bytes());
	d.extend_from_slice(&4u16.to_le_bytes());
	d.extend_from_slice(&[0; 24]);
	d.resize(40 + 64, 0x80);
	d.resize(40 + 64 + 512, fill);
	d.resize(744, 0);
	d
}

/// Tool on `PATH`, or `None` with a note on stderr.
pub fn tool(name: &str) -> Option<PathBuf> {
	let path = std::env::var_os("PATH")?;
	let found = std::env::split_paths(&path)
		.map(|d| d.join(name))
		.find(|p| p.is_file());
	if found.is_none() {
		eprintln!("note: `{name}` is not installed; skipping its check");
	}
	found
}
