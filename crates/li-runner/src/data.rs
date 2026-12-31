// The uninstall's box for a person's settings and saved games: what it lists, and what it did.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! The words and the page are the runner's, not the project's: what may be deleted, and that it
//! cannot be undone, must read the same in every setup.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use li_engine::userdata::{self, Copies, Found, Outcome, Profile, Refusal, Withheld};
use li_engine::{Action, EngineError, Progress, Project, State, Ui};
use li_model::{DataFolder, Layout, Node, Receipt, Scope, Step, StepType};
use serde_json::{Value, json};

use crate::plain::size;

/// Where a layout puts the box.
pub const BIND: &str = "uninstall.data";

/// What the box stands for.
pub enum Offer {
	/// The product names no folders, or none of them is there.
	Nothing,
	/// The folders stay, for this reason.
	Kept(Withheld),
	/// Folders are not deleted on this system; these are where they are.
	Elsewhere(Vec<(String, PathBuf)>),
	/// These may be deleted.
	Folders(Box<Folders>),
}

/// The folders that are there, and what is needed to delete them.
pub struct Folders {
	profile: Profile,
	declared: Vec<DataFolder>,
	product: String,
	pub found: Vec<Found>,
}

impl Offer {
	/// Looks. Whatever cannot be told keeps the folders.
	pub fn look(project: &Project, receipt: &Receipt, install_dir: &Path) -> Offer {
		let declared = userdata::agreed(&project.installer.uninstall.data, &receipt.data);
		if declared.is_empty() {
			return Offer::Nothing;
		}
		if receipt.scope == Scope::Machine {
			return Offer::Kept(Withheld::Privileged);
		}
		if !userdata::removes_on(std::env::consts::OS) {
			return match Profile::detect() {
				Ok(profile) => Offer::elsewhere(userdata::places(&profile, &declared)),
				Err(why) => Offer::Kept(why),
			};
		}
		let look = || {
			let profile = Profile::detect()?;
			userdata::alone(&Copies::of(&profile), &receipt.product, install_dir)?;
			let found = userdata::survey(&profile, &declared, install_dir)?;
			Ok((profile, found))
		};
		match look() {
			Ok((_, found)) if found.is_empty() => Offer::Nothing,
			Ok((profile, found)) => Offer::Folders(Box::new(Folders {
				profile,
				declared,
				product: receipt.product.clone(),
				found,
			})),
			Err(why) => Offer::Kept(why),
		}
	}

	fn elsewhere(places: Vec<(String, PathBuf)>) -> Offer {
		if places.is_empty() {
			Offer::Nothing
		} else {
			Offer::Elsewhere(places)
		}
	}

	/// Why a run that was asked to delete them may not, when it may not.
	pub fn refusal(&self, product: &str) -> Option<String> {
		match self {
			Offer::Kept(withheld) => Some(why(withheld, product)),
			Offer::Elsewhere(places) => Some(format!(
				"deleting settings and saved games is not offered on this system. They are here:\n{}",
				lines(places)
			)),
			Offer::Nothing | Offer::Folders(_) => None,
		}
	}

	/// What the confirming page shows where the box goes.
	pub fn page(&self, product: &str) -> Page {
		match self {
			Offer::Nothing => Page::Nothing,
			Offer::Kept(withheld) => Page::Kept(format!(
				"Your settings and saved games will be kept: {}.",
				why(withheld, product)
			)),
			Offer::Elsewhere(places) => Page::Kept(format!(
				"Your settings and saved games will be kept. They are here:\n{}",
				lines(places)
			)),
			Offer::Folders(folders) => Page::Box(folders.found.clone()),
		}
	}
}

impl Folders {
	/// Deletes what was listed and returns what to tell the person. A silent run has no page, so
	/// it names each folder before it touches it.
	pub fn delete(&self, install_dir: &Path, headless: bool) -> String {
		if headless {
			println!("Deleting settings and saved games:");
			for f in &self.found {
				println!("  {}", line(f));
			}
		}
		// Another copy may have been installed while the page was up.
		let words = match userdata::alone(&Copies::of(&self.profile), &self.product, install_dir) {
			Ok(()) => after(&userdata::remove(
				&self.profile,
				&self.declared,
				install_dir,
				&self.found,
			)),
			Err(withheld) => format!(
				"Your settings and saved games were not deleted: {}.",
				why(&withheld, &self.product)
			),
		};
		println!("{words}");
		words
	}
}

/// Takes a copy that is gone off the list. A failure only keeps the folders at a later
/// uninstall, so it is said and passed over.
pub fn forget_copy(receipt: &Receipt, listed: Option<&str>) {
	if receipt.data.is_empty() || receipt.scope == Scope::Machine {
		return;
	}
	if let (Ok(copies), Some(listed)) = (Copies::detect(), listed)
		&& let Err(e) = userdata::forget_copy(&copies, &receipt.product, listed)
	{
		eprintln!("liminal-engine: could not take this copy off the list: {e}");
	}
}

/// Runs `work`, which puts or changes a copy at `install_dir`, with the copy noted first, for
/// [`Offer::look`] of some later uninstall. A copy that cannot be noted would be taken for no
/// copy at all, and its folders deleted with another's, so then nothing is done. Runs that may
/// not look at a person's folders (administrator rights, a machine-wide install) note nothing.
pub fn noted<T>(
	project: &Project,
	scope: Scope,
	install_dir: &Path,
	work: impl FnOnce() -> Result<T, EngineError>,
) -> Result<T, EngineError> {
	let product = &project.installer.product.id;
	let copies = (!project.installer.uninstall.data.is_empty() && scope != Scope::Machine)
		.then(|| Copies::detect().ok())
		.flatten();
	let added = match &copies {
		Some(copies) => userdata::note_copy(copies, product, install_dir).map_err(|e| {
			eprintln!("liminal-engine: the list of copies: {e}");
			let folder = copies
				.folder()
				.map_or_else(|| "your profile".to_owned(), |f| f.display().to_string());
			EngineError::Other(format!(
				"Setup could not write its list of installed copies in {folder}, so nothing has been changed."
			))
		})?,
		None => false,
	};
	let result = work();
	// A line for a copy that never came would keep the folders of every other one.
	if result.is_err()
		&& added
		// Only a clear no: a disk that is gone or cannot be read may still hold the copy.
		&& matches!(install_dir.join(Receipt::PATH).try_exists(), Ok(false))
		&& let (Some(copies), Some(listed)) = (&copies, userdata::listed_as(install_dir))
	{
		let _ = userdata::forget_copy(copies, product, &listed);
	}
	result
}

fn lines(places: &[(String, PathBuf)]) -> String {
	places
		.iter()
		.map(|(name, path)| format!("{name}: {}", path.display()))
		.collect::<Vec<_>>()
		.join("\n")
}

fn line(f: &Found) -> String {
	// Settings are a few kilobytes; "1 MB" would not be what is there.
	let bytes = if f.bytes < 1 << 20 {
		"less than 1 MB".to_owned()
	} else {
		size(f.bytes, true)
	};
	format!("{}: {} ({bytes})", f.name, f.path.display())
}

fn after(outcome: &Outcome) -> String {
	match outcome {
		Outcome::Removed { stayed } if stayed.is_empty() => {
			"Your settings and saved games were deleted.".to_owned()
		}
		Outcome::Removed { stayed } => {
			let mut words =
				"Some of your settings and saved games could not be deleted and are still there:"
					.to_owned();
			for s in stayed {
				words.push_str(&format!("\n{} ({})", s.path.display(), s.why));
			}
			words
		}
		Outcome::Unsure(why) => format!(
			"Your settings and saved games were not deleted: {why}. They are all still where they were."
		),
		Outcome::Changed => "Your settings and saved games were not deleted, because the folders changed after they were listed. They are still where they were.".to_owned(),
	}
}

/// Why nothing may be deleted, for the person who asked with a switch.
pub fn why(withheld: &Withheld, product: &str) -> String {
	match withheld {
		Withheld::Privileged => {
			"setup has administrator or root rights, or the home folder belongs to someone else"
				.to_owned()
		}
		Withheld::NoHome => "your home folder could not be found".to_owned(),
		Withheld::OtherCopy(dir) => format!(
			"another copy of {product} is on record at {} and may use the same folders",
			dir.display()
		),
		Withheld::NoRecord => format!(
			"there is no complete record of where {product} is installed, so another copy may use the same folders"
		),
		Withheld::Mounts => "setup could not read which disks are mounted".to_owned(),
		Withheld::Folders => {
			"setup could not read where your Documents and other folders are".to_owned()
		}
		Withheld::NotATestHome => {
			"this is a test build and the home folder is not a made-up one".to_owned()
		}
		Withheld::Refused { path, why } => {
			let why = match why {
				Refusal::Path => "it is not a plain folder name under a settings folder",
				Refusal::Shared => "many programs share it",
				Refusal::NoRoot => "the folder it starts in is not set",
				Refusal::Outside => "it is outside your own folders",
				Refusal::Link => "it, or a folder above it, is a link",
				Refusal::NotAFolder => "it is not a folder",
				Refusal::Known => "it holds folders that are not this program's alone",
				Refusal::Install => "it holds the program, or lies inside it",
				Refusal::Unreadable => "it cannot be read",
				Refusal::Deep => "folders lie too deeply in it",
			};
			format!("`{path}` may not be deleted: {why}")
		}
	}
}

/// Built as it is rather than parsed: reading a node from a JSON value would compile the layout
/// reader a second time into the program.
fn node(kind: &str, props: Vec<(&str, Value)>, children: Vec<Node>) -> Node {
	Node {
		kind: kind.to_owned(),
		bind: None,
		props: props
			.into_iter()
			.map(|(name, value)| (name.to_owned(), value))
			.collect(),
		children,
		overrides: Default::default(),
	}
}

fn text(words: String) -> Node {
	node(
		"text",
		vec![("text", words.into()), ("role", "body".into())],
		Vec::new(),
	)
}

/// What goes where a layout puts the box.
#[derive(Clone, Default)]
pub enum Page {
	#[default]
	Nothing,
	Kept(String),
	Box(Vec<Found>),
}

/// Puts the box and the list of folders wherever a layout binds [`BIND`], or the sentence that
/// says why they stay, or nothing. The whole node is replaced, so the words on the page are
/// these whatever the layout gave it.
pub fn draw_box(root: &mut Node, page: &Page) {
	if !draw(root, page) {
		*root = empty();
	}
}

fn empty() -> Node {
	node("stack", Vec::new(), Vec::new())
}

/// Returns `false` for a node that is to be taken off.
fn draw(at: &mut Node, page: &Page) -> bool {
	if at.bind.as_deref() == Some(BIND) {
		match page {
			Page::Nothing => return false,
			Page::Kept(words) => *at = text(words.clone()),
			Page::Box(found) => *at = the_box(found),
		}
		return true;
	}
	at.children.retain_mut(|child| draw(child, page));
	// An override that goes must not let the base node show through instead.
	for other in at.overrides.values_mut() {
		if !draw(other, page) {
			*other = empty();
		}
	}
	true
}

fn the_box(found: &[Found]) -> Node {
	let item = json!({
		"id": "remove",
		"label": "Also delete my settings and saved games",
		"description": "This cannot be undone."
	});
	let mut list = node(
		"checklist",
		vec![
			("label", "Settings and saved games".into()),
			("items", Value::Array(vec![item])),
		],
		Vec::new(),
	);
	list.bind = Some(BIND.to_owned());
	let mut parts = vec![list];
	parts.extend(found.iter().map(|f| text(line(f))));
	node(
		"stack",
		vec![("direction", "column".into()), ("gap", 4.into())],
		parts,
	)
}

/// What the window says about the box, and what became of it.
#[derive(Clone, Default)]
pub struct BoxState {
	ticked: Rc<Cell<bool>>,
	words: Rc<RefCell<Option<String>>>,
}

impl BoxState {
	pub fn ticked(&self) -> bool {
		self.ticked.get()
	}

	pub fn report(&self, words: String) {
		*self.words.borrow_mut() = Some(words);
	}
}

/// A window with the box on one of its pages. The tick counts only when the person makes it on
/// a page that shows the box in this window's kind and leaves that page forward.
pub struct DataUi {
	inner: Box<dyn Ui>,
	/// The renderer whose overrides the window draws.
	renderer: String,
	state: BoxState,
	/// What the person left in the box, to show it again when they come back to it.
	answer: Option<Value>,
	said: bool,
}

impl DataUi {
	pub fn new(inner: Box<dyn Ui>, renderer: &str, state: BoxState) -> Self {
		DataUi {
			inner,
			renderer: renderer.to_owned(),
			state,
			answer: None,
			said: false,
		}
	}

	/// Shows what became of the folders on a page of its own, when no page has said it.
	pub fn last_word(&mut self, project: &Project) {
		let words = self.state.words.borrow().clone();
		if self.said || words.is_none() {
			return;
		}
		let close = node(
			"button",
			vec![
				("label", "Close".into()),
				("action", "next".into()),
				("default", true.into()),
			],
			Vec::new(),
		);
		let row = node(
			"stack",
			vec![("direction", "row".into()), ("align", "end".into())],
			vec![close],
		);
		let body = node(
			"stack",
			vec![("direction", "column".into()), ("gap", 12.into())],
			Vec::new(),
		);
		let title = project.installer.product.name.clone();
		let layout = Layout {
			schema: None,
			version: 1,
			id: "data-result".to_owned(),
			root: node("window", vec![("title", title.into())], vec![body, row]),
		};
		let step = Step {
			id: "data-result".to_owned(),
			kind: StepType::Finish,
			layout: Some("data-result".to_owned()),
			when: None,
			on_enter: None,
			next: None,
			branches: Vec::new(),
		};
		self.page(&step, Some(&layout), &mut State::new());
	}
}

/// Whether the box is in the tree this renderer draws.
fn drawn(at: &Node, renderer: &str) -> bool {
	let at = at.for_renderer(renderer);
	(at.kind == "checklist" && at.bind.as_deref() == Some(BIND))
		|| at.children.iter().any(|c| drawn(c, renderer))
}

pub fn ticked(value: Option<&Value>) -> bool {
	matches!(value, Some(Value::Array(on)) if on.iter().any(|i| i == "remove"))
}

/// Adds `words` above the buttons of a page, inside its frame: a theme's stage puts a backdrop
/// around that, and a window draws no text there.
fn append(root: &mut Node, words: &str) {
	root.overrides.values_mut().for_each(|o| append(o, words));
	if root.kind == "backdrop"
		&& let Some(frame) = root
			.children
			.iter_mut()
			.find(|c| matches!(c.kind.as_str(), "window" | "dialog"))
	{
		return append(frame, words);
	}
	match root.children.first_mut() {
		Some(first) if first.kind == "stack" => first.children.push(text(words.to_owned())),
		_ => root.children.push(text(words.to_owned())),
	}
}

impl Ui for DataUi {
	fn page(&mut self, step: &Step, layout: Option<&Layout>, state: &mut State) -> Action {
		let has_box = layout.is_some_and(|l| drawn(&l.root, &self.renderer));
		// Whatever a flow or a script put there goes; only the person's own answer comes back,
		// and not if a script has since taken the tick away.
		let before = state.remove(BIND);
		if before.is_some() && !ticked(before.as_ref()) {
			self.answer = None;
		}
		if has_box && let Some(answer) = &self.answer {
			state.insert(BIND.into(), answer.clone());
		}
		let words = self.state.words.borrow().clone();
		let told = match (&words, layout) {
			(Some(words), Some(layout)) if step.kind == StepType::Finish => {
				let mut told = layout.clone();
				append(&mut told.root, words);
				self.said = true;
				Some(told)
			}
			_ => None,
		};
		let action = self.inner.page(step, told.as_ref().or(layout), state);
		if has_box {
			self.answer = state.get(BIND).cloned();
			self.state
				.ticked
				.set(action == Action::Next && ticked(self.answer.as_ref()));
		} else {
			// Only the box's own page may leave it in the state.
			state.remove(BIND);
			if let Some(before) = before {
				state.insert(BIND.into(), before);
			}
			if action != Action::Next {
				self.state.ticked.set(false);
			}
		}
		action
	}

	fn problems(&mut self, step: &Step, problems: &[String]) {
		self.inner.problems(step, problems);
	}

	fn commit_started(&mut self, step: &Step, layout: Option<&Layout>) {
		self.inner.commit_started(step, layout);
	}

	fn progress(&mut self, progress: &Progress) -> bool {
		self.inner.progress(progress)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	/// The texts of a tree, each with the kinds of the nodes it lies in.
	fn texts(at: &Node, within: &str, out: &mut Vec<String>) {
		let here = format!("{within}/{}", at.kind);
		if let Some(Value::String(words)) = at.props.get("text") {
			out.push(format!("{here}: {words}"));
		}
		at.children.iter().for_each(|c| texts(c, &here, out));
	}

	fn page(around: Option<&str>) -> Node {
		let column = node("stack", Vec::new(), vec![text("Removed.".into())]);
		let buttons = node("stack", Vec::new(), Vec::new());
		let window = node("window", Vec::new(), vec![column, buttons]);
		match around {
			Some(kind) => node(
				kind,
				Vec::new(),
				vec![node("image", Vec::new(), Vec::new()), window],
			),
			None => window,
		}
	}

	#[test]
	fn what_became_of_the_folders_is_said_inside_the_frame() {
		for (around, start) in [(None, ""), (Some("backdrop"), "/backdrop")] {
			let mut root = page(around);
			append(&mut root, "Deleted.");
			let mut seen = Vec::new();
			texts(&root, "", &mut seen);
			assert_eq!(
				seen,
				[
					format!("{start}/window/stack/text: Removed."),
					format!("{start}/window/stack/text: Deleted."),
				]
			);
		}
	}
}
