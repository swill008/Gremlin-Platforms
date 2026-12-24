# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The MCP tools of state, run, trace, log, events, waits and the API batch
(moved from server.py by subject, job 65; no change).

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
    LOG_LINES_MAX,
    _After,
    _DeviceOpt,
    _Limit,
)

_TOOLS = Tools()
_tool = _TOOLS.tool


@_tool(_READ)
def gremlin_state() -> str:
    """Overall state of the running program: version, running profile, mode,
    tracing on or off, Health count (bindings with a problem), Screen Saver
    Mode state and wake counts. Use it first to check the program is
    reachable and what it is doing."""
    return _call("state")


@_tool(_CHANGE_SAME)
def gremlin_run_start() -> str:
    """Start running the loaded profile, the same as the Run button. Answers
    {"run": "running"} only once the profile has started; already running, it
    answers at once. A profile that fails to start is an error with the
    program's own reason; no start within 10 s is the error "The profile didn't
    start within 10 s." """
    return _call("run.start")


@_tool(_CHANGE_SAME)
def gremlin_run_stop() -> str:
    """Stop running the profile. Answers {"run": "stopped"} only once the profile
    has stopped; already stopped, it answers at once. No stop within 10 s is
    the error "The profile didn't stop within 10 s." """
    return _call("run.stop")


@_tool(_CHANGE_SAME)
def gremlin_trace_on(
    category: Annotated[
        str | None,
        Field(
            description="The trace category (names from gremlin_trace_status); "
            "leave out for all of them."
        ),
    ] = None,
) -> str:
    """Turn tracing on, for one category or (without one) all of them. Read
    the result with gremlin_log(which="trace"). An unknown category is an
    error."""
    return _call("trace.on", category=category)


@_tool(_CHANGE_SAME)
def gremlin_trace_off(
    category: Annotated[
        str | None,
        Field(description="The trace category; leave out for all of them."),
    ] = None,
) -> str:
    """Turn tracing off, for one category or (without one) all of them. An
    unknown category is an error."""
    return _call("trace.off", category=category)


@_tool(_READ)
def gremlin_trace_status() -> str:
    """Whether tracing is on and which trace categories are on (their names
    are the ones gremlin_trace_on and gremlin_trace_off take)."""
    return _call("trace.status")


@_tool(_READ)
def gremlin_log(
    which: Annotated[
        Literal["system", "trace", "errors"],
        Field(
            description='"system" (the system log), "trace" (the trace log) or '
            "\"errors\" (the system log's error lines and Qt's last messages)."
        ),
    ] = "system",
    lines: Annotated[
        int,
        Field(
            ge=1,
            le=LOG_LINES_MAX,
            description=f"How many lines from the end, 1-{LOG_LINES_MAX}.",
        ),
    ] = 50,
) -> str:
    """The last lines of the system log or the trace log, with the log file's
    full path. Every API call writes one "API: ..." line to the system log.
    At most 500 lines per call, to keep the answer small."""
    return _call("log", which=which, lines=lines)


@_tool(_READ)
def gremlin_events_tail(
    after: _After = None,
    kinds: Annotated[
        list[str] | None, Field(description="Only these kinds of event.")
    ] = None,
    limit: _Limit = None,
) -> str:
    """Events the program noted (profile, modes, bindings, devices, start and
    stop changes), newest after the marker. Answers events, next (the marker to
    pass as after) and first (the oldest marker still kept)."""
    return _call("events.tail", after=after, kinds=kinds, limit=limit)


@_tool(_READ)
def gremlin_wait_until(
    what: Annotated[
        str,
        Field(
            description="The read call to poll, e.g. state, window.list, "
            "events.tail (one registered as read-only)."
        ),
    ],
    field: Annotated[
        str | None,
        Field(
            description="The field in its answer, dotted (run, windows.0.title); "
            "leave out for all of it."
        ),
    ] = None,
    equals: Annotated[
        bool | int | float | str | None,
        Field(description="Met when the field is this."),
    ] = None,
    not_equals: Annotated[
        bool | int | float | str | None,
        Field(description="Met when the field is not this (or is missing)."),
    ] = None,
    exists: Annotated[
        bool | None,
        Field(description="Met when the field is there (true) or missing (false)."),
    ] = None,
    args: Annotated[
        dict[str, Any] | None, Field(description="The polled call's arguments.")
    ] = None,
    timeout_s: Annotated[
        float | None,
        Field(ge=0.1, le=30, description="Seconds to wait, at most 30 (default 10)."),
    ] = None,
    interval_ms: Annotated[
        int | None,
        Field(ge=10, le=1000, description="Time between polls (default 50 ms)."),
    ] = None,
) -> str:
    """Wait, in real time, until a read call's answer meets a condition: its
    field equals a value, differs from it or exists. No condition: the value
    is truthy. Answers met, value and waited_ms. Other calls are still
    answered while it waits. No match in time is the error timeout."""
    return _call(
        "wait.until",
        what=what,
        field=field,
        equals=equals,
        not_equals=not_equals,
        exists=exists,
        args=args,
        timeout_s=timeout_s,
        interval_ms=interval_ms,
    )


@_tool(_READ)
def gremlin_wait_idle(
    timeout_s: Annotated[
        float | None,
        Field(ge=0.1, le=30, description="Seconds to wait, at most 30."),
    ] = None,
) -> str:
    """Wait until the program has nothing queued: no main-thread job, the
    input thread caught up, macros settled. Use it after a call that
    starts work instead of sleeping (or give that call wait true: its answer
    then has settled, true once settled, false when the wait ran out)."""
    return _call("wait.idle", timeout_s=timeout_s)


@_tool(_DESTRUCTIVE)
def gremlin_api_batch(
    calls: Annotated[
        list[dict[str, Any]],
        Field(
            description='The calls in order, each {"call": name, "args": {..}}; '
            "at most 50; no nested api.batch."
        ),
    ],
    stop_on_error: Annotated[
        bool | None, Field(description="Stop at the first call that fails.")
    ] = None,
) -> str:
    """Run several calls one after another in one go. Each keeps its own
    safety and its own 'API:' log line. Answers results (ok and result, or
    error and code, per call) and failed_at."""
    return _call("api.batch", calls=calls, stop_on_error=stop_on_error)


@_tool(_CHANGE)
def gremlin_log_mark(
    text: Annotated[
        str | None, Field(description="Text written with the mark.")
    ] = None,
) -> str:
    """Write a marker line into the system log and answer its marker, so
    gremlin_log_since can read what came after it."""
    return _call("log.mark", text=text)


@_tool(_READ)
def gremlin_log_since(
    after: Annotated[
        int | None,
        Field(
            ge=0,
            description="A marker: gremlin_log_mark's mark or an earlier "
            "answer's next. Leave out (with pattern, since or context) to "
            "search the logs instead.",
        ),
    ] = None,
    which: Annotated[
        Literal["system", "trace", "all"],
        Field(description='"system" (default), "trace", or "all" (search every log).'),
    ] = "system",
    contains: Annotated[
        str | None, Field(description="Only the lines holding this text.")
    ] = None,
    lines: Annotated[
        int | None,
        Field(
            ge=1,
            le=LOG_LINES_MAX,
            description="The most lines read (default 2000, at most 500 here).",
        ),
    ] = None,
    pattern: Annotated[
        str | None,
        Field(description="Search instead of follow: a regular expression."),
    ] = None,
    since: Annotated[
        str | None, Field(description="Search only lines from this ISO time on.")
    ] = None,
    context: Annotated[
        int | None,
        Field(ge=0, le=10, description="Lines of context before and after a match."),
    ] = None,
) -> str:
    """The whole log lines written after a marker (from gremlin_log_mark or an
    earlier gremlin_log_since). Answers lines, next, rotated and more. Without
    after, pattern, since and context search the logs: newest first, at most
    500 lines; a bad pattern is bad_args."""
    return _call(
        "log.since",
        after=after,
        which=which,
        contains=contains,
        lines=lines,
        pattern=pattern,
        since=since,
        context=context,
    )


@_tool(_CHANGE_SAME)
def gremlin_run_pause() -> str:
    """Pause the actions of the running profile, as the Pause button does.
    Refused (not_ready) when the profile isn't running."""
    return _call("run.pause")


@_tool(_CHANGE_SAME)
def gremlin_run_resume() -> str:
    """Resume the actions of a paused profile, as the Pause button does.
    Refused (not_ready) when the profile isn't running."""
    return _call("run.resume")


@_tool(_READ)
def gremlin_trace_read(
    after: _After = None,
    points: Annotated[
        list[str] | None, Field(description="Only these trace points.")
    ] = None,
    find: Annotated[
        str | None, Field(description="Only lines holding this text.")
    ] = None,
    warnings: Annotated[
        bool | None, Field(description="Only warning lines (Show Warnings).")
    ] = None,
    limit: Annotated[
        int | None, Field(ge=1, le=5000, description="Most lines (default 500).")
    ] = None,
) -> str:
    """The trace lines the Trace tab shows, with a running line number. Answers
    tracing, lines, next (pass it as after to follow) and first. Works with
    tracing off (old lines may remain)."""
    return _call(
        "trace.read",
        after=after,
        points=points,
        find=find,
        warnings=warnings,
        limit=limit,
    )


@_tool(_CHANGE_SAME)
def gremlin_trace_set(
    devices: Annotated[
        dict[str, Any] | None,
        Field(
            description=(
                '{"<device guid>": true|false}: select every control of a device.'
            )
        ),
    ] = None,
    controls: Annotated[
        list[dict[str, Any]] | None,
        Field(
            description="[{device, kind: axis|button|hat, id, on}]: single controls, "
            "ids as the Trace tab lists them."
        ),
    ] = None,
    oos: Annotated[
        dict[str, Any] | None,
        Field(description='{"<device guid>": true|false}: the Out of step check.'),
    ] = None,
    rows: Annotated[
        dict[str, Any] | None,
        Field(description="Trace rows (categories) to switch, by name."),
    ] = None,
    axis_rate: Annotated[
        float | None, Field(description="How often axis values are traced.")
    ] = None,
    keep_on: Annotated[
        bool | None, Field(description="Keep tracing on at the next start.")
    ] = None,
) -> str:
    """Change what the Trace tab traces (the saved Trace settings). Writes no
    History entry, only the log. Answers the read-back like
    gremlin_trace_controls. An out-of-range number is bad_args with the
    program's own text. The trace file's size is not set here: it is the option
    logs/trace-max-mb (gremlin_option_set)."""
    return _call(
        "trace.set",
        devices=devices,
        controls=controls,
        oos=oos,
        rows=rows,
        axis_rate=axis_rate,
        keep_on=keep_on,
    )


@_tool(_READ)
def gremlin_trace_controls(device: _DeviceOpt = None) -> str:
    """The Trace tab's controls: each connected device's axes, buttons and hats
    with what is selected and where each goes, the Trace rows and the axis rate (the
    trace file's size is the option logs/trace-max-mb). Each unplugged device that
    still has selected controls is listed too (connected false, last_seen)."""
    return _call("trace.controls", device=device)
