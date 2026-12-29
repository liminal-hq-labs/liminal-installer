// `build_target`: the partial folder, cancel at each phase, the report, and the catalogue against the build.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use li_build::catalogue::{outputs_for, target_catalogue};
use li_build::{
	BuildError, BuildRequest, Builder, BuiltArtefact, Cancel, NativeBuilder, NoProgress, Phase,
	Progress, Project, RuntimeHints, build_target,
};

fn example(name: &str) -> PathBuf {
	Path::new(env!("CARGO_MANIFEST_DIR"))
		.join("../../examples")
		.join(name)
}

fn request<'a>(project: &'a Project, target_id: &str, out: &Path) -> BuildRequest<'a> {
	BuildRequest {
		project,
		target: project.target(target_id).unwrap(),
		version: "1.0.0".into(),
		out_dir: out.to_owned(),
		outputs: vec![],
		engine: None,
		dos_runtime: None,
		web_runner: None,
		build_web_runner: false,
		winui_shell: None,
		canvas_runner: None,
		canvas_host_runner: None,
		win32_runtime: None,
		win16_runtime: None,
		allow_runtime_build: false,
	}
}

/// Writes a file, then reports each phase, setting the token after the phase named by `cancel_after`.
struct Fake {
	cancel_after: Option<Phase>,
}

const PHASES: [Phase; 4] = [Phase::Compile, Phase::Runtime, Phase::Write, Phase::Package];

impl Builder for Fake {
	fn build(
		&self,
		req: &BuildRequest,
		progress: &dyn Progress,
		cancel: &Cancel,
	) -> Result<Vec<BuiltArtefact>, BuildError> {
		let file = req.out_dir.join("new.txt");
		for phase in PHASES {
			cancel.check()?;
			progress.phase(phase, "x");
			std::fs::write(&file, b"new").unwrap();
			if self.cancel_after == Some(phase) {
				cancel.cancel();
			}
		}
		Ok(vec![BuiltArtefact {
			kind: "text".into(),
			path: Some(file),
			note: Some(format!("wrote it under {}", req.out_dir.display())),
		}])
	}
}

fn entries(dir: &Path) -> Vec<String> {
	let mut names: Vec<String> = std::fs::read_dir(dir)
		.unwrap()
		.map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
		.collect();
	names.sort();
	names
}

#[test]
fn cancel_at_each_phase_leaves_the_last_good_outputs() {
	let project = Project::load(&example("neutral")).unwrap();
	for phase in PHASES {
		let tmp = tempfile::tempdir().unwrap();
		std::fs::write(tmp.path().join("old.txt"), b"old").unwrap();
		std::fs::write(tmp.path().join("new.txt"), b"last good").unwrap();
		let req = request(&project, "linux-x86_64", tmp.path());
		let got = build_target(
			&Fake {
				cancel_after: Some(phase),
			},
			&req,
			&NoProgress,
			&Cancel::new(),
		);
		assert!(matches!(got, Err(BuildError::Cancelled)), "{phase:?}");
		assert_eq!(entries(tmp.path()), ["new.txt", "old.txt"], "{phase:?}");
		assert_eq!(
			std::fs::read(tmp.path().join("new.txt")).unwrap(),
			b"last good"
		);
	}
}

#[test]
fn a_token_set_before_the_build_stops_it_at_once() {
	let project = Project::load(&example("neutral")).unwrap();
	let tmp = tempfile::tempdir().unwrap();
	let cancel = Cancel::new();
	cancel.cancel();
	let req = request(&project, "linux-x86_64", tmp.path());
	let got = build_target(&Fake { cancel_after: None }, &req, &NoProgress, &cancel);
	assert!(matches!(got, Err(BuildError::Cancelled)));
	assert!(entries(tmp.path()).is_empty());
}

#[test]
fn a_finished_build_moves_into_place_and_reports_it() {
	let project = Project::load(&example("neutral")).unwrap();
	let tmp = tempfile::tempdir().unwrap();
	std::fs::write(tmp.path().join("old.txt"), b"old").unwrap();
	std::fs::write(tmp.path().join("new.txt"), b"stale").unwrap();
	let req = request(&project, "linux-x86_64", tmp.path());
	let report = build_target(
		&Fake { cancel_after: None },
		&req,
		&NoProgress,
		&Cancel::new(),
	)
	.unwrap();
	assert_eq!(entries(tmp.path()), ["new.txt", "old.txt"]);
	assert_eq!(std::fs::read(tmp.path().join("new.txt")).unwrap(), b"new");
	let a = &report.artefacts[0];
	assert_eq!(
		a.path.as_deref(),
		Some(tmp.path().join("new.txt").to_str().unwrap())
	);
	assert_eq!(a.bytes, Some(3));
	assert_eq!(a.sha256.as_deref().map(str::len), Some(64));
	// A note that names the partial folder names the final one.
	let note = a.note.as_deref().unwrap();
	assert!(!note.contains(".partial"), "{note}");
	assert_eq!(report.target, "linux-x86_64:canvas");
}

struct Phases(Mutex<Vec<Phase>>);

impl Progress for Phases {
	fn phase(&self, phase: Phase, _item: &str) {
		self.0.lock().unwrap().push(phase);
	}
}

#[test]
fn a_native_build_reports_its_stages() {
	let project = Project::load(&example("neutral")).unwrap();
	let tmp = tempfile::tempdir().unwrap();
	let mut req = request(&project, "linux-x86_64", tmp.path());
	req.outputs = vec!["lip".into()];
	let seen = Phases(Mutex::new(vec![]));
	let report = build_target(&NativeBuilder, &req, &seen, &Cancel::new()).unwrap();
	assert_eq!(report.artefacts.len(), 1);
	assert!(seen.0.lock().unwrap().contains(&Phase::Package));
}

#[test]
fn the_catalogue_and_the_build_agree_on_every_name() {
	let project = Project::load(&example("neutral")).unwrap();
	for kind in target_catalogue() {
		for renderer in &kind.renderers {
			let target = li_model::Target {
				id: kind.id.clone(),
				renderer: renderer.clone(),
				theme: None,
				outputs: vec![],
				win32: None,
				window: None,
				fallback: None,
			};
			let names: Vec<String> = outputs_for(&target).into_iter().map(|o| o.name).collect();
			if !matches!(renderer.as_str(), "canvas" | "tui") || kind.family == "dos" {
				continue;
			}
			// Build against the project's own `linux-x86_64` target, but with this id's names, less the
			// Windows canvas setups, which only a Windows `canvas` target writes and which need its runner
			// (`li-cli/tests/canvas.rs` builds them).
			let tmp = tempfile::tempdir().unwrap();
			let mut req = request(&project, "linux-x86_64", tmp.path());
			req.outputs = names
				.iter()
				.filter(|n| {
					!(li_build::canvas::is_windows_canvas(&target)
						&& li_build::canvas::is_setup_output(n))
				})
				.cloned()
				.collect();
			let built = NativeBuilder
				.build(&req, &NoProgress, &Cancel::new())
				.unwrap();
			for b in built {
				let note = b.note.unwrap_or_default();
				assert!(
					!note.contains("is not available yet"),
					"{} {renderer}: {} is offered but the build skips it",
					kind.id,
					b.kind
				);
			}
		}
	}
	let tmp = tempfile::tempdir().unwrap();
	let mut req = request(&project, "linux-x86_64", tmp.path());
	req.outputs = vec!["setup-exe".into()];
	let built = NativeBuilder
		.build(&req, &NoProgress, &Cancel::new())
		.unwrap();
	assert!(
		built[0]
			.note
			.as_deref()
			.unwrap()
			.contains("is not available yet")
	);
}

#[test]
fn a_missing_runtime_without_permission_names_the_ways_and_runs_nothing() {
	if std::env::var_os("LIMINST_DOS_RUNTIME").is_some() {
		return;
	}
	let project = Project::load(&example("lt-fizz")).unwrap();
	let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
	if repo.join("dos/dist/SETUP.EXE").is_file() {
		return;
	}
	let tmp = tempfile::tempdir().unwrap();
	let req = request(&project, "dos-x86", tmp.path());
	let got = NativeBuilder.build(&req, &NoProgress, &Cancel::new());
	let text = match got {
		Err(BuildError::RuntimeMissing(m)) => m,
		other => panic!("expected a missing runtime, got {other:?}"),
	};
	assert!(
		text.contains("dos/build.sh")
			&& text.contains("--dos-runtime")
			&& text.contains("LIMINST_DOS_RUNTIME"),
		"{text}"
	);
	assert!(!repo.join("dos/dist/SETUP.EXE").exists(), "build.sh ran");
}

#[test]
fn hints_walk_up_from_the_folders_named() {
	let hints = RuntimeHints {
		search_from: RuntimeHints::from_environment(Path::new("/nowhere")),
		..RuntimeHints::default()
	};
	assert!(hints.search_from.len() >= 2);
}

/// The `.lip` a build writes for `target_id`, read back.
fn built_lip(project: &Project, target_id: &str) -> li_engine::LipPayload {
	let tmp = tempfile::tempdir().unwrap();
	let mut req = request(project, target_id, tmp.path());
	req.outputs = vec!["lip".into()];
	let report = build_target(&NativeBuilder, &req, &NoProgress, &Cancel::new()).unwrap();
	let path = report.artefacts[0].path.clone().unwrap();
	li_engine::LipPayload::from_bytes(&std::fs::read(path).unwrap()).unwrap()
}

#[test]
fn a_windows_lip_carries_the_product_icon_when_the_main_program_has_none() {
	use li_engine::Payload;
	// Lt. Fizz's FIZZ.EXE is a stub with no icon, and the product names no icon of its own.
	let project = Project::load(&example("lt-fizz")).unwrap();
	let windows = built_lip(&project, "windows-x86_64");
	assert_eq!(
		windows.read(li_engine::bundle::ICON_FILE).unwrap(),
		li_build::identity::DEFAULT_SETUP_ICON
	);
	let linux = built_lip(&project, "linux-x86_64");
	assert!(linux.size(li_engine::bundle::ICON_FILE).is_none());
}
