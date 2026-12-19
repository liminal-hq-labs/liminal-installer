#!/usr/bin/env python3
# Stamps the packed SETUP.EXE with `liminst build` and reads the icons back: the build must carry no warning, only the two 744-byte
# images change, and each lands in the group the product named.
#
# (c) Copyright 2026 Liminal HQ, Scott Morris
# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# usage: check_stamp.py SETUP.EXE
#
# The project is a copy of examples/lt-fizz with the two icons swapped from the bundled ones, so a placeholder that stamping left alone
# (the runtime's placeholders are the bundled images) would show. It runs `cargo run -p li-cli` on the host from the repository root;
# nothing here needs Windows, Wine or an emulator.
import os
import re
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", "..", ".."))
sys.path.insert(0, HERE)
import ne_dump  # noqa: E402

ICON_BYTES = 744
RT_ICON = 0x8003
BUNDLED = os.path.join(ROOT, "assets", "icons", "dist")


def image_of(path):
	"""The 744-byte 32 by 32 16-colour image of a Windows 3.1 .ico file (a single image at offset 22)."""
	with open(path, "rb") as f:
		data = f.read()
	assert data[4] == 1 and data[22 : 22 + 4] == (40).to_bytes(4, "little"), f"{path}: not a one-image Windows 3.1 icon"
	return data[22 : 22 + ICON_BYTES]


def icon_slots(exe):
	"""RT_ICON id -> file offset, from the NE resource table."""
	info = ne_dump.parse(exe)
	slots = {}
	for t in info["resources"]["types"]:
		if t["type"] == RT_ICON:
			for item in t["items"]:
				slots[item["id"]] = item["file_off"]
	return slots


def main(argv):
	if len(argv) != 2:
		print(__doc__, file=sys.stderr)
		return 2
	with open(argv[1], "rb") as f:
		runtime = f.read()
	setup_icon = image_of(os.path.join(BUNDLED, "uninstaller-win31.ico"))  # swapped: the runtime's group 1 holds installer-win31.ico
	uninstall_icon = image_of(os.path.join(BUNDLED, "installer-win31.ico"))
	assert setup_icon != uninstall_icon, "the two bundled Windows 3.1 icons must differ for this check to mean anything"
	slots = icon_slots(runtime)
	assert sorted(slots) == [1, 2], f"the runtime must carry RT_ICON 1 and 2, has {sorted(slots)}"
	assert runtime[slots[1] : slots[1] + ICON_BYTES] == uninstall_icon, "placeholder 1 is not the bundled installer icon"
	assert runtime[slots[2] : slots[2] + ICON_BYTES] == setup_icon, "placeholder 2 is not the bundled uninstaller icon"

	with tempfile.TemporaryDirectory() as tmp:
		project = os.path.join(tmp, "installer")
		shutil.copytree(os.path.join(ROOT, "examples", "lt-fizz", "installer"), project)
		shutil.copy(os.path.join(BUNDLED, "uninstaller-win31.ico"), os.path.join(project, "SETUP31.ICO"))
		shutil.copy(os.path.join(BUNDLED, "installer-win31.ico"), os.path.join(project, "UNINST31.ICO"))
		toml = os.path.join(project, "installer.toml")
		with open(toml, encoding="utf-8") as f:
			text = f.read()
		text, n = re.subn(r'^(licence\s*=\s*"LICENCE.TXT"\n)', r'\1icon = "SETUP31.ICO"\nuninstall_icon = "UNINST31.ICO"\n', text, count=1, flags=re.M)
		assert n == 1, "examples/lt-fizz/installer/installer.toml changed shape"
		with open(toml, "w", encoding="utf-8") as f:
			f.write(text)
		out = os.path.join(tmp, "out")
		done = subprocess.run(
			["cargo", "run", "-q", "--locked", "-p", "li-cli", "--bin", "liminst", "--", "-C", project, "build", "-t", "win16-x86",
			 "--version", "1.0.0", "--win16-runtime", argv[1], "-o", out],
			cwd=ROOT, capture_output=True, text=True,
		)
		said = done.stdout + done.stderr
		assert done.returncode == 0, said
		assert "win16-runtime-has-no-icon" not in said, said
		assert "icons stamped" in said, said
		with open(os.path.join(out, "win16", "SETUP.EXE"), "rb") as f:
			stamped = f.read()

	assert len(stamped) == len(runtime), "stamping changed the file's length"
	assert icon_slots(stamped) == slots, "stamping moved a resource"
	assert stamped[slots[1] : slots[1] + ICON_BYTES] == setup_icon, "group 1 did not take the product's setup icon"
	assert stamped[slots[2] : slots[2] + ICON_BYTES] == uninstall_icon, "group 2 did not take the product's uninstall icon"
	changed = [i for i in range(len(runtime)) if runtime[i] != stamped[i]]
	inside = [i for i in changed if any(slots[k] <= i < slots[k] + ICON_BYTES for k in slots)]
	assert changed == inside, "stamping changed a byte outside the two icon images"
	print(f"check_stamp: ok: {len(changed)} bytes changed, all inside the two {ICON_BYTES}-byte images; no warning")
	return 0


if __name__ == "__main__":
	try:
		sys.exit(main(sys.argv))
	except AssertionError as e:
		print(f"check_stamp: {e}", file=sys.stderr)
		sys.exit(1)
