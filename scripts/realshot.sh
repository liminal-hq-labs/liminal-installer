#!/usr/bin/env bash
# Takes a picture of one page of a retro installer by running the real SETUP.EXE headless: Windows 95 and later and Windows 3.1 under Wine on Xvfb, DOS in DOSBox.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: scripts/realshot.sh --runtime win32|win16|dos --exe SETUP.EXE --lpk SETUP.LPK --step ID --out PAGE.png
#                            [--play FILE] [--page N] [--keys "enter tab ..."] [--fresh] [--timeout SECONDS]
#
# The Studio's real render calls this, and so can a shell: the same run works from either. A run leaves one PNG at --out and prints
# one `realshot:` line per stage with its time on standard error.
#
#   win32  SETUP.EXE /PLAY script /SHOT folder. The script (--play) presses the real controls and ends with `<step> click cancel`, so
#          `/PLAY` stops at the page and no `/STOPAT` switch is needed. The last bitmap of the step in the folder is the picture.
#   win16  SETUP.EXE /PLAY=script /PAUSE=ms. The Windows 3.1 runtime has no `/SHOT` (its data segment has no room), so each page is held
#          for a moment and the window of page number --page is captured from the X server. The page's text, which `/DUMP` writes when the
#          run ends, is checked to be the page asked for.
#   dos    DOSBox Staging under Xvfb with the keys of --keys typed in by AUTOTYPE; the screen is captured after the last key.
#
# --fresh uses a throwaway Wine prefix instead of the kept one: a run that goes past the last page before the copy (the copying page
# and after) really installs, and must not leave a product in the prefix the next run reads. The kept prefix lives in
# $LI_REALSHOT_HOME (default ~/.cache/liminal-installer/realshots-home) and is locked while a run uses it.
#
# Exit status: 0 a picture was taken; 2 bad arguments; 3 a tool is missing (the message names it and says what to install); 4 the run
# did not reach the page; 5 the run timed out. Never kills anything it did not start, and never by name: it waits for its own
# processes with `wineserver -w` and `timeout`.
set -euo pipefail

runtime="" exe="" lpk="" step="" out="" play="" page="" keys="" fresh=0 limit=150
while [ $# -gt 0 ]; do
	case "$1" in
		--runtime) runtime="$2"; shift 2 ;;
		--exe) exe="$2"; shift 2 ;;
		--lpk) lpk="$2"; shift 2 ;;
		--step) step="$2"; shift 2 ;;
		--out) out="$2"; shift 2 ;;
		--play) play="$2"; shift 2 ;;
		--page) page="$2"; shift 2 ;;
		--keys) keys="$2"; shift 2 ;;
		--timeout) limit="$2"; shift 2 ;;
		--fresh) fresh=1; shift ;;
		*) echo "realshot: unknown option $1" >&2; exit 2 ;;
	esac
done
[ -n "$runtime" ] && [ -n "$exe" ] && [ -n "$lpk" ] && [ -n "$step" ] && [ -n "$out" ] || { sed -n '/^# usage/,/^#$/p' "$0" | sed 's/^# \{0,1\}//' >&2; exit 2; }
[ -f "$exe" ] || { echo "realshot: no runtime at $exe" >&2; exit 2; }
[ -f "$lpk" ] || { echo "realshot: no pack at $lpk" >&2; exit 2; }
out="$(mkdir -p "$(dirname "$out")" && cd "$(dirname "$out")" && pwd)/$(basename "$out")"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
HOME_DIR="${LI_REALSHOT_HOME:-${XDG_CACHE_HOME:-$HOME/.cache}/liminal-installer/realshots-home}"
mkdir -p "$HOME_DIR"

missing() {
	echo "realshot: not found: $1. $2" >&2
	exit 3
}
need() { command -v "$1" > /dev/null || missing "$1" "$2"; }
need xvfb-run "Install Xvfb (the xorg-server-xvfb or xvfb package)."
case "$runtime" in
	win32 | win16) need wine "Install Wine (the wine package)." ;;
	dos) ;;
	*) echo "realshot: unknown runtime $runtime" >&2; exit 2 ;;
esac
# An image converter: ImageMagick's, or Python's Pillow.
topng() {
	if command -v magick > /dev/null; then
		magick "$1" "$2"
	elif command -v convert > /dev/null; then
		convert "$1" "$2"
	elif python3 -I -c 'import PIL' 2> /dev/null; then
		python3 -I -c 'import sys; from PIL import Image; Image.open(sys.argv[1]).save(sys.argv[2])' "$1" "$2"
	else
		missing "magick" "Install ImageMagick (the imagemagick package) or Python's Pillow."
	fi
}
now() { date +%s.%N; }
lap() { awk -v a="$(now)" -v b="$2" -v n="$1" 'BEGIN { printf "realshot: %s %.1fs\n", n, a - b }' >&2; }
t_start="$(now)"

SCREEN="-screen 0 1024x768x24"
export WINEDEBUG=-all WINEDLLOVERRIDES="mscoree,mshtml="
unset WINEARCH || true

# A Wine prefix: the kept one (locked while this run uses it), or a throwaway one.
use_prefix() {
	if [ "$fresh" = 1 ]; then
		export WINEPREFIX="$work/prefix"
	else
		export WINEPREFIX="$HOME_DIR/wine-$runtime"
		if command -v flock > /dev/null; then
			exec 9> "$HOME_DIR/wine-$runtime.lock"
			flock 9
		fi
	fi
	if [ ! -f "$WINEPREFIX/system.reg" ]; then
		local t
		t="$(now)"
		timeout 120 xvfb-run -a -s "$SCREEN" bash -c 'wineboot -u > /dev/null 2>&1; wineserver -w' > /dev/null 2>&1 || true
		lap "prefix" "$t"
	fi
}

case "$runtime" in
	win32)
		work="$(mktemp -d "${TMPDIR:-/tmp}/lirs32.XXXXXX")"
		trap 'rm -rf "$work"' EXIT
		cp "$exe" "$work/SETUP.EXE"
		cp "$lpk" "$work/SETUP.LPK"
		mkdir "$work/shots"
		[ -z "$play" ] || cp "$play" "$work/play.txt"
		[ -f "$work/play.txt" ] || printf '%s click cancel\n' "$step" > "$work/play.txt"
		use_prefix
		t="$(now)"
		rc=0
		(cd "$work" && timeout "$limit" xvfb-run -a -s "$SCREEN" bash -c 'wine SETUP.EXE /PLAY play.txt /DUMP dump.txt /SHOT shots > /dev/null 2>&1; wineserver -w') > /dev/null 2>&1 || rc=$?
		lap "run" "$t"
		[ "$rc" != 124 ] || { echo "realshot: the run timed out after ${limit}s" >&2; exit 5; }
		# The step's last bitmap: a page shown again after a Back is the one with its state in place.
		shot=""
		for f in "$work"/shots/*-"$step".bmp; do [ -f "$f" ] && shot="$f"; done
		[ -n "$shot" ] || { echo "realshot: the run never showed the page $step (shown: $(find "$work/shots" -name '*.bmp' -printf '%f ' 2> /dev/null))" >&2; exit 4; }
		topng "$shot" "$out"
		;;
	win16)
		# Windows 3.1 programs need a short path to start under Wine.
		work="$(mktemp -d /tmp/lirs16.XXXXXX)"
		trap 'rm -rf "$work"' EXIT
		cp "$exe" "$work/SETUP.EXE"
		cp "$lpk" "$work/SETUP.LPK"
		[ -z "$play" ] || cp "$play" "$work/PLAY.TXT"
		[ -f "$work/PLAY.TXT" ] || printf '%s click cancel\n' "$step" > "$work/PLAY.TXT"
		[ -n "$page" ] || { echo "realshot: win16 needs --page, the number of pages shown up to this one" >&2; exit 2; }
		need xdotool "Install xdotool (the xdotool package)."
		use_prefix
		pause=900
		cat > "$work/capture.sh" << 'EOF'
#!/usr/bin/env bash
# Starts the runtime, watches for the window of page number $1 and captures it. Every page has its own window, held for $PAUSE ms.
cd "$WORK"
wine SETUP.EXE /PLAY=PLAY.TXT /DUMP=DUMP.TXT "/PAUSE=$PAUSE" > /dev/null 2>&1 &
runner=$!
seen=""
n=0
for _ in $(seq 1 600); do
	for id in $(xdotool search --onlyvisible --name . 2> /dev/null); do
		case " $seen " in *" $id "*) continue ;; esac
		seen="$seen $id"
		n=$((n + 1))
		if [ "$n" = "$PAGE" ]; then
			sleep 0.25
			import -window "$id" "$WORK/page.png" 2> /dev/null && echo "$id" > "$WORK/captured"
			break 2
		fi
	done
	sleep 0.1
done
wait "$runner" 2> /dev/null || true
wineserver -w
EOF
		t="$(now)"
		rc=0
		WORK="$work" PAUSE="$pause" PAGE="$page" timeout "$limit" xvfb-run -a -s "$SCREEN" bash "$work/capture.sh" > /dev/null 2>&1 || rc=$?
		lap "run" "$t"
		[ "$rc" != 124 ] || { echo "realshot: the run timed out after ${limit}s" >&2; exit 5; }
		[ -f "$work/page.png" ] || { echo "realshot: the run never showed page number $page" >&2; exit 4; }
		# The run's own record of the pages must name the page asked for at that place.
		if [ -f "$work/DUMP.TXT" ]; then
			got="$(grep '^== ' "$work/DUMP.TXT" | sed -n "${page}p" | sed 's/^== \([^ ]*\) .*/\1/' | tr -d '\r')"
			[ "$got" = "$step" ] || { echo "realshot: page number $page was $got, not $step" >&2; exit 4; }
		else
			echo "realshot: no page record to check the capture against" >&2
		fi
		cp "$work/page.png" "$out"
		;;
	dos)
		need import "Install ImageMagick (the imagemagick package) for the screen capture."
		vendor="${DOS_VENDOR:-$ROOT/dos/vendor}"
		if [ ! -f "$vendor/cwsdpmi/bin/CWSDSTUB.EXE" ] || [ -z "$(ls "$vendor"/dosbox/*/dosbox 2> /dev/null)" ]; then
			missing "DOSBox Staging" "Run dos/tools/fetch-tools.sh."
		fi
		work="$(mktemp -d /tmp/lirsd.XXXXXX)"
		trap 'rm -rf "$work"' EXIT
		mkdir "$work/disk"
		cp "$exe" "$work/disk/SETUP.EXE"
		cp "$lpk" "$work/disk/SETUP.LPK"
		count=$(echo "$keys" | wc -w)
		# DOSBox starts, AUTOTYPE waits 3 s then types a key every 0.4 s; the page is up a moment after the last one.
		wait_s="$(python3 -I -c "print(3 + 0.4 * $count + 1.5)")"
		cat > "$work/capture.sh" << 'EOF'
#!/usr/bin/env bash
sleep "$WAIT"
import -window root "$WORK/screen.png" 2> /dev/null
EOF
		t="$(now)"
		rc=0
		dos_limit="$(python3 -I -c "print(int($wait_s) + 2)")"
		export DOS_X11=1 DOS_MOUNT_OPTS="-freesize 64" DOS_TIMEOUT="$dos_limit"
		export DOS_AUTOTYPE="-w 3 -p 0.4 ${keys:-enter}"
		export DOS_VENDOR="$vendor"
		WORK="$work" WAIT="$wait_s" timeout "$limit" xvfb-run -a -s "$SCREEN" bash -c 'bash "$0" & "$1" "$2" SETUP.EXE; wait' "$work/capture.sh" "$ROOT/dos/tools/dosrun.sh" "$work/disk" > /dev/null 2>&1 || rc=$?
		lap "run" "$t"
		# The run is ended by DOSBox's own time limit (124), which is how a page that waits for a key stops.
		[ -f "$work/screen.png" ] || { echo "realshot: no screen was captured (status $rc)" >&2; exit 4; }
		magick "$work/screen.png" -trim +repage "$out" 2> /dev/null || convert "$work/screen.png" -trim +repage "$out"
		;;
esac
lap "total" "$t_start"
