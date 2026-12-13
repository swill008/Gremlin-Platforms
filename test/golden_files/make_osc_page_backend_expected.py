# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust OSC page backend (J2-W7, PG-O).

python test/golden_files/make_osc_page_backend_expected.py <repo root> test/golden_files/osc_page_backend_expected.json
(run with a temporary USERPROFILE; it sets one itself; needs the built gremlin_ui.pyd, the
file owner behind `gremlin.osc_device_file` is Rust).
Replayed by native/crates/ui/src/backends/osc_layout/tests.rs.

Python's `_OscLayoutBackend` (gremlin/ui/rust_install.py) over OSC's rows and file: seeded
walks of the calls the OSC page makes of its backend (inputs, uid_of, layout, set_layout,
rows_dict, load_rows, delete_row, the feedback rows and targets, clean_row, new_id, new_row,
action_inputs, stateful_labels, logical_names, vjoy_ids, check_pattern, address_error,
companion_target, template_row, seen_addresses, seen_matching, last_edit, emit_modified,
update_settings, has_actions, settings_of, companion_text, release_delay_ms, setting_keys,
shaping_keys), mixed with the program's own changes (traffic, server settings, targets, the
open profile, the Logical Device's controls, the vJoy driver). A call that raised gives the
default the Rust adapter (`PyOscBackend`) gave. After each call: the answer, whether it
raised, the signals sent, the error lines logged, the rows, the edit note and OSC's file.
"""

import json
import logging
import os
import pathlib
import random
import sys
import tempfile
import types
import uuid
from unittest import mock

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="osc-page-backend-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

from PySide6 import QtGui  # noqa: E402

_app = QtGui.QGuiApplication.instance() or QtGui.QGuiApplication([])
assert QtGui.QGuiApplication.platformName() == "offscreen"

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import osc_device_file as odf  # noqa: E402
from gremlin import osc_rows as osc_rows_mod  # noqa: E402
from gremlin import shared_state  # noqa: E402
from gremlin.osc import OSC_DEVICE_UUID, OscDevice  # noqa: E402
from gremlin.osc_rows import OscRows  # noqa: E402
from gremlin.signal import signal  # noqa: E402
from gremlin.types import InputType  # noqa: E402
from gremlin.ui import osc_device_model as odm  # noqa: E402
from gremlin.ui import rust_install  # noqa: E402

counter = [0]


def fake_uuid4():
    counter[0] += 1
    return types.SimpleNamespace(hex=f"{counter[0]:032x}")


class Capture(logging.Handler):
    def __init__(self):
        super().__init__()
        self.lines = []

    def emit(self, record):
        self.lines.append(f"{record.levelname}: {record.getMessage()}")


cap = Capture()
logging.getLogger("system").addHandler(cap)
logging.getLogger("system").setLevel(logging.DEBUG)
logging.getLogger("system").propagate = False


def take_logs():
    # The store reads History's settings when it writes; this profile has none: not ours.
    out = [t for t in cap.lines if "No parameter with key" not in t]
    cap.lines.clear()
    return out


class Notices:
    """The signals the calls make, in the order they came."""

    def __init__(self):
        self.seen = []
        for name in (
            "oscDeviceModified",
            "oscDeviceReloaded",
            "oscServerSettingsChanged",
            "oscFeedbackChanged",
            "logicalDeviceModified",
        ):
            getattr(signal, name).connect(lambda n=name: self.seen.append([n]))
        signal.showError.connect(lambda a, b: self.seen.append(["showError", a, b]))
        signal.showNotification.connect(
            lambda a, b: self.seen.append(["showNotification", a, b])
        )

    def take(self):
        out = list(self.seen)
        self.seen.clear()
        return out


notices = Notices()


def kind(text):
    return InputType.to_enum(text)


# -- the open profile (stand-ins; action_inputs and has_actions read these) ----------------


class Act:
    def __init__(self, tree):
        self.id = tree["id"]
        self._kids = [Act(k) for k in tree.get("kids", [])]

    def get_actions(self):
        return (list(self._kids), [])


class Seq:
    def __init__(self, tree):
        self.root_action = Act(tree)


class Item:
    def __init__(self, spec):
        self.input_type = kind(spec["type"])
        self.input_id = spec["id"]
        self.action_sequences = [Seq(t) for t in spec.get("actions", [])]


class Profile:
    def __init__(self, spec):
        self.inputs = {OSC_DEVICE_UUID: [Item(i) for i in spec.get("items", [])]}


def walk_ids(item):
    """The ids `action_inputs` finds under one input, in its walk order."""
    out = []
    stack = [b.root_action for b in item.action_sequences if b.root_action]
    seen = set()
    while stack:
        action = stack.pop()
        if id(action) in seen:
            continue
        seen.add(id(action))
        out.append(str(action.id))
        stack.extend(action.get_actions()[0])
    return out


def profile_ports(spec):
    profile = Profile(spec)
    items = profile.inputs[OSC_DEVICE_UUID]
    return {
        "walk": [
            [InputType.to_string(i.input_type), i.input_id, walk_ids(i)] for i in items
        ],
        "actions_on": [
            [InputType.to_string(i.input_type), i.input_id]
            for i in items
            if i.action_sequences
        ],
    }


# -- the harness state the calls read --------------------------------------------------------

env = {
    "profile": None,
    "traffic": [],
    "stateful": [],
    "logical": [],
    "vjoy": [],
    "pc": [],
}


def write_file_doc(doc):
    path = odf.path()
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(doc, indent=2) + "\n", encoding="utf-8")


def read_file_doc():
    path = odf.path()
    return json.loads(path.read_text(encoding="utf-8")) if path.exists() else None


class FakeLogical:
    def to_dict(self):
        return {"controls": list(env["logical"])}


def rows_state(rows):
    return {
        "inputs": rows.to_dict()["inputs"],
        "dirty": rows.dirty,
        "layout": rows.layout,
        "names": rows.names,
        "unreadable": [[i, e] for i, e in rows.unreadable],
        "warnings": list(rows.load_warnings),
    }


# -- the calls ---------------------------------------------------------------------------------

LABELS = [
    "/fire",
    "/gear",
    "/flaps",
    "/trim/*",
    "/pat/{a,b}",
    "/Zoom",
    "/ünï",
    "/throttle",
    "/slider",
    "/enc",
    "/cmd",
    "/a b",
    "bad",
    "",
]
ADDRESSES = LABELS + ["/FIRE", " /fire ", "/x[", "/x{", "/a/*/b", "/#bad", "/a!b"]
GROUPS = ["", "A", " a ", "Stick", "b", "Group B"]


VALID = [
    "/fire",
    "/gear",
    "/flaps",
    "/trim/*",
    "/pat/{a,b}",
    "/Zoom",
    "/\u00fcn\u00ef",
    "/throttle",
    "/slider",
    "/enc",
    "/cmd",
    "/hat",
    "/trim/pitch",
    "/Gear/Up",
]
BAD = ["/a b", "bad", "", "/x["]


def mk_row(rng, n, label):
    mode = rng.choice(["button", "button", "button", "axis", "encoder", "tap"])
    row = {
        "uid": rng.choice([None, f"u{n}", f"u{n}", f"w{rng.randrange(4)}"]),
        "type": "axis" if mode in ("axis",) else "button",
        "label": label,
        "mode": mode,
    }
    if rng.random() < 0.4:
        row["id"] = rng.randrange(0, 6)
    if mode == "encoder":
        row["enc_output"] = rng.choice(["axis", "pulse_cw", "pulse_ccw"])
        row["enc_step"] = rng.choice([0.05, 0.1, 0.5])
        row["enc_format"] = rng.choice(["auto", "direction", "signed"])
        row["enc_accel"] = rng.choice(["off", "low", "medium", "high"])
    if mode == "axis":
        row["range_min"] = rng.choice([0, -1, 0.5])
        row["range_max"] = rng.choice([1, 100, 127])
        row["invert"] = rng.random() < 0.3
        row["deadzone"] = rng.choice([[0, 0], [-0.1, 0.1], [-0.5, 0.2]])
    if rng.random() < 0.2:
        row["cmd_mode"] = "data"
        row["data"] = rng.choice([["1", "2"], ["a"], ["1.5"]])
    if rng.random() < 0.15:
        row["source"] = rng.choice([0, 1, 2])
    if rng.random() < 0.2:
        row["delay_ms"] = rng.choice([0, 100, 2500, 20000])
    if rng.random() < 0.2:
        row["trigger"] = rng.random() < 0.5
    return row


def mk_rows(rng, held):
    rows = []
    count = rng.randrange(2, 8)
    labels = rng.sample(VALID, count)
    for n in range(count):
        if held and rng.random() < 0.25:
            rows.append(dict(rng.choice(held)))
        else:
            label = labels[n] if rng.random() < 0.9 else rng.choice(BAD)
            rows.append(mk_row(rng, n, label))
    if rng.random() < 0.15:
        rows.append("junk")
    if rng.random() < 0.1:
        rows.append({"uid": "x", "label": "bad address"})
    return rows


FB_SOURCES = [
    {"kind": "mode", "device": None, "input": None},
    {"kind": "vjoy_button", "device": 1, "input": 2},
    {"kind": "vjoy_axis", "device": 2, "input": 1},
    {"kind": "logical", "device": None, "input": "l1"},
    {"kind": "osc_input", "device": None, "input": "u1"},
    {"kind": "action_state", "device": None, "action": "a1"},
    {"kind": "paused", "device": None, "input": None},
    {"kind": "bogus"},
]


def mk_fb(rng, n):
    row = {
        "enabled": rng.random() < 0.8,
        "source": rng.choice(FB_SOURCES),
        "target": rng.choice(["reply", "t0", "t1", "nope", ""]),
        "address": rng.choice(["/gremlin/mode", "/a/b", "/x", "bad", "/has space", ""]),
        "min": rng.choice([0.0, 0, -1]),
        "max": rng.choice([1.0, 1, 5]),
        "type": rng.choice(["auto", "int", "float", "bool", "text", "zzz"]),
    }
    if rng.random() < 0.5:
        row["id"] = rng.choice([f"f{n}", f"f{n}", "dup", ""])
    if rng.random() < 0.15:
        row["input"] = rng.choice(["u1", "u2", ""])
    if rng.random() < 0.1:
        row["template"] = rng.choice(TEMPLATES)
    if rng.random() < 0.1:
        row["extra"] = [1, 2]
    return row


TEMPLATES = ["companion_variable", "companion_text", "companion_color"]


def mk_settings(rng):
    out = {}
    if rng.random() < 0.5:
        out["address"] = rng.choice(ADDRESSES)
    for key, pool in (
        ("mode", ["button", "axis", "encoder", "tap", "bogus"]),
        ("cmd_mode", ["message", "data"]),
        ("data", [["1"], ["a", "b"], []]),
        ("source", [0, 1, 2, 9]),
        ("range_min", [0, -1, 0.5, "x"]),
        ("range_max", [1, 127, 0]),
        ("trigger", [True, False, None]),
        ("delay_ms", [0, 100, 20000, None, -5]),
        ("enc_format", ["auto", "signed", "zz"]),
        ("enc_step", [0.05, 0.5, 5]),
        ("enc_output", ["axis", "pulse_cw", "zz"]),
        ("enc_accel", ["off", "high", "zz"]),
        ("invert", [True, False]),
        ("deadzone_low", [-0.2, -1.5, 0.0]),
        ("deadzone_high", [0.2, 1.5, 0.0]),
    ):
        if rng.random() < 0.25:
            out[key] = rng.choice(pool)
    return out


def jt(text):
    return json.loads(text)


def run_walk(seed, length):
    rng = random.Random(seed)
    counter[0] = 0
    OscDevice().rows = OscRows()
    env.update(profile=None, traffic=[], stateful=[], logical=[], vjoy=[], pc=[])
    shared_state.current_profile = None
    odm._EDIT["serial"] = 0
    odm._EDIT["label"] = ""
    path = odf.path()
    if path.exists():
        path.unlink()
    backend = rust_install._OscLayoutBackend(lambda: env["profile"])
    held_rows = []
    steps = []
    notices.take()
    take_logs()
    n = 0

    def uids():
        return [r.uid for r in OscDevice().rows.rows()]

    def a_uid():
        got = uids()
        return rng.choice(got + ["nope", ""]) if got and rng.random() < 0.85 else "nope"

    for index in range(length):
        rows = OscDevice().rows
        choice = rng.randrange(40)
        call = None
        harness = None
        if index == 0:
            call = ["load_rows", json.dumps(mk_rows(rng, held_rows))]
        elif choice == 0:
            call = ["inputs"]
        elif choice == 1:
            call = ["uid_of", rng.choice(["axis", "button"]), rng.randrange(0, 6)]
        elif choice == 2:
            call = ["layout"]
        elif choice == 3:
            keys = [f"osc:{u}" for u in uids()] + ["osc:nope", "", " osc:x "]
            groups = [rng.choice(GROUPS) for _ in range(rng.randrange(0, 4))]
            order = (
                [rng.choice(keys) for _ in range(rng.randrange(0, 5))] if keys else []
            )
            group_of = (
                [
                    [rng.choice(keys), rng.choice(groups + GROUPS)]
                    for _ in range(rng.randrange(0, 4))
                ]
                if keys
                else []
            )
            names = (
                [
                    [rng.choice(keys), rng.choice(["", "Fire", " Gear ", "x"])]
                    for _ in range(rng.randrange(0, 4))
                ]
                if keys
                else []
            )
            call = ["set_layout", groups, order, group_of, names]
        elif choice == 4:
            call = ["rows_dict"]
        elif choice == 5:
            call = ["load_rows", json.dumps(mk_rows(rng, held_rows))]
        elif choice == 7:
            call = ["delete_row", a_uid()]
        elif choice == 8:
            call = ["stored_feedback"]
        elif choice == 9:
            call = ["read_feedback"]
        elif choice in (10, 11):
            fb = [mk_fb(rng, n + k) for k in range(rng.randrange(0, 4))]
            if rng.random() < 0.1:
                fb.append("junk")
            n += 4
            call = ["write_feedback", json.dumps(fb)]
        elif choice == 12:
            call = ["read_targets"]
        elif choice == 13:
            call = ["clean_row", json.dumps(mk_fb(rng, n))]
        elif choice == 14:
            call = ["new_id"]
        elif choice == 15:
            call = ["new_row"]
        elif choice == 16:
            call = ["action_inputs"]
        elif choice == 17:
            call = ["stateful_labels"]
        elif choice == 18:
            call = ["logical_names"]
        elif choice == 19:
            call = ["vjoy_ids"]
        elif choice == 20:
            call = ["check_pattern", rng.choice(ADDRESSES)]
        elif choice == 21:
            call = ["address_error", rng.choice(ADDRESSES)]
        elif choice == 22:
            call = ["companion_target"]
        elif choice == 23:
            call = [
                "template_row",
                rng.choice(TEMPLATES + ["bogus"]),
                rng.choice(["t0", "x", ""]),
            ]
        elif choice == 24:
            call = ["seen_addresses"]
        elif choice == 25:
            seen = rng.choice([None, None, ["/fire", "/Fire", "/gear/1", "/a/b"], []])
            call = ["seen_matching", rng.choice(ADDRESSES), seen]
        elif choice == 26:
            call = ["last_edit"]
        elif choice == 27:
            call = ["emit_modified"]
        elif choice in (28, 29):
            call = ["update_settings", a_uid(), json.dumps(mk_settings(rng))]
        elif choice == 30:
            call = ["has_actions", a_uid()]
        elif choice == 31:
            call = ["settings_of", a_uid()]
        elif choice == 32:
            call = ["companion_text", a_uid()]
        elif choice == 33:
            call = ["release_delay_ms"]
        elif choice == 34:
            call = [rng.choice(["setting_keys", "shaping_keys"])]
        elif choice == 35:
            harness = [
                "traffic",
                [
                    [
                        rng.choice(["in", "in", "out"]),
                        rng.choice(ADDRESSES[:8] + ["/Fire", "/a/b"]),
                    ]
                    for _ in range(rng.randrange(0, 6))
                ],
            ]
        elif choice == 36:
            harness = [
                "server",
                {
                    "host": rng.choice(["", "0.0.0.0", "192.168.1.5", "localhost"]),
                    "port": rng.choice([8001, 9000]),
                    "autorelease_delay_ms": rng.choice([0, 50, 250, 1000]),
                },
            ]
        elif choice == 37:
            harness = [
                "targets",
                rng.choice(
                    [
                        [],
                        [
                            {
                                "id": "t0",
                                "name": "Default",
                                "host": "127.0.0.1",
                                "port": 8000,
                            }
                        ],
                        [
                            {
                                "id": "t1",
                                "name": "Companion",
                                "host": "127.0.0.1",
                                "port": 12321,
                            }
                        ],
                        [
                            {
                                "id": "t2",
                                "name": "Other",
                                "host": "10.0.0.2",
                                "port": 9000,
                            }
                        ],
                    ]
                ),
            ]
        elif choice == 38:
            have = [
                (InputType.to_string(r.input_type), r.input_id) for r in rows.rows()
            ]
            items = []
            for k in range(rng.randrange(0, 5)):
                pick = (
                    rng.choice(have)
                    if have and rng.random() < 0.8
                    else ("button", rng.randrange(0, 4))
                )
                items.append(
                    {
                        "type": pick[0],
                        "id": pick[1],
                        "actions": [
                            {
                                "id": f"a{rng.randrange(6)}",
                                "kids": [
                                    {
                                        "id": f"a{rng.randrange(6)}",
                                        "kids": [{"id": f"a{rng.randrange(6)}"}],
                                    }
                                    for _ in range(rng.randrange(0, 3))
                                ],
                            }
                            for _ in range(rng.randrange(0, 3))
                        ],
                    }
                )
            stateful = [
                [f"a{rng.randrange(6)}", rng.choice(["Toggle · one", "Tempo", "Z"])]
                for _ in range(rng.randrange(0, 4))
            ]
            harness = ["profile", {"items": items, "stateful": stateful}]
        else:
            harness = [
                rng.choice(["logical", "vjoy"]),
                None,
            ]
            if harness[0] == "logical":
                harness[1] = [
                    rng.choice(
                        [
                            {"uid": "l1", "label": "Axis 1", "user-label": "Throttle"},
                            {"uid": "l2", "label": "Button 1"},
                            {"uid": "", "label": "no uid"},
                            {"uid": "l3"},
                        ]
                    )
                    for _ in range(rng.randrange(0, 4))
                ]
            else:
                harness[1] = rng.choice([[], [1, 2, 3], [4], [1, 16]])
        out = {}
        if harness is not None:
            what, value = harness
            if what == "traffic":
                env["traffic"] = [{"direction": d, "address": a} for d, a in value]
            elif what == "server":
                odf.write_server(value, "gen")
            elif what == "targets":
                odf.write_targets(value, "gen")
            elif what == "profile":
                env["profile"] = Profile(value)
                shared_state.current_profile = env["profile"]
                env["stateful"] = value["stateful"]
                out["ports"] = profile_ports(value)
            elif what == "logical":
                env["logical"] = value
            elif what == "vjoy":
                env["vjoy"] = value
            step = {"harness": harness, **out}
            step.update(
                notices=notices.take(),
                logs=take_logs(),
                state=rows_state(OscDevice().rows),
                file=read_file_doc(),
                edit=list(odm.last_edit()),
            )
            steps.append(step)
            continue
        name, args = call[0], call[1:]
        held_rows.extend(
            [r for r in json.loads(call[1]) if isinstance(r, dict)]
            if name == "load_rows"
            else []
        )
        step = {"call": call}
        try:
            raw = getattr(backend, name)(*args)
            step["raised"] = False
        except Exception as error:  # noqa: BLE001
            step["raised"] = [type(error).__name__, str(error)]
            raw = None
        step["answer"] = adapt(name, raw, step["raised"])
        step.update(
            notices=notices.take(),
            logs=take_logs(),
            state=rows_state(OscDevice().rows),
            file=read_file_doc(),
            edit=list(odm.last_edit()),
        )
        steps.append(step)
    return steps


DEFAULTS = {
    "inputs": [],
    "uid_of": None,
    "layout": [[], [], [], []],
    "rows_dict": None,
    "stored_feedback": [],
    "read_feedback": [],
    "read_targets": [],
    "new_id": "",
    "new_row": None,
    "action_inputs": [],
    "stateful_labels": [],
    "logical_names": [],
    "vjoy_ids": [1],
    "check_pattern": "",
    "template_row": [False, ""],
    "seen_addresses": [],
    "seen_matching": [],
    "last_edit": [0, ""],
    "update_settings": "",
    "has_actions": False,
    "settings_of": {},
    "companion_text": "",
    "release_delay_ms": 0,
    "address_error": "",
    "setting_keys": [],
    "shaping_keys": [],
}

JSON_TEXT = {
    "inputs",
    "rows_dict",
    "stored_feedback",
    "read_feedback",
    "read_targets",
    "new_row",
    "settings_of",
}


def adapt(name, raw, raised):
    """The answer as the Rust adapter saw it (an exception: its default)."""
    if name in ("write_feedback", "companion_target"):
        if raised:
            return {"err": raised[1]}
        return {"ok": raw if name == "companion_target" else None}
    if name in ("set_layout", "load_rows", "delete_row", "emit_modified"):
        return None
    if name == "clean_row":
        return None if raised else jt(raw)
    if raised:
        return DEFAULTS[name]
    if name in JSON_TEXT:
        return jt(raw)
    if name == "template_row":
        ok, text = raw
        return [ok, jt(text) if ok else text]
    if name == "layout":
        groups, order, group_of, names = raw
        return [groups, order, [list(p) for p in group_of], [list(p) for p in names]]
    if name in ("action_inputs", "stateful_labels", "logical_names"):
        return [list(p) for p in raw]
    if name == "last_edit":
        return list(raw)
    return raw


def main():
    # stand-ins: the Logical Device's controls, the vJoy driver, the OSC Monitor's traffic,
    # this PC's addresses, the stateful actions and the clipboard (never the real one)
    with (
        # only the rows' and the file's ids (the store's writer takes uuids of its own)
        mock.patch.object(
            osc_rows_mod, "uuid", types.SimpleNamespace(uuid4=fake_uuid4)
        ),
        mock.patch.object(
            odf, "uuid", types.SimpleNamespace(uuid4=fake_uuid4, UUID=uuid.UUID)
        ),
        mock.patch("gremlin.logical_device.LogicalDevice", lambda: FakeLogical()),
        mock.patch("gremlin.modules.output.vjoy_ids", lambda: list(env["vjoy"])),
        mock.patch("gremlin.osc_traffic.recent", lambda: list(env["traffic"])),
        mock.patch("gremlin.osc.local_ipv4_addresses", lambda: list(env["pc"])),
        mock.patch(
            "gremlin.action_state.stateful_actions",
            lambda profile: [tuple(p) for p in env["stateful"]],
        ),
        mock.patch.object(odm, "copy_text", lambda text: False),
    ):
        out = {f"walk_{seed}": run_walk(seed, 100) for seed in range(1, 7)}
    body = []
    for name, steps in out.items():
        inner = ",\n".join(json.dumps(step, ensure_ascii=False) for step in steps)
        body.append(json.dumps(name) + ":[\n" + inner + "]")
    OUT.write_text("{" + ",\n".join(body) + "}\n", encoding="utf-8")
    print("wrote", OUT)


try:
    main()
finally:
    sys.stdout.flush()
    os._exit(0)
