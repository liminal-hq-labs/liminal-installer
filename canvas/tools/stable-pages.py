# Makes captured page events stable: a fixed install folder and free space, and no progress reading that depends on timing.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT

"""Usage: stable-pages.py EVENTS SCRATCH_DIR STABLE_DIR > STABLE_EVENTS"""

import json
import sys

FREE_SPACE_KEYS = ("system.free_space", "system.free_space_after")
FIXED_FREE_SPACE = "45.0 GB"


def stable(value, scratch, fixed):
    if isinstance(value, str):
        return value.replace(scratch, fixed)
    if isinstance(value, list):
        return [stable(item, scratch, fixed) for item in value]
    if isinstance(value, dict):
        out = {key: stable(item, scratch, fixed) for key, item in value.items()}
        for key in FREE_SPACE_KEYS:
            if key in out:
                out[key] = FIXED_FREE_SPACE
        # The free space left on the real disk moves between runs; two places are what a meter shows.
        if isinstance(out.get("free_fraction"), float):
            out["free_fraction"] = round(out["free_fraction"], 2)
        return out
    return value


def timeless(events):
    """The events without the progress readings only a slow enough machine sends.

    The session drops a reading that follows the last one too closely, so how many arrive part way
    through a copy depends on the machine. The first reading and those with every file done are
    always sent."""
    started = False
    for event in events:
        if event["type"] == "progress":
            progress = event["progress"]
            complete = progress["files_total"] > 0 and progress["files_done"] >= progress["files_total"]
            if started and not complete:
                continue
            started = True
        yield event


def main():
    events_path, scratch, fixed = sys.argv[1:4]
    with open(events_path, encoding="utf-8") as events:
        for event in timeless(json.loads(line) for line in events):
            print(json.dumps(stable(event, scratch, fixed), ensure_ascii=False, separators=(",", ":")))


if __name__ == "__main__":
    main()
