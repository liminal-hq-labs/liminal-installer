// The first stage of a one-file setup: where its packs are, and which program runs on this machine.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A Windows `web`, `winui3` or `canvas` target's `setup.exe` is the Win32 `SETUP.EXE` followed by up to two
//! packs and a 48-byte trailer (D232):
//!
//! | Bytes | Is |
//! |---|---|
//! | 8 | the magic `LISETUP2` |
//! | 8 + 8 | where the classic `SETUP.LPK` starts and how long it is (0 and 0 when the target has no fallback) |
//! | 8 + 8 | where the modern pack starts and how long it is (0 and 0 when there is none) |
//! | 1 + 1 + 2 | what the modern program needs (1 the web runner, which needs WebView2; 2 the WinUI 3 shell; 3 the canvas runner), what to do when WebView2 is missing (0 run the classic setup, 1 fetch Microsoft's bootstrapper, 2 stop with a message; the target's `[target.window] webview2`), and two zero bytes |
//! | 4 | the lowest Windows build it runs on |
//!
//! The classic pack is a plain `SETUP.LPK` that the Win32 runtime reads where it lies, so nothing is
//! copied before the classic flow runs. The modern pack is an ordinary stored `.LPK` holding the
//! runner's files, which the stub unpacks into a temporary folder; the program to start is its file
//! whose short name is [`RUN`]. Everything before the first pack is the stub, which is what the
//! installed uninstaller copies.
//!
//! [`decide`] is the whole choice, and it is pure: the machine, what the setup carries and the
//! person's switch go in, one answer comes out, so every row of the matrix is a host test.

pub const MAGIC: &[u8; 8] = b"LISETUP2";
pub const TRAILER_LEN: usize = 48;

/// The short name, in the modern pack, of the program to start (its long name is the real one).
pub const RUN: &[u8] = b"RUN.EXE";

/// The exit code a modern program ends with when its window could not start. It means "run the
/// classic setup instead".
pub const EXIT_NO_WINDOW: u32 = 4;

/// The lowest Windows build the web and WinUI runtimes run on: Windows 10 1809.
pub const MODERN_FLOOR_BUILD: u32 = 17763;

/// The lowest Windows build the canvas runner runs on. Its own name, so that running it on an older
/// Windows 10 build is a one-line change.
pub const CANVAS_FLOOR_BUILD: u32 = MODERN_FLOOR_BUILD;

/// Where a pack sits in the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Located {
	pub offset: u64,
	pub len: u64,
}

/// What the modern program needs of the machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Runtime {
	/// The web runner: Microsoft Edge WebView2 must be installed.
	Web,
	/// The WinUI 3 shell: it carries its own runtime.
	WinUi,
	/// The canvas runner: one program that draws its own window and needs nothing installed. It does
	/// not draw Windows' high contrast.
	Canvas,
}

/// What the first stage does when the web runner needs WebView2 and the machine has none
/// (`[target.window] webview2`). It reads this from the trailer, so it works with no classic pack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Webview2 {
	/// Run the classic setup, or name the missing thing when there is none.
	#[default]
	Fallback,
	/// Fetch and run Microsoft's Evergreen bootstrapper, then look again.
	Bootstrap,
	/// Name WebView2 in a message and stop with a failure; the classic setup is not run.
	Require,
}

/// The two packs a one-file setup carries, and what the modern one needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trailer {
	pub classic: Option<Located>,
	pub modern: Option<Located>,
	pub runtime: Runtime,
	/// What to do when WebView2 is missing.
	pub webview2: Webview2,
	/// The lowest Windows build the modern program runs on.
	pub floor: u32,
}

impl Trailer {
	/// The trailer's bytes.
	pub fn to_bytes(&self) -> [u8; TRAILER_LEN] {
		let mut t = [0u8; TRAILER_LEN];
		t[..8].copy_from_slice(MAGIC);
		let mut put = |at: usize, p: Option<Located>| {
			let p = p.unwrap_or(Located { offset: 0, len: 0 });
			t[at..at + 8].copy_from_slice(&p.offset.to_le_bytes());
			t[at + 8..at + 16].copy_from_slice(&p.len.to_le_bytes());
		};
		put(8, self.classic);
		put(24, self.modern);
		t[40] = match self.runtime {
			Runtime::Web => 1,
			Runtime::WinUi => 2,
			Runtime::Canvas => 3,
		};
		t[41] = match self.webview2 {
			Webview2::Fallback => 0,
			Webview2::Bootstrap => 1,
			Webview2::Require => 2,
		};
		t[44..].copy_from_slice(&self.floor.to_le_bytes());
		t
	}

	/// Reads the last [`TRAILER_LEN`] bytes of a file that is `file_len` long. The packs must lie
	/// in order, one after the other, and the last must end where the trailer begins; anything
	/// else is not a trailer.
	pub fn parse(tail: &[u8], file_len: u64) -> Option<Trailer> {
		let tail: &[u8; TRAILER_LEN] = tail.try_into().ok()?;
		if &tail[..8] != MAGIC {
			return None;
		}
		let read = |at: usize| {
			let offset = u64::from_le_bytes(tail[at..at + 8].try_into().ok()?);
			let len = u64::from_le_bytes(tail[at + 8..at + 16].try_into().ok()?);
			Some((len != 0).then_some(Located { offset, len }))
		};
		let t = Trailer {
			classic: read(8)?,
			modern: read(24)?,
			runtime: match tail[40] {
				1 => Runtime::Web,
				2 => Runtime::WinUi,
				3 => Runtime::Canvas,
				_ => return None,
			},
			webview2: match tail[41] {
				0 => Webview2::Fallback,
				1 => Webview2::Bootstrap,
				2 => Webview2::Require,
				_ => return None,
			},
			floor: u32::from_le_bytes(tail[44..].try_into().ok()?),
		};
		if tail[42..44] != [0, 0] {
			return None;
		}
		let mut at = None::<u64>;
		for p in [t.classic, t.modern].into_iter().flatten() {
			if at.is_some_and(|end| p.offset != end) {
				return None;
			}
			at = Some(p.offset.checked_add(p.len)?);
		}
		(at? == file_len.checked_sub(TRAILER_LEN as u64)?).then_some(t)
	}

	/// How many bytes the stub takes: everything before the first pack.
	pub fn stub_len(&self) -> u64 {
		self.classic.or(self.modern).map_or(0, |p| p.offset)
	}

	/// What this setup carries.
	pub fn offer(&self) -> Offer {
		Offer {
			classic: self.classic.is_some(),
			modern: self.modern.map(|_| (self.runtime, self.floor)),
			webview2: self.webview2,
		}
	}
}

/// What the machine is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Machine {
	/// Windows NT (4 and later). Windows 95, 98 and Me are not.
	pub nt: bool,
	/// The Windows build number, from `RtlGetVersion`; 0 where there is none.
	pub build: u32,
	/// The machine is 64-bit (x64, or ARM64, which runs x64 programs in emulation).
	pub x64: bool,
	/// Microsoft Edge WebView2 is installed (SPEC §15's rule for `pv`).
	pub webview2: bool,
	/// Windows' high contrast is on.
	pub high_contrast: bool,
}

/// What the person typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Switch {
	#[default]
	None,
	/// `/CLASSIC`: the classic setup, whatever the machine.
	Classic,
	/// `/MODERN`: the modern program, whatever the machine says.
	Modern,
}

/// What this setup carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offer {
	pub classic: bool,
	pub modern: Option<(Runtime, u32)>,
	/// What to do when the web runner needs WebView2 and it is missing.
	pub webview2: Webview2,
}

/// Why nothing runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
	OldWindows,
	Not64Bit,
	NoWebView2,
	/// WebView2 is missing and the project asked to stop (`webview2 = "require"`).
	WebView2Required,
	/// WebView2 is still missing after Microsoft's bootstrapper ran, or could not be fetched.
	WebView2NotInstalled,
	/// `/CLASSIC` was given and the setup has no classic part.
	NoClassic,
	/// `/MODERN` was given and the setup has no modern part.
	NoModern,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
	Modern,
	Classic,
	/// WebView2 is missing and the project asked for Microsoft's bootstrapper: run it, then
	/// [`after_bootstrap`].
	Bootstrap,
	Message(Why),
}

/// What the machine lacks for the modern program, the first thing in the order a person can
/// act on: Windows itself, then 64-bit, then WebView2.
pub fn lacks(machine: &Machine, runtime: Runtime, floor: u32) -> Option<Why> {
	if !machine.nt || machine.build < floor {
		Some(Why::OldWindows)
	} else if !machine.x64 {
		Some(Why::Not64Bit)
	} else if runtime == Runtime::Web && !machine.webview2 {
		Some(Why::NoWebView2)
	} else {
		None
	}
}

/// Which program runs. A switch is obeyed (`/MODERN` skips the machine's gate); with none, the
/// modern program runs when the machine has what it needs and the classic one otherwise, and
/// when there is no classic one the reason is a message. High contrast is a preference, not a need:
/// it picks the classic setup, which draws in the system colours, over the canvas runner, and only
/// when the file carries one.
pub fn decide(machine: &Machine, offer: &Offer, switch: Switch) -> Choice {
	match switch {
		Switch::Classic => {
			if offer.classic {
				Choice::Classic
			} else {
				Choice::Message(Why::NoClassic)
			}
		}
		Switch::Modern => {
			if offer.modern.is_some() {
				Choice::Modern
			} else {
				Choice::Message(Why::NoModern)
			}
		}
		Switch::None => match offer.modern {
			None if offer.classic => Choice::Classic,
			None => Choice::Message(Why::NoModern),
			Some((runtime, floor)) => match lacks(machine, runtime, floor) {
				None if runtime == Runtime::Canvas && machine.high_contrast && offer.classic => {
					Choice::Classic
				}
				None => Choice::Modern,
				// Only here is the Windows new enough, so Windows 10 and 11 are the only ones
				// that ever fetch or demand WebView2.
				Some(Why::NoWebView2) => match offer.webview2 {
					Webview2::Fallback if offer.classic => Choice::Classic,
					Webview2::Fallback => Choice::Message(Why::NoWebView2),
					Webview2::Bootstrap => Choice::Bootstrap,
					Webview2::Require => Choice::Message(Why::WebView2Required),
				},
				Some(_) if offer.classic => Choice::Classic,
				Some(why) => Choice::Message(why),
			},
		},
	}
}

/// What follows the bootstrapper: the runner when WebView2 is there now, otherwise the classic
/// setup, or a message when there is none.
pub fn after_bootstrap(webview2_now: bool, offer: &Offer) -> Choice {
	if webview2_now {
		Choice::Modern
	} else if offer.classic {
		Choice::Classic
	} else {
		Choice::Message(Why::WebView2NotInstalled)
	}
}

/// What follows a modern program that has ended with `code`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum After {
	/// Its exit code is the setup's.
	Exit(u32),
	/// Its window could not start: run the classic setup.
	RunClassic,
}

pub fn after_modern(code: u32, switch: Switch, classic: bool) -> After {
	if code == EXIT_NO_WINDOW && classic && switch != Switch::Modern {
		After::RunClassic
	} else {
		After::Exit(code)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	const WIN11: Machine = Machine {
		nt: true,
		build: 22621,
		x64: true,
		webview2: true,
		high_contrast: false,
	};
	const BOTH: Offer = Offer {
		classic: true,
		modern: Some((Runtime::Web, MODERN_FLOOR_BUILD)),
		webview2: Webview2::Fallback,
	};

	fn without(f: impl FnOnce(&mut Machine)) -> Machine {
		let mut m = WIN11;
		f(&mut m);
		m
	}

	#[test]
	fn a_good_machine_runs_the_modern_program() {
		assert_eq!(decide(&WIN11, &BOTH, Switch::None), Choice::Modern);
	}

	#[test]
	fn every_row_of_the_matrix_with_a_fallback_runs_the_classic_one() {
		let rows = [
			(
				"Windows 95 to Me",
				Machine {
					nt: false,
					build: 0,
					x64: false,
					webview2: false,
					high_contrast: false,
				},
			),
			(
				"Windows 2000",
				Machine {
					nt: true,
					build: 2195,
					x64: false,
					webview2: false,
					high_contrast: false,
				},
			),
			(
				"Windows XP",
				Machine {
					nt: true,
					build: 2600,
					x64: false,
					webview2: false,
					high_contrast: false,
				},
			),
			(
				"Windows 8.1",
				Machine {
					nt: true,
					build: 9600,
					x64: true,
					webview2: false,
					high_contrast: false,
				},
			),
			(
				"Windows 10 1803",
				Machine {
					nt: true,
					build: 17134,
					x64: true,
					webview2: true,
					high_contrast: false,
				},
			),
			("32-bit Windows 10", without(|m| m.x64 = false)),
			(
				"Windows 11 without WebView2",
				without(|m| m.webview2 = false),
			),
		];
		for (name, machine) in rows {
			assert_eq!(
				decide(&machine, &BOTH, Switch::None),
				Choice::Classic,
				"{name}"
			);
		}
	}

	#[test]
	fn the_reach_starts_at_1809() {
		let at = |build| without(|m| m.build = build);
		assert_eq!(decide(&at(17762), &BOTH, Switch::None), Choice::Classic);
		assert_eq!(decide(&at(17763), &BOTH, Switch::None), Choice::Modern);
	}

	#[test]
	fn without_a_fallback_the_first_missing_thing_is_named() {
		let only = Offer {
			classic: false,
			modern: Some((Runtime::Web, MODERN_FLOOR_BUILD)),
			webview2: Webview2::Fallback,
		};
		let old = Machine {
			nt: false,
			build: 0,
			x64: false,
			webview2: false,
			high_contrast: false,
		};
		assert_eq!(
			decide(&old, &only, Switch::None),
			Choice::Message(Why::OldWindows)
		);
		let w10_32 = without(|m| {
			m.x64 = false;
			m.webview2 = false;
		});
		assert_eq!(
			decide(&w10_32, &only, Switch::None),
			Choice::Message(Why::Not64Bit)
		);
		let no_edge = without(|m| m.webview2 = false);
		assert_eq!(
			decide(&no_edge, &only, Switch::None),
			Choice::Message(Why::NoWebView2)
		);
	}

	#[test]
	fn winui_does_not_need_webview2() {
		let offer = Offer {
			classic: true,
			modern: Some((Runtime::WinUi, MODERN_FLOOR_BUILD)),
			webview2: Webview2::Fallback,
		};
		let no_edge = without(|m| m.webview2 = false);
		assert_eq!(decide(&no_edge, &offer, Switch::None), Choice::Modern);
	}

	#[test]
	fn the_switches_are_obeyed() {
		let old = Machine {
			nt: false,
			build: 0,
			x64: false,
			webview2: false,
			high_contrast: false,
		};
		assert_eq!(decide(&WIN11, &BOTH, Switch::Classic), Choice::Classic);
		assert_eq!(decide(&old, &BOTH, Switch::Modern), Choice::Modern);
		let modern_only = Offer {
			classic: false,
			..BOTH
		};
		assert_eq!(
			decide(&WIN11, &modern_only, Switch::Classic),
			Choice::Message(Why::NoClassic)
		);
		let classic_only = Offer {
			modern: None,
			..BOTH
		};
		assert_eq!(
			decide(&WIN11, &classic_only, Switch::Modern),
			Choice::Message(Why::NoModern)
		);
		assert_eq!(decide(&WIN11, &classic_only, Switch::None), Choice::Classic);
	}

	#[test]
	fn exit_code_four_falls_back_unless_modern_was_forced() {
		assert_eq!(after_modern(4, Switch::None, true), After::RunClassic);
		assert_eq!(after_modern(4, Switch::None, false), After::Exit(4));
		assert_eq!(after_modern(4, Switch::Modern, true), After::Exit(4));
		assert_eq!(after_modern(0, Switch::None, true), After::Exit(0));
		assert_eq!(after_modern(3, Switch::None, true), After::Exit(3));
	}

	fn trailer(classic: Option<Located>, modern: Option<Located>) -> Trailer {
		Trailer {
			classic,
			modern,
			runtime: Runtime::Web,
			webview2: Webview2::Fallback,
			floor: MODERN_FLOOR_BUILD,
		}
	}

	#[test]
	fn the_trailer_round_trips_and_checks_the_layout() {
		let classic = Located {
			offset: 1000,
			len: 200,
		};
		let modern = Located {
			offset: 1200,
			len: 300,
		};
		let t = trailer(Some(classic), Some(modern));
		let file_len = 1500 + TRAILER_LEN as u64;
		assert_eq!(Trailer::parse(&t.to_bytes(), file_len), Some(t));
		assert_eq!(t.stub_len(), 1000);
		assert_eq!(t.offer(), BOTH);
		assert_eq!(Trailer::parse(&t.to_bytes(), file_len + 1), None);
		let modern_only = trailer(None, Some(modern));
		assert_eq!(
			Trailer::parse(&modern_only.to_bytes(), file_len),
			Some(modern_only)
		);
		assert_eq!(modern_only.stub_len(), 1200);
		assert!(!modern_only.offer().classic);
		let gap = trailer(
			Some(Located {
				offset: 1000,
				len: 100,
			}),
			Some(modern),
		);
		assert_eq!(Trailer::parse(&gap.to_bytes(), file_len), None);
		assert_eq!(Trailer::parse(&trailer(None, None).to_bytes(), 48), None);
		let mut bad = t.to_bytes();
		bad[0] = b'X';
		assert_eq!(Trailer::parse(&bad, file_len), None);
		let mut bad = t.to_bytes();
		bad[40] = 9;
		assert_eq!(Trailer::parse(&bad, file_len), None);
		let mut bad = t.to_bytes();
		bad[41] = 3;
		assert_eq!(Trailer::parse(&bad, file_len), None);
		let mut bad = t.to_bytes();
		bad[42] = 1;
		assert_eq!(Trailer::parse(&bad, file_len), None);
		assert_eq!(Trailer::parse(&t.to_bytes()[..10], file_len), None);
	}

	#[test]
	fn winui_is_read_back() {
		let mut t = trailer(
			None,
			Some(Located {
				offset: 10,
				len: 20,
			}),
		);
		t.runtime = Runtime::WinUi;
		t.floor = 19041;
		let parsed = Trailer::parse(&t.to_bytes(), 30 + TRAILER_LEN as u64).unwrap();
		assert_eq!(parsed.offer().modern, Some((Runtime::WinUi, 19041)));
	}

	#[test]
	fn the_webview2_setting_is_read_back() {
		for policy in [Webview2::Fallback, Webview2::Bootstrap, Webview2::Require] {
			let mut t = trailer(
				None,
				Some(Located {
					offset: 10,
					len: 20,
				}),
			);
			t.webview2 = policy;
			let parsed = Trailer::parse(&t.to_bytes(), 30 + TRAILER_LEN as u64).unwrap();
			assert_eq!(parsed.webview2, policy);
			assert_eq!(parsed.offer().webview2, policy);
		}
		// The first 41 bytes of a trailer made before the setting are what `fallback` writes.
		let t = trailer(
			None,
			Some(Located {
				offset: 10,
				len: 20,
			}),
		);
		assert_eq!(&t.to_bytes()[40..44], &[1, 0, 0, 0]);
	}

	#[test]
	fn a_missing_webview2_follows_the_setting() {
		let no_edge = without(|m| m.webview2 = false);
		let offer = |classic, webview2| Offer {
			classic,
			modern: Some((Runtime::Web, MODERN_FLOOR_BUILD)),
			webview2,
		};
		// fallback: today's behaviour.
		assert_eq!(
			decide(&no_edge, &offer(true, Webview2::Fallback), Switch::None),
			Choice::Classic
		);
		assert_eq!(
			decide(&no_edge, &offer(false, Webview2::Fallback), Switch::None),
			Choice::Message(Why::NoWebView2)
		);
		// bootstrap: fetch it, with or without a classic setup behind it.
		for classic in [true, false] {
			assert_eq!(
				decide(&no_edge, &offer(classic, Webview2::Bootstrap), Switch::None),
				Choice::Bootstrap
			);
		}
		// require: a message, even with a classic setup.
		for classic in [true, false] {
			assert_eq!(
				decide(&no_edge, &offer(classic, Webview2::Require), Switch::None),
				Choice::Message(Why::WebView2Required)
			);
		}
		// A machine that has WebView2 never sees the setting.
		for policy in [Webview2::Fallback, Webview2::Bootstrap, Webview2::Require] {
			assert_eq!(
				decide(&WIN11, &offer(true, policy), Switch::None),
				Choice::Modern
			);
		}
		// Older Windows and 32-bit Windows are not asked for WebView2 at all.
		let w81 = Machine {
			nt: true,
			build: 9600,
			x64: true,
			webview2: false,
			high_contrast: false,
		};
		assert_eq!(
			decide(&w81, &offer(true, Webview2::Bootstrap), Switch::None),
			Choice::Classic
		);
		assert_eq!(
			decide(&w81, &offer(false, Webview2::Require), Switch::None),
			Choice::Message(Why::OldWindows)
		);
		let w10_32 = without(|m| {
			m.x64 = false;
			m.webview2 = false;
		});
		assert_eq!(
			decide(&w10_32, &offer(false, Webview2::Bootstrap), Switch::None),
			Choice::Message(Why::Not64Bit)
		);
		// The switches go first.
		assert_eq!(
			decide(&no_edge, &offer(true, Webview2::Require), Switch::Classic),
			Choice::Classic
		);
		assert_eq!(
			decide(&no_edge, &offer(true, Webview2::Bootstrap), Switch::Modern),
			Choice::Modern
		);
	}

	#[test]
	fn after_the_bootstrapper_the_machine_is_asked_again() {
		let with = |classic| Offer { classic, ..BOTH };
		assert_eq!(after_bootstrap(true, &with(true)), Choice::Modern);
		assert_eq!(after_bootstrap(true, &with(false)), Choice::Modern);
		assert_eq!(after_bootstrap(false, &with(true)), Choice::Classic);
		assert_eq!(
			after_bootstrap(false, &with(false)),
			Choice::Message(Why::WebView2NotInstalled)
		);
	}

	/// Every row of the matrix for a canvas target: what runs with a classic setup in the file and
	/// without one, with high contrast off and on.
	#[test]
	fn every_row_of_the_matrix_for_a_canvas_target() {
		use Choice::{Classic, Message, Modern};
		let machine = |nt, build, x64, high_contrast| Machine {
			nt,
			build,
			x64,
			webview2: false,
			high_contrast,
		};
		let offer = |classic| Offer {
			classic,
			modern: Some((Runtime::Canvas, CANVAS_FLOOR_BUILD)),
			webview2: Webview2::Fallback,
		};
		// Name, Windows NT, build, 64-bit, and what a machine without the runner is told.
		let too_old = [
			("Windows 95 to Me", false, 0, false, Why::OldWindows),
			("Windows 2000", true, 2195, false, Why::OldWindows),
			("Windows XP", true, 2600, false, Why::OldWindows),
			("Windows 7 and 8.1", true, 9600, true, Why::OldWindows),
			("Windows 10 1803", true, 17134, true, Why::OldWindows),
			("32-bit Windows 10", true, 19045, false, Why::Not64Bit),
		];
		for (name, nt, build, x64, why) in too_old {
			for contrast in [false, true] {
				let m = machine(nt, build, x64, contrast);
				assert_eq!(decide(&m, &offer(true), Switch::None), Classic, "{name}");
				assert_eq!(
					decide(&m, &offer(false), Switch::None),
					Message(why),
					"{name}"
				);
			}
		}
		// Windows 10 1809 and later, Windows 11, and ARM64 (which reports 64-bit): no WebView2 is needed.
		for (name, build) in [("Windows 10 1809", 17763), ("Windows 11", 22621)] {
			let plain = machine(true, build, true, false);
			assert_eq!(decide(&plain, &offer(true), Switch::None), Modern, "{name}");
			assert_eq!(
				decide(&plain, &offer(false), Switch::None),
				Modern,
				"{name}"
			);
			let contrast = machine(true, build, true, true);
			assert_eq!(
				decide(&contrast, &offer(true), Switch::None),
				Classic,
				"{name}"
			);
			assert_eq!(
				decide(&contrast, &offer(false), Switch::None),
				Modern,
				"{name}"
			);
		}
	}

	#[test]
	fn high_contrast_only_matters_to_the_canvas_runner() {
		let contrast = without(|m| m.high_contrast = true);
		for runtime in [Runtime::Web, Runtime::WinUi] {
			let offer = Offer {
				classic: true,
				modern: Some((runtime, MODERN_FLOOR_BUILD)),
				webview2: Webview2::Fallback,
			};
			assert_eq!(decide(&contrast, &offer, Switch::None), Choice::Modern);
		}
	}

	#[test]
	fn the_switches_beat_high_contrast_for_canvas() {
		let offer = Offer {
			classic: true,
			modern: Some((Runtime::Canvas, CANVAS_FLOOR_BUILD)),
			webview2: Webview2::Fallback,
		};
		for contrast in [false, true] {
			let m = without(|m| m.high_contrast = contrast);
			assert_eq!(decide(&m, &offer, Switch::Modern), Choice::Modern);
			assert_eq!(decide(&m, &offer, Switch::Classic), Choice::Classic);
		}
		assert_eq!(after_modern(4, Switch::None, true), After::RunClassic);
	}

	#[test]
	fn canvas_is_trailer_code_3() {
		let mut t = trailer(
			None,
			Some(Located {
				offset: 10,
				len: 20,
			}),
		);
		t.runtime = Runtime::Canvas;
		assert_eq!(t.to_bytes()[40], 3);
		let parsed = Trailer::parse(&t.to_bytes(), 30 + TRAILER_LEN as u64).unwrap();
		assert_eq!(parsed, t);
		assert_eq!(
			parsed.offer().modern,
			Some((Runtime::Canvas, CANVAS_FLOOR_BUILD))
		);
	}
}
