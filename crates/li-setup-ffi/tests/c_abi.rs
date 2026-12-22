// A full Lt. Fizz install, update-free uninstall and a cancel through the C ABI, with fake callbacks.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::ffi::{CStr, CString, c_char, c_void};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use li_engine::{Project, bundle::bundle_project, pack_payload};
use li_pack::generate_keypair;
use li_render_web::{PageAnswer, PageKind, PageUpdate, PageView, ProgressView, RunInfo};
use li_setup::{
	EXIT_BAD_ARGUMENTS, EXIT_CANCELLED, EXIT_DONE, LiCallbacks, li_browsed, li_cancel, li_free,
	li_run, li_update,
};
use serde_json::{Map, Value, json};

/// The callbacks run on the thread that called `li_run`, so a mutex is all the fake needs. Both tests
/// in this file run in one process under `cargo test`, so they take `ONE_RUN` first.
static ONE_RUN: Mutex<()> = Mutex::new(());

#[derive(Default)]
struct Fake {
	infos: Vec<RunInfo>,
	steps: Vec<(String, PageKind)>,
	progress: Vec<ProgressView>,
	messages: Vec<(String, String)>,
	/// The step to answer with `cancel`, if any.
	cancel_on: Option<&'static str>,
	/// Cancel from the progress callback after this many readings.
	stop_after: Option<usize>,
	updates: Vec<PageUpdate>,
	/// What `li_browsed` answered for a pick of `/srv/games`.
	browsed: Vec<String>,
	released: usize,
}

fn fake<'a>(user: *mut c_void) -> &'a Mutex<Fake> {
	unsafe { &*(user as *const Mutex<Fake>) }
}

extern "C" fn on_info(user: *mut c_void, json: *const c_char) {
	let text = unsafe { CStr::from_ptr(json) }.to_str().unwrap();
	fake(user)
		.lock()
		.unwrap()
		.infos
		.push(serde_json::from_str(text).unwrap());
}

extern "C" fn on_page(user: *mut c_void, json: *const c_char) -> *mut c_char {
	let text = unsafe { CStr::from_ptr(json) }.to_str().unwrap();
	let page: PageView = serde_json::from_str(text).unwrap();
	let mut f = fake(user).lock().unwrap();
	f.steps.push((page.step.clone(), page.kind));
	if page.kind == PageKind::Commit {
		return std::ptr::null_mut();
	}
	// The person changes a value, so the page's switched-off nodes can be read back.
	let mut state: Map<String, Value> = page.state.clone();
	state.insert("licence.accepted".into(), json!("yes"));
	let ask = CString::new(serde_json::to_string(&state).unwrap()).unwrap();
	let reply = unsafe { li_update(ask.as_ptr()) };
	assert!(!reply.is_null(), "a page is on show, so there is an update");
	let update: PageUpdate =
		serde_json::from_str(unsafe { CStr::from_ptr(reply) }.to_str().unwrap()).unwrap();
	unsafe { li_free(reply) };
	f.updates.push(update);
	let picked = CString::new("/srv/games").unwrap();
	let reply = unsafe { li_browsed(picked.as_ptr()) };
	assert!(!reply.is_null(), "a run is on, so there is an answer");
	f.browsed.push(
		unsafe { CStr::from_ptr(reply) }
			.to_str()
			.unwrap()
			.to_owned(),
	);
	unsafe { li_free(reply) };
	let action = if f.cancel_on == Some(page.step.as_str()) {
		"cancel"
	} else {
		"next"
	};
	let answer = PageAnswer {
		action: action.into(),
		state,
	};
	CString::new(serde_json::to_string(&answer).unwrap())
		.unwrap()
		.into_raw()
}

extern "C" fn on_progress(user: *mut c_void, json: *const c_char) -> i32 {
	let text = unsafe { CStr::from_ptr(json) }.to_str().unwrap();
	let mut f = fake(user).lock().unwrap();
	f.progress.push(serde_json::from_str(text).unwrap());
	match f.stop_after {
		Some(n) if f.progress.len() >= n => 0,
		_ => 1,
	}
}

extern "C" fn on_message(user: *mut c_void, kind: *const c_char, text: *const c_char) {
	let kind = unsafe { CStr::from_ptr(kind) }
		.to_string_lossy()
		.into_owned();
	let text = unsafe { CStr::from_ptr(text) }
		.to_string_lossy()
		.into_owned();
	fake(user).lock().unwrap().messages.push((kind, text));
}

extern "C" fn on_release(user: *mut c_void, text: *mut c_char) {
	fake(user).lock().unwrap().released += 1;
	drop(unsafe { CString::from_raw(text) });
}

fn callbacks(state: &Mutex<Fake>) -> LiCallbacks {
	LiCallbacks {
		size: size_of::<LiCallbacks>() as u32,
		user: state as *const Mutex<Fake> as *mut c_void,
		info: Some(on_info),
		page: Some(on_page),
		progress: Some(on_progress),
		message: Some(on_message),
		release: Some(on_release),
	}
}

fn run(args: &[&str], state: &Mutex<Fake>) -> i32 {
	let json = CString::new(serde_json::to_string(args).unwrap()).unwrap();
	let table = callbacks(state);
	unsafe { li_run(json.as_ptr(), &table) }
}

fn example(name: &str) -> PathBuf {
	Path::new(env!("CARGO_MANIFEST_DIR"))
		.join("../../examples")
		.join(name)
		.join("installer")
}

/// A `.lip` of Lt. Fizz's Windows web target, as `liminst build` writes it.
fn fizz_lip() -> Vec<u8> {
	let (key, _) = generate_keypair().unwrap();
	let project = Project::load_installer_dir(&example("lt-fizz")).unwrap();
	let t = project
		.installer
		.targets
		.iter()
		.find(|t| t.id == "windows-x86_64" && t.renderer == "web")
		.expect("Lt. Fizz has a web target");
	let plain = pack_payload(&project, &t.id).unwrap();
	bundle_project(
		&project,
		&plain,
		&t.full_id(),
		"1.0.0",
		Some(&key.verifying_key()),
	)
	.unwrap()
}

/// `HOME` and the data directories under a scratch folder, so shortcuts and the registry stay out of
/// the real user's files. Set once, before the run starts any thread of its own.
fn scratch_machine(root: &Path) {
	for (key, sub) in [
		("HOME", "home"),
		("XDG_DATA_HOME", "home/data"),
		("TMPDIR", "tmp"),
	] {
		let dir = root.join(sub);
		std::fs::create_dir_all(&dir).unwrap();
		unsafe { std::env::set_var(key, &dir) };
	}
}

#[test]
fn a_full_install_and_uninstall_run_through_the_c_abi() {
	let _one = ONE_RUN.lock().unwrap_or_else(|e| e.into_inner());
	let scratch = tempfile::tempdir().unwrap();
	scratch_machine(scratch.path());
	let lip = scratch.path().join("payload.lip");
	std::fs::write(&lip, fizz_lip()).unwrap();
	let app = scratch.path().join("app");

	let state = Mutex::new(Fake::default());
	let code = run(
		&[
			"install",
			"--install-dir",
			app.to_str().unwrap(),
			"--lip",
			lip.to_str().unwrap(),
		],
		&state,
	);
	assert_eq!(code, EXIT_DONE, "{:?}", state.lock().unwrap().messages);
	{
		let f = state.lock().unwrap();
		assert_eq!(f.infos.len(), 1);
		assert_eq!(f.infos[0].product.name, "Lieutenant Fizz — Episode One");
		assert_eq!(f.infos[0].target, "windows-x86_64:web");
		let steps: Vec<&str> = f.steps.iter().map(|(s, _)| s.as_str()).collect();
		assert_eq!(steps.first(), Some(&"welcome"), "{steps:?}");
		assert_eq!(steps.last(), Some(&"done"), "{steps:?}");
		assert!(
			f.steps.iter().any(|(_, k)| *k == PageKind::Commit),
			"a commit page"
		);
		assert!(
			f.progress.last().is_some_and(|p| p.total >= 0.999),
			"progress reaches 1"
		);
		assert_eq!(f.messages, [("done".to_owned(), String::new())]);
		assert!(f.released >= 1, "answers handed back through release");
		assert!(!f.updates.is_empty());
		// The product's folder name is the last part of this run's install folder.
		let expected = Path::new("/srv/games").join("app");
		assert_eq!(f.browsed[0], expected.to_str().unwrap());
	}
	assert!(app.join("FIZZ.EXE").is_file());
	assert!(app.join(".liminal/receipt.json").is_file());

	// An uninstall from the same install, through the same table.
	let state = Mutex::new(Fake::default());
	let code = run(
		&["uninstall", "--install-dir", app.to_str().unwrap()],
		&state,
	);
	assert_eq!(code, EXIT_DONE, "{:?}", state.lock().unwrap().messages);
	assert!(!app.join("FIZZ.EXE").exists());
}

#[test]
fn cancelling_a_page_or_the_commit_rolls_back_and_exits_with_three() {
	let _one = ONE_RUN.lock().unwrap_or_else(|e| e.into_inner());
	let scratch = tempfile::tempdir().unwrap();
	scratch_machine(scratch.path());
	let lip = scratch.path().join("payload.lip");
	std::fs::write(&lip, fizz_lip()).unwrap();
	let app = scratch.path().join("app");
	let args = [
		"install",
		"--install-dir",
		app.to_str().unwrap(),
		"--lip",
		lip.to_str().unwrap(),
	];

	// Cancel on the first page.
	let state = Mutex::new(Fake {
		cancel_on: Some("welcome"),
		..Fake::default()
	});
	assert_eq!(run(&args, &state), EXIT_CANCELLED);
	assert_eq!(state.lock().unwrap().messages[0].0, "cancelled");
	assert!(!app.join("FIZZ.EXE").exists());

	// Cancel during the commit, from the progress callback. A commit this small can finish before
	// the first reading reaches the callback, so either end is legitimate, but never a mix: a
	// cancelled run is rolled back and a finished one is whole.
	let state = Mutex::new(Fake {
		stop_after: Some(1),
		..Fake::default()
	});
	let code = run(&args, &state);
	let messages = state.lock().unwrap().messages.clone();
	match code {
		EXIT_CANCELLED => assert!(
			!app.join("FIZZ.EXE").exists(),
			"the install was rolled back: {messages:?}"
		),
		EXIT_DONE => assert!(app.join("FIZZ.EXE").is_file(), "{messages:?}"),
		other => panic!("exit {other}: {messages:?}"),
	}
	li_cancel(); // nothing runs now: harmless
}

#[test]
fn bad_arguments_exit_with_two_and_say_why() {
	let _one = ONE_RUN.lock().unwrap_or_else(|e| e.into_inner());
	let state = Mutex::new(Fake::default());
	assert_eq!(run(&["--no-such-switch"], &state), EXIT_BAD_ARGUMENTS);
	let f = state.lock().unwrap();
	assert_eq!(f.messages[0].0, "failed");
	assert!(f.messages[0].1.contains("--no-such-switch"));
	let state = Mutex::new(Fake::default());
	let table = callbacks(&state);
	let not_json = CString::new("install").unwrap();
	assert_eq!(
		unsafe { li_run(not_json.as_ptr(), &table) },
		EXIT_BAD_ARGUMENTS
	);
	assert_eq!(
		unsafe { li_run(std::ptr::null(), std::ptr::null()) },
		EXIT_BAD_ARGUMENTS
	);
}

/// Runs only as the child of `uninstalling_from_the_kept_shell_leaves_no_kept_shell`: this test
/// binary, started from the install's `.liminal/runner` beside a `li_setup.dll`, uninstalls through
/// the C ABI as the shell would. It reruns itself from a temporary folder (the same arguments), and
/// that copy removes the install and the kept shell.
#[test]
#[ignore = "started by the test that copies this program into an install"]
fn uninstall_child() {
	let app = std::env::var("LI_TEST_APP").expect("started by the parent test");
	let state = Mutex::new(Fake::default());
	let code = run(&["uninstall", "--install-dir", &app], &state);
	assert_eq!(code, EXIT_DONE, "{:?}", state.lock().unwrap().messages);
	// The run that did the work was the temporary copy, not the kept shell.
	let exe = std::env::current_exe().unwrap();
	let folder = exe.parent().unwrap().file_name().unwrap().to_string_lossy();
	if folder.starts_with("liminal-uninstall-") {
		std::fs::write(std::env::var("LI_TEST_MARK").unwrap(), b"copy").unwrap();
	}
}

#[test]
fn uninstalling_from_the_kept_shell_leaves_no_kept_shell() {
	let _one = ONE_RUN.lock().unwrap_or_else(|e| e.into_inner());
	let scratch = tempfile::tempdir().unwrap();
	scratch_machine(scratch.path());
	let lip = scratch.path().join("payload.lip");
	std::fs::write(&lip, fizz_lip()).unwrap();
	// An install folder inside a shell folder, as the shell's own folder can hold one.
	let shell = scratch.path().join("shell");
	let app = shell.join("app");
	std::fs::create_dir_all(&shell).unwrap();
	let state = Mutex::new(Fake::default());
	let args = [
		"install",
		"--install-dir",
		app.to_str().unwrap(),
		"--lip",
		lip.to_str().unwrap(),
	];
	assert_eq!(run(&args, &state), EXIT_DONE);
	assert!(app.join("FIZZ.EXE").is_file());

	// Keep a shell beside the program the way the shell does: the program, a `li_setup.dll` and a subfolder.
	std::fs::create_dir_all(shell.join("en-US")).unwrap();
	std::fs::write(shell.join("li_setup.dll"), b"dll").unwrap();
	std::fs::write(shell.join("en-US").join("a.mui"), b"mui").unwrap();
	assert!(li_setup::keep_shell(&shell, &app));
	let stash = app.join(".liminal").join("runner");
	assert!(stash.join("en-US").join("a.mui").is_file());
	assert!(
		!stash.join("app").exists(),
		"the install is not copied into itself"
	);
	let exe = std::env::current_exe().unwrap();
	let kept = stash.join("kept-shell");
	std::fs::copy(&exe, &kept).unwrap();

	let mark = scratch.path().join("ran-from-copy");
	let status = std::process::Command::new(&kept)
		.args([
			"--exact",
			"uninstall_child",
			"--ignored",
			"--test-threads=1",
		])
		.env("LI_TEST_APP", &app)
		.env("LI_TEST_MARK", &mark)
		.env("LIMINAL_UNINSTALL_FROM_TEMP", "1")
		.status()
		.unwrap();
	assert!(status.success(), "{status}");
	assert!(mark.is_file(), "the uninstall reran from a temporary copy");
	assert!(!app.join("FIZZ.EXE").exists());
	assert!(
		!stash.exists(),
		"the kept shell is removed with the install"
	);
}
