# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust `device_paths` tests (DEV-PATHS).

python test/golden_files/make_device_paths_expected.py <repo root> test/golden_files/device_paths_expected.json
(run with a temporary USERPROFILE; it sets one itself). Loads only gremlin/device_paths.py
from its file (no gremlin package import, no dill, no DirectInput): `_read` is replaced by a
stub that records the GUID it was asked for, so no Windows call is made.

Records `instance_id` for interface paths, and `hid_instance` for GUID texts: the GUID the
reader was asked for (as 32 hex digits, "" when it was not asked) and the answer; with the
reader stub raising; and with the real-reader gate closed (a fake reader, "" and not asked)."""

import importlib.util
import json
import os
import pathlib
import sys
import tempfile
import uuid

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
tmp = pathlib.Path(tempfile.mkdtemp(prefix="devpaths-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")

spec = importlib.util.spec_from_file_location("device_paths_alone", ROOT / "gremlin" / "device_paths.py")
dp = importlib.util.module_from_spec(spec)
sys.modules["device_paths_alone"] = dp
spec.loader.exec_module(dp)

_ORIGINAL_READ = dp._read

INSTANCE_INPUTS = [
    "\\\\?\\hid#vid_045e&pid_02ff&ig_00#8&325ecaab&0&0000#{4d1e55b2-f16f-11cf-88cb-001111000030}",
    "\\\\.\\hid#vid_046d&pid_c216#7&aa&0&0000#{x}",
    "  \\\\?\\hid#vid_046d&pid_c216#7&aa#{x}  ",
    "hid#vid_046d&pid_c216#7&aa",
    "HID\\VID_046D&PID_C216\\7&AA",
    "nothing",
    "",
    None,
    "\\\\?\\a##c",
    "\\\\?\\#b#c",
    "\\\\?\\a#b#",
    "\\\\?\\a#b#c#d#e",
    "\\\\?\\usb#vid_1234&pid_beaD#5&1#{z}",
    "//?/hid#a#b",
]

GUID_TEXTS = [
    "BF798031-483A-4DA2-AA99-5D64ED369700",
    "bf798031-483a-4da2-aa99-5d64ed369700",
    "{BF798031-483A-4DA2-AA99-5D64ED369700}",
    "  {bf798031-483a-4da2-aa99-5d64ed369700}  ",
    "BF798031483A4DA2AA995D64ED369700",
    "urn:uuid:BF798031-483A-4DA2-AA99-5D64ED369700",
    "{{BF798031-483A-4DA2-AA99-5D64ED369700}}",
    "BF798031-483A-4DA2-AA99-5D64ED36970",
    "not a guid",
    "",
    "00000000-0000-0000-0000-000000000000",
]


def _run(text, real, raises, answer):
    asked = []

    def read(guid):
        asked.append(guid.hex)
        if raises:
            raise OSError("boom")
        return answer

    # With the gate closed Python's own `_read` runs (it returns "" before any DirectInput
    # call); with it open the stub stands for the DirectInput part.
    dp._real_reader = lambda: real
    dp._read = read if real else _ORIGINAL_READ
    result = dp.hid_instance(text)
    return {"asked": asked[0] if asked else "", "result": result}


cases = []
for text in GUID_TEXTS:
    for real, raises in ((True, False), (True, True), (False, False)):
        case = {"guid": text, "real": real, "raises": raises, "answer": "HID\\VID_045E&PID_02FF&IG_00\\8&325ECAAB&0&0000"}
        case.update(_run(text, real, raises, case["answer"]))
        cases.append(case)
# A uuid.UUID value gives the same key.
u = uuid.UUID("BF798031-483A-4DA2-AA99-5D64ED369700")
direct = _run(u, True, False, "HID\\X\\Y")
cases.append({"guid": str(u), "real": True, "raises": False, "answer": "HID\\X\\Y", **direct, "as_uuid": True})

out = {
    "instance_id": [{"input": t, "result": dp.instance_id(t)} for t in INSTANCE_INPUTS],
    "hid_instance": cases,
}
OUT.write_text(json.dumps(out, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
print(f"wrote {OUT}: {len(out['instance_id'])} instance_id, {len(cases)} hid_instance")
