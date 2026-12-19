// NE icons: the image bytes are replaced in place, nothing else changes, and a wrong slot is refused.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

mod common;

use common::*;
use li_stamp::ne::{self, NE_RT_ICON};
use li_stamp::{Error, IconSet};

fn win31(name: &str) -> IconSet {
	IconSet::parse(&fixture(name)).unwrap()
}

fn changed(a: &[u8], b: &[u8]) -> Vec<usize> {
	assert_eq!(a.len(), b.len());
	(0..a.len()).filter(|&i| a[i] != b[i]).collect()
}

#[test]
fn the_table_reads() {
	let t = ne::resources(&synthetic_ne()).unwrap();
	assert_eq!(t.len(), 4);
	let icons: Vec<_> = t.iter().filter(|r| r.kind == NE_RT_ICON).collect();
	assert_eq!(icons[0].int_id(), Some(1));
	assert_eq!(icons[0].offset, 0x200);
	assert_eq!(icons[0].length, 47 << 4);
}

#[test]
fn only_the_image_bytes_change() {
	let exe = synthetic_ne();
	let icon = win31("installer-win31.ico");
	let image = icon.classic_16_colour().unwrap();
	let out = ne::replace_icon(&exe, 1, image).unwrap();
	let diff = changed(&exe, &out);
	assert!(!diff.is_empty());
	assert!(diff.iter().all(|&i| (0x200..0x200 + 744).contains(&i)));
	assert_eq!(&out[0x200..0x200 + 744], image.data.as_slice());
}

#[test]
fn both_groups_are_stamped() {
	let exe = synthetic_ne();
	let setup = win31("installer-win31.ico");
	let uninstall = win31("uninstaller-win31.ico");
	let out = ne::stamp_icon_groups(&exe, &[(1, &setup), (2, &uninstall)]).unwrap();
	let diff = changed(&exe, &out);
	let (a, b) = (NE_ICONS[0].1, NE_ICONS[1].1);
	assert!(
		diff.iter()
			.all(|&i| (a..a + 744).contains(&i) || (b..b + 744).contains(&i))
	);
	assert_eq!(&out[a..a + 744], setup.images[0].data.as_slice());
	assert_eq!(&out[b..b + 744], uninstall.images[0].data.as_slice());
	// Idempotent.
	assert_eq!(
		ne::stamp_icon_groups(&out, &[(1, &setup), (2, &uninstall)]).unwrap(),
		out
	);
}

#[test]
fn a_wrong_slot_or_image_is_refused() {
	let exe = synthetic_ne();
	let good = win31("installer-win31.ico").images.remove(0);
	assert!(matches!(
		ne::replace_icon(&exe, 9, &good),
		Err(Error::NoSuchResource {
			kind: "RT_ICON",
			id: 9
		})
	));
	// A 16 by 16 image.
	let small = li_stamp::ico::IconSet::parse(&{
		let mut d = vec![0, 0, 1, 0, 1, 0, 16, 16, 16, 0, 1, 0, 4, 0];
		let img = {
			let mut i = Vec::new();
			i.extend_from_slice(&40u32.to_le_bytes());
			i.extend_from_slice(&16i32.to_le_bytes());
			i.extend_from_slice(&32i32.to_le_bytes());
			i.extend_from_slice(&1u16.to_le_bytes());
			i.extend_from_slice(&4u16.to_le_bytes());
			i.resize(40 + 64 + 128 + 64, 0);
			i
		};
		d.extend_from_slice(&(img.len() as u32).to_le_bytes());
		d.extend_from_slice(&22u32.to_le_bytes());
		d.extend_from_slice(&img);
		d
	})
	.unwrap();
	assert!(matches!(
		ne::replace_icon(&exe, 1, &small.images[0]),
		Err(Error::IconSlotMismatch { .. })
	));
	// An image in place that is not 32 by 32 in 16 colours.
	let mut other = exe.clone();
	put16(&mut other, 0x200 + 14, 8);
	assert!(matches!(
		ne::replace_icon(&other, 1, &good),
		Err(Error::IconSlotMismatch { .. })
	));
	// A new image with a trailing byte.
	let mut long = good.clone();
	long.data.push(0);
	assert!(matches!(
		ne::replace_icon(&exe, 1, &long),
		Err(Error::IconSlotMismatch { .. })
	));
	// A slot shorter than the image.
	let mut short = exe.clone();
	let icon_entry = NE_TABLE_AT + 2 + 8 + 24 + 8;
	put16(&mut short, icon_entry + 2, 40);
	assert!(matches!(
		ne::replace_icon(&short, 1, &good),
		Err(Error::IconSlotMismatch { .. })
	));
	// A group listing the icon with another length.
	let mut g = exe.clone();
	put32(&mut g, NE_GROUPS[0] + 6 + 8, 700);
	assert!(matches!(
		ne::replace_icon(&g, 1, &good),
		Err(Error::IconSlotMismatch { .. })
	));
	// An icon set with no 16-colour image for a group.
	let none = IconSet {
		images: vec![small.images[0].clone()],
	};
	assert!(matches!(
		ne::stamp_icon_groups(&exe, &[(1, &none)]),
		Err(Error::IconSlotMismatch { .. })
	));
	// A PE is not an NE.
	assert!(matches!(
		ne::resources(&synthetic_pe()),
		Err(Error::NotNe(_))
	));
}

/// A real Windows 3.1 program named by `LI_STAMP_SAMPLE_NE` whose group 1 lists a 32 by 32,
/// 16-colour icon: replaced, and the only bytes changed are that image's.
#[test]
fn a_real_ne_stamps_when_named() {
	let Some(path) = std::env::var_os("LI_STAMP_SAMPLE_NE") else {
		eprintln!("note: LI_STAMP_SAMPLE_NE is not set; skipping");
		return;
	};
	let exe = std::fs::read(path).unwrap();
	let setup = win31("installer-win31.ico");
	let out = ne::stamp_icon_groups(&exe, &[(1, &setup)]).unwrap();
	let diff = changed(&exe, &out);
	eprintln!("{} bytes changed", diff.len());
	assert!(diff.len() <= 744);
	assert!(diff.last().unwrap() - diff.first().unwrap() < 744);
}
