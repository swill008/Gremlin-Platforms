# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The MCP tools of the program, options, settings, updates, What's New and
Help (moved from server.py by subject, job 65; no change).

server.py imports this module last and registers its tools in its own order
(_ORDER) through tool_kit.register_ordered; each tool runs as a copy whose
_call is the server's, so it goes through the same client (and the same test
fakes) as every other tool."""

from __future__ import annotations

from typing import Annotated

from pydantic import Field
from tool_kit import Tools, _call
from tool_types import (
    _CHANGE_SAME,
    _DESTRUCTIVE,
    _READ,
    _Limit,
    _Wait,
    _WithoutUnfinished,
)

_TOOLS = Tools()
_tool = _TOOLS.tool


_Key = Annotated[
    str,
    Field(
        description='The setting as "section/group/name" (see gremlin_options_list).'
    ),
]


@_tool(_READ)
def gremlin_option_get(key: _Key) -> str:
    """Read one Options setting's current value. An unknown key is an error
    (not_found)."""
    return _call("option.get", key=key)


@_tool(_CHANGE_SAME)
def gremlin_option_set(
    key: _Key,
    value: Annotated[
        bool | int | float | str,
        Field(description="The new value, of the setting's type."),
    ],
    wait: _Wait = None,
) -> str:
    """Change one Options setting. Recorded in Tools > History as made by the
    API. Refused for the "Allow control from other programs" switch (only
    the user changes it), for an unknown key (not_found) and for a value of
    the wrong type or out of range (bad_args). With wait true the answer also
    has settled."""
    return _call("option.set", key=key, value=value, wait=wait)


@_tool(_READ)
def gremlin_options_list() -> str:
    """Every Options setting with its key and current value. Use it to find a
    key for gremlin_option_get or gremlin_option_set."""
    return _call("options.list")


@_tool(_DESTRUCTIVE)
def gremlin_program_exit(
    save: Annotated[
        bool | None, Field(description="Save the open profile first.")
    ] = None,
    discard: Annotated[
        bool | None,
        Field(
            description="Quit without saving or asking, losing any unsaved "
            "changes in the profile and in tool windows."
        ),
    ] = None,
    without_unfinished: _WithoutUnfinished = None,
) -> str:
    """Quit the program (the ordinary quit: the profile stops running, the Device Helper
    closes). It answers first and quits a moment later, so the answer is
    the last one this program gives. While the profile or a window has
    unsaved edits it answers busy, naming them, unless discard is true;
    save saves the profile only (not a window's edits, so those still make
    it busy); save on an Untitled profile is not_ready; save on a profile
    with unfinished boxes is busy, naming them, unless without_unfinished."""
    return _call(
        "program.exit",
        save=save,
        discard=discard,
        without_unfinished=without_unfinished,
    )


@_tool(_DESTRUCTIVE)
def gremlin_program_restart(
    save: Annotated[
        bool | None, Field(description="Save the open profile first.")
    ] = None,
    discard: Annotated[
        bool | None, Field(description="Restart without saving unsaved changes.")
    ] = None,
    without_unfinished: _WithoutUnfinished = None,
    qt_env: Annotated[
        dict[str, str] | None,
        Field(
            description="Qt settings for the next start only, {NAME: VALUE}, "
            "from the program's checked list (render loop, depth and stencil "
            "buffers, sampling, texture atlas, sub-allocation, frame latency, "
            "graphics leak check, disk cache off, import tracing, glyph-cache "
            "logging). Never saved; any other name is refused."
        ),
    ] = None,
) -> str:
    """Quit the program and start it again. The same unsaved-changes rules as
    gremlin_program_exit. Refused in test mode (the test harness restarts
    its own program). qt_env starts the new copy with those Qt settings,
    logged with who asked; a plain restart starts without them."""
    return _call(
        "program.restart",
        save=save,
        discard=discard,
        without_unfinished=without_unfinished,
        qt_env=qt_env,
    )


@_tool(_READ)
def gremlin_program_version() -> str:
    """The program's version, commit and build time."""
    return _call("program.version")


@_tool(_READ)
def gremlin_program_paths() -> str:
    """Where the program keeps things: the user folder, logs, modules,
    plugins, the control endpoint file and the program file."""
    return _call("program.paths")


@_tool(_READ)
def gremlin_settings_get(
    key: Annotated[str | None, Field(description="One section/group/name.")] = None,
    prefix: Annotated[str | None, Field(description="Keys starting with this.")] = None,
) -> str:
    """Settings as stored, with type and description. Changing one stays
    gremlin_option_set."""
    return _call("settings.get", key=key, prefix=prefix)


@_tool(_CHANGE_SAME)
def gremlin_settings_flush() -> str:
    """Write pending setting changes to settings.json now, so a script can
    read the file."""
    return _call("settings.flush")


@_tool(_READ)
def gremlin_program_ping(
    timeout_s: Annotated[
        float | None,
        Field(ge=0.1, le=10, description="The longest wait (default 2 s)."),
    ] = None,
) -> str:
    """Tell a busy program from a dead API: times a round trip to the main
    thread and the input thread. A frozen main thread answers
    main.answered false, not an error."""
    return _call("program.ping", timeout_s=timeout_s)


@_tool(_READ)
def gremlin_updates_status() -> str:
    """The update state: running version, offline, skipped version, phase, the
    newest version found, pending and failed updates. Never checks, downloads
    or installs."""
    return _call("updates.status")


@_tool(_READ)
def gremlin_whatsnew_list(
    limit: _Limit = None,
    offset: Annotated[int | None, Field(ge=0, description="Entries to skip.")] = None,
) -> str:
    """The release notes the program ships: version, date, whether installed or
    newest."""
    return _call("whatsnew.list", limit=limit, offset=offset)


@_tool(_READ)
def gremlin_whatsnew_get(
    version: Annotated[str, Field(description="A version from gremlin_whatsnew_list.")],
    html: Annotated[bool | None, Field(description="Also the notes as HTML.")] = None,
) -> str:
    """One version's release notes as Markdown text. No notes for it is
    not_found."""
    return _call("whatsnew.get", version=version, html=html)


@_tool(_READ)
def gremlin_options_changed(
    section: Annotated[
        str | None, Field(description="Only this section's settings.")
    ] = None,
    include_hidden: Annotated[
        bool | None, Field(description="Also settings the Options window hides.")
    ] = None,
) -> str:
    """The settings that differ from their default, with each default.
    Excludes the control switch (gremlin_settings_get shows it)."""
    return _call("options.changed", section=section, include_hidden=include_hidden)


@_tool(_READ)
def gremlin_help_get(
    topic: Annotated[str, Field(description="A Help topic id.")],
    html: Annotated[
        bool | None, Field(description="The body as HTML instead of plain text.")
    ] = None,
) -> str:
    """One Help topic: title, chapter, body and related topics."""
    return _call("help.get", topic=topic, html=html)


@_tool(_READ)
def gremlin_help_search(
    text: Annotated[str, Field(description="The words to find, as typed in Help.")],
    chapter: Annotated[str | None, Field(description="Only this chapter.")] = None,
    limit: _Limit = None,
) -> str:
    """Search the Help book as the Help window does: each hit has the topic id,
    title, chapter and a short snippet."""
    return _call("help.search", text=text, chapter=chapter, limit=limit)
