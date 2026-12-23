# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The MCP tools of the Future rows (13 S138-S158; MCP self-check, 01 spec
"MCP self-check"): one tool per new non-test control call, plus the generic
`gremlin_call`, `gremlin_qt_log`, `gremlin_hello` and `gremlin_help`.

server.py is over 2,400 lines, so these live here. server.py imports this
module last and calls register(<server module>); the tools then use that
module's _tool, _call and annotations, so they go through the same client
(and the same test fakes) as every other tool. Tool names are gremlin_ plus
the call name with dots as underscores.
"""

from __future__ import annotations

import sys
import types
from collections.abc import Callable
from typing import Annotated, Any, Literal

from pydantic import Field

# (function, annotation kind): kinds are the server's _READ, _CHANGE, _CHANGE_SAME
# and _DESTRUCTIVE.
_TOOLS: list[tuple[Callable[..., Any], str]] = []

# `hello` and `help` are the API's built-in calls, not registered calls of the
# program's shell files; the control API guard reads only literal names, so
# these two go through names.
_HELLO = "hello"
_HELP = "help"


def _tool(kind: str) -> Callable[[Callable[..., Any]], Callable[..., Any]]:
    def collect(fn: Callable[..., Any]) -> Callable[..., Any]:
        _TOOLS.append((fn, kind))
        return fn

    return collect


def _bound(fn: Callable[..., Any], host: Any) -> Callable[..., Any]:  # noqa: ANN401
    """A copy of `fn` whose `_host` and `_call` are `host`'s. The server module
    may be loaded more than once (the tests do), each with its own MCP object
    and its own fake client, so the tools may not share one global host."""
    names = dict(vars(sys.modules[__name__]))
    names["_host"] = host
    names["_call"] = lambda name, /, **args: host._call(name, **args)
    copy = types.FunctionType(
        fn.__code__, names, fn.__name__, fn.__defaults__, fn.__closure__
    )
    copy.__kwdefaults__ = fn.__kwdefaults__
    copy.__annotations__ = dict(fn.__annotations__)
    copy.__doc__ = fn.__doc__
    return copy


def register(host: Any) -> None:  # noqa: ANN401
    """Registers every tool here on the server module `host`."""
    kinds = {
        "read": host._READ,
        "change": host._CHANGE,
        "change_same": host._CHANGE_SAME,
        "destructive": host._DESTRUCTIVE,
    }
    for fn, kind in _TOOLS:
        host._tool(kinds[kind])(_bound(fn, host))


def _call(name: str, /, **args: object) -> str:
    """Replaced by _bound with the host's _call."""
    raise RuntimeError("register() first")


_host: Any = None


_Confirm = Annotated[
    bool | None,
    Field(description="Must be true to go ahead; without it the call is refused."),
]
_Since = Annotated[
    str | None, Field(description="An ISO time (for example 2026-12-22T09:00:00).")
]
_Window = Annotated[
    str,
    Field(
        description="The window's shown title, case-insensitive (see gremlin_windows)."
    ),
]


# Generic and built-in calls ---------------------------------------------------


@_tool("destructive")
def gremlin_call(
    name: Annotated[
        str, Field(description="The call's name, as gremlin_help lists it.")
    ],
    args: Annotated[
        dict[str, Any] | None, Field(description="The call's arguments by name.")
    ] = None,
) -> str:
    """Make any control call by name (a call that has no tool of its own, or one
    added after this server). The call's own rules apply: refusals, confirm,
    test-mode-only calls. Errors end with the program's error code."""
    return _host._json(_host._call_raw(name, **(args or {})))


@_tool("read")
def gremlin_qt_log(
    after: Annotated[
        int | None,
        Field(
            ge=0,
            description="A marker: the next an earlier answer gave (0 or none: "
            "from the start).",
        ),
    ] = None,
) -> str:
    """Qt's own messages (QML warnings, binding loops) since the program started
    or since a marker. Answers lines, next and first."""
    return _call("qt.log", after=after)


@_tool("read")
def gremlin_hello() -> str:
    """The control API's protocol version and the program's version."""
    return _call(_HELLO)


@_tool("read")
def gremlin_help() -> str:
    """Every control call the running program has, with its arguments."""
    return _call(_HELP)


# Doctor and the previous run (13 S139, S140) -----------------------------------


@_tool("read")
def gremlin_doctor_run(
    area: Annotated[
        str | None, Field(description="Only this area's checks (leave out for all).")
    ] = None,
) -> str:
    """Run the doctor's checks (data folder, versions, copies, logs, settings,
    profile, drivers, plugins, access). Answers each check's result and the
    counts of ok, warning and problem. An unknown area is not_found."""
    return _call("doctor.run", area=area)


@_tool("read")
def gremlin_crash_list(
    limit: Annotated[
        int | None, Field(ge=1, le=100, description="The most entries (default 20).")
    ] = None,
) -> str:
    """The crash dumps, crash log lines, panics and dumps made on request,
    newest first."""
    return _call("crash.list", limit=limit)


# Environment, devices and Windows errors (13 S141, S158) -----------------------


@_tool("read")
def gremlin_devices_history(
    since: _Since = None,
    device: Annotated[
        str | None, Field(description="Only this device (name or id).")
    ] = None,
    limit: Annotated[
        int | None, Field(ge=1, le=2000, description="The most lines (default 200).")
    ] = None,
) -> str:
    """The device history: each arrival, removal and device present at a start,
    with name, ids and kind."""
    return _call("devices.history", since=since, device=device, limit=limit)


@_tool("read")
def gremlin_env_changes(
    a: Annotated[
        int | None,
        Field(
            description="The earlier start, counted back from the newest (default 1)."
        ),
    ] = None,
    b: Annotated[
        int | None,
        Field(description="The later start, 0 = the newest (default 0)."),
    ] = None,
) -> str:
    """What differs between the environments of two starts (versions, drivers,
    folders). Fewer than two starts is not_ready; a start out of range is
    not_found."""
    return _call("env.changes", a=a, b=b)


@_tool("read")
def gremlin_env_events(
    since: _Since = None,
    limit: Annotated[
        int | None, Field(ge=1, le=200, description="The most entries (default 200).")
    ] = None,
) -> str:
    """Windows event log entries about the program, its drivers and display
    drivers since a time (default the last 7 days), with the user name
    replaced. A read failure is failed."""
    return _call("env.events", since=since, limit=limit)


# Windows, screens and the tray (13 S142, S153) ---------------------------------


@_tool("destructive")
def gremlin_window_move(
    window: _Window,
    x: Annotated[int | None, Field(description="Left edge in screen pixels.")] = None,
    y: Annotated[int | None, Field(description="Top edge in screen pixels.")] = None,
    screen: Annotated[
        str | None, Field(description="A screen's name (gremlin_screens_list).")
    ] = None,
    confirm: _Confirm = None,
) -> str:
    """Move one of the program's windows: to x and y, or onto a screen (not
    both, not neither). Outside test mode it needs confirm true. Not the
    program's window is not_found."""
    return _call("window.move", window=window, x=x, y=y, screen=screen, confirm=confirm)


@_tool("destructive")
def gremlin_window_state(
    window: _Window,
    state: Annotated[
        Literal["normal", "minimized", "maximized", "hidden"],
        Field(description="The state to put the window in."),
    ],
    confirm: _Confirm = None,
) -> str:
    """Set a window normal, minimized, maximized or hidden. Outside test mode it
    needs confirm true; hiding the main window is refused."""
    return _call("window.state", window=window, state=state, confirm=confirm)


@_tool("read")
def gremlin_screens_list() -> str:
    """The screens: name, position, size, scale, refresh, which is primary and
    which of the program's windows are on each."""
    return _call("screens.list")


@_tool("destructive")
def gremlin_tray_set(
    state: Annotated[
        Literal["in", "out"], Field(description="in: to the tray; out: back.")
    ],
    confirm: _Confirm = None,
) -> str:
    """Send the program to the tray, or bring it back. Outside test mode it needs
    confirm true; "in" with no tray icon is refused."""
    return _call("tray.set", state=state, confirm=confirm)


@_tool("read")
def gremlin_tray_state() -> str:
    """Whether the tray icon is shown, whether the program is in the tray, and
    the tooltip."""
    return _call("tray.state")


# Performance (13 S145, S146) ---------------------------------------------------


@_tool("read")
def gremlin_perf_cpu(
    seconds: Annotated[float, Field(ge=0.1, le=60, description="How long to measure.")],
) -> str:
    """Each thread's share of the processor over a few seconds, busiest first.
    Waits that long; a second call while one runs is busy."""
    return _call("perf.cpu", _wait_s=seconds + 15, seconds=seconds)


@_tool("read")
def gremlin_perf_frames(
    window: Annotated[
        str | None, Field(description="Only this window (its shown title).")
    ] = None,
    after: Annotated[
        int | None, Field(ge=0, description="A marker from an earlier answer.")
    ] = None,
) -> str:
    """Frame counts and the redraw loop warnings per window (the Trace tab's
    Redraws row). Nothing is counted unless that row is selected."""
    return _call("perf.frames", window=window, after=after)


# Input path, statistics, sessions (13 S147-S149) -------------------------------


@_tool("read")
def gremlin_binding_explain(
    device: Annotated[str, Field(description="A device's uuid or shown name.")],
    control: Annotated[str, Field(description='The control, for example "button 3".')],
    value: Annotated[
        float | None, Field(description="The value to follow (default a press).")
    ] = None,
) -> str:
    """Follow one input through the running profile and say, step by step, why
    each binding fires or not (conditions, modes, outputs). Needs the profile to be running; an
    unknown device or control is not_found."""
    return _call("binding.explain", device=device, control=control, value=value)


@_tool("change")
def gremlin_session_record(
    start: Annotated[bool | None, Field(description="true: start recording.")] = None,
    stop: Annotated[bool | None, Field(description="true: stop recording.")] = None,
) -> str:
    """Start or stop recording a session (inputs, outputs, mode changes, window
    actions) to a file. Give exactly one of start and stop. Start while
    recording is busy; stop while not is not_ready."""
    return _call("session.record", start=start, stop=stop)


@_tool("destructive")
def gremlin_session_replay(
    path: Annotated[
        str | None,
        Field(description="A session file from gremlin_session_record."),
    ] = None,
    expect: Annotated[
        str | None,
        Field(
            description="Test mode: an expectation file to compare the outputs "
            "with; written from this replay's outputs when it does not exist yet."
        ),
    ] = None,
    confirm: _Confirm = None,
    status: Annotated[
        bool | None,
        Field(
            description="true: only read the background replay (running now, or "
            "the last one); give nothing else."
        ),
    ] = None,
) -> str:
    """Replay a recorded session into the running profile. In test mode it is
    exact and answers when done, comparing with (or writing) an expectation
    file. Outside test mode the outputs really happen, so it needs confirm true
    and the profile running; it runs in the background and answers at once: read status true
    until running is false."""
    return _call(
        "session.replay", path=path, expect=expect, confirm=confirm, status=status
    )


@_tool("change")
def gremlin_bindings_stats(
    start: Annotated[bool | None, Field(description="true: start counting.")] = None,
    stop: Annotated[bool | None, Field(description="true: stop counting.")] = None,
    read: Annotated[
        bool | None, Field(description="true: read the counts (the default).")
    ] = None,
) -> str:
    """Count how often each binding ran (for at most an hour) and list the
    bindings that never ran. Give at most one of start, stop and read. Before a
    start the answer says "not counting"."""
    return _call("bindings.stats", start=start, stop=stop, read=read)


# Differences (13 S150) ---------------------------------------------------------


@_tool("read")
def gremlin_profile_diff(
    a: Annotated[str, Field(description='A profile file path, or "open".')],
    b: Annotated[str, Field(description='A profile file path, or "open".')],
) -> str:
    """What differs between two profiles, as paths into the profile. An
    unreadable file is not_found."""
    return _call("profile.diff", a=a, b=b)


@_tool("read")
def gremlin_history_diff(
    a: Annotated[int, Field(ge=0, description="A History entry number.")],
    b: Annotated[int, Field(ge=0, description="A History entry number.")],
) -> str:
    """What differs between two History entries, as paths into the profile. An
    unknown entry is not_found."""
    return _call("history.diff", a=a, b=b)


# OSC and stacks (13 S151, S154, S156) -------------------------------------------


@_tool("change")
def gremlin_osc_diagnose(
    send_test: Annotated[
        bool | None,
        Field(description="Send a test message to a target and time the reply."),
    ] = None,
    target: Annotated[
        str | None,
        Field(description="The target for send_test (an address on this PC)."),
    ] = None,
) -> str:
    """Why OSC does or does not work: the port and who holds it, the addresses,
    the firewall rule, the senders seen and the send targets. send_test works
    only in test mode."""
    return _call("osc.diagnose", send_test=send_test, target=target)


@_tool("read")
def gremlin_program_stacks() -> str:
    """The stack of every thread of the program with its name, and the wait
    chain. Takes a moment; a second call while one runs is busy."""
    return _call("program.stacks")


@_tool("destructive")
def gremlin_program_dump(confirm: _Confirm = None) -> str:
    """Write a memory dump of the program now. The dump can hold file names and
    profile data and is never added to Save Diagnostics. Needs confirm true."""
    return _call("program.dump", confirm=confirm)
