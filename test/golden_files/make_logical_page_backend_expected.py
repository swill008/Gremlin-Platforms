# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust Logical Device page backend's store calls (J2-W7).

python test/golden_files/make_logical_page_backend_expected.py <repo root> test/golden_files/logical_page_backend_expected.json
(run with a temporary USERPROFILE; it sets one itself; needs the built gremlin_ui.pyd).
Replayed by native/crates/ui/src/backends/logical_layout/tests.rs.

Python's `_LogicalPageBackend` (gremlin/ui/rust_install.py) over the Logical Device: seeded
walks of the calls the page's model makes of its store (store_items, store_item,
store_exists, store_ensure_group, store_rename_group, store_delete_group, store_place,
store_move_group_before, store_sort_within, store_sort_groups, store_set_user_label,
store_delete, store_set_hide_system, create_many, store_memento, store_restore,
group_names). After each call: the answer or the exception (class, str), the error lines
logged and the Logical Device's to_dict().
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
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="logical-page-gen-"))
os.environ["USERPROFILE"] = str(tmp / "home")
os.environ["HOME"] = str(tmp / "home")
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

from PySide6 import QtGui  # noqa: E402

_app = QtGui.QGuiApplication.instance() or QtGui.QGuiApplication([])
assert QtGui.QGuiApplication.platformName() == "offscreen"

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import logical_device as ld  # noqa: E402
from gremlin.ui import rust_install  # noqa: E402

counter = [0]


def fake_uuid4():
    counter[0] += 1
    return types.SimpleNamespace(hex=f"{counter[0]:032x}")


ld.uuid = types.SimpleNamespace(uuid4=fake_uuid4)
ld.note_edit = lambda: None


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


def plain(value):
    return json.loads(json.dumps(value))


def walk(seed, length):
    rng = random.Random(seed)
    rows = ld.LogicalRows()
    ld.LogicalDevice().bind(rows)
    counter[0] = 0
    backend = rust_install._LogicalPageBackend(lambda: None)
    mementos = []
    steps = []
    groups_pool = ["", "A", " a ", "Group B", "b"]
    for _ in range(length):
        idents = [f"{InputTypeName(i.type)}-{i.id}" for i in rows.ordered()]
        bad = ["axis-99", "nope-1", "axis-x", "keyboard-1", " axis-1"]

        def an_ident():
            return (
                rng.choice(idents + bad)
                if idents and rng.random() < 0.85
                else rng.choice(bad)
            )

        groups = backend.group_names()
        choice = rng.randrange(17)
        if choice <= 2:
            call = [
                "create_many",
                rng.choice(["axis", "button", "hat"]),
                rng.randrange(0, 4),
                rng.choice(groups_pool),
                rng.choice(["", "Fire", "Axis 1"]),
            ]
        elif choice == 3:
            call = ["store_items"]
        elif choice == 4:
            call = ["store_item", an_ident()]
        elif choice == 5:
            call = ["store_exists", an_ident()]
        elif choice == 6:
            call = ["store_ensure_group", rng.choice(groups_pool + groups)]
        elif choice == 7:
            call = [
                "store_rename_group",
                rng.choice(groups + ["Nope"]),
                rng.choice(groups_pool),
            ]
        elif choice == 8:
            call = ["store_delete_group", rng.choice(groups + groups_pool)]
        elif choice == 9:
            call = [
                "store_place",
                an_ident(),
                rng.choice([None] + groups_pool + groups),
                rng.choice([None] + idents + ["axis-99"]),
            ]
        elif choice == 10:
            call = [
                "store_move_group_before",
                rng.choice(groups + ["Nope"]),
                rng.choice([None] + groups),
            ]
        elif choice == 11:
            call = ["store_sort_within", rng.choice(["user", "system"])]
        elif choice == 12:
            call = ["store_sort_groups"]
        elif choice == 13:
            call = [
                "store_set_user_label",
                an_ident(),
                rng.choice(["", " Fire ", "Button 1", "x"]),
            ]
        elif choice == 14:
            call = ["store_delete", an_ident()]
        elif choice == 15:
            call = ["store_set_hide_system", an_ident(), rng.random() < 0.5]
        else:
            if mementos and rng.random() < 0.5:
                call = ["store_restore", rng.choice(mementos)]
            else:
                call = ["store_memento"]
        capture.lines.clear()
        try:
            answer = {"ok": plain(getattr(backend, call[0])(*call[1:]))}
        except Exception as error:  # noqa: BLE001
            answer = {"error": [type(error).__name__, str(error)]}
        if call[0] == "store_memento" and "ok" in answer:
            mementos.append(answer["ok"])
        steps.append(
            {
                "call": call,
                **answer,
                "logs": list(capture.lines),
                "dict": rows.to_dict(),
            }
        )
    return steps


def InputTypeName(kind):
    from gremlin.types import InputType

    return InputType.to_string(kind)


def main():
    out = {f"walk_{seed}": walk(seed, 80) for seed in range(1, 7)}
    body = []
    for name, steps in out.items():
        inner = ",\n".join(json.dumps(step, ensure_ascii=False) for step in steps)
        body.append(json.dumps(name) + ":[\n" + inner + "]")
    OUT.write_text("{" + ",\n".join(body) + "}\n", encoding="utf-8")


try:
    main()
finally:
    sys.stdout.flush()
    os._exit(0)
