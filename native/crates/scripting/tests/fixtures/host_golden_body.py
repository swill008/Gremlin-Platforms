# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

# The body of the golden check (host_golden.rs puts `GOLDEN = <json text>` before it): the
# same questions test/golden_files/make_script_host_parts.py asks Python, asked of the host.
# Only plain objects are built; nothing is sent and no device is touched.

import json
import threading

from gremlin import macro, user_script
from gremlin.logical_device import LogicalDevice
from gremlin.types import AxisMode, InputType, MouseButton

GOLDEN = json.loads(GOLDEN_TEXT)  # noqa: F821 - put there by the test


def failure(call):
    try:
        call()
    except Exception as error:
        return [type(error).__name__, str(error)]
    return ["", ""]


def enum_answers(enum, texts, error_calls):
    return {
        "values": {m.name: m.value for m in enum},
        "to_string": {m.name: enum.to_string(m) for m in enum},
        "to_enum": {text: enum.to_enum(text).name for text in texts},
        "errors": {key: failure(call) for key, call in error_calls.items()},
    }


mouse = enum_answers(
    MouseButton,
    ("Left", "Right", "Middle", "Forward", "Back", "Wheel Up", "Wheel Down"),
    {
        "to_string('Left')": lambda: MouseButton.to_string("Left"),
        "to_enum('Nope')": lambda: MouseButton.to_enum("Nope"),
        "to_enum('WheelUp')": lambda: MouseButton.to_enum("WheelUp"),
    },
)
axis = enum_answers(
    AxisMode,
    ("absolute", "Relative", "ABSOLUTE"),
    {
        "to_string(1)": lambda: AxisMode.to_string(1),
        "to_enum('sideways')": lambda: AxisMode.to_enum("sideways"),
    },
)
computed = {
    "mouse_button": mouse,
    "axis_mode": axis,
    "mouse_action": {
        "text": failure(lambda: macro.MouseButtonAction("Left", True)),
        "none": failure(lambda: macro.MouseButtonAction(None, True)),
        "ok": macro.MouseButtonAction(MouseButton.WheelUp, False).button.name,
        "default_axis_mode": macro.VJoyAction(
            1, InputType.JoystickAxis, 1, 0.5
        ).axis_mode.name,
    },
}

rows = []
for case in GOLDEN["osc_rows"]:
    args = dict(case["args"])
    args["input_type"] = InputType[args["input_type"]]
    args["deadzone"] = tuple(args["deadzone"])
    row = user_script.OscRow(**args)
    rows.append(
        {
            "args": case["args"],
            "identifier": [row.identifier.type.name, row.identifier.id],
            "address": row.address,
            "is_pattern": row.is_pattern,
            "match_key": json.loads(json.dumps(row.match_key())),
        }
    )
computed["osc_rows"] = rows

decorators = []
for case in GOLDEN["decorators"]:
    decorator = user_script.JoystickDecorator(case["name"], case["guid"], case["mode"])
    decorators.append(
        {
            "name": case["name"],
            "guid": case["guid"],
            "mode": case["mode"],
            "device_guid": str(decorator.device_guid),
            "fields": sorted(vars(decorator)),
        }
    )
computed["decorators"] = decorators

# `LogicalDeviceVariable.value` and `is_missing` over the three controls host_golden.rs gives
# the host (the golden's own: button 3 "Fire", axis 2 in group Wing, hat 1).


def shown(entry):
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


def logical_variable(types, uid):
    var = user_script.LogicalDeviceVariable("v", "d", False, types)
    var.uid = uid
    return var


def decorator_fields(var):
    deco = var.create_decorator("Default")
    return [deco.name, deco.mode, str(deco.device_guid)]


logical = {}
for key, types, uid in (
    ("button", [InputType.JoystickButton], "b3uid"),
    ("axis", [InputType.JoystickAxis], "a2uid"),
    ("hat", [InputType.JoystickHat], "h1uid"),
    ("gone", [InputType.JoystickButton], "nope"),
):
    var = logical_variable(types, uid)
    case = {"is_missing": var.is_missing()}
    try:
        case["value"] = shown(var.value)
    except Exception as error:
        case["value"] = [type(error).__name__, str(error)]
    logical[key] = case
var = logical_variable([InputType.JoystickButton], "b3uid")
var.value = var.value.identifier
var.uid = "nope"
logical["last_known"] = {"is_missing": var.is_missing(), "value": shown(var.value)}
var = logical_variable([InputType.JoystickButton], None)
var.value = LogicalDevice.Input.Identifier(InputType.JoystickAxis, 2)
logical["set_value"] = {"uid": var.uid, "is_missing": var.is_missing()}
logical["states"] = {
    "button": logical_variable([InputType.JoystickButton], "b3uid").value.is_pressed,
    "axis": logical_variable([InputType.JoystickAxis], "a2uid").value.value,
    "hat": logical_variable([InputType.JoystickHat], "h1uid").value.direction.name,
}

# The number a profile saved: host_golden.rs hands the host each case's "resolved" values as
# the saved ones of a variable named by the case's key.
saved = {}
for key, want in GOLDEN["logical"]["saved"].items():
    var = user_script.LogicalDeviceVariable(
        key, "d", False, [InputType[want["saved"][1]]]
    )
    case = {
        "saved": want["saved"],
        "resolved": want["resolved"],
        "uid": var.uid,
        "is_missing": var.is_missing(),
        "is_valid": var.is_valid(),
        "decorator": decorator_fields(var),
    }
    try:
        case["value"] = shown(var.value)
    except Exception as error:
        case["value"] = [type(error).__name__, str(error)]
    saved[key] = case
logical["saved"] = saved

# The object `.value` gives follows the control. The app (host_golden.rs) changes the
# Logical Device each time the script calls `MacroManager().stop()`: the three controls'
# values, then the button's names, then the button's deletion.
held = {
    "button": logical_variable([InputType.JoystickButton], "b3uid"),
    "axis": logical_variable([InputType.JoystickAxis], "a2uid"),
    "hat": logical_variable([InputType.JoystickHat], "h1uid"),
}
objects = {key: var.value for key, var in held.items()}


def same(key):
    try:
        return held[key].value is objects[key]
    except KeyError:
        return None


def read():
    return {
        "button": objects["button"].is_pressed,
        "axis": objects["axis"].value,
        "hat": objects["hat"].direction.name,
        "same_object": {key: same(key) for key in held},
    }


live = {"before": read()}
macro.MacroManager().stop()
live["value_changed"] = read()
macro.MacroManager().stop()
live["renamed"] = {**read(), "button_shown": shown(objects["button"])}
macro.MacroManager().stop()
live["deleted"] = {
    **read(),
    "button_shown": shown(objects["button"]),
    "is_missing": held["button"].is_missing(),
    "is_valid": held["button"].is_valid(),
}
try:
    held["button"].value
except Exception as error:
    live["deleted"]["value"] = [type(error).__name__, str(error)]
logical["live"] = live
computed["logical"] = logical

# The thread of a macro run the app is playing, asked what the golden asks of Python's. The
# app (host_golden.rs) plays run 7 until `MacroManager().stop()`.
thread = macro.MacroManager().playing_threads()[0]


def thread_answers():
    def set_daemon():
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


thread_running = thread_answers()
macro.MacroManager().stop()
thread.join(5.0)
thread_ended = thread_answers()
thread.name = "renamed"
computed["thread"] = {
    "running": thread_running,
    "ended": thread_ended,
    "renamed": thread.name,
}

differences = sorted(
    key
    for key in set(GOLDEN) | set(computed)
    if GOLDEN.get(key) != computed.get(key)
)
