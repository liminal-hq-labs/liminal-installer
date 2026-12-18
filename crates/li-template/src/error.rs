// The error every template operation returns: a kind to branch on and a message to show.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::fmt;
use std::path::Path;

/// What went wrong, in terms a caller can branch on. The wire name is the snake_case form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
	/// The folder or its `template.toml` is not a valid template.
	InvalidTemplate,
	/// The template's `format` is newer than this build reads.
	NewerFormat,
	/// No template has that kind and id.
	UnknownTemplate,
	/// A parameter value is not acceptable.
	InvalidParam,
	/// A parameter the template does not declare was given.
	UnknownParam,
	/// A parameter with no default was not given.
	MissingParam,
	/// A path would land outside the folder being written.
	PathEscape,
	/// The folder already holds a project and `force` was not set.
	Exists,
	/// This kind of template is applied by the Studio, not by this function.
	Unsupported,
	/// Reading or writing a file failed.
	Io,
}

impl ErrorKind {
	/// The snake_case name used on the wire and in the command line's messages.
	pub fn as_str(self) -> &'static str {
		match self {
			ErrorKind::InvalidTemplate => "invalid_template",
			ErrorKind::NewerFormat => "newer_format",
			ErrorKind::UnknownTemplate => "unknown_template",
			ErrorKind::InvalidParam => "invalid_param",
			ErrorKind::UnknownParam => "unknown_param",
			ErrorKind::MissingParam => "missing_param",
			ErrorKind::PathEscape => "path_escape",
			ErrorKind::Exists => "exists",
			ErrorKind::Unsupported => "unsupported",
			ErrorKind::Io => "io",
		}
	}
}

/// A failed template operation: `{ kind, message }`, as every failure in the project is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateError {
	pub kind: ErrorKind,
	pub message: String,
}

impl TemplateError {
	pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
		Self {
			kind,
			message: message.into(),
		}
	}

	pub(crate) fn invalid(message: impl Into<String>) -> Self {
		Self::new(ErrorKind::InvalidTemplate, message)
	}

	pub(crate) fn param(id: &str, why: impl fmt::Display) -> Self {
		Self::new(ErrorKind::InvalidParam, format!("{id}: {why}"))
	}

	pub(crate) fn io(path: &Path, e: impl fmt::Display) -> Self {
		Self::new(ErrorKind::Io, format!("{}: {e}", path.display()))
	}
}

impl fmt::Display for TemplateError {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.write_str(&self.message)
	}
}

impl std::error::Error for TemplateError {}

pub type Result<T> = std::result::Result<T, TemplateError>;
