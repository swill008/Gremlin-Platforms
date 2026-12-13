# ruff: noqa
# SPDX-License-Identifier: GPL-3.0-only
"""Computes the expected results for the Rust Logical Device page's links (J2-W7).

python test/golden_files/make_logical_page_links_expected.py <repo root> test/golden_files/logical_page_links_expected.json
(run with a temporary USERPROFILE; it sets one itself; needs the built gremlin_ui.pyd).
Replayed by native/crates/ui/src/backends/logical_layout/tests.rs.

Python's `_LogicalPageBackend` (gremlin/ui/rust_install.py) over a profile with `Map to
Logical Device` actions: links_for, link_record, detach_links, add_link (Undo puts them
back), remove_link, a new link (Assign Hardware), action_exists and the writers' settings.
The file holds the Logical Device's rows, the profile's XML text before the calls, and per
call the answer and the profile's XML text after it (`Profile._xml_text()`).
"""

import json
import logging
import os
import pathlib
import sys
import tempfile
import types
import uuid

ROOT = pathlib.Path(sys.argv[1])
OUT = pathlib.Path(sys.argv[2])
sys.path.insert(0, str(ROOT))
os.chdir(ROOT)
tmp = pathlib.Path(tempfile.mkdtemp(prefix="logical-links-gen-"))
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
from gremlin import profile as profile_mod  # noqa: E402
from gremlin.types import AxisMode, InputType  # noqa: E402
from gremlin.ui import rust_install  # noqa: E402

counter = [0]


def fake_uuid4():
    counter[0] += 1
    return types.SimpleNamespace(hex=f"{counter[0]:032x}")


ld.uuid = types.SimpleNamespace(uuid4=fake_uuid4)
ld.note_edit = lambda: None

STICK = uuid.UUID("11111111-2222-3333-4444-555555555555")
KEYBOARD = uuid.UUID("6f1d2b61-d5a0-11cf-bfc7-444553540000")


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


def link(profile, item, binding, kind, number, **settings):
    action = item.library.create("Map to Logical Device", binding.behavior, item=item)
    action.logical_input_type = kind
    action.logical_input_id = number
    for name, value in settings.items():
        setattr(action, name, value)
    binding.root_action.insert_action(action, "children")
    return action


def build():
    rows = ld.LogicalRows()
    ld.LogicalDevice().bind(rows)
    rows.create_many(InputType.JoystickAxis, 2)
    rows.create_many(InputType.JoystickButton, 3)
    rows.create(InputType.JoystickHat)
    profile = profile_mod.Profile()
    mode = (
        profile.modes.first_mode if hasattr(profile.modes, "first_mode") else "Default"
    )
    axis1 = profile.get_input_item(
        STICK, InputType.JoystickAxis, 1, "Default", create_if_missing=True
    )
    b = axis1.add_item_binding()
    link(
        profile,
        axis1,
        b,
        InputType.JoystickAxis,
        1,
        axis_mode=AxisMode.Relative,
        axis_scaling=0.5,
    )
    link(profile, axis1, b, InputType.JoystickAxis, 2)
    button3 = profile.get_input_item(
        STICK, InputType.JoystickButton, 3, "Default", create_if_missing=True
    )
    b = button3.add_item_binding()
    link(profile, button3, b, InputType.JoystickButton, 1, button_inverted=True)
    b2 = button3.add_item_binding()
    link(profile, button3, b2, InputType.JoystickButton, 2)
    axis2 = profile.get_input_item(
        STICK, InputType.JoystickAxis, 2, "Default", create_if_missing=True
    )
    b = axis2.add_item_binding()
    b.behavior = InputType.JoystickButton
    b.virtual_button = profile_mod.VirtualAxisButton(-1.0, -0.25)
    link(profile, axis2, b, InputType.JoystickButton, 1)
    key = profile.get_input_item(
        KEYBOARD, InputType.Keyboard, (30, False), "Default", create_if_missing=True
    )
    b = key.add_item_binding()
    link(profile, key, b, InputType.JoystickButton, 1)
    hat = profile.get_input_item(
        STICK, InputType.JoystickHat, 1, "Default", create_if_missing=True
    )
    b = hat.add_item_binding()
    link(profile, hat, b, InputType.JoystickHat, 1)
    own = profile.get_input_item(
        ld.LogicalRows.device_guid,
        InputType.JoystickButton,
        3,
        "Default",
        create_if_missing=True,
    )
    b = own.add_item_binding()
    link(profile, own, b, InputType.JoystickButton, 1)
    return rows, profile


def main():
    rows, profile = build()
    backend = rust_install._LogicalPageBackend(lambda: profile)
    out = {"rows": rows.to_dict(), "profile": profile._xml_text(), "steps": []}
    last = [out["profile"]]

    def step(name, *args):
        capture.lines.clear()
        try:
            answer = {"ok": json.loads(json.dumps(getattr(backend, name)(*args)))}
        except Exception as error:  # noqa: BLE001
            answer = {"error": [type(error).__name__, str(error)]}
        text = profile._xml_text()
        # The profile's text when the call changed it, else null (the file stays small).
        shown = None if text == last[0] else text
        last[0] = text
        out["steps"].append(
            {
                "call": [name, *args],
                **answer,
                "profile": shown,
                "logs": list(capture.lines),
            }
        )
        return answer.get("ok")

    for kind, number in [
        ("axis", 1),
        ("axis", 2),
        ("button", 1),
        ("button", 2),
        ("button", 3),
        ("hat", 1),
    ]:
        rows_now = step("links_for", kind, number)
        for handle in range(len(rows_now or [])):
            step("link_record", handle, "remove")
    links = step("links_for", "button", 1)
    action_ids = [row[6] for row in links]
    records = step("detach_links", "button", 1)
    for text in reversed(records):
        step("add_link", text)
    step("links_for", "button", 1)
    for text in records:
        step("remove_link", text)
    step("remove_link", records[0])
    for text in records:
        step("add_link", text)
    step("add_link", records[0])
    axis_records = step("detach_links", "axis", 1)
    step("add_link", axis_records[0])
    new = {
        "op": "add",
        "guid": str(STICK),
        "src_type": 3,
        "src_id": 5,
        "mode": "Default",
        "logical_type": 3,
        "logical_id": 3,
        "axis_mode": "absolute",
        "scale": 1.0,
        "invert": False,
    }
    step("add_link", json.dumps(new))
    step(
        "add_link",
        json.dumps(
            {
                **new,
                "src_id": 6,
                "logical_type": 2,
                "logical_id": 2,
                "axis_mode": "relative",
                "scale": 0.25,
            }
        ),
    )
    step("add_link", json.dumps({**new, "guid": "not a uuid"}))
    step(
        "add_link",
        json.dumps({**new, "src_type": 1, "src_id": [44, True], "guid": str(KEYBOARD)}),
    )
    step("links_for", "button", 3)
    axis_links = step("links_for", "axis", 1)
    for row in axis_links:
        step("action_exists", row[6])
        step("set_axis_mode", row[6], "relative")
        step("set_axis_scaling", row[6], 0.75)
        step("set_axis_mode", row[6], "sideways")
    step("action_exists", "")
    step("action_exists", "not-an-id")
    step("action_exists", action_ids[0])
    for row in step("links_for", "button", 1):
        step("set_button_inverted", row[6], True)
    step("links_for", "button", 1)
    OUT.write_text(
        json.dumps(out, indent=1, ensure_ascii=False) + "\n", encoding="utf-8"
    )


try:
    main()
finally:
    sys.stdout.flush()
    os._exit(0)
