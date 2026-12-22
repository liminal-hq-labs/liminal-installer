// `--headless`: the web runner's headless run, keeping what the setup carries.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::path::Path;
use std::process::ExitCode;

use li_render_web::{RunEvent, run_headless};
use li_runner::{exit_code, parse_answers};
use serde_json::Value;

use crate::cli::CanvasCli;

/// Runs with no window: every page is answered from `--answer`. Prints the steps, writes the events
/// when asked, and returns the runner's exit code.
pub fn run(cli: CanvasCli) -> ExitCode {
	let answers = match parse_answers(&cli.web.runner.answers) {
		Ok(answers) => answers,
		Err(error) => {
			eprintln!("liminal-canvas: {error}");
			return ExitCode::from(2);
		}
	};
	let chosen = ["install_dir", "install.path"]
		.iter()
		.find_map(|key| answers.get(*key).and_then(Value::as_str))
		.map(str::to_owned);
	// Read before the run: an uninstall removes the kept files it may come from.
	let sidecars = crate::sidecar::Sidecars::load(cli.web.runner.install_dir.as_deref());
	let report = run_headless(cli.web.runner, answers);
	for event in &report.events {
		if let RunEvent::Page { page } = event {
			println!("page {}", page.step);
		}
	}
	if let Some(path) = &cli.web.events {
		let lines: Vec<String> = report
			.events
			.iter()
			.filter_map(|e| serde_json::to_string(e).ok())
			.collect();
		if let Err(error) = std::fs::write(path, lines.join("\n") + "\n") {
			eprintln!("liminal-canvas: {}: {error}", path.display());
			return ExitCode::from(1);
		}
	}
	if report.result.is_ok() {
		let dir = chosen.or_else(|| {
			report.events.iter().find_map(|e| match e {
				RunEvent::Info { info } => Some(info.install_dir.clone()),
				_ => None,
			})
		});
		if let Some(dir) = dir {
			sidecars.keep(Path::new(&dir));
		}
	}
	exit_code(report.result)
}
