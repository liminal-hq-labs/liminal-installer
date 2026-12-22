// What the view's tests share: the captured pages, headless pages ready to draw, and the goldens.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

#![allow(dead_code)]

use std::path::{Path, PathBuf};

use li_canvas_view::frame::decode_png;
use li_canvas_view::{Headless, Overrides, Scheme, Shot};
use li_render_web::{PageKind, PageView, ProgressView, RunEvent, RunInfo};
use lintel_render::Frame;

/// The examples whose install the tests draw, as `tools/capture-pages.sh` captured them.
pub const EXAMPLES: [&str; 3] = ["lt-fizz", "neutral", "planboard"];

/// Every event of an example's captured install.
pub fn events(example: &str) -> Vec<RunEvent> {
	let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/pages/{example}.jsonl"));
	std::fs::read_to_string(&path)
		.unwrap_or_else(|e| panic!("{path:?}: {e}"))
		.lines()
		.map(|line| serde_json::from_str(line).expect("an event"))
		.collect()
}

/// The run and its pages, each commit page with the reading nearest half way.
pub fn pages(example: &str) -> (RunInfo, Vec<(PageView, Option<ProgressView>)>) {
	let events = events(example);
	let info = events
		.iter()
		.find_map(|e| match e {
			RunEvent::Info { info } => Some(info.clone()),
			_ => None,
		})
		.expect("an info event");
	let readings: Vec<ProgressView> = events
		.iter()
		.filter_map(|e| match e {
			RunEvent::Progress { progress } => Some(progress.clone()),
			_ => None,
		})
		.collect();
	// A small example copies its files in a step or two, so the reading drawn is the last one
	// before the end, moved to 40 percent: a meter part way along.
	let middle = readings
		.iter()
		.rev()
		.find(|r| r.total < 1.0)
		.cloned()
		.map(|mut r| {
			r.total = 0.4;
			r.file_fraction = 0.4;
			r.vars.insert("progress.percent".into(), "40".into());
			r
		});
	let pages = events
		.into_iter()
		.filter_map(|e| match e {
			RunEvent::Page { page } => {
				let reading = (page.kind == PageKind::Commit)
					.then(|| middle.clone())
					.flatten();
				Some((page, reading))
			}
			_ => None,
		})
		.collect();
	(info, pages)
}

/// The page with `step` of an example.
pub fn page(example: &str, step: &str) -> (RunInfo, PageView, Option<ProgressView>) {
	let (info, pages) = pages(example);
	let (page, reading) = pages
		.into_iter()
		.find(|(p, _)| p.step == step)
		.unwrap_or_else(|| panic!("{example} has no page {step}"));
	(info, page, reading)
}

/// A shot of a page.
pub fn shot(info: RunInfo, page: PageView, progress: Option<ProgressView>, scheme: Scheme) -> Shot {
	Shot {
		info,
		page,
		progress,
		scheme,
		overrides: Overrides::default(),
		system_accent: None,
	}
}

/// The page with `step` of an example, headless, light.
pub fn headless(example: &str, step: &str) -> Headless {
	let (info, page, progress) = page(example, step);
	Headless::new(shot(info, page, progress, Scheme::Light))
}

fn golden_dir() -> PathBuf {
	Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden")
}

fn failure_dir() -> PathBuf {
	match std::env::var_os("LI_GOLDEN_FAILURES") {
		Some(dir) if !dir.is_empty() => PathBuf::from(dir),
		_ => std::env::temp_dir().join("li-canvas-view-golden-failures"),
	}
}

/// Whether goldens are being rewritten: `LI_UPDATE_GOLDEN=1`.
pub fn updating() -> bool {
	std::env::var_os("LI_UPDATE_GOLDEN").is_some_and(|v| v == "1")
}

fn write(path: &Path, bytes: &[u8]) {
	std::fs::create_dir_all(path.parent().unwrap()).unwrap();
	std::fs::write(path, bytes).unwrap();
}

/// Checks a frame against `tests/golden/<name>.png` by its decoded pixels (so the encoder's own
/// choices never matter), rewriting it under `LI_UPDATE_GOLDEN=1` when it is missing or differs.
pub fn assert_png(name: &str, frame: &Frame) {
	let path = golden_dir().join(format!("{name}.png"));
	let actual = frame.to_straight();
	let golden = std::fs::read(&path).ok().map(|b| decode_png(&b));
	if let Some(Ok((w, h, rgba))) = &golden
		&& (*w, *h) == (frame.width, frame.height)
		&& *rgba == actual
	{
		return;
	}
	let png = li_canvas_view::frame::encode_png(frame);
	if updating() {
		write(&path, &png);
		return;
	}
	let drawn = failure_dir().join(format!("{name}.png"));
	write(&drawn, &png);
	let why = match golden {
		None => "does not exist".to_string(),
		Some(Err(e)) => format!("cannot be read: {e}"),
		Some(Ok((w, h, _))) if (w, h) != (frame.width, frame.height) => {
			format!(
				"is {w}x{h} and the frame is {}x{}",
				frame.width, frame.height
			)
		}
		Some(Ok((_, _, rgba))) => {
			let differ = rgba
				.as_chunks::<4>()
				.0
				.iter()
				.zip(actual.as_chunks::<4>().0)
				.filter(|(a, b)| a != b)
				.count();
			format!("differs in {differ} pixels")
		}
	};
	panic!(
		"golden {name} {why}; the frame drawn is {drawn:?}; rewrite with LI_UPDATE_GOLDEN=1 if meant"
	);
}

/// Checks text against `tests/golden/<name>.txt`, rewriting it under `LI_UPDATE_GOLDEN=1`.
pub fn assert_text(name: &str, text: &str) {
	let path = golden_dir().join(format!("{name}.txt"));
	let golden = std::fs::read_to_string(&path)
		.ok()
		.map(|t| t.replace("\r\n", "\n"));
	if golden.as_deref() == Some(text) {
		return;
	}
	if updating() {
		write(&path, text.as_bytes());
		return;
	}
	panic!(
		"golden {name} differs\n--- golden\n{}--- actual\n{text}---\nrewrite with LI_UPDATE_GOLDEN=1 if meant",
		golden.unwrap_or_default()
	);
}
