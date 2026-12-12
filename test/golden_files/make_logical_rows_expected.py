# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust Logical Device rows owner tests (J2-W7).

python test/golden_files/make_logical_rows_expected.py <repo root> test/golden_files/logical_rows_expected.json
(run with a temporary USERPROFILE; it sets one itself). Replayed by
native/crates/core/src/logical_device/tests.rs.

Two parts:

  rows   LogicalRows (gremlin/logical_device.py) shown through LogicalDevice(): sequences of
         edits (handwritten ones and seeded random walks), live values and the lookups
         (by_uid, uid_of, resolve_logical_reference ...). After each call: the answer or the
         exception (class, str), to_dict(), the label lookup, dirty, whether the edit note
         (edits.note_edit) was made, how many logicalDeviceModified went out once the event
         loop ran (the burst notice), and the error lines logged.
  files  logical_device_file.load / save / save_if_dirty and the store's reload over the
         Logical Device's module file (needs the built gremlin_ui.pyd): the file after each
         step, the warnings, the rows and the notices. Only made with --files.
"""

import json
import logging
import os
import pathlib
import random
import sys
import tempfile
import types

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
WITH_FILES = "--files" in sys.argv
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="logical-rows-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

from PySide6 import QtCore, QtGui  # noqa: E402

_app = QtGui.QGuiApplication.instance() or QtGui.QGuiApplication([])
assert QtGui.QGuiApplication.platformName() == "offscreen"

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import logical_device as ld  # noqa: E402
from gremlin.signal import signal  # noqa: E402
from gremlin.types import HatDirection, InputType  # noqa: E402

counter = [0]


def fake_uuid4():
    counter[0] += 1
    return types.SimpleNamespace(hex=f"{counter[0]:032x}")


# Only the rows' own uids count (the store and History make theirs too).
ld.uuid = types.SimpleNamespace(uuid4=fake_uuid4)

edits = [0]


def fake_note_edit():
    edits[0] += 1


ld.note_edit = fake_note_edit


class Capture(logging.Handler):
    def __init__(self):
        super().__init__()
        self.lines = []

    def emit(self, record):
        self.lines.append(f"{record.levelname}: {record.getMessage()}")


capture = Capture()
logging.getLogger("system").addHandler(capture)
logging.getLogger("system").setLevel(logging.DEBUG)
logging.getLogger("system").propagate = False

notices = [0]
signal.logicalDeviceModified.connect(lambda: notices.__setitem__(0, notices[0] + 1))

TYPES = {
    "axis": InputType.JoystickAxis,
    "button": InputType.JoystickButton,
    "hat": InputType.JoystickHat,
}


def run_loop():
    for _ in range(4):
        QtCore.QCoreApplication.processEvents()
        QtCore.QCoreApplication.sendPostedEvents()


def ref_of(ref):
    if isinstance(ref, list):
        return ld.LogicalRows.Input.Identifier(TYPES[ref[0]], ref[1])
    return ref


def ident_json(ident):
    if ident is None:
        return None
    return [InputType.to_string(ident.type), ident.id]


def value_json(value):
    if isinstance(value, HatDirection):
        return {"hat": value.name}
    if isinstance(value, bool):
        return {"button": value}
    if isinstance(value, float):
        return {"axis": value}
    return {"other": repr(value)}


def value_of(op_value):
    if "hat" in op_value:
        return HatDirection[op_value["hat"]]
    if "button" in op_value:
        return bool(op_value["button"])
    return float(op_value["axis"])


def memento_json(memo):
    return {
        "groups": list(memo["groups"]),
        "inputs": [
            {**entry, "type": InputType.to_string(entry["type"])}
            for entry in memo["inputs"]
        ],
    }


def memento_of(data):
    return {
        **({"groups": list(data["groups"])} if "groups" in data else {}),
        **(
            {
                "inputs": [
                    {**entry, "type": TYPES[entry["type"]]} for entry in data["inputs"]
                ]
            }
            if "inputs" in data
            else {}
        ),
    }


def call(rows, op, saved):
    name = op[0]
    if name == "create":
        made = rows.create(
            TYPES[op[1]], op[2], op[3], user_label=op[4], group=op[5], uid=op[6]
        )
        return [InputType.to_string(made.type), made.id, made.label, made.uid]
    if name == "create_many":
        made = rows.create_many(TYPES[op[1]], op[2], op[3], op[4])
        return [[InputType.to_string(m.type), m.id, m.label] for m in made]
    if name == "set_label":
        return rows.set_label(op[1], op[2])
    if name == "delete":
        return rows.delete(ref_of(op[1]))
    if name == "set_user_label":
        return rows.set_user_label(ref_of(op[1]), op[2])
    if name == "set_hide":
        rows[ref_of(op[1])].hide_system = op[2]
        return None
    if name == "set_member_group":
        return rows.set_member_group(ref_of(op[1]), op[2])
    if name == "ensure_group":
        return rows.ensure_group(op[1])
    if name == "rename_group":
        return rows.rename_group(op[1], op[2])
    if name == "delete_group":
        return rows.delete_group(op[1])
    if name == "place":
        before = ref_of(op[3]) if op[3] is not None else None
        return rows.place(ref_of(op[1]), op[2], before)
    if name == "move_group_before":
        return rows.move_group_before(op[1], op[2])
    if name == "sort_within":
        return rows.sort_within(op[1])
    if name == "sort_groups":
        return rows.sort_groups()
    if name == "set_groups":
        return rows.set_groups(op[1])
    if name == "memento":
        memo = memento_json(rows.memento())
        saved.append(memo)
        return memo
    if name == "restore":
        return rows.restore(memento_of(op[1]))
    if name == "load":
        rows.load_dict(op[1], keep_unreadable=op[2])
        return {
            "unreadable": [[i, e] for i, e in rows.unreadable],
            "warnings": rows.load_warnings,
        }
    if name == "reset":
        return rows.reset()
    if name == "mark_saved":
        return rows.mark_saved()
    if name == "update":
        rows[ref_of(op[1])].update(value_of(op[2]))
        return None
    if name == "nudge":
        return rows[ref_of(op[1])].nudge(op[2])
    if name == "to_neutral":
        return rows[ref_of(op[1])].to_neutral()
    if name == "reset_values":
        return rows.reset_values()
    if name == "value":
        return value_json(rows[ref_of(op[1])]._value)
    if name == "by_uid":
        item = rows.by_uid(op[1])
        return (
            None
            if item is None
            else [InputType.to_string(item.type), item.id, item.label]
        )
    if name == "uid_of":
        return rows.uid_of(TYPES[op[1]], op[2])
    if name == "identifier_of_uid":
        return ident_json(rows.identifier_of_uid(op[1]))
    if name == "exists":
        return rows.exists(ref_of(op[1]))
    if name in ("axis", "button", "hat"):
        item = getattr(rows, name)(op[1])
        return [InputType.to_string(item.type), item.id, item.label]
    if name == "resolve":
        kind = TYPES[op[2]] if op[2] is not None else None
        ident, uid = ld.resolve_logical_reference(op[1], kind, op[3])
        return [ident_json(ident), uid]
    if name == "inputs_of_type":
        return [
            [InputType.to_string(i.type), i.id, i.label]
            for i in rows.inputs_of_type([TYPES[t] for t in op[1]])
        ]
    if name == "names":
        item = rows[ref_of(op[1])]
        return [
            item.system_name,
            item.second_name,
            item.row_title,
            item.choice_label,
            item.key(),
        ]
    if name == "counts":
        return [rows.axis_count, rows.button_count, rows.hat_count]
    raise AssertionError(name)


def state(rows):
    return {
        "dict": rows.to_dict(),
        "labels": [
            [label, ident_json(ident)] for label, ident in rows._label_lookup.items()
        ],
        "dirty": rows.dirty,
    }


def run(ops):
    rows = ld.LogicalRows()
    ld.LogicalDevice().bind(rows)
    run_loop()
    counter[0] = 0
    saved = []
    steps = []
    last = {}
    for op in ops:
        capture.lines.clear()
        edits[0] = 0
        notices[0] = 0
        try:
            answer = {"ok": call(rows, op, saved)}
        except Exception as error:  # noqa: BLE001
            answer = {"error": [type(error).__name__, str(error)]}
        run_loop()
        now = state(rows)
        # Unchanged parts are left out (null): the file stays small.
        shown = {
            k: (None if last.get(k) == v and k != "dirty" else v)
            for k, v in now.items()
        }
        last = now
        steps.append(
            {
                "op": op,
                **answer,
                **shown,
                "edited": edits[0] > 0,
                "notices": notices[0],
                "logs": list(capture.lines),
            }
        )
    return steps


HAND = {
    "create_and_labels": [
        ["create", "button", None, None, "", "", None],
        ["create", "button", None, None, "  Fire  ", " Weapons ", None],
        ["create", "button", 1, None, "", "", None],
        ["create", "button", 7, "Seven", "", "", None],
        ["create", "button", None, "Seven", "", "", None],
        ["create", "axis", 3, None, "", "", "u-axis"],
        ["create", "hat", None, None, "Hat 1", "", None],
        ["set_label", "Button 1", "Button 2"],
        ["set_label", "Button 1", "Main"],
        ["set_label", "nothing", "x"],
        ["set_label", "Main", "Main"],
        ["create", "button", None, None, "", "", None],
        ["create", "button", None, None, "", "", None],
        ["names", "Main"],
        ["names", ["hat", 1]],
        ["inputs_of_type", []],
        ["inputs_of_type", ["button", "hat"]],
        ["counts"],
        ["exists", "Main"],
        ["exists", ["axis", 3]],
        ["exists", ["axis", 4]],
        ["exists", "nope"],
        ["button", 7],
        ["button", 99],
        ["axis", 3],
        ["hat", 2],
        ["uid_of", "axis", 3],
        ["uid_of", "axis", 9],
        ["by_uid", "u-axis"],
        ["by_uid", "missing"],
        ["identifier_of_uid", "u-axis"],
        ["resolve", "u-axis", None, None],
        ["resolve", "missing", "axis", 3],
        ["resolve", None, "axis", 3],
        ["resolve", None, "axis", 9],
        ["resolve", None, None, None],
        ["delete", "Seven"],
        ["delete", "Seven"],
        ["delete", ["button", 42]],
        ["create", "button", None, None, "", "", None],
    ],
    "user_names_and_hide": [
        ["create_many", "button", 3, "  Flight   Stick ", "Trigger"],
        ["create_many", "axis", 2, "flight stick", ""],
        ["create_many", "hat", 0, "Empty", ""],
        ["create_many", "hat", 200, "", ""],
        ["create_many", "button", -4, "", ""],
        ["set_user_label", "Button 1", "Button 1"],
        ["set_user_label", "Button 2", "  Pinky "],
        ["set_hide", "Button 2", True],
        ["names", "Button 2"],
        ["set_user_label", "Button 2", ""],
        ["names", "Button 2"],
        ["set_hide", "Button 3", True],
        ["set_user_label", ["axis", 1], "Roll"],
        ["set_user_label", "Nope", "x"],
        ["set_member_group", "Button 3", "  WEAPONS "],
        ["set_member_group", "Button 1", "weapons"],
        ["set_member_group", "Axis 1", ""],
        ["ensure_group", "  "],
        ["ensure_group", "Flight STICK"],
        ["rename_group", "Flight   Stick", "Stick"],
        ["rename_group", "Flight Stick", "Stick"],
        ["rename_group", "Flight Stick", "  "],
        ["rename_group", "Flight Stick", "WEAPONS"],
        ["rename_group", "Flight Stick", "flight  stick"],
        ["rename_group", "", "x"],
        ["delete_group", " weapons "],
        ["delete_group", "WEAPONS"],
        ["sort_groups"],
        ["set_groups", ["b", " a ", "", "b", "C"]],
        ["sort_groups"],
        ["sort_within", "user"],
        ["sort_within", "system"],
    ],
    "place_and_sort": [
        ["create", "button", 5, None, "Zed", "", None],
        ["create", "button", 2, None, "alpha", "", None],
        ["create", "axis", 1, None, "", "G", None],
        ["create", "hat", 1, None, "", "G", None],
        ["create", "button", 10, None, "Beta", "G", None],
        ["create", "button", 3, None, "", "", None],
        ["place", "Button 5", "G", ["axis", 1]],
        ["place", "Button 2", "", ["button", 5]],
        ["place", "Button 2", "", ["button", 2]],
        ["place", "Button 3", "New Group", None],
        ["place", "Button 3", "new  group", ["button", 99]],
        ["place", "Missing", "G", None],
        ["move_group_before", "New Group", "G"],
        ["move_group_before", "G", None],
        ["move_group_before", "Nope", "G"],
        ["move_group_before", "G", "Nope"],
        ["sort_within", "user"],
        ["sort_within", "system"],
        ["sort_within", "anything"],
        ["set_groups", []],
        ["sort_within", "user"],
        ["memento"],
    ],
    "memento_restore": [
        ["create_many", "button", 4, "A", ""],
        ["create", "axis", None, None, "Throttle", "B", "fixed-uid"],
        ["set_hide", "Axis 1", True],
        ["memento"],
        ["delete", "Button 2"],
        ["set_label", "Button 3", "Renamed"],
        ["set_user_label", "Button 1", "One"],
        ["rename_group", "A", "Alpha"],
        ["create", "hat", 4, None, "", "", None],
        ["place", "Button 4", "", None],
        ["memento"],
        [
            "restore",
            {
                "groups": ["A", "B"],
                "inputs": [
                    {
                        "type": "button",
                        "id": 1,
                        "label": "Button 1",
                        "user": "",
                        "group": "A",
                        "hide": False,
                        "uid": "00000000000000000000000000000001",
                    },
                    {
                        "type": "button",
                        "id": 2,
                        "label": "Button 2",
                        "user": "",
                        "group": "A",
                        "hide": False,
                        "uid": "00000000000000000000000000000002",
                    },
                    {
                        "type": "button",
                        "id": 3,
                        "label": "Button 3",
                        "user": "",
                        "group": "A",
                        "hide": False,
                        "uid": "00000000000000000000000000000003",
                    },
                    {
                        "type": "button",
                        "id": 4,
                        "label": "Button 4",
                        "user": "",
                        "group": "A",
                        "hide": False,
                        "uid": "00000000000000000000000000000004",
                    },
                    {
                        "type": "axis",
                        "id": 1,
                        "label": "Axis 1",
                        "user": "Throttle",
                        "group": "B",
                        "hide": True,
                        "uid": "fixed-uid",
                    },
                ],
            },
        ],
        [
            "restore",
            {
                "groups": [],
                "inputs": [
                    {
                        "type": "button",
                        "id": 1,
                        "label": "Button 3",
                        "user": "x",
                        "group": "Lost",
                        "hide": True,
                        "uid": "",
                    },
                    {
                        "type": "button",
                        "id": 3,
                        "label": "Button 3",
                        "user": "",
                        "group": "",
                        "hide": True,
                    },
                    {"type": "hat", "id": 2, "label": "Button 1", "user": "Hat 2"},
                ],
            },
        ],
        ["restore", {"inputs": []}],
        ["restore", {"groups": ["Only"]}],
    ],
    "load_dict": [
        [
            "load",
            {
                "controls": [
                    {"type": "button", "id": 3, "label": "Fire", "uid": "a"},
                    {"type": "button", "id": 3, "label": "Fire"},
                    {"type": "button", "id": 3, "uid": "a"},
                    {"type": "button", "id": 3},
                    {"type": "button", "id": 3},
                    {"type": "button", "id": 1, "label": "Button 3"},
                    {
                        "type": "Axis",
                        "id": "2",
                        "user-label": " Roll ",
                        "group": "G",
                        "hide-system": True,
                    },
                    {"type": "hat", "id": 1.0, "user-label": "", "hide-system": True},
                    {"type": "keyboard", "id": 1},
                    {"type": "axis", "id": True},
                    {"type": "axis", "id": None},
                    {"type": "axis", "id": "x"},
                    {"type": "axis", "id": 1.5},
                    {"type": "axis", "id": 0},
                    {"type": "axis", "id": -2},
                    {"type": "axis", "id": 4, "label": 5},
                    {"type": " axis", "id": 4},
                    {"type": 3, "id": 4},
                    "text",
                    [1, 2],
                    {"type": "axis", "id": "1e400"},
                    {"type": "axis", "id": " 7 ", "group": "  Spaced  "},
                ],
                "groups": ["G", "", 4, "H", "G"],
            },
            False,
        ],
        ["mark_saved"],
        ["load", {"controls": [{"type": "button", "id": 1}], "groups": "x"}, True],
        ["load", {"controls": "x"}, False],
        ["load", [1, 2], False],
        [
            "load",
            {
                "controls": [
                    {"type": "hat", "id": 2, "user-label": "Hat 2", "hide-system": True}
                ]
            },
            False,
        ],
    ],
    "values": [
        ["create", "axis", 1, None, "", "", None],
        ["create", "button", 1, None, "", "", None],
        ["create", "hat", 1, None, "", "", None],
        ["value", "Axis 1"],
        ["value", "Button 1"],
        ["value", "Hat 1"],
        ["update", "Axis 1", {"axis": 0.25}],
        ["update", "Button 1", {"button": True}],
        ["update", "Hat 1", {"hat": "NorthEast"}],
        ["value", "Axis 1"],
        ["value", "Button 1"],
        ["value", "Hat 1"],
        ["nudge", "Axis 1", 0.5],
        ["nudge", "Axis 1", 0.5],
        ["nudge", "Axis 1", -3.0],
        ["to_neutral", "Hat 1"],
        ["value", "Hat 1"],
        ["update", "Axis 1", {"axis": 0.75}],
        ["set_user_label", "Axis 1", "Pitch"],
        ["value", "Axis 1"],
        ["reset_values"],
        ["value", "Axis 1"],
        ["value", "Button 1"],
        ["update", "Button 1", {"button": True}],
        ["delete", "Button 1"],
        ["create", "button", 1, None, "", "", None],
        ["value", "Button 1"],
        ["value", "Nope"],
    ],
}


def random_walk(seed, length):
    rng = random.Random(seed)
    rows = ld.LogicalRows()
    shadow_saved = []
    ops = []
    kinds = ["axis", "button", "hat"]
    group_pool = ["", "A", "b", "Group C", " a ", "B", "  Group  c "]
    text_pool = ["", "Fire", " fire ", "Button 1", "Axis 2", "Zoom", "x"]
    for _ in range(length):
        labels = list(rows._label_lookup)
        idents = [[InputType.to_string(i.type), i.id] for i in rows.ordered()]
        groups = rows.group_names()

        def a_ref():
            pool = labels + idents + ["Nope", ["button", 99]]
            return rng.choice(pool) if pool else "Nope"

        def a_group():
            return rng.choice(groups + group_pool)

        choice = rng.randrange(19)
        if choice == 0:
            op = [
                "create",
                rng.choice(kinds),
                rng.choice([None, 1, 2, 3, 5]),
                rng.choice([None, None, None, "Fire", "Button 1"]),
                rng.choice(text_pool),
                a_group(),
                rng.choice([None, None, "dup-uid"]),
            ]
        elif choice == 1:
            op = [
                "create_many",
                rng.choice(kinds),
                rng.randrange(0, 4),
                a_group(),
                rng.choice(text_pool),
            ]
        elif choice == 2:
            op = [
                "set_label",
                rng.choice(labels + ["Nope"]),
                rng.choice(labels + text_pool),
            ]
        elif choice == 3:
            op = ["delete", a_ref()]
        elif choice == 4:
            op = ["set_user_label", a_ref(), rng.choice(text_pool + labels)]
        elif choice == 5:
            op = ["set_hide", a_ref(), rng.random() < 0.6]
        elif choice == 6:
            op = ["set_member_group", a_ref(), a_group()]
        elif choice == 7:
            op = ["rename_group", rng.choice(groups + ["Nope", ""]), a_group()]
        elif choice == 8:
            op = ["delete_group", a_group()]
        elif choice == 9:
            op = ["place", a_ref(), a_group(), rng.choice(idents + [None, ["hat", 9]])]
        elif choice == 10:
            op = ["move_group_before", a_group(), rng.choice(groups + [None, "Nope"])]
        elif choice == 11:
            op = ["sort_within", rng.choice(["user", "system"])]
        elif choice == 12:
            op = ["sort_groups"]
        elif choice == 13:
            op = ["memento"]
        elif choice == 14 and shadow_saved:
            op = ["restore", rng.choice(shadow_saved)]
        elif choice == 15:
            op = ["ensure_group", a_group()]
        elif choice == 16:
            op = ["names", a_ref()]
        elif choice == 17:
            op = ["load", rows.to_dict(), rng.random() < 0.5]
        else:
            op = ["inputs_of_type", rng.sample(kinds, rng.randrange(0, 4))]
        try:
            result = call(rows, op, [])
            if op[0] == "memento":
                shadow_saved.append(result)
        except Exception:  # noqa: BLE001
            pass
        ops.append(op)
    return ops


def main():
    out = {"rows": {}}
    for name, ops in HAND.items():
        out["rows"][name] = run(ops)
    for seed in range(1, 9):
        counter[0] = 0
        ops = random_walk(seed, 60)
        out["rows"][f"walk_{seed}"] = run(ops)
    if WITH_FILES:
        out["files"] = files_part()
    # One step per line: diffs stay readable, the file small.
    parts = []
    for part, cases in out.items():
        if part != "rows":
            parts.append(json.dumps(part) + ":" + json.dumps(cases, ensure_ascii=False))
            continue
        body = []
        for name, steps in cases.items():
            inner = ",\n".join(json.dumps(step, ensure_ascii=False) for step in steps)
            body.append(json.dumps(name) + ":[\n" + inner + "]")
        parts.append(json.dumps(part) + ":{\n" + ",\n".join(body) + "}")
    OUT.write_text("{" + ",\n".join(parts) + "}\n", encoding="utf-8")


def files_part():
    from gremlin import logical_device_file as ldf
    from gremlin.modules import store

    folder = pathlib.Path(store.module_file("Logical Device", ldf._guid())).parent
    steps = []
    rows = ld.LogicalRows()
    ld.LogicalDevice().bind(rows)
    run_loop()
    counter[0] = 0
    home = json.dumps(os.environ["USERPROFILE"])[1:-1]

    def scrub(value):
        """The temporary home folder as <HOME>."""
        return json.loads(json.dumps(value).replace(home, "<HOME>"))

    def snap(label, answer):
        path = ldf.path()
        text = path.read_text(encoding="utf-8") if path.is_file() else None
        try:
            shown = None if text is None else json.loads(text).get(ldf.KEY)
        except ValueError:
            shown = {"text": text}
        steps.append(
            {
                "step": label,
                "answer": scrub(answer),
                "file": shown,
                "dict": rows.to_dict(),
                "dirty": rows.dirty,
                "unreadable": [[i, e] for i, e in rows.unreadable],
                "notices": notices[0],
                "logs": scrub(list(capture.lines)),
            }
        )
        capture.lines.clear()
        notices[0] = 0

    def go(label, fn):
        capture.lines.clear()
        notices[0] = 0
        try:
            answer = {"ok": fn()}
        except Exception as error:  # noqa: BLE001
            answer = {"error": [type(error).__name__, str(error)]}
        run_loop()
        snap(label, answer)

    go("load_missing", lambda: ldf.load(rows))
    go("save_if_dirty_clean", lambda: ldf.save_if_dirty())
    go(
        "create",
        lambda: [
            rows.create(InputType.JoystickButton).label,
            rows.create(InputType.JoystickAxis, None, None, "Roll", "G").label,
        ][1],
    )
    go("save_if_dirty", lambda: ldf.save_if_dirty("Edit"))
    path = ldf.path()
    doc = json.loads(path.read_text(encoding="utf-8"))
    doc[ldf.KEY]["controls"].insert(1, {"type": "keyboard", "id": 1})
    doc[ldf.KEY]["controls"].append({"type": "button", "id": "x"})
    path.write_text(json.dumps(doc), encoding="utf-8")
    go("load_with_unreadable", lambda: ldf.load(rows))
    go(
        "edit_then_save",
        lambda: [rows.create(InputType.JoystickHat).label, ldf.save(rows, "")][1],
    )
    go("reload_other_path", lambda: store._reload_logical_device(folder / "other.json"))
    path.write_text("{ not json", encoding="utf-8")
    go("load_damaged", lambda: ldf.load(rows))
    path.write_text(
        json.dumps(
            {
                ldf.KEY: {
                    "controls": [{"type": "axis", "id": 2, "label": "Two"}],
                    "groups": ["Z"],
                }
            }
        ),
        encoding="utf-8",
    )
    go("reload_replaced", lambda: store._reload_logical_device(path))
    return {"folder_name": folder.name, "steps": steps}


try:
    main()
finally:
    # The Qt module's threads keep the process alive otherwise.
    sys.stdout.flush()
    os._exit(0)
