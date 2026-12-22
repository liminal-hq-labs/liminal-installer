#!/usr/bin/env bash
# Installs and uninstalls Lt. Fizz and Planboard with the real SETUP.EXE under Wine (on Xvfb) and checks files, receipt, shortcut, registry and pages.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: win32/tools/wine-e2e.sh [--shots DIR]
#
# `liminst build -t windows-x86` makes SETUP.EXE and SETUP.LPK; SETUP.EXE runs with /PLAY (a script that presses the real controls:
# BM_CLICK on buttons, text into the edit controls) and /DUMP (the page text read back from the controls), and the dump is compared with the
# host test's golden pages (crates/li-retro-build/tests/golden/win32). With --shots, /SHOT saves a bitmap of every page as a PNG in DIR.
# A run ticks Lt. Fizz's screen saver over a seeded file in the Windows folder (backup, receipt, restore on uninstall).
# One run installs a copy of Planboard with a readme and links, and checks the window's caption, Add/Remove Programs' typed values and the two new Start menu shortcuts.
# The last run installs examples/startup-helper (a Startup shortcut, a shortcut's command line, a program run before the uninstall), holds one of its
# files open from another process, uninstalls, and checks that the program ran first and the locked file is left for the next restart.
# Two runs install over an earlier install (an upgrade, and the same version again) and check that the uninstall then leaves nothing; one ticks the finish
# page's "Launch" item and checks that the product's program started.
# Needs wine, xvfb-run and python3; exits 0 with a note when they are missing. WINEPREFIX defaults to a scratch directory.
set -euo pipefail
HERE="$(cd "$(dirname "$0")/.." && pwd)"
ROOT="$(cd "$HERE/.." && pwd)"
SHOTS=""
[ "${1:-}" = "--shots" ] && SHOTS="$(mkdir -p "$2" && cd "$2" && pwd)"
command -v wine > /dev/null && command -v xvfb-run > /dev/null || { echo "wine-e2e: wine or xvfb-run not found; skipping"; exit 0; }
[ -n "${LI_WIN32_SKIP_BUILD:-}" ] || "$HERE/build.sh"
(cd "$ROOT" && cargo build -q -p li-cli)
LIMINST="${CARGO_TARGET_DIR:-$ROOT/target}/debug/liminst"
WORK="$(mktemp -d "${TMPDIR:-/tmp}/li-win32.XXXXXX")"
trap '[ -n "${LI_KEEP:-}" ] || rm -rf "$WORK"' EXIT
export WINEPREFIX="${WINEPREFIX:-$WORK/prefix}" WINEDEBUG=-all
unset WINEARCH
fail() { echo "wine-e2e: FAIL: $*" >&2; exit 1; }
# The host's pages and the controls' pages differ only in the machine's own numbers.
norm() { sed -e 's/Program Files (x86)/Program Files/g' -e 's/^text: Space available: .*/text: Space available: N/' -e 's/Free: [0-9.]* [KMG]B/Free: N/' -e '/^file:/d' -e '/^report:/d' -e '/^geometry:/d' -e '/^look:/d' -e '/^caption:/d' -e 's/\r$//' "$1"; }
# A 32-bit program on 64-bit Windows (or Wine) writes below Wow6432Node, which /reg:32 reads.
reg() { wine reg query "HKLM\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\$1" /reg:32 "${@:2}" 2>&1 | tr -d '\r' | grep REG_ || true; }
# The default value of a HKEY_CLASSES_ROOT key, read in both registry views (a 32-bit program's classes are redirected on 64-bit Windows).
cls() { { wine reg query "HKCR\\$1" /ve /reg:32 2>&1; wine reg query "HKCR\\$1" /ve /reg:64 2>&1; } | tr -d '\r' | grep REG_SZ | head -1 | sed -e 's/^ *[^ ]* *REG_SZ *//' || true; }
# The X server must outlive every process the program starts (the uninstaller hands over to a copy of itself), so wait for the wineserver.
win() { (cd "$1" && shift && timeout 240 xvfb-run -a -s "-screen 0 1024x768x24" bash -c 'wine "$@"; rc=$?; wineserver -w; exit $rc' wine "$@" > /dev/null 2>&1); }

# The receipt's sizes and CRC-32s equal the files. A name is below the install folder, or a full path (a file in the Windows folder),
# which is read through the prefix's drive_c with the case of every part ignored, as Windows does. `$3` is the fewest F records expected.
check_receipt() {
	python3 -I - "$1" "$2" "$3" "$WINEPREFIX/drive_c" << 'PY'
import sys, zlib, os
d, dist, least, drive_c = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4]

def find(root, parts):
    for part in parts:
        hit = [n for n in os.listdir(root) if n.lower() == part.lower()]
        assert hit, (root, part)
        root = os.path.join(root, hit[0])
    return root

lines = open(os.path.join(d, "INSTALL.LIR"), encoding="utf-8", errors="replace", newline="").read().split("\r\n")
assert lines[0] == "LIR 1", lines[0]
n = 0
for l in lines:
    if l.startswith("F "):
        name, size, crc = l[2:].rsplit(" ", 2)
        if len(name) > 2 and name[1] == ":":
            assert name[0].upper() == "C", name
            path = find(drive_c, name[3:].split("\\"))
        else:
            path = os.path.join(d, name.replace("\\", "/"))
        data = open(path, "rb").read()
        assert len(data) == int(size), name
        assert zlib.crc32(data) == int(crc, 16), name
        n += 1
assert n >= least, n
assert any(l.startswith("R ") for l in lines) and any(l.startswith("S ") for l in lines)
PY
}

run_project() {
	local project="$1" id="$2" name="$3" want="$4" ext="${5:-}" prog="${6:-}"
	local out="$WORK/$project" play="$WORK/$project.play"
	"$LIMINST" build -C "$ROOT/examples/$project" -t windows-x86 --version 1.0.0 -o "$out" --win32-runtime "$HERE/dist/SETUP.EXE" > /dev/null
	local d="$out/win32"
	printf 'licence choose licence.accepted yes\n' > "$play"
	local shotdir=""
	[ -z "$SHOTS" ] || { shotdir="$WORK/shots-$project"; mkdir -p "$shotdir"; }
	# A file type the product declares replaces an owner: seed one, to see it taken and given back.
	[ -z "$ext" ] || wine reg add "HKCR\\.$ext" /ve /d txtfile /f /reg:32 > /dev/null 2>&1
	win "$d" SETUP.EXE /PLAY "$play" /DUMP "$WORK/$project.dump" ${shotdir:+/SHOT "$shotdir"} || fail "$project: SETUP.EXE did not finish ok"
	diff <(norm "$WORK/$project.dump") <(norm "$ROOT/crates/li-retro-build/tests/golden/win32/$project.pages.txt" | grep -v '^$') \
		> "$WORK/$project.diff" || { cat "$WORK/$project.diff"; fail "$project: the pages the controls show differ from the host's"; }
	echo "wine-e2e: $project: every page the controls show equals the host's golden"
	# A target with no `[target.win32]` is the classic look: no part of the modern one is on.
	grep -q '^look: 0 ' "$WORK/$project.dump" || fail "$project: the classic look has parts of the modern one on: $(grep '^look:' "$WORK/$project.dump")"
	# The window keeps one rectangle from the first page to the last, and no page needs more than it has.
	[ "$(grep -c '^geometry:' "$WORK/$project.dump")" -ge 5 ] || fail "$project: the run logged no window geometry"
	[ "$(grep '^geometry:' "$WORK/$project.dump" | sed 's/ need .*//' | sort -u | wc -l)" = 1 ] \
		|| { grep '^geometry:' "$WORK/$project.dump"; fail "$project: the window moved or changed size between pages"; }
	grep '^geometry:' "$WORK/$project.dump" | awk '{ split($3, s, "x"); n=$5; print n }' | sort -n | tail -1 > "$WORK/$project.need"
	echo "wine-e2e: $project: one window rectangle on every page ($(grep -m1 '^geometry:' "$WORK/$project.dump" | sed 's/ need.*//'); tallest page asks for $(cat "$WORK/$project.need"))"
	local pf="$WINEPREFIX/drive_c/Program Files (x86)"
	[ -d "$pf/$name" ] || pf="$WINEPREFIX/drive_c/Program Files"
	local dir="$pf/$name"
	[ -d "$dir" ] || fail "$project: nothing was installed in $dir"
	local got
	got="$(cd "$dir" && find . -type f | sed 's|^\./||' | LC_ALL=C sort | tr '\n' ' ')"
	[ "$got" = "$want " ] || fail "$project: installed files were: $got (wanted $want)"
	echo "wine-e2e: $project: installed $got"
	# The files are the project's, byte for byte, and the receipt's CRC-32s say so.
	check_receipt "$dir" "$ROOT/examples/$project/installer/dist" 3
	echo "wine-e2e: $project: the receipt's sizes and CRC-32s match the files"
	local lnk
	lnk="$(find "$WINEPREFIX/drive_c/users" -name '*.lnk' -path "*$name*" | head -1)"
	[ -n "$lnk" ] || fail "$project: no Start menu shortcut"
	echo "wine-e2e: $project: shortcut ${lnk##*/}"
	local un
	un="$(reg "$id" /v UninstallString)"
	grep -q 'UNINST.EXE" /U "' <<< "$un" || fail "$project: no UninstallString in the registry: $un"
	reg "$id" /v DisplayName | grep -q . || fail "$project: no DisplayName"
	echo "wine-e2e: $project: Add/Remove Programs entry has an UninstallString"
	if [ -n "$ext" ]; then
		[ "$(cls ".$ext")" = "$prog" ] || fail "$project: .$ext names '$(cls ".$ext")', not $prog"
		[ "$(cls "$prog")" = "Planboard board" ] || fail "$project: $prog has no name"
		cls "$prog\\shell\\open\\command" | grep -q 'planboard.exe" "%1"$' || fail "$project: no open command: $(cls "$prog\\shell\\open\\command")"
		cls "$prog\\DefaultIcon" | grep -q 'planboard.exe,0$' || fail "$project: no icon: $(cls "$prog\\DefaultIcon")"
		grep -q "^A $ext|$prog|.*planboard.exe|txtfile" "$dir/INSTALL.LIR" || fail "$project: the receipt has no A record that keeps txtfile"
		echo "wine-e2e: $project: .$ext, $prog, its icon and open command are registered; the receipt keeps the old owner"
	fi
	# Uninstall from the installed folder, as Add/Remove Programs runs it: the copy in the temporary folder does the work.
	local wdir="C:\\Program Files (x86)\\$name"
	[ -d "$WINEPREFIX/drive_c/Program Files (x86)/$name" ] || wdir="C:\\Program Files\\$name"
	printf '' > "$WORK/empty.play"
	win "$WORK" "$wdir\\UNINST.EXE" /U "$wdir" /PLAY "$WORK/empty.play" /DUMP "$WORK/$project.undump" || true
	[ ! -e "$dir/INSTALL.LIR" ] && [ ! -e "$dir/UNINST.EXE" ] || fail "$project: the uninstall left files: $(ls "$dir")"
	[ ! -d "$dir" ] || fail "$project: the uninstall left the folder"
	[ -z "$(find "$WINEPREFIX/drive_c/users" -name '*.lnk' -path "*$name*")" ] || fail "$project: the shortcut is still there"
	[ -z "$(reg "$id" /v DisplayName)" ] || fail "$project: the registry entry is still there"
	if [ -n "$ext" ]; then
		[ "$(cls ".$ext")" = "txtfile" ] || fail "$project: .$ext names '$(cls ".$ext")' after the uninstall, not txtfile"
		[ -z "$(cls "$prog")" ] && [ -z "$(cls "$prog\\shell\\open\\command")" ] || fail "$project: $prog's keys are still there"
		echo "wine-e2e: $project: uninstalled: .$ext names txtfile again and $prog is gone"
	fi
	grep -q '^== confirm' "$WORK/$project.undump" || fail "$project: the uninstall did not show its confirm page"
	echo "wine-e2e: $project: uninstalled: files, folder, shortcut and registry entry are gone"
	if [ -n "$SHOTS" ]; then
		for f in "$WORK/shots-$project"/*.bmp; do
			magick "$f" "$SHOTS/$project-$(basename "${f%.bmp}").png"
		done
	fi
}

# The screen saver component installs into the Windows folder. A file of the same name is seeded there first, so the install must back it up
# below the install folder, say so on the log channel, record it in the receipt, and put it back on the uninstall.
run_screensaver() {
	local project=lt-fizz id=hq.liminal.lt-fizz name="Lieutenant Fizz — Episode One"
	local out="$WORK/$project-scr" play="$WORK/$project-scr.play"
	local seeded="$WINEPREFIX/drive_c/windows/FIZZ.SCR"
	"$LIMINST" build -C "$ROOT/examples/$project" -t windows-x86 --version 1.0.0 -o "$out" --win32-runtime "$HERE/dist/SETUP.EXE" > /dev/null
	[ -d "${seeded%/*}" ] || fail "screensaver: the prefix has no Windows folder"
	printf "someone else's screen saver\r\n" > "$seeded"
	cp "$seeded" "$WORK/seeded.scr"
	printf 'licence choose licence.accepted yes\ncomponents toggle screensaver\n' > "$play"
	win "$out/win32" SETUP.EXE /PLAY "$play" /DUMP "$WORK/scr.dump" || fail "screensaver: SETUP.EXE did not finish ok"
	local dir="$WINEPREFIX/drive_c/Program Files (x86)/$name"
	[ -d "$dir" ] || dir="$WINEPREFIX/drive_c/Program Files/$name"
	[ -d "$dir" ] || fail "screensaver: nothing was installed in $dir"
	cmp "$seeded" "$ROOT/examples/$project/installer/dist/screensaver/FIZZ.SCR" || fail "screensaver: the Windows folder's FIZZ.SCR is not the product's"
	[ -f "$dir/BACKUP/WIN/FIZZ.SCR" ] || fail "screensaver: no backup in $dir/BACKUP/WIN"
	cmp "$dir/BACKUP/WIN/FIZZ.SCR" "$WORK/seeded.scr" || fail "screensaver: the backup is not the seeded file"
	grep -qi '^notice: backup: C:\\windows\\FIZZ.SCR -> BACKUP\\WIN\\FIZZ.SCR' "$WORK/scr.dump" || { grep '^notice:' "$WORK/scr.dump" || true; fail "screensaver: the log has no backup line"; }
	tr -d '\r' < "$dir/INSTALL.LIR" | grep -qi '^F C:\\windows\\FIZZ.SCR ' || fail "screensaver: the receipt has no F record for the file"
	tr -d '\r' < "$dir/INSTALL.LIR" | grep -qi '^O C:\\windows\\FIZZ.SCR|' || fail "screensaver: the receipt has no O record"
	check_receipt "$dir" "$ROOT/examples/$project/installer/dist" 4
	echo "wine-e2e: screensaver: FIZZ.SCR is in the Windows folder, the seeded file is in BACKUP/WIN, and the receipt records both"
	local wdir="C:\\Program Files (x86)\\$name"
	[ -d "$WINEPREFIX/drive_c/Program Files (x86)/$name" ] || wdir="C:\\Program Files\\$name"
	printf '' > "$WORK/empty.play"
	win "$WORK" "$wdir\\UNINST.EXE" /U "$wdir" /PLAY "$WORK/empty.play" /DUMP "$WORK/scr.undump" || true
	[ ! -d "$dir" ] || fail "screensaver: the uninstall left the install folder: $(ls -R "$dir")"
	cmp "$seeded" "$WORK/seeded.scr" || fail "screensaver: the uninstall did not put the seeded file back"
	[ -z "$(reg "$id" /v DisplayName)" ] || fail "screensaver: the registry entry is still there"
	rm -f "$seeded"
	echo "wine-e2e: screensaver: uninstalled: the seeded file is back, and BACKUP and the install folder are gone"
}

# A theme with a side image: Lt. Fizz in a copy whose Windows 95 theme names a generated 164 by 340 bitmap. The window is the picture's size plus the page (500 pixels
# wide) on every page, the install works as before, and the uninstaller, which has only the compiled project, opens a window of the same width.
run_side_image() {
	local project=lt-fizz name="Lieutenant Fizz — Episode One"
	local copy="$WORK/$project-side" out="$WORK/$project-side-out" play="$WORK/$project-side.play"
	rm -rf "$copy"
	cp -r "$ROOT/examples/$project" "$copy"
	python3 -I - "$copy/installer/themes/fizz-win95/side.bmp" << 'PY'
import struct, sys
width, height = 164, 340
palette = b"".join(bytes((40 + i // 2, 30 + i // 3, 90 + i // 2, 0)) for i in range(256))
rows = b"".join(bytes(min(255, (y * 255) // height) for _ in range(width)) for y in range(height - 1, -1, -1))
offset = 14 + 40 + len(palette)
header = struct.pack("<2sIHHI", b"BM", offset + len(rows), 0, 0, offset)
info = struct.pack("<IiiHHIIiiII", 40, width, height, 1, 8, 0, len(rows), 2835, 2835, 256, 0)
open(sys.argv[1], "wb").write(header + info + palette + rows)
PY
	printf '\n[win32]\nside_image = "side.bmp"\n' >> "$copy/installer/themes/fizz-win95/theme.toml"
	"$LIMINST" build -C "$copy" -t windows-x86 --version 1.0.0 -o "$out" --win32-runtime "$HERE/dist/SETUP.EXE" > /dev/null
	printf 'licence choose licence.accepted yes\n' > "$play"
	win "$out/win32" SETUP.EXE /PLAY "$play" /DUMP "$WORK/side.dump" || fail "side image: SETUP.EXE did not finish ok"
	diff <(norm "$WORK/side.dump") <(norm "$ROOT/crates/li-retro-build/tests/golden/win32/$project.pages.txt" | grep -v '^$') > "$WORK/side.diff" || { cat "$WORK/side.diff"; fail "side image: the pages differ from the golden"; }
	[ "$(grep -c '^geometry:' "$WORK/side.dump")" -ge 5 ] || fail "side image: the run logged no window geometry"
	[ "$(grep '^geometry:' "$WORK/side.dump" | sed 's/ need .*//' | sort -u | wc -l)" = 1 ] || { grep '^geometry:' "$WORK/side.dump"; fail "side image: the window changed size between pages"; }
	local size
	size="$(grep -m1 '^geometry:' "$WORK/side.dump" | sed -e 's/^geometry: [-0-9]*,[-0-9]* //' -e 's/ need.*//')"
	[ "${size%x*}" = 506 ] || fail "side image: the window is $size wide, not 506 (a 500 pixel client area)"
	[ "${size#*x}" -ge 392 ] && [ "${size#*x}" -le 460 ] || fail "side image: the window is $size, its height is not the picture's 340 plus the button row and the frame"
	local dir="$WINEPREFIX/drive_c/Program Files (x86)/$name"
	[ -d "$dir" ] || dir="$WINEPREFIX/drive_c/Program Files/$name"
	[ -f "$dir/FIZZ.EXE" ] || fail "side image: nothing was installed in $dir"
	local wdir="C:\\Program Files (x86)\\$name"
	[ -d "$WINEPREFIX/drive_c/Program Files (x86)/$name" ] || wdir="C:\\Program Files\\$name"
	printf '' > "$WORK/empty.play"
	win "$WORK" "$wdir\\UNINST.EXE" /U "$wdir" /PLAY "$WORK/empty.play" /DUMP "$WORK/side.undump" || true
	[ ! -d "$dir" ] || fail "side image: the uninstall left the install folder"
	grep -q "^geometry: [-0-9]*,[-0-9]* 506x" "$WORK/side.undump" || { grep '^geometry:' "$WORK/side.undump" || true; fail "side image: the uninstaller's window is not the picture's width"; }
	echo "wine-e2e: side image: one $size window on every page, installed, and the uninstaller shows the same picture"
}

# examples/startup-helper: a shortcut in the Startup folder, a shortcut with a command line, `[[uninstall.pre]]` and a file still in use at the uninstall.
# STOP.BAT stands in for `HELPER.EXE /quit`; it writes `%TEMP%\li-pre-uninstall-ran.txt` with its argument and whether HELPER.EXE was still there.
# A second process (a batch file that pings, redirecting into HELPER.LOG) holds HELPER.LOG open without sharing for delete, so Wine refuses to
# remove it as Windows does, and the uninstall must leave it for the restart: MoveFileEx's delay writes PendingFileRenameOperations.
run_helper() {
	local project=startup-helper id=hq.liminal.helper-sample name="Helper Sample"
	local out="$WORK/$project" play="$WORK/$project.play"
	"$LIMINST" build -C "$ROOT/examples/$project" -t windows-x86 --version 1.0.0 -o "$out" --win32-runtime "$HERE/dist/SETUP.EXE" > /dev/null
	printf 'licence choose licence.accepted yes\n' > "$play"
	win "$out/win32" SETUP.EXE /PLAY "$play" /DUMP "$WORK/$project.dump" || fail "$project: SETUP.EXE did not finish ok"
	local pf="$WINEPREFIX/drive_c/Program Files (x86)"
	[ -d "$pf/$name" ] || pf="$WINEPREFIX/drive_c/Program Files"
	local dir="$pf/$name" wdir="C:\\Program Files (x86)\\$name"
	[ -d "$pf/$name" ] && [ -d "$WINEPREFIX/drive_c/Program Files (x86)/$name" ] || wdir="C:\\Program Files\\$name"
	[ -f "$dir/HELPER.LOG" ] || fail "$project: nothing was installed in $dir"
	# The Startup shortcut is in the Startup folder and not in the product's Start menu folder; the other two items are in the product's folder.
	local startup stop plain
	startup="$(find "$WINEPREFIX/drive_c/users" -name 'Helper Sample at login.lnk' -path '*Start Menu/Programs/StartUp/*' | head -1)"
	[ -n "$startup" ] || fail "$project: no shortcut in the Startup folder"
	[ -z "$(find "$WINEPREFIX/drive_c/users" -name 'Helper Sample at login.lnk' -path "*Programs/$name/*")" ] || fail "$project: the Startup shortcut is also in the product's folder"
	stop="$(find "$WINEPREFIX/drive_c/users" -name 'Stop Helper Sample.lnk' -path "*Programs/$name/*" | head -1)"
	plain="$(find "$WINEPREFIX/drive_c/users" -name 'Helper Sample.lnk' -path "*Programs/$name/*" | head -1)"
	[ -n "$stop" ] && [ -n "$plain" ] || fail "$project: the Start menu items are missing"
	# A shell link keeps its command line as a string (UTF-16 when the link says so, else the system code page).
	has_args() { python3 -I - "$1" "$2" << 'PY'
import sys
data = open(sys.argv[1], "rb").read()
want = sys.argv[2]
sys.exit(0 if want.encode("utf-16le") in data or want.encode("ascii") in data else 1)
PY
	}
	has_args "$startup" "/background" || fail "$project: the Startup shortcut has no /background"
	has_args "$stop" "/quit" || fail "$project: Stop Helper Sample has no /quit"
	! has_args "$plain" "/quit" || fail "$project: the plain item has a command line"
	echo "wine-e2e: $project: the Startup folder holds the login shortcut with /background; Stop Helper Sample has /quit; the plain item has none"
	tr -d '\r' < "$dir/INSTALL.LIR" | grep -q '^S .*\\StartUp\\Helper Sample at login.lnk$' || fail "$project: the receipt has no S record for the Startup shortcut"
	tr -d '\r' < "$dir/INSTALL.LIR" | grep -q '^U .*STOP.BAT|/quit|5000|1$' || fail "$project: the receipt has no U record for the program to run first"
	echo "wine-e2e: $project: the receipt records the Startup shortcut (S) and the program to run first (U)"
	cp "$dir/INSTALL.LIR" "$WORK/$project-INSTALL.LIR"
	# Hold HELPER.LOG open from another process: a second SETUP.EXE whose /DUMP file is HELPER.LOG, which it opens for writing with sharing for
	# reading only, so Windows (and Wine) answer "sharing violation" to a delete. It waits at its first page until the prefix's server is stopped.
	( cd "$out/win32" && timeout 150 xvfb-run -a -s "-screen 0 1024x768x24" wine SETUP.EXE /DUMP "$wdir\\HELPER.LOG" > /dev/null 2>&1 ) &
	local holder=$!
	sleep 5
	printf '' > "$WORK/empty.play"
	# The uninstaller hands over to a copy of itself, which needs the display until its last page, so wait for that page, not for the server.
	timeout 150 xvfb-run -a -s "-screen 0 1024x768x24" bash -c 'wine "$1\\UNINST.EXE" /U "$1" /PLAY "$2" /DUMP "$3"; for _ in $(seq 90); do grep -q "^== done" "$3" 2> /dev/null && break; sleep 1; done; sleep 1' bash "$wdir" "$WORK/empty.play" "$WORK/$project.undump" > /dev/null 2>&1 || true
	local marker
	marker="$(find "$WINEPREFIX/drive_c/users" -name li-pre-uninstall-ran.txt | head -1)"
	[ -n "$marker" ] || fail "$project: the program to run first did not run"
	[ "$(tr -d '\r\n' < "$marker")" = "/quit files-present" ] || fail "$project: the program ran as '$(cat "$marker")', not '/quit files-present'"
	echo "wine-e2e: $project: the program ran first, with /quit, while the product's files were still there"
	[ -f "$dir/HELPER.LOG" ] || fail "$project: the locked file is gone (it was not locked)"
	[ ! -e "$dir/HELPER.EXE" ] && [ ! -e "$dir/HELPER.INI" ] && [ ! -e "$dir/INSTALL.LIR" ] && [ ! -e "$dir/UNINST.EXE" ] || fail "$project: the uninstall left files: $(ls "$dir")"
	[ -z "$(find "$WINEPREFIX/drive_c/users" -name '*Helper Sample*.lnk')" ] || fail "$project: a shortcut is still there"
	[ -z "$(reg "$id" /v DisplayName)" ] || fail "$project: the registry entry is still there"
	echo "wine-e2e: $project: every other file, all three shortcuts (the Startup one included) and the registry entry are gone"
	local pending
	pending="$(wine reg query 'HKLM\System\CurrentControlSet\Control\Session Manager' /v PendingFileRenameOperations 2>&1 | tr -d '\r' || true)"
	grep -qi 'Helper Sample.HELPER.LOG' <<< "$pending" || { echo "$pending"; fail "$project: PendingFileRenameOperations does not list HELPER.LOG"; }
	echo "wine-e2e: $project: PendingFileRenameOperations lists the locked HELPER.LOG, so Windows removes it at the next restart"
	# With --shots, the receipt the install wrote and the pages the uninstall logged are kept beside the pictures.
	if [ -n "$SHOTS" ]; then
		cp "$WORK/$project.dump" "$SHOTS/$project-install-dump.txt"
		cp "$WORK/$project.undump" "$SHOTS/$project-uninstall-dump.txt"
		printf '%s\n' "$pending" > "$SHOTS/$project-pending-file-rename-operations.txt"
		[ ! -f "$WORK/$project-INSTALL.LIR" ] || cp "$WORK/$project-INSTALL.LIR" "$SHOTS/$project-INSTALL.LIR"
	fi
	# Stops the holder: every Wine process of this scratch prefix, and no other.
	wineserver -k || true
	wait "$holder" || true
	grep -qi '^notice: removed at restart: .*HELPER.LOG' "$WORK/$project.undump" || { grep '^notice:\|^report:' "$WORK/$project.undump" || true; fail "$project: the log has no restart line"; }
	grep -q '^report: 1 file is still in use. Windows will remove it the next time it starts.' "$WORK/$project.undump" || fail "$project: the person was not told about the restart"
	echo "wine-e2e: $project: the uninstall told the person: 1 file is still in use, removed the next time Windows starts"
}

# What the installer shows of the product: Planboard in a copy that names a readme, a home page and a support page. The window says "Planboard Setup" and, to remove,
# "Planboard Uninstall"; Add/Remove Programs holds the icon, the size, the date and the links as typed values, and no Modify or Repair; the Start menu folder
# holds "Uninstall Planboard" (the uninstaller's icon, group 2) and "Read me"; and the uninstall takes all of it away. With --shots, the title bar of the
# setup window and of the uninstall window are captured from a Wine desktop, where Wine draws the caption and the window's icon.
run_identity() {
	local project=planboard id=hq.liminal.planboard name="Planboard"
	local copy="$WORK/$project-identity" out="$WORK/$project-identity-out" play="$WORK/$project-identity.play"
	rm -rf "$copy"
	cp -r "$ROOT/examples/$project" "$copy"
	sed -i 's|^licence   = "LICENCE.TXT"|&\nhomepage  = "https://example.org/planboard"\nsupport   = "https://example.org/planboard/help"\nreadme    = "{install}/docs/GETTING-STARTED.md"|' "$copy/installer/installer.toml"
	"$LIMINST" build -C "$copy" -t windows-x86 --version 1.0.0 -o "$out" --win32-runtime "$HERE/dist/SETUP.EXE" > /dev/null
	printf 'licence choose licence.accepted yes\n' > "$play"
	win "$out/win32" SETUP.EXE /PLAY "$play" /DUMP "$WORK/identity.dump" || fail "identity: SETUP.EXE did not finish ok"
	local pf="$WINEPREFIX/drive_c/Program Files (x86)"
	[ -d "$pf/$name" ] || pf="$WINEPREFIX/drive_c/Program Files"
	local dir="$pf/$name" wdir="C:\\Program Files (x86)\\$name"
	[ -d "$WINEPREFIX/drive_c/Program Files (x86)/$name" ] || wdir="C:\\Program Files\\$name"
	[ -f "$dir/planboard.exe" ] || fail "identity: nothing was installed in $dir"
	grep -q '^caption: Planboard Setup$' <(tr -d '\r' < "$WORK/identity.dump") || fail "identity: the window's caption is not 'Planboard Setup'"
	local values
	values="$(reg "$id")"
	[ -z "$SHOTS" ] || printf '%s\n' "$values" > "$SHOTS/identity-registry.txt"
	local want
	for want in "DisplayIcon *REG_SZ *.*planboard.exe,0$" "InstallDate *REG_SZ *[0-9]{8}$" "URLInfoAbout *REG_SZ *https://example.org/planboard$" \
		"HelpLink *REG_SZ *https://example.org/planboard/help$" "Readme *REG_SZ *.*docs.GETTING-STARTED.md$" "EstimatedSize *REG_DWORD *0x[0-9a-f]+$" \
		"NoModify *REG_DWORD *0x1$" "NoRepair *REG_DWORD *0x1$"; do
		grep -Eq "$want" <<< "$values" || { echo "$values"; fail "identity: Add/Remove Programs has no value matching $want"; }
	done
	local size
	size="$(sed -n 's/^ *EstimatedSize *REG_DWORD *0x\([0-9a-f]*\)$/\1/p' <<< "$values")"
	[ "$((16#$size))" -ge 1 ] || fail "identity: EstimatedSize is $size"
	echo "wine-e2e: identity: the entry has DisplayIcon, InstallDate, both links and the readme, and EstimatedSize, NoModify and NoRepair as REG_DWORD"
	local un rd
	un="$(find "$WINEPREFIX/drive_c/users" -name "Uninstall $name.lnk" -path "*Programs/$name/*" | head -1)"
	rd="$(find "$WINEPREFIX/drive_c/users" -name 'Read me.lnk' -path "*Programs/$name/*" | head -1)"
	[ -n "$un" ] && [ -n "$rd" ] || fail "identity: the Start menu folder has no 'Uninstall $name' or no 'Read me'"
	# The icon location of a shell link: the header's IconIndex and the string data's icon path.
	lnk_icon() { python3 -I - "$1" << 'PY'
import struct, sys
d = open(sys.argv[1], "rb").read()
flags, = struct.unpack_from("<I", d, 20)
index, = struct.unpack_from("<i", d, 56)
at = 76
if flags & 1:
    at += 2 + struct.unpack_from("<H", d, at)[0]
if flags & 2:
    at += struct.unpack_from("<I", d, at)[0]
unicode = bool(flags & 0x80)
strings = {}
for bit, name in ((4, "name"), (8, "relative"), (16, "work"), (32, "args"), (64, "icon")):
    if flags & bit:
        n, = struct.unpack_from("<H", d, at)
        at += 2
        step = 2 if unicode else 1
        raw = d[at:at + n * step]
        at += n * step
        strings[name] = raw.decode("utf-16le" if unicode else "latin-1")
print(strings.get("icon", "").replace("\0", ""), index)
PY
	}
	local icon
	icon="$(lnk_icon "$un")"
	grep -Eqi 'UNINST\.EXE 1$' <<< "$icon" || fail "identity: the Uninstall shortcut's icon is '$icon', not UNINST.EXE and index 1"
	echo "wine-e2e: identity: 'Uninstall $name' shows $icon"
	[ -z "$SHOTS" ] || { printf 'Uninstall %s.lnk: icon %s\n' "$name" "$icon" > "$SHOTS/identity-shortcuts.txt"; cp "$un" "$SHOTS/identity-uninstall.lnk"; cp "$rd" "$SHOTS/identity-readme.lnk"; }
	tr -d '\r' < "$dir/INSTALL.LIR" | grep -q "^S .*Programs.$name.Uninstall $name.lnk$" || fail "identity: the receipt has no S record for the Uninstall shortcut"
	tr -d '\r' < "$dir/INSTALL.LIR" | grep -q "^S .*Programs.$name.Read me.lnk$" || fail "identity: the receipt has no S record for the Read me shortcut"
	echo "wine-e2e: identity: 'Read me' and 'Uninstall $name' are in the folder and in the receipt"
	if [ -n "$SHOTS" ] && command -v import > /dev/null; then
		# Wine's own desktop draws the caption and the window's icon, which an unmanaged X window does not have.
		timeout 90 xvfb-run -a -s "-screen 0 800x600x24" bash -c 'cd "$1"; wine explorer /desktop=li,800x600 "$(winepath -w "$PWD/SETUP.EXE")" > /dev/null 2>&1 & sleep 25; import -window root "$2"; wineserver -k' bash "$out/win32" "$SHOTS/identity-setup-desktop.png" || true
	fi
	printf '' > "$WORK/empty.play"
	local run_uninstall='wine explorer /desktop=li,800x600 "$1\\UNINST.EXE" /U "$1" > /dev/null 2>&1 & sleep 12; import -window root "$2"; wineserver -k'
	if [ -n "$SHOTS" ] && command -v import > /dev/null; then
		timeout 60 xvfb-run -a -s "-screen 0 800x600x24" bash -c "$run_uninstall" bash "$wdir" "$SHOTS/identity-uninstall-desktop.png" || true
	fi
	win "$WORK" "$wdir\\UNINST.EXE" /U "$wdir" /PLAY "$WORK/empty.play" /DUMP "$WORK/identity.undump" || true
	grep -q '^caption: Planboard Uninstall$' <(tr -d '\r' < "$WORK/identity.undump") || fail "identity: the uninstall window's caption is not 'Planboard Uninstall'"
	[ ! -d "$dir" ] || fail "identity: the uninstall left the install folder"
	[ -z "$(find "$WINEPREFIX/drive_c/users" -name '*.lnk' -path "*Programs/$name/*")" ] || fail "identity: a Start menu shortcut is still there"
	[ -z "$(find "$WINEPREFIX/drive_c/users" -type d -name "$name" -path '*Programs*')" ] || fail "identity: the Start menu folder is still there"
	[ -z "$(reg "$id" /v DisplayName)" ] || fail "identity: the registry entry is still there"
	echo "wine-e2e: identity: the window says Planboard Setup and Planboard Uninstall; the uninstall removed the shortcuts, the folder and the entry"
}

# The modern look: Lt. Fizz in a copy whose Windows 95 target says `[target.win32]`. Wine reports Windows 10, so `auto` and `modern` turn every part on (15),
# `accent = "theme"` leaves out the banner colour (7), and the pages the controls show are the same words as the classic run's.
run_look() {
	local look="$1" accent="$2" parts="$3"
	local project=lt-fizz name="Lieutenant Fizz — Episode One"
	local copy="$WORK/$project-$look" out="$WORK/$project-$look-out" play="$WORK/$project-$look.play"
	rm -rf "$copy"
	cp -r "$ROOT/examples/$project" "$copy"
	python3 -I - "$copy/installer/installer.toml" "$look" "$accent" << 'PY'
import sys
path, look, accent = sys.argv[1:]
text = open(path).read()
marker = 'outputs  = ["floppy-1440", "zip"]\n\n[[target]]\nid       = "windows-x86_64"'
assert marker in text
table = 'outputs  = ["floppy-1440", "zip"]\n\n[target.win32]\nlook   = "%s"\naccent = "%s"\n\n[[target]]\nid       = "windows-x86_64"' % (look, accent)
open(path, "w").write(text.replace(marker, table, 1))
PY
	"$LIMINST" build -C "$copy" -t windows-x86 --version 1.0.0 -o "$out" --win32-runtime "$HERE/dist/SETUP.EXE" > /dev/null
	printf 'licence choose licence.accepted yes\n' > "$play"
	win "$out/win32" SETUP.EXE /PLAY "$play" /DUMP "$WORK/look-$look.dump" || fail "look $look: SETUP.EXE did not finish ok"
	diff <(norm "$WORK/look-$look.dump") <(norm "$ROOT/crates/li-retro-build/tests/golden/win32/$project.pages.txt" | grep -v '^$') > "$WORK/look-$look.diff" || { cat "$WORK/look-$look.diff"; fail "look $look: the pages differ from the golden"; }
	[ "$(grep -c "^look: $parts " <(tr -d '\r' < "$WORK/look-$look.dump"))" = 1 ] || fail "look $look: the window did not take parts $parts: $(grep '^look:' "$WORK/look-$look.dump")"
	local dir="$WINEPREFIX/drive_c/Program Files (x86)/$name"
	local wdir="C:\\Program Files (x86)\\$name"
	[ -d "$dir" ] || { dir="$WINEPREFIX/drive_c/Program Files/$name"; wdir="C:\\Program Files\\$name"; }
	[ -f "$dir/FIZZ.EXE" ] || fail "look $look: nothing was installed in $dir"
	printf '' > "$WORK/empty.play"
	win "$WORK" "$wdir\\UNINST.EXE" /U "$wdir" /PLAY "$WORK/empty.play" /DUMP "$WORK/look-$look.undump" || true
	[ ! -d "$dir" ] || fail "look $look: the uninstall left the install folder"
	[ "$(grep -c "^look: $parts " <(tr -d '\r' < "$WORK/look-$look.undump"))" = 1 ] || fail "look $look: the uninstaller did not take parts $parts: $(grep '^look:' "$WORK/look-$look.undump")"
	echo "wine-e2e: look $look (accent $accent): the same pages as the classic run; the window took parts $parts for the install and the uninstall"
}

# The one-file setup (D231, D232): Lt. Fizz's web target with a classic fallback, the first stage in front, and stand-ins for the runner (Wine's cmd.exe, which
# returns the exit code and shows the arguments arrived, and a program that ends with exit code 4). Wine has no WebView2, so the classic setup runs; a stand-in
# `pv` key makes the modern program run; `/CLASSIC` and `/MODERN` override; exit code 4 falls back. `/ELEVATED` stands in for an elevated run.
run_composite() {
	local project=lt-fizz name="Lieutenant Fizz — Episode One"
	local copy="$WORK/$project-one" cmd="$WINEPREFIX/drive_c/windows/system32/cmd.exe"
	win "$WORK" cmd /c exit 0 || true
	[ -f "$cmd" ] || fail "composite: no cmd.exe in the prefix"
	rm -rf "$copy"
	cp -r "$ROOT/examples/$project" "$copy"
	sed -i 's/^renderer = "web"$/renderer = "web"\nfallback = "windows-x86:win32-classic"/' "$copy/installer/installer.toml"
	grep -q '^fallback' "$copy/installer/installer.toml" || fail "composite: could not add a fallback"
	python3 -I "$HERE/tools/exit-code-exe.py" 4 "$WORK/exit4.exe"
	local variant exe out
	for variant in cmd exit4; do
		[ "$variant" = cmd ] && exe="$cmd" || exe="$WORK/exit4.exe"
		out="$WORK/composite-$variant"
		"$LIMINST" build -C "$copy" -t windows-x86_64:web --version 1.0.0 -o "$out" --web-runner "$exe" --win32-runtime "$HERE/dist/SETUP.EXE" --output web --output setup-exe > /dev/null
		[ -f "$out/lt-fizz-1.0.0-setup.exe" ] || fail "composite: no setup.exe was built"
	done
	local setup="$WORK/composite-cmd/lt-fizz-1.0.0-setup.exe" dir="$WINEPREFIX/drive_c/Program Files (x86)/$name"
	local stub_len
	stub_len="$(python3 -I - "$setup" << 'PY'
import struct, sys
d = open(sys.argv[1], "rb").read()
assert d[-48:-40] == b"LISETUP2"
print(struct.unpack("<Q", d[-40:-32])[0])
PY
)"
	left() { find "$WINEPREFIX/drive_c/users" -name 'liminal-setup-*' | head -1; }
	# Windows 11 without WebView2 (Wine): the classic setup runs from the pack inside the file.
	printf 'licence choose licence.accepted yes\n' > "$WORK/composite.play"
	win "$WORK/composite-cmd" lt-fizz-1.0.0-setup.exe /ELEVATED /PLAY "$WORK/composite.play" /DUMP "$WORK/composite.dump" || fail "composite: the classic setup did not finish ok"
	[ -d "$dir" ] || dir="$WINEPREFIX/drive_c/Program Files/$name"
	[ -f "$dir/FIZZ.EXE" ] || fail "composite: nothing was installed by the classic path"
	[ "$(wc -c < "$dir/UNINST.EXE")" = "$stub_len" ] || fail "composite: UNINST.EXE is $(wc -c < "$dir/UNINST.EXE") bytes, not the stub's $stub_len"
	echo "wine-e2e: composite: no WebView2, so the classic setup installed from inside the file; UNINST.EXE is the stub alone ($stub_len bytes)"
	local wdir="C:\\Program Files (x86)\\$name"
	[ -d "$WINEPREFIX/drive_c/Program Files (x86)/$name" ] || wdir="C:\\Program Files\\$name"
	printf '' > "$WORK/empty.play"
	win "$WORK" "$wdir\\UNINST.EXE" /U "$wdir" /PLAY "$WORK/empty.play" /DUMP "$WORK/composite.undump" || true
	[ ! -d "$dir" ] || fail "composite: the uninstall left the install folder"
	echo "wine-e2e: composite: the uninstall (started with no /ELEVATED) removed the install"
	# /CLASSIC with WebView2 present, and a stand-in pv for the modern program.
	wine reg add "HKCU\\Software\\Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" /v pv /d 120.0.0.1 /f > /dev/null 2>&1
	local code=0
	(cd "$WORK/composite-cmd" && timeout 120 xvfb-run -a wine lt-fizz-1.0.0-setup.exe /ELEVATED /c exit 7 > /dev/null 2>&1) || code=$?
	[ "$code" = 7 ] || fail "composite: with WebView2 the runner's exit code 7 came back as $code"
	[ -z "$(left)" ] || fail "composite: the unpacked folder was left: $(left)"
	echo "wine-e2e: composite: a stand-in pv runs the modern program with the arguments, returns its exit code (7) and removes its folder"
	code=0
	(cd "$WORK/composite-exit4" && timeout 120 xvfb-run -a -s "-screen 0 1024x768x24" bash -c 'wine lt-fizz-1.0.0-setup.exe /ELEVATED /PLAY "$1" /DUMP "$2"; rc=$?; wineserver -w; exit $rc' bash "$WORK/composite.play" "$WORK/composite4.dump" > /dev/null 2>&1) || code=$?
	[ "$code" = 0 ] && [ -f "$dir/FIZZ.EXE" ] || fail "composite: exit code 4 did not fall back to the classic setup (rc $code)"
	echo "wine-e2e: composite: a modern program that ends with exit code 4 is followed by the classic setup"
	win "$WORK" "$wdir\\UNINST.EXE" /U "$wdir" /PLAY "$WORK/empty.play" /DUMP "$WORK/composite.undump" || true
	[ ! -d "$dir" ] || fail "composite: the second uninstall left the install folder"
	code=0
	(cd "$WORK/composite-exit4" && timeout 120 xvfb-run -a wine lt-fizz-1.0.0-setup.exe /ELEVATED /MODERN > /dev/null 2>&1) || code=$?
	[ "$code" = 4 ] || fail "composite: /MODERN with exit code 4 returned $code, not 4"
	echo "wine-e2e: composite: /MODERN does not fall back"
	wine reg delete "HKCU\\Software\\Microsoft\\EdgeUpdate\\Clients\\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" /f > /dev/null 2>&1 || true
	code=0
	(cd "$WORK/composite-cmd" && timeout 120 xvfb-run -a wine lt-fizz-1.0.0-setup.exe /ELEVATED /MODERN /c exit 9 > /dev/null 2>&1) || code=$?
	[ "$code" = 9 ] || fail "composite: /MODERN without WebView2 returned $code, not 9"
	echo "wine-e2e: composite: /MODERN runs the modern program without WebView2"
	# `[target.window] webview2` (WP-RTO-12): the setting rides in the trailer's byte 41. Wine has no WebView2 and no curl.exe, and the address is
	# one that cannot be fetched, so no test touches the network.
	export LISETUP_WEBVIEW2_URL="file:///no/such/bootstrapper.exe"
	local word fallback_line='fallback = "windows-x86:win32-classic"'
	for word in require bootstrap bootstrap-alone; do
		local wcopy="$WORK/$project-$word" wout="$WORK/composite-$word"
		rm -rf "$wcopy"
		cp -r "$ROOT/examples/$project" "$wcopy"
		case "$word" in
			bootstrap-alone) sed -i 's/^renderer = "web"$/renderer = "web"\nwindow.webview2 = "bootstrap"/' "$wcopy/installer/installer.toml" ;;
			*) sed -i "s/^renderer = \"web\"\$/renderer = \"web\"\n$fallback_line\nwindow.webview2 = \"$word\"/" "$wcopy/installer/installer.toml" ;;
		esac
		"$LIMINST" build -C "$wcopy" -t windows-x86_64:web --version 1.0.0 -o "$wout" --web-runner "$cmd" --win32-runtime "$HERE/dist/SETUP.EXE" --output web --output setup-exe > /dev/null
		[ -f "$wout/lt-fizz-1.0.0-setup.exe" ] || fail "composite: no $word setup.exe was built"
	done
	code=0
	(cd "$WORK/composite-require" && timeout 120 xvfb-run -a wine lt-fizz-1.0.0-setup.exe /ELEVATED /DUMP "$WORK/require.dump" > /dev/null 2>&1) || code=$?
	[ "$code" = 1 ] || fail "composite: webview2 = require ended with $code, not 1"
	grep -q 'requires Microsoft Edge WebView2' "$WORK/require.dump" || fail "composite: webview2 = require did not name WebView2: $(cat "$WORK/require.dump" 2>&1)"
	[ ! -f "$dir/FIZZ.EXE" ] || fail "composite: webview2 = require ran the classic setup"
	echo "wine-e2e: composite: webview2 = require names WebView2, exits 1 and does not run the classic setup although the file carries one"
	code=0
	(cd "$WORK/composite-bootstrap" && timeout 120 xvfb-run -a -s "-screen 0 1024x768x24" bash -c 'wine lt-fizz-1.0.0-setup.exe /ELEVATED /PLAY "$1" /DUMP "$2"; rc=$?; wineserver -w; exit $rc' bash "$WORK/composite.play" "$WORK/bootstrap.dump" > /dev/null 2>&1) || code=$?
	[ "$code" = 0 ] && [ -f "$dir/FIZZ.EXE" ] || fail "composite: webview2 = bootstrap with no way to fetch did not fall back to the classic setup (rc $code)"
	[ -z "$(find "$WINEPREFIX/drive_c/users" -name 'liminal-webview2-*' | head -1)" ] || fail "composite: a fetched bootstrapper was left in the temporary folder"
	echo "wine-e2e: composite: webview2 = bootstrap that cannot fetch it runs the classic setup and leaves nothing behind"
	win "$WORK" "$wdir\\UNINST.EXE" /U "$wdir" /PLAY "$WORK/empty.play" /DUMP "$WORK/composite.undump" || true
	[ ! -d "$dir" ] || fail "composite: the uninstall after the bootstrap run left the install folder"
	code=0
	(cd "$WORK/composite-bootstrap-alone" && timeout 120 xvfb-run -a wine lt-fizz-1.0.0-setup.exe /ELEVATED /DUMP "$WORK/alone.dump" > /dev/null 2>&1) || code=$?
	[ "$code" = 1 ] || fail "composite: webview2 = bootstrap with no fallback and no fetch ended with $code, not 1"
	grep -q 'could not install Microsoft Edge WebView2' "$WORK/alone.dump" || fail "composite: the failed bootstrap did not say so: $(cat "$WORK/alone.dump" 2>&1)"
	echo "wine-e2e: composite: webview2 = bootstrap with no fallback and no fetch says so and exits 1"
	unset LISETUP_WEBVIEW2_URL
}

# The one-file setup of a `canvas` target (WP-RTO-11e), with stand-ins for the canvas runner as above. It needs no WebView2, so on Wine's 64-bit Windows 10 or
# later the first stage starts the modern program; `/CLASSIC` runs the pack in the file and exit code 4 falls back. High contrast is not tested here (Wine does
# not answer the query with a setting a test can change); `li-retro`'s host tests cover the choice.
run_composite_canvas() {
	local project=lt-fizz name="Lieutenant Fizz — Episode One"
	local copy="$WORK/$project-canvas" cmd="$WINEPREFIX/drive_c/windows/system32/cmd.exe"
	win "$WORK" cmd /c exit 0 || true
	[ -f "$cmd" ] || fail "canvas: no cmd.exe in the prefix"
	rm -rf "$copy"
	cp -r "$ROOT/examples/$project" "$copy"
	printf '\n[[target]]\nid = "windows-x86_64"\nrenderer = "canvas"\ntheme = "fizz-modern"\nfallback = "windows-x86:win32-classic"\noutputs = ["setup-exe"]\n' >> "$copy/installer/installer.toml"
	python3 -I "$HERE/tools/exit-code-exe.py" 4 "$WORK/exit4.exe"
	local variant exe out
	for variant in cmd exit4; do
		[ "$variant" = cmd ] && exe="$cmd" || exe="$WORK/exit4.exe"
		out="$WORK/canvas-$variant"
		"$LIMINST" build -C "$copy" -t windows-x86_64:canvas --version 1.0.0 -o "$out" --canvas-runner "$exe" --win32-runtime "$HERE/dist/SETUP.EXE" > /dev/null
		[ -f "$out/lt-fizz-1.0.0-setup.exe" ] || fail "canvas: no setup.exe was built"
	done
	python3 -I - "$WORK/canvas-cmd/lt-fizz-1.0.0-setup.exe" << 'PY' || fail "canvas: the trailer does not say runtime 3"
import sys
d = open(sys.argv[1], "rb").read()
sys.exit(0 if d[-48:-40] == b"LISETUP2" and d[-8] == 3 else 1)
PY
	local dir="$WINEPREFIX/drive_c/Program Files (x86)/$name" code=0
	left() { find "$WINEPREFIX/drive_c/users" -name 'liminal-setup-*' | head -1; }
	(cd "$WORK/canvas-cmd" && timeout 120 xvfb-run -a wine lt-fizz-1.0.0-setup.exe /ELEVATED /c exit 7 > /dev/null 2>&1) || code=$?
	[ "$code" = 7 ] || fail "canvas: the runner's exit code 7 came back as $code"
	[ -z "$(left)" ] || fail "canvas: the unpacked folder was left: $(left)"
	echo "wine-e2e: canvas: with no WebView2 the first stage runs the modern program, returns its exit code (7) and removes its folder"
	printf 'licence choose licence.accepted yes\n' > "$WORK/composite.play"
	printf '' > "$WORK/empty.play"
	local how setup_dir
	for how in classic exit4; do
		local switch=/CLASSIC
		setup_dir="$WORK/canvas-cmd"
		[ "$how" = exit4 ] && switch="" setup_dir="$WORK/canvas-exit4"
		code=0
		(cd "$setup_dir" && timeout 120 xvfb-run -a -s "-screen 0 1024x768x24" bash -c 'wine lt-fizz-1.0.0-setup.exe /ELEVATED $3 /PLAY "$1" /DUMP "$2"; rc=$?; wineserver -w; exit $rc' bash "$WORK/composite.play" "$WORK/canvas-$how.dump" "$switch" > /dev/null 2>&1) || code=$?
		dir="$WINEPREFIX/drive_c/Program Files (x86)/$name"
		[ -d "$dir" ] || dir="$WINEPREFIX/drive_c/Program Files/$name"
		[ "$code" = 0 ] && [ -f "$dir/FIZZ.EXE" ] || fail "canvas: $how did not install with the classic setup (rc $code)"
		local wdir="C:\\Program Files (x86)\\$name"
		[ -d "$WINEPREFIX/drive_c/Program Files (x86)/$name" ] || wdir="C:\\Program Files\\$name"
		win "$WORK" "$wdir\\UNINST.EXE" /U "$wdir" /PLAY "$WORK/empty.play" /DUMP "$WORK/canvas.undump" || true
		[ ! -d "$dir" ] || fail "canvas: the uninstall after $how left the install folder"
	done
	echo "wine-e2e: canvas: /CLASSIC, and a modern program that ends with exit code 4, run the classic setup from the file"
	code=0
	(cd "$WORK/canvas-exit4" && timeout 120 xvfb-run -a wine lt-fizz-1.0.0-setup.exe /ELEVATED /MODERN > /dev/null 2>&1) || code=$?
	[ "$code" = 4 ] || fail "canvas: /MODERN with exit code 4 returned $code, not 4"
	echo "wine-e2e: canvas: /MODERN does not fall back"
}

# An install over an earlier one carries the earlier receipt's records into its own. `upgrade`: 1.0.0 with the bonus levels and the .FZS type, then 1.1.0 with
# its defaults. `reinstall`: 1.0.0 twice with the same choices, so the second run finds every folder already there. Either way the uninstall that follows
# must leave nothing of the product: no file, no folder, no Start menu folder, no .fzs type and no Add/Remove Programs entry. The uninstaller's own copy in
# the temporary folder is left for the next restart (PendingFileRenameOperations, as Wine reports Windows NT; Windows 9x gets WININIT.INI), which Wine
# carries out when its next session starts. `read-only`: the reinstall with both setups' files read-only, as on a CD or an ISO; the first install's UNINST.EXE
# must be writable, and is then made read-only, as an older setup left it, before the second install copies over it (Windows error 5 before the fix).
run_over() {
	local kind="$1" project=lt-fizz id=hq.liminal.lt-fizz name="Lieutenant Fizz — Episode One" prog=hq.liminal.lt-fizz.fzs
	local second=1.0.0 out="$WORK/over-$kind"
	[ "$kind" = upgrade ] && second=1.1.0
	"$LIMINST" build -C "$ROOT/examples/$project" -t windows-x86 --version 1.0.0 -o "$out-1" --win32-runtime "$HERE/dist/SETUP.EXE" > /dev/null
	"$LIMINST" build -C "$ROOT/examples/$project" -t windows-x86 --version "$second" -o "$out-2" --win32-runtime "$HERE/dist/SETUP.EXE" > /dev/null
	printf 'licence choose licence.accepted yes\ncomponents toggle bonus\ncomponents toggle savegames\n' > "$out-1.play"
	if [ "$kind" = upgrade ]; then printf 'licence choose licence.accepted yes\n' > "$out-2.play"; else cp "$out-1.play" "$out-2.play"; fi
	[ "$kind" != read-only ] || chmod a-w "$out-1/win32/SETUP.EXE" "$out-1/win32/SETUP.LPK" "$out-2/win32/SETUP.EXE" "$out-2/win32/SETUP.LPK"
	win "$out-1/win32" SETUP.EXE /PLAY "$out-1.play" /DUMP "$out-1.dump" || fail "$kind: the first SETUP.EXE did not finish ok"
	local dir="$WINEPREFIX/drive_c/Program Files (x86)/$name" wdir="C:\\Program Files (x86)\\$name"
	[ -d "$dir" ] || { dir="$WINEPREFIX/drive_c/Program Files/$name"; wdir="C:\\Program Files\\$name"; }
	[ -f "$dir/BONUS/BONUS1.LVL" ] || fail "$kind: the first install has no bonus level"
	[ "$(cls .fzs)" = "$prog" ] || fail "$kind: the first install did not register .fzs"
	cp "$dir/INSTALL.LIR" "$out-first.lir"
	if [ "$kind" = read-only ]; then
		[ -w "$dir/UNINST.EXE" ] || fail "$kind: the uninstaller copied from a read-only setup is read-only"
		chmod a-w "$dir/UNINST.EXE"
		echo "wine-e2e: $kind: the uninstaller copied from a read-only setup is writable (made read-only again for the second install)"
	fi
	win "$out-2/win32" SETUP.EXE /PLAY "$out-2.play" /DUMP "$out-2.dump" || fail "$kind: the second SETUP.EXE did not finish ok"
	local lir
	lir="$(tr -d '\r' < "$dir/INSTALL.LIR")"
	grep -q "^version=$second$" <<< "$lir" || fail "$kind: the receipt is not version $second"
	grep -q '^F BONUS\\BONUS1.LVL ' <<< "$lir" && grep -q "^A fzs|$prog|" <<< "$lir" && grep -q '^D BONUS$' <<< "$lir" && grep -q '^D \.$' <<< "$lir" \
		&& grep -q "^D .*Programs.$name$" <<< "$lir" || { echo "$lir"; fail "$kind: the receipt lost what the first install made"; }
	[ "$(grep -c '^F FIZZ.EXE ' <<< "$lir")" = 1 ] || fail "$kind: the receipt lists FIZZ.EXE more than once"
	echo "wine-e2e: $kind: the $second receipt keeps the first install's bonus level, .fzs type and folders, each once"
	if [ -n "$SHOTS" ]; then
		cp "$out-first.lir" "$SHOTS/$kind-first-INSTALL.LIR"
		cp "$dir/INSTALL.LIR" "$SHOTS/$kind-second-INSTALL.LIR"
	fi
	printf '' > "$WORK/empty.play"
	win "$WORK" "$wdir\\UNINST.EXE" /U "$wdir" /PLAY "$WORK/empty.play" /DUMP "$out.undump" || true
	[ ! -d "$dir" ] || fail "$kind: the uninstall left $(cd "$dir" && find . | tr '\n' ' ')"
	[ -z "$(find "$WINEPREFIX/drive_c/users" -path "*Programs/$name*")" ] || fail "$kind: the uninstall left the Start menu folder: $(find "$WINEPREFIX/drive_c/users" -path "*Programs/$name*")"
	[ -z "$(cls .fzs)" ] && [ -z "$(cls "$prog")" ] || fail "$kind: the uninstall left the .fzs type ('$(cls .fzs)', '$(cls "$prog")')"
	[ -z "$(reg "$id" /v DisplayName)" ] || fail "$kind: the registry entry is still there"
	echo "wine-e2e: $kind: the uninstall removed the bonus level, every folder, the Start menu folder, .fzs and the entry"
	# Wine carries out PendingFileRenameOperations when its next session starts, as Windows does at a restart, and the checks above started one.
	[ -z "$(find "$WINEPREFIX/drive_c" -iname 'LISETUP*.EXE')" ] || fail "$kind: the uninstaller's temporary copy is still there: $(find "$WINEPREFIX/drive_c" -iname 'LISETUP*.EXE')"
	echo "wine-e2e: $kind: the uninstaller's temporary copy was removed at the next start"
}

# The finish page's "Launch" item: a copy of Lt. Fizz whose FIZZ.EXE is a tiny program that creates C:\li-launched.txt. Left unticked nothing starts; ticked,
# the program starts once the finish page closes.
run_launch() {
	local project=lt-fizz name="Lieutenant Fizz — Episode One"
	local copy="$WORK/$project-launch" out="$WORK/$project-launch-out" marker="$WINEPREFIX/drive_c/li-launched.txt"
	rm -rf "$copy"
	cp -r "$ROOT/examples/$project" "$copy"
	python3 -I "$HERE/tools/exit-code-exe.py" 0 "$copy/installer/dist/windows-x86/FIZZ.EXE" 'C:\li-launched.txt'
	"$LIMINST" build -C "$copy" -t windows-x86 --version 1.0.0 -o "$out" --win32-runtime "$HERE/dist/SETUP.EXE" > /dev/null
	local tick
	for tick in no yes; do
		printf 'licence choose licence.accepted yes\n' > "$WORK/launch.play"
		[ "$tick" = no ] || printf 'done toggle launch\n' >> "$WORK/launch.play"
		rm -f "$marker"
		win "$out/win32" SETUP.EXE /PLAY "$WORK/launch.play" /DUMP "$WORK/launch-$tick.dump" || fail "launch: SETUP.EXE did not finish ok"
		if [ "$tick" = yes ]; then
			[ -f "$marker" ] || fail "launch: ticked, the product's program did not start"
			echo "wine-e2e: launch: ticked, FIZZ.EXE started after the finish page"
		else
			[ ! -f "$marker" ] || fail "launch: unticked, the product's program started"
			echo "wine-e2e: launch: unticked, nothing started"
		fi
		local dir="$WINEPREFIX/drive_c/Program Files (x86)/$name" wdir="C:\\Program Files (x86)\\$name"
		[ -d "$dir" ] || { dir="$WINEPREFIX/drive_c/Program Files/$name"; wdir="C:\\Program Files\\$name"; }
		printf '' > "$WORK/empty.play"
		win "$WORK" "$wdir\\UNINST.EXE" /U "$wdir" /PLAY "$WORK/empty.play" /DUMP "$WORK/launch.undump" || true
		[ ! -d "$dir" ] || fail "launch: the uninstall left the install folder"
	done
	rm -f "$marker"
}

# The uninstaller waits for its temporary copy (D252): when UNINST.EXE returns, the uninstall is finished and its exit code is the copy's. The check runs the
# moment the first program ends, before `wineserver -w` waits for anything it left behind: what is gone then, and what a helper removes a moment later.
# A cancel on the confirm page ends with 3, as a setup does.
run_uninstall_wait() {
	local project=lt-fizz id=hq.liminal.lt-fizz name="Lieutenant Fizz — Episode One" out="$WORK/uwait"
	"$LIMINST" build -C "$ROOT/examples/$project" -t windows-x86 --version 1.0.0 -o "$out" --win32-runtime "$HERE/dist/SETUP.EXE" > /dev/null
	printf 'licence choose licence.accepted yes\n' > "$WORK/uwait.play"
	win "$out/win32" SETUP.EXE /PLAY "$WORK/uwait.play" /DUMP "$WORK/uwait.dump" || fail "uninstall wait: SETUP.EXE did not finish ok"
	local dir="$WINEPREFIX/drive_c/Program Files (x86)/$name" wdir="C:\\Program Files (x86)\\$name"
	[ -d "$dir" ] || { dir="$WINEPREFIX/drive_c/Program Files/$name"; wdir="C:\\Program Files\\$name"; }
	[ -f "$dir/UNINST.EXE" ] || fail "uninstall wait: nothing was installed in $dir"
	local mode want state_at_exit state_after
	local extra=""
	for mode in cancel remove silent; do
		rm -f "$WORK/uwait.state"
		if [ ! -f "$dir/UNINST.EXE" ]; then
			win "$out/win32" SETUP.EXE /PLAY "$WORK/uwait.play" /DUMP "$WORK/uwait.dump" || fail "uninstall wait: SETUP.EXE did not finish ok"
		fi
		extra=""
		[ "$mode" != silent ] || extra="/S"
		# A read-only UNINST.EXE (a setup that ran from a CD) still gives a writable temporary copy.
		[ "$mode" != remove ] || chmod a-w "$dir/UNINST.EXE"
		# A silent uninstall must not show the confirm page in the temporary copy: the script that would cancel there is never reached,
		# so the exit code is 0 and everything is removed (a copy that showed the page would end with 3).
		want=0
		if [ "$mode" = cancel ] || [ "$mode" = silent ]; then printf 'confirm click cancel\n' > "$WORK/uwait-un.play"; else printf '' > "$WORK/uwait-un.play"; fi
		[ "$mode" != cancel ] || want=3
		timeout 240 xvfb-run -a -s "-screen 0 1024x768x24" bash -c 'wine "$1\\UNINST.EXE" /U "$1" /PLAY "$2" /DUMP "$3" $6; rc=$?; [ -f "$4/INSTALL.LIR" ] && a=kept || a=removed; [ -d "$4" ] && b=folder || b=nofolder; echo "$rc $a $b" > "$5"; wineserver -w; [ -d "$4" ] && echo folder >> "$5" || echo nofolder >> "$5"' \
			bash "$wdir" "$WORK/uwait-un.play" "$WORK/uwait.undump" "$dir" "$WORK/uwait.state" "$extra" > /dev/null 2>&1 || true
		[ -f "$WORK/uwait.state" ] || fail "uninstall wait: the $mode run wrote no state"
		state_at_exit="$(head -1 "$WORK/uwait.state")"
		state_after="$(tail -1 "$WORK/uwait.state")"
		if [ "$mode" = cancel ]; then
			[ "$state_at_exit" = "$want kept folder" ] || fail "uninstall wait: cancelled, the first program ended with '$state_at_exit', not '$want kept folder'"
			echo "wine-e2e: uninstall wait: cancelled on the confirm page, the install is kept and UNINST.EXE ends with the copy's exit code ($want)"
		else
			[ "$state_at_exit" = "$want removed nofolder" ] || [ "$state_at_exit" = "$want removed folder" ] || fail "uninstall wait: removing, the first program ended with '$state_at_exit'"
			[ -z "$(reg "$id" /v DisplayName)" ] || fail "uninstall wait: the registry entry was still there when UNINST.EXE returned"
			if [ "$mode" = remove ]; then
				local copy
				copy="$(find "$WINEPREFIX/drive_c/users" -iname 'LISETUP*.EXE' | head -1)"
				[ -z "$copy" ] || [ -w "$copy" ] || fail "uninstall wait: the temporary copy of a read-only UNINST.EXE is read-only"
				echo "wine-e2e: uninstall wait (remove): UNINST.EXE was read-only and the temporary copy was writable"
			fi
			[ "$state_after" = nofolder ] || fail "uninstall wait: the install folder is still there after the helper ran"
			echo "wine-e2e: uninstall wait ($mode): when UNINST.EXE returned the receipt and the Add/Remove Programs entry were gone and the exit code was 0; the folder (UNINST.EXE ran from it until then) is removed by the helper a moment later"
		fi
	done
}

# LI_WINE_ONLY=helper runs only that part (lt-fizz, planboard, screensaver, helper, side-image, identity, look, composite, over launch or uninstall-wait); the default runs all of them.
want() { [ -z "${LI_WINE_ONLY:-}" ] || [ "$LI_WINE_ONLY" = "$1" ]; }
want lt-fizz && run_project lt-fizz hq.liminal.lt-fizz "Lieutenant Fizz — Episode One" "FIZZ.EXE INSTALL.LIR LEVELS/EP1.LVL LEVELS/EP1.PAL UNINST.DAT UNINST.EXE"
want planboard && run_project planboard hq.liminal.planboard "Planboard" "INSTALL.LIR UNINST.DAT UNINST.EXE bin/pbcli.exe docs/GETTING-STARTED.md docs/SHORTCUTS.md planboard.exe" planboard hq.liminal.planboard.planboard
want screensaver && run_screensaver
want helper && run_helper
want side-image && run_side_image
want identity && run_identity
want look && run_look auto system 15
want look && run_look modern theme 7
want composite && run_composite
want composite && run_composite_canvas
want over && run_over upgrade
want over && run_over reinstall
want over && run_over read-only
want launch && run_launch
want uninstall-wait && run_uninstall_wait
echo "wine-e2e: ok"
