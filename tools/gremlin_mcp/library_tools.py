# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The MCP tools of device packs and the Library (moved from server.py by
subject, job 65; no change).

server.py imports this module last and registers its tools in its own order
(_ORDER) through tool_kit.register_ordered; each tool runs as a copy whose
_call is the server's, so it goes through the same client (and the same test
fakes) as every other tool."""

from __future__ import annotations

from typing import Annotated, Any, Literal

from pydantic import Field
from tool_kit import Tools, _call
from tool_types import _DESTRUCTIVE, _READ, _Confirm, _Device

_TOOLS = Tools()
_tool = _TOOLS.tool


@_tool(_READ)
def gremlin_library_list(
    search: Annotated[str | None, Field(description="Filter text.")] = None,
) -> str:
    """The Library: devices and their saved configurations."""
    return _call("library.list", search=search)


@_tool(_READ)
def gremlin_library_get(
    key: Annotated[str, Field(description="A device or configuration key.")],
    part: Annotated[
        Literal["contents", "edited", "inputs", "plan"] | None,
        Field(description="What to read (default contents)."),
    ] = None,
    choices: Annotated[
        dict[str, Any] | None, Field(description="For plan: the choices.")
    ] = None,
) -> str:
    """What a configuration holds, the edits since it was saved, or what
    Make Active would do."""
    return _call("library.get", key=key, part=part, choices=choices)


@_tool(_DESTRUCTIVE)
def gremlin_library_apply(
    key: Annotated[str, Field(description="A configuration key.")],
    edits: Annotated[
        Literal["new", "replace", "drop"] | None,
        Field(description="What to do with the stick's edits since it was saved."),
    ] = None,
    choices: Annotated[
        dict[str, Any] | None, Field(description="The plan's choices.")
    ] = None,
    confirm: _Confirm = None,
) -> str:
    """Make a Library configuration active. Refused unless confirm is true;
    when the stick has edits, edits must say what to do with them."""
    return _call(
        "library.apply", key=key, edits=edits, choices=choices, confirm=confirm
    )


@_tool(_DESTRUCTIVE)
def gremlin_device_export(
    device: _Device,
    path: Annotated[str, Field(description="Full path of the .gmap file to write.")],
    modes: Annotated[
        list[str] | None, Field(description="Only these modes' bindings.")
    ] = None,
    author: Annotated[str | None, Field(description="The pack's author.")] = None,
    note: Annotated[str | None, Field(description="A note stored in the pack.")] = None,
    overwrite: Annotated[
        bool | None, Field(description="Replace a file that already exists.")
    ] = None,
    peek: Annotated[
        bool | None, Field(description="Only say the size; write nothing.")
    ] = None,
) -> str:
    """Export a device as a pack file (keys, addresses and sounds travel in it).
    The open profile is not changed. Refused (busy) while the Export Device
    window is open."""
    return _call(
        "device.export",
        device=device,
        path=path,
        modes=modes,
        author=author,
        note=note,
        overwrite=overwrite,
        peek=peek,
    )


@_tool(_DESTRUCTIVE)
def gremlin_device_import(
    path: Annotated[str, Field(description="Full path of the .gmap file.")],
    device: Annotated[
        str | None, Field(description="The target device's shown name.")
    ] = None,
    target: Annotated[str | None, Field(description='"new" or a device id.')] = None,
    selection: Annotated[
        dict[str, Any] | None,
        Field(description="Which pieces to import (default: every piece)."),
    ] = None,
    confirm: _Confirm = None,
) -> str:
    """Import a device pack. Without confirm it only answers the plan (what
    would change, what Replace would overwrite) and changes nothing. With
    confirm it imports; undo with gremlin_undo scope pack. Refused while the
    profile runs."""
    return _call(
        "device.import",
        path=path,
        device=device,
        target=target,
        selection=selection,
        confirm=confirm,
    )


@_tool(_DESTRUCTIVE)
def gremlin_library_save(
    device: Annotated[
        str, Field(description="A device key from gremlin_library_list.")
    ],
    name: Annotated[str | None, Field(description="The configuration's name.")] = None,
    description: Annotated[str | None, Field(description="Its description.")] = None,
    profile: Annotated[
        str | None,
        Field(description='"open" (default), "none" or a profile file path.'),
    ] = None,
    keep: Annotated[
        bool | None, Field(description="Keep an autosaved configuration instead.")
    ] = None,
    key: Annotated[
        str | None, Field(description="With keep: the autosaved configuration's key.")
    ] = None,
) -> str:
    """Save a device's configuration into the Library (adds data, removes
    nothing; Library Undo does not cover it). Answers the new key."""
    return _call(
        "library.save",
        device=device,
        name=name,
        description=description,
        profile=profile,
        keep=keep,
        key=key,
    )


@_tool(_DESTRUCTIVE)
def gremlin_library_copy(
    source: Annotated[str, Field(description="A configuration key.")],
    target: Annotated[str, Field(description="A device key to copy onto.")],
    parts: Annotated[
        list[Literal["setup", "device_map", "appearance", "calibration", "bindings"]]
        | None,
        Field(description="Which parts (default all five)."),
    ] = None,
    profiles: Annotated[
        list[str] | None, Field(description="Profile files whose bindings change.")
    ] = None,
    modes: Annotated[list[str] | None, Field(description="Only these modes.")] = None,
    choices: Annotated[
        dict[str, Any] | None, Field(description="The plan's choices.")
    ] = None,
    confirm: _Confirm = None,
) -> str:
    """Copy a configuration onto another device. Without confirm it only answers
    the plan. With confirm it overwrites the target's parts; Library Undo
    (gremlin_undo scope library) puts it back. Refused while running."""
    return _call(
        "library.copy",
        source=source,
        target=target,
        parts=parts,
        profiles=profiles,
        modes=modes,
        choices=choices,
        confirm=confirm,
    )


@_tool(_DESTRUCTIVE)
def gremlin_library_swap(
    first: Annotated[str, Field(description="A device key.")],
    second: Annotated[str, Field(description="Another device key.")],
    parts: Annotated[
        list[Literal["setup", "device_map", "appearance", "calibration", "bindings"]]
        | None,
        Field(description="Which parts (default all)."),
    ] = None,
    profiles: Annotated[
        list[str] | None, Field(description="Profile files whose bindings change.")
    ] = None,
    confirm: _Confirm = None,
) -> str:
    """Swap two devices' configurations. Without confirm it only answers the
    plan. With confirm it swaps; Library Undo puts it back. Refused while
    running."""
    return _call(
        "library.swap",
        first=first,
        second=second,
        parts=parts,
        profiles=profiles,
        confirm=confirm,
    )
