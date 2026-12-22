// The window's model: the session's events in, the person's answers out, and what the desktop is asked for.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! [`RunnerApp`] is `li-canvas-view`'s page as an app over a live [`Session`]. A thread reads the
//! session's events into an inbox and wakes the app, as the dialogs do with their answers, so
//! everything happens in `update`. What needs a desktop (a confirmation, a folder chooser) goes
//! through [`Desktop`], which the tests replace.

use std::collections::VecDeque;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use li_canvas_view::theme::{self, Look, Resolved};
use li_canvas_view::view::Chrome;
use li_canvas_view::{Effect, Msg, Overrides, Page, PageApp, Scheme};
use li_render_web::{PageAnswer, PageKind, PageView, RunEvent, RunInfo, Session};
use lintel_core::app::App;
use lintel_core::appearance::Appearance;
use lintel_core::element::Element;
use lintel_core::proxy::Proxy;
use lintel_core::task::{Command, Task, ThemeRequest};
use lintel_i18n::UiText;
use lintel_tokens::Rgba;
use serde_json::Value;

use crate::screens::{self, Screen};
use crate::sidecar::Sidecars;

/// The exit codes of a run that ended.
const DONE: u8 = 0;
const FAILED: u8 = 1;
const CANCELLED: u8 = 3;
/// No outcome yet.
const RUNNING: u8 = u8::MAX;

/// Something for the app from another thread.
#[derive(Debug)]
pub enum Inbound {
	/// An event of the run.
	Run(Box<RunEvent>),
	/// The folder chooser closed. `None` is a cancel, or no chooser at all when `missing`.
	Folder {
		key: String,
		picked: Option<PathBuf>,
		missing: bool,
	},
	/// The answer to "Exit setup?".
	Exit(bool),
	/// The person asked to close the window.
	Close,
}

#[derive(Default)]
struct Queue {
	items: Mutex<VecDeque<Inbound>>,
	proxy: OnceLock<Proxy<Msg>>,
}

/// Hands the app an [`Inbound`] from any thread.
#[derive(Clone, Default)]
pub struct Post(Arc<Queue>);

impl Post {
	pub fn send(&self, inbound: Inbound) {
		self.0
			.items
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
			.push_back(inbound);
		if let Some(proxy) = self.0.proxy.get() {
			proxy.send(Msg::Wake);
		}
	}

	fn take(&self) -> Option<Inbound> {
		self.0
			.items
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
			.pop_front()
	}
}

/// What the app asks of the desktop. Each answer comes back through `post`.
pub trait Desktop: 'static {
	/// Asks "Exit setup?" in a window of its own.
	fn confirm_exit(&mut self, resolved: &Resolved, post: Post);
	/// Opens the system's folder chooser, starting at `start`.
	fn pick_folder(&mut self, key: String, start: Option<PathBuf>, post: Post);
	/// Says there is no folder chooser to open.
	fn no_chooser(&mut self, resolved: &Resolved);
}

/// What the theme is drawn from.
#[derive(Clone, Debug)]
pub struct Looks {
	pub overrides: Overrides,
	/// `--theme`, or `None` to follow the system.
	pub forced: Option<Scheme>,
}

impl Looks {
	/// The theme for a run on a system with this appearance.
	pub fn resolve(
		&self,
		info: &RunInfo,
		scheme: Option<Scheme>,
		accent: Option<Rgba>,
	) -> Resolved {
		theme::resolve(
			Look::from_run(&info.look),
			self.forced.or(scheme).unwrap_or(Scheme::Light),
			&self.overrides,
			info.window.accent,
			accent,
		)
	}
}

/// How the run ended, readable after the window has gone.
#[derive(Clone)]
pub struct Outcome(Arc<AtomicU8>);

impl Default for Outcome {
	fn default() -> Self {
		Outcome(Arc::new(AtomicU8::new(RUNNING)))
	}
}

impl Outcome {
	/// The exit code, if the run or the person has settled it.
	pub fn code(&self) -> Option<u8> {
		Some(self.0.load(Ordering::SeqCst)).filter(|code| *code != RUNNING)
	}

	fn set(&self, code: u8) {
		self.0.store(code, Ordering::SeqCst);
	}
}

/// What the window holds before its first page: what the session said, in order, up to the
/// first thing there is to show.
pub struct Opening {
	pub info: RunInfo,
	pub page: PageView,
	/// Events read that the app has still to handle.
	pub rest: Vec<RunEvent>,
	/// The exit code of a command that ran to its end without ever describing a run (`launch`): no
	/// window is wanted.
	pub silent: Option<u8>,
}

/// Reads the session up to the first screen. A run that fails before it says anything about itself
/// opens on the error screen.
pub fn opening(session: &Session, mode: li_render_web::RunMode) -> Opening {
	let mut info = None;
	let mut rest = Vec::new();
	while let Some(event) = session.recv() {
		match event {
			RunEvent::Info { info: run } => {
				rest.push(RunEvent::Info { info: run.clone() });
				info = Some(run);
			}
			RunEvent::Page { page } if info.is_some() => {
				let info = info.expect("just checked");
				rest.push(RunEvent::Page { page: page.clone() });
				return Opening {
					info,
					page,
					rest,
					silent: None,
				};
			}
			other => {
				let silent = match (&info, &other) {
					(None, RunEvent::Done) => Some(DONE),
					(None, RunEvent::Cancelled) => Some(CANCELLED),
					_ => None,
				};
				let info = info.unwrap_or_else(|| screens::unknown_run(mode));
				let screen = match &other {
					RunEvent::Failed { message } => Screen::Failed(message.clone()),
					_ => Screen::Working,
				};
				let page = screens::page(&screen, &info);
				rest.push(other);
				return Opening {
					info,
					page,
					rest,
					silent,
				};
			}
		}
	}
	let info = info.unwrap_or_else(|| screens::unknown_run(mode));
	let screen = Screen::Failed("the run stopped unexpectedly".into());
	let page = screens::page(&screen, &info);
	rest.push(RunEvent::Failed {
		message: "the run stopped unexpectedly".into(),
	});
	Opening {
		info,
		page,
		rest,
		silent: None,
	}
}

/// The install folder a chooser's answer stands for: the folder picked plus the product's own folder
/// name (the last part of the default install folder), so a pick of `Apps` does not spill the
/// product's files into it. A pick that already ends with that name is kept. The classic Win32
/// setup's Browse does the same.
pub fn with_product_folder(picked: PathBuf, default_dir: &str) -> PathBuf {
	let Some(name) = Path::new(default_dir).file_name() else {
		return picked;
	};
	let same = picked.file_name().is_some_and(|last| {
		if cfg!(windows) {
			last.eq_ignore_ascii_case(name)
		} else {
			last == name
		}
	});
	if same { picked } else { picked.join(name) }
}

/// The setup window as a Lintel app.
pub struct RunnerApp<D: Desktop> {
	pages: PageApp,
	info: RunInfo,
	session: Arc<Session>,
	post: Post,
	desktop: D,
	looks: Looks,
	resolved: Resolved,
	outcome: Outcome,
	events: Option<std::fs::File>,
	backlog: Vec<RunEvent>,
	/// The end screen on show, when the run is over.
	ended: Option<u8>,
	/// An answer is on its way: a second press must not answer the next page too.
	answered: bool,
	asking: bool,
	picking: bool,
	saw_finish: bool,
	install_dir: String,
	sidecars: Sidecars,
}

impl<D: Desktop> RunnerApp<D> {
	/// The app on the first screen of `opening`, drawn with `resolved` and `chrome`.
	pub fn new(
		session: Arc<Session>,
		opening: Opening,
		looks: Looks,
		resolved: Resolved,
		chrome: Chrome,
		desktop: D,
	) -> RunnerApp<D> {
		let Opening {
			info, page, rest, ..
		} = opening;
		RunnerApp {
			pages: PageApp::new(Page::new(page, info.clone()), chrome),
			install_dir: info.install_dir.clone(),
			info,
			session,
			post: Post::default(),
			desktop,
			looks,
			resolved,
			outcome: Outcome::default(),
			events: None,
			backlog: rest,
			ended: None,
			answered: false,
			asking: false,
			picking: false,
			saw_finish: false,
			sidecars: Sidecars::default(),
		}
	}

	/// Writes every event of the run to `file`, one JSON object per line.
	pub fn record_events(&mut self, file: std::fs::File) {
		self.events = Some(file);
	}

	/// What to keep with the installed copy of the program.
	pub fn carry(&mut self, sidecars: Sidecars) {
		self.sidecars = sidecars;
	}

	/// Where the run's exit code appears.
	pub fn outcome(&self) -> Outcome {
		self.outcome.clone()
	}

	/// The page on show.
	pub fn page(&self) -> &Page {
		self.pages.page()
	}

	/// The desktop, for the tests to read what it was asked.
	pub fn desktop(&self) -> &D {
		&self.desktop
	}

	/// The app's inbox, for the desktop's answers.
	pub fn post(&self) -> Post {
		self.post.clone()
	}

	fn show(&mut self, view: PageView) -> Task<Msg> {
		let page = Page::new(view, self.info.clone());
		let billboard = page.billboard_interval();
		let arrival = self.pages.show(page);
		arrival.and(match billboard {
			Some(every) => Task::every(every, || Msg::NextCaption).keyed("billboard"),
			None => Task::cancel("billboard"),
		})
	}

	fn record(&mut self, event: &RunEvent) {
		if let Some(file) = &mut self.events
			&& let Ok(line) = serde_json::to_string(event)
		{
			let _ = writeln!(file, "{line}");
		}
	}

	fn quit(&mut self, code: u8) -> Task<Msg> {
		self.outcome.set(code);
		if code == DONE {
			self.sidecars.keep(Path::new(&self.install_dir));
		}
		Task::command(Command::Quit)
	}

	fn end(&mut self, code: u8, screen: Screen) -> Task<Msg> {
		self.ended = Some(code);
		if code == DONE {
			self.sidecars.keep(Path::new(&self.install_dir));
		}
		self.outcome.set(code);
		let page = screens::page(&screen, &self.info);
		self.show(page)
	}

	fn run_event(&mut self, event: RunEvent) -> Task<Msg> {
		self.record(&event);
		match event {
			RunEvent::Info { info } => {
				self.info = info;
				Task::none()
			}
			RunEvent::Page { page } => {
				self.answered = false;
				self.saw_finish |= page.kind == PageKind::Finish;
				self.show(page)
			}
			RunEvent::Progress { progress } => {
				match self.pages.page_mut().apply_progress(progress) {
					Some(said) => Task::command(Command::announce(UiText::data(said))),
					None => Task::none(),
				}
			}
			// The flow's own finish page was the goodbye.
			RunEvent::Done if self.saw_finish => self.quit(DONE),
			RunEvent::Done => self.end(DONE, Screen::Done),
			RunEvent::Cancelled => self.quit(CANCELLED),
			RunEvent::Failed { message } => {
				eprintln!("liminal-canvas: {message}");
				self.end(FAILED, Screen::Failed(message))
			}
		}
	}

	fn on_finish_page(&self) -> bool {
		self.pages.page().view().kind == PageKind::Finish
	}

	fn ask_to_exit(&mut self) {
		if !self.asking {
			self.asking = true;
			self.desktop.confirm_exit(&self.resolved, self.post.clone());
		}
	}

	fn close(&mut self) -> Task<Msg> {
		if let Some(code) = self.ended {
			return self.quit(code);
		}
		if self.on_finish_page() {
			// The work is done: closing is Finish.
			self.answer(PageAnswer {
				action: "next".into(),
				state: self.pages.page().values().clone(),
			});
		} else {
			self.ask_to_exit();
		}
		Task::none()
	}

	fn answer(&mut self, mut answer: PageAnswer) {
		if self.answered || self.pages.page().view().kind == PageKind::Commit {
			return;
		}
		self.answered = true;
		// The session takes the folder from `install.path`, but a page's state also carries the
		// flow's `install_dir`, which it reads after and would put the old folder back.
		if let Some(path) = answer.state.get("install.path").cloned() {
			answer.state.insert("install_dir".into(), path);
		}
		if let Some(dir) = answer.state.get("install_dir").and_then(Value::as_str) {
			self.install_dir = dir.to_owned();
		}
		self.session.answer(answer);
	}

	fn browse(&mut self, key: String) {
		if self.picking {
			return;
		}
		self.picking = true;
		let page = self.pages.page();
		let current = page
			.values()
			.get(&key)
			.and_then(Value::as_str)
			.map(str::to_owned)
			.unwrap_or_else(|| self.info.install_dir.clone());
		// The chooser opens in the nearest folder that exists: the install folder usually does not.
		let start = Path::new(&current)
			.ancestors()
			.find(|a| a.is_dir())
			.map(Path::to_path_buf);
		self.desktop.pick_folder(key, start, self.post.clone());
	}

	fn effect(&mut self, effect: Effect) -> Task<Msg> {
		match effect {
			Effect::None => {}
			Effect::Changed => {
				let update = self.session.update(self.pages.page().values());
				self.pages.page_mut().apply_update(update);
			}
			Effect::Answer(_) if self.picking => {}
			Effect::Answer(answer) if answer.action == "close" => return self.close(),
			Effect::Answer(answer) => self.answer(answer),
			Effect::Cancel => {
				if let Some(code) = self.ended {
					return self.quit(code);
				}
				// Escape on the finish page has nothing left to cancel.
				if !self.on_finish_page() {
					self.ask_to_exit();
				}
			}
			Effect::Browse(key) => self.browse(key),
		}
		Task::none()
	}

	fn page_message(&mut self, message: Msg) -> Task<Msg> {
		let mut task = self.pages.update(message);
		for effect in self.pages.take_effects() {
			task = task.and(self.effect(effect));
		}
		task
	}

	fn inbound(&mut self, inbound: Inbound) -> Task<Msg> {
		match inbound {
			Inbound::Run(event) => self.run_event(*event),
			Inbound::Folder {
				key,
				picked,
				missing,
			} => {
				self.picking = false;
				match picked {
					Some(path) => {
						let path = with_product_folder(path, &self.info.install_dir);
						self.page_message(Msg::Set(
							key,
							Value::String(path.to_string_lossy().into_owned()),
						))
					}
					None => {
						if missing {
							self.desktop.no_chooser(&self.resolved);
						}
						Task::none()
					}
				}
			}
			Inbound::Exit(exit) => {
				self.asking = false;
				if exit && self.ended.is_none() {
					self.session.cancel();
				}
				Task::none()
			}
			Inbound::Close => self.close(),
		}
	}
}

impl<D: Desktop> App for RunnerApp<D> {
	type Msg = Msg;

	fn update(&mut self, message: Msg) -> Task<Msg> {
		if message != Msg::Wake {
			return self.page_message(message);
		}
		let mut task = Task::none();
		while let Some(inbound) = self.post.take() {
			task = task.and(self.inbound(inbound));
		}
		task
	}

	fn view(&self) -> Element<Msg> {
		self.pages.view()
	}

	fn title(&self) -> UiText {
		self.pages.title()
	}

	fn started(&mut self) -> Task<Msg> {
		let session = self.session.clone();
		let post = self.post.clone();
		// What was read while opening comes first.
		for event in std::mem::take(&mut self.backlog) {
			self.post.send(Inbound::Run(Box::new(event)));
		}
		Task::spawn(move |proxy| {
			let _ = post.0.proxy.set(proxy);
			// Wake once for what is already waiting.
			if let Some(proxy) = post.0.proxy.get() {
				proxy.send(Msg::Wake);
			}
			while let Some(event) = session.recv() {
				post.send(Inbound::Run(Box::new(event)));
			}
		})
	}

	fn appearance_changed(&mut self, appearance: &Appearance) -> Task<Msg> {
		let accent = appearance.accent.map(|[r, g, b]| Rgba::rgb(r, g, b));
		let next = self.looks.resolve(&self.info, appearance.scheme, accent);
		if next.base == self.resolved.base && next.over == self.resolved.over {
			return Task::none();
		}
		self.resolved = next;
		Task::batch([
			Task::command(Command::clear_theme_override()),
			Task::command(Command::set_theme(ThemeRequest::Fixed(self.resolved.base))),
			Task::command(Command::set_theme_override(self.resolved.over.clone())),
		])
	}

	fn close_requested(&mut self) -> Option<Msg> {
		if let Some(code) = self.ended {
			self.outcome.set(code);
			return None;
		}
		self.post.send(Inbound::Close);
		Some(Msg::Wake)
	}
}
