# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""R14 (PGP-PARSE-TEXT): what `gremlin.profile._check_snapshot` raises for a kept copy of an
input that can't be read back: expat's words for bad XML, the order of the checks, and what
`Library.from_xml` skips.

python test/golden_files/make_snapshot_check_expected.py <repo root> <output json>
(run with the Poetry venv Python; a temporary USERPROFILE is set here; needs the built
gremlin_ui.pyd, which `gremlin.config` loads)."""

import json
import os
import pathlib
import sys
import tempfile

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
import gremlin.windows_event_hook  # noqa: E402

# No keyboard or mouse hook, ever (as test/conftest.py).
gremlin.windows_event_hook.enabled = False
tmp = pathlib.Path(tempfile.mkdtemp(prefix="snapcheck-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")

from gremlin import profile  # noqa: E402

A = "aaaaaaaa-0000-4000-8000-000000000001"
B = "bbbbbbbb-0000-4000-8000-000000000002"
INPUT_BAD = "<input><device-id>"
CASES = [
    ("action_block_unclosed", {"input": "<input/>", "actions": ["<action id='x' type='y'"]}),
    ("action_block_no_root", {"input": "<input/>", "actions": [""]}),
    ("action_block_mismatched", {"input": "<input/>", "actions": ["<action id='x' type='y'></acton>"]}),
    ("input_unclosed", {"input": INPUT_BAD, "actions": []}),
    ("input_empty", {"input": "", "actions": []}),
    ("input_two_roots", {"input": "<input/><input/>", "actions": []}),
    # every block is parsed before any is checked: the bad one is named, not the missing id
    ("missing_id_then_bad_xml", {"input": "<input/>", "actions": ["<action type='y'/>", "<action id='x'"]}),
    ("missing_id", {"input": "<input/>", "actions": ["<action type='y'/>"]}),
    ("missing_type", {"input": "<input/>", "actions": [f"<action id='{A}'/>"]}),
    # a block that is not an <action> is skipped by Library.from_xml
    ("other_block_skipped", {"input": "<input/>", "actions": ["<note id='x'/>"]}),
    ("other_block_without_id_skipped", {"input": "<input/>", "actions": ["<note/>"]}),
]
out = []
for name, snap in CASES:
    try:
        profile._check_snapshot(snap)
        text = ""
    except Exception as exc:  # noqa: BLE001
        text = f"{type(exc).__name__}: {exc}"
    out.append({"name": name, "input": snap["input"], "actions": snap["actions"], "error": text})
OUT.write_text(json.dumps(out, indent=1), encoding="utf-8")
print("ok", len(out), "cases", OUT)
for c in out:
    print(c["name"], "->", c["error"])
sys.stdout.flush()
os._exit(0)
