#!/usr/bin/env bash
# Captures the page events the view's tests draw: each example installed headless, its paths and free space made stable.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT

set -euo pipefail

# Writes canvas/view/tests/pages/<example>.jsonl: every event `liminal-runner-headless --events`
# writes for an install of the example's target, with the scratch install folder replaced by
# /opt/<example> and the free space by a fixed figure, so the files only change when the example,
# the engine or the session's wire does. Run it after such a change and commit the result;
# `--check` fails instead when the committed files differ (CI's drift check).
#
# Builds `liminst` and `liminal-runner-headless` in the root workspace (CARGO_TARGET_DIR is
# honoured).

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
out="$root/canvas/view/tests/pages"
check=0
[ "${1:-}" = "--check" ] && check=1

cd "$root"
cargo build --locked -q -p li-cli -p li-render-web
bin="${CARGO_TARGET_DIR:-$root/target}/debug"

scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT

# example, target, the answers that reach the last page
cases=(
	"lt-fizz windows-x86_64:web"
	"neutral linux-x86_64:canvas"
	"planboard linux-x86_64:canvas"
)

status=0
for case in "${cases[@]}"; do
	read -r name target <<<"$case"
	work="$scratch/$name"
	mkdir -p "$work/home/data" "$work/tmp" "$work/build"
	"$bin/liminst" build -C "examples/$name" -t "$target" --version 1.0.0 --output lip -o "$work/build" >/dev/null
	lip="$(find "$work/build" -maxdepth 1 -name '*.lip' | head -n 1)"
	HOME="$work/home" XDG_DATA_HOME="$work/home/data" TMPDIR="$work/tmp" \
		"$bin/liminal-runner-headless" --headless --install-dir "$work/app" \
		--answer licence.accepted=yes --events "$work/events.jsonl" install --lip "$lip" >/dev/null
	python3 -I "$root/canvas/tools/stable-pages.py" "$work/events.jsonl" "$work/app" "/opt/$name" >"$work/stable.jsonl"
	if [ "$check" = 1 ]; then
		if ! cmp -s "$work/stable.jsonl" "$out/$name.jsonl"; then
			echo "capture-pages: $name.jsonl differs from a fresh capture; run canvas/tools/capture-pages.sh and commit it"
			status=1
		fi
	else
		mkdir -p "$out"
		cp "$work/stable.jsonl" "$out/$name.jsonl"
		echo "capture-pages: wrote $out/$name.jsonl"
	fi
done
exit "$status"
