// PE32+ x86-64: stamped like PE32, and refused in the same ways.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

mod common;

use common::*;
use li_stamp::{Error, pe, read};

#[test]
fn a_64_bit_program_is_stamped_with_icons_version_and_manifest() {
	let exe = synthetic_pe64();
	let stamped = pe::stamp(&exe, &small_stamp()).unwrap();
	let out = &stamped.bytes;
	let info = pe::inspect(out).unwrap();
	assert!(info.plus);
	assert_eq!(info.machine, 0x8664);
	assert_eq!(info.sections.len(), 4);
	assert_eq!(info.resource_directory().0, stamped.rsrc_rva);
	// The sections that were there are as they were.
	assert_eq!(&out[0x400..0xA00], &exe[0x400..0xA00]);
	// The stack and heap sizes lie where a PE32 image has its directories.
	assert_eq!(
		&out[OPT_AT + 72..OPT_AT + 112],
		&exe[OPT_AT + 72..OPT_AT + 112]
	);
	let set = read::pe_resources(out).unwrap();
	assert!(read::icon_group(&set, 1).is_ok());
	assert!(read::icon_group(&set, 2).is_ok());
	let version = read::version_info(set.get(16, 1, 0x0409).unwrap()).unwrap();
	assert!(format!("{version:?}").contains("Quill"));
	let manifest = String::from_utf8(set.get(24, 1, 0x0409).unwrap().to_vec()).unwrap();
	assert!(manifest.contains("requireAdministrator"));
}

#[test]
fn stamping_a_stamped_64_bit_program_replaces_its_resources() {
	let once = pe::stamp(&synthetic_pe64(), &small_stamp()).unwrap().bytes;
	let twice = pe::stamp(&once, &small_stamp()).unwrap();
	assert!(twice.replaced);
	assert_eq!(twice.bytes, once);
}

#[test]
fn the_checksum_can_be_cleared() {
	let mut out = pe::stamp(&synthetic_pe64(), &small_stamp()).unwrap().bytes;
	assert_ne!(pe::inspect(&out).unwrap().checksum, 0);
	pe::clear_checksum(&mut out).unwrap();
	assert_eq!(pe::inspect(&out).unwrap().checksum, 0);
}

#[test]
fn a_64_bit_program_is_not_looked_into_for_an_icon() {
	let out = pe::stamp(&synthetic_pe64(), &small_stamp()).unwrap().bytes;
	assert_eq!(read::pe_has_icon(&out).unwrap_err(), Error::Pe32Plus);
}

#[test]
fn with_no_room_for_another_section_header_it_is_refused() {
	let mut exe = synthetic_pe64();
	// Something where the fourth header would go.
	exe[OPT_AT + 0xF0 + 3 * 40] = 1;
	let before = exe.clone();
	let error = pe::stamp(&exe, &small_stamp()).unwrap_err();
	assert!(matches!(error, Error::NoHeaderRoom { .. }), "{error}");
	assert_eq!(exe, before);
}

#[test]
fn a_foreign_or_broken_64_bit_program_is_refused() {
	let mut arm = synthetic_pe64();
	put16(&mut arm, PE_AT + 4, 0xAA64);
	assert_eq!(
		pe::stamp(&arm, &small_stamp()).unwrap_err(),
		Error::UnsupportedMachine(0xAA64)
	);
	let mut short = synthetic_pe64();
	put16(&mut short, PE_AT + 20, 0x60);
	assert!(matches!(
		pe::stamp(&short, &small_stamp()),
		Err(Error::BadPeHeader(_))
	));
	let mut appended = synthetic_pe64();
	appended.extend_from_slice(b"data after the last section");
	assert!(matches!(
		pe::stamp(&appended, &small_stamp()),
		Err(Error::Overlay { .. })
	));
	let whole = synthetic_pe64();
	for cut in 0..whole.len() {
		assert!(pe::stamp(&whole[..cut], &small_stamp()).is_err(), "{cut}");
	}
}
