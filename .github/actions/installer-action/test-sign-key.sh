#!/usr/bin/env bash
# Runs the action's build and feed steps on the `tauri-notes` example with the `sign-key` input set,
# then updates a 0.4.1 install from the feed it wrote. Pass `unsigned` to leave the key out and
# see the runner refuse the feed.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT

set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../../.." && pwd)"
mode="${1:-signed}"
target_dir="${CARGO_TARGET_DIR:-$root/target}/debug"

cargo build --quiet -p li-cli -p li-runner
export PATH="$target_dir:$PATH"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
cp -R "$root/examples/tauri-notes" "$work/project"
sed -i 's#keys/feed.pub#feed/test-only-feed.pub#' "$work/project/installer/installer.toml"
export HOME="$work/home" XDG_DATA_HOME="$work/xdg" TMPDIR="$work/tmp" RUNNER_TEMP="$work/tmp"
mkdir -p "$HOME" "$XDG_DATA_HOME" "$TMPDIR"

# The older release that gets installed.
liminst -C "$work/project" build -t linux-x86_64 --version 0.4.1 --output run \
	--engine "$target_dir/liminal-engine" --out "$work/old" >/dev/null

# The action's steps, taken from action.yml and run with the inputs set as the runner would.
step() {
	python3 -I - "$here/action.yml" "$1" <<'PY'
import sys, yaml
steps = yaml.safe_load(open(sys.argv[1]))["runs"]["steps"]
print(next(s for s in steps if s["name"] == sys.argv[2])["run"])
PY
}
export PROJECT_DIR="$work/project" TARGETS="linux-x86_64" OUTPUT_DIR="$work/out"
export FEED="$work/site/feed.json" FEED_URL="file://$work/site/"
if [ "$mode" = signed ]; then
	SIGN_KEY="$(cat "$root/examples/tauri-notes/installer/feed/test-only-feed.key")"
else
	SIGN_KEY=""
fi
export SIGN_KEY
bash -c "$(step 'Build each target')"
bash -c "$(step 'Add the builds to the feed')"
ls "$work/site"

# The feed's URL prefix is the folder itself, so the artefacts go beside the feed.
cp "$work/out/linux-x86_64/"*.lip "$work/site/"

prefix="$work/prefix"
sh "$work/old/plumenotes-0.4.1-linux-x86_64.run" --prefix "$prefix" -- --headless >/dev/null
if [ "$mode" = signed ]; then
	"$prefix/.liminal/runner/liminal-engine" --headless update --feed "$work/site"
	grep -q '"installed": "0.4.2"' "$prefix/.liminal/receipt.json"
	echo "sign-key: signed feed accepted, 0.4.1 updated to 0.4.2"
else
	if "$prefix/.liminal/runner/liminal-engine" --headless update --feed "$work/site"; then
		echo "an unsigned feed was accepted" >&2
		exit 1
	fi
	echo "no sign-key: the runner refused the unsigned feed"
fi
