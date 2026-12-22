// The few words the view says itself; every page's own text is the project's.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! en-CA, sentence case. The runner's catalogue (with its pseudo-locales) takes these over when it
//! has one; until then they are here, so the view can be drawn and tested on its own.

use li_render_web::RunMode;

/// What a `custom` node shows: the canvas window does not draw a theme's own elements.
pub const NOT_DRAWN: &str = "This part of the page is not drawn by this window.";

/// The Browse button beside a path field that names no label of its own.
pub const BROWSE: &str = "Browse…";

/// The name of the title bar's group of window buttons.
pub const WINDOW: &str = "Window";

/// The name of the side rail when the theme gives it none.
pub const STEPS: &str = "Setup steps";

/// The name of the footer's row of buttons.
pub const ACTIONS: &str = "Actions";

/// The caption of a `progress` node with `role = "steps"` and no text of its own.
pub fn step_of(value: f64, max: f64) -> String {
	format!("Step {} of {}", value.round(), max.round())
}

/// What a screen reader hears as the commit passes each tenth.
pub fn percent(percent: u32) -> String {
	format!("{percent} percent")
}

/// The window's title when the page's frame names none.
pub fn title(mode: RunMode, name: &str) -> String {
	match mode {
		RunMode::Update => format!("{name} Update"),
		RunMode::Repair => format!("{name} Repair"),
		RunMode::Uninstall => format!("{name} Uninstall"),
		RunMode::Install | RunMode::Modify => format!("{name} Setup"),
	}
}
