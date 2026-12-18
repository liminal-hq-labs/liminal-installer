// Templates for new projects, pages and themes: the folder format, typed parameters, and the one
// function that plans and applies a project template for the command line, the Studio and MCP.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A template is a folder with a `template.toml`. This crate parses it ([`Template`]), lists the
//! bundled ones and a person's own ([`Catalog`]), checks and fills parameters ([`Params`]) and
//! turns a project template into files ([`plan`], [`apply`]). It has no UI dependency and never
//! panics on a bad template or bad values: every refusal is a [`TemplateError`].

mod catalog;
mod error;
mod fill;
mod manifest;
mod params;
mod plan;

pub use catalog::Catalog;
pub use error::{ErrorKind, Result, TemplateError};
pub use manifest::{
	FORMAT, Kind, Param, ParamKind, Template, TemplateFile, validate_product_id, validate_text,
};
pub use params::{Params, Value};
pub use plan::{ApplyOptions, TemplateWrite, apply, fill_files, plan};

mod bundled {
	include!(concat!(env!("OUT_DIR"), "/bundled.rs"));
}
