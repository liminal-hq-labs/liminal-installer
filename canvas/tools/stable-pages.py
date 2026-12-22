# Makes captured page events stable: the scratch install folder becomes a fixed path and the free space a fixed figure.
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


def main():
    events_path, scratch, fixed = sys.argv[1:4]
    with open(events_path, encoding="utf-8") as events:
        for line in events:
            event = json.loads(line)
            print(json.dumps(stable(event, scratch, fixed), ensure_ascii=False, separators=(",", ":")))


if __name__ == "__main__":
    main()
