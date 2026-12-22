#!/usr/bin/env bash
# The canvas workspace's checks: format, lints, tests with the goldens and keyboard scripts, licences and sources, and capture drift.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT

set -euo pipefail

# Runs from canvas/ whatever the caller's folder. NEXTEST_PROFILE picks the nextest profile (CI
# passes `ci`). Without cargo-deny the licence check is skipped with a note.

canvas="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$canvas"

echo "== fmt"
cargo fmt --all -- --check

echo "== clippy"
cargo clippy --workspace --all-targets --locked -- -D warnings

echo "== tests (goldens, keyboard scripts, kinds, themes and the CANVAS_ROLES drift)"
cargo nextest run --workspace --locked --profile "${NEXTEST_PROFILE:-default}"

echo "== licences and sources"
if command -v cargo-deny >/dev/null 2>&1; then
	cargo deny check licenses bans sources
else
	echo "cargo-deny not found: skipping the licence check"
fi

echo "== captured pages match the session"
bash tools/capture-pages.sh --check
