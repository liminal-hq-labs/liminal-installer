// The speed budget: Lt. Fizz's welcome page laid out and drawn headless at scale 1 in under 50 ms in a release build.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

mod common;

use std::time::{Duration, Instant};

use li_canvas_view::{Headless, Scheme};

/// The budget, from the plan: one page, fonts warm, CPU backend, scale 1.
const BUDGET: Duration = Duration::from_millis(50);

#[test]
fn the_welcome_page_is_drawn_within_budget() {
	let (info, page, _) = common::page("lt-fizz", "welcome");
	// The first page pays for loading the fonts once, as the runner's first paint does; the budget
	// is for a page after that.
	let _ = Headless::new(common::shot(
		info.clone(),
		page.clone(),
		None,
		Scheme::Light,
	))
	.frame(1.0);
	let mut times: Vec<Duration> = (0..5)
		.map(|_| {
			let start = Instant::now();
			let mut ui = Headless::new(common::shot(
				info.clone(),
				page.clone(),
				None,
				Scheme::Light,
			));
			let _ = ui.frame(1.0);
			start.elapsed()
		})
		.collect();
	times.sort();
	let median = times[times.len() / 2];
	println!("welcome page, layout and CPU frame at 1x: median {median:?} of {times:?}");
	if cfg!(debug_assertions) {
		return;
	}
	assert!(
		median < BUDGET,
		"median {median:?} is over the {BUDGET:?} budget"
	);
}
