#!/usr/bin/env bash
# Writes templates/theme/<id>/ from the project template that carries each look.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT

set -euo pipefail

# A theme template is the theme folder of one project template, made generic: `id` and `name` in
# theme.toml become `{{theme.id}}` and `{{theme.name}}`, and the filled `{{product.name}}` in a
# layout becomes the runtime bind `{product.name}`, because a theme template knows no product.
# Everything else is copied byte for byte, so the project template stays the one place a look is
# edited; the game's Modern look gives up its sound-card page and three phrases about "the game".
# `--check` writes nothing and fails when a theme template is out of step (the Rust test
# `theme_templates_match_their_project_templates` checks the same rule). The classic wizard's side
# picture is drawn by scripts/render-template-art.sh, which writes into the project template.

cd "$(git rev-parse --show-toplevel 2>/dev/null || dirname "$(dirname "${BASH_SOURCE[0]}")")"

mode=write
[[ "${1:-}" == "--check" ]] && mode=check

# theme id | project template that carries it | name | description (template.toml files are written by hand)
looks=(
	"neutral|neutral|Neutral|A plain look that works with every renderer"
	"classic-wizard|windows-wizard|Classic wizard|Grey dialogs and a picture down the left side, for Windows 3.1 and Windows 95 and later"
	"dos-blue|dos|DOS blue|Text mode on a blue backdrop, for DOS"
	"modern|game|Modern|A Fluent window, light and dark, for the web, canvas and WinUI 3 renderers"
)

status=0
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

for look in "${looks[@]}"; do
	IFS='|' read -r id source name description <<<"$look"
	from="templates/project/$source/files/themes/$id"
	[[ -d "$from" ]] || continue
	out="$tmp/$id"
	mkdir -p "$out"
	cp -r "$from/." "$out/"
	sed -i -e 's/^id  *= ".*"/id        = "{{theme.id}}"/' -e 's/^name  *= ".*"/name      = "{{theme.name}}"/' "$out/theme.toml"
	find "$out" -name '*.layout.json' -exec sed -i 's/{{product\.name}}/{product.name}/g' {} +
	# The game's Modern look says "the game" and has a sound-card page; a plain Modern theme does
	# not, so it says the product's name and leaves the page to the game.
	if [[ "$id" == modern ]]; then
		rm -f "$out/layouts/sound-card.layout.json"
		sed -i -e 's/install the game on/install {product.name} on/' -e 's/The game is required/{product.name} is required/' -e 's/Your saved games and settings/Your settings/' "$out"/layouts/*.layout.json
	fi
	dest="templates/theme/$id"
	if [[ "$mode" == check ]]; then
		diff -r "$out" "$dest/files" >/dev/null || {
			echo "sync-theme-templates: $dest/files is out of step with $from" >&2
			status=1
		}
	else
		rm -rf "$dest/files"
		mkdir -p "$dest"
		cp -r "$out" "$dest/files"
		echo "sync-theme-templates: $dest"
	fi
done
exit "$status"
