// The theme rules: override files lie over the built-in pair, the accent rule, and the role table li-build checks against.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

mod common;

use li_canvas_view::theme::{self, Look, Overrides, Scheme, ThemeFile};
use li_canvas_view::{Headless, Shot};
use li_model::Accent;
use lintel_tokens::Rgba;

fn file(json: &str) -> ThemeFile {
	ThemeFile::parse(json.as_bytes()).unwrap()
}

#[test]
fn an_override_file_lies_over_the_built_in_pair() {
	let overrides = Overrides {
		light: Some(file(
			r##"{ "roles": { "surface.app": "#fdf6e3", "accent.accent": "#005a9e" } }"##,
		)),
		dark: None,
	};
	let light = theme::resolve(Look::Win11, Scheme::Light, &overrides, Accent::Theme, None);
	assert!(light.notes.is_empty(), "{:?}", light.notes);
	assert_eq!(light.theme.surface.app, Rgba::rgb(0xfd, 0xf6, 0xe3));
	assert_eq!(light.theme.accent.accent, Rgba::rgb(0x00, 0x5a, 0x9e));
	// A role the file leaves alone keeps the built-in pair's colour.
	assert_eq!(light.theme.text.link, Rgba::rgb(0x00, 0x5f, 0xb8));
	// The dark theme has no file, so it is the built-in one.
	let dark = theme::resolve(Look::Win11, Scheme::Dark, &overrides, Accent::Theme, None);
	let plain = theme::resolve(
		Look::Win11,
		Scheme::Dark,
		&Overrides::default(),
		Accent::Theme,
		None,
	);
	assert_eq!(dark.theme.surface.app, plain.theme.surface.app);
}

#[test]
fn the_override_changes_the_frame() {
	let (info, page, _) = common::page("lt-fizz", "welcome");
	let plain = Headless::new(common::shot(
		info.clone(),
		page.clone(),
		None,
		Scheme::Light,
	))
	.frame(1.0);
	let mut shot: Shot = common::shot(info, page, None, Scheme::Light);
	shot.overrides.light = Some(file(r##"{ "roles": { "surface.sidebar": "#e8f0e8" } }"##));
	let over = Headless::new(shot).frame(1.0);
	assert_ne!(plain.to_straight(), over.to_straight());
}

#[test]
fn a_system_accent_fills_the_accent_roles() {
	let system = Rgba::rgb(0x8a, 0x2b, 0xe2);
	let resolved = theme::resolve(
		Look::Win11,
		Scheme::Light,
		&Overrides::default(),
		Accent::System,
		Some(system),
	);
	assert!(resolved.notes.is_empty(), "{:?}", resolved.notes);
	for role in theme::ACCENT_ROLES {
		assert_eq!(resolved.over.get(role), Some(system), "{role}");
	}
	assert_eq!(
		resolved.over.get("chrome.accent_contrast"),
		Some(Rgba::rgb(255, 255, 255))
	);
	// `theme` keeps the look's own colour, whatever the system says.
	let kept = theme::resolve(
		Look::Win11,
		Scheme::Light,
		&Overrides::default(),
		Accent::Theme,
		Some(system),
	);
	assert_eq!(kept.theme.accent.accent, Rgba::rgb(0x00, 0x5f, 0xb8));
}

#[test]
fn a_faint_system_accent_is_left_out_with_a_note() {
	let faint = Rgba::rgb(0xff, 0xf3, 0x80);
	let resolved = theme::resolve(
		Look::Win11,
		Scheme::Light,
		&Overrides::default(),
		Accent::System,
		Some(faint),
	);
	assert_eq!(resolved.theme.accent.accent, Rgba::rgb(0x00, 0x5f, 0xb8));
	assert!(
		resolved.notes.iter().any(|n| n.contains("system accent")),
		"{:?}",
		resolved.notes
	);
}

#[test]
fn every_look_names_its_run_look() {
	for look in [Look::Win11, Look::Neutral, Look::Afterglow] {
		assert_eq!(Look::from_run(look.as_str()), look);
	}
	assert_eq!(Look::from_run("win95"), Look::Afterglow);
}

/// `liminst check`'s `canvas-theme-invalid` refuses a role or base not in li-build's tables; they
/// must be exactly what the pinned Lintel accepts.
#[test]
fn li_builds_role_and_base_tables_match_lintel() {
	let mut ours: Vec<&str> = li_build::canvas_theme::CANVAS_ROLES.to_vec();
	ours.sort_unstable();
	let mut lintel = theme::roles();
	lintel.sort_unstable();
	assert_eq!(
		ours, lintel,
		"li-build's CANVAS_ROLES differs from Lintel's colour roles"
	);
	let mut bases: Vec<&str> = li_build::canvas_theme::CANVAS_BASES.to_vec();
	bases.sort_unstable();
	let mut lintel_bases = theme::bases();
	lintel_bases.sort_unstable();
	assert_eq!(
		bases, lintel_bases,
		"li-build's CANVAS_BASES differs from Lintel's themes"
	);
}

#[test]
fn the_built_in_files_are_files_li_build_accepts() {
	for json in [
		include_str!("../themes/win11-light.json"),
		include_str!("../themes/win11-dark.json"),
		include_str!("../themes/neutral-light.json"),
		include_str!("../themes/neutral-dark.json"),
	] {
		let problems = li_build::canvas_theme::problems(json);
		assert!(problems.is_empty(), "{problems:?}");
	}
}
