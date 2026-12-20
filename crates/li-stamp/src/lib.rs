// Stamping a built setup program: icons, version information and a manifest, as resources.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! `li-stamp` writes a product's identity into a setup program that was built without it. The
//! runtimes are prebuilt and the person building an installer has no linker, so this crate edits
//! the finished executable:
//!
//! - **PE (Windows 95 and later).** [`pe::stamp`] writes a whole resource section (icon groups,
//!   their images, `VERSIONINFO` and the manifest) as the last section, or replaces a last
//!   `.rsrc`, and refuses anything it does not understand.
//! - **NE (Windows 3.1).** [`ne::replace_icon`] and [`ne::stamp_icon_groups`] overwrite a
//!   32 by 32, 16-colour icon image in place; the NE resource table cannot grow.
//!
//! The API takes plain data, an [`ExeIdentity`] and two [`IconSet`]s in a [`Stamp`], and knows
//! nothing of a project. Output is deterministic: the same inputs give the same bytes. Bad input
//! is an [`Error`], never a panic, and every allocation is bounded by the input's size and the
//! limits named in each module. `docs/stamp.md` is the specification.
//!
//! ```no_run
//! use li_stamp::{ExeIdentity, ExecutionLevel, FixedVersion, IconSet, Stamp, pe};
//!
//! # fn demo(exe: &[u8], setup_ico: &[u8], uninstall_ico: &[u8]) -> Result<(), li_stamp::Error> {
//! let stamp = Stamp {
//!     identity: Some(ExeIdentity {
//!         company_name: "Liminal HQ".into(),
//!         file_description: "Quill Setup".into(),
//!         product_name: "Quill".into(),
//!         fixed_file_version: FixedVersion([1, 0, 0, 0]),
//!         ..ExeIdentity::default()
//!     }),
//!     setup_icon: Some(IconSet::parse(setup_ico)?),
//!     uninstall_icon: Some(IconSet::parse(uninstall_ico)?.only_sizes(&[16, 32])),
//!     manifest: Some(ExecutionLevel::RequireAdministrator),
//!     look: Default::default(),
//! };
//! let stamped = pe::stamp(exe, &stamp)?;
//! assert!(stamped.rsrc_len <= li_stamp::DEFAULT_RSRC_BUDGET);
//! # Ok(()) }
//! ```

mod bytes;
mod error;
pub mod ico;
pub mod manifest;
pub mod ne;
pub mod pe;
pub mod read;
pub mod rsrc;
pub mod version;

pub use error::{Error, Result};
pub use ico::{IconImage, IconSet, ImageFormat};
pub use manifest::{ExecutionLevel, Look, manifest_with_look};
pub use rsrc::{DEFAULT_RSRC_BUDGET, GROUP_SETUP, GROUP_UNINSTALL, ResourceSet, Stamp};
pub use version::{ExeIdentity, FixedVersion};
