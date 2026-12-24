# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The MCP tools of devices, drivers, HidHide, modules, calibration and Screen
Saver Mode (moved from server.py by subject, job 65; no change).

server.py imports this module last and registers its tools in its own order
(_ORDER) through tool_kit.register_ordered; each tool runs as a copy whose
_call is the server's, so it goes through the same client (and the same test
fakes) as every other tool."""

from __future__ import annotations

from typing import Annotated, Any, Literal

from pydantic import Field
from tool_kit import Tools, _call
from tool_types import _CHANGE_SAME, _DESTRUCTIVE, _READ, _Device, _DeviceOpt

_TOOLS = Tools()
_tool = _TOOLS.tool


@_tool(_READ)
def gremlin_devices() -> str:
    """The input devices the program knows (real devices only, each once),
    with whether each is plugged in now. Use it to find a device's name or
    to check a device was seen."""
    return _call("devices")


@_tool(_READ)
def gremlin_modules_get(
    device: Annotated[str | None, Field(description="A device id or name.")] = None,
) -> str:
    """The input and output modules: what each claims, its names and whether
    its file is damaged."""
    return _call("modules.get", device=device)


@_tool(_READ)
def gremlin_drivers_status(
    devices: Annotated[
        bool | None, Field(description="List vJoy's devices (default true).")
    ] = None,
) -> str:
    """vJoy, ViGEmBus and HidHide: installed and bundled versions and state.
    It never installs anything."""
    return _call("drivers.status", devices=devices)


@_tool(_READ)
def gremlin_claims_list(
    device: _DeviceOpt = None,
    kind: Annotated[
        Literal["input", "output", "all"] | None,
        Field(description="Only input or output claims (default all)."),
    ] = None,
    check: Annotated[
        dict[str, Any] | None,
        Field(
            description="One control to check: "
            '{"device": .., "type": "axis|button|hat|key", "id": 3}.'
        ),
    ] = None,
) -> str:
    """What each module file claims (inputs, vJoy outputs; Xbox is pass-through
    and has none), and with check whether one control is claimed and why."""
    return _call("claims.list", device=device, kind=kind, check=check)


@_tool(_DESTRUCTIVE)
def gremlin_module_set(
    device: _Device,
    claims: Annotated[
        dict[str, Any] | None,
        Field(
            description='The claims: {"axes": [..], "buttons": [..], '
            '"hats": [..], "keys": [..]}.'
        ),
    ] = None,
    mode: Annotated[
        Literal["replace", "add", "remove"] | None,
        Field(description="How claims combine with the file's (default replace)."),
    ] = None,
    names: Annotated[
        dict[str, str] | None,
        Field(description="Friendly names by key; an empty text clears one."),
    ] = None,
) -> str:
    """Write a device's module file claims and names as Module Setup's Save does
    (one History entry; takes effect at once, also while running). Refused for
    a damaged file, the Xbox pad, or while Module Setup has an edit open."""
    return _call("module.set", device=device, claims=claims, mode=mode, names=names)


@_tool(_READ)
def gremlin_calibration_get(
    device: _Device,
    axis: Annotated[int | None, Field(ge=1, description="Only this axis.")] = None,
) -> str:
    """A device's axis calibration: the saved curve per axis (or Not saved) and
    any curve staged by gremlin_calibration_set."""
    return _call("calibration.get", device=device, axis=axis)


@_tool(_DESTRUCTIVE)
def gremlin_calibration_set(
    device: _Device,
    axis: Annotated[int, Field(ge=1, description="The axis number.")],
    low: Annotated[int, Field(description="The lowest raw value.")],
    high: Annotated[int, Field(description="The highest raw value.")],
    center_low: Annotated[
        int | None, Field(description="The centre's lower edge.")
    ] = None,
    center_high: Annotated[
        int | None, Field(description="The centre's upper edge.")
    ] = None,
    with_center: Annotated[
        bool | None, Field(description="The axis has a centre.")
    ] = None,
    save: Annotated[
        bool | None, Field(description="Also save it now (one History entry).")
    ] = None,
) -> str:
    """Stage one axis's calibration curve, checked as the Calibration window
    checks it (answers problem). Nothing is written until
    gremlin_calibration_save, unless save is true."""
    return _call(
        "calibration.set",
        device=device,
        axis=axis,
        low=low,
        high=high,
        center_low=center_low,
        center_high=center_high,
        with_center=with_center,
        save=save,
    )


@_tool(_DESTRUCTIVE)
def gremlin_calibration_save(
    device: _Device,
    axis: Annotated[
        int | None, Field(ge=1, description="Only this staged axis (default all).")
    ] = None,
) -> str:
    """Write the staged calibration curves to the device's module file (one
    History entry); every curve is swapped in at once, also while running."""
    return _call("calibration.save", device=device, axis=axis)


@_tool(_READ)
def gremlin_hidhide_state(
    devices: Annotated[
        bool | None, Field(description="Also whether each stick is hidden.")
    ] = None,
) -> str:
    """HidHide as the driver and the saved setup hold it (cloak, mode, programs,
    hidden devices). Read only; no call changes HidHide."""
    return _call("hidhide.state", devices=devices)


@_tool(_READ)
def gremlin_devices_info(device: _DeviceOpt = None) -> str:
    """Device details: ids, axis, button and hat counts, vJoy number, twins and
    why a device is left out."""
    return _call("devices.info", device=device)


@_tool(_CHANGE_SAME)
def gremlin_devices_rescan(
    settle: Annotated[
        bool | None, Field(description="Wait until the device step settles.")
    ] = None,
) -> str:
    """Re-read the device list now, as the hot-plug timer does. Answers what was
    plugged and unplugged. It resets no device."""
    return _call("devices.rescan", settle=settle)


@_tool(_READ)
def gremlin_ssm_status() -> str:
    """Screen Saver Mode's state, settings, countdown and hold, as its window
    shows them."""
    return _call("ssm.status")


@_tool(_DESTRUCTIVE)
def gremlin_ssm_test(
    action: Annotated[
        Literal["start", "cancel", "now"], Field(description="What the test does.")
    ],
    seconds: Annotated[
        float | None, Field(gt=0, description="For start: the delay before it runs.")
    ] = None,
) -> str:
    """Run Screen Saver Mode's test. Test mode only: refused otherwise, because
    the real sequence turns the displays off."""
    return _call("ssm.test", action=action, seconds=seconds)
