# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust Device Bindings page backend (PG-H).

python test/golden_files/make_hardware_page_backend_expected.py <repo root> test/golden_files/hardware_page_backend_expected.json
(run with a temporary USERPROFILE; it sets one itself; needs the built gremlin_ui.pyd).
Replayed by native/crates/ui/src/backends/hardware_layout/tests.rs.

Python's `_HardwareBackend` (gremlin/ui/rust_install.py) over the real module store (module files
in a temporary home) and fake devices: seeded walks of the calls the page's store makes of it
(device_info, device_uuid, claim, mapping_name, plain_name, layout_for, pending_names,
set_pending) and of the program's side (a module file written, deleted or damaged, a device
plugged or unplugged, the held layouts discarded or renamed). After each call: the answer, the
notices the held layouts told, and what each device holds unsaved.
"""

import json
import os
import pathlib
import random
import sys
import tempfile
import types
import uuid

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="hardware-page-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

from PySide6 import QtGui  # noqa: E402

_app = QtGui.QGuiApplication.instance() or QtGui.QGuiApplication([])
assert QtGui.QGuiApplication.platformName() == "offscreen"

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import input_cache  # noqa: E402
from gremlin.modules import hardware, store  # noqa: E402
from gremlin.types import InputType  # noqa: E402
from gremlin.ui import rust_install  # noqa: E402

DEVICES = [
    {
        "guid": "11111111-1111-1111-1111-111111111111",
        "name": "Stick",
        "axes": [1, 2, 4],
        "axis_count": 3,
        "button_count": 6,
        "hat_count": 1,
        "nested_uuid": True,
        "mapping": {"axis:1": "X Axis", "button:1": "Fire", "hat:1": "Hat"},
    },
    {
        "guid": "22222222-2222-2222-2222-222222222222",
        "name": "Pedals",
        "axes": [1, 2, 3],
        "axis_count": 3,
        "button_count": 0,
        "hat_count": 0,
        "nested_uuid": False,
        "mapping": None,
    },
    {
        "guid": "33333333-3333-3333-3333-333333333333",
        "name": "Throttle",
        "axes": [1, 2, 3, 4, 5, 6, 7, 8],
        "axis_count": 8,
        "button_count": 12,
        "hat_count": 2,
        "nested_uuid": True,
        "mapping": {"axis:5": "Slider"},
    },
]
DOCS = [
    {
        "claim": {
            "buttons": [1, 2, 3],
            "axes": [1, 2, 4],
            "hats": [1],
            "friendly": {"button:2": " Trigger ", "axis:1": "Roll"},
        },
        "layout": {"groups": ["A"], "order": ["button:1"], "group_of": {"button:1": "A"}},
    },
    {},
    {
        "claim": {
            "buttons": [7, 5, 5, 3, "9", 0, -1, "x"],
            "friendly": {"button:5": 12, "button:7": "", "button:3": None, "button:9": " n "},
        },
        "layout": {
            "groups": [" G ", "G", 7, "", None],
            "order": ["a", " a", "b", 3],
            "group_of": {"a": " G ", "b": "Nope", "c": "7"},
        },
    },
    {"claim": "junk", "layout": "junk"},
    {
        "claim": {
            "axes": [1, 2, 3, 4, 5, 6, 7, 8, 9],
            "hats": [1, 2],
            "friendly": {"axis:2": "Pitch", "hat:2": "Coolie"},
        },
        "layout": {
            "groups": ["Left", "Right"],
            "order": ["axis:1", "hat:1", "button:3"],
            "group_of": {"axis:1": "Left", "hat:1": "Right"},
        },
    },
    {"claim": {"buttons": [1], "friendly": []}, "layout": {"groups": None, "order": {}, "group_of": []}},
]
DAMAGED = ["{not json", "[1, 2]", "\"text\"", ""]
GROUPS = ["", "A", " A ", "Left", "Right", "G", "7", "Z z"]
KEYS = ["axis:1", "axis:2", "button:1", "button:2", "button:3", "hat:1", "junk", " axis:1", "axis:x"]
NAMES = ["", "Fire", " Trigger ", "Roll", "x", "   ", "Ünï", "12"]

state = {"connected": {}, "events": []}


class Mapping:
    def __init__(self, table):
        self.table = table

    def input_name(self, key):
        kind, hid = key
        name = f"{InputType.to_string(kind)}:{hid}"
        if name not in self.table:
            raise KeyError(name)
        return self.table[name]


class FakeDatabase:
    def get_mapping(self, device):
        table = device.mapping
        if table is None:
            raise RuntimeError("no mapping")
        return Mapping(table)


def device_info(guid):
    key = store.guid_key(str(guid))
    for d in DEVICES:
        if store.guid_key(d["guid"]) == key and state["connected"].get(d["guid"], True):
            axis_map = [types.SimpleNamespace(axis_index=i) for i in d["axes"]]
            out = types.SimpleNamespace(
                axis_map=axis_map,
                axis_count=d["axis_count"],
                button_count=d["button_count"],
                hat_count=d["hat_count"],
                mapping=d["mapping"],
            )
            if d["nested_uuid"]:
                out.device_guid = types.SimpleNamespace(uuid=uuid.UUID(d["guid"]))
            return out
    raise KeyError(f"No device {guid}")


hardware.device_info = device_info
input_cache.DeviceDatabase = FakeDatabase
store.add_pending_listener(lambda what, guid: state["events"].append([what, guid]))


def plain(value):
    return json.loads(json.dumps(value))


def file_path(d):
    return store.module_file(d["name"], d["guid"])


def setup_dirs():
    for d in DEVICES:
        store.ensure_device_dir(d["name"], d["guid"])


def held_all():
    out = {}
    for d in DEVICES:
        out[store.guid_key(d["guid"])] = store.pending_layout(d["guid"])
    return out


def walk(seed, length):
    rng = random.Random(seed)
    store.discard_pending("")
    for d in DEVICES:
        p = file_path(d)
        if p.exists():
            p.unlink()
        state["connected"][d["guid"]] = True
    state["events"].clear()
    backend = rust_install._HardwareBackend(lambda: None)
    steps = []

    def a_guid():
        d = rng.choice(DEVICES)
        g = d["guid"]
        return rng.choice([g, g, g.upper(), "{" + g + "}", g.replace("-", "")])

    def a_name(d_guid):
        d = [x for x in DEVICES if store.guid_key(x["guid"]) == store.guid_key(d_guid)][0]
        return rng.choice([d["name"], d["name"], ""])

    for _ in range(length):
        choice = rng.randrange(20)
        guid = a_guid()
        name = a_name(guid)
        if choice == 0:
            call = ["device_info", guid]
        elif choice == 1:
            call = ["device_uuid", guid]
        elif choice == 2:
            call = ["claim", guid, name]
        elif choice == 3:
            call = ["mapping_name", guid, rng.choice(["axis", "button", "hat"]), rng.randrange(0, 10)]
        elif choice == 4:
            call = ["plain_name", rng.choice(["axis", "button", "hat", "odd"]), rng.randrange(-1, 12)]
        elif choice in (5, 6):
            call = ["layout_for", guid, name]
        elif choice == 7:
            call = ["pending_names", guid]
        elif choice in (8, 9, 10, 11):
            groups = rng.sample(GROUPS, rng.randrange(0, 4))
            order = rng.sample(KEYS, rng.randrange(0, 5))
            group_of = [[k, rng.choice(groups + ["Gone"])] for k in rng.sample(KEYS, rng.randrange(0, 4))] if groups else []
            names = [[k, rng.choice(NAMES)] for k in rng.sample(KEYS, rng.randrange(0, 4))]
            call = ["set_pending", guid, groups, order, group_of, names, name]
        elif choice == 12:
            call = ["set_pending_name", guid, rng.choice(KEYS), rng.choice(NAMES), name]
        elif choice == 13:
            call = ["friendly_name_for", guid, rng.choice(KEYS), name]
        elif choice in (14, 15):
            call = ["write_file", guid, json.dumps(rng.choice(DOCS))]
        elif choice == 16:
            call = ["write_file", guid, rng.choice(DAMAGED)]
        elif choice == 17:
            call = ["delete_file", guid]
        elif choice == 18:
            call = ["discard", rng.choice([guid, ""])]
        else:
            call = ["connect", guid, rng.random() < 0.5]
        state["events"].clear()
        answer = None
        if call[0] in ("device_info", "device_uuid", "claim", "mapping_name", "plain_name",
                       "layout_for", "pending_names"):
            answer = plain(getattr(backend, call[0])(*call[1:]))
        elif call[0] == "set_pending":
            backend.set_pending(
                call[1], call[2], call[3], [tuple(x) for x in call[4]], [tuple(x) for x in call[5]], call[6]
            )
        elif call[0] == "set_pending_name":
            store.set_pending_name(call[1], call[2], call[3], call[4])
        elif call[0] == "friendly_name_for":
            answer = store.friendly_name_for(call[1], call[2], call[3])
        elif call[0] == "write_file":
            d = [x for x in DEVICES if store.guid_key(x["guid"]) == store.guid_key(call[1])][0]
            file_path(d).write_text(call[2], encoding="utf-8")
        elif call[0] == "delete_file":
            d = [x for x in DEVICES if store.guid_key(x["guid"]) == store.guid_key(call[1])][0]
            p = file_path(d)
            if p.exists():
                p.unlink()
        elif call[0] == "discard":
            store.discard_pending(call[1])
        else:
            d = [x for x in DEVICES if store.guid_key(x["guid"]) == store.guid_key(call[1])][0]
            state["connected"][d["guid"]] = call[2]
        steps.append(
            {
                "call": call,
                "ok": answer,
                "events": list(state["events"]),
                "has_pending": store.has_pending(),
                "held": held_all(),
            }
        )
    return steps


def main():
    out = {"devices": DEVICES, "walks": {}}
    setup_dirs()
    for seed in range(1, 9):
        out["walks"][f"walk_{seed}"] = walk(seed, 90)
    OUT.write_text(json.dumps(out, ensure_ascii=False, indent=0) + "\n", encoding="utf-8")


code = 0
try:
    main()
except BaseException:
    import traceback

    traceback.print_exc()
    code = 1
finally:
    sys.stdout.flush()
    sys.stderr.flush()
    os._exit(code)
