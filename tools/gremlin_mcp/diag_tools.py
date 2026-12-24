# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The MCP tools of performance, facts, QML debugging, threads and the support
bundle (moved from server.py by subject, job 65; no change).

server.py imports this module last and registers its tools in its own order
(_ORDER) through tool_kit.register_ordered; each tool runs as a copy whose
_call is the server's, so it goes through the same client (and the same test
fakes) as every other tool."""

from __future__ import annotations

from typing import Annotated, Literal

from pydantic import Field
from tool_kit import Tools, _call
from tool_types import (
    _CHANGE,
    _DESTRUCTIVE,
    _READ,
    _Confirm,
    _Device,
    _WithoutUnfinished,
)

_TOOLS = Tools()
_tool = _TOOLS.tool


@_tool(_READ)
def gremlin_perf_response() -> str:
    """The Response Times steps (windows, device maps, profile loads, profile start,
    freezes of the main thread) as data. Nothing is measured unless the
    response-times part is selected (gremlin_trace_set); the answer says so."""
    return _call("perf.response")


@_tool(_READ)
def gremlin_perf_memory(
    windows: Annotated[
        bool | None,
        Field(
            description="Also each open window: its graphics device, screen, "
            "drawn size, items, most common types, pictures and devices."
        ),
    ] = None,
    breakdown: Annotated[
        bool | None,
        Field(
            description="Also memory by kind (private, mapped, program "
            "files), the largest loaded files and the heaps."
        ),
    ] = None,
    release: Annotated[
        bool | None,
        Field(
            description="First run the program's memory release, then answer "
            "the numbers before and after it."
        ),
    ] = None,
) -> str:
    """The program's memory read now: private memory, memory in RAM, graphics
    memory per card, threads, handles, the graphics drivers loaded and
    processor use, plus the newest MEMORY trace lines and sampling (whether
    the Memory > Process trace row is sampling). Works with the Memory row
    cleared and tracing off."""
    return _call("perf.memory", windows=windows, breakdown=breakdown, release=release)


@_tool(_READ)
def gremlin_facts_read(
    section: Annotated[
        str | None, Field(description="Only this section, e.g. memory.")
    ] = None,
) -> str:
    """Named fact sections read now (memory first), the section names and the
    names of the kept sets (gremlin_facts_keep)."""
    return _call("facts.read", section=section)


@_tool(_CHANGE)
def gremlin_facts_keep(
    name: Annotated[
        str,
        Field(
            min_length=1,
            max_length=40,
            description="1-40 letters, digits, spaces, _, . or -; not 'now'.",
        ),
    ],
) -> str:
    """Keep every fact section read now under a name, in the program's memory
    only (never saved), to compare later with gremlin_facts_compare. At most
    4 sets: a fifth drops the oldest and the answer names it (dropped)."""
    return _call("facts.keep", name=name)


@_tool(_READ)
def gremlin_facts_compare(
    a: Annotated[str, Field(description="A kept set's name, or 'now'.")],
    b: Annotated[str, Field(description="A kept set's name, or 'now'.")],
) -> str:
    """The differences between two fact sets field by field (path, both values
    and, for numbers, the change b - a) and how many fields are the same.
    'now' reads the facts now."""
    return _call("facts.compare", a=a, b=b)


_Top = Annotated[
    int | None, Field(ge=1, le=200, description="Most types to list (default 20).")
]


@_tool(_READ)
def gremlin_qml_objects(
    mark: Annotated[
        bool | None,
        Field(description="Set the mark now: later counts start from here."),
    ] = None,
    since: Annotated[
        bool | None, Field(description="Count from the program's start.")
    ] = None,
    top: _Top = None,
) -> str:
    """QML objects made, ended and alive by type and by the QML file that made
    them, since the mark. Needs the census: select Memory > QML objects with
    tracing on, or start the program with --qml-census; otherwise not_ready."""
    return _call("qml.objects", mark=mark, since=since, top=top)


@_tool(_READ)
def gremlin_qml_objects_now(top: _Top = None) -> str:
    """Every QML object that exists now, counted by type and file, in every
    window; no mark, no census and no restart needed."""
    return _call("qml.objects.now", top=top)


@_tool(_READ)
def gremlin_qml_debug_status() -> str:
    """Whether the QML debug server is on, its services, its connection
    (address), who asked and since when."""
    return _call("qml.debug.status")


@_tool(_DESTRUCTIVE)
def gremlin_qml_debug_start(
    services: Annotated[
        str | None,
        Field(
            description="all (default) or a comma list of debugger, inspector, "
            "profiler, native, preview, messages, eventreplay. Memory and "
            "speed figures: profiler alone."
        ),
    ] = None,
    transport: Annotated[
        str | None,
        Field(description="tcp (default, 127.0.0.1 only), native, or local:<name>."),
    ] = None,
    save: Annotated[
        bool | None, Field(description="Save the open profile first.")
    ] = None,
    discard: Annotated[
        bool | None, Field(description="Restart without saving unsaved changes.")
    ] = None,
    now: Annotated[
        bool | None,
        Field(
            description="Start the server in the running program, with no "
            "restart (only when the program was started with "
            "--qml-debug-ready; otherwise refused)."
        ),
    ] = None,
    without_unfinished: _WithoutUnfinished = None,
    confirm: _Confirm = None,
) -> str:
    """Restart the program with Qt's QML debug server on (only for that run;
    never remembered), or with now true start it without a restart. The same
    unsaved-changes rules as gremlin_program_restart (save true with
    unfinished boxes is busy, naming them, unless without_unfinished); the
    restart form is refused in test mode and without confirm true."""
    return _call(
        "qml.debug.start",
        services=services,
        transport=transport,
        save=save,
        discard=discard,
        now=now,
        without_unfinished=without_unfinished,
        confirm=confirm,
    )


@_tool(_DESTRUCTIVE)
def gremlin_perf_latency(
    device: _Device,
    kind: Annotated[Literal["axis", "button", "hat"], Field(description="Input kind.")],
    id: Annotated[int, Field(ge=1, le=255, description="The input's number.")],
    value: Annotated[
        bool | float | list[int], Field(description="The value to feed each round.")
    ],
    count: Annotated[
        int | None, Field(ge=1, description="How many rounds (default 10).")
    ] = None,
    confirm: _Confirm = None,
) -> str:
    """Measure the delay from a simulated input to the binding's output (min,
    median, max in ms, above the driver only). Needs the profile to be running; the
    bindings' outputs really happen, so outside test mode it needs confirm true."""
    return _call(
        "perf.latency",
        device=device,
        kind=kind,
        id=id,
        value=value,
        count=count,
        confirm=confirm,
    )


@_tool(_READ)
def gremlin_threads_list() -> str:
    """The program's threads (name, thread or timer, alive) and the beats of the
    input thread and the window thread."""
    return _call("threads.list")


@_tool(_DESTRUCTIVE)
def gremlin_support_bundle(
    path: Annotated[
        str | None,
        Field(
            description="Full path of the .zip to write; default: the "
            "diagnostics folder."
        ),
    ] = None,
    include_profile: Annotated[
        bool | None, Field(description="Also the open profile (needs confirm).")
    ] = None,
    overwrite: Annotated[
        bool | None, Field(description="Replace a file that already exists.")
    ] = None,
    confirm: _Confirm = None,
) -> str:
    """Write the diagnostics zip (logs, settings, versions; your user name
    replaced by <user name>, and your user, data and Device Library folders
    by <user folder>, <data folder> and <Device Library folder>), as Help > Save
    Diagnostics does. The profile goes in only with include_profile and
    confirm true. An existing file is refused unless overwrite is true."""
    return _call(
        "support.bundle",
        path=path,
        include_profile=include_profile,
        overwrite=overwrite,
        confirm=confirm,
    )
