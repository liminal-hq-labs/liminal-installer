// PNG and accessibility goldens of every captured page, light and dark, with the tree's rules checked on each.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

mod common;

use li_canvas_view::{Headless, Scheme};
use li_model::Accent;
use lintel_tokens::Rgba;

fn scheme_name(scheme: Scheme) -> &'static str {
	match scheme {
		Scheme::Light => "light",
		Scheme::Dark => "dark",
	}
}

/// Lt. Fizz (Windows 11) and Neutral at scale 1 and 2; Planboard (Afterglow) at scale 1.
fn scales(example: &str) -> &'static [f64] {
	match example {
		"planboard" => &[1.0],
		_ => &[1.0, 2.0],
	}
}

fn check_example(example: &str) {
	let (info, pages) = common::pages(example);
	for (index, (page, progress)) in pages.into_iter().enumerate() {
		let name = format!("{example}/{:02}-{}", index + 1, page.step);
		for scheme in [Scheme::Light, Scheme::Dark] {
			let mut ui = Headless::new(common::shot(
				info.clone(),
				page.clone(),
				progress.clone(),
				scheme,
			));
			assert!(ui.notes.is_empty(), "{name}: {:?}", ui.notes);
			for &scale in scales(example) {
				let frame = ui.frame(scale);
				common::assert_png(&format!("{name}-{}-{scale}x", scheme_name(scheme)), &frame);
			}
			if scheme == Scheme::Light {
				let unnamed = ui.unnamed_focusable();
				assert!(
					unnamed.is_empty(),
					"{name}: focusable nodes with no name: {unnamed:?}"
				);
				common::assert_text(&format!("{name}.a11y"), &ui.a11y_text());
			}
		}
	}
}

#[test]
fn lt_fizz_pages_match_their_goldens() {
	check_example("lt-fizz");
}

#[test]
fn neutral_pages_match_their_goldens() {
	check_example("neutral");
}

#[test]
fn planboard_pages_match_their_goldens() {
	check_example("planboard");
}

/// Windows' default blue as the system accent on the Windows 11 look: the light theme draws a
/// darker shade of it and the dark theme a lighter one.
#[test]
fn the_default_windows_accent_matches_its_goldens() {
	for step in ["components", "copying"] {
		let (mut info, page, progress) = common::page("lt-fizz", step);
		info.window.accent = Accent::System;
		for scheme in [Scheme::Light, Scheme::Dark] {
			let mut shot = common::shot(info.clone(), page.clone(), progress.clone(), scheme);
			shot.system_accent = Some(Rgba::rgb(0x00, 0x78, 0xd4));
			let frame = Headless::new(shot).frame(1.0);
			common::assert_png(&format!("accent/{step}-{}-1x", scheme_name(scheme)), &frame);
		}
	}
}
