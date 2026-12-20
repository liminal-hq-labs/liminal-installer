// The product's `readme` becomes a "Read me" shortcut owned by the component that installs the file, and the format 8 metadata list.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! Lt. Fizz has no readme file, so its unticked `bonus` component stands in: the level file it
//! installs is named as the `readme`. What matters is whose operation the shortcut is.

use std::path::{Path, PathBuf};

use li_engine::Project;
use li_retro::app;
use li_retro::install::RECEIPT;
use li_retro::model::{self, Op};
use li_retro::sim::{GuiOp, HostPlatform, ScriptGui};

fn fizz(readme: Option<&str>) -> Project {
	let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/lt-fizz");
	let mut p = Project::load(&dir).expect("load lt-fizz");
	let product = &mut p.installer.product;
	product.readme = readme.map(str::to_owned);
	product.homepage = Some("https://example.org/fizz".into());
	product.support = Some("https://example.org/fizz/help".into());
	p
}

fn read_me(project: &model::Project) -> Option<(usize, &Op)> {
	project
		.ops
		.iter()
		.enumerate()
		.find(|(_, o)| matches!(o, Op::Shortcut { name, .. } if name == "Read me"))
}

const README: &str = "{install}/BONUS/BONUS1.LVL";

#[test]
fn the_win32_compile_adds_a_read_me_owned_by_the_component_that_installs_the_file() {
	let c = li_retro_build::compile_win32(&fizz(Some(README)), "windows-x86", "1.0.0").unwrap();
	let (at, op) = read_me(&c.project).expect("a Read me operation");
	assert_eq!(
		op,
		&Op::Shortcut {
			name: "Read me".into(),
			target: "BONUS\\BONUS1.LVL".into(),
			batch: String::new(),
		}
	);
	let bonus = c
		.project
		.components
		.iter()
		.position(|c| c.id == "bonus")
		.unwrap();
	assert_eq!(usize::from(c.project.owners[at]), bonus);
	// The format 8 list says the same, and round-trips.
	assert_eq!(c.project.format, model::FORMAT);
	assert_eq!(
		c.project.meta(model::META_HOMEPAGE),
		Some("https://example.org/fizz")
	);
	assert_eq!(
		c.project.meta(model::META_SUPPORT),
		Some("https://example.org/fizz/help")
	);
	assert_eq!(
		c.project.meta(model::META_README),
		Some("BONUS\\BONUS1.LVL")
	);
	let bytes = c.project.encode().unwrap();
	assert_eq!(model::Project::decode(&bytes).unwrap(), c.project);
}

#[test]
fn an_unticked_owner_means_no_shortcut_and_a_ticked_one_makes_it() {
	let c = li_retro_build::compile_win32(&fizz(Some(README)), "windows-x86", "1.0.0").unwrap();
	let run = |ticks: &[&str]| {
		let tmp = tempfile::tempdir().unwrap();
		std::fs::create_dir_all(tmp.path().join("Program Files")).unwrap();
		let mut p = HostPlatform::new(tmp.path(), c.lpk().unwrap());
		p.native = true;
		let mut g = ScriptGui::new();
		g.on(
			"licence",
			vec![GuiOp::Choose("licence.accepted".into(), "yes".into())],
		);
		g.on(
			"components",
			ticks.iter().map(|t| GuiOp::Toggle((*t).into())).collect(),
		);
		p.gui = Some(g);
		assert_eq!(app::run(&mut p, ""), 0);
		let receipt = p.tree().into_iter().find(|t| t.ends_with(RECEIPT)).unwrap();
		let lir = std::fs::read_to_string(p.host(&receipt)).unwrap();
		(lir.contains("Read me.lnk"), lir.contains("Uninstall "))
	};
	assert_eq!(run(&[]), (false, true));
	assert_eq!(run(&["bonus"]), (true, true));
}

#[test]
fn windows_3_1_gets_the_item_and_dos_does_not() {
	let c = li_retro_build::compile_win16(&fizz(Some(README)), "win16-x86", "1.0.0").unwrap();
	let (_, op) = read_me(&c.project).expect("a Read me operation");
	assert!(
		matches!(op, Op::Shortcut { target, batch, .. } if target == "BONUS\\BONUS1.LVL" && batch.ends_with(".BAT"))
	);
	// Windows 3.1 and DOS keep format 5, and the project carries no metadata the format cannot hold.
	assert_eq!(c.project.format, model::FORMAT_BASE);
	assert!(c.project.metadata.is_empty());
	let d = li_retro_build::compile(&fizz(Some(README)), "dos-x86", "1.0.0").unwrap();
	assert!(read_me(&d.project).is_none());
	assert_eq!(d.project.format, model::FORMAT_BASE);
}

#[test]
fn no_readme_means_no_operation_and_a_readme_no_component_installs_says_so() {
	let c = li_retro_build::compile_win32(&fizz(None), "windows-x86", "1.0.0").unwrap();
	assert!(read_me(&c.project).is_none());
	assert!(c.project.meta(model::META_README).is_none());
	assert!(c.warnings.iter().all(|w| !w.contains("readme")));

	let c =
		li_retro_build::compile_win32(&fizz(Some("{install}/NOPE.TXT")), "windows-x86", "1.0.0")
			.unwrap();
	assert!(read_me(&c.project).is_none());
	assert!(
		c.warnings
			.iter()
			.any(|w| w.contains("`readme` names a file")),
		"{:?}",
		c.warnings
	);
}

#[test]
fn a_windows_shortcut_to_a_program_named_without_its_extension_gets_the_extension() {
	let dir: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/planboard");
	let planboard = Project::load(&dir).expect("load planboard");
	let c = li_retro_build::compile_win32(&planboard, "windows-x86", "1.0.0").unwrap();
	let target = c.project.ops.iter().find_map(|o| match o {
		Op::Shortcut { name, target, .. } if name == "Planboard" => Some(target.as_str()),
		_ => None,
	});
	assert_eq!(target, Some("planboard.exe"));
}

fn with_look(look: Option<li_model::Look>, accent: li_model::Accent) -> model::Project {
	let mut project = fizz(None);
	let target = project
		.installer
		.targets
		.iter_mut()
		.find(|t| t.id == "windows-x86")
		.unwrap();
	target.win32 = look.map(|look| li_model::Win32Options { look, accent });
	li_retro_build::compile_win32(&project, "windows-x86", "1.0.0")
		.unwrap()
		.project
}

#[test]
fn the_look_is_in_the_metadata_only_when_it_is_not_classic() {
	use li_model::{Accent, Look};
	// No table, or `classic`: the bytes are what they always were.
	let plain = with_look(None, Accent::System);
	assert_eq!(plain.meta(model::META_LOOK), None);
	assert_eq!(plain.meta(model::META_ACCENT), None);
	let classic = with_look(Some(Look::Classic), Accent::Theme);
	assert_eq!(classic.encode().unwrap(), plain.encode().unwrap());
	// `auto` and `modern` write keys 4 and 5, and they round-trip.
	let auto = with_look(Some(Look::Auto), Accent::System);
	assert_eq!(auto.meta(model::META_LOOK), Some("auto"));
	assert_eq!(auto.meta(model::META_ACCENT), Some("system"));
	let modern = with_look(Some(Look::Modern), Accent::Theme);
	assert_eq!(modern.meta(model::META_LOOK), Some("modern"));
	assert_eq!(modern.meta(model::META_ACCENT), Some("theme"));
	let bytes = modern.encode().unwrap();
	assert_eq!(model::Project::decode(&bytes).unwrap(), modern);
}
