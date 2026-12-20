// `liminst build` for a `winui3` target: the shell's folder, the payload and the notice in one `setup.exe`.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A `winui3` target writes `<slug>-<version>-setup.exe`, the composite of `crate::composite` with the
//! WinUI 3 shell where the web runner would be (D232). The shell is the folder `winui/tools/publish.ps1`
//! writes (or the `liminal-winui-shell-win-x64` artefact, unzipped): `LiminalSetup.exe`, `li_setup.dll` and
//! the Windows App SDK beside them. A build carries it as it is, deflated, with its subfolders:
//!
//! | In the pack | Is |
//! |---|---|
//! | `LiminalSetup.exe` (`RUN.EXE`) and the rest of the shell folder | the program and its runtime |
//! | `payload.lip` | the payload with the project bundled in it, as for every other renderer |
//! | `NOTICE.txt` | what Microsoft's code in the folder is, and under whose terms (D237) |
//! | `setup.ico` | the product's icon, which the shell shows in its title bar |
//!
//! The licence page's text gains Microsoft's distributable-code clause (D237): the licence file the product
//! names is read from the payload at run time, so the payload is carried with the clause appended to that file
//! (the project's own file is not touched). A product with no licence file has no licence page, so only
//! `NOTICE.txt` says it, and the build warns.
//!
//! `liminst build --winui-shell PATH`, `LIMINST_WINUI_SHELL` and Preferences > Runtimes name the folder; a
//! checkout's `winui/out/shell` is found too. With none, `setup-exe` is skipped with a note, as the web
//! runner's is. The shell is C# and builds on Windows only, so this crate never builds it.

use li_engine::bundle::PROJECT_DIR;
use li_pack::{Lip, LipBuilder};
use li_package::PackageError;
use li_retro::chooser::Runtime;

use crate::build::{BuildError, BuildRequest, BuiltArtefact};
use crate::composite::{self, Modern};
use crate::progress::{Cancel, Phase, Progress};
use crate::runtimes::{self, RuntimeHints, WINUI_SHELL_EXE};

fn other(m: impl Into<String>) -> BuildError {
	BuildError::Other(m.into())
}

/// The line the licence text carries when the clause has been added, so adding it twice is a no-op.
pub const CLAUSE_MARKER: &str = "Microsoft Windows App SDK and WinUI 3";

/// Microsoft's distributable-code clause for the licence page (owner decision 13, D237).
pub const LICENCE_CLAUSE: &str = "\n\n---\n\nThird-party components\n\nThis setup program includes the Microsoft Windows App SDK and WinUI 3, which are Microsoft's distributable code. Microsoft licenses that code to you under its own terms, not under the licence above; those terms and the notices for each component are in NOTICE.txt in the setup folder. Microsoft gives no warranty for its code and is not liable for any damage that comes from its use.\n";

/// `NOTICE.txt`: the same clause in full, for the setup folder and the install's `.liminal` folder.
pub fn notice(product: &str) -> String {
	format!(
		"Notices for {product} Setup\n\n\
		 This setup program draws its pages with WinUI 3 and carries the Microsoft Windows App SDK runtime that WinUI 3 needs.\n\n\
		 {CLAUSE_MARKER}\n\
		 - Microsoft Windows App SDK and WinUI 3 are Microsoft's distributable code.\n\
		 - Microsoft licenses that code to you under its own terms: the Microsoft Software License Terms that go with the Windows App SDK, and the MIT licence for the open-source parts. The files of the Windows App SDK (the folders and libraries beginning `Microsoft.`) keep the notices they came with.\n\
		 - That code is not part of {product}. {product}'s own licence is the one shown on the licence page, and it does not apply to Microsoft's code.\n\
		 - Microsoft gives no warranty for its code, and neither Microsoft nor its suppliers are liable for any damage that comes from its use.\n"
	)
}

/// The `.lip` with the clause appended to the licence file the product names. `Ok(None)` when the product names
/// no licence file or the payload does not carry it.
pub fn with_licence_clause(lip: &[u8], licence: &str) -> Result<Option<Vec<u8>>, BuildError> {
	let parsed = Lip::parse(lip).map_err(|e| other(e.to_string()))?;
	let path = format!("{PROJECT_DIR}/installer/{licence}");
	let Some(text) = parsed.read(&path) else {
		return Ok(None);
	};
	let mut builder = LipBuilder::new();
	for e in parsed.entries() {
		let mut data = parsed.read(&e.path).unwrap_or_default().to_vec();
		if e.path == path && !String::from_utf8_lossy(text).contains(CLAUSE_MARKER) {
			// The clause follows the licence's own line endings: a text file the Windows page shows.
			let crlf = text.windows(2).any(|w| w == b"\r\n");
			let clause = if crlf {
				LICENCE_CLAUSE.replace('\n', "\r\n")
			} else {
				LICENCE_CLAUSE.to_owned()
			};
			if !data.ends_with(b"\n") && !data.is_empty() {
				data.extend_from_slice(if crlf { b"\r\n" } else { b"\n" });
			}
			data.extend_from_slice(clause.as_bytes());
		}
		builder
			.add(&e.path, data, e.executable)
			.map_err(|e| other(e.to_string()))?;
	}
	Ok(Some(builder.build().map_err(|e| other(e.to_string()))?))
}

/// Writes the `winui3` target's outputs: `setup-exe`, the one-file setup.
pub fn build(
	req: &BuildRequest,
	outputs: &[String],
	progress: &dyn Progress,
	cancel: &Cancel,
) -> Result<Vec<BuiltArtefact>, BuildError> {
	let mut built = Vec::new();
	for name in outputs.iter().filter(|o| o.as_str() == "setup-exe") {
		cancel.check()?;
		progress.phase(Phase::Runtime, "WinUI 3 shell");
		let hints = RuntimeHints {
			named: req.winui_shell.clone(),
			search_from: RuntimeHints::from_environment(&req.project.root),
			allow_build: false,
			..RuntimeHints::default()
		};
		let shell = match runtimes::find_winui_shell(&hints) {
			Ok(shell) => shell,
			Err(BuildError::RuntimeMissing(why)) => {
				built.push(BuiltArtefact {
					kind: name.clone(),
					path: None,
					note: Some(format!("`{name}` needs the WinUI 3 shell: {why}; skipped")),
				});
				continue;
			}
			Err(e) => return Err(e),
		};
		let folder = runtimes::scan_winui_shell(&shell.path).map_err(other)?;
		progress.phase(Phase::Package, name);
		built.extend(one_file(req, &folder, progress, cancel)?);
	}
	Ok(built)
}

fn one_file(
	req: &BuildRequest,
	folder: &runtimes::ShellFolder,
	progress: &dyn Progress,
	cancel: &Cancel,
) -> Result<Vec<BuiltArtefact>, BuildError> {
	let product = &req.project.installer.product;
	let mut notes: Vec<BuiltArtefact> = Vec::new();
	let warn = |code: &str, text: String| BuiltArtefact {
		kind: "warning".to_owned(),
		path: None,
		note: Some(format!("{code}: {text}")),
	};

	progress.phase(Phase::Pack, "payload.lip");
	let mut lip = crate::build::lip_bytes(req)?;
	match product
		.licence
		.as_deref()
		.map(str::trim)
		.filter(|l| !l.is_empty())
	{
		Some(licence) => match with_licence_clause(&lip, licence)? {
			Some(changed) => lip = changed,
			None => notes.push(warn(
				"winui-licence-clause-missing",
				format!(
					"the licence file `{licence}` is not in the payload, so the licence page does not carry Microsoft's clause; NOTICE.txt does"
				),
			)),
		},
		None => notes.push(warn(
			"winui-licence-clause-missing",
			"the product names no licence file, so there is no licence page to carry Microsoft's clause; NOTICE.txt carries it".to_owned(),
		)),
	}

	cancel.check()?;
	let mut run: Option<Vec<u8>> = None;
	let mut files: Vec<(String, Vec<u8>)> = Vec::new();
	for (name, path) in &folder.files {
		let bytes = std::fs::read(path).map_err(|e| PackageError::io(path, e))?;
		if name == WINUI_SHELL_EXE {
			run = Some(bytes);
		} else {
			files.push((name.clone(), bytes));
		}
	}
	let run = run.ok_or_else(|| other("the WinUI 3 shell folder has no LiminalSetup.exe"))?;
	files.push(("payload.lip".to_owned(), lip));
	files.push(("NOTICE.txt".to_owned(), notice(&product.name).into_bytes()));
	if let Some(icon) = product
		.icon
		.as_deref()
		.map(str::trim)
		.filter(|i| !i.is_empty())
	{
		match std::fs::read(req.project.dir.join(icon)) {
			Ok(bytes) => files.push(("setup.ico".to_owned(), bytes)),
			Err(e) => notes.push(warn(
				"winui-icon-missing",
				format!("cannot read the product icon {icon}, so the window shows no icon: {e}"),
			)),
		}
	}
	let modern = Modern {
		run: (WINUI_SHELL_EXE, &run),
		files: files
			.iter()
			.map(|(n, b)| (n.as_str(), b.as_slice()))
			.collect(),
		runtime: Runtime::WinUi,
		deflate: true,
		label: "the WinUI 3 shell and the payload",
	};
	let mut built = composite::build_with(req, &modern, progress, cancel)?;
	built.extend(notes);
	Ok(built)
}

#[cfg(test)]
mod tests {
	use super::*;

	fn payload(licence: &[u8]) -> Vec<u8> {
		let mut b = LipBuilder::new();
		b.add("_project/installer/LICENCE.txt", licence.to_vec(), false)
			.unwrap();
		b.add("app.exe", b"x".to_vec(), true).unwrap();
		b.build().unwrap()
	}

	fn licence_of(lip: &[u8]) -> String {
		let lip = Lip::parse(lip).unwrap();
		String::from_utf8(lip.read("_project/installer/LICENCE.txt").unwrap().to_vec()).unwrap()
	}

	#[test]
	fn the_clause_is_appended_once_after_the_licence() {
		let once = with_licence_clause(&payload(b"MIT\n"), "LICENCE.txt")
			.unwrap()
			.unwrap();
		let text = licence_of(&once);
		assert!(
			text.starts_with("MIT\n") && text.contains(CLAUSE_MARKER),
			"{text}"
		);
		let twice = with_licence_clause(&once, "LICENCE.txt").unwrap().unwrap();
		assert_eq!(licence_of(&twice), text, "a second pass adds nothing");
		let lip = Lip::parse(&twice).unwrap();
		assert_eq!(lip.read("app.exe"), Some(&b"x"[..]));
		assert!(
			lip.entries()
				.iter()
				.any(|e| e.path == "app.exe" && e.executable)
		);
	}

	#[test]
	fn a_windows_licence_keeps_its_line_endings() {
		let out = with_licence_clause(&payload(b"MIT\r\nline"), "LICENCE.txt")
			.unwrap()
			.unwrap();
		let text = licence_of(&out);
		assert!(!text.replace("\r\n", "").contains('\n'), "{text:?}");
		assert!(text.contains(CLAUSE_MARKER));
	}

	#[test]
	fn a_licence_the_payload_lacks_is_none() {
		assert!(
			with_licence_clause(&payload(b"x"), "OTHER.txt")
				.unwrap()
				.is_none()
		);
	}

	#[test]
	fn the_notice_names_the_product_and_microsofts_code() {
		let n = notice("Quill");
		assert!(n.contains("Quill") && n.contains(CLAUSE_MARKER) && n.contains("distributable"));
	}
}
