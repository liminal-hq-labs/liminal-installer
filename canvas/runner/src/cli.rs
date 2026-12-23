// The command line: the web runner's, with the switches that make pictures.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::ffi::OsString;
use std::path::PathBuf;

use clap::{CommandFactory, FromArgMatches, Parser, ValueEnum};
use li_canvas_view::Scheme;

/// Light or dark, forced.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum Theme {
	Light,
	Dark,
}

impl Theme {
	/// Lintel's name for it.
	pub fn scheme(self) -> Scheme {
		match self {
			Theme::Light => Scheme::Light,
			Theme::Dark => Scheme::Dark,
		}
	}
}

/// `liminal-canvas`: the commands and options of `liminal-runner`, and its own.
#[derive(Debug, Parser)]
pub struct CanvasCli {
	#[command(flatten)]
	pub web: li_render_web::cli::RunnerCli,
	/// Draw light or dark whatever the system says
	#[arg(long, value_enum, global = true)]
	pub theme: Option<Theme>,
	/// The scale of a picture made with `--shot`, such as 2
	#[arg(long, value_name = "N", global = true, default_value_t = 1.0, value_parser = scale)]
	pub scale: f64,
	/// Draw the page of this step to `--out` and stop, with no window. Every page before it is
	/// answered from `--answer`; a step after the commit installs first
	#[arg(long, value_name = "STEP", global = true, requires = "out")]
	pub shot: Option<String>,
	/// Check that a window could open here, and nothing else: exit 0, or 4. The Linux `.run` asks
	/// this before it starts a run it might have to hand to the terminal engine
	#[arg(long, global = true, hide = true)]
	pub probe: bool,
	/// The PNG `--shot` writes
	#[arg(long, value_name = "FILE", global = true, requires = "shot")]
	pub out: Option<PathBuf>,
}

fn scale(value: &str) -> Result<f64, String> {
	match value.parse::<f64>() {
		Ok(n) if (0.5..=4.0).contains(&n) => Ok(n),
		_ => Err("a number from 0.5 to 4".into()),
	}
}

/// Reads a command line. With no lifecycle command, `install` is the command, so double-clicking the
/// program next to its `payload.lip` installs.
pub fn parse<I, T>(args: I) -> Result<CanvasCli, clap::Error>
where
	I: IntoIterator<Item = T>,
	T: Into<OsString> + Clone,
{
	let mut args: Vec<OsString> = args.into_iter().map(Into::into).collect();
	let command = CanvasCli::command()
		.name("liminal-canvas")
		.version(env!("CARGO_PKG_VERSION"))
		.about("Install, update, modify, repair or uninstall a product in a window drawn by Lintel")
		.after_help(
			"With no command, `install` runs. Exit codes: 0 success, 1 failure (changes rolled back), 2 bad arguments, 3 cancelled, 4 no window.",
		);
	let has_command = args.iter().skip(1).any(|a| {
		a.to_str()
			.is_some_and(|a| command.get_subcommands().any(|c| c.get_name() == a))
	});
	let wants_help = args
		.iter()
		.skip(1)
		.any(|a| matches!(a.to_str(), Some("--help" | "-h" | "--version" | "-V")));
	if !has_command && !wants_help {
		args.push("install".into());
	}
	let matches = command.try_get_matches_from(args)?;
	CanvasCli::from_arg_matches(&matches)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn install_is_the_command_when_none_is_given() {
		let cli = parse(["liminal-canvas", "--theme", "dark"]).unwrap();
		assert_eq!(cli.theme, Some(Theme::Dark));
		assert!(matches!(
			cli.web.runner.command,
			li_runner::Command::Install(_)
		));
	}

	#[test]
	fn a_shot_needs_a_file_and_a_sensible_scale() {
		assert!(parse(["x", "--shot", "welcome"]).is_err());
		assert!(parse(["x", "--shot", "welcome", "--out", "a.png", "--scale", "9"]).is_err());
		assert!(parse(["x", "--shot", "welcome", "--out", "a.png", "--scale", "2"]).is_ok());
	}
}
