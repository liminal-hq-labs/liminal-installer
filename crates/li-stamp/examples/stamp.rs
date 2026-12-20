// Stamps a PE setup program by hand: for evidence runs and timing, not the build (li-build does that).
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! usage: `cargo run --release -p li-stamp --example stamp -- IN.EXE OUT.EXE SETUP.ICO UNINST.ICO
//! NAME PUBLISHER VERSION`
//!
//! Group 1 is the whole setup icon, group 2 the uninstall icon at 16 and 32 pixels; the fixed
//! version is the first four numbers of VERSION. Prints the sizes and the median time of 200
//! stamps.

use std::process::ExitCode;
use std::time::Instant;

use li_stamp::{
	ExeIdentity, ExecutionLevel, FixedVersion, IconSet, Look, Stamp, manifest_with_look, pe,
};

fn fixed(version: &str) -> FixedVersion {
	let mut parts = [0u16; 4];
	let numbers = version
		.split(|c: char| !c.is_ascii_digit())
		.filter(|s| !s.is_empty())
		.take(4);
	for (slot, n) in parts.iter_mut().zip(numbers) {
		*slot = n.parse::<u32>().map_or(u16::MAX, |v| v.min(65535) as u16);
	}
	FixedVersion(parts)
}

fn main() -> ExitCode {
	let args: Vec<String> = std::env::args().skip(1).collect();
	let (args, look) = match args.as_slice() {
		[rest @ .., look] if look.starts_with("--look=") => (
			rest.to_vec(),
			look.trim_start_matches("--look=").to_string(),
		),
		all => (all.to_vec(), String::new()),
	};
	let [input, output, setup, uninstall, name, publisher, version] = args.as_slice() else {
		eprintln!(
			"usage: stamp IN.EXE OUT.EXE SETUP.ICO UNINST.ICO NAME PUBLISHER VERSION [--look=styles,dpi]"
		);
		return ExitCode::from(2);
	};
	let run = || -> Result<(), Box<dyn std::error::Error>> {
		let exe = std::fs::read(input)?;
		let stamp = Stamp {
			identity: Some(ExeIdentity {
				company_name: publisher.clone(),
				file_description: format!("{name} Setup"),
				file_version: version.clone(),
				internal_name: "SETUP".into(),
				legal_copyright: format!("© {publisher}"),
				original_filename: "SETUP.EXE".into(),
				product_name: name.clone(),
				product_version: version.clone(),
				comments: "Made with Liminal Installer".into(),
				fixed_file_version: fixed(version),
				fixed_product_version: fixed(version),
			}),
			setup_icon: Some(IconSet::parse(&std::fs::read(setup)?)?),
			uninstall_icon: Some(IconSet::parse(&std::fs::read(uninstall)?)?.only_sizes(&[16, 32])),
			manifest: Some(ExecutionLevel::RequireAdministrator),
		};
		let mut stamp = stamp;
		let look = Look {
			visual_styles: look.contains("styles"),
			dpi_aware: look.contains("dpi"),
		};
		let mut resources = stamp.resources()?;
		resources.insert(
			li_stamp::rsrc::RT_MANIFEST,
			1,
			li_stamp::rsrc::LANG_EN_US,
			manifest_with_look(ExecutionLevel::AsInvoker, look),
		);
		stamp.manifest = None;
		let out = pe::stamp_resources(&exe, &resources)?;
		let mut times: Vec<f64> = (0..200)
			.map(|_| {
				let t = Instant::now();
				let s = pe::stamp(&exe, &stamp).map(|s| s.bytes.len());
				let elapsed = t.elapsed().as_secs_f64() * 1000.0;
				assert!(s.is_ok());
				elapsed
			})
			.collect();
		times.sort_by(f64::total_cmp);
		std::fs::write(output, &out.bytes)?;
		println!(
			"{input}: {} -> {} bytes; .rsrc {} bytes ({} in the file) at RVA {:#x}; {}; median {:.3} ms",
			exe.len(),
			out.bytes.len(),
			out.rsrc_len,
			out.rsrc_raw_len,
			out.rsrc_rva,
			if out.replaced { "replaced" } else { "appended" },
			times[times.len() / 2]
		);
		Ok(())
	};
	match run() {
		Ok(()) => ExitCode::SUCCESS,
		Err(e) => {
			eprintln!("stamp: {e}");
			ExitCode::FAILURE
		}
	}
}
