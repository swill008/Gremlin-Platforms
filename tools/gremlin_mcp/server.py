# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""MCP server for the Gremlin-Platforms control API (development only).

One tool per API call (spec page 13, S10; no help or call tool). Every call
goes through mcp_ctl_client (this folder's pipe client, shared with the tests),
the only code that knows the pipe's protocol; this file knows nothing about pipes. Started by Claude Code from
the project's .mcp.json over stdio:

    python tools/gremlin_mcp/server.py

The program must be running with Options > General > "Allow control from
other programs" switched on.
"""

from __future__ import annotations

import json
import pathlib
import sys
from collections.abc import Callable
from typing import Annotated, Any, Literal, Protocol

from mcp.server.mcpserver import Image, MCPServer
from mcp.server.mcpserver.exceptions import ToolError
from mcp.types import ToolAnnotations
from pydantic import ConfigDict, Field, model_validator

# gremlin.pipe_wire lives at the repository root; the server may be started
# from anywhere.
_ROOT = pathlib.Path(__file__).resolve().parents[2]
if str(_ROOT) not in sys.path:
    sys.path.insert(0, str(_ROOT))
_HERE = str(pathlib.Path(__file__).resolve().parent)
if _HERE not in sys.path:
    sys.path.insert(0, _HERE)


_INSTRUCTIONS = (
    "Reads and controls a running Gremlin-Platforms (joystick remapper) on "
    "this PC through its control API. Use these tools to read the program's "
    "state, devices, settings and logs, to look at, screenshot and drive its "
    "windows, and to start and stop the Run while testing the program. The "
    "program must be running with Options > General > 'Allow control from "
    "other programs' switched on; otherwise every tool returns an error "
    "saying so. Windows are named by their shown title (case-insensitive). "
    "Menu command ids come from gremlin_commands. Errors end with the "
    "program's error code, e.g. '(code: not_found)'."
)

mcp = MCPServer("gremlin", instructions=_INSTRUCTIONS)

LOG_LINES_MAX = 500

# S31: the program is local (never open-world); read-only tools only read.
_READ = ToolAnnotations(
    read_only_hint=True, idempotent_hint=True, open_world_hint=False
)
_CHANGE = ToolAnnotations(
    read_only_hint=False,
    destructive_hint=False,
    idempotent_hint=False,
    open_world_hint=False,
)
_CHANGE_SAME = ToolAnnotations(
    read_only_hint=False,
    destructive_hint=False,
    idempotent_hint=True,
    open_world_hint=False,
)
_DESTRUCTIVE = ToolAnnotations(
    read_only_hint=False,
    destructive_hint=True,
    idempotent_hint=False,
    open_world_hint=False,
)


def _strict(name: str) -> None:
    """Make a registered tool refuse unknown arguments and publish
    additionalProperties: false. The SDK drops unknown keys silently, so a
    misspelled optional argument (trace_on's category) would run the call
    without it."""
    tool = mcp._tool_manager.get_tool(name)  # the SDK has no public getter
    assert tool is not None, name
    base = tool.fn_metadata.arg_model
    allowed = sorted(f.alias or n for n, f in base.model_fields.items())
    takes = ", ".join(f"'{a}'" for a in allowed) or "no arguments"

    class Strict(base):  # type: ignore[valid-type,misc]
        model_config = ConfigDict(extra="forbid", hide_input_in_errors=True)

        @model_validator(mode="before")
        @classmethod
        def _known_arguments(cls, data: Any) -> Any:  # noqa: ANN401
            if isinstance(data, dict):
                unknown = sorted(set(data) - set(allowed))
                if unknown:
                    names = ", ".join(f"'{u}'" for u in unknown)
                    raise ValueError(
                        f"{name} has no argument {names}; it takes {takes}."
                    )
            return data

    Strict.__name__ = base.__name__
    tool.fn_metadata.arg_model = Strict
    tool.parameters = Strict.model_json_schema(by_alias=True)


def _tool(
    annotations: ToolAnnotations,
) -> Callable[[Callable[..., Any]], Callable[..., Any]]:
    """Register a text tool with its hints and a strict input schema."""

    def register(fn: Callable[..., Any]) -> Callable[..., Any]:
        mcp.add_tool(fn, annotations=annotations, structured_output=False)
        _strict(fn.__name__)
        return fn

    return register


class _Client(Protocol):
    def call(self, name: str, **args: object) -> object: ...


def _connect() -> _Client:
    """A connected control-pipe client (a fresh one per call: the program
    may have restarted since the last call)."""
    import mcp_ctl_client

    return mcp_ctl_client.connect()


def _error_text(exc: Exception) -> str:
    """The client's message with its error code (S25)."""
    text = str(exc) or type(exc).__name__
    code = getattr(exc, "code", None)
    return f"{text} (code: {code})" if code else text


def _call_raw(name: str, **args: object) -> object:
    """Make one API call; errors become tool errors (isError results)
    carrying the program's text and code."""
    args = {k: v for k, v in args.items() if v is not None}
    try:
        conn = _connect()
        try:
            return conn.call(name, **args)
        finally:
            close = getattr(conn, "close", None)
            if callable(close):
                close()
    except ToolError:
        raise
    except Exception as exc:
        raise ToolError(_error_text(exc)) from exc


def _json(result: object) -> str:
    return json.dumps(result, indent=1, ensure_ascii=False, default=str)


def _call(name: str, **args: object) -> str:
    """One API call; the result as JSON text."""
    return _json(_call_raw(name, **args))


_Window = Annotated[
    str,
    Field(
        description="The window's shown title, case-insensitive (see gremlin_windows)."
    ),
]


# State ---------------------------------------------------------------------


@_tool(_READ)
def gremlin_state() -> str:
    """Overall state of the running program: version, running profile, mode,
    tracing on or off, Health count (bindings with a problem), Screen Saver
    Mode state and wake counts. Use it first to check the program is
    reachable and what it is doing."""
    return _call("state")


@_tool(_READ)
def gremlin_devices() -> str:
    """The input devices the program knows (real devices only, each once),
    with whether each is plugged in now. Use it to find a device's name or
    to check a device was seen."""
    return _call("devices")


# Run -----------------------------------------------------------------------


@_tool(_CHANGE_SAME)
def gremlin_run_start() -> str:
    """Start running the loaded profile, the same as the Run button. Answers
    {"run": "running"} only once the Run has started; already running, it
    answers at once. A Run that fails to start is an error with the
    program's own reason; no start within 10 s is the error "The Run didn't
    start within 10 s." """
    return _call("run.start")


@_tool(_CHANGE_SAME)
def gremlin_run_stop() -> str:
    """Stop running the profile. Answers {"run": "stopped"} only once the Run
    has stopped; already stopped, it answers at once. No stop within 10 s is
    the error "The Run didn't stop within 10 s." """
    return _call("run.stop")


# Profile -------------------------------------------------------------------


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
def gremlin_profile_save() -> str:
    """Save the open profile to its file, overwriting it. Its History entries
    are marked as made by the API. Refused for an Untitled profile (one that
    has never been saved to a file: save it once in the program)."""
    return _call("profile.save")


# Menu commands -------------------------------------------------------------


@_tool(_READ)
def gremlin_commands() -> str:
    """The main window's menu commands: id, shown text and group. Use the ids
    with gremlin_run_command and gremlin_window_open."""
    return _call("commands")


@_tool(_DESTRUCTIVE)
def gremlin_run_command(
    id: Annotated[
        str, Field(description="The menu command id, from gremlin_commands.")
    ],
) -> str:
    """Run a main window menu command by its id, as if the user chose it from
    the menu (any command, including ones that change or close things).
    Answers {"ran": true|false}: false when the command can't be used now. An
    id that isn't a main window command is an error (not_found). For a
    command that opens a window, gremlin_window_open also waits for it."""
    return _call("command.run", id=id)


# Options -------------------------------------------------------------------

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
) -> str:
    """Change one Options setting. Recorded in Tools > History as made by the
    API. Refused for the "Allow control from other programs" switch (only
    the user changes it), for an unknown key (not_found) and for a value of
    the wrong type or out of range (bad_args)."""
    return _call("option.set", key=key, value=value)


@_tool(_READ)
def gremlin_options_list() -> str:
    """Every Options setting with its key and current value. Use it to find a
    key for gremlin_option_get or gremlin_option_set."""
    return _call("options.list")


# Tracing and logs ----------------------------------------------------------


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
        Literal["system", "trace"],
        Field(description='"system" (the system log) or "trace" (the trace log).'),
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


# Windows -------------------------------------------------------------------


@_tool(_READ)
def gremlin_windows() -> str:
    """The program's windows: shown title and whether each is visible. Use the
    titles with the other gremlin_window_* tools."""
    return _call("window.list")


@_tool(_CHANGE)
def gremlin_window_open(
    id: Annotated[
        str,
        Field(
            description="The menu command id that opens the window "
            "(from gremlin_commands)."
        ),
    ],
) -> str:
    """Open a window by running its menu command, where the program normally
    opens it. An id that isn't a main window command is not_found, a command
    that can't be used now is not_ready, and a command that opens no window
    is refused (use gremlin_run_command for it)."""
    return _call("window.open", id=id)


@_tool(_CHANGE_SAME)
def gremlin_window_close(window: _Window) -> str:
    """Close a window; answers once it has closed. Refused for the main window
    and for a window that stays open (for example one asking about unsaved
    changes; the error gives the reason). No such window is not_found."""
    return _call("window.close", window=window)


@_tool(_READ)
def gremlin_window_read(
    window: _Window,
    details: Annotated[
        bool,
        Field(
            description="Also each row's place and size, colour, focus, selection, "
            "tool tip, popup and value, rows for named items (list rows, cards), "
            "the window's geometry and the focused item."
        ),
    ] = False,
) -> str:
    """A window's visible text, buttons, fields and check boxes as a list
    (kind, name, text, enabled). Use it before gremlin_window_press or
    gremlin_window_type to find the names; with details, before
    gremlin_window_click, gremlin_window_drag or gremlin_window_set. No such
    window is not_found."""
    if details:
        return _call("window.read", window=window, details=True)
    return _call("window.read", window=window)


@_tool(_CHANGE_SAME)
def gremlin_window_screenshot(
    window: _Window,
    path: Annotated[
        str,
        Field(
            description="Full path of the PNG file to write; a short path is refused."
        ),
    ],
    item: Annotated[
        str | None,
        Field(description="Only this item's picture (its name or shown text)."),
    ] = None,
) -> list[str | Image]:
    """Take a picture of one Gremlin window (the window only), or of one item
    in it, save it as a PNG file and return the picture itself, with the
    file's path and size. Refused for a short (relative) path ("Give the
    full path."); no such window is not_found; an item that isn't shown is
    not_ready."""
    result = _call_raw("window.screenshot", window=window, path=path, item=item)
    saved = result.get("path", path) if isinstance(result, dict) else path
    try:
        data = pathlib.Path(str(saved)).read_bytes()
    except OSError as exc:
        return [
            _json(result),
            f"The picture was saved but couldn't be read back: {exc}",
        ]
    return [_json(result), Image(data=data, format="png")]


@_tool(_DESTRUCTIVE)
def gremlin_window_press(
    window: _Window,
    button: Annotated[
        str,
        Field(
            description="The button's visible text or name, from gremlin_window_read."
        ),
    ],
) -> str:
    """Press a button in a window, as if the user clicked it (it may change,
    delete or close things). The system log notes it was the API. No such
    window or button is not_found; a disabled button is refused."""
    return _call("window.press", window=window, button=button)


@_tool(_DESTRUCTIVE)
def gremlin_window_type(
    window: _Window,
    field: Annotated[
        str, Field(description="The field's name, from gremlin_window_read.")
    ],
    text: Annotated[
        str, Field(description="The text to enter; it replaces the field's text.")
    ],
) -> str:
    """Type text into a field in a window, replacing its text. The system log
    notes it was the API. No such window or field is not_found; text the
    field doesn't keep is refused."""
    return _call("window.type", window=window, field=field, text=text)


_Where = Annotated[
    str | list[float],
    Field(
        description="An item's objectName or shown text (from gremlin_window_read "
        "with details), or a point [x, y] in the window's pixels."
    ),
]
_Button = Annotated[
    Literal["left", "right", "middle"] | None,
    Field(description="The mouse button: left (default), right or middle."),
]


@_tool(_DESTRUCTIVE)
def gremlin_window_key(
    window: _Window,
    keys: Annotated[
        str,
        Field(
            description="Key names separated by spaces, each with modifiers joined "
            'by "+": "Ctrl+F", "Esc", "Shift+Tab", "Enter", "F2", "a".'
        ),
    ],
    item: Annotated[
        str | None,
        Field(description="An item that takes the keyboard focus first."),
    ] = None,
) -> str:
    """Press keys in one of the program's windows, as the user's keyboard
    would, but only inside the program (never the PC's keyboard): shortcuts
    such as Ctrl+F work. Answers the keys sent and the item with the focus
    after. An unknown key name is bad_args; no such window or item is
    not_found; a turned-off item is refused."""
    if item is None:
        return _call("window.key", window=window, keys=keys)
    return _call("window.key", window=window, keys=keys, item=item)


@_tool(_DESTRUCTIVE)
def gremlin_window_click(
    window: _Window,
    at: _Where,
    button: _Button = None,
    count: Annotated[
        int | None,
        Field(ge=1, le=2, description="1 (default) or 2 for a double click."),
    ] = None,
) -> str:
    """Click an item (such as a list row with no button) or a point in a
    window, as the user's mouse would, but only inside the program. A right
    click opens the item's menu (read it with gremlin_window_read details).
    A point outside the window is bad_args; no such item is not_found; a
    turned-off item is refused."""
    args: dict[str, object] = {"window": window, "at": at}
    if button is not None:
        args["button"] = button
    if count is not None:
        args["count"] = count
    return _call("window.click", **args)


@_tool(_DESTRUCTIVE)
def gremlin_window_drag(
    window: _Window,
    start: _Where,
    end: _Where,
    button: _Button = None,
) -> str:
    """Drag from one item or point (start) to another (end) in a window:
    press, ten even moves, release, as a curve handle, card or canvas is
    dragged; only inside the program. A point outside the window is
    bad_args; no such item is not_found."""
    args: dict[str, object] = {"window": window, "from": start, "to": end}
    if button is not None:
        args["button"] = button
    return _call("window.drag", **args)


@_tool(_CHANGE_SAME)
def gremlin_window_resize(
    window: _Window,
    width: Annotated[int, Field(ge=1, le=10000, description="Width in pixels.")],
    height: Annotated[int, Field(ge=1, le=10000, description="Height in pixels.")],
) -> str:
    """Resize a window as dragging its edge would; its minimum and maximum
    sizes still apply. Answers the size it took. No such window is
    not_found."""
    return _call("window.resize", window=window, width=width, height=height)


@_tool(_DESTRUCTIVE)
def gremlin_window_set(
    window: _Window,
    item: Annotated[str, Field(description="The control's objectName.")],
    value: Annotated[
        str | float,
        Field(
            description="A combo box's or tab bar's entry text or index, or a spin "
            "box's or slider's number."
        ),
    ],
) -> str:
    """Set a combo box, spin box, slider or tab bar as the user picking it
    would (the program saves or applies it as for the user). Answers the
    value shown after. An entry that isn't there is not_found; any other
    kind of item, or a turned-off one, is refused."""
    return _call("window.set", window=window, item=item, value=value)


# Batch 1 (2026-12-19): program, waits, profile data, plugins, information, live
# input and output, and more window tools. Every one is a plain call with the
# program's own safety (13 S60 onwards); test.* calls have no tool.

_Limit = Annotated[
    int | None, Field(ge=1, le=1000, description="Most entries to return.")
]
_After = Annotated[
    int | None,
    Field(
        ge=0,
        description="The marker an earlier answer gave as 'next'; only newer "
        "entries come back.",
    ),
]
_Confirm = Annotated[
    bool | None,
    Field(description="Must be true to go ahead; without it the call is refused."),
]


# Program -------------------------------------------------------------------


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
    force: Annotated[
        bool | None, Field(description="Quit even if the Run is busy.")
    ] = None,
) -> str:
    """Quit the program (the ordinary quit: the Run stops, the Device Helper
    closes). It answers first and quits a moment later, so the answer is
    the last one this program gives. While the profile or a window has
    unsaved edits it answers busy, naming them, unless discard is true;
    save saves the profile only (not a window's edits, so those still make
    it busy); save on an Untitled profile is not_ready."""
    return _call("program.exit", save=save, discard=discard, force=force)


@_tool(_DESTRUCTIVE)
def gremlin_program_restart(
    save: Annotated[
        bool | None, Field(description="Save the open profile first.")
    ] = None,
    discard: Annotated[
        bool | None, Field(description="Restart without saving unsaved changes.")
    ] = None,
) -> str:
    """Quit the program and start it again. The same unsaved-changes rules as
    gremlin_program_exit. Refused in test mode (the test harness restarts
    its own program)."""
    return _call("program.restart", save=save, discard=discard)


@_tool(_READ)
def gremlin_program_version() -> str:
    """The program's version, commit and build time."""
    return _call("program.version")


@_tool(_READ)
def gremlin_program_paths() -> str:
    """Where the program keeps things: the user folder, logs, modules,
    plugins, the control endpoint file and the program file."""
    return _call("program.paths")


# Events, waits and the batch ----------------------------------------------


@_tool(_READ)
def gremlin_events_tail(
    after: _After = None,
    kinds: Annotated[
        list[str] | None, Field(description="Only these kinds of event.")
    ] = None,
    limit: _Limit = None,
) -> str:
    """Events the program noted (profile, modes, bindings, devices, Run
    changes), newest after the marker. Answers events, next (the marker to
    pass as after) and first (the oldest marker still kept)."""
    return _call("events.tail", after=after, kinds=kinds, limit=limit)


@_tool(_READ)
def gremlin_wait_until(
    what: Annotated[
        Literal["state", "event", "window", "output"],
        Field(description="What to watch."),
    ],
    field: Annotated[
        str | None, Field(description="For state: the field of gremlin_state.")
    ] = None,
    equals: Annotated[
        bool | int | float | str | None,
        Field(description="For state: the value to wait for."),
    ] = None,
    kind: Annotated[
        str | None, Field(description="For event: the event kind.")
    ] = None,
    after: _After = None,
    title: Annotated[
        str | None, Field(description="For window: the window's title.")
    ] = None,
    visible: Annotated[
        bool | None, Field(description="For window: shown (true) or not.")
    ] = None,
    timeout_s: Annotated[
        float | None,
        Field(ge=0.1, le=30, description="Seconds to wait, at most 30 (default 10)."),
    ] = None,
) -> str:
    """Wait, in real time, until a small condition holds: a state field
    equals a value, an event of a kind arrives, a window is shown or gone.
    Answers met, waited_ms and the value seen. Other calls are still
    answered while it waits. No match in time is the error timeout."""
    return _call(
        "wait.until",
        what=what,
        field=field,
        equals=equals,
        kind=kind,
        after=after,
        title=title,
        visible=visible,
        timeout_s=timeout_s,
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
    starts work instead of sleeping."""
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
    after: _After = None,
    which: Annotated[
        Literal["system", "trace"],
        Field(description='"system" (default) or "trace".'),
    ] = "system",
    limit: _Limit = None,
) -> str:
    """The log lines written after a marker (from gremlin_log_mark or an
    earlier gremlin_log_since). Answers lines and next."""
    return _call("log.since", after=after, which=which, limit=limit)


# Plugins -------------------------------------------------------------------

_PluginId = Annotated[
    str, Field(description="The plugin's id, from gremlin_plugins_list.")
]
_PluginIdOpt = Annotated[
    str | None, Field(description="Only this plugin (an id from gremlin_plugins_list).")
]


@_tool(_READ)
def gremlin_plugins_list() -> str:
    """The plugins: id, name, maker, whether each is on and why not."""
    return _call("plugins.list")


@_tool(_DESTRUCTIVE)
def gremlin_plugins_enable(id: _PluginId, confirm: _Confirm = None) -> str:
    """Turn a plugin on. This loads the plugin's program file and runs its
    code, so it is refused unless confirm is true."""
    return _call("plugins.enable", id=id, confirm=confirm)


@_tool(_CHANGE_SAME)
def gremlin_plugins_disable(id: _PluginId) -> str:
    """Turn a plugin off: its worker stops and its calls are refused until it is
    turned on again."""
    return _call("plugins.disable", id=id)


@_tool(_DESTRUCTIVE)
def gremlin_plugins_call(
    id: _PluginId,
    method: Annotated[str, Field(description="The plugin method to call.")],
    args: Annotated[
        dict[str, Any] | None, Field(description="The method's arguments.")
    ] = None,
) -> str:
    """Call a method of a plugin that is on, with the same worker and time
    limit as its window. A plan that writes files is returned, not applied:
    applying it needs the Plugins window's own confirmation. A plugin that
    is off is not_ready."""
    return _call("plugins.call", id=id, method=method, args=args)


@_tool(_READ)
def gremlin_plugins_notices() -> str:
    """The notices plugins have raised and not been dismissed."""
    return _call("plugins.notices")


@_tool(_CHANGE_SAME)
def gremlin_plugins_dismiss(
    id: Annotated[
        str | None,
        Field(description="The notice or plugin to dismiss; leave out for all."),
    ] = None,
) -> str:
    """Dismiss one plugin notice, or (without an id) every plugin notice."""
    return _call("plugins.dismiss", id=id)


@_tool(_READ)
def gremlin_plugins_snapshots(id: _PluginIdOpt = None) -> str:
    """The undo points the plugins' file changes left in History."""
    return _call("plugins.snapshots", id=id)


@_tool(_READ)
def gremlin_plugins_events(id: _PluginIdOpt = None, after: _After = None) -> str:
    """The events the program sent to plugins."""
    return _call("plugins.events", id=id, after=after)


# Profile data --------------------------------------------------------------


@_tool(_READ)
def gremlin_profile_state() -> str:
    """The open profile: path, name, saved or unsaved, Run state, mode, modes
    and whether editing is locked. Smaller than gremlin_state."""
    return _call("profile.state")


@_tool(_READ)
def gremlin_profile_get(
    part: Annotated[
        Literal["xml", "summary", "settings", "scripts"],
        Field(description="Which part (default summary)."),
    ] = "summary",
    keep_unfinished: Annotated[
        bool | None, Field(description="Keep unfinished actions in the xml part.")
    ] = None,
) -> str:
    """The open profile as the program holds it (not the file on disk). A
    profile too large for one answer is too_large: use gremlin_profile_export."""
    return _call("profile.get", part=part, keep_unfinished=keep_unfinished)


@_tool(_DESTRUCTIVE)
def gremlin_profile_export(
    path: Annotated[str, Field(description="Full path of the file to write.")],
    overwrite: Annotated[
        bool | None, Field(description="Replace a file that already exists.")
    ] = None,
) -> str:
    """Write a copy of the open profile to a file. An existing file is
    refused unless overwrite is true."""
    return _call("profile.export", path=path, overwrite=overwrite)


@_tool(_DESTRUCTIVE)
def gremlin_profile_import(
    path: Annotated[str, Field(description="Full path of the profile file to read.")],
    mode: Annotated[
        Literal["merge", "replace_inputs"],
        Field(description="merge (default) adds; replace_inputs replaces clashes."),
    ] = "merge",
    discard: Annotated[
        bool | None, Field(description="Discard unsaved changes first.")
    ] = None,
) -> str:
    """Bring inputs from another profile file into the open one. Undoable
    with gremlin_undo."""
    return _call("profile.import", path=path, mode=mode, discard=discard)


_Scope = Annotated[
    Literal["api", "modes", "library", "search"] | None,
    Field(description="Which undo history (default api: this API's own changes)."),
]


@_tool(_DESTRUCTIVE)
def gremlin_undo(scope: _Scope = None) -> str:
    """Undo the last change in a scope. A bare call undoes only what the API
    itself changed, never the user's work."""
    return _call("undo", scope=scope)


@_tool(_DESTRUCTIVE)
def gremlin_redo(scope: _Scope = None) -> str:
    """Redo what gremlin_undo undid in a scope (the API history by default)."""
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
    """The bindings of the open profile: id, device, mode, input and actions."""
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
    id: Annotated[str, Field(description="A binding or action id.")],
) -> str:
    """One binding with its action tree and each action's settings."""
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
    preview: Annotated[
        bool | None, Field(description="Only say what would be added.")
    ] = None,
) -> str:
    """Add a binding to the open profile; undoable with gremlin_undo. With
    preview it only says what would be added."""
    return _call(
        "bindings.add",
        device=device,
        input=input,
        action=action,
        mode=mode,
        note=note,
        replace=replace,
        preview=preview,
    )


@_tool(_DESTRUCTIVE)
def gremlin_bindings_set(
    id: Annotated[str, Field(description="An action id.")],
    settings: Annotated[
        dict[str, Any] | None, Field(description="Property names and new values.")
    ] = None,
    note: Annotated[str | None, Field(description="A new note.")] = None,
    treat_as: Annotated[
        str | None, Field(description="Change the input's behaviour.")
    ] = None,
    confirm: _Confirm = None,
) -> str:
    """Change an action's settings (undoable with gremlin_undo). A change that
    removes actions (treat_as) is refused unless confirm is true."""
    return _call(
        "bindings.set",
        id=id,
        settings=settings,
        note=note,
        treat_as=treat_as,
        confirm=confirm,
    )


@_tool(_DESTRUCTIVE)
def gremlin_bindings_remove(
    id: Annotated[str, Field(description="A binding's id.")],
) -> str:
    """Remove a binding from the open profile. Undoable with gremlin_undo."""
    return _call("bindings.remove", id=id)


@_tool(_DESTRUCTIVE)
def gremlin_bindings_move(
    id: Annotated[str, Field(description="A binding or action id.")],
    to: Annotated[int, Field(ge=0, description="The new position.")],
    parent: Annotated[
        str | None, Field(description="For an action: its new parent's id.")
    ] = None,
    selector: Annotated[
        str | None, Field(description="For an action: the parent's list.")
    ] = None,
) -> str:
    """Move a binding within its input, or an action within the tree
    (undoable). An illegal move is refused with the reason."""
    return _call("bindings.move", id=id, to=to, parent=parent, selector=selector)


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
    current mode and the next undo and redo."""
    return _call("modes.list")


@_tool(_CHANGE_SAME)
def gremlin_modes_switch(
    mode: Annotated[str, Field(description="A mode name, from gremlin_modes_list.")],
) -> str:
    """Switch the mode, as the toolbar does. Answers once the program reads
    the new mode back."""
    return _call("modes.switch", mode=mode)


# Information ---------------------------------------------------------------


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
) -> str:
    """Restore a History entry. Refused for entries that touch the control
    switch, and when it would write outside your profiles folder unless
    outside_ok is true."""
    return _call("history.restore", id=id, which=which, outside_ok=outside_ok)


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
        Literal["contents", "edited", "plan"] | None,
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


@_tool(_READ)
def gremlin_modules_get(
    device: Annotated[str | None, Field(description="A device id or name.")] = None,
) -> str:
    """The input and output modules: what each claims, its names and whether
    its file is damaged."""
    return _call("modules.get", device=device)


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
def gremlin_drivers_status() -> str:
    """vJoy, ViGEmBus and HidHide: installed and bundled versions and state.
    It never installs anything."""
    return _call("drivers.status")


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
    only to 127.0.0.1). Refused while no Run is on."""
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


# Live input and output -----------------------------------------------------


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
        list[Literal["vjoy", "keyboard", "mouse", "xbox", "osc"]] | None,
        Field(description="Only these kinds."),
    ] = None,
    clear: Annotated[bool | None, Field(description="Empty the ring.")] = None,
) -> str:
    """What the program sent out recently. It is off until first asked: the
    first call turns it on and answers enabled_now."""
    return _call(
        "outputs.recent", after=after, limit=limit, kinds=kinds, clear=clear
    )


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
    kind: Annotated[
        Literal["button", "axis", "hat", "key"], Field(description="Input kind.")
    ],
    id: Annotated[int | str, Field(description="The input's number or key.")],
    value: Annotated[
        bool | float | list[int], Field(description="The value to feed.")
    ],
) -> str:
    """Feed one input value into the bindings while a profile runs, as if the
    device sent it (never touches the real device). Refused when no Run is on.
    The bindings' outputs are real."""
    return _call("input.simulate", device=device, kind=kind, id=id, value=value)


@_tool(_CHANGE_SAME)
def gremlin_run_pause() -> str:
    """Pause the actions of the running profile, as the Pause button does.
    Refused (not_ready) when no Run is on."""
    return _call("run.pause")


@_tool(_CHANGE_SAME)
def gremlin_run_resume() -> str:
    """Resume the actions of a paused Run, as the Pause button does.
    Refused (not_ready) when no Run is on."""
    return _call("run.resume")


# More window tools ---------------------------------------------------------


@_tool(_READ)
def gremlin_window_popups() -> str:
    """The open popups and menus in all windows, with their items."""
    return _call("window.popups")


@_tool(_READ)
def gremlin_menu_read(
    window: Annotated[
        str | None, Field(description="A window title; leave out for the main menus.")
    ] = None,
) -> str:
    """Menus: the open menus' items with shortcuts, or the main menu commands."""
    return _call("menu.read", window=window)


@_tool(_READ)
def gremlin_window_errors(
    window: Annotated[str | None, Field(description="Only this window.")] = None,
    since: _After = None,
    clear: Annotated[bool | None, Field(description="Empty the list.")] = None,
) -> str:
    """QML warnings and errors the program logged (binding loops, type
    errors). Answers errors and next."""
    return _call("window.errors", window=window, since=since, clear=clear)


@_tool(_READ)
def gremlin_window_wait(
    window: _Window,
    item: Annotated[str | None, Field(description="An item's name or text.")] = None,
    text: Annotated[
        str | None, Field(description="Text anywhere in the window.")
    ] = None,
    enabled: Annotated[bool | None, Field(description="With item: enabled.")] = None,
    visible: Annotated[bool | None, Field(description="With item: shown.")] = None,
    gone: Annotated[bool | None, Field(description="Wait until it is gone.")] = None,
    stable: Annotated[
        bool | None, Field(description="Wait until two reads are equal.")
    ] = None,
    popup: Annotated[str | None, Field(description="A popup's name.")] = None,
    timeout_ms: Annotated[
        int | None,
        Field(ge=100, le=30000, description="At most 30000 (default 10000)."),
    ] = None,
) -> str:
    """Wait until something in a window is true instead of sleeping. Other
    calls are still answered meanwhile. No match in time is the error timeout,
    with what was last seen."""
    return _call(
        "window.wait",
        window=window,
        item=item,
        text=text,
        enabled=enabled,
        visible=visible,
        gone=gone,
        stable=stable,
        popup=popup,
        timeout_ms=timeout_ms,
    )


@_tool(_READ)
def gremlin_window_find(
    window: _Window,
    item: Annotated[str | None, Field(description="An item's objectName.")] = None,
    text: Annotated[str | None, Field(description="Shown text, any case.")] = None,
) -> str:
    """Find items in a window by name or text. No match is an empty list, not
    an error (use gremlin_window_wait to make absence an error)."""
    return _call("window.find", window=window, item=item, text=text)


@_tool(_CHANGE_SAME)
def gremlin_window_scroll(
    window: _Window,
    item: Annotated[
        str | None, Field(description="The list or area to scroll.")
    ] = None,
    to: Annotated[
        Literal["top", "bottom", "item"] | None, Field(description="Where to scroll.")
    ] = None,
    target: Annotated[str | None, Field(description="For to=item: the item.")] = None,
    by: Annotated[
        int | Literal["page"] | None, Field(description="Pixels or a page.")
    ] = None,
) -> str:
    """Scroll a list or area in a window to the top, the bottom or an item, or
    by pixels or a page; inside the program only."""
    return _call(
        "window.scroll", window=window, item=item, to=to, target=target, by=by
    )


@_tool(_DESTRUCTIVE)
def gremlin_window_close_all() -> str:
    """Close every window but the main one. Answers closed and stayed (a
    window asking about unsaved changes stays). Test mode only."""
    return _call("window.close_all")


if __name__ == "__main__":
    mcp.run("stdio")
