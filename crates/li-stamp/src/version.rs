// `VS_VERSIONINFO`: the Properties dialog's Version tab, built from an `ExeIdentity`.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A version resource is a tree of nodes, each `wLength`, `wValueLength`, `wType` (1 text, 0
//! binary), a NUL-terminated UTF-16 key, padding to 32 bits, the value, then the children, each
//! starting on a 32-bit boundary. A node's length covers its children but not padding after its
//! own last byte, as Microsoft's resource compiler writes it. The tree here is the usual one:
//! `VS_VERSION_INFO` with a `VS_FIXEDFILEINFO`, a `StringFileInfo` with one table
//! `040904B0` (US English, UTF-16), and a `VarFileInfo` whose `Translation` says the same.

use crate::error::{Error, Result};

/// The longest string value, in UTF-16 units. Explorer shows a line of a few dozen characters;
/// this bound keeps the whole block far below the 64 KiB a node's length can say.
pub const MAX_STRING_UNITS: usize = 1024;

/// `VS_FIXEDFILEINFO.dwSignature`.
pub const FIXED_SIGNATURE: u32 = 0xFEEF_04BD;
/// `VOS__WINDOWS32`: the program runs on the 32-bit Windows API (95 and NT alike).
pub const VOS_WINDOWS32: u32 = 0x0000_0004;
/// `VFT_APP`.
pub const VFT_APP: u32 = 0x0000_0001;
/// The language and code page of the one string table: US English, UTF-16.
pub const LANG_CODEPAGE: (u16, u16) = (0x0409, 1200);

/// A four-part version for the fixed block: Windows compares these numerically.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FixedVersion(pub [u16; 4]);

impl FixedVersion {
	fn ms_ls(self) -> (u32, u32) {
		let [a, b, c, d] = self.0.map(u32::from);
		((a << 16) | b, (c << 16) | d)
	}

	/// The version from a `dwFileVersionMS` and `LS` pair.
	pub fn from_ms_ls(ms: u32, ls: u32) -> FixedVersion {
		FixedVersion([(ms >> 16) as u16, ms as u16, (ls >> 16) as u16, ls as u16])
	}
}

impl core::fmt::Display for FixedVersion {
	fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
		let [a, b, c, d] = self.0;
		write!(f, "{a}.{b}.{c}.{d}")
	}
}

/// What the Version tab and the version APIs say about a setup program. Plain data: the build
/// derives every value from the project; this crate only writes them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct ExeIdentity {
	/// `CompanyName`: the publisher.
	pub company_name: String,
	/// `FileDescription`: what the program is, such as "Quill Setup". Windows shows it in the
	/// elevation prompt and Task Manager.
	pub file_description: String,
	/// `FileVersion`: the version as the person reads it.
	pub file_version: String,
	/// `InternalName`, such as "SETUP".
	pub internal_name: String,
	/// `LegalCopyright`.
	pub legal_copyright: String,
	/// `OriginalFilename`, such as "SETUP.EXE".
	pub original_filename: String,
	/// `ProductName`.
	pub product_name: String,
	/// `ProductVersion`: the version as the person reads it.
	pub product_version: String,
	/// `Comments`, such as "Made with Liminal Installer". Empty leaves it out.
	pub comments: String,
	/// `FILEVERSION`.
	pub fixed_file_version: FixedVersion,
	/// `PRODUCTVERSION`.
	pub fixed_product_version: FixedVersion,
}

impl ExeIdentity {
	/// The strings in the order they are written, with their keys. An empty value is left out
	/// of the table, as a resource compiler does for a missing `VALUE`.
	pub fn strings(&self) -> [(&'static str, &str); 9] {
		[
			("CompanyName", &self.company_name),
			("FileDescription", &self.file_description),
			("FileVersion", &self.file_version),
			("InternalName", &self.internal_name),
			("LegalCopyright", &self.legal_copyright),
			("OriginalFilename", &self.original_filename),
			("ProductName", &self.product_name),
			("ProductVersion", &self.product_version),
			("Comments", &self.comments),
		]
	}
}

fn utf16z(s: &str) -> Vec<u8> {
	let mut out: Vec<u8> = s.encode_utf16().flat_map(u16::to_le_bytes).collect();
	out.extend_from_slice(&[0, 0]);
	out
}

fn pad4(out: &mut Vec<u8>) {
	crate::bytes::pad_to(out, 4);
}

/// One node: header, key, padding, value, then each child on a 32-bit boundary. `value_len` is
/// in the unit the node's type uses (UTF-16 units for text, bytes for binary).
fn node(
	key: &str,
	value: &[u8],
	value_len: u16,
	text: bool,
	children: &[Vec<u8>],
) -> Result<Vec<u8>> {
	let mut out = vec![0, 0];
	out.extend_from_slice(&value_len.to_le_bytes());
	out.extend_from_slice(&u16::from(text).to_le_bytes());
	out.extend_from_slice(&utf16z(key));
	pad4(&mut out);
	out.extend_from_slice(value);
	for c in children {
		pad4(&mut out);
		out.extend_from_slice(c);
	}
	let len = u16::try_from(out.len())
		.map_err(|_| Error::BadResourceSet("the version block is over 64 KiB"))?;
	out[0..2].copy_from_slice(&len.to_le_bytes());
	Ok(out)
}

fn check_string(key: &'static str, value: &str) -> Result<()> {
	if value.contains('\0') {
		return Err(Error::BadVersionString {
			key,
			reason: "it contains a NUL character",
		});
	}
	if value.encode_utf16().count() > MAX_STRING_UNITS {
		return Err(Error::BadVersionString {
			key,
			reason: "it is longer than 1024 UTF-16 units",
		});
	}
	Ok(())
}

/// The `RT_VERSION` resource for `id`: fixed block with `FILEOS` `VOS__WINDOWS32` and
/// `FILETYPE` `VFT_APP`, no flags, no date; the string table; the translation.
pub fn version_resource(id: &ExeIdentity) -> Result<Vec<u8>> {
	let (fms, fls) = id.fixed_file_version.ms_ls();
	let (pms, pls) = id.fixed_product_version.ms_ls();
	let fixed: Vec<u8> = [
		FIXED_SIGNATURE,
		0x0001_0000, // dwStrucVersion 1.0
		fms,
		fls,
		pms,
		pls,
		0x3F, // dwFileFlagsMask: every VS_FF_ flag is meaningful
		0,    // dwFileFlags: none
		VOS_WINDOWS32,
		VFT_APP,
		0, // dwFileSubtype
		0, // dwFileDateMS
		0, // dwFileDateLS
	]
	.iter()
	.flat_map(|v| v.to_le_bytes())
	.collect();
	let mut strings = Vec::new();
	for (key, value) in id.strings() {
		check_string(key, value)?;
		if value.is_empty() {
			continue;
		}
		let v = utf16z(value);
		strings.push(node(key, &v, (v.len() / 2) as u16, true, &[])?);
	}
	let (lang, cp) = LANG_CODEPAGE;
	let table = node(&format!("{lang:04X}{cp:04X}"), &[], 0, true, &strings)?;
	let sfi = node("StringFileInfo", &[], 0, true, &[table])?;
	let mut translation = lang.to_le_bytes().to_vec();
	translation.extend_from_slice(&cp.to_le_bytes());
	let var = node("Translation", &translation, 4, false, &[])?;
	let vfi = node("VarFileInfo", &[], 0, true, &[var])?;
	node(
		"VS_VERSION_INFO",
		&fixed,
		fixed.len() as u16,
		false,
		&[sfi, vfi],
	)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn strings_are_checked() {
		let mut id = ExeIdentity {
			product_name: "a\0b".into(),
			..ExeIdentity::default()
		};
		assert!(matches!(
			version_resource(&id),
			Err(Error::BadVersionString {
				key: "ProductName",
				..
			})
		));
		id.product_name = "x".repeat(MAX_STRING_UNITS + 1);
		assert!(version_resource(&id).is_err());
		id.product_name = "x".repeat(MAX_STRING_UNITS);
		assert!(version_resource(&id).is_ok());
	}

	#[test]
	fn every_string_at_the_limit_still_fits_one_node() {
		let s = "é".repeat(MAX_STRING_UNITS);
		let id = ExeIdentity {
			company_name: s.clone(),
			file_description: s.clone(),
			file_version: s.clone(),
			internal_name: s.clone(),
			legal_copyright: s.clone(),
			original_filename: s.clone(),
			product_name: s.clone(),
			product_version: s.clone(),
			comments: s,
			..ExeIdentity::default()
		};
		let v = version_resource(&id).unwrap();
		assert_eq!(u16::from_le_bytes([v[0], v[1]]) as usize, v.len());
	}

	#[test]
	fn the_fixed_version_packs_high_then_low() {
		let v = FixedVersion([1, 2, 3, 4]);
		assert_eq!(v.ms_ls(), (0x0001_0002, 0x0003_0004));
		assert_eq!(FixedVersion::from_ms_ls(0x0001_0002, 0x0003_0004), v);
		assert_eq!(v.to_string(), "1.2.3.4");
	}
}
