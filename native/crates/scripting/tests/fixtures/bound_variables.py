# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Host test script: keyboard, Logical Device and OSC variables bind callbacks; `osc` and the plugins."""

from gremlin import types, user_script
from gremlin.keyboard import Key

mode = user_script.ModeVariable("Mode", "The mode", True)
key = user_script.KeyboardVariable("Key", "A key", True)
no_key = user_script.KeyboardVariable("NoKey", "Never chosen", True)
logical = user_script.LogicalDeviceVariable(
    "Logical", "A control", True, [types.InputType.JoystickButton]
)
osc_in = user_script.OscInputVariable("Osc", "An address", True)
osc_none = user_script.OscInputVariable("OscNone", "None chosen", True)

log: list = []


@key.decorator(mode)
def on_key(event: types.Event, osc: object) -> None:
    """Sends an OSC message through the parameter."""
    log.append(("key", event.is_pressed, osc.send("Lights", "/x", 1, 2.5, True, "t", types=["int"])))


@no_key.decorator(mode)
def never_called(event: types.Event) -> None:
    """A keyboard variable with no key binds nothing."""
    log.append("never")


@logical.decorator(mode)
def on_logical(event: types.Event) -> None:
    """Bound to the Logical Device control the uid names."""
    log.append(("logical", event.identifier))


@osc_in.decorator(mode)
def on_osc(event: types.Event) -> None:
    """Bound to the OSC input the uid names."""
    log.append(("osc", event.value))


@osc_none.decorator(mode)
def osc_unbound(event: types.Event) -> None:
    """No input chosen: listed with no uid."""


@user_script.periodic(1.0)
def plugins(vjoy: object) -> None:
    """The plugin classes bind the parameters like the host does."""
    j = user_script.JoystickPlugin()
    v = user_script.VJoyPlugin()
    o = user_script.OscPlugin()
    k = user_script.KeyboardPlugin()

    log.append((j.keyword, v.keyword, o.keyword, k.keyword))
    log.append(j.install(None, lambda cb, **kw: sorted(kw)))
    log.append(v.install(None, lambda cb, **kw: sorted(kw)))
    log.append(o.install(None, lambda cb, **kw: sorted(kw)))
    log.append(k.install(None, lambda cb, **kw: sorted(kw)))
    # The class attributes reach the host's io; the module-level `osc` the host's OSC output.
    v.vjoy[3].button(4).is_pressed = True
    log.append(("read", j.joystick["00000000-0000-0000-0000-0000000000AA"].axis(1).value))
    log.append(user_script.osc.send("Lights", "/y"))
    log.append(Key("a", 30, False, 65).name)
