// The dry run that follows edits: the chosen preview target, rerun after each change and coalesced.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The Studio keeps the target of the last dry run it was asked for. After every change to the
//! project it reruns that preview on a worker, once for a burst of changes (D166):
//!
//! - **Coalescing.** Each change starts a wait of [`DEFAULT_WAIT`]; a newer change makes the older
//!   wait give up, so the preview runs once, after the burst has gone quiet.
//! - **Cancelling.** A run that finishes after a newer change, or after the person asked for a
//!   preview themselves, is thrown away: only the newest generation reports.
//! - **Saying so.** The change event names the target it will rerun (`preview_rerun`), and the
//!   result goes out as a [`PreviewEvent`] (`studio://preview`): `done` with the preview, or `failed`
//!   with the error, so a screen keeps its last good preview and shows why this one failed.
//!
//! The wait and the way it waits are injectable ([`Studio::set_live_preview_wait`]), so a test never
//! depends on the wall clock.

use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use serde::Serialize;

use crate::backend::Preview;
use crate::error::{ErrorPayload, StudioError};
use crate::studio::Studio;

/// How long a burst of changes must stay quiet before the preview reruns. A rerun of Lt. Fizz's
/// install flow takes 2 to 13 ms (release and debug builds), so the wait is the whole lag a person feels: long enough to
/// take a typed title as one change, short enough to read as live.
pub const DEFAULT_WAIT: Duration = Duration::from_millis(300);

/// How a rerun ended.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PreviewOutcome {
	Done,
	Failed,
}

/// What a rerun of the dry run came to; sent as `studio://preview`.
#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PreviewEvent {
	pub target: String,
	pub outcome: PreviewOutcome,
	/// The new preview when `outcome` is `done`.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub preview: Option<Preview>,
	/// Why it failed when `outcome` is `failed`; the screen keeps the last good preview.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[ts(optional)]
	pub error: Option<ErrorPayload>,
}

type PreviewListener = Arc<dyn Fn(&PreviewEvent) + Send + Sync>;
type Waiter = Arc<dyn Fn(Duration) + Send + Sync>;

pub(crate) struct LivePreview {
	state: Mutex<State>,
	listeners: Mutex<Vec<PreviewListener>>,
	me: Mutex<Weak<Studio>>,
}

struct State {
	/// The target to rerun, or `None` when no dry run was asked for since the project opened.
	target: Option<String>,
	/// Counts the changes and requests; only the newest one's run reports.
	generation: u64,
	follow: bool,
	wait: Duration,
	waiter: Waiter,
}

impl Default for LivePreview {
	fn default() -> Self {
		LivePreview {
			state: Mutex::new(State {
				target: None,
				generation: 0,
				follow: true,
				wait: DEFAULT_WAIT,
				waiter: Arc::new(std::thread::sleep),
			}),
			listeners: Mutex::new(Vec::new()),
			me: Mutex::new(Weak::new()),
		}
	}
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
	m.lock().unwrap_or_else(|e| e.into_inner())
}

impl LivePreview {
	/// A run was asked for by name: that target is the one to follow, and any wait or run
	/// still on its way is superseded.
	pub(crate) fn choose(&self, target: &str) {
		let mut s = lock(&self.state);
		s.target = Some(target.to_owned());
		s.generation += 1;
	}

	/// The project was replaced: nothing is followed until a preview is asked for.
	pub(crate) fn reset(&self) {
		let mut s = lock(&self.state);
		s.target = None;
		s.generation += 1;
	}

	/// A change was made. Returns the target that will be rerun, or `None` when nothing follows.
	pub(crate) fn changed(&self) -> Option<String> {
		let (target, generation, wait, waiter) = {
			let mut s = lock(&self.state);
			s.generation += 1;
			let target = s.target.clone().filter(|_| s.follow)?;
			(target, s.generation, s.wait, s.waiter.clone())
		};
		let studio = lock(&self.me).upgrade()?;
		let name = target.clone();
		std::thread::spawn(move || {
			waiter(wait);
			studio.rerun_preview(&name, generation);
		});
		Some(target)
	}

	fn is_current(&self, generation: u64) -> bool {
		lock(&self.state).generation == generation
	}

	fn send(&self, event: &PreviewEvent) {
		let listeners: Vec<PreviewListener> = lock(&self.listeners).clone();
		for l in listeners {
			l(event);
		}
	}
}

impl Studio {
	/// Lets the Studio rerun the preview in the background; call it once on the shared handle.
	/// Without it a change reports no rerun.
	pub fn attach_live_preview(self: &Arc<Self>) {
		*lock(&self.live.me) = Arc::downgrade(self);
	}

	/// Calls `f` when a rerun ends (the shell forwards it as `studio://preview`).
	pub fn on_preview(&self, f: impl Fn(&PreviewEvent) + Send + Sync + 'static) {
		lock(&self.live.listeners).push(Arc::new(f));
	}

	/// Turns the rerun after each change on or off; on by default. Off, a change only drops the held preview.
	pub fn set_follow_edits(&self, on: bool) {
		lock(&self.live.state).follow = on;
	}

	/// The target the Studio reruns after a change, if a dry run has been asked for.
	pub fn live_preview_target(&self) -> Option<String> {
		lock(&self.live.state).target.clone()
	}

	/// Replaces how long a burst must stay quiet and how the wait is made, so a test can hold
	/// the wait open and release it by hand.
	pub fn set_live_preview_wait(
		&self,
		wait: Duration,
		waiter: impl Fn(Duration) + Send + Sync + 'static,
	) {
		let mut s = lock(&self.live.state);
		s.wait = wait;
		s.waiter = Arc::new(waiter);
	}

	/// Runs the preview for `target` if no change or request has come since `generation`.
	pub(crate) fn rerun_preview(&self, target: &str, generation: u64) {
		if !self.live.is_current(generation) {
			return;
		}
		let project = match self.project_copy() {
			Ok(p) => p,
			Err(_) => return,
		};
		let result = self.backend.run_preview(&project, target);
		// A change that came while it ran makes this result stale; the newer change reports.
		if !self.live.is_current(generation) {
			return;
		}
		let event = match result {
			Ok(preview) => {
				self.keep_preview(preview.clone());
				PreviewEvent {
					target: target.to_owned(),
					outcome: PreviewOutcome::Done,
					preview: Some(preview),
					error: None,
				}
			}
			Err(e) => PreviewEvent {
				target: target.to_owned(),
				outcome: PreviewOutcome::Failed,
				preview: None,
				error: Some(StudioError::from(e).payload()),
			},
		};
		self.live.send(&event);
	}
}

#[cfg(test)]
mod tests {
	use std::path::Path;
	use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
	use std::sync::mpsc;
	use std::sync::{Condvar, Mutex};

	use super::*;
	use crate::backend::{BackendError, ScriptReport, StudioBackend};
	use crate::history::Source;
	use crate::mock::MockBackend;
	use crate::project::Project;
	use crate::studio::testutil::copy_dir;

	const TARGET: &str = "dos-x86:tui-retro";
	/// The longest a test waits for something it expects; a pass never waits this long.
	const BOUND: Duration = Duration::from_secs(20);

	/// The mock engine, counting its runs and failing when told to.
	struct Counting {
		runs: Arc<AtomicUsize>,
		fail: Arc<AtomicBool>,
	}

	impl StudioBackend for Counting {
		fn check(&self, p: &Project) -> Result<Vec<crate::Problem>, BackendError> {
			MockBackend.check(p)
		}
		fn run_preview(&self, p: &Project, target: &str) -> Result<Preview, BackendError> {
			self.runs.fetch_add(1, Ordering::SeqCst);
			if self.fail.load(Ordering::SeqCst) {
				return Err(BackendError("the engine stopped".into()));
			}
			MockBackend.run_preview(p, target)
		}
		fn test_script(
			&self,
			p: &Project,
			path: &str,
			text: &str,
			target: Option<&str>,
		) -> Result<ScriptReport, BackendError> {
			MockBackend.test_script(p, path, text, target)
		}
	}

	/// A wait that holds until the test opens the gate, and counts the waits that ended.
	#[derive(Default)]
	struct Gate {
		open: Mutex<bool>,
		changed: Condvar,
		ended: AtomicUsize,
	}

	impl Gate {
		fn set(&self, open: bool) {
			*self.open.lock().unwrap() = open;
			self.changed.notify_all();
		}
		fn wait(&self) {
			let mut open = self.open.lock().unwrap();
			while !*open {
				open = self.changed.wait(open).unwrap();
			}
			drop(open);
			self.ended.fetch_add(1, Ordering::SeqCst);
		}
	}

	struct Rig {
		_dir: tempfile::TempDir,
		studio: Arc<Studio>,
		runs: Arc<AtomicUsize>,
		fail: Arc<AtomicBool>,
		gate: Arc<Gate>,
		events: mpsc::Receiver<PreviewEvent>,
	}

	fn rig() -> Rig {
		let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/lt-fizz");
		let dir = tempfile::tempdir().unwrap();
		copy_dir(&src, dir.path());
		let runs = Arc::new(AtomicUsize::new(0));
		let fail = Arc::new(AtomicBool::new(false));
		let studio = Arc::new(Studio::new(Box::new(Counting {
			runs: runs.clone(),
			fail: fail.clone(),
		})));
		studio.attach_live_preview();
		let gate = Arc::new(Gate::default());
		let held = gate.clone();
		studio.set_live_preview_wait(DEFAULT_WAIT, move |_| held.wait());
		let (tx, events) = mpsc::channel();
		let tx = Mutex::new(tx);
		studio.on_preview(move |e| {
			let _ = tx.lock().unwrap().send(e.clone());
		});
		studio.open(dir.path()).unwrap();
		Rig {
			_dir: dir,
			studio,
			runs,
			fail,
			gate,
			events,
		}
	}

	fn edit(r: &Rig, text: &str) {
		r.studio
			.write_script("scripts/follow.lua", text, "Edit", Source::Ui)
			.unwrap();
	}

	#[test]
	fn the_default_wait_is_three_hundred_milliseconds() {
		assert_eq!(DEFAULT_WAIT, Duration::from_millis(300));
	}

	#[test]
	fn a_burst_of_five_edits_reruns_once() {
		let r = rig();
		r.studio.run_preview(TARGET).unwrap();
		assert_eq!(r.runs.load(Ordering::SeqCst), 1);
		for i in 0..5 {
			edit(&r, &format!("-- {i}\n"));
		}
		r.gate.set(true);
		let done = r.events.recv_timeout(BOUND).unwrap();
		assert_eq!(done.outcome, PreviewOutcome::Done);
		assert_eq!(done.target, TARGET);
		// A sixth change, after the burst, is a second run: so the five before it made exactly one.
		edit(&r, "-- sixth\n");
		r.events.recv_timeout(BOUND).unwrap();
		while r.gate.ended.load(Ordering::SeqCst) < 6 {
			std::thread::yield_now();
		}
		assert_eq!(r.runs.load(Ordering::SeqCst), 3);
		assert!(r.events.try_recv().is_err());
	}

	#[test]
	fn the_change_event_says_which_target_will_rerun() {
		let r = rig();
		let seen = Arc::new(Mutex::new(Vec::new()));
		let sink = seen.clone();
		r.studio
			.on_change(move |e| sink.lock().unwrap().push(e.preview_rerun.clone()));
		edit(&r, "-- before any preview\n");
		r.studio.run_preview(TARGET).unwrap();
		edit(&r, "-- after\n");
		assert_eq!(*seen.lock().unwrap(), vec![None, Some(TARGET.to_owned())]);
		r.gate.set(true);
		r.events.recv_timeout(BOUND).unwrap();
	}

	#[test]
	fn a_failing_rerun_says_why_and_keeps_the_last_good_preview() {
		let r = rig();
		let good = r.studio.run_preview(TARGET).unwrap();
		r.fail.store(true, Ordering::SeqCst);
		r.gate.set(true);
		edit(&r, "-- break\n");
		let event = r.events.recv_timeout(BOUND).unwrap();
		assert_eq!(event.outcome, PreviewOutcome::Failed);
		assert!(event.preview.is_none());
		assert_eq!(event.error.unwrap().message, "the engine stopped");
		// What the screen holds is the last good preview; the failure replaced nothing.
		assert_eq!(good.target, TARGET);
		assert_eq!(r.studio.live_preview_target().as_deref(), Some(TARGET));
	}

	#[test]
	fn asking_for_a_preview_by_hand_supersedes_a_waiting_rerun() {
		let r = rig();
		r.studio.run_preview(TARGET).unwrap();
		edit(&r, "-- waiting\n");
		r.studio.run_preview(TARGET).unwrap();
		r.gate.set(true);
		while r.gate.ended.load(Ordering::SeqCst) < 1 {
			std::thread::yield_now();
		}
		assert_eq!(r.runs.load(Ordering::SeqCst), 2);
		assert!(r.events.try_recv().is_err());
	}

	#[test]
	fn nothing_reruns_before_a_preview_is_asked_for_or_when_following_is_off() {
		let r = rig();
		r.gate.set(true);
		edit(&r, "-- none yet\n");
		assert_eq!(r.runs.load(Ordering::SeqCst), 0);
		r.studio.run_preview(TARGET).unwrap();
		r.studio.set_follow_edits(false);
		edit(&r, "-- off\n");
		assert_eq!(r.runs.load(Ordering::SeqCst), 1);
		assert_eq!(r.gate.ended.load(Ordering::SeqCst), 0);
	}

	#[test]
	fn opening_a_project_forgets_the_target() {
		let r = rig();
		r.studio.run_preview(TARGET).unwrap();
		r.studio.open(&r._dir.path().join("installer")).ok();
		assert_eq!(r.studio.live_preview_target(), None);
	}
}
