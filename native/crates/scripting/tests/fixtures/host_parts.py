# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Host test script: OSC inputs by uid, JoystickDecorator and create_decorator, the mouse
button and axis mode enums, playing_threads, and OSC sends. It declares and calls only;
it never sends real input."""

import threading
import uuid

from gremlin import macro, types, user_script

mode = user_script.ModeVariable("Mode", "A mode", True)
osc_in = user_script.OscInputVariable("OscIn", "Any OSC input", True)
osc_axis = user_script.OscInputVariable(
    "OscAxis", "An axis", True, [types.InputType.JoystickAxis]
)
osc_none = user_script.OscInputVariable("OscNone", "None chosen", True)
stick = user_script.PhysicalInputVariable(
    "Stick", "A button", True, [types.InputType.JoystickButton]
)

log: list = []


def row_line(row):
    if row is None:
        return None
    return (
        row.uid,
        row.label,
        row.input_type.name,
        row.input_id,
        row.identifier,
        row.address,
        row.is_pattern,
        row.match_key(),
        row.deadzone,
    )


# OSC inputs resolve their uid against OSC's inputs.
at_load = (
    osc_in.uid,
    row_line(osc_in.value),
    osc_in.is_missing(),
    osc_in.is_valid(),
    [r.label for r in osc_in.choices()],
    [r.label for r in osc_axis.choices()],
    [t.name for t in osc_axis.valid_types],
    osc_none.uid,
    osc_none.value,
    osc_none.is_missing(),
    osc_none.is_valid(),
)

# Setting the value by row, by text and by None.
osc_none.value = osc_in.choices()[0]
by_row = osc_none.uid
osc_none.value = "osc-3"
by_text = osc_none.uid
osc_none.value = None
by_none = osc_none.uid
osc_none.uid = ""
by_empty = osc_none.uid

# JoystickDecorator: its fields, the three decorators and a bad guid.
GUID = "7e570001-0001-7e57-7e57-000000000001"
named = user_script.JoystickDecorator("Stick", GUID, "Combat")
fields = (named.name, named.mode, named.device_guid == uuid.UUID(GUID))
invalid = user_script.JoystickDecorator("x", "not a guid", "Default")
invalid_guid = str(invalid.device_guid)


@named.button(4)
def on_named_button(event):
    pass


@named.axis(2)
def on_named_axis(event):
    pass


@named.hat(1)
def on_named_hat(event):
    pass


# create_decorator of each input variable.
unset = stick.create_decorator("Default")
unset_fields = (unset.name, unset.mode, str(unset.device_guid))
stick.value = (uuid.UUID(GUID), types.InputType.JoystickButton, 3)
set_decorator = stick.create_decorator("Default")
set_fields = (set_decorator.name, set_decorator.mode, str(set_decorator.device_guid))


@set_decorator.button(3)
def on_stick(event):
    pass


osc_decorator = osc_in.create_decorator("Default")
osc_fields = (osc_decorator.name, osc_decorator.mode, str(osc_decorator.device_guid))
none_decorator = osc_none.create_decorator("Default")
none_fields = (none_decorator.name, str(none_decorator.device_guid))

# Mouse buttons and axis modes are gremlin.types enums.
enums = (
    types.MouseButton.Left.value,
    types.MouseButton.to_string(types.MouseButton.WheelUp),
    types.MouseButton.to_enum("Wheel Down").name,
    types.AxisMode.Relative.value,
    types.AxisMode.to_string(types.AxisMode.Absolute),
    types.AxisMode.to_enum("RELATIVE").name,
)
default_mode = macro.VJoyAction(1, types.InputType.JoystickAxis, 1, 0.5).axis_mode.name


def mouse_error():
    try:
        macro.MouseButtonAction("Left", True)
    except Exception as error:
        return (type(error).__name__, str(error))


def enum_errors():
    out = []
    for call in (
        lambda: types.MouseButton.to_string("Left"),
        lambda: types.MouseButton.to_enum("Nope"),
        lambda: types.AxisMode.to_enum("sideways"),
    ):
        try:
            call()
        except Exception as error:
            out.append((type(error).__name__, str(error)))
    return out


errors = (mouse_error(), enum_errors())


@user_script.periodic(1.0)
def check_threads():
    """The macro runs the app is playing."""
    threads = macro.MacroManager().playing_threads()
    log.append(([t.name for t in threads], [t.is_alive() for t in threads]))
    for t in threads:
        t.join(0.01)
    log.append(len(macro.MacroManager().playing_threads()))


@user_script.periodic(2.0)
def sends():
    """OSC sends through the `osc` object."""
    log.append(
        (
            user_script.osc.send("Lights", "/a", 1, 2.5, True, "t", types=["int", "text"]),
            user_script.osc.send("Nobody", "/b"),
        )
    )


thread_facts = []


@user_script.periodic(3.0)
def thread_fields():
    """What a listed run's thread has that a real thread has too, and what it lacks."""
    for t in macro.MacroManager().playing_threads():
        try:
            t.run()
            ran = "ran"
        except RuntimeError as error:
            ran = str(error)
        thread_facts.append(
            (
                isinstance(t, threading.Thread),
                t.ident,
                t.native_id,
                t.daemon,
                ran,
                repr(t),
                t in threading.enumerate(),
            )
        )
