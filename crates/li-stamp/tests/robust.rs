// Damaged and hostile input: refusals by name, every truncation, bit flips and random bytes.
// Each must come back as an error (or, when nothing that matters was damaged, a good stamp); none
// may panic. Run under `ulimit -v` so an unbounded allocation fails the run.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

mod common;

use common::*;
use li_stamp::rsrc::{LANG_EN_US, RT_VERSION, ResourceSet};
use li_stamp::{Error, IconSet, ne, pe, read};
use proptest::prelude::*;

fn stamp(exe: &[u8]) -> Result<pe::Stamped, Error> {
	pe::stamp(exe, &small_stamp())
}

#[test]
fn every_truncation_is_an_error() {
	let exe = synthetic_pe();
	for n in 0..exe.len() {
		assert!(stamp(&exe[..n]).is_err(), "a file cut to {n} bytes stamped");
	}
	let stamped = stamp(&exe).unwrap().bytes;
	for n in 0..stamped.len() {
		assert!(
			read::pe_resources(&stamped[..n]).is_err(),
			"a stamped file cut to {n} read"
		);
	}
}

#[test]
fn an_overlay_is_refused() {
	let mut exe = synthetic_pe();
	exe.extend_from_slice(b"overlay");
	assert_eq!(stamp(&exe).unwrap_err(), Error::Overlay { len: 7 });
}

#[test]
fn a_signature_is_refused() {
	let mut exe = synthetic_pe();
	put32(&mut exe, OPT_AT + 96 + 8 * 4, 0xA00);
	put32(&mut exe, OPT_AT + 96 + 8 * 4 + 4, 0x10);
	assert_eq!(stamp(&exe).unwrap_err(), Error::Signed);
}

#[test]
fn no_header_room_is_refused() {
	// The headers end right after the table: no room for a fourth section header.
	let mut exe = synthetic_pe();
	put32(&mut exe, OPT_AT + 60, 0x200);
	let first = TABLE_AT + 120;
	assert!(first <= 0x200);
	// Move .text's data to 0x200 so it starts where the headers end, and make the file match.
	put32(&mut exe, TABLE_AT + 20, 0x200);
	put32(&mut exe, TABLE_AT + 16, 0x200);
	assert!(matches!(stamp(&exe), Err(Error::NoHeaderRoom { .. })));
	// Something living after the table (bound imports, say) is not overwritten either.
	let mut exe = synthetic_pe();
	exe[TABLE_AT + 120 + 3] = 1;
	assert!(matches!(stamp(&exe), Err(Error::NoHeaderRoom { .. })));
}

#[test]
fn resources_that_are_not_last_are_refused() {
	// A resource directory pointing into .rdata.
	let mut exe = synthetic_pe();
	put32(&mut exe, OPT_AT + 96 + 16, 0x2000);
	put32(&mut exe, OPT_AT + 96 + 20, 0x10);
	assert!(matches!(stamp(&exe), Err(Error::ResourcesNotLast(_))));
	// A section named .rsrc that is not last.
	let mut exe = synthetic_pe();
	exe[TABLE_AT + 40..TABLE_AT + 48].copy_from_slice(b".rsrc\0\0\0");
	assert!(matches!(stamp(&exe), Err(Error::ResourcesNotLast(_))));
	// A last .rsrc with another directory pointing into it.
	let mut stamped = stamp(&synthetic_pe()).unwrap().bytes;
	put32(&mut stamped, OPT_AT + 96 + 8 * 6, 0x4010);
	put32(&mut stamped, OPT_AT + 96 + 8 * 6 + 4, 0x1C);
	assert_eq!(stamp(&stamped).unwrap_err(), Error::DirectoryInResources(6));
	// The resource directory not at the section's start.
	let mut stamped = stamp(&synthetic_pe()).unwrap().bytes;
	put32(&mut stamped, OPT_AT + 96 + 16, 0x4008);
	assert!(matches!(stamp(&stamped), Err(Error::ResourcesNotLast(_))));
}

#[test]
fn a_magic_that_does_not_go_with_the_machine_is_refused() {
	let mut exe = synthetic_pe();
	put16(&mut exe, OPT_AT, 0x020B);
	assert_eq!(stamp(&exe).unwrap_err(), Error::UnsupportedMachine(0x014C));
	let mut exe = synthetic_pe();
	put16(&mut exe, PE_AT + 4, 0x8664);
	assert_eq!(stamp(&exe).unwrap_err(), Error::UnsupportedMachine(0x8664));
	let mut exe = synthetic_pe();
	exe[0] = b'X';
	assert!(matches!(stamp(&exe), Err(Error::NotPe(_))));
	let mut exe = synthetic_pe();
	put32(&mut exe, 0x3C, 0xFFFF_FFF0);
	assert!(matches!(stamp(&exe), Err(Error::Truncated { .. })));
}

#[test]
fn overlapping_sections_are_refused() {
	// .rdata's data overlapping .text's.
	let mut exe = synthetic_pe();
	put32(&mut exe, TABLE_AT + 40 + 20, 0x600);
	assert!(matches!(
		stamp(&exe),
		Err(Error::BadSection { index: 1, .. })
	));
	// .rdata's address inside .text's extent.
	let mut exe = synthetic_pe();
	put32(&mut exe, TABLE_AT + 8, 0x1800);
	assert!(matches!(
		stamp(&exe),
		Err(Error::BadSection { index: 1, .. })
	));
	// Addresses out of order.
	let mut exe = synthetic_pe();
	put32(&mut exe, TABLE_AT + 80 + 12, 0x1000);
	assert!(matches!(
		stamp(&exe),
		Err(Error::BadSection { index: 2, .. })
	));
	// Data past the end.
	let mut exe = synthetic_pe();
	put32(&mut exe, TABLE_AT + 40 + 16, 0x1000);
	assert!(matches!(
		stamp(&exe),
		Err(Error::BadSection { index: 1, .. })
	));
}

#[test]
fn huge_counts_are_refused_without_allocating() {
	let mut exe = synthetic_pe();
	put16(&mut exe, PE_AT + 6, 0xFFFF);
	assert!(matches!(stamp(&exe), Err(Error::BadPeHeader(_))));
	let mut exe = synthetic_pe();
	put32(&mut exe, OPT_AT + 92, 0xFFFF_FFFF);
	assert!(matches!(stamp(&exe), Err(Error::BadPeHeader(_))));
	let mut exe = synthetic_pe();
	put32(&mut exe, OPT_AT + 92, 2);
	assert!(matches!(stamp(&exe), Err(Error::BadPeHeader(_))));
	let mut exe = synthetic_pe();
	put16(&mut exe, PE_AT + 20, 0xFFFF);
	assert!(matches!(stamp(&exe), Err(Error::Truncated { .. })));
	let mut exe = synthetic_pe();
	put32(&mut exe, OPT_AT + 36, 3);
	assert!(matches!(stamp(&exe), Err(Error::BadPeHeader(_))));
	let mut exe = synthetic_pe();
	put32(&mut exe, OPT_AT + 56, 0x100);
	assert!(matches!(stamp(&exe), Err(Error::BadPeHeader(_))));

	// A resource tree whose root claims 65535 types.
	let mut stamped = stamp(&synthetic_pe()).unwrap().bytes;
	let root = 0xA00;
	put16(&mut stamped, root + 14, 0xFFFF);
	assert!(read::pe_resources(&stamped).is_err());
	// A tree whose entries all point back at the root.
	let mut stamped = stamp(&synthetic_pe()).unwrap().bytes;
	let n = get16(&stamped, root + 14) as usize;
	for i in 0..n {
		put32(&mut stamped, root + 16 + 8 * i + 4, 0x8000_0000);
	}
	assert!(read::pe_resources(&stamped).is_err());
	// An icon file claiming 65535 images.
	let mut ico = fixture("installer-win31.ico");
	put16(&mut ico, 4, 0xFFFF);
	assert!(matches!(IconSet::parse(&ico), Err(Error::Truncated { .. })));
	// An icon image claiming a 4 GiB size.
	let mut ico = fixture("installer-win31.ico");
	put32(&mut ico, 14, 0xFFFF_FFFF);
	assert!(IconSet::parse(&ico).is_err());
}

#[test]
fn a_damaged_version_block_is_an_error() {
	let set = small_stamp().resources().unwrap();
	let v = set.get(RT_VERSION, 1, LANG_EN_US).unwrap().to_vec();
	assert!(read::version_info(&v).is_ok());
	for n in 0..v.len() {
		let _ = read::version_info(&v[..n]);
	}
	let mut bad = v.clone();
	put16(&mut bad, 0, 0xFFFF);
	assert!(read::version_info(&bad).is_err());
	let mut bad = v.clone();
	put16(&mut bad, 0, 2);
	assert!(read::version_info(&bad).is_err());
	for i in 0..v.len() {
		for bit in [0x01u8, 0x80] {
			let mut f = v.clone();
			f[i] ^= bit;
			let _ = read::version_info(&f);
		}
	}
}

#[test]
fn every_flipped_byte_of_a_stamped_file_is_handled() {
	let stamped = stamp(&synthetic_pe()).unwrap().bytes;
	// The headers and the resource tree (the parts the code reads), every bit of every byte.
	let tree_end = 0xA00 + 0x200;
	for i in (0..0x400).chain(0xA00..tree_end) {
		for bit in 0..8 {
			let mut f = stamped.clone();
			f[i] ^= 1 << bit;
			let _ = stamp(&f);
			let _ = read::pe_has_icon(&f);
			if let Ok(set) = read::pe_resources(&f) {
				for g in set.ids(li_stamp::rsrc::RT_GROUP_ICON) {
					let _ = read::icon_group(&set, g);
				}
				if let Some(v) = set.get_any_lang(RT_VERSION, 1) {
					let _ = read::version_info(v);
				}
			}
		}
	}
}

#[test]
fn ne_truncations_and_flips_are_handled() {
	let exe = synthetic_ne();
	let image = IconSet::parse(&fixture("installer-win31.ico"))
		.unwrap()
		.images
		.remove(0);
	assert!(ne::replace_icon(&exe, 1, &image).is_ok());
	for n in 0..exe.len() {
		let _ = ne::replace_icon(&exe[..n], 1, &image);
		let _ = ne::resources(&exe[..n]);
	}
	for i in 0..0x100 {
		for bit in 0..8 {
			let mut f = exe.clone();
			f[i] ^= 1 << bit;
			let _ = ne::replace_icon(&f, 1, &image);
		}
	}
	let mut f = exe.clone();
	put16(&mut f, NE_TABLE_AT + 2 + 2, 0xFFFF);
	assert!(ne::resources(&f).is_err());
}

proptest! {
	#![proptest_config(ProptestConfig::with_cases(512))]

	#[test]
	fn random_bytes_never_panic(data in proptest::collection::vec(any::<u8>(), 0..4096)) {
		let _ = stamp(&data);
		let _ = read::pe_resources(&data);
		let _ = read::pe_has_icon(&data);
		let _ = read::version_info(&data);
		let _ = IconSet::parse(&data);
		let _ = ne::resources(&data);
	}

	#[test]
	fn random_edits_of_a_valid_file_never_panic(
		edits in proptest::collection::vec((0usize..0x1400, any::<u8>()), 1..16),
		cut in proptest::option::of(0usize..0x1400),
	) {
		let mut f = stamp(&synthetic_pe()).unwrap().bytes;
		for (at, b) in edits {
			if at < f.len() {
				f[at] = b;
			}
		}
		if let Some(c) = cut {
			f.truncate(c.min(f.len()));
		}
		if let Ok(out) = stamp(&f) {
			// Whatever it accepted, it must read back as what it wrote.
			prop_assert_eq!(read::pe_resources(&out.bytes).unwrap(), small_stamp().resources().unwrap());
		}
		let _ = read::pe_resources(&f);
	}

	#[test]
	fn random_resource_sets_round_trip(
		entries in proptest::collection::vec((1u16..40, 1u16..400, 0u16..3, proptest::collection::vec(any::<u8>(), 0..300)), 1..40),
	) {
		let mut set = ResourceSet::new();
		for (t, i, l, d) in entries {
			set.insert(t, i, l, d);
		}
		let out = pe::stamp_resources(&synthetic_pe(), &set).unwrap();
		prop_assert_eq!(read::pe_resources(&out.bytes).unwrap(), set);
	}

	#[test]
	fn random_icon_files_never_panic(
		count in 0u16..8,
		entries in proptest::collection::vec((any::<[u8; 8]>(), 0u32..3000, 0u32..3000), 0..8),
		tail in proptest::collection::vec(any::<u8>(), 0..3000),
	) {
		let mut f = vec![0, 0, 1, 0];
		f.extend_from_slice(&count.to_le_bytes());
		for (head, size, offset) in entries {
			f.extend_from_slice(&head);
			f.extend_from_slice(&size.to_le_bytes());
			f.extend_from_slice(&offset.to_le_bytes());
		}
		f.extend_from_slice(&tail);
		if let Ok(icon) = IconSet::parse(&f) {
			prop_assert_eq!(IconSet::parse(&icon.to_ico()).unwrap(), icon);
		}
	}
}
