// The undo history shared by the UI and the MCP tools.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use serde::{Deserialize, Serialize};

use crate::project::{Doc, DocKey};

/// Who made a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
#[serde(rename_all = "lowercase")]
pub enum Source {
	Ui,
	Mcp,
}

/// The change one entry makes to one document. `None` means the document does not exist.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
	pub key: DocKey,
	pub before: Option<Doc>,
	pub after: Option<Doc>,
}

impl Change {
	fn weight(&self) -> usize {
		self.before.as_ref().map_or(0, Doc::weight) + self.after.as_ref().map_or(0, Doc::weight)
	}
}

/// One undoable step: the changes to one or more documents, undone and redone together (D141).
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
	pub label: String,
	pub source: Source,
	/// In the order they were made; undo restores them in reverse.
	pub changes: Vec<Change>,
	bytes: usize,
}

impl Entry {
	pub fn new(label: impl Into<String>, source: Source, changes: Vec<Change>) -> Entry {
		let bytes = changes.iter().map(Change::weight).sum();
		Entry {
			label: label.into(),
			source,
			changes,
			bytes,
		}
	}

	/// One change to one document.
	pub fn single(
		label: impl Into<String>,
		source: Source,
		key: DocKey,
		before: Option<Doc>,
		after: Option<Doc>,
	) -> Entry {
		Entry::new(label, source, vec![Change { key, before, after }])
	}

	/// About how much memory the entry holds.
	pub fn bytes(&self) -> usize {
		self.bytes
	}

	/// The first document the entry changes.
	pub fn first_key(&self) -> Option<&DocKey> {
		self.changes.first().map(|c| &c.key)
	}

	pub fn keys(&self) -> Vec<DocKey> {
		self.changes.iter().map(|c| c.key.clone()).collect()
	}
}

#[derive(Debug, Clone, PartialEq, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct EntrySummary {
	pub index: usize,
	pub label: String,
	pub source: Source,
	/// The first document the entry changed.
	pub doc: DocKey,
	/// Every document the entry changed, in order.
	#[serde(skip_serializing_if = "Vec::is_empty")]
	#[ts(optional, as = "Option<Vec<DocKey>>")]
	pub docs: Vec<DocKey>,
	/// False for entries that have been undone and can be redone.
	pub applied: bool,
}

/// The most entries the history keeps.
pub const ENTRY_LIMIT: usize = 200;

/// The most bytes of documents the history keeps (64 MiB), counting each entry's before and after.
pub const BYTE_LIMIT: usize = 64 * 1024 * 1024;

/// A linear history with a cursor. Recording a change drops anything that was undone, and the
/// oldest entries when there are too many or they hold too many bytes. The newest entry is always
/// kept, even if it alone is over the byte limit.
#[derive(Debug, Clone)]
pub struct History {
	entries: Vec<Entry>,
	cursor: usize,
	limit: usize,
	byte_limit: usize,
}

impl Default for History {
	fn default() -> Self {
		History::with_limits(ENTRY_LIMIT, BYTE_LIMIT)
	}
}

impl History {
	pub fn with_limit(limit: usize) -> Self {
		History::with_limits(limit, BYTE_LIMIT)
	}

	pub fn with_limits(limit: usize, byte_limit: usize) -> Self {
		History {
			entries: Vec::new(),
			cursor: 0,
			limit: limit.max(1),
			byte_limit,
		}
	}

	pub fn record(&mut self, entry: Entry) {
		self.entries.truncate(self.cursor);
		self.entries.push(entry);
		let mut total: usize = self.entries.iter().map(Entry::bytes).sum();
		while self.entries.len() > 1 && (self.entries.len() > self.limit || total > self.byte_limit)
		{
			total -= self.entries.remove(0).bytes();
		}
		self.cursor = self.entries.len();
	}

	/// The bytes of documents the history holds.
	pub fn bytes(&self) -> usize {
		self.entries.iter().map(Entry::bytes).sum()
	}

	/// Steps back and returns the entry whose changes' `before` should be restored, last first.
	pub fn undo(&mut self) -> Option<&Entry> {
		if self.cursor == 0 {
			return None;
		}
		self.cursor -= 1;
		self.entries.get(self.cursor)
	}

	/// Steps forward and returns the entry whose changes' `after` should be restored, first first.
	pub fn redo(&mut self) -> Option<&Entry> {
		let entry = self.entries.get(self.cursor)?;
		self.cursor += 1;
		Some(entry)
	}

	pub fn can_undo(&self) -> bool {
		self.cursor > 0
	}

	pub fn can_redo(&self) -> bool {
		self.cursor < self.entries.len()
	}

	pub fn clear(&mut self) {
		self.entries.clear();
		self.cursor = 0;
	}

	pub fn summaries(&self) -> Vec<EntrySummary> {
		self.entries
			.iter()
			.enumerate()
			.filter_map(|(index, e)| {
				Some(EntrySummary {
					index,
					label: e.label.clone(),
					source: e.source,
					doc: e.first_key()?.clone(),
					docs: e.keys(),
					applied: index < self.cursor,
				})
			})
			.collect()
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	fn entry(label: &str) -> Entry {
		Entry::single(
			label,
			Source::Ui,
			DocKey::Script("scripts/a.lua".into()),
			None,
			Some(Doc::Script(label.into())),
		)
	}

	#[test]
	fn undo_and_redo_walk_the_cursor() {
		let mut h = History::default();
		assert!(!h.can_undo() && !h.can_redo());
		h.record(entry("one"));
		h.record(entry("two"));
		assert_eq!(h.undo().unwrap().label, "two");
		assert_eq!(h.undo().unwrap().label, "one");
		assert!(h.undo().is_none());
		assert_eq!(h.redo().unwrap().label, "one");
		assert!(h.can_redo() && h.can_undo());
	}

	#[test]
	fn recording_drops_the_redo_tail() {
		let mut h = History::default();
		h.record(entry("one"));
		h.record(entry("two"));
		h.undo();
		h.record(entry("three"));
		assert!(!h.can_redo());
		let labels: Vec<_> = h.summaries().into_iter().map(|s| s.label).collect();
		assert_eq!(labels, ["one", "three"]);
	}

	#[test]
	fn the_limit_drops_the_oldest() {
		let mut h = History::with_limit(2);
		for l in ["a", "b", "c"] {
			h.record(entry(l));
		}
		let labels: Vec<_> = h.summaries().into_iter().map(|s| s.label).collect();
		assert_eq!(labels, ["b", "c"]);
		assert!(h.summaries().iter().all(|s| s.applied));
	}

	#[test]
	fn the_byte_limit_drops_the_oldest_but_keeps_the_newest() {
		let big = |label: &str, n: usize| {
			Entry::single(
				label,
				Source::Ui,
				DocKey::Script("scripts/a.lua".into()),
				None,
				Some(Doc::Script("x".repeat(n))),
			)
		};
		let mut h = History::with_limits(100, 250);
		h.record(big("a", 100));
		h.record(big("b", 100));
		assert_eq!(h.summaries().len(), 2);
		h.record(big("c", 100));
		let labels: Vec<_> = h.summaries().into_iter().map(|s| s.label).collect();
		assert_eq!(labels, ["b", "c"]);
		assert_eq!(h.bytes(), 200);
		// One entry over the limit on its own is still kept, so it can be undone.
		h.record(big("huge", 1000));
		let labels: Vec<_> = h.summaries().into_iter().map(|s| s.label).collect();
		assert_eq!(labels, ["huge"]);
		assert!(h.can_undo());
	}
}
