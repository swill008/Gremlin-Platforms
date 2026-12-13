# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Builds test/golden_files/script_host_parts.json: what today's Python answers for the
parts of the script API the Rust script host builds (RUST-SCRIPT-HOST-PARTIAL): the
`MouseButton` and `AxisMode` lookups and their error texts, `MouseButtonAction`'s
check, `OscRow` (`identifier`, `address`, `is_pattern`, `match_key`), the fields a
`JoystickDecorator` has for a good and a bad guid, and what a macro run's thread answers
(`isinstance`, `name`, `daemon`, `is_alive`, `join(timeout)`, `start`, setting
`daemon` and `name`; `ident` and `native_id` are not here: the host has no Python
thread, so it answers None, a recorded difference). Read by
native/crates/scripting/tests/host_golden.rs.

Update the file ONLY when the behaviour changes on purpose (spec change):

    poetry run python test/golden_files/make_script_host_parts.py

Run it with a temporary USERPROFILE. It builds plain objects only: no device is opened,
no hook is installed and nothing is sent.
"""

from __future__ import annotations

import json
import os
import sys
import tempfile
import threading
from xml.etree import ElementTree
from collections.abc import Callable
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
os.environ["USERPROFILE"] = tempfile.mkdtemp(prefix="script_host_parts_")
sys.path.insert(0, str(ROOT))

import gremlin.windows_event_hook as _hooks  # noqa: E402

# No keyboard or mouse hook on this PC, whatever the modules start on import.
_hooks.enabled = False

from gremlin import macro, threads, user_script, util  # noqa: E402
from gremlin.logical_device import LogicalDevice  # noqa: E402
from gremlin.osc_rows import OscRow  # noqa: E402
from gremlin.types import (  # noqa: E402
    AxisMode,
    HatDirection,
    InputType,
    MouseButton,
    PropertyType,
)

OUT = ROOT / "test" / "golden_files" / "script_host_parts.json"


def failure(call: Callable[[], object]) -> list[str]:
    """[class name, str(error)] of what `call` raises."""
    try:
        call()
    except Exception as error:  # noqa: BLE001 - the answer is the error
        return [type(error).__name__, str(error)]
    return ["", ""]


def lookups() -> dict:
    return {
        "mouse_button": {
            "values": {m.name: m.value for m in MouseButton},
            "to_string": {m.name: MouseButton.to_string(m) for m in MouseButton},
            "to_enum": {
                text: MouseButton.to_enum(text).name
                for text in ("Left", "Right", "Middle", "Forward", "Back")
                + ("Wheel Up", "Wheel Down")
            },
            "errors": {
                "to_string('Left')": failure(lambda: MouseButton.to_string("Left")),
                "to_enum('Nope')": failure(lambda: MouseButton.to_enum("Nope")),
                "to_enum('WheelUp')": failure(lambda: MouseButton.to_enum("WheelUp")),
            },
        },
        "axis_mode": {
            "values": {m.name: m.value for m in AxisMode},
            "to_string": {m.name: AxisMode.to_string(m) for m in AxisMode},
            "to_enum": {
                text: AxisMode.to_enum(text).name
                for text in ("absolute", "Relative", "ABSOLUTE")
            },
            "errors": {
                "to_string(1)": failure(lambda: AxisMode.to_string(1)),
                "to_enum('sideways')": failure(lambda: AxisMode.to_enum("sideways")),
            },
        },
        "mouse_action": {
            "text": failure(lambda: macro.MouseButtonAction("Left", True)),
            "none": failure(lambda: macro.MouseButtonAction(None, True)),
            "ok": macro.MouseButtonAction(MouseButton.WheelUp, False).button.name,
            "default_axis_mode": macro.VJoyAction(
                1, InputType.JoystickAxis, 1, 0.5
            ).axis_mode.name,
        },
    }


def row_cases() -> list[dict]:
    cases = [
        {"uid": "u1", "input_type": "JoystickButton", "input_id": 1, "label": "/Fire"},
        {
            "uid": "u2",
            "input_type": "JoystickAxis",
            "input_id": 2,
            "label": "/ctl/*",
            "cmd_mode": "data",
            "data": ["1", "1.0", "x", "True"],
            "source": 3,
        },
        {
            "uid": "u3",
            "input_type": "JoystickButton",
            "input_id": 4,
            "label": "/A/{b,c}/[d-f]/?",
            "cmd_mode": "data",
            "data": ["on", "2", "2.5"],
        },
        {
            "uid": "u4",
            "input_type": "JoystickAxis",
            "input_id": 5,
            "label": "/MIXED/Case",
            "mode": "encoder",
            "deadzone": (0.1, 0.2),
        },
    ]
    out = []
    for case in cases:
        row = OscRow(**{**case, "input_type": InputType[case["input_type"]]})
        out.append(
            {
                "args": {**case, "deadzone": list(case.get("deadzone", (0.0, 0.0)))},
                "identifier": [row.identifier.type.name, row.identifier.id],
                "address": row.address,
                "is_pattern": row.is_pattern,
                "match_key": json.loads(json.dumps(row.match_key())),
            }
        )
    return out


def decorator_cases() -> list[dict]:
    out = []
    for name, guid, mode in (
        ("Stick", "7e570001-0001-7e57-7e57-000000000001", "Combat"),
        ("Upper", "7E570001-0001-7E57-7E57-000000000001", "Default"),
        ("braces", "{7e570001-0001-7e57-7e57-000000000001}", "Default"),
        ("bad", "not a guid", "Default"),
        ("empty", "", ""),
    ):
        decorator = user_script.JoystickDecorator(name, guid, mode)
        out.append(
            {
                "name": name,
                "guid": guid,
                "mode": mode,
                "device_guid": str(decorator.device_guid),
                "fields": sorted(vars(decorator)),
            }
        )
    return out


def thread_cases() -> dict:
    """The thread a macro run has (`threads.start("macro", ...)`), asked the same
    questions while it runs and after it ends."""
    release = threading.Event()
    thread = threads.start("macro", release.wait)

    def answers() -> dict:
        def set_daemon() -> None:
            thread.daemon = True

        return {
            "is_thread": isinstance(thread, threading.Thread),
            "name": thread.name,
            "daemon": thread.daemon,
            "is_alive": thread.is_alive(),
            "join_short": thread.join(0.01),
            "is_alive_after_join": thread.is_alive(),
            "start": failure(thread.start),
            "set_daemon": failure(set_daemon),
        }

    running = answers()
    release.set()
    thread.join(5.0)
    ended = answers()
    thread.name = "renamed"
    return {"running": running, "ended": ended, "renamed": thread.name}


def logical_cases() -> dict:
    """What `LogicalDeviceVariable.value` and `is_missing` answer for the Logical Device's
    controls: found by uid, by the last known number once the uid is gone, and with nothing
    to find. The controls are made here; `host_golden_body.py` asks the host over the same
    ones."""
    device = LogicalDevice()
    button = device.create(InputType.JoystickButton, 3, uid="b3uid", user_label="Fire")
    axis = device.create(InputType.JoystickAxis, 2, uid="a2uid", group="Wing")
    hat = device.create(InputType.JoystickHat, 1, uid="h1uid")
    button.update(True)
    axis.update(0.25)

    def shown(entry: object) -> dict:
        return {
            "uid": entry.uid,
            "id": entry.id,
            "type": entry.type.name,
            "identifier": [entry.identifier.type.name, entry.identifier.id],
            "label": entry.label,
            "user_label": entry.user_label,
            "group": entry.group,
            "hide_system": entry.hide_system,
            "system_name": entry.system_name,
            "second_name": entry.second_name,
            "row_title": entry.row_title,
            "choice_label": entry.choice_label,
            "key": entry.key(),
        }

    def variable(types: list, uid: str | None) -> user_script.LogicalDeviceVariable:
        var = user_script.LogicalDeviceVariable("v", "d", False, types)
        var.uid = uid
        return var

    def decorator_fields(var: user_script.LogicalDeviceVariable) -> list[str]:
        """`create_decorator("Default")`: the invalid decorator unless `is_valid()`, so a
        missing control gets it too."""
        deco = var.create_decorator("Default")
        return [deco.name, deco.mode, str(deco.device_guid)]

    out: dict = {}
    for name, types, uid in (
        ("button", [InputType.JoystickButton], "b3uid"),
        ("axis", [InputType.JoystickAxis], "a2uid"),
        ("hat", [InputType.JoystickHat], "h1uid"),
        ("gone", [InputType.JoystickButton], "nope"),
    ):
        var = variable(types, uid)
        case = {"is_missing": var.is_missing()}
        try:
            case["value"] = shown(var.value)
        except Exception as error:  # noqa: BLE001 - the answer is the error
            case["value"] = [type(error).__name__, str(error)]
        out[name] = case
    # A missing uid keeps the last known number (`_current`).
    var = variable([InputType.JoystickButton], "b3uid")
    var.value = button.identifier
    var.uid = "nope"
    out["last_known"] = {"is_missing": var.is_missing(), "value": shown(var.value)}
    # Setting `value` takes the control's uid.
    var = variable([InputType.JoystickButton], None)
    var.value = LogicalDevice.Input.Identifier(InputType.JoystickAxis, 2)
    out["set_value"] = {"uid": var.uid, "is_missing": var.is_missing()}
    out["states"] = {
        "button": button.is_pressed,
        "axis": axis.value,
        "hat": hat.direction.name,
    }
    # The number a profile saved for a control: a uid the Logical Device has (found), one it
    # doesn't (missing: the saved number stays, and names another control or none), and no
    # uid at all. "resolved" is what the app hands the host (the saved uid or the one found,
    # and the number now or the saved one, as `_from_xml` keeps them).
    saved = {}
    for name, types, uid, type_name, input_id in (
        ("found", [InputType.JoystickAxis], "a2uid", "JoystickAxis", 2),
        ("missing_number_there", [InputType.JoystickButton], "gone", "JoystickButton", 3),
        ("missing_number_nowhere", [InputType.JoystickButton], "gone", "JoystickButton", 9),
        ("no_uid_number_there", [InputType.JoystickHat], "", "JoystickHat", 1),
        ("no_uid_nowhere", [InputType.JoystickButton], "", "JoystickButton", 9),
    ):
        node = ElementTree.Element("variable")
        util.append_property_nodes(
            node,
            [
                ["input-type", InputType[type_name], PropertyType.InputType],
                ["input-id", input_id, PropertyType.Int],
            ],
        )
        if uid:
            node.set("uid", uid)
        var = variable(types, None)
        var._from_xml(node)
        ident = var._identifier
        case = {
            "saved": [uid, type_name, input_id],
            "resolved": [var.uid or "", ident.type.name, ident.id],
            "uid": var.uid,
            "is_missing": var.is_missing(),
            "is_valid": var.is_valid(),
            "decorator": decorator_fields(var),
        }
        try:
            case["value"] = shown(var.value)
        except Exception as error:  # noqa: BLE001 - the answer is the error
            case["value"] = [type(error).__name__, str(error)]
        saved[name] = case
    out["saved"] = saved

    # The object `.value` gives is the live control: what it answers follows the control. A
    # value change, then a rename, then the control's deletion (host_golden_body.py steps
    # the host through the same three with `MacroManager().stop()`).
    held = {
        "button": variable([InputType.JoystickButton], "b3uid"),
        "axis": variable([InputType.JoystickAxis], "a2uid"),
        "hat": variable([InputType.JoystickHat], "h1uid"),
    }
    objects = {key: var.value for key, var in held.items()}

    def same(key: str) -> bool | None:
        try:
            return held[key].value is objects[key]
        except KeyError:
            return None  # the control is gone: `value` has nothing to give

    def read() -> dict:
        return {
            "button": objects["button"].is_pressed,
            "axis": objects["axis"].value,
            "hat": objects["hat"].direction.name,
            "same_object": {key: same(key) for key in held},
        }

    live: dict = {"before": read()}
    button.update(False)
    axis.update(-0.5)
    hat.update(HatDirection.North)
    live["value_changed"] = read()
    device.set_label("Button 3", "Trigger")
    device.set_user_label(button.identifier, "Pull")
    device.set_member_group(button.identifier, "Left")
    button.hide_system = True
    live["renamed"] = {**read(), "button_shown": shown(objects["button"])}
    device.delete(button.identifier)
    live["deleted"] = {
        **read(),
        "button_shown": shown(objects["button"]),
        "is_missing": held["button"].is_missing(),
        "is_valid": held["button"].is_valid(),
    }
    try:
        held["button"].value
    except Exception as error:  # noqa: BLE001 - the answer is the error
        live["deleted"]["value"] = [type(error).__name__, str(error)]
    out["live"] = live
    return out


def main() -> None:
    golden = {
        "logical": logical_cases(),
        "thread": thread_cases(),
        **lookups(),
        "osc_rows": row_cases(),
        "decorators": decorator_cases(),
    }
    OUT.write_text(
        json.dumps(golden, indent=2, sort_keys=True, ensure_ascii=True) + "\n",
        encoding="utf-8",
        newline="\n",
    )
    print(f"wrote {OUT}")  # noqa: T201
    sys.stdout.flush()
    os._exit(0)


if __name__ == "__main__":
    main()
