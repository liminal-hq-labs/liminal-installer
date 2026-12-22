#!/usr/bin/env bash
# Writes canvas/NOTICE.txt, or with --check fails when it no longer matches the locked tree.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT

set -euo pipefail

canvas="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$canvas"

case "${1:-}" in
'')
	out="$(mktemp)"
	trap 'rm -f "$out"' EXIT
	python3 -I tools/notice.py >"$out"
	install -m 644 "$out" NOTICE.txt
	;;
--check)
	out="$(mktemp)"
	trap 'rm -f "$out"' EXIT
	python3 -I tools/notice.py >"$out"
	if ! diff -u NOTICE.txt "$out" >"$out.diff"; then
		head -n 60 "$out.diff"
		rm -f "$out.diff"
		echo "canvas/NOTICE.txt is out of date: run canvas/tools/notice.sh and commit the result" >&2
		exit 1
	fi
	rm -f "$out.diff"
	;;
*)
	echo "usage: notice.sh [--check]" >&2
	exit 2
	;;
esac
