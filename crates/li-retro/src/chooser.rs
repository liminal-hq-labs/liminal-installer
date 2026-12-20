// The first stage of a one-file setup: where its packs are, and which program runs on this machine.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A Windows `web` or `winui3` target's `setup.exe` is the Win32 `SETUP.EXE` followed by up to two
//! packs and a 48-byte trailer (D232):
//!
//! | Bytes | Is |
//! |---|---|
//! | 8 | the magic `LISETUP2` |
//! | 8 + 8 | where the classic `SETUP.LPK` starts and how long it is (0 and 0 when the target has no fallback) |
//! | 8 + 8 | where the modern pack starts and how long it is (0 and 0 when there is none) |
//! | 4 | what the modern program needs: 1 the web runner (WebView2), 2 the WinUI 3 shell |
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
}

/// The two packs a one-file setup carries, and what the modern one needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trailer {
	pub classic: Option<Located>,
	pub modern: Option<Located>,
	pub runtime: Runtime,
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
		let runtime: u32 = match self.runtime {
			Runtime::Web => 1,
			Runtime::WinUi => 2,
		};
		t[40..44].copy_from_slice(&runtime.to_le_bytes());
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
			runtime: match u32::from_le_bytes(tail[40..44].try_into().ok()?) {
				1 => Runtime::Web,
				2 => Runtime::WinUi,
				_ => return None,
			},
			floor: u32::from_le_bytes(tail[44..].try_into().ok()?),
		};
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
}

/// Why nothing runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
	OldWindows,
	Not64Bit,
	NoWebView2,
	/// `/CLASSIC` was given and the setup has no classic part.
	NoClassic,
	/// `/MODERN` was given and the setup has no modern part.
	NoModern,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
	Modern,
	Classic,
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
/// when there is no classic one the reason is a message.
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
				None => Choice::Modern,
				Some(_) if offer.classic => Choice::Classic,
				Some(why) => Choice::Message(why),
			},
		},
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
	};
	const BOTH: Offer = Offer {
		classic: true,
		modern: Some((Runtime::Web, MODERN_FLOOR_BUILD)),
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
				},
			),
			(
				"Windows 2000",
				Machine {
					nt: true,
					build: 2195,
					x64: false,
					webview2: false,
				},
			),
			(
				"Windows XP",
				Machine {
					nt: true,
					build: 2600,
					x64: false,
					webview2: false,
				},
			),
			(
				"Windows 8.1",
				Machine {
					nt: true,
					build: 9600,
					x64: true,
					webview2: false,
				},
			),
			(
				"Windows 10 1803",
				Machine {
					nt: true,
					build: 17134,
					x64: true,
					webview2: true,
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
		};
		let old = Machine {
			nt: false,
			build: 0,
			x64: false,
			webview2: false,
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
}
