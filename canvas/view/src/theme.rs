// The look's Lintel themes: the built-in light and dark pairs, a theme's override files and the accent rule.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A canvas window is drawn in one of three looks, picked by `li_render_web::look::look_for` and
//! carried in `RunInfo.look`: Windows 11, Neutral and Afterglow. Each has a light and a dark
//! Lintel theme: a base theme Lintel ships and a set of colour roles laid over it. Windows 11 and
//! Neutral come from the JSON files in `themes/`; Afterglow is Lintel's own pair, untouched.
//!
//! A project's theme may carry `canvas/light.json` and `canvas/dark.json` in the same shape
//! (`{ "name", "base", "roles": { "surface.app": "#f3f3f3", ... } }`). They hold colours only and lie
//! over the built-in pair for the look. `[target.window] accent = "system"` then puts the system's
//! accent colour into the accent roles, darkened or lightened as far as it takes to read.

use std::fmt;

use li_model::Accent;
use lintel_tokens::{OverrideError, Rgba, Theme, ThemeId, ThemeOverride};
use serde_json::Value;

pub use lintel_tokens::Scheme;

const WIN11_LIGHT: &str = include_str!("../themes/win11-light.json");
const WIN11_DARK: &str = include_str!("../themes/win11-dark.json");
const NEUTRAL_LIGHT: &str = include_str!("../themes/neutral-light.json");
const NEUTRAL_DARK: &str = include_str!("../themes/neutral-dark.json");

/// How the pages look, as `RunInfo.look` names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
	/// Fluent colours over Lintel's Afterglow bases: `fizz-modern` or a stage styled `win11`.
	Win11,
	/// The Neutral theme's stone greys and blue accent.
	Neutral,
	/// Lintel's own Afterglow themes, the default.
	Afterglow,
}

impl Look {
	/// The look `RunInfo.look` names. Looks the canvas window does not draw (`dos`, `win95`) are
	/// Afterglow, as the web renderer's are for a `canvas` target.
	pub fn from_run(look: &str) -> Look {
		match look {
			"win11" => Look::Win11,
			"neutral" => Look::Neutral,
			_ => Look::Afterglow,
		}
	}

	/// The look's name, as `RunInfo.look` writes it.
	pub fn as_str(self) -> &'static str {
		match self {
			Look::Win11 => "win11",
			Look::Neutral => "neutral",
			Look::Afterglow => "afterglow",
		}
	}

	fn built_in(self, scheme: Scheme) -> ThemeFile {
		let json = match (self, scheme) {
			(Look::Win11, Scheme::Light) => WIN11_LIGHT,
			(Look::Win11, Scheme::Dark) => WIN11_DARK,
			(Look::Neutral, Scheme::Light) => NEUTRAL_LIGHT,
			(Look::Neutral, Scheme::Dark) => NEUTRAL_DARK,
			(Look::Afterglow, scheme) => {
				return ThemeFile {
					name: None,
					base: Some(ThemeId::for_system(scheme)),
					roles: Vec::new(),
				};
			}
		};
		ThemeFile::parse(json.as_bytes()).expect("a built-in theme file parses")
	}
}

/// A theme file: the base it lies over, if it names one, and the colour roles it sets.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemeFile {
	/// What the file calls itself.
	pub name: Option<String>,
	/// The Lintel theme it lies over, if it names one.
	pub base: Option<ThemeId>,
	/// The roles it sets, as `group.field` with a colour, in file order.
	pub roles: Vec<(String, Rgba)>,
}

/// Why a theme file was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ThemeFileError {
	/// Not JSON.
	Json(String),
	/// JSON, but not an object with a `roles` object.
	Shape(String),
	/// A `base` Lintel does not ship.
	UnknownBase(String),
	/// A role Lintel does not know.
	UnknownRole(String),
	/// A colour that does not parse.
	BadColour {
		/// The role it was for.
		role: String,
		/// What the file said.
		value: String,
	},
}

impl fmt::Display for ThemeFileError {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		match self {
			ThemeFileError::Json(error) => write!(f, "not JSON: {error}"),
			ThemeFileError::Shape(why) => f.write_str(why),
			ThemeFileError::UnknownBase(base) => write!(
				f,
				"`base` is `{base}`, which is not one of {}",
				bases().join(", ")
			),
			ThemeFileError::UnknownRole(role) => write!(f, "`{role}` is not a colour role"),
			ThemeFileError::BadColour { role, value } => {
				write!(f, "`{role}` is `{value}`, which is not a colour")
			}
		}
	}
}

impl std::error::Error for ThemeFileError {}

impl ThemeFile {
	/// Reads a theme file from its bytes. `roles` is required; `name` and `base` are optional.
	pub fn parse(bytes: &[u8]) -> Result<ThemeFile, ThemeFileError> {
		let value: Value = serde_json::from_slice(bytes)
			.map_err(|error| ThemeFileError::Json(error.to_string()))?;
		let object = value
			.as_object()
			.ok_or_else(|| ThemeFileError::Shape("a theme file is a JSON object".into()))?;
		let name = object
			.get("name")
			.and_then(Value::as_str)
			.map(str::to_string);
		let base = match object.get("base") {
			None | Some(Value::Null) => None,
			Some(Value::String(base)) => {
				Some(ThemeId::parse(base).map_err(|_| ThemeFileError::UnknownBase(base.clone()))?)
			}
			Some(_) => return Err(ThemeFileError::Shape("`base` is a string".into())),
		};
		let roles = object
			.get("roles")
			.and_then(Value::as_object)
			.ok_or_else(|| ThemeFileError::Shape("`roles` is an object of colours".into()))?;
		let mut out = Vec::with_capacity(roles.len());
		let mut check = ThemeOverride::new();
		for (role, colour) in roles {
			let text = colour.as_str().ok_or_else(|| ThemeFileError::BadColour {
				role: role.clone(),
				value: colour.to_string(),
			})?;
			check.set_text(role, text).map_err(|error| match error {
				OverrideError::UnknownRole { .. } => ThemeFileError::UnknownRole(role.clone()),
				_ => ThemeFileError::BadColour {
					role: role.clone(),
					value: text.to_string(),
				},
			})?;
			let colour = check.get(role).expect("the role was just set");
			out.push((role.clone(), colour));
		}
		Ok(ThemeFile {
			name,
			base,
			roles: out,
		})
	}
}

/// Every colour role a theme file may set, as `group.field`: Lintel's list.
pub fn roles() -> Vec<String> {
	ThemeOverride::roles()
}

/// Every base a theme file may name: the themes Lintel ships.
pub fn bases() -> Vec<&'static str> {
	ThemeId::ALL.iter().map(|id| id.as_str()).collect()
}

/// A theme's own override files, as the build carries them (`theme-light.json`, `theme-dark.json`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Overrides {
	/// Laid over the light theme.
	pub light: Option<ThemeFile>,
	/// Laid over the dark theme.
	pub dark: Option<ThemeFile>,
}

impl Overrides {
	fn for_scheme(&self, scheme: Scheme) -> Option<&ThemeFile> {
		match scheme {
			Scheme::Light => self.light.as_ref(),
			Scheme::Dark => self.dark.as_ref(),
		}
	}
}

/// The roles the system's accent colour takes when `[target.window] accent = "system"`.
pub const ACCENT_ROLES: [&str; 3] = ["accent.accent", "accent.interactive", "chrome.accent"];

/// The colour for text on an accent fill: white, unless the accent is so light that black reads
/// better.
pub fn on_accent(accent: Rgba) -> Rgba {
	let white = lintel_tokens::contrast(accent, Rgba::rgb(255, 255, 255));
	let black = lintel_tokens::contrast(accent, Rgba::rgb(0, 0, 0));
	if white >= black {
		Rgba::rgb(255, 255, 255)
	} else {
		Rgba::rgb(0, 0, 0)
	}
}

/// A theme ready to draw with: the base, the override over it, and what had to be left out.
#[derive(Clone, Debug)]
pub struct Resolved {
	/// The Lintel theme underneath.
	pub base: ThemeId,
	/// The roles laid over it.
	pub over: ThemeOverride,
	/// The resolved theme.
	pub theme: Theme,
	/// What was left out and why, for the log: an accent or an override Lintel refused because
	/// it took text or the focus ring below their contrast minimums.
	pub notes: Vec<String>,
}

/// The colour roles of `files` laid over one another, then `accent` over the accent roles.
fn layer(files: &[&ThemeFile], accent: Option<Rgba>) -> ThemeOverride {
	let mut over = ThemeOverride::new();
	for file in files {
		for (role, colour) in &file.roles {
			over.set(role, *colour)
				.expect("roles were checked when read");
		}
	}
	if let Some(colour) = accent {
		for role in ACCENT_ROLES {
			over.set(role, colour).expect("a known role");
		}
		let on = on_accent(colour);
		for role in ["chrome.accent_contrast", "chrome.focus_ring_on_accent"] {
			over.set(role, on).expect("a known role");
		}
	}
	over
}

/// The shade of `accent` nearest to it that Lintel accepts over `files`, with its theme: the
/// colour itself, else mixed towards black on a light ground or white on a dark one, which keeps
/// its hue. `None` when not even black or white would do.
fn fit_accent(
	base: ThemeId,
	files: &[&ThemeFile],
	ground: Rgba,
	accent: Rgba,
) -> Option<(Rgba, ThemeOverride, Theme)> {
	let black = Rgba::rgb(0, 0, 0);
	let white = Rgba::rgb(255, 255, 255);
	let end = if lintel_tokens::contrast(ground, black) >= lintel_tokens::contrast(ground, white) {
		black
	} else {
		white
	};
	// The system's colour may carry an alpha; a fill is solid.
	let accent = Rgba::rgb(accent.r, accent.g, accent.b);
	let load = |shade: Rgba| {
		let over = layer(files, Some(shade));
		let theme = Theme::load_with(base, Some(&over)).ok()?;
		Some((shade, over, theme))
	};
	if let Some(found) = load(accent) {
		return Some(found);
	}
	// Contrast with the ground only grows on the way to `end`, so halve the percentage of `end`.
	let (mut fails, mut passes) = (0_u8, 100_u8);
	let mut best = load(end)?;
	while passes - fails > 1 {
		let middle = u8::midpoint(fails, passes);
		match load(accent.mix(f32::from(100 - middle), end)) {
			Some(found) => {
				best = found;
				passes = middle;
			}
			None => fails = middle,
		}
	}
	Some(best)
}

/// The theme for `look` in `scheme`: the built-in pair, the theme's override files over it, then
/// the system accent when `accent` is [`Accent::System`] and the system gave one, in the shade of
/// it that reads on that theme. When Lintel refuses the override files for contrast they are left
/// out and a note says so; the built-in pair always loads.
pub fn resolve(
	look: Look,
	scheme: Scheme,
	overrides: &Overrides,
	accent: Accent,
	system_accent: Option<Rgba>,
) -> Resolved {
	let built_in = look.built_in(scheme);
	let own = overrides.for_scheme(scheme);
	let base = own
		.and_then(|file| file.base)
		.or(built_in.base)
		.unwrap_or(ThemeId::for_system(scheme));
	let system = match accent {
		Accent::System => system_accent,
		Accent::Theme => None,
	};
	let mut attempts: Vec<(ThemeId, Vec<&ThemeFile>, Option<&str>)> =
		vec![(base, std::iter::once(&built_in).chain(own).collect(), None)];
	if own.is_some() {
		attempts.push((
			built_in.base.unwrap_or(ThemeId::for_system(scheme)),
			vec![&built_in],
			Some("the theme's canvas colours are left out: they read too faintly"),
		));
	}
	let mut notes = Vec::new();
	for (base, files, note) in attempts {
		let over = layer(&files, None);
		let theme = match Theme::load_with(base, Some(&over)) {
			Ok(theme) => theme,
			Err(error) => {
				notes.push(error.to_string());
				continue;
			}
		};
		notes.extend(note.map(str::to_string));
		if let Some(system) = system {
			let ground = theme.flatten(theme.surface.app);
			match fit_accent(base, &files, ground, system) {
				Some((shade, over, theme)) => {
					if (shade.r, shade.g, shade.b) != (system.r, system.g, system.b) {
						let way = if shade.luminance() < system.luminance() {
							"darkened"
						} else {
							"lightened"
						};
						notes.push(format!(
							"the system accent colour is {way} to #{:02x}{:02x}{:02x} to read on this theme",
							shade.r, shade.g, shade.b
						));
					}
					return Resolved {
						base,
						over,
						theme,
						notes,
					};
				}
				None => notes.push(
					"the system accent colour is left out: no shade of it reads on this theme"
						.to_string(),
				),
			}
		}
		return Resolved {
			base,
			over,
			theme,
			notes,
		};
	}
	unreachable!("a built-in theme loads: {notes:?}")
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn every_built_in_pair_loads_without_notes() {
		for look in [Look::Win11, Look::Neutral, Look::Afterglow] {
			for scheme in [Scheme::Light, Scheme::Dark] {
				let resolved = resolve(look, scheme, &Overrides::default(), Accent::Theme, None);
				assert!(
					resolved.notes.is_empty(),
					"{look:?} {scheme:?}: {:?}",
					resolved.notes
				);
				assert_eq!(resolved.base.scheme(), scheme, "{look:?}");
			}
		}
	}

	#[test]
	fn a_theme_file_names_what_is_wrong() {
		assert!(matches!(
			ThemeFile::parse(b"{"),
			Err(ThemeFileError::Json(_))
		));
		assert!(matches!(
			ThemeFile::parse(b"[]"),
			Err(ThemeFileError::Shape(_))
		));
		assert_eq!(
			ThemeFile::parse(br#"{"base":"paper","roles":{}}"#),
			Err(ThemeFileError::UnknownBase("paper".into()))
		);
		assert_eq!(
			ThemeFile::parse(br##"{"roles":{"surface.nope":"#ffffff"}}"##),
			Err(ThemeFileError::UnknownRole("surface.nope".into()))
		);
		assert_eq!(
			ThemeFile::parse(br#"{"roles":{"surface.app":"blue-ish"}}"#),
			Err(ThemeFileError::BadColour {
				role: "surface.app".into(),
				value: "blue-ish".into()
			})
		);
	}

	#[test]
	fn on_accent_picks_the_legible_text() {
		assert_eq!(on_accent(Rgba::rgb(0, 95, 184)), Rgba::rgb(255, 255, 255));
		assert_eq!(on_accent(Rgba::rgb(255, 230, 120)), Rgba::rgb(0, 0, 0));
	}
}
