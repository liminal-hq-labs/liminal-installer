// What a Windows 95 install shows of the product: the Add/Remove Programs values, the Start menu items for the uninstaller and the readme, and the format 8 metadata list.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A hand-built format 8 project installed on the host simulator, which behaves as a Windows 95
//! machine.

use std::path::Path;

use li_lpk::writer::{FileSpec, Options, pack};
use li_retro::install::{RECEIPT, Receipt, install, uninstall};
use li_retro::model::*;
use li_retro::pack::Pack;
use li_retro::sim::HostPlatform;
use li_retro::ui::Values;

const DIR: &str = "C:\\APP";
const PROGRAMS: &str = "C:\\WINDOWS\\Start Menu\\Programs\\Tool";

fn project(format: u16, metadata: Vec<(u8, String)>, readme_op: bool) -> (Project, Vec<u8>) {
	let files = [
		("README.TXT", vec![b'r'; 100]),
		("TOOL.EXE", vec![b't'; 2500]),
	];
	let entries = files
		.iter()
		.enumerate()
		.map(|(i, (dest, data))| FileEntry {
			component: 0,
			dest: dest.to_string(),
			stored: format!("F{:07X}", i + 1),
			size: data.len() as u32,
			crc: li_lpk::crc32(data),
		})
		.collect::<Vec<_>>();
	let mut ops = vec![Op::Shortcut {
		name: "Tool".into(),
		target: "TOOL.EXE".into(),
		batch: String::new(),
	}];
	if readme_op {
		ops.push(Op::Shortcut {
			name: "Read me".into(),
			target: "README.TXT".into(),
			batch: String::new(),
		});
	}
	let project = Project {
		format,
		id: "tool".into(),
		name: "Tool".into(),
		publisher: "P".into(),
		version: "1".into(),
		target: "windows-x86:win32-classic".into(),
		default_dir: DIR.into(),
		theme: Theme::default(),
		strings: vec![],
		components: vec![Component {
			id: "core".into(),
			name: "Core".into(),
			required: true,
			default: true,
		}],
		flows: vec![],
		screens: vec![],
		owners: vec![NO_OWNER; ops.len()],
		side: vec![],
		metadata,
		ops,
		files: entries.clone(),
	};
	let mut specs: Vec<FileSpec> = entries
		.iter()
		.zip(&files)
		.map(|(e, (_, data))| FileSpec::new(e.stored.as_str(), data.clone()))
		.collect();
	specs.push(FileSpec::new(
		li_retro::pack::PROJECT_FILE,
		project.encode().unwrap(),
	));
	let packed = pack(&specs, &Options::default()).unwrap();
	(project, packed.volumes.into_iter().next().unwrap())
}

fn machine(root: &Path, data: Vec<u8>) -> HostPlatform {
	let mut p = HostPlatform::new(root, data);
	p.native = true;
	p.with_windows();
	p
}

fn run_install(p: &mut HostPlatform, project: &Project) {
	let mut pk = Pack::open(p).unwrap();
	install(
		p,
		project,
		&mut pk,
		DIR,
		&[],
		&Values::default(),
		&mut |_, _| true,
	)
	.unwrap();
}

fn full_metadata() -> Vec<(u8, String)> {
	vec![
		(META_HOMEPAGE, "https://example.org".into()),
		(META_SUPPORT, "https://example.org/help".into()),
		(META_README, "README.TXT".into()),
	]
}

#[test]
fn add_or_remove_programs_gets_the_icon_size_date_links_and_no_buttons() {
	let root = tempfile::tempdir().unwrap();
	let (project, data) = project(FORMAT, full_metadata(), true);
	project.validate().unwrap();
	let mut p = machine(root.path(), data);
	run_install(&mut p, &project);

	let text = &p.registry["tool"];
	let get = |k: &str| text.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
	// The first Start menu item that starts a program names the icon.
	assert_eq!(get("DisplayIcon"), Some("C:\\APP\\TOOL.EXE,0"));
	assert_eq!(get("InstallDate"), Some("20261219"));
	assert_eq!(get("URLInfoAbout"), Some("https://example.org"));
	assert_eq!(get("HelpLink"), Some("https://example.org/help"));
	assert_eq!(get("Readme"), Some("C:\\APP\\README.TXT"));
	assert_eq!(get("DisplayName"), Some("Tool"));
	// Numbers are typed: 2600 bytes is 3 KiB, rounded up.
	let numbers = &p.registry_numbers["tool"];
	let number = |k: &str| numbers.iter().find(|(n, _)| n == k).map(|(_, v)| *v);
	assert_eq!(number("EstimatedSize"), Some(3));
	assert_eq!(number("NoModify"), Some(1));
	assert_eq!(number("NoRepair"), Some(1));
	assert!(get("EstimatedSize").is_none(), "a number is not also text");

	uninstall(&mut p, DIR, &mut |_, _| true).unwrap();
	assert!(!p.registry.contains_key("tool"));
	assert!(!p.registry_numbers.contains_key("tool"));
}

#[test]
fn a_named_icon_replaces_a_main_program_that_has_none() {
	// The build names the setup program's product icon when the main program has no icon (D282).
	let root = tempfile::tempdir().unwrap();
	let mut metadata = full_metadata();
	metadata.push((META_ICON, "UNINST.EXE,0".into()));
	let (project, data) = project(FORMAT, metadata, true);
	let mut p = machine(root.path(), data);
	run_install(&mut p, &project);
	let text = &p.registry["tool"];
	let get = |k: &str| text.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
	assert_eq!(get("DisplayIcon"), Some("C:\\APP\\UNINST.EXE,0"));
}

#[test]
fn a_product_with_no_links_or_program_shows_the_uninstallers_icon_and_writes_no_links() {
	let root = tempfile::tempdir().unwrap();
	let (mut project, data) = project(FORMAT, vec![], false);
	project.ops.clear();
	project.owners.clear();
	let mut p = machine(root.path(), data);
	run_install(&mut p, &project);
	let text = &p.registry["tool"];
	let get = |k: &str| text.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
	assert_eq!(get("DisplayIcon"), Some("C:\\APP\\UNINST.EXE,1"));
	for absent in ["URLInfoAbout", "HelpLink", "Readme"] {
		assert!(get(absent).is_none(), "{absent}");
	}
}

#[test]
fn the_start_menu_folder_gets_the_uninstaller_and_the_readme_and_the_receipt_lists_them() {
	let root = tempfile::tempdir().unwrap();
	let (project, data) = project(FORMAT, full_metadata(), true);
	let mut p = machine(root.path(), data);
	run_install(&mut p, &project);

	let remove =
		std::fs::read_to_string(p.host(&format!("{PROGRAMS}\\Uninstall Tool.lnk"))).unwrap();
	assert!(
		remove.contains("target=C:\\APP\\UNINST.EXE\r\narguments=/U \"C:\\APP\"\r\n"),
		"{remove}"
	);
	assert!(
		remove.contains("description=Remove Tool from this computer\r\n"),
		"{remove}"
	);
	assert!(
		remove.contains("icon=C:\\APP\\UNINST.EXE,1\r\n"),
		"{remove}"
	);
	let read = std::fs::read_to_string(p.host(&format!("{PROGRAMS}\\Read me.lnk"))).unwrap();
	assert!(read.contains("target=C:\\APP\\README.TXT\r\n"), "{read}");

	let text = std::fs::read_to_string(p.host(&format!("{DIR}\\{RECEIPT}"))).unwrap();
	for name in ["Tool.lnk", "Read me.lnk", "Uninstall Tool.lnk"] {
		assert!(
			text.contains(&format!("\r\nS {PROGRAMS}\\{name}\r\n")),
			"{name}: {text}"
		);
	}
	assert_eq!(Receipt::parse(&text).unwrap().shortcuts.len(), 3);

	uninstall(&mut p, DIR, &mut |_, _| true).unwrap();
	assert!(!p.host(&format!("{PROGRAMS}\\Uninstall Tool.lnk")).exists());
	assert!(!p.host(&format!("{PROGRAMS}\\Read me.lnk")).exists());
	assert!(
		!p.host(PROGRAMS).exists(),
		"the folder the install made goes"
	);
	// Only the folders the simulator makes for the machine remain.
	assert!(
		p.tree().iter().all(|t| t.starts_with("WINDOWS")),
		"{:?}",
		p.tree()
	);
}

#[test]
fn a_project_with_no_readme_has_no_read_me_item() {
	let root = tempfile::tempdir().unwrap();
	let (project, data) = project(FORMAT, vec![], false);
	let mut p = machine(root.path(), data);
	run_install(&mut p, &project);
	assert!(!p.host(&format!("{PROGRAMS}\\Read me.lnk")).exists());
	assert!(p.host(&format!("{PROGRAMS}\\Uninstall Tool.lnk")).exists());
}

#[test]
fn format_8_round_trips_and_an_unknown_metadata_key_is_read_and_left_alone() {
	let mut meta = full_metadata();
	meta.push((99, "from a newer compiler".into()));
	let (project, _) = project(FORMAT, meta, true);
	let bytes = project.encode().unwrap();
	let back = Project::decode(&bytes).unwrap();
	assert_eq!(back, project);
	assert_eq!(back.meta(META_HOMEPAGE), Some("https://example.org"));
	assert_eq!(back.meta(99), Some("from a newer compiler"));
	assert_eq!(back.meta(42), None);
	// The two decoders agree.
	let by_serde: Project = postcard::from_bytes(&bytes).unwrap();
	assert_eq!(by_serde, back);
	// A cut or padded one is refused.
	assert!(Project::decode(&bytes[..bytes.len() - 1]).is_err());
	let mut more = bytes.clone();
	more.push(0);
	assert!(Project::decode(&more).is_err());
}

#[test]
fn a_format_8_project_with_no_picture_and_no_metadata_writes_two_zero_lengths() {
	let (mut project, _) = project(FORMAT, vec![], false);
	let bytes = project.encode().unwrap();
	assert_eq!(&bytes[bytes.len() - 2..], [0, 0]);
	assert_eq!(Project::decode(&bytes).unwrap(), project);
	project.format = FORMAT_SIDE;
	let seven = project.encode().unwrap();
	assert_eq!(
		seven.len(),
		bytes.len() - 2,
		"format 7 writes no empty picture"
	);
	assert_eq!(Project::decode(&seven).unwrap(), project);
}

#[test]
fn a_format_7_project_still_decodes_with_its_picture_and_no_metadata() {
	// A 2 by 1 bitmap, the smallest thing the picture check accepts.
	let mut bmp = b"BM".to_vec();
	let bits = 14 + 40 + 8;
	bmp.extend_from_slice(&((bits + 4) as u32).to_le_bytes());
	bmp.extend_from_slice(&[0; 4]);
	bmp.extend_from_slice(&(bits as u32).to_le_bytes());
	for v in [40u32, 2, 1] {
		bmp.extend_from_slice(&v.to_le_bytes());
	}
	bmp.extend_from_slice(&1u16.to_le_bytes());
	bmp.extend_from_slice(&8u16.to_le_bytes());
	bmp.extend_from_slice(&[0; 4]);
	bmp.extend_from_slice(&4u32.to_le_bytes());
	bmp.extend_from_slice(&[0; 8]);
	bmp.extend_from_slice(&2u32.to_le_bytes());
	bmp.extend_from_slice(&0u32.to_le_bytes());
	bmp.extend_from_slice(&[0x10, 0x20, 0x30, 0, 0xc0, 0xb0, 0xa0, 0]);
	bmp.extend_from_slice(&[0, 1, 0, 0]);
	let (mut project, _) = project(FORMAT_SIDE, vec![], false);
	project.side = bmp;
	let bytes = project.encode().unwrap();
	let back = Project::decode(&bytes).unwrap();
	assert_eq!(back.format, FORMAT_SIDE);
	assert_eq!(back.side, project.side);
	assert!(back.metadata.is_empty());
	// A format 7 project that holds metadata is not one.
	project.metadata = full_metadata();
	assert!(project.validate().is_err());
}

#[test]
fn a_format_6_project_still_decodes() {
	let (project, _) = project(FORMAT_LINKS, vec![], false);
	let back = Project::decode(&project.encode().unwrap()).unwrap();
	assert_eq!(back, project);
	assert!(back.side.is_empty() && back.metadata.is_empty());
}
