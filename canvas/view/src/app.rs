// A Lintel app around one page: the view, the focus and announcement on arrival, and the effects for the window to carry out.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use lintel_core::app::App;
use lintel_core::element::Element;
use lintel_core::task::{Command, Task};
use lintel_i18n::UiText;

use crate::page::{Effect, Msg, Page};
use crate::view::{self, Chrome, DEFAULT_REGION, FIRST_REGION};

/// The page on show as a Lintel app. Messages from the page's controls and keys update the
/// [`Page`]; what the window must do about them (answer the session, ask it what changed, confirm a
/// cancel, show the folder picker) waits in [`take_effects`](PageApp::take_effects). The runner
/// drains them after each message; the headless frames and the tests read them.
pub struct PageApp {
	page: Page,
	chrome: Chrome,
	effects: Vec<Effect>,
}

impl PageApp {
	/// The app showing `page` with `chrome` as its title bar.
	pub fn new(page: Page, chrome: Chrome) -> PageApp {
		PageApp {
			page,
			chrome,
			effects: Vec::new(),
		}
	}

	/// The page on show.
	pub fn page(&self) -> &Page {
		&self.page
	}

	/// The page on show, to apply the session's answers (`apply_update`, `apply_progress`).
	pub fn page_mut(&mut self) -> &mut Page {
		&mut self.page
	}

	/// What the window must do, oldest first, since the last call.
	pub fn take_effects(&mut self) -> Vec<Effect> {
		std::mem::take(&mut self.effects)
	}

	/// Shows the next page. The task puts the focus on its first input or choice, else on its
	/// default button, and announces it; return it from the app's update.
	pub fn show(&mut self, page: Page) -> Task<Msg> {
		self.page = page;
		self.arrival()
	}

	/// The focus and announcement a page gets when it arrives.
	pub fn arrival(&self) -> Task<Msg> {
		let region = if self.page.first_input().is_some() {
			Some(FIRST_REGION)
		} else if self.page.default_button().is_some() {
			Some(DEFAULT_REGION)
		} else {
			None
		};
		let said = self.page.arrival();
		Task::batch(
			region
				.map(|r| Task::command(Command::focus_region(r)))
				.into_iter()
				.chain(
					(!said.is_empty())
						.then(|| Task::command(Command::announce(UiText::data(said)))),
				),
		)
	}
}

impl App for PageApp {
	type Msg = Msg;

	fn update(&mut self, message: Msg) -> Task<Msg> {
		match self.page.update(message) {
			Effect::None => {}
			effect => self.effects.push(effect),
		}
		Task::none()
	}

	fn view(&self) -> Element<Msg> {
		view::build(&self.page, &self.chrome)
	}

	fn title(&self) -> UiText {
		UiText::data(self.page.title())
	}

	fn started(&mut self) -> Task<Msg> {
		self.arrival()
	}
}
