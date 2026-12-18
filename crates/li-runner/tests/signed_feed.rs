// A signed feed, end to end: the `tauri-notes` example is built at 1.0.0 and 1.0.1, the feed is
// signed with the fixture's test key and served from a folder and from an `http` URL, and the
// runner updates from one to the other. A feed signed with another key, a rolled-back feed and a
// changed artefact are each refused, with the message the runner prints.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

#![cfg(target_os = "linux")]

use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// The example's folder, which holds the test key beside its channels.
fn example() -> PathBuf {
	Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/tauri-notes")
}

/// `liminst`, built beside the runner when the test run did not already build it.
fn liminst() -> PathBuf {
	let engine = PathBuf::from(env!("CARGO_BIN_EXE_liminal-engine"));
	let liminst = engine.with_file_name("liminst");
	if !liminst.is_file() {
		let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
		let status = Command::new(cargo)
			.args(["build", "-p", "li-cli"])
			.status()
			.expect("cargo runs");
		assert!(status.success(), "cargo build -p li-cli failed");
	}
	assert!(liminst.is_file(), "{} is missing", liminst.display());
	liminst
}

fn copy_tree(from: &Path, to: &Path) {
	std::fs::create_dir_all(to).unwrap();
	for entry in std::fs::read_dir(from).unwrap() {
		let entry = entry.unwrap();
		let target = to.join(entry.file_name());
		if entry.path().is_dir() {
			copy_tree(&entry.path(), &target);
		} else {
			std::fs::copy(entry.path(), &target).unwrap();
		}
	}
}

fn ok(o: &Output) -> String {
	assert!(
		o.status.success(),
		"exit {:?}\nstdout: {}\nstderr: {}",
		o.status.code(),
		String::from_utf8_lossy(&o.stdout),
		String::from_utf8_lossy(&o.stderr)
	);
	String::from_utf8_lossy(&o.stdout).into_owned()
}

/// A copy of the example in a temporary folder, with its feed key pinned to the fixture's test
/// key, and a home folder of its own for the installs.
struct Fixture {
	root: tempfile::TempDir,
	liminst: PathBuf,
	engine: PathBuf,
}

impl Fixture {
	fn new() -> Self {
		let root = tempfile::tempdir().unwrap();
		copy_tree(&example(), &root.path().join("project"));
		for dir in ["home", "xdg", "tmp"] {
			std::fs::create_dir_all(root.path().join(dir)).unwrap();
		}
		let manifest = root.path().join("project/installer/installer.toml");
		let text = std::fs::read_to_string(&manifest).unwrap();
		assert!(text.contains("keys/feed.pub"));
		std::fs::write(
			&manifest,
			text.replace("keys/feed.pub", "feed/test-only-feed.pub"),
		)
		.unwrap();
		Fixture {
			root,
			liminst: liminst(),
			engine: PathBuf::from(env!("CARGO_BIN_EXE_liminal-engine")),
		}
	}

	fn path(&self, rel: &str) -> PathBuf {
		self.root.path().join(rel)
	}

	fn command(&self, program: &Path) -> Command {
		let mut c = Command::new(program);
		c.env("HOME", self.path("home"))
			.env("XDG_DATA_HOME", self.path("xdg"))
			.env("TMPDIR", self.path("tmp"))
			.stdin(std::process::Stdio::null());
		c
	}

	fn liminst(&self, args: &[&str]) -> Output {
		let mut c = self.command(&self.liminst);
		c.current_dir(self.path("project")).args(args);
		c.output().unwrap()
	}

	/// What `plume-notes` holds for each version, so an update has a file to change.
	fn payload(&self, version: &str) {
		let file = self.path("project/installer/dist/linux-x86_64/plume-notes");
		std::fs::write(file, format!("#!/bin/sh\necho plume {version}\n")).unwrap();
	}

	/// Builds `version` and returns the `.run` and the `.lip`.
	fn build(&self, version: &str) -> (PathBuf, PathBuf) {
		self.payload(version);
		ok(&self.liminst(&[
			"build",
			"-t",
			"linux-x86_64",
			"--version",
			version,
			"--output",
			"run",
			"--engine",
			self.engine.to_str().unwrap(),
		]));
		let dir = self.path("project/build/linux-x86_64");
		(
			dir.join(format!("plumenotes-{version}-linux-x86_64.run")),
			dir.join(format!("plumenotes-{version}-linux-x86_64.lip")),
		)
	}

	/// Builds `version` and records it in the feed in `dir`, signed with the secret key `key`
	/// (relative to the project).
	fn publish(&self, dir: &Path, version: &str, key: &str) -> PathBuf {
		let (_, lip) = self.build(version);
		std::fs::create_dir_all(dir).unwrap();
		let name = lip.file_name().unwrap().to_str().unwrap().to_owned();
		std::fs::copy(&lip, dir.join(&name)).unwrap();
		ok(&self.liminst(&[
			"feed",
			"add",
			"--feed",
			dir.join("feed.json").to_str().unwrap(),
			"-t",
			"linux-x86_64",
			"--file",
			lip.to_str().unwrap(),
			"--url",
			&name,
			"--version",
			version,
			"--sign-key",
			key,
		]));
		dir.join(&name)
	}

	/// Installs a built `.run` into a new prefix and returns the prefix.
	fn install(&self, run: &Path, name: &str) -> PathBuf {
		let prefix = self.path(name);
		let out = self
			.command(Path::new("sh"))
			.arg(run)
			.args(["--prefix", prefix.to_str().unwrap(), "--", "--headless"])
			.output()
			.unwrap();
		ok(&out);
		prefix
	}

	fn runner(&self, prefix: &Path) -> PathBuf {
		prefix.join(".liminal/runner/liminal-engine")
	}

	fn update(&self, prefix: &Path, feed: &str) -> Output {
		self.command(&self.runner(prefix))
			.args(["--headless", "update", "--feed", feed])
			.output()
			.unwrap()
	}
}

fn installed_version(prefix: &Path) -> String {
	let receipt: serde_json::Value =
		serde_json::from_slice(&std::fs::read(prefix.join(".liminal/receipt.json")).unwrap())
			.unwrap();
	receipt["installed"].as_str().unwrap().to_owned()
}

fn product_says(prefix: &Path) -> String {
	let out = Command::new(prefix.join("plume-notes")).output().unwrap();
	String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn stderr(o: &Output) -> String {
	String::from_utf8_lossy(&o.stderr).into_owned()
}

/// Asserts the runner refused the update with `needle` in its message and left the install at
/// `version`.
fn assert_refused(prefix: &Path, o: &Output, needle: &str, version: &str) {
	let err = stderr(o);
	assert_eq!(o.status.code(), Some(1), "{err}");
	assert!(err.contains(needle), "expected `{needle}` in: {err}");
	assert_eq!(installed_version(prefix), version);
	assert_eq!(product_says(prefix), format!("plume {version}"));
}

/// A server for a folder of files: GET only, one request per connection. Enough for `curl`.
struct Server {
	addr: SocketAddr,
	stop: Arc<AtomicBool>,
	thread: Option<std::thread::JoinHandle<()>>,
}

impl Server {
	fn start(root: PathBuf) -> Server {
		let listener = TcpListener::bind("127.0.0.1:0").unwrap();
		listener.set_nonblocking(true).unwrap();
		let addr = listener.local_addr().unwrap();
		let stop = Arc::new(AtomicBool::new(false));
		let flag = stop.clone();
		let thread = std::thread::spawn(move || {
			while !flag.load(Ordering::Relaxed) {
				let Ok((mut stream, _)) = listener.accept() else {
					std::thread::sleep(Duration::from_millis(10));
					continue;
				};
				stream.set_nonblocking(false).unwrap();
				let mut reader = BufReader::new(stream.try_clone().unwrap());
				let mut request = String::new();
				reader.read_line(&mut request).unwrap_or(0);
				loop {
					let mut line = String::new();
					if reader.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
						break;
					}
				}
				let rel = request
					.split_whitespace()
					.nth(1)
					.unwrap_or("/")
					.trim_start_matches('/');
				let file = root.join(rel);
				let (head, body) = match std::fs::read(&file) {
					Ok(body) if !rel.contains("..") => ("200 OK", body),
					_ => ("404 Not Found", b"not found".to_vec()),
				};
				let _ = write!(
					stream,
					"HTTP/1.1 {head}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
					body.len()
				);
				let _ = stream.write_all(&body);
			}
		});
		Server {
			addr,
			stop,
			thread: Some(thread),
		}
	}

	fn url(&self, file: &str) -> String {
		format!("http://{}/{file}", self.addr)
	}
}

impl Drop for Server {
	fn drop(&mut self) {
		self.stop.store(true, Ordering::Relaxed);
		if let Some(t) = self.thread.take() {
			let _ = t.join();
		}
	}
}

fn have_curl() -> bool {
	Command::new("curl")
		.arg("--version")
		.output()
		.map(|o| o.status.success())
		.unwrap_or(false)
}

const KEY: &str = "installer/feed/test-only-feed.key";

#[test]
fn update_from_a_signed_feed_in_a_folder() {
	let fx = Fixture::new();
	let (run, _) = fx.build("1.0.0");
	let feed = fx.path("feed");
	fx.publish(&feed, "1.0.1", KEY);
	assert!(feed.join("feed.json.sig").is_file());
	let prefix = fx.install(&run, "prefix");
	assert_eq!(product_says(&prefix), "plume 1.0.0");

	let out = fx.update(&prefix, feed.to_str().unwrap());
	let said = ok(&out);
	assert!(
		said.contains("Updated ca.liminalhq.plumenotes from 1.0.0 to 1.0.1"),
		"{said}"
	);
	assert_eq!(installed_version(&prefix), "1.0.1");
	assert_eq!(product_says(&prefix), "plume 1.0.1");
	let said = ok(&fx.update(&prefix, feed.to_str().unwrap()));
	assert!(said.contains("up to date"), "{said}");
}

#[test]
fn update_from_a_signed_feed_over_http() {
	if !have_curl() {
		eprintln!("skipped: `curl` is not installed, and the runner fetches URLs with it");
		return;
	}
	let fx = Fixture::new();
	let (run, _) = fx.build("1.0.0");
	let feed = fx.path("feed");
	fx.publish(&feed, "1.0.1", KEY);
	let server = Server::start(feed);
	let prefix = fx.install(&run, "prefix");

	// The artefact's url is relative, so it resolves beside the feed on the same server.
	let said = ok(&fx.update(&prefix, &server.url("feed.json")));
	assert!(
		said.contains("Updated ca.liminalhq.plumenotes from 1.0.0 to 1.0.1"),
		"{said}"
	);
	assert_eq!(product_says(&prefix), "plume 1.0.1");
}

#[test]
fn a_feed_signed_with_another_key_is_refused() {
	let fx = Fixture::new();
	let (run, _) = fx.build("1.0.0");
	ok(&fx.liminst(&["keygen", "--out", "installer/feed/other"]));
	let feed = fx.path("forged");
	fx.publish(&feed, "1.0.1", "installer/feed/other.key");
	let prefix = fx.install(&run, "prefix");

	let out = fx.update(&prefix, feed.to_str().unwrap());
	assert_refused(
		&prefix,
		&out,
		"the feed was refused: signature does not verify",
		"1.0.0",
	);
}

#[test]
fn a_rolled_back_feed_is_refused() {
	let fx = Fixture::new();
	let (run, _) = fx.build("1.0.0");
	let old = fx.path("old");
	fx.publish(&old, "1.0.0", KEY);
	// A feed's timestamp has a resolution of one second.
	std::thread::sleep(Duration::from_millis(1200));
	let new = fx.path("new");
	fx.publish(&new, "1.0.1", KEY);
	let prefix = fx.install(&run, "prefix");

	ok(&fx.update(&prefix, new.to_str().unwrap()));
	assert_eq!(installed_version(&prefix), "1.0.1");
	// The older feed is validly signed, but the runner has seen a newer one.
	let out = fx.update(&prefix, old.to_str().unwrap());
	assert_refused(
		&prefix,
		&out,
		"the feed was refused: feed refused: timestamp",
		"1.0.1",
	);
	assert!(stderr(&out).contains("is older than"), "{}", stderr(&out));
}

#[test]
fn a_changed_artefact_is_refused() {
	let fx = Fixture::new();
	let (run, _) = fx.build("1.0.0");
	let feed = fx.path("feed");
	let lip = fx.publish(&feed, "1.0.1", KEY);
	// The feed and its signature are untouched; the file they describe is not the one they signed.
	let mut bytes = std::fs::read(&lip).unwrap();
	let last = bytes.len() - 1;
	bytes[last] ^= 0x01;
	std::fs::write(&lip, bytes).unwrap();
	let prefix = fx.install(&run, "prefix");

	let out = fx.update(&prefix, feed.to_str().unwrap());
	assert_refused(&prefix, &out, "sha256 mismatch for `", "1.0.0");
}
