#!/usr/bin/env bash
# The canvas workspace's checks: format, lints, tests, capture drift, the runner's size, and licences and NOTICE.txt.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT

set -euo pipefail

# `check.sh view` checks the page view, `check.sh runner` the program, `check.sh licences` the licences
# and NOTICE.txt, and with no argument all three. Runs from canvas/ whatever the caller's folder.
# NEXTEST_PROFILE picks the nextest profile (CI passes `ci`). Without cargo-deny the licence check is
# skipped with a note, and without cargo-xwin the size gate (tools/size.sh) is.

canvas="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$canvas"

part="${1:-all}"
case "$part" in
all | view | runner | licences) ;;
*)
	echo "usage: check.sh [view|runner|licences]" >&2
	exit 2
	;;
esac

echo "== fmt"
cargo fmt --all -- --check

if [ "$part" = all ] || [ "$part" = view ]; then
	echo "== view: clippy"
	cargo clippy -p li-canvas-view --all-targets --locked -- -D warnings

	echo "== view: tests (goldens, keyboard scripts, kinds, themes and the CANVAS_ROLES drift)"
	cargo nextest run -p li-canvas-view --locked --profile "${NEXTEST_PROFILE:-default}"

	echo "== captured pages match the session"
	bash tools/capture-pages.sh --check
fi

if [ "$part" = all ] || [ "$part" = runner ]; then
	echo "== runner: clippy"
	cargo clippy -p liminal-canvas --all-targets --locked -- -D warnings

	echo "== runner: tests (install, repair and uninstall, parity with the web runner, pictures, exit codes and the window's model)"
	cargo nextest run -p liminal-canvas --locked --profile "${NEXTEST_PROFILE:-default}"

	echo "== runner: the Windows program's size and imports"
	if command -v cargo-xwin >/dev/null 2>&1; then
		bash tools/size.sh
	else
		echo "cargo-xwin not found: skipping the cross-build and the size gate"
	fi
fi

if [ "$part" = all ] || [ "$part" = licences ]; then
	echo "== licences and sources"
	if command -v cargo-deny >/dev/null 2>&1; then
		cargo deny check licenses bans sources
	else
		echo "cargo-deny not found: skipping the licence check"
	fi

	echo "== NOTICE.txt matches the locked tree"
	bash tools/notice.sh --check
fi
