// A pack appended to the runner's own file: the one-file setup.
//
// (c) Copyright 2026 Liminal HQ, Scott Morris
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! A one-file setup is the runner followed by a stored `.LPK` and a 24-byte trailer:
//!
//! | Bytes | Is |
//! |---|---|
//! | 8 | the magic `LISETUP1` |
//! | 8 | where the pack starts, from the start of the file, little-endian |
//! | 8 | the pack's length |
//!
//! The pack holds `payload.lip` and `manifest.json`. At install the runner reads the pack from its
//! own file into a temporary folder, installs from there and removes the folder, and the copy of
//! itself it keeps in the install is the part before the pack.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use li_lpk::host::{FileRange, unpack_from};
use li_lpk::{MAX_CHUNK_LOG2, Reader, SinkError};
use tempfile::TempDir;

use crate::{RunnerError, RunnerResult};

pub const MAGIC: &[u8; 8] = b"LISETUP1";
pub const TRAILER_LEN: usize = 24;

/// Where a pack sits in a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Located {
	pub offset: u64,
	pub len: u64,
}

/// The trailer for a pack of `len` bytes that starts at `offset`.
pub fn trailer(offset: u64, len: u64) -> [u8; TRAILER_LEN] {
	let mut t = [0u8; TRAILER_LEN];
	t[..8].copy_from_slice(MAGIC);
	t[8..16].copy_from_slice(&offset.to_le_bytes());
	t[16..].copy_from_slice(&len.to_le_bytes());
	t
}

/// `runner` followed by a stored pack of `payload.lip` and `manifest.json` and the trailer.
pub fn append(runner: &[u8], lip: &[u8], manifest: &[u8]) -> Result<Vec<u8>, String> {
	use li_lpk::writer::{FileSpec, Options, pack};
	let mut payload = FileSpec::new("PAYLOAD.LIP", lip.to_vec());
	payload.long_name = "payload.lip".to_owned();
	let mut manifest = FileSpec::new("MANIFEST.JSO", manifest.to_vec());
	manifest.long_name = "manifest.json".to_owned();
	// Level 0 stores every chunk: the payload is compressed already, and the reader copies it back.
	let opts = Options {
		level: 0,
		..Options::default()
	};
	let packed = pack(&[payload, manifest], &opts).map_err(|e| e.to_string())?;
	let [volume] = packed.volumes.as_slice() else {
		return Err("the setup's pack came out in more than one volume".to_owned());
	};
	let mut out = Vec::with_capacity(runner.len() + volume.len() + TRAILER_LEN);
	out.extend_from_slice(runner);
	out.extend_from_slice(volume);
	out.extend_from_slice(&trailer(runner.len() as u64, volume.len() as u64));
	Ok(out)
}

/// Reads the trailer at the end of `bytes` (the last [`TRAILER_LEN`] bytes of a file that is
/// `file_len` long) and checks it against the file's length.
pub fn parse_trailer(tail: &[u8], file_len: u64) -> Option<Located> {
	let tail: &[u8; TRAILER_LEN] = tail.try_into().ok()?;
	if &tail[..8] != MAGIC {
		return None;
	}
	let offset = u64::from_le_bytes(tail[8..16].try_into().ok()?);
	let len = u64::from_le_bytes(tail[16..].try_into().ok()?);
	(offset.checked_add(len)? + TRAILER_LEN as u64 == file_len).then_some(Located { offset, len })
}

/// The pack appended to `exe`, if it has one.
pub fn locate(exe: &Path) -> Option<Located> {
	use std::io::{Read, Seek, SeekFrom};
	let mut f = std::fs::File::open(exe).ok()?;
	let file_len = f.metadata().ok()?.len();
	if file_len < TRAILER_LEN as u64 {
		return None;
	}
	f.seek(SeekFrom::Start(file_len - TRAILER_LEN as u64))
		.ok()?;
	let mut tail = [0u8; TRAILER_LEN];
	f.read_exact(&mut tail).ok()?;
	parse_trailer(&tail, file_len)
}

/// Unpacks the pack appended to `exe` below `out`, with long names.
pub fn unpack(exe: &Path, located: Located, out: &Path) -> RunnerResult<()> {
	let mut src = FileRange::open(exe, located.offset, located.len)
		.map_err(|e| RunnerError::new(format!("{}: {e}", exe.display())))?;
	unpack_from(&mut src, Some(out), false).map_err(|e| {
		RunnerError::new(format!("the pack inside {} is damaged: {e}", exe.display()))
	})?;
	Ok(())
}

/// Those of `names` that the pack appended to `exe` holds, read into memory. Nothing is written, and
/// the other files in the pack are not read.
pub fn read_files(
	exe: &Path,
	located: Located,
	names: &[&'static str],
) -> RunnerResult<Vec<(&'static str, Vec<u8>)>> {
	let damaged = |e: &dyn std::fmt::Display| {
		RunnerError::new(format!("the pack inside {} is damaged: {e}", exe.display()))
	};
	let mut src = FileRange::open(exe, located.offset, located.len)
		.map_err(|e| RunnerError::new(format!("{}: {e}", exe.display())))?;
	let mut reader = Reader::open(&mut src).map_err(|e| damaged(&e))?;
	let mut bytes = vec![0; reader.directory_len()];
	let directory = reader
		.read_directory(&mut src, &mut bytes)
		.map_err(|e| damaged(&e))?;
	let mut window = vec![0; 1 << MAX_CHUNK_LOG2];
	let mut found = Vec::new();
	for entry in directory.entries() {
		let entry = entry.map_err(|e| damaged(&e))?;
		let held = if entry.long_name.is_empty() {
			entry.short_name
		} else {
			entry.long_name
		};
		let Some(name) = names.iter().find(|name| name.as_bytes() == held) else {
			continue;
		};
		let mut data = Vec::new();
		reader
			.extract(&mut src, &entry, &mut window, &mut |part: &[u8]| {
				data.extend_from_slice(part);
				Ok::<(), SinkError>(())
			})
			.map_err(|e| damaged(&e))?;
		found.push((*name, data));
	}
	Ok(found)
}

/// The temporary folder a run unpacked its appended pack into; the folder goes when this does, or
/// when [`remove_staged`] runs first.
pub struct Staged {
	dir: Option<TempDir>,
}

static STAGED: Mutex<Option<PathBuf>> = Mutex::new(None);

impl Staged {
	pub fn path(&self) -> &Path {
		self.dir.as_ref().map_or(Path::new(""), TempDir::path)
	}
}

impl Drop for Staged {
	fn drop(&mut self) {
		if let Some(d) = self.dir.take() {
			let _ = d.close();
		}
		if let Ok(mut s) = STAGED.lock() {
			*s = None;
		}
	}
}

/// Unpacks this program's own appended pack into a new temporary folder, or returns `None` when
/// the program has no pack.
pub fn stage() -> RunnerResult<Option<Staged>> {
	let Ok(exe) = std::env::current_exe() else {
		return Ok(None);
	};
	let Some(located) = locate(&exe) else {
		return Ok(None);
	};
	let dir = tempfile::Builder::new()
		.prefix("liminal-setup-")
		.tempdir()
		.map_err(|e| RunnerError::new(format!("cannot make a temporary folder: {e}")))?;
	unpack(&exe, located, dir.path())?;
	if let Ok(mut s) = STAGED.lock() {
		*s = Some(dir.path().to_path_buf());
	}
	Ok(Some(Staged { dir: Some(dir) }))
}

/// Removes the staged folder now, for a path that leaves the process without unwinding.
pub fn remove_staged() {
	if let Ok(mut s) = STAGED.lock()
		&& let Some(p) = s.take()
	{
		let _ = std::fs::remove_dir_all(p);
	}
}

/// What to install into when nothing says: `Programs\<name>` under the person's local data (a
/// user scope) or `<name>` under Program Files (a machine scope) on Windows, else under `$HOME`
/// or `/opt`.
pub fn default_install_dir(product: &str, machine_scope: bool) -> PathBuf {
	let name: String = product
		.chars()
		.map(|c| {
			if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
				'-'
			} else {
				c
			}
		})
		.collect();
	let env = |k: &str| {
		std::env::var_os(k)
			.filter(|v| !v.is_empty())
			.map(PathBuf::from)
	};
	if machine_scope {
		env("ProgramFiles")
			.unwrap_or_else(|| PathBuf::from("/opt"))
			.join(name)
	} else if let Some(local) = env("LOCALAPPDATA") {
		local.join("Programs").join(name)
	} else {
		env("HOME").unwrap_or_else(|| PathBuf::from(".")).join(name)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn the_trailer_round_trips_and_checks_the_length() {
		let t = trailer(1000, 500);
		assert_eq!(
			parse_trailer(&t, 1000 + 500 + TRAILER_LEN as u64),
			Some(Located {
				offset: 1000,
				len: 500
			})
		);
		assert_eq!(parse_trailer(&t, 1600), None);
		let mut bad = t;
		bad[0] = b'X';
		assert_eq!(parse_trailer(&bad, 1524), None);
		assert_eq!(parse_trailer(&t[..10], 1524), None);
	}

	#[test]
	fn an_appended_pack_unpacks_from_the_file() {
		let dir = tempfile::tempdir().unwrap();
		let exe = dir.path().join("setup.exe");
		let lip: Vec<u8> = (0..70_000u32).map(|i| (i * 7 % 251) as u8).collect();
		std::fs::write(&exe, append(b"MZ-the-runner", &lip, b"{}").unwrap()).unwrap();
		let at = locate(&exe).expect("a trailer");
		assert_eq!(at.offset, 13);
		let out = dir.path().join("out");
		unpack(&exe, at, &out).unwrap();
		assert_eq!(std::fs::read(out.join("payload.lip")).unwrap(), lip);
		assert_eq!(std::fs::read(out.join("manifest.json")).unwrap(), b"{}");
		// Stored, not deflated: the pack is no smaller than what is in it.
		assert!(at.len > lip.len() as u64);
	}

	#[test]
	fn one_file_is_read_from_an_appended_pack_without_unpacking_it() {
		let dir = tempfile::tempdir().unwrap();
		let exe = dir.path().join("setup.exe");
		std::fs::write(
			&exe,
			append(b"MZ-the-runner", b"lip", b"{\"a\":1}").unwrap(),
		)
		.unwrap();
		let at = locate(&exe).expect("a trailer");
		let read = read_files(&exe, at, &["manifest.json", "absent.txt"]).unwrap();
		assert_eq!(read, [("manifest.json", b"{\"a\":1}".to_vec())]);
		assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
	}

	#[test]
	fn a_damaged_pack_is_an_error_to_read_from() {
		let dir = tempfile::tempdir().unwrap();
		let exe = dir.path().join("setup.exe");
		let mut file = append(b"MZ-the-runner", b"lip", b"{}").unwrap();
		file[13] ^= 0xff;
		std::fs::write(&exe, file).unwrap();
		let at = locate(&exe).expect("a trailer");
		assert!(read_files(&exe, at, &["manifest.json"]).is_err());
	}

	#[test]
	fn a_file_with_no_trailer_has_no_pack() {
		let dir = tempfile::tempdir().unwrap();
		let f = dir.path().join("plain.exe");
		std::fs::write(&f, vec![7u8; 100]).unwrap();
		assert_eq!(locate(&f), None);
		let tiny = dir.path().join("tiny.exe");
		std::fs::write(&tiny, b"MZ").unwrap();
		assert_eq!(locate(&tiny), None);
	}
}
