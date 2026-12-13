# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the texts the Device Library's import gives for a file it can't read (R7,
J2W8-LIB-IMPORT-TEXT).

python test/golden_files/make_library_import_text_expected.py <repo root> <output json>
(run with the Poetry venv Python; a temporary USERPROFILE is set here).

Each case is a file's bytes and the `error` `device_library.import_pack` answers for it: the
unreadable-pack words of `_read_pack` and the newer-program text of `_too_new`."""

import io
import json
import os
import pathlib
import sys
import tempfile
import zipfile

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
import gremlin.windows_event_hook  # noqa: E402

# No keyboard or mouse hook, ever (as test/conftest.py).
gremlin.windows_event_hook.enabled = False
tmp = pathlib.Path(tempfile.mkdtemp(prefix="libimp-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")

from gremlin import device_library  # noqa: E402

# The read runs on the calling thread here (Python runs it on a program thread).
device_library._bg = lambda name, fn, *args: fn(*args)


def make(members, stored=False):
    blob = io.BytesIO()
    kind = zipfile.ZIP_STORED if stored else zipfile.ZIP_DEFLATED
    with zipfile.ZipFile(blob, "w", kind) as zf:
        for name, data in members:
            zf.writestr(name, data)
    return blob.getvalue()


def head(**extra):
    doc = {"format": "gremlin-device", "version": 1, "device": "Left stick", "id": "x"}
    doc.update(extra)
    return json.dumps(doc)


GOOD = [("gmap.json", head()), ("module.json", "{}")]
base = make(GOOD, stored=True)
corrupt_crc = bytearray(make([("gmap.json", head()), ("module.json", "{" + " " * 40 + "}")], stored=True))
at = bytes(corrupt_crc).rindex(b"      ")
corrupt_crc[at] = ord("X")
good_deflate = make([("gmap.json", head()), ("module.json", "{" + " " * 200 + "}")])
bad_deflate = bytearray(good_deflate)
# damage the module.json deflate stream (after its local header)
start = bytes(bad_deflate).index(b"module.json") + len("module.json")
bad_deflate[start : start + 4] = b"\xff\xff\xff\xff"

CASES = {
    "not_a_zip_but_starts_pk": b"PKjunk that is no zip at all",
    "empty_zip": make([]),
    "truncated_zip": base[: len(base) // 2],
    "no_gmap_json": make([("module.json", "{}")]),
    "gmap_json_not_json": make([("gmap.json", "not json")]),
    "gmap_json_a_list": make([("gmap.json", "[1, 2]")]),
    "module_json_a_list": make([("gmap.json", head()), ("module.json", "[1]")]),
    "module_json_not_json": make([("gmap.json", head()), ("module.json", "{")]),
    "wires_not_a_document": make(GOOD + [("bindings/wires.json", "[]")]),
    "wires_modes_not_a_list": make(GOOD + [("bindings/wires.json", '{"modes": 3}')]),
    "wires_mode_name_not_text": make(GOOD + [("bindings/wires.json", '{"modes": [{"name": 4}]}')]),
    "wires_lines_not_text": make(GOOD + [("bindings/wires.json", '{"modes": [{"lines": [1]}]}')]),
    "output_not_an_object": make(GOOD + [("bindings/outputs/vjoy.json", "[]")]),
    "output_not_json": make(GOOD + [("bindings/outputs/vjoy.json", "{{")]),
    "damaged_member": bytes(corrupt_crc),
    "corrupt_deflate": bytes(bad_deflate),
    "newer_with_program": make([("gmap.json", head(version=2, app="9.9.9")), ("module.json", "{}")]),
    "newer_without_program": make([("gmap.json", head(version=3)), ("module.json", "{}")]),
    "newer_program_blank": make([("gmap.json", head(version=2, app="  ")), ("module.json", "{}")]),
}

out = []
for name, data in CASES.items():
    path = tmp / "case.gmap"
    path.write_bytes(data)
    answer = device_library.import_pack(path)
    out.append({"name": name, "hex": data.hex(), "ok": answer["ok"], "error": answer["error"]})
OUT.write_text(json.dumps(out, indent=1), encoding="utf-8")
print("ok", len(out), "cases", OUT)
os._exit(0)
