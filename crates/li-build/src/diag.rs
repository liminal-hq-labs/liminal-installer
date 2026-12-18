// Diagnostics and reports produced by `check`.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum Severity {
	Error,
	Warning,
}

/// The part of the project a finding is about, so an editor can mark the row at fault. Every
/// field is optional and a finding names only what it knows.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DiagnosticAt {
	#[serde(skip_serializing_if = "Option::is_none")]
	#[cfg_attr(feature = "ts", ts(optional))]
	pub component: Option<String>,
	/// The rule within the component, named by its `from` pattern.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[cfg_attr(feature = "ts", ts(optional))]
	pub rule: Option<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	#[cfg_attr(feature = "ts", ts(optional))]
	pub target: Option<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	#[cfg_attr(feature = "ts", ts(optional))]
	pub flow: Option<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	#[cfg_attr(feature = "ts", ts(optional))]
	pub step: Option<String>,
	#[serde(skip_serializing_if = "Option::is_none")]
	#[cfg_attr(feature = "ts", ts(optional))]
	pub layout: Option<String>,
	/// An output name of a target, such as `floppy-1440`.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[cfg_attr(feature = "ts", ts(optional))]
	pub output: Option<String>,
}

impl DiagnosticAt {
	pub fn target(id: impl Into<String>) -> Self {
		DiagnosticAt {
			target: Some(id.into()),
			..Default::default()
		}
	}

	pub fn component(id: impl Into<String>) -> Self {
		DiagnosticAt {
			component: Some(id.into()),
			..Default::default()
		}
	}

	pub fn layout(id: impl Into<String>) -> Self {
		DiagnosticAt {
			layout: Some(id.into()),
			..Default::default()
		}
	}

	pub fn step(flow: impl Into<String>, step: impl Into<String>) -> Self {
		DiagnosticAt {
			flow: Some(flow.into()),
			step: Some(step.into()),
			..Default::default()
		}
	}

	pub fn with_target(mut self, id: impl Into<String>) -> Self {
		self.target = Some(id.into());
		self
	}

	pub fn with_rule(mut self, from: impl Into<String>) -> Self {
		self.rule = Some(from.into());
		self
	}

	pub fn with_layout(mut self, id: impl Into<String>) -> Self {
		self.layout = Some(id.into());
		self
	}
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Diagnostic {
	pub severity: Severity,
	/// A stable short code such as `missing-layout`.
	pub code: String,
	pub message: String,
	/// The file the problem is in, relative to the project root.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[cfg_attr(feature = "ts", ts(optional))]
	pub file: Option<String>,
	/// The component, rule, target, step or layout at fault, when the finding knows it.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[cfg_attr(feature = "ts", ts(optional))]
	pub at: Option<Box<DiagnosticAt>>,
}

impl Diagnostic {
	pub fn error(code: &str, message: impl Into<String>) -> Self {
		Self::new(Severity::Error, code, message)
	}

	pub fn warning(code: &str, message: impl Into<String>) -> Self {
		Self::new(Severity::Warning, code, message)
	}

	fn new(severity: Severity, code: &str, message: impl Into<String>) -> Self {
		Diagnostic {
			severity,
			code: code.to_owned(),
			message: message.into(),
			file: None,
			at: None,
		}
	}

	pub fn in_file(mut self, file: impl Into<String>) -> Self {
		self.file = Some(file.into());
		self
	}

	pub fn at(mut self, at: DiagnosticAt) -> Self {
		self.at = Some(Box::new(at));
		self
	}
}

/// The outcome of `check`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
	pub ok: bool,
	pub targets: Vec<String>,
	pub errors: usize,
	pub warnings: usize,
	pub diagnostics: Vec<Diagnostic>,
}

impl Report {
	pub fn new(targets: Vec<String>, diagnostics: Vec<Diagnostic>) -> Report {
		let errors = diagnostics
			.iter()
			.filter(|d| d.severity == Severity::Error)
			.count();
		Report {
			ok: errors == 0,
			targets,
			errors,
			warnings: diagnostics.len() - errors,
			diagnostics,
		}
	}

	/// 0 when there are no errors, 1 otherwise. Warnings do not fail a check.
	pub fn exit_code(&self) -> u8 {
		u8::from(!self.ok)
	}

	pub fn render_text(&self) -> String {
		let mut out = String::new();
		for d in &self.diagnostics {
			let level = match d.severity {
				Severity::Error => "error",
				Severity::Warning => "warning",
			};
			out.push_str(&format!("{level}[{}]: {}\n", d.code, d.message));
			if let Some(f) = &d.file {
				out.push_str(&format!("  --> {f}\n"));
			}
		}
		out.push_str(&format!(
			"Checked {} target{}: {} error{}, {} warning{}.\n",
			self.targets.len(),
			plural(self.targets.len()),
			self.errors,
			plural(self.errors),
			self.warnings,
			plural(self.warnings),
		));
		out
	}
}

fn plural(n: usize) -> &'static str {
	if n == 1 { "" } else { "s" }
}
