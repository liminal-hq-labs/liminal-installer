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

/// Every surface an accent colour is read on, as Lintel's contrast floor lists them.
fn accent_surfaces(theme: &lintel_tokens::Theme) -> Vec<Rgba> {
	let (s, c) = (&theme.surface, &theme.chrome);
	[
		s.app,
		s.sidebar,
		s.panel,
		s.card,
		s.card_hover,
		s.modal,
		s.input,
		s.raised,
		c.bg_chrome,
		c.bg_menu,
		c.bg_raised,
		c.bg_shell,
		c.bg_settings_pane,
		c.bg_settings_nav,
		c.field_bg,
	]
	.into_iter()
	.map(|colour| theme.flatten(colour))
	.collect()
}

/// Hue in degrees, or nothing for a grey.
fn hue(colour: Rgba) -> Option<f64> {
	let [r, g, b] = [colour.r, colour.g, colour.b].map(f64::from);
	let max = r.max(g).max(b);
	let span = max - r.min(g).min(b);
	(span >= 24.0).then(|| {
		let sixth = if max == r {
			((g - b) / span).rem_euclid(6.0)
		} else if max == g {
			(b - r) / span + 2.0
		} else {
			(r - g) / span + 4.0
		};
		sixth * 60.0
	})
}

#[test]
fn every_system_accent_shows_as_a_shade_that_reads() {
	let accents = [
		// Windows' default blue, then its extremes and some awkward ones.
		"#0078d4", "#ffffff", "#000000", "#ffff00", "#00ff00", "#0000ff", "#ff0000", "#ff00ff",
		"#00ffff", "#808080", "#fff380", "#1a0033",
	];
	for text in accents {
		let system = Rgba::parse(text).unwrap();
		for look in [Look::Win11, Look::Neutral, Look::Afterglow] {
			for scheme in [Scheme::Light, Scheme::Dark] {
				let at = format!("{text} on {look:?} {scheme:?}");
				let resolved = theme::resolve(
					look,
					scheme,
					&Overrides::default(),
					Accent::System,
					Some(system),
				);
				let shade = resolved.theme.chrome.accent;
				for role in theme::ACCENT_ROLES {
					assert_eq!(resolved.over.get(role), Some(shade), "{at}: {role}");
				}
				for surface in accent_surfaces(&resolved.theme) {
					let ratio = lintel_tokens::contrast(shade, surface);
					assert!(ratio >= 4.49, "{at}: {shade:?} reads {ratio:.2}");
				}
				let on = resolved.theme.chrome.accent_contrast;
				assert!(
					lintel_tokens::contrast(shade, on) >= 4.5,
					"{at}: text on it"
				);
				if let (Some(from), Some(to)) = (hue(system), hue(shade)) {
					let apart = (from - to).abs();
					assert!(apart.min(360.0 - apart) < 4.0, "{at}: {shade:?}");
				}
			}
		}
	}
}

#[test]
fn an_accent_that_reads_is_used_as_the_system_gave_it() {
	let system = Rgba::rgb(0x00, 0x78, 0xd4);
	let resolve = |scheme| {
		theme::resolve(
			Look::Win11,
			scheme,
			&Overrides::default(),
			Accent::System,
			Some(system),
		)
	};
	// Windows' blue is too faint for the light look and darkens; a note says so.
	let light = resolve(Scheme::Light);
	let shade = light.theme.chrome.accent;
	assert!(shade.b < system.b && shade != system, "{shade:?}");
	assert!(
		light.notes.iter().any(|n| n.contains("darkened")),
		"{:?}",
		light.notes
	);
	// On the dark look it lightens instead.
	let dark = resolve(Scheme::Dark).theme.chrome.accent;
	assert!(dark.b > system.b, "{dark:?}");
	// A colour that already reads is left as it is.
	let violet = Rgba::rgb(0x8a, 0x2b, 0xe2);
	let kept = theme::resolve(
		Look::Win11,
		Scheme::Light,
		&Overrides::default(),
		Accent::System,
		Some(violet),
	);
	assert_eq!(kept.theme.chrome.accent, violet);
	assert!(kept.notes.is_empty(), "{:?}", kept.notes);
}
