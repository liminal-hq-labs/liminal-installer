// Embeds every file under the repository's `templates/` folder as a table of paths and bytes.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

fn collect(dir: &Path, root: &Path, out: &mut Vec<(String, PathBuf)>) {
	let Ok(read) = std::fs::read_dir(dir) else {
		return;
	};
	let mut entries: Vec<_> = read.filter_map(Result::ok).collect();
	entries.sort_by_key(|e| e.file_name());
	for entry in entries {
		let path = entry.path();
		let Ok(kind) = entry.file_type() else {
			continue;
		};
		if kind.is_dir() {
			println!("cargo:rerun-if-changed={}", path.display());
			collect(&path, root, out);
		} else if kind.is_file() {
			println!("cargo:rerun-if-changed={}", path.display());
			let rel = path.strip_prefix(root).expect("under the root");
			let rel = rel
				.components()
				.map(|c| c.as_os_str().to_string_lossy().into_owned())
				.collect::<Vec<_>>()
				.join("/");
			out.push((rel, path));
		}
	}
}

fn main() {
	let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it"));
	let root = manifest.join("..").join("..").join("templates");
	println!("cargo:rerun-if-changed={}", root.display());
	let mut files = Vec::new();
	collect(&root, &root, &mut files);
	let mut code = String::from("pub static BUNDLED: &[(&str, &[u8])] = &[\n");
	for (rel, path) in &files {
		let abs = path.canonicalize().expect("a file just listed");
		writeln!(
			code,
			"\t({rel:?}, include_bytes!({:?})),",
			abs.display().to_string()
		)
		.expect("writing to a string");
	}
	code.push_str("];\n");
	let out = PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets it")).join("bundled.rs");
	std::fs::write(out, code).expect("OUT_DIR is writable");
}
