#!/usr/bin/env bash
# Cross-builds `liminal-canvas.exe` and holds it to its size and import gates.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT

set -euo pipefail

# Needs cargo-xwin, llvm-readobj and python3. CARGO_TARGET_DIR is honoured. MB is 1,000,000 bytes.
# The imports are held to imports.allow: the program must need nothing that Windows 10 1809 does not
# have, which rules out the Visual C++ runtime (`+crt-static`).

max_bytes=13000000
max_deflated=6000000

canvas="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$canvas"

RUSTFLAGS="-C target-feature=+crt-static" cargo xwin build --release --locked -p liminal-canvas --target x86_64-pc-windows-msvc
exe="${CARGO_TARGET_DIR:-$canvas/target}/x86_64-pc-windows-msvc/release/liminal-canvas.exe"

bytes="$(wc -c <"$exe")"
deflated="$(python3 -I -c 'import sys, zlib
c = zlib.compressobj(9, zlib.DEFLATED, -15)
data = open(sys.argv[1], "rb").read()
print(len(c.compress(data)) + len(c.flush()))' "$exe")"
echo "liminal-canvas.exe: $bytes bytes (at most $max_bytes), $deflated deflated (at most $max_deflated)"

status=0
if [ "$bytes" -gt "$max_bytes" ]; then
	echo "size: the program is over its gate"
	status=1
fi
if [ "$deflated" -gt "$max_deflated" ]; then
	echo "size: the deflated program is over its gate"
	status=1
fi

readobj="$(command -v llvm-readobj || command -v llvm-readobj-18)"
extra="$(comm -23 <("$readobj" --coff-imports "$exe" | sed -n 's/^ *Name: //p' | tr '[:upper:]' '[:lower:]' | sort -u) \
	<(grep -v '^#' tools/imports.allow | sort -u))"
if [ -n "$extra" ]; then
	echo "imports: not in tools/imports.allow: $extra"
	status=1
fi
exit "$status"
