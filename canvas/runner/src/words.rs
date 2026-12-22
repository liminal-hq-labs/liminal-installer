// The runner's own words, for the screens and dialogs a project's flow does not have.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! en-CA, sentence case, the web runner's wording. Lintel's catalogue is compiled into
//! `lintel-i18n` and takes no application messages, so these live here and have no pseudo-locales.

use li_render_web::RunMode;

pub const CONFIRM_TITLE: &str = "Exit setup?";
/// A dialog's lines do not wrap, so each is short.
pub const CONFIRM_BODY: &str = "Setup is not finished.";
pub const CONFIRM_DETAIL: &str = "If you exit now, every change is undone.";
pub const CONFIRM_EXIT: &str = "Exit setup";
pub const CONFIRM_STAY: &str = "Keep going";
pub const CHOOSE_FOLDER: &str = "Choose a folder";
pub const NO_CHOOSER_TITLE: &str = "No folder chooser";
pub const NO_CHOOSER_BODY: &str = "Setup could not open a folder chooser.";
pub const NO_CHOOSER_DETAIL: &str = "Type the folder into the box instead.";
pub const WORKING_BODY: &str =
	"Please wait. Setup can be cancelled, and every change is then undone.";
pub const PROGRESS: &str = "Overall progress";
pub const DONE_BODY: &str = "Setup is complete.";
pub const FAILED_TITLE: &str = "Setup could not finish";
pub const CLOSE: &str = "Close";
pub const CANCEL: &str = "Cancel";

/// The heading of the screen shown while the work runs with no page of the flow's own.
pub fn working(mode: RunMode, name: &str) -> String {
	match mode {
		RunMode::Install => format!("Installing {name}"),
		RunMode::Update => format!("Updating {name}"),
		RunMode::Modify => format!("Changing {name}"),
		RunMode::Repair => format!("Repairing {name}"),
		RunMode::Uninstall => format!("Removing {name}"),
	}
}

/// The heading of the screen shown when the work is done and the flow has no finish page.
pub fn done(mode: RunMode, name: &str) -> String {
	match mode {
		RunMode::Install => format!("{name} is installed"),
		RunMode::Update => format!("{name} is up to date"),
		RunMode::Modify => format!("{name} has been changed"),
		RunMode::Repair => format!("{name} has been repaired"),
		RunMode::Uninstall => format!("{name} has been removed"),
	}
}

/// The body of the error screen: what was done about it, and why it stopped.
pub fn failed(message: &str) -> String {
	format!("Every change was undone. {message}")
}
