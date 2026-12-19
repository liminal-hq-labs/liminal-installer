#!/usr/bin/env bash
# Renders the icon SVG masters in assets/icons to the PNGs and .ico files in assets/icons/dist.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT

set -euo pipefail

# Usage: scripts/render-icons.sh [--check] [--sheets DIR]
#
# Each icon is drawn by rsvg-convert from its large master at 32 px and up, and from its
# hand-placed <icon>-small.svg at 16 px when it has one. scripts/icons/build_icons.py then writes
# the PNGs (no metadata) and the .ico files byte for byte the same each run; see docs/icons.md.
# dist/MANIFEST lists the SHA-256 of every input and the rsvg-convert version that drew them.
#
# --check  fails when dist is out of date: the manifest must match the inputs, and when this
#          rsvg-convert is the one in the manifest the files are drawn again into a scratch
#          folder and compared byte for byte (another version anti-aliases differently, so the
#          byte comparison is skipped with a note rather than failing).
# --sheets DIR  also draws the review sheets into DIR: the contact sheet and each .ico's entries.

cd "$(dirname "${BASH_SOURCE[0]}")/.."

check=0
sheets=""
while [ $# -gt 0 ]; do
	case "$1" in
	--check) check=1 ;;
	--sheets)
		sheets="$2"
		shift
		;;
	*)
		echo "usage: scripts/render-icons.sh [--check] [--sheets DIR]" >&2
		exit 2
		;;
	esac
	shift
done

command -v rsvg-convert >/dev/null || {
	echo "render-icons: rsvg-convert is missing (librsvg2-bin on Debian and Ubuntu, librsvg on Arch)" >&2
	exit 1
}

masters=assets/icons
dist=assets/icons/dist
icons=(installer uninstaller document studio)
sizes=(16 32 48 64 128 256)
scratch="$(mktemp -d)"
trap 'rm -rf "$scratch"' EXIT

manifest() {
	local files=(scripts/render-icons.sh scripts/icons/icon_files.py scripts/icons/build_icons.py)
	local icon
	for icon in "${icons[@]}"; do
		files+=("$masters/$icon.svg")
		[ -f "$masters/$icon-small.svg" ] && files+=("$masters/$icon-small.svg")
	done
	echo "# Inputs of assets/icons/dist, written by scripts/render-icons.sh; --check compares them."
	echo "renderer $(rsvg-convert --version | awk 'NR == 1 {print $NF}')"
	sha256sum "${files[@]}" | LC_ALL=C sort -k 2
}

render() {
	local out="$1" icon size source
	mkdir -p "$scratch/renders"
	for icon in "${icons[@]}"; do
		for size in "${sizes[@]}"; do
			source="$masters/$icon.svg"
			if [ "$size" -eq 16 ] && [ -f "$masters/$icon-small.svg" ]; then
				source="$masters/$icon-small.svg"
			fi
			rsvg-convert -w "$size" -h "$size" "$source" -o "$scratch/renders/$icon-$size.png"
		done
	done
	python3 -I scripts/icons/build_icons.py build "$scratch/renders" "$out"
}

if [ "$check" -eq 1 ]; then
	if ! diff -u "$dist/MANIFEST" <(manifest) >"$scratch/manifest.diff"; then
		cat "$scratch/manifest.diff" >&2
		echo "render-icons: assets/icons/dist is out of date; run scripts/render-icons.sh and commit it" >&2
		exit 1
	fi
	committed_renderer="$(awk '$1 == "renderer" {print $2}' "$dist/MANIFEST")"
	local_renderer="$(rsvg-convert --version | awk 'NR == 1 {print $NF}')"
	if [ "$committed_renderer" != "$local_renderer" ]; then
		echo "render-icons: ok: the inputs match the manifest; byte comparison skipped (rsvg-convert $local_renderer here, $committed_renderer made dist)"
		exit 0
	fi
	render "$scratch/dist" >/dev/null
	cp "$dist/MANIFEST" "$dist/README.md" "$scratch/dist/"
	if ! diff -r "$dist" "$scratch/dist" >&2; then
		echo "render-icons: assets/icons/dist differs from a fresh render; run scripts/render-icons.sh and commit it" >&2
		exit 1
	fi
	echo "render-icons: ok: assets/icons/dist matches the masters"
	exit 0
fi

mkdir -p "$dist"
render "$dist"
manifest >"$dist/MANIFEST"

if [ -n "$sheets" ]; then
	mkdir -p "$sheets"
	rsvg-convert "$masters/installer-hero-sheet.svg" -o "$sheets/contact-sheet.png"
	for name in installer uninstaller document installer-win31 uninstaller-win31; do
		python3 -I scripts/icons/build_icons.py sheet "$sheets/$name-entries.png" "$dist/$name.ico"
	done
fi
