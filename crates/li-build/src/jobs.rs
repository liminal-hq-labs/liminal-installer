// A table of long jobs: one worker thread each, with progress, cancel and a log tail.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The Studio starts a build (or a staging copy) as a job, answers `build_status` by polling
//! [`JobTable::status`], and cancels with [`JobTable::cancel`]. A finished job keeps its result
//! until it has been read twice, or until [`JobTable::clear`] (the project closed), so a caller
//! that missed the first answer can ask again and a table does not grow without end.

use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, MutexGuard};

use serde::Serialize;

use crate::build::BuildError;
use crate::progress::{Cancel, Phase, Progress};

/// How many log lines a job keeps.
pub const LOG_LINES: usize = 200;

/// A job's id, such as `job-3`.
pub type JobId = String;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum JobState {
	Running,
	Done,
	Failed,
	Cancelled,
}

/// A job as a caller sees it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct JobProgress {
	pub id: JobId,
	/// What the job is: `build`, `stage`.
	pub kind: String,
	pub state: JobState,
	/// The stage it is in, once it has reported one.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[cfg_attr(feature = "ts", ts(optional))]
	pub phase: Option<Phase>,
	/// What it is working on (an output, a file).
	pub item: String,
	/// Bytes done for the current item.
	#[cfg_attr(feature = "ts", ts(type = "number"))]
	pub done: u64,
	/// Bytes in the current item, where known.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[cfg_attr(feature = "ts", ts(optional, type = "number"))]
	pub total: Option<u64>,
	/// The last [`LOG_LINES`] lines.
	pub log: Vec<String>,
	/// What the job returned, once it is `done`.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[cfg_attr(feature = "ts", ts(optional, type = "unknown"))]
	pub result: Option<serde_json::Value>,
	/// Why it failed, once it is `failed`.
	#[serde(skip_serializing_if = "Option::is_none")]
	#[cfg_attr(feature = "ts", ts(optional))]
	pub error: Option<String>,
}

struct Job {
	progress: JobProgress,
	log: VecDeque<String>,
	cancel: Cancel,
	/// How many times a finished job has been read.
	reads: u32,
}

#[derive(Default)]
struct Inner {
	next: u64,
	jobs: Vec<Job>,
}

/// What a running job gets: where to report and the token to watch.
pub struct JobContext {
	id: JobId,
	table: JobTable,
	cancel: Cancel,
}

impl JobContext {
	pub fn id(&self) -> &str {
		&self.id
	}

	/// The token the job's work checks.
	pub fn cancel(&self) -> &Cancel {
		&self.cancel
	}
}

impl Progress for JobContext {
	fn phase(&self, phase: Phase, item: &str) {
		self.table.update(&self.id, |j| {
			j.progress.phase = Some(phase);
			j.progress.item = item.to_owned();
			j.progress.done = 0;
			j.progress.total = None;
		});
	}

	fn bytes(&self, done: u64, total: Option<u64>) {
		self.table.update(&self.id, |j| {
			j.progress.done = done;
			j.progress.total = total;
		});
	}

	fn log(&self, line: &str) {
		self.table.update(&self.id, |j| {
			if j.log.len() == LOG_LINES {
				j.log.pop_front();
			}
			j.log.push_back(line.to_owned());
		});
	}
}

/// The jobs of one project. Clones share the table.
#[derive(Clone, Default)]
pub struct JobTable {
	inner: Arc<Mutex<Inner>>,
}

impl JobTable {
	pub fn new() -> JobTable {
		JobTable::default()
	}

	fn lock(&self) -> MutexGuard<'_, Inner> {
		self.inner.lock().unwrap_or_else(|p| p.into_inner())
	}

	fn update(&self, id: &str, f: impl FnOnce(&mut Job)) {
		if let Some(j) = self.lock().jobs.iter_mut().find(|j| j.progress.id == id) {
			f(j);
		}
	}

	/// Runs `work` on a worker thread of its own and returns its id at once. `work` returns the
	/// result as JSON; [`BuildError::Cancelled`] ends the job as `cancelled`, any other error as
	/// `failed`, and a panic as `failed` too.
	pub fn start<F>(&self, kind: &str, work: F) -> JobId
	where
		F: FnOnce(&JobContext) -> Result<serde_json::Value, BuildError> + Send + 'static,
	{
		let cancel = Cancel::new();
		let id = {
			let mut inner = self.lock();
			inner.next += 1;
			let id = format!("job-{}", inner.next);
			inner.jobs.push(Job {
				progress: JobProgress {
					id: id.clone(),
					kind: kind.to_owned(),
					state: JobState::Running,
					phase: None,
					item: String::new(),
					done: 0,
					total: None,
					log: Vec::new(),
					result: None,
					error: None,
				},
				log: VecDeque::new(),
				cancel: cancel.clone(),
				reads: 0,
			});
			id
		};
		let ctx = JobContext {
			id: id.clone(),
			table: self.clone(),
			cancel,
		};
		let table = self.clone();
		std::thread::spawn(move || {
			let outcome = catch_unwind(AssertUnwindSafe(|| work(&ctx)));
			table.update(&ctx.id, |j| match outcome {
				Ok(Ok(result)) => {
					j.progress.state = JobState::Done;
					j.progress.result = Some(result);
				}
				Ok(Err(BuildError::Cancelled)) => j.progress.state = JobState::Cancelled,
				Ok(Err(e)) => {
					j.progress.state = JobState::Failed;
					j.progress.error = Some(e.to_string());
				}
				Err(_) => {
					j.progress.state = JobState::Failed;
					j.progress.error = Some("the job stopped unexpectedly".to_owned());
				}
			});
		});
		id
	}

	/// A job's state. A finished job is dropped from the table by its second read; a running one
	/// is not counted.
	pub fn status(&self, id: &str) -> Option<JobProgress> {
		let mut inner = self.lock();
		let at = inner.jobs.iter().position(|j| j.progress.id == id)?;
		let job = &mut inner.jobs[at];
		let mut out = job.progress.clone();
		out.log = job.log.iter().cloned().collect();
		if job.progress.state != JobState::Running {
			job.reads += 1;
			if job.reads >= 2 {
				inner.jobs.remove(at);
			}
		}
		Some(out)
	}

	/// Asks a running job to stop. `false` when there is no such running job.
	pub fn cancel(&self, id: &str) -> bool {
		let inner = self.lock();
		match inner
			.jobs
			.iter()
			.find(|j| j.progress.id == id && j.progress.state == JobState::Running)
		{
			Some(j) => {
				j.cancel.cancel();
				true
			}
			None => false,
		}
	}

	/// Every job in the table, oldest first, without counting as a read.
	pub fn list(&self) -> Vec<JobProgress> {
		self.lock()
			.jobs
			.iter()
			.map(|j| {
				let mut p = j.progress.clone();
				p.log = j.log.iter().cloned().collect();
				p
			})
			.collect()
	}

	/// Drops every job, ending the running ones' tokens (the project closed).
	pub fn clear(&self) {
		let mut inner = self.lock();
		for j in &inner.jobs {
			j.cancel.cancel();
		}
		inner.jobs.clear();
	}
}

#[cfg(test)]
mod tests {
	use std::time::{Duration, Instant};

	use super::*;

	fn wait(table: &JobTable, id: &str) {
		let until = Instant::now() + Duration::from_secs(10);
		while table
			.list()
			.iter()
			.any(|j| j.id == id && j.state == JobState::Running)
		{
			assert!(Instant::now() < until, "the job did not finish");
			std::thread::sleep(Duration::from_millis(5));
		}
	}

	#[test]
	fn a_job_reports_and_keeps_its_result_for_two_reads() {
		let table = JobTable::new();
		let id = table.start("build", |ctx| {
			ctx.phase(Phase::Compile, "dos-x86");
			ctx.log("one");
			Ok(serde_json::json!({"ok": true}))
		});
		wait(&table, &id);
		let first = table.status(&id).unwrap();
		assert_eq!(first.state, JobState::Done);
		assert_eq!(first.phase, Some(Phase::Compile));
		assert_eq!(first.log, ["one"]);
		assert_eq!(first.result, Some(serde_json::json!({"ok": true})));
		assert!(table.status(&id).is_some());
		assert!(table.status(&id).is_none(), "dropped after two reads");
	}

	#[test]
	fn the_log_keeps_the_last_lines() {
		let table = JobTable::new();
		let id = table.start("build", |ctx| {
			for n in 0..(LOG_LINES + 25) {
				ctx.log(&format!("line {n}"));
			}
			Ok(serde_json::Value::Null)
		});
		wait(&table, &id);
		let s = table.status(&id).unwrap();
		assert_eq!(s.log.len(), LOG_LINES);
		assert_eq!(s.log[0], "line 25");
	}

	#[test]
	fn cancel_stops_a_running_job() {
		let table = JobTable::new();
		let id = table.start("build", |ctx| {
			loop {
				ctx.cancel().check()?;
				std::thread::sleep(Duration::from_millis(5));
			}
		});
		assert!(table.cancel(&id));
		wait(&table, &id);
		assert_eq!(table.status(&id).unwrap().state, JobState::Cancelled);
		assert!(!table.cancel(&id), "a finished job cannot be cancelled");
	}

	#[test]
	fn failures_and_panics_are_reported() {
		let table = JobTable::new();
		let failed = table.start("build", |_| Err(BuildError::Other("no space".into())));
		let panicked = table.start("build", |_| panic!("boom"));
		wait(&table, &failed);
		wait(&table, &panicked);
		let f = table.status(&failed).unwrap();
		assert_eq!(
			(f.state, f.error.as_deref()),
			(JobState::Failed, Some("no space"))
		);
		assert_eq!(table.status(&panicked).unwrap().state, JobState::Failed);
	}

	#[test]
	fn clear_drops_everything() {
		let table = JobTable::new();
		let id = table.start("build", |_| Ok(serde_json::Value::Null));
		wait(&table, &id);
		table.clear();
		assert!(table.list().is_empty());
	}
}
