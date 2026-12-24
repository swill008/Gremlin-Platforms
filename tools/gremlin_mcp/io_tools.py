# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The MCP tools of live input and output, OSC, vJoy, Xbox and the Logical
Device (moved from server.py by subject, job 65; no change).

server.py imports this module last and registers its tools in its own order
(_ORDER) through tool_kit.register_ordered; each tool runs as a copy whose
_call is the server's, so it goes through the same client (and the same test
fakes) as every other tool."""

from __future__ import annotations

from typing import Annotated, Any, Literal

from pydantic import Field
from tool_kit import Tools, _call
from tool_types import (
    _CHANGE,
    _CHANGE_SAME,
    _DESTRUCTIVE,
    _READ,
    _After,
    _Confirm,
    _Limit,
)

_TOOLS = Tools()
_tool = _TOOLS.tool


@_tool(_CHANGE)
def gremlin_osc_send(
    target: Annotated[str, Field(description='An OSC target id, or "reply".')],
    address: Annotated[str, Field(description="The OSC address, e.g. /x/y.")],
    args: Annotated[
        list[dict[str, Any]] | None,
        Field(description='Arguments: [{"type": "f", "value": 0.5}].'),
    ] = None,
) -> str:
    """Send one OSC message to a target the OSC settings list (in test mode
    only to 127.0.0.1). Refused while the profile isn't running."""
    return _call("osc.send", target=target, address=address, args=args)


@_tool(_READ)
def gremlin_osc_recent(
    after: _After = None,
    limit: _Limit = None,
    direction: Annotated[
        Literal["in", "out"] | None, Field(description="Only this direction.")
    ] = None,
) -> str:
    """Recent OSC messages in and out; says whether the port is open, so an
    empty list is not mistaken for silence."""
    return _call("osc.recent", after=after, limit=limit, direction=direction)


@_tool(_READ)
def gremlin_vjoy_read(
    vjoy: Annotated[
        int | None, Field(ge=1, le=16, description="A vJoy device.")
    ] = None,
) -> str:
    """What this program has written to its vJoy devices: axes, buttons, hats."""
    return _call("vjoy.read", vjoy=vjoy)


@_tool(_READ)
def gremlin_inputs_read(
    device: Annotated[str, Field(description="A device id or name.")],
) -> str:
    """A device's input values now: axes, pressed buttons, hats."""
    return _call("inputs.read", device=device)


@_tool(_CHANGE_SAME)
def gremlin_outputs_recent(
    after: _After = None,
    limit: _Limit = None,
    kinds: Annotated[
        list[Literal["vjoy", "xbox", "keyboard", "mouse"]] | None,
        Field(description="Only these kinds."),
    ] = None,
    clear: Annotated[bool | None, Field(description="Empty the ring.")] = None,
) -> str:
    """What the program sent out recently. It is off until first asked: the
    first call turns it on and answers enabled_now."""
    return _call("outputs.recent", after=after, limit=limit, kinds=kinds, clear=clear)


@_tool(_READ)
def gremlin_outputs_held() -> str:
    """The keys, mouse buttons and vJoy buttons the program holds down now."""
    return _call("outputs.held")


@_tool(_DESTRUCTIVE)
def gremlin_outputs_release_all(confirm: _Confirm = None) -> str:
    """Release every key and mouse button the program holds down. Refused
    unless confirm is true."""
    return _call("outputs.release_all", confirm=confirm)


@_tool(_DESTRUCTIVE)
def gremlin_input_simulate(
    device: Annotated[str, Field(description="A device id or name.")],
    kind: Annotated[Literal["axis", "button", "hat"], Field(description="Input kind.")],
    id: Annotated[int, Field(ge=1, le=255, description="The input's number.")],
    value: Annotated[
        bool | float | list[int],
        Field(description="axis: -1 to 1; button: true or false; hat: [x, y]."),
    ],
) -> str:
    """Feed one input value into the bindings while a profile runs, as if the
    device sent it (never touches the real device). Refused when the profile isn't
    running. The bindings' outputs are real."""
    return _call("input.simulate", device=device, kind=kind, id=id, value=value)


@_tool(_READ)
def gremlin_logical_read(
    control: Annotated[
        str | None, Field(description="One control's uid or label.")
    ] = None,
    kind: Annotated[
        Literal["axis", "button", "hat"] | None,
        Field(description="Only this kind of control."),
    ] = None,
) -> str:
    """The Logical Device's control values now (axis -1 to 1, button true or
    false, hat [x, y]); with the profile not running the rest values, and running
    says so."""
    return _call("logical.read", control=control, kind=kind)


@_tool(_READ)
def gremlin_xbox_pads() -> str:
    """The Xbox pads the program sends to: ViGEmBus state, each pad's label,
    whether it is plugged and its XInput slot. Never plugs a pad."""
    return _call("xbox.pads")


@_tool(_READ)
def gremlin_xbox_read(
    pad: Annotated[int, Field(ge=1, description="The pad number.")],
) -> str:
    """The last report the program sent to an Xbox pad: buttons, d-pad, sticks
    and triggers. An unplugged pad answers plugged false. Never plugs a pad."""
    return _call("xbox.read", pad=pad)
