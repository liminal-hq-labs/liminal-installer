// Round trips: stamp a PE, read it back with the crate's reader, and check what changed and what did not.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

mod common;

use common::*;
use li_stamp::rsrc::{LANG_EN_US, RT_GROUP_ICON, RT_ICON, RT_MANIFEST, RT_VERSION};
use li_stamp::version::{VFT_APP, VOS_WINDOWS32};
use li_stamp::{DEFAULT_RSRC_BUDGET, ExecutionLevel, IconSet, Stamp, manifest, pe, read};

#[test]
fn a_stamped_file_reads_back() {
	let exe = synthetic_pe();
	let stamp = small_stamp();
	let out = pe::stamp(&exe, &stamp).unwrap();
	assert!(!out.replaced);
	let set = read::pe_resources(&out.bytes).unwrap();
	assert_eq!(set, stamp.resources().unwrap());
	assert_eq!(set.ids(RT_ICON), vec![1, 2]);
	assert_eq!(set.ids(RT_GROUP_ICON), vec![1, 2]);
	assert_eq!(
		read::icon_group(&set, 1).unwrap(),
		stamp.setup_icon.clone().unwrap()
	);
	assert_eq!(
		read::icon_group(&set, 2).unwrap(),
		stamp.uninstall_icon.clone().unwrap()
	);
	let v = read::version_info(set.get(RT_VERSION, 1, LANG_EN_US).unwrap()).unwrap();
	let id = stamp.identity.as_ref().unwrap();
	for (key, value) in id.strings() {
		assert_eq!(v.string(key), Some(value), "{key}");
	}
	assert!(v.strings.iter().all(|s| s.0 == "040904B0"));
	assert_eq!(v.translations, vec![(0x0409, 1200)]);
	let fixed = v.fixed.unwrap();
	assert_eq!(fixed.file_version, id.fixed_file_version);
	assert_eq!(fixed.product_version, id.fixed_product_version);
	assert_eq!(
		(fixed.file_os, fixed.file_type, fixed.flags),
		(VOS_WINDOWS32, VFT_APP, 0)
	);
	assert_eq!(
		set.get(RT_MANIFEST, 1, LANG_EN_US).unwrap(),
		manifest::manifest(ExecutionLevel::RequireAdministrator)
	);
}

#[test]
fn only_the_documented_header_fields_change() {
	let exe = synthetic_pe();
	let out = pe::stamp(&exe, &small_stamp()).unwrap();
	let before = pe::inspect(&exe).unwrap();
	let after = pe::inspect(&out.bytes).unwrap();
	assert_eq!(after.sections.len(), 4);
	assert_eq!(after.sections[..3], before.sections[..3]);
	let r = &after.sections[3];
	assert_eq!(r.name, ".rsrc");
	assert_eq!(
		r.virtual_address, 0x4000,
		"the next section-aligned address after .data"
	);
	assert_eq!(r.raw_pointer, 0xA00, "the old end of the file");
	assert_eq!(r.virtual_size as usize, out.rsrc_len);
	assert_eq!(r.raw_size as usize, out.rsrc_raw_len);
	assert_eq!(r.raw_size % 0x200, 0);
	assert_eq!(r.characteristics, 0x4000_0040);
	assert_eq!(after.resource_directory(), (0x4000, out.rsrc_len as u32));
	assert_eq!(
		after.size_of_image,
		(0x4000 + out.rsrc_len as u32).next_multiple_of(0x1000)
	);
	assert_eq!(
		after.size_of_initialized_data,
		before.size_of_initialized_data + r.raw_size
	);
	assert_eq!(after.checksum, 0, "a zero checksum stays zero");
	// Everything check-pe.sh reads is unchanged.
	assert_eq!(after.subsystem_version, (4, 0));
	assert_eq!(after.os_version, before.os_version);
	assert_eq!(after.subsystem, before.subsystem);
	assert_eq!(after.characteristics, before.characteristics);
	assert_eq!(after.time_date_stamp, before.time_date_stamp);
	// Outside the edited fields and the new header, the old bytes are untouched.
	let edited: Vec<std::ops::Range<usize>> = vec![
		PE_AT + 6..PE_AT + 8,
		OPT_AT + 8..OPT_AT + 12,
		OPT_AT + 56..OPT_AT + 60,
		OPT_AT + 96 + 16..OPT_AT + 96 + 24,
		TABLE_AT + 120..TABLE_AT + 160,
	];
	for (i, (a, b)) in exe.iter().zip(&out.bytes).enumerate() {
		if a != b {
			assert!(edited.iter().any(|r| r.contains(&i)), "byte {i:#x} changed");
		}
	}
	assert_eq!(out.bytes.len(), 0xA00 + out.rsrc_raw_len);
}

#[test]
fn stamping_twice_is_stamping_once() {
	let exe = synthetic_pe();
	let once = pe::stamp(&exe, &small_stamp()).unwrap();
	let twice = pe::stamp(&once.bytes, &small_stamp()).unwrap();
	assert!(twice.replaced);
	assert_eq!(once.bytes, twice.bytes);
}

#[test]
fn a_new_stamp_replaces_the_old_one() {
	let exe = synthetic_pe();
	let big = pe::stamp(&exe, &default_stamp()).unwrap();
	let small = pe::stamp(&big.bytes, &small_stamp()).unwrap();
	assert!(small.replaced);
	assert_eq!(small.bytes, pe::stamp(&exe, &small_stamp()).unwrap().bytes);
	let set = read::pe_resources(&small.bytes).unwrap();
	assert_eq!(set.ids(RT_ICON), vec![1, 2]);
}

#[test]
fn the_output_is_deterministic() {
	let exe = synthetic_pe();
	let a = pe::stamp(&exe, &default_stamp()).unwrap();
	let b = pe::stamp(&exe, &default_stamp()).unwrap();
	assert_eq!(a, b);
}

#[test]
fn a_set_checksum_is_recomputed() {
	let mut exe = synthetic_pe();
	put32(&mut exe, OPT_AT + 64, 0x1234);
	let out = pe::stamp(&exe, &small_stamp()).unwrap();
	let sum = get32(&out.bytes, OPT_AT + 64);
	assert_ne!(sum, 0x1234);
	assert_eq!(sum, pe::checksum(&out.bytes, OPT_AT + 64));
	// The checksum of the stamped file with its own checksum field is stable.
	let again = pe::stamp(&out.bytes, &small_stamp()).unwrap();
	assert_eq!(again.bytes, out.bytes);
}

#[test]
fn the_checksum_matches_a_known_value() {
	// Words 0x0201 and 0x0403, then length 4: 0x0604 + 4.
	assert_eq!(pe::checksum(&[1, 2, 3, 4], 100), 0x0608);
	// The checksum field itself counts as zero.
	assert_eq!(pe::checksum(&[1, 2, 0xFF, 0xFF, 0xFF, 0xFF], 2), 0x0201 + 6);
	// Carries fold back in.
	assert_eq!(pe::checksum(&[0xFF, 0xFF, 0x02, 0x00], 100), 0x0002 + 4);
}

#[test]
fn the_default_icons_fit_the_budget() {
	let exe = synthetic_pe();
	let stamp = default_stamp();
	assert_eq!(stamp.setup_icon.as_ref().unwrap().images.len(), 10);
	assert_eq!(stamp.uninstall_icon.as_ref().unwrap().images.len(), 6);
	let out = pe::stamp(&exe, &stamp).unwrap();
	eprintln!(
		"default .rsrc: {} bytes ({} in the file); budget {}",
		out.rsrc_len, out.rsrc_raw_len, DEFAULT_RSRC_BUDGET
	);
	assert!(
		out.rsrc_len <= DEFAULT_RSRC_BUDGET,
		"{} bytes",
		out.rsrc_len
	);
	let set = read::pe_resources(&out.bytes).unwrap();
	assert_eq!(
		read::icon_group(&set, 1).unwrap(),
		*stamp.setup_icon.as_ref().unwrap()
	);
	assert_eq!(
		read::icon_group(&set, 2).unwrap(),
		*stamp.uninstall_icon.as_ref().unwrap()
	);
	assert_eq!(set.ids(RT_ICON), (1..=16).collect::<Vec<u16>>());
}

#[test]
fn a_synthetic_set_of_the_default_frame_sizes_fits_the_budget() {
	// Group 1: 16, 32, 48 at 4, 8 and 32 bits plus a 256 PNG of 27 KiB (as the plan sizes it);
	// group 2: 16 and 32 at 4, 8 and 32 bits.
	let mut images = Vec::new();
	for side in [16u16, 32, 48] {
		for bits in [4u16, 8, 32] {
			images.push(dib(side, bits));
		}
	}
	let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];
	png.extend_from_slice(b"IHDR");
	png.extend_from_slice(&256u32.to_be_bytes());
	png.extend_from_slice(&256u32.to_be_bytes());
	png.extend_from_slice(&[8, 6, 0, 0, 0]);
	png.resize(27 * 1024, 0x5A);
	let ico = |imgs: &[Vec<u8>]| -> IconSet {
		let mut file = vec![0, 0, 1, 0];
		file.extend_from_slice(&(imgs.len() as u16).to_le_bytes());
		let mut offset = 6 + 16 * imgs.len();
		for d in imgs {
			let side = if d.starts_with(&[0x89]) { 0 } else { d[4] };
			file.extend_from_slice(&[side, side, 0, 0, 1, 0, 0, 0]);
			file.extend_from_slice(&(d.len() as u32).to_le_bytes());
			file.extend_from_slice(&(offset as u32).to_le_bytes());
			offset += d.len();
		}
		for d in imgs {
			file.extend_from_slice(d);
		}
		IconSet::parse(&file).unwrap()
	};
	let mut group1 = images.clone();
	group1.push(png);
	let group2: Vec<Vec<u8>> = images.into_iter().filter(|d| d[4] != 48).collect();
	let stamp = Stamp {
		setup_icon: Some(ico(&group1)),
		uninstall_icon: Some(ico(&group2)),
		..default_stamp()
	};
	let out = pe::stamp(&synthetic_pe(), &stamp).unwrap();
	eprintln!("synthetic default-size .rsrc: {} bytes", out.rsrc_len);
	assert!(
		out.rsrc_len <= DEFAULT_RSRC_BUDGET,
		"{} bytes",
		out.rsrc_len
	);
}

fn dib(side: u16, bits: u16) -> Vec<u8> {
	let palette = if bits <= 8 { 1usize << bits } else { 0 };
	let s = side as usize;
	let stride = |bpp: usize| (s * bpp).div_ceil(32) * 4;
	let mut d = Vec::new();
	d.extend_from_slice(&40u32.to_le_bytes());
	d.extend_from_slice(&(s as i32).to_le_bytes());
	d.extend_from_slice(&((2 * s) as i32).to_le_bytes());
	d.extend_from_slice(&1u16.to_le_bytes());
	d.extend_from_slice(&bits.to_le_bytes());
	d.resize(40, 0);
	d.resize(
		40 + palette * 4 + stride(bits as usize) * s + stride(1) * s,
		0x33,
	);
	d
}

#[test]
fn parts_left_out_are_not_written() {
	let stamp = Stamp {
		manifest: None,
		uninstall_icon: None,
		..small_stamp()
	};
	let out = pe::stamp(&synthetic_pe(), &stamp).unwrap();
	let set = read::pe_resources(&out.bytes).unwrap();
	assert!(set.ids(RT_MANIFEST).is_empty());
	assert_eq!(set.ids(RT_GROUP_ICON), vec![1]);
	assert_eq!(set.ids(RT_VERSION), vec![1]);
}

#[test]
fn an_icon_group_reads_back_as_an_ico_file() {
	let stamp = default_stamp();
	let out = pe::stamp(&synthetic_pe(), &stamp).unwrap();
	let set = read::pe_resources(&out.bytes).unwrap();
	let icon = read::icon_group(&set, 1).unwrap();
	let file = icon.to_ico();
	assert_eq!(IconSet::parse(&file).unwrap(), icon);
	assert_eq!(
		file,
		bundled("installer.ico"),
		"the bundled .ico is rebuilt byte for byte"
	);
	let single = icon.images[0].to_ico();
	assert_eq!(single, fixture("installer-win31.ico"));
}

/// The Win32 runtime when it has been built (CI's Win32 job), or any file named by
/// `LI_STAMP_SAMPLE_EXE`: stamped, read back, and its check-pe fields unchanged.
#[test]
fn a_real_runtime_stamps_when_present() {
	let candidates = [
		std::env::var_os("LI_STAMP_SAMPLE_EXE").map(std::path::PathBuf::from),
		Some(
			std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../win32/dist/SETUP.EXE"),
		),
	];
	let Some(path) = candidates.into_iter().flatten().find(|p| p.is_file()) else {
		eprintln!("note: no built SETUP.EXE (win32/dist or LI_STAMP_SAMPLE_EXE); skipping");
		return;
	};
	let exe = std::fs::read(&path).unwrap();
	let out = pe::stamp(&exe, &default_stamp()).unwrap();
	let before = pe::inspect(&exe).unwrap();
	let after = pe::inspect(&out.bytes).unwrap();
	assert_eq!(after.subsystem_version, before.subsystem_version);
	assert_eq!(after.os_version, before.os_version);
	assert_eq!(after.characteristics, before.characteristics);
	assert_eq!(
		after.directories[1], before.directories[1],
		"imports unchanged"
	);
	assert_eq!(
		read::pe_resources(&out.bytes).unwrap(),
		default_stamp().resources().unwrap()
	);
	eprintln!(
		"{}: {} -> {} bytes, .rsrc {} at {:#x}",
		path.display(),
		exe.len(),
		out.bytes.len(),
		out.rsrc_len,
		out.rsrc_rva
	);
}

#[test]
fn a_file_has_an_icon_only_when_an_icon_group_is_stamped() {
	let exe = synthetic_pe();
	assert!(!read::pe_has_icon(&exe).unwrap(), "no resources at all");
	let with_icons = pe::stamp(&exe, &small_stamp()).unwrap().bytes;
	assert!(read::pe_has_icon(&with_icons).unwrap());
	let mut no_icons = small_stamp();
	no_icons.setup_icon = None;
	no_icons.uninstall_icon = None;
	let manifest_only = pe::stamp(&exe, &no_icons).unwrap().bytes;
	assert!(
		!read::pe_has_icon(&manifest_only).unwrap(),
		"a version and a manifest, no icon"
	);
	// A 44-byte stub (Lt. Fizz's programs) is no PE at all.
	assert!(read::pe_has_icon(b"MZ this is a stub, not a Windows program....").is_err());
}
