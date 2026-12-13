# SPDX-License-Identifier: GPL-3.0-only
# Makes device_references.json: Python swap_devices.device_references for the unit
# tests profile files.
# Run from the repo root with the Poetry venv Python and a temporary USERPROFILE,
# then keep the files that loaded.
import importlib.util
import json
import os
import pathlib
import shutil
import sys
import tempfile

XML = pathlib.Path(os.getcwd()) / "test/unit/xml"
sys.path.insert(0, ".")
spec = importlib.util.spec_from_file_location(
    "fake_hardware", "test/fake_hardware.py"
)
fake_hardware = importlib.util.module_from_spec(spec)
sys.modules["test.fake_hardware"] = fake_hardware
spec.loader.exec_module(fake_hardware)
fake_hardware.install(vjoy_ids=(1,))
sys.path.insert(0, "test/golden_files")
import golden_boot  # noqa: E402, F401  # isort: skip (side effects; keep first)
import gremlin.profile  # noqa: E402  # isort: skip
from gremlin import swap_devices  # noqa: E402

out = {}
tmp = pathlib.Path(tempfile.mkdtemp())
for src in sorted(list(XML.glob("*.xml"))):
    dst = tmp / src.name
    shutil.copy(src, dst)
    try:
        p = gremlin.profile.Profile()
        p.from_xml(dst)
        refs = swap_devices.device_references(p)
        out[src.name] = [
            [lbl, str(d).upper(), k, n] for lbl, d, k, n in refs
        ]
    except Exception as e:
        out[src.name] = "ERR " + repr(e)[:100]
# A profile with a script whose variables are bound to sticks
# (D-10-SWAP-SCRIPT-REFS): the script's file is the behaviour tests'
# follow_and_tick.py; the Rust test reads the same profile text with SCRIPT_PATH
# unfilled (it never loads the script).
from gremlin import shared_state  # noqa: E402

SCRIPT_PROFILE = (
    XML.parents[2] / "native/crates/core/tests/testdata/profile_script_variable.xml"
)
SCRIPT_FILE = XML.parents[2] / "test/behaviour/scripts/follow_and_tick.py"
dst = tmp / SCRIPT_PROFILE.name
dst.write_text(
    SCRIPT_PROFILE.read_text(encoding="utf-8").replace(
        "SCRIPT_PATH", str(SCRIPT_FILE)
    ),
    encoding="utf-8",
)
try:
    p = gremlin.profile.Profile()
    shared_state.current_profile = p
    p.from_xml(dst)
    out[SCRIPT_PROFILE.name] = [
        [lbl, str(d).upper(), k, n]
        for lbl, d, k, n in swap_devices.device_references(p)
    ]
except Exception as e:
    out[SCRIPT_PROFILE.name] = "ERR " + repr(e)[:100]
print(json.dumps(out, indent=1))
# The program's helper threads would keep the process alive.
sys.stdout.flush()
os._exit(0)
