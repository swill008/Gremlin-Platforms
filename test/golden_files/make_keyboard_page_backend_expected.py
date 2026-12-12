# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust Keyboard page backend (PG-K).

python test/golden_files/make_keyboard_page_backend_expected.py <repo root> test/golden_files/keyboard_page_backend_expected.json
(run with a temporary USERPROFILE; it sets one itself; no hook thread is started: the generator
turns the event hook off before any program module loads and asserts it).
Replayed by native/crates/ui/src/backends/keyboard_layout/tests.rs.

Python's `_KeyboardBackend` (gremlin/ui/rust_install.py) over the real module store (module files
in a temporary home) and a fake key layout (`keyboard._scan_code_to_virtual_code` and
`_virtual_input_to_unicode` answer from a table; the real Windows layout never decides a test):
seeded walks of the calls the Keyboard page makes of it (guid_text, layout, friendly_name_for,
friendly_name, set_pending, profile_codes, key_name, virtual_code, follow_state) and of the
program's side (the Keyboard module file written, deleted or damaged, the held layouts discarded
or another device's changed, the profile's keys and the options changed). After each call: the
answer, the notices the held layouts told, how many times the backend told the models to read
the layout again (`keyboard_pending`), and what each device holds unsaved.
"""

import threading

import json
import os
import pathlib
import random
import sys
import tempfile
import types
from unittest import mock

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="keyboard-page-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

# Before any program module: no event hook (incident 2026-12-12).
import gremlin.windows_event_hook  # noqa: E402

gremlin.windows_event_hook.enabled = False

from PySide6 import QtGui  # noqa: E402

_app = QtGui.QGuiApplication.instance() or QtGui.QGuiApplication([])
assert QtGui.QGuiApplication.platformName() == "offscreen"

import dill  # noqa: E402
from gremlin import keyboard, shared_state  # noqa: E402
from gremlin.config import Configuration  # noqa: E402
from gremlin.modules import store  # noqa: E402
from gremlin.ui import rust_install  # noqa: E402

KEYBOARD = str(dill.UUID_Keyboard)
STICK = "11111111-1111-1111-1111-111111111111"

# The fake layout: (scan code, or 0xE0 << 8 | scan code when extended) -> virtual key; virtual key
# -> text (None: the layout gives no text and the name is the virtual code as 0x..).
LAYOUT_VK = {
    0x1E: 0x41,
    0x30: 0x42,
    0x2E: 0x43,
    0x20: 0x44,
    0x70: 0x70,
    0x71: 0x71,
    0x72: 0x51,
    0xE04B: 0x25,
    0xE050: 0x28,
    0xE01D: 0xA3,
    0x1D: 0xA2,
    0x11: 0x57,
    0xE070: 0x52,
}
LAYOUT_TEXT = {
    0x41: "a",
    0x42: "b",
    0x44: "d",
    0x70: "ä",
    0x71: "ß",
    0x51: "q",
    0x57: "w",
    0x52: "r",
}
SCANS = [
    0x3B,
    0x1E,
    0x30,
    0x2E,
    0x20,
    0x39,
    0x1D,
    0x2A,
    0x38,
    0x4B,
    0x50,
    0x70,
    0x71,
    0x72,
    0x99,
    0xFF,
    0x1FF,
    0x0,
    0xFFFF,
    0x11,
]


def fake_scan_to_virtual(scan_code, is_extended):
    value = (0xE0 << 8 | scan_code) if is_extended else scan_code
    return LAYOUT_VK.get(value, 0xFF)


def fake_virtual_to_text(virtual_code):
    text = LAYOUT_TEXT.get(virtual_code)
    return text.upper() if text is not None else hex(virtual_code)


keyboard._scan_code_to_virtual_code = fake_scan_to_virtual
keyboard._virtual_input_to_unicode = fake_virtual_to_text

DOCS = [
    {
        "claim": {
            "keys": [30, 48, 65611],
            "friendly": {"key:30": " Fire ", "key:48": "Left"},
        },
        "layout": {"groups": ["A"], "order": ["key:30"], "group_of": {"key:30": "A"}},
    },
    {},
    {
        "claim": {
            "keys": [30, "x", 0],
            "friendly": {"key:30": 12, "key:7": "", "key:9": None, "key:65611": " n "},
        },
        "layout": {
            "groups": [" G ", "G", 7, "", None],
            "order": ["key:30", " key:30", "key:48", 3],
            "group_of": {"key:30": " G ", "key:48": "Nope", "key:9": "7"},
        },
    },
    {"claim": "junk", "layout": "junk"},
    {
        "claim": {"friendly": {"key:57": "Space", "key:1": "Esc"}},
        "layout": {
            "groups": ["Left", "Right"],
            "order": ["key:57", "key:1", "key:xx"],
            "group_of": {"key:57": "Left", "key:1": "Right", "key:xx": "Left"},
        },
    },
    {"claim": {"keys": [1]}, "layout": {"groups": None, "order": {}, "group_of": []}},
]
DAMAGED = ["{not json", "[1, 2]", '"text"', ""]
GROUPS = ["", "A", " A ", "Left", "Right", "G", "7", "Z z"]
IDENTS = [30, 48, 57, 1, 7, 0, 65611, 65611 + 0x30, 0xFFFF, 0x1FFFF]
KEYS = [f"key:{i}" for i in IDENTS] + ["junk", " key:30", "key:x", "key:"]
NAMES = ["", "Fire", " Trigger ", "Roll", "x", "   ", "Ünï", "12"]

state = {
    "events": [],
    "pending_calls": 0,
    "profile": None,
    "follow": [True, False, False],
}


class Runtime:
    @staticmethod
    def keyboard_pending():
        state["pending_calls"] += 1


rust_install.rust_ui = types.SimpleNamespace(load=lambda: Runtime)
store.add_pending_listener(lambda what, guid: state["events"].append([what, guid]))


def plain(value):
    return json.loads(json.dumps(value))


def file_path(name, guid):
    return store.module_file(name, guid)


def held_all():
    return {
        key: store.pending_layout(g)
        for key, g in (("keyboard", KEYBOARD), ("stick", STICK))
    }


def profile_of(codes):
    if codes is None:
        return None
    items = [types.SimpleNamespace(input_id=tuple(c)) for c in codes]
    return types.SimpleNamespace(inputs={dill.UUID_Keyboard: items})


def fake_value(self, *path):
    if tuple(path) == ("ui", "general", "input-highlighting"):
        return state["follow"][0]
    return fake_value.original(self, *path)


fake_value.original = Configuration.value


def walk(seed, length):
    rng = random.Random(seed)
    store.discard_pending("")
    for name, guid in (("Keyboard", KEYBOARD), ("Stick", STICK)):
        p = file_path(name, guid)
        if p.exists():
            p.unlink()
    state["events"].clear()
    state["pending_calls"] = 0
    state["profile"] = None
    state["follow"] = [True, False, False]
    backend = rust_install._KeyboardBackend(lambda: profile_of(state["profile"]))
    store.add_pending_listener(backend.pending_changed)
    steps = []

    def a_guid():
        return rng.choice(
            [
                KEYBOARD,
                KEYBOARD,
                KEYBOARD.upper(),
                KEYBOARD.strip("{}"),
                STICK,
                "",
                "{" + STICK + "}",
            ]
        )

    try:
        for _ in range(length):
            choice = rng.randrange(26)
            if choice == 0:
                call = ["guid_text"]
            elif choice in (1, 2):
                call = ["layout"]
            elif choice == 3:
                call = ["friendly_name_for", rng.choice(IDENTS)]
            elif choice == 4:
                call = ["friendly_name", rng.choice(IDENTS)]
            elif choice in (5, 6, 7, 8):
                groups = rng.sample(GROUPS, rng.randrange(0, 4))
                order = rng.sample(KEYS, rng.randrange(0, 5))
                group_of = (
                    [
                        [k, rng.choice(groups + ["Gone"])]
                        for k in rng.sample(KEYS, rng.randrange(0, 4))
                    ]
                    if groups
                    else []
                )
                names = [
                    [k, rng.choice(NAMES)]
                    for k in rng.sample(KEYS, rng.randrange(0, 4))
                ]
                if rng.random() < 0.2 and names:
                    names.append([names[0][0], rng.choice(NAMES)])
                call = ["set_pending", groups, order, group_of, names]
            elif choice == 9:
                call = [
                    "set_pending_name",
                    KEYBOARD,
                    rng.choice(KEYS),
                    rng.choice(NAMES),
                ]
            elif choice == 10:
                call = [
                    "set_pending_name",
                    STICK,
                    rng.choice(["axis:1", "button:2"]),
                    rng.choice(NAMES),
                ]
            elif choice in (11, 12):
                call = ["profile_codes"]
            elif choice == 13:
                n = rng.randrange(0, 6)
                codes = [
                    [rng.choice(SCANS[:12] + [0x5B]), rng.choice([False, True])]
                    for _ in range(n)
                ]
                call = ["set_profile", None if rng.random() < 0.15 else codes]
            elif choice in (14, 15):
                call = ["key_name", rng.choice(SCANS), rng.choice([False, True])]
            elif choice in (16, 17):
                call = ["virtual_code", rng.choice(SCANS), rng.choice([False, True])]
            elif choice == 18:
                call = [
                    "set_follow",
                    [rng.random() < 0.7, rng.random() < 0.3, rng.random() < 0.3],
                ]
            elif choice == 19:
                call = ["follow_state"]
            elif choice in (20, 21):
                call = ["write_file", json.dumps(rng.choice(DOCS))]
            elif choice == 22:
                call = ["write_file", rng.choice(DAMAGED)]
            elif choice == 23:
                call = ["delete_file", rng.choice([KEYBOARD, STICK])]
            elif choice == 24:
                call = ["discard", a_guid()]
            else:
                call = [
                    "pending_changed",
                    rng.choice(["changed", "saved", "discarded", "replaced", "other"]),
                    a_guid(),
                ]
            state["events"].clear()
            state["pending_calls"] = 0
            answer = None
            name = call[0]
            if name in ("guid_text", "layout", "profile_codes", "follow_state"):
                answer = plain(getattr(backend, name)())
            elif name in ("friendly_name_for", "friendly_name"):
                answer = getattr(backend, name)(call[1])
            elif name in ("key_name", "virtual_code"):
                answer = getattr(backend, name)(call[1], call[2])
            elif name == "set_pending":
                backend.set_pending(
                    call[1],
                    call[2],
                    [tuple(x) for x in call[3]],
                    [tuple(x) for x in call[4]],
                )
            elif name == "set_pending_name":
                store.set_pending_name(
                    call[1],
                    call[2],
                    call[3],
                    "Keyboard" if call[1] == KEYBOARD else "Stick",
                )
            elif name == "set_profile":
                state["profile"] = call[1]
            elif name == "set_follow":
                state["follow"] = call[1]
            elif name == "write_file":
                store.ensure_device_dir("Keyboard", KEYBOARD)
                file_path("Keyboard", KEYBOARD).write_text(call[1], encoding="utf-8")
            elif name == "delete_file":
                device = "Keyboard" if call[1] == KEYBOARD else "Stick"
                store.delete_path(file_path(device, call[1]), "test")
            elif name == "discard":
                store.discard_pending(call[1])
            else:
                backend.pending_changed(call[1], call[2])
            steps.append(
                {
                    "call": call,
                    "ok": answer,
                    "events": list(state["events"]),
                    "reloads": state["pending_calls"],
                    "has_pending": store.has_pending(),
                    "held": held_all(),
                    "file": file_path("Keyboard", KEYBOARD).exists(),
                }
            )
    finally:
        store.remove_pending_listener(backend.pending_changed)
    return steps


def follow_patches():
    return (
        mock.patch.object(Configuration, "value", fake_value),
        mock.patch.object(
            shared_state, "suspend_input_highlighting", lambda: state["follow"][1]
        ),
        mock.patch.object(shared_state, "runtime_active", lambda: state["follow"][2]),
    )


def main():
    store.ensure_device_dir("Keyboard", KEYBOARD)
    store.ensure_device_dir("Stick", STICK)
    table = {
        "vk": {str(k): v for k, v in LAYOUT_VK.items()},
        "text": {str(k): v for k, v in LAYOUT_TEXT.items()},
    }
    out = {"keyboard_guid": KEYBOARD, "layout": table, "walks": {}}
    a, b, c = follow_patches()
    with a, b, c:
        for seed in range(1, 9):
            out["walks"][f"walk_{seed}"] = walk(seed, 100)
    # The walk's own thread check: nothing but the main thread and Qt's own.
    bad = [t.name for t in threading.enumerate() if "hook" in t.name.lower()]
    assert not bad, bad
    OUT.write_text(
        json.dumps(out, ensure_ascii=False, indent=0) + "\n", encoding="utf-8"
    )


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
