# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Expected results for the Rust Xbox page backend (J2-W6).

python test/golden_files/make_xbox_page_backend_expected.py <repo root> test/golden_files/xbox_page_backend_expected.json

Runs the program's own `rust_install._XboxBackend` over profile files loaded into
`shared_state.current_profile`, with the names, the Logical Device and the output module
faked: `devices()` and `bound()` for each profile under each naming scenario, and the
pad snapshot (`vigem.xbox.XboxProxy.snapshot`) over a set of reports. The profile files are
read by the Rust test from the same paths."""

import json
import os
import pathlib
import sys
import tempfile
from types import SimpleNamespace

ROOT = pathlib.Path(sys.argv[1]).resolve()
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="xbox-page-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

import gremlin.profile  # noqa: E402
from gremlin import logical_device, pairing, shared_state  # noqa: E402
from gremlin.modules import ids, output  # noqa: E402
from gremlin.types import InputType  # noqa: E402
from gremlin.ui import rust_install  # noqa: E402

PROFILES = [
    "test/golden_files/profile/actions_all.xml",
    "test/golden_files/profile/devices_mixed.xml",
    "native/crates/core/src/usages/testdata/usages_extra.xml",
    "test/golden_files/profile/empty.xml",
]
LOGICAL_GUID = "6f1d2b61-d5a0-11cf-bfc7-444553540000"
SCENARIOS = {
    "named": {
        "names": {
            "11111111111141118111111111111111": "Left Stick",
            "22222222222242228222222222222222": "Throttle",
            LOGICAL_GUID.replace("-", ""): "Logical Device",
        },
        "logical": [
            {"type": "button", "id": 1, "label": "Fire"},
            {"type": "axis", "id": 2, "label": "Pitch"},
        ],
    },
    "logical_device": {
        "names": {"11111111111141118111111111111111": "Logical Device"},
        "logical": [
            {"type": "button", "id": 1, "label": "Fire"},
            {"type": "axis", "id": 2, "label": "Pitch"},
        ],
    },
    "unnamed": {"names": {}, "logical": []},
}
REPORTS = {
    "idle": [0, 0, 0, 0, 0, 0, 0],
    "full": [0xFFFF, 255, 255, 32767, -32768, 32767, -32768],
    "buttons": [0x1000 | 0x0001 | 0x0008 | 0x0400, 10, 200, 1, -1, 16384, -16384],
    "dpad_only": [0x0004, 0, 0, 0, 0, 0, 0],
}


def guid_key(value):
    return ids.guid_key(value)


def install(spec):
    names = spec["names"]
    pairing.device_label = lambda guid: names.get(guid_key(guid), "Unknown device")
    controls = spec["logical"]

    def find(ident):
        for c in controls:
            if InputType.to_enum(c["type"]) == ident.type and c["id"] == ident.id:
                return c
        return None

    cls = logical_device.LogicalDevice
    cls.exists = lambda self, ident: find(ident) is not None
    cls.__getitem__ = lambda self, ident: SimpleNamespace(choice_label=find(ident)["label"])
    cls.identifier_of_uid = lambda self, uid: None
    cls.uid_of = lambda self, t, i: None
    output.watch_cant_send = lambda: None
    output._refresh_claims = lambda force=False: None
    output.xbox_pad_count = lambda: 2
    output.xbox_available = lambda: True
    output.xbox_modules = lambda: {}


def snapshot(report):
    from ctypes import c_short
    from vigem import xbox

    pad = SimpleNamespace(
        report=SimpleNamespace(
            wButtons=report[0], bLeftTrigger=report[1], bRightTrigger=report[2],
            sThumbLX=report[3], sThumbLY=report[4], sThumbRX=report[5], sThumbRY=report[6],
        )
    )
    proxy = xbox.XboxProxy.__new__(xbox.XboxProxy)
    proxy._pads = {1: pad}
    return xbox.XboxProxy.snapshot(proxy, 1)


def main():
    backend = rust_install._XboxBackend
    out = {"scenarios": SCENARIOS, "reports": REPORTS, "runs": [], "snapshots": {}}
    for rel in PROFILES:
        for name, spec in SCENARIOS.items():
            profile = gremlin.profile.Profile(bind=False)
            shared_state.current_profile = profile
            install(spec)
            profile.from_xml(ROOT / rel)
            devices = [
                [guid, label, [[k, i, t, [list(m) for m in maps]] for k, i, t, maps in rows]]
                for guid, label, rows in backend.devices()
            ]
            bound = [list(b) for b in backend.bound()]
            out["runs"].append({"profile": rel, "scenario": name, "devices": devices, "bound": bound})
    shared_state.current_profile = None
    out["no_profile"] = {"devices": backend.devices(), "bound": backend.bound()}
    for name, report in REPORTS.items():
        out["snapshots"][name] = snapshot(report)
    OUT.write_text(json.dumps(out, indent=1, sort_keys=True, ensure_ascii=False), encoding="utf-8")


try:
    main()
except BaseException:
    import traceback

    traceback.print_exc()
    sys.stdout.flush()
    os._exit(1)
sys.stdout.flush()
os._exit(0)
