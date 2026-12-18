#!/usr/bin/env bash
# Renders the templates' placeholder pictures from their SVG masters.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT

set -euo pipefail

# The classic wizard's side picture is an 8-bit, uncompressed, bottom-up 164 by 328 bitmap, which
# is what the Win32 runtime draws. Needs rsvg-convert and ImageMagick.

cd "$(git rev-parse --show-toplevel 2>/dev/null || dirname "$(dirname "${BASH_SOURCE[0]}")")"

theme=templates/project/windows-wizard/files/themes/classic-wizard
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

rsvg-convert -w 164 -h 328 "$theme/side.svg" -o "$tmp/side.png"
magick "$tmp/side.png" -alpha off -colors 256 -type Palette -compress None "BMP3:$theme/side.bmp"
echo "render-template-art: $theme/side.bmp"

# The theme template carries the same picture.
bash scripts/sync-theme-templates.sh >/dev/null
echo "render-template-art: templates/theme/classic-wizard/files/side.bmp"
