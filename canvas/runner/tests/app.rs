// The window's model over a live session with no window: Next, the confirmation, the folder chooser and closing.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Every test stops before the commit, so nothing is installed.

#![cfg(target_os = "linux")]

mod common;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use li_canvas_view::theme::Resolved;
use li_canvas_view::view::Chrome;
use li_canvas_view::{FrameText, Msg, Overrides};
use li_render_web::{RunMode, Session};
use liminal_canvas::app::{Desktop, Inbound, Looks, Post, RunnerApp, opening};
use lintel_core::event::{Event, Key, KeyEvent, Modifiers};
use lintel_core::geometry::Size;
use lintel_core::runtime::Runtime;

/// A desktop that records what it was asked and answers as told.
#[derive(Default)]
struct Fake {
	exit: Option<bool>,
	folder: Option<PathBuf>,
	missing: bool,
	asked: Vec<String>,
}

impl Desktop for Fake {
	fn confirm_exit(&mut self, _resolved: &Resolved, post: Post) {
		self.asked.push("exit".into());
		if let Some(exit) = self.exit {
			post.send(Inbound::Exit(exit));
		}
	}

	fn pick_folder(&mut self, key: String, start: Option<PathBuf>, post: Post) {
		self.asked.push(format!("folder {key} {start:?}"));
		post.send(Inbound::Folder {
			key,
			picked: self.folder.clone(),
			missing: self.missing,
		});
	}

	fn no_chooser(&mut self, _resolved: &Resolved) {
		self.asked.push("no chooser".into());
	}
}

struct Window {
	runtime: Runtime<RunnerApp<Fake>>,
	session: Arc<Session>,
	_work: tempfile::TempDir,
}

impl Window {
	fn open(desktop: Fake) -> Window {
		let tools = common::root_tools();
		let work = tempfile::tempdir().unwrap();
		let lip = common::lip(
			&tools,
			"neutral",
			"linux-x86_64:canvas",
			&work.path().join("build"),
		);
		let cli = liminal_canvas::cli::parse([
			"liminal-canvas".into(),
			"--install-dir".into(),
			work.path().join("app").into_os_string(),
			"install".into(),
			"--lip".into(),
			lip.into_os_string(),
		])
		.unwrap();
		let session = Arc::new(Session::spawn(cli.web.runner));
		let first = opening(&session, RunMode::Install);
		let looks = Looks {
			overrides: Overrides::default(),
			forced: None,
		};
		let resolved = looks.resolve(&first.info, None, None);
		let chrome = Chrome::win11(&resolved.theme);
		let size = Size::new(
			f64::from(first.info.window.width),
			f64::from(first.info.window.height) + chrome.bar_height,
		);
		let theme = resolved.theme.clone();
		let app = RunnerApp::new(session.clone(), first, looks, resolved, chrome, desktop);
		let mut runtime = Runtime::new(app, theme, FrameText::new());
		runtime.set_viewport(size, 1.0);
		runtime.pump();
		let mut window = Window {
			runtime,
			session,
			_work: work,
		};
		window.until("the first page", |w| w.step() == "welcome");
		window
	}

	fn step(&self) -> String {
		self.runtime.app().page().view().step.clone()
	}

	fn until(&mut self, what: &str, done: impl Fn(&Window) -> bool) {
		let began = Instant::now();
		loop {
			self.runtime.pump();
			if done(self) {
				return;
			}
			assert!(
				began.elapsed() < Duration::from_secs(20),
				"timed out waiting for {what}, at step {}",
				self.step()
			);
			std::thread::sleep(Duration::from_millis(5));
		}
	}

	fn press(&mut self, key: Key) {
		let down = KeyEvent::press(key).with(Modifiers::NONE);
		let up = KeyEvent {
			pressed: false,
			..down.clone()
		};
		self.runtime.handle_event(Event::Key(down));
		self.runtime.handle_event(Event::Key(up));
		self.runtime.pump();
	}

	/// Enter on each page up to the folder page, accepting the licence on the way.
	fn reach_folder(&mut self) {
		let began = Instant::now();
		while self.step() != "folder" {
			if self.step() == "licence" {
				self.runtime
					.dispatch(Msg::Set("licence.accepted".into(), "yes".into()));
			}
			let before = self.step();
			self.runtime.dispatch(Msg::Default);
			self.until("the next page", |w| w.step() != before);
			assert!(began.elapsed() < Duration::from_secs(30));
		}
	}

	fn code(&self) -> Option<u8> {
		self.runtime.app().outcome().code()
	}

	fn asked(&self) -> Vec<String> {
		self.runtime.app().desktop().asked.clone()
	}
}

#[test]
fn escape_asks_first_and_exit_is_3() {
	let mut window = Window::open(Fake {
		exit: Some(true),
		..Fake::default()
	});
	window.press(Key::Escape);
	window.until("the cancel", |w| w.code() == Some(3));
	assert_eq!(window.asked(), ["exit"]);
	assert!(window.session.finish().is_err());
}

#[test]
fn staying_keeps_the_page_and_asks_again_next_time() {
	let mut window = Window::open(Fake {
		exit: Some(false),
		..Fake::default()
	});
	window.press(Key::Escape);
	window.runtime.pump();
	assert_eq!((window.step().as_str(), window.code()), ("welcome", None));
	assert!(!window.runtime.close_allowed(), "closing asks too");
	window.runtime.pump();
	assert_eq!(window.asked(), ["exit", "exit"]);
	window.session.cancel();
}

#[test]
fn a_picked_folder_goes_into_the_path_field() {
	let picked = std::env::temp_dir().join("picked-by-the-test");
	let mut window = Window::open(Fake {
		folder: Some(picked.clone()),
		..Fake::default()
	});
	window.reach_folder();
	window.runtime.dispatch(Msg::Browse("install.path".into()));
	// The product's own folder goes under the one picked.
	let want = picked.join("app").to_string_lossy().into_owned();
	window.until("the folder", |w| {
		w.runtime.app().page().values().get("install.path")
			== Some(&serde_json::Value::String(want.clone()))
	});
	assert_eq!(window.runtime.app().page().vars()["install.path"], want);
	assert!(window.asked()[0].starts_with("folder install.path Some("));
	// The pages after it speak of the picked folder, which is where the install will go.
	window.runtime.dispatch(Msg::Default);
	window.until("the next page", |w| w.step() != "folder");
	let page = window.runtime.app().page();
	assert_eq!(page.vars()["install.path"], want);
	assert_eq!(
		page.values()["install_dir"],
		serde_json::Value::String(want)
	);
	window.session.cancel();
}

#[test]
fn a_missing_chooser_is_said_and_a_cancelled_one_is_not() {
	for (missing, asked) in [(true, 2), (false, 1)] {
		let mut window = Window::open(Fake {
			missing,
			..Fake::default()
		});
		window.reach_folder();
		let before = window
			.runtime
			.app()
			.page()
			.values()
			.get("install.path")
			.cloned();
		window.runtime.dispatch(Msg::Browse("install.path".into()));
		window.runtime.pump();
		assert_eq!(window.asked().len(), asked, "{:?}", window.asked());
		assert_eq!(
			window
				.runtime
				.app()
				.page()
				.values()
				.get("install.path")
				.cloned(),
			before
		);
		window.session.cancel();
	}
}

#[test]
fn the_product_folder_is_added_once() {
	use liminal_canvas::app::with_product_folder;
	let add = |picked: &str| with_product_folder(picked.into(), "/opt/fizz");
	assert_eq!(add("/srv/games"), PathBuf::from("/srv/games/fizz"));
	assert_eq!(add("/srv/games/fizz"), PathBuf::from("/srv/games/fizz"));
}
