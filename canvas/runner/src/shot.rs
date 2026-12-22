// `--shot`: the flow run headless up to one step, and that page drawn to a PNG.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::process::ExitCode;

use li_canvas_view::{Headless, Scheme, Shot};
use li_render_web::{
	PageAnswer, PageKind, PageView, ProgressView, RunEvent, RunInfo, Session, next_is_disabled,
};
use li_runner::parse_answers;

use crate::cli::CanvasCli;

/// Draws the page of the step `--shot` names and writes it to `--out`. The CPU renderer, the bundled
/// fonts and the theme's own accent, so the same page gives the same pixels on every machine.
pub fn run(cli: CanvasCli) -> ExitCode {
	let (Some(step), Some(out)) = (cli.shot.clone(), cli.out.clone()) else {
		return ExitCode::from(2);
	};
	let answers = match parse_answers(&cli.web.runner.answers) {
		Ok(answers) => answers,
		Err(error) => {
			eprintln!("liminal-canvas: {error}");
			return ExitCode::from(2);
		}
	};
	let scheme = cli.theme.map_or(Scheme::Light, crate::cli::Theme::scheme);
	let session = Session::spawn(cli.web.runner);
	let mut info: Option<RunInfo> = None;
	let mut found: Option<(PageView, Option<ProgressView>)> = None;
	let mut seen = Vec::new();
	let mut why = None;
	while let Some(event) = session.recv() {
		match event {
			RunEvent::Info { info: run } => info = Some(run),
			RunEvent::Page { page } => {
				if found.is_some() {
					// The commit page's readings are over.
					break;
				}
				seen.push(page.step.clone());
				if page.step == step {
					let commit = page.kind == PageKind::Commit;
					found = Some((page, None));
					if !commit {
						break;
					}
				} else if page.kind != PageKind::Commit {
					let mut state = page.state.clone();
					state.extend(answers.clone());
					let off = session.update(&state).disabled;
					if page
						.layout
						.as_ref()
						.is_some_and(|tree| next_is_disabled(tree, &off))
					{
						why = Some(format!(
							"page `{}` has Next switched off; answer what it asks with --answer",
							page.step
						));
						break;
					}
					session.answer(PageAnswer {
						action: "next".into(),
						state: answers.clone(),
					});
				}
			}
			// The reading nearest half way, for a commit page.
			RunEvent::Progress { progress } => {
				if let Some((_, reading)) = &mut found
					&& (progress.total - 0.5).abs()
						< reading.as_ref().map_or(1.0, |r| (r.total - 0.5).abs())
				{
					*reading = Some(progress);
				}
			}
			RunEvent::Failed { message } => why = Some(message),
			RunEvent::Done | RunEvent::Cancelled => {}
		}
	}
	// A page before the commit changes nothing, and cancelling ends the flow. After it the work is
	// done already.
	session.cancel();
	while session.recv().is_some() {}
	let _ = session.finish();
	let (Some(info), Some((page, progress))) = (info, found) else {
		eprintln!(
			"liminal-canvas: {}",
			why.unwrap_or_else(|| format!(
				"no page for the step `{step}`; the flow showed {}",
				seen.join(", ")
			))
		);
		return ExitCode::from(1);
	};
	let mut drawn = Headless::new(Shot {
		info,
		page,
		progress,
		scheme,
		overrides: crate::sidecar::Sidecars::load(None).overrides(),
		system_accent: None,
	});
	for note in &drawn.notes {
		eprintln!("liminal-canvas: {note}");
	}
	if let Err(error) = std::fs::write(&out, drawn.png(cli.scale)) {
		eprintln!("liminal-canvas: {}: {error}", out.display());
		return ExitCode::from(1);
	}
	ExitCode::SUCCESS
}
