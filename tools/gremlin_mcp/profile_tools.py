# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The MCP tools of the profile, Undo, bindings, modes, scripts, History,
Search and Health (moved from server.py by subject, job 65; no change).

server.py imports this module last and registers its tools in its own order
(_ORDER) through tool_kit.register_ordered; each tool runs as a copy whose
_call is the server's, so it goes through the same client (and the same test
fakes) as every other tool."""

from __future__ import annotations

from typing import Annotated, Any, Literal

from pydantic import Field
from tool_kit import Tools, _call
from tool_types import (
    _CHANGE_SAME,
    _DESTRUCTIVE,
    _READ,
    _Confirm,
    _Limit,
    _Wait,
    _WithoutUnfinished,
)

_TOOLS = Tools()
_tool = _TOOLS.tool


@_tool(_DESTRUCTIVE)
def gremlin_profile_load(
    path: Annotated[
        str,
        Field(
            description="Full path of the profile file (.xml); a short path is refused."
        ),
    ],
) -> str:
    """Load a profile file (.xml) into the program, replacing the open
    profile. Refused while the open profile has unsaved changes (save it with
    gremlin_profile_save, or discard the changes in the program first), for a
    short (relative) path ("Give the full path."), and for a file that is
    missing or can't be read (the error gives the reason)."""
    return _call("profile.load", path=path)


@_tool(_DESTRUCTIVE)
def gremlin_profile_save(
    without_unfinished: _WithoutUnfinished = None, confirm: _Confirm = None
) -> str:
    """Save the open profile to its file, overwriting it. Its History entries
    are marked as made by the API. Refused for an Untitled profile (one that
    has never been saved to a file: save it once in the program). While the
    profile has unfinished boxes (the save would leave them out) it answers
    busy, naming each with its control, mode and first error, and saves
    nothing, unless without_unfinished is true; the answer's left_out lists
    what was left out. A profile opened from a file with characters that
    couldn't be read (replaced by a placeholder) is refused with that
    question unless confirm is true; one confirmed save clears it."""
    return _call(
        "profile.save", without_unfinished=without_unfinished, confirm=confirm
    )


@_tool(_READ)
def gremlin_profile_state() -> str:
    """The open profile: path, name, saved or unsaved, whether it is running, mode,
    modes and whether editing is locked. Smaller than gremlin_state."""
    return _call("profile.state")


@_tool(_READ)
def gremlin_profile_get(
    part: Annotated[
        Literal["summary", "xml", "settings", "scripts"],
        Field(
            description="Which part: summary (default), xml, settings (the "
            "profile's settings) or scripts."
        ),
    ] = "summary",
    keep_unfinished: Annotated[
        bool | None, Field(description="Keep unfinished actions in the xml part.")
    ] = None,
) -> str:
    """The open profile as the program holds it (not the file on disk); part
    settings and scripts answer those parts. A
    profile too large for one answer is too_large: use gremlin_profile_export."""
    return _call("profile.get", part=part, keep_unfinished=keep_unfinished)


@_tool(_DESTRUCTIVE)
def gremlin_profile_export(
    path: Annotated[str, Field(description="Full path of the file to write.")],
    overwrite: Annotated[
        bool | None, Field(description="Replace a file that already exists.")
    ] = None,
    without_unfinished: _WithoutUnfinished = None,
    confirm: _Confirm = None,
) -> str:
    """Write a copy of the open profile to a file. An existing file is
    refused unless overwrite is true. A profile with unfinished boxes is
    busy, naming them, and nothing is written, unless without_unfinished is
    true: then the copy leaves them out and the answer's left_out names them.
    A profile opened from a file with replaced characters is refused with the
    question unless confirm is true."""
    return _call(
        "profile.export",
        path=path,
        overwrite=overwrite,
        without_unfinished=without_unfinished,
        confirm=confirm,
    )


@_tool(_DESTRUCTIVE)
def gremlin_profile_import(
    path: Annotated[str, Field(description="Full path of the profile file to read.")],
    mode: Annotated[
        Literal["merge", "replace_inputs"],
        Field(description="merge (default) adds; replace_inputs replaces clashes."),
    ] = "merge",
) -> str:
    """Bring inputs from another profile file into the open one, as one API
    Undo step (gremlin_undo). merge is refused when an input has bindings in
    both profiles."""
    return _call("profile.import", path=path, mode=mode)


_Scope = Annotated[
    Literal["api", "modes", "library", "plugin", "pack", "search"] | None,
    Field(description="Which undo history (default api: this API's own changes)."),
]


@_tool(_DESTRUCTIVE)
def gremlin_undo(
    scope: _Scope = None,
    plugin: Annotated[
        str | None, Field(description="For scope plugin: the plugin's id.")
    ] = None,
) -> str:
    """Undo the last change in a scope. A bare call undoes only what the API
    itself changed, never the user's work."""
    return _call("undo", scope=scope, plugin=plugin)


@_tool(_DESTRUCTIVE)
def gremlin_redo(scope: _Scope = None) -> str:
    """Redo what gremlin_undo undid in a scope (the API history by default).
    The answer says cleared or selected when the step changed a vJoy claim."""
    return _call("redo", scope=scope)


@_tool(_READ)
def gremlin_undo_list() -> str:
    """What each undo history holds: the API's steps, modes, library."""
    return _call("undo.list")


@_tool(_READ)
def gremlin_bindings_list(
    device: Annotated[str | None, Field(description="A device id or name.")] = None,
    mode: Annotated[str | None, Field(description="A mode name.")] = None,
    input: Annotated[
        dict[str, Any] | None,
        Field(description='One input: {"type": "button|axis|hat|key", "id": 3}.'),
    ] = None,
    limit: _Limit = None,
    offset: Annotated[int | None, Field(ge=0, description="Entries to skip.")] = None,
) -> str:
    """The bindings of the open profile, one row per binding (its start): id,
    device, mode, input {type, id, name, custom_name} and actions (the names of
    the boxes it reaches, in connection order). With a mode, the bindings that
    mode takes from a parent mode come too, each with inherited_from."""
    return _call(
        "bindings.list",
        device=device,
        mode=mode,
        input=input,
        limit=limit,
        offset=offset,
    )


@_tool(_READ)
def gremlin_bindings_get(
    id: Annotated[str, Field(description="A binding's id (its start).")],
) -> str:
    """One binding: its row, its boxes {id, kind, name, properties, place} and
    its connections {id, from {box, point}, to {box}, order}. A box's id is
    not_found."""
    return _call("bindings.get", id=id)


@_tool(_DESTRUCTIVE)
def gremlin_bindings_add(
    device: Annotated[str, Field(description="A device id or name.")],
    input: Annotated[
        dict[str, Any],
        Field(description='The input: {"type": "button|axis|hat|key", "id": 3}.'),
    ],
    action: Annotated[
        dict[str, Any],
        Field(
            description='{"type": a tag from gremlin_actions_types, "settings": {..}}.'
        ),
    ],
    mode: Annotated[str | None, Field(description="A mode name.")] = None,
    note: Annotated[str | None, Field(description="A note for the binding.")] = None,
    replace: Annotated[
        bool | None, Field(description="Replace the input's bindings.")
    ] = None,
    behavior: Annotated[
        str | None, Field(description='"button": an axis works as a button.')
    ] = None,
    wait: _Wait = None,
) -> str:
    """Add a binding with one box connected from its start; the answer gives
    the binding's id and the box's. Settings that carry other actions are
    refused: more boxes come with gremlin_bindings_connect. Undoable with
    gremlin_undo. With wait true the answer also has settled."""
    return _call(
        "bindings.add",
        device=device,
        input=input,
        action=action,
        mode=mode,
        note=note,
        replace=replace,
        behavior=behavior,
        wait=wait,
    )


@_tool(_DESTRUCTIVE)
def gremlin_bindings_set(
    id: Annotated[
        str, Field(description="A box's id (a binding's id for note, treat_as).")
    ],
    settings: Annotated[
        dict[str, Any] | None, Field(description="Property names and new values.")
    ] = None,
    note: Annotated[str | None, Field(description="A new note.")] = None,
    treat_as: Annotated[
        Literal["button", "axis", "hat"] | None,
        Field(
            description="Change what the input is treated as: button, axis or "
            "hat. It needs confirm true only when connections would be removed."
        ),
    ] = None,
    confirm: _Confirm = None,
    wait: _Wait = None,
) -> str:
    """Change a box's settings, or a binding's Note (undoable with
    gremlin_undo), or (treat_as) what its input is treated as. Changing
    treat_as removes the binding's connections (the boxes stay), so it is
    refused unless confirm is true when there are any. With wait true the
    answer also has settled."""
    return _call(
        "bindings.set",
        id=id,
        settings=settings,
        note=note,
        treat_as=treat_as,
        confirm=confirm,
        wait=wait,
    )


@_tool(_DESTRUCTIVE)
def gremlin_bindings_remove(
    id: Annotated[str, Field(description="A binding's or a box's id.")],
    wait: _Wait = None,
) -> str:
    """Remove a binding with the boxes only it reaches, or one box with its
    connections (the boxes after it stay). Undoable with gremlin_undo. With
    wait true the answer also has settled."""
    return _call("bindings.remove", id=id, wait=wait)


@_tool(_DESTRUCTIVE)
def gremlin_bindings_move(
    id: Annotated[str, Field(description="A binding's id.")],
    to: Annotated[int, Field(ge=0, description="The new place, from 0.")],
    wait: _Wait = None,
) -> str:
    """Move a binding to place `to` among the bindings of its input, and
    nothing else (undoable). With wait true the answer also has settled."""
    return _call("bindings.move", id=id, to=to, wait=wait)


@_tool(_READ)
def gremlin_actions_types(
    input: Annotated[
        Literal["button", "axis", "hat", "key"] | None,
        Field(description="Only types for this input kind."),
    ] = None,
    details: Annotated[
        bool | None, Field(description="Also each type's fields.")
    ] = None,
) -> str:
    """The action types the program knows, which inputs take them and (with
    details) their settings."""
    return _call("actions.types", input=input, details=details)


@_tool(_READ)
def gremlin_modes_list() -> str:
    """The profile's modes with their parents and binding counts, the
    current mode, the startup mode (startup) and the next undo and redo."""
    return _call("modes.list")


@_tool(_CHANGE_SAME)
def gremlin_modes_switch(
    mode: Annotated[str, Field(description="A mode name, from gremlin_modes_list.")],
    wait: _Wait = None,
) -> str:
    """Switch the mode, as the toolbar does. Answers once the program reads
    the new mode back. With wait true the answer also has settled."""
    return _call("modes.switch", mode=mode, wait=wait)


@_tool(_READ)
def gremlin_health_list(
    check: Annotated[str | None, Field(description="Only this check.")] = None,
    limit: _Limit = None,
) -> str:
    """The bindings Health marks, with each check, its detail and the fix."""
    return _call("health.list", check=check, limit=limit)


@_tool(_READ)
def gremlin_history_list(
    area: Annotated[str | None, Field(description="Only this area.")] = None,
    limit: _Limit = None,
    offset: Annotated[int | None, Field(ge=0, description="Entries to skip.")] = None,
    since: Annotated[
        float | None, Field(description="Only entries after this Unix time.")
    ] = None,
) -> str:
    """Tools > History entries: id, time, area, title, who made it and
    whether each can be restored."""
    return _call("history.list", area=area, limit=limit, offset=offset, since=since)


@_tool(_DESTRUCTIVE)
def gremlin_history_restore(
    id: Annotated[str, Field(description="An entry id from gremlin_history_list.")],
    which: Annotated[
        Literal["before", "after"], Field(description="The state to restore.")
    ] = "before",
    outside_ok: Annotated[
        bool | None,
        Field(description="Allow writing outside the profiles folder."),
    ] = None,
    discard: Annotated[
        bool | None,
        Field(
            description="Allow replacing an input of the open profile that has "
            "unsaved changes."
        ),
    ] = None,
) -> str:
    """Restore a History entry. Refused for entries that touch the control
    switch, and when it would write outside your profiles folder unless
    outside_ok is true."""
    return _call(
        "history.restore",
        id=id,
        which=which,
        outside_ok=outside_ok,
        discard=discard,
    )


@_tool(_READ)
def gremlin_search_query(
    query: Annotated[str, Field(description="The text to find.")],
    source: Annotated[
        Literal["open", "profile", "library", "all"] | None,
        Field(description="Where to look (default open)."),
    ] = None,
    case: Annotated[bool | None, Field(description="Match case.")] = None,
    word: Annotated[bool | None, Field(description="Whole words.")] = None,
    regex: Annotated[bool | None, Field(description="Read query as a regex.")] = None,
    limit: _Limit = None,
) -> str:
    """Search the open profile, profiles or Library as the Search window does."""
    return _call(
        "search.query",
        query=query,
        source=source,
        case=case,
        word=word,
        regex=regex,
        limit=limit,
    )


@_tool(_DESTRUCTIVE)
def gremlin_profile_settings(
    set: Annotated[
        dict[str, Any] | None,
        Field(
            description='What to change: {"startup_mode": .., "macro_delay": '
            '.. (null follows Options), "vjoy_as_input": {"1": true}, '
            '"vjoy_initial_values": {"1": {"1": 0.5}}}. Leave out to read.'
        ),
    ] = None,
) -> str:
    """Read the open profile's settings (Startup Mode, macro delay, vJoy as
    input, vJoy initial values) or, with set, change them as one API Undo step
    (gremlin_undo). Refused while the profile runs."""
    return _call("profile.settings", set=set)


@_tool(_READ)
def gremlin_scripts_list() -> str:
    """The open profile's scripts with each one's variables, types and values."""
    return _call("scripts.list")


@_tool(_DESTRUCTIVE)
def gremlin_scripts_set(
    script: Annotated[
        dict[str, Any] | int | None,
        Field(description='The script: its index, or {"path": .., "name": ..}.'),
    ] = None,
    set: Annotated[
        dict[str, Any] | None, Field(description="Variable values by name.")
    ] = None,
    add: Annotated[
        str | None, Field(description="A script file to add (runs its code).")
    ] = None,
    rename: Annotated[
        str | None,
        Field(description="A new name for the script chosen by script."),
    ] = None,
    remove: Annotated[
        dict[str, Any] | None, Field(description='{"path": .., "name": ..}.')
    ] = None,
    confirm: _Confirm = None,
) -> str:
    """Change script variables, or add, rename or remove a script. add and
    remove need confirm true (add runs the file's code; remove drops its saved
    values and has no Undo). rename gives the script chosen by script a new
    name. Refused while the profile runs."""
    return _call(
        "scripts.set",
        script=script,
        set=set,
        add=add,
        rename=rename,
        remove=remove,
        confirm=confirm,
    )


@_tool(_DESTRUCTIVE)
def gremlin_modes_add(
    name: Annotated[str, Field(description="The new mode's name.")],
    parent: Annotated[str | None, Field(description="Its parent mode.")] = None,
) -> str:
    """Add a mode (Manage Modes' Undo: gremlin_undo scope modes). A taken name
    is bad_args."""
    return _call("modes.add", name=name, parent=parent)


@_tool(_DESTRUCTIVE)
def gremlin_modes_rename(
    mode: Annotated[str, Field(description="The mode's name now.")],
    name: Annotated[str, Field(description="Its new name.")],
) -> str:
    """Rename a mode; Change Mode actions, the Startup Mode and the running mode
    follow. Undo: gremlin_undo scope modes."""
    return _call("modes.rename", mode=mode, name=name)


@_tool(_DESTRUCTIVE)
def gremlin_modes_remove(
    mode: Annotated[str, Field(description="The mode to remove.")],
    confirm: _Confirm = None,
) -> str:
    """Remove a mode. A mode with bindings, or the Startup Mode, needs confirm
    true; the last mode is refused. Undo: gremlin_undo scope modes."""
    return _call("modes.remove", mode=mode, confirm=confirm)
