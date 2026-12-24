# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""MCP server for the Gremlin-Platforms control API (development only).

One tool per API call (spec page 13, S10; more_tools.py adds the generic
gremlin_call and the Future rows' tools). Every call
goes through mcp_ctl_client (this folder's pipe client, shared with the tests),
the only code that knows the pipe's protocol; this file knows nothing about
pipes. Started by Claude Code from the project's .mcp.json over stdio:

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

if __name__ == "__main__" and "--selftest" in sys.argv[1:]:
    # Before the mcp imports: the check must report a missing mcp package.
    import selftest

    sys.exit(selftest.run())

from mcp.server.mcpserver import Image, MCPServer
from mcp.server.mcpserver.exceptions import ToolError
from mcp.types import ToolAnnotations
from pydantic import ConfigDict, Field, model_validator

# The server may be started from anywhere: its own folder (mcp_ctl_client,
# pipe_wire) goes on the path.
_HERE = str(pathlib.Path(__file__).resolve().parent)
if _HERE not in sys.path:
    sys.path.insert(0, _HERE)


_INSTRUCTIONS = (
    "Reads and controls a running Gremlin-Platforms (joystick remapper) on "
    "this PC through its control API. Use these tools to read the program's "
    "state, devices, settings and logs, to look at, screenshot and drive its "
    "windows, and to start and stop the profile while testing the program. The "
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
    call_timeout_s: float

    def call(self, name: str, /, **args: object) -> object: ...


def _connect() -> _Client:
    """A connected control-pipe client (a fresh one per call: the program
    may have restarted since the last call)."""
    import mcp_ctl_client

    # "mcp" is the API row's caller name (13 S138).
    return mcp_ctl_client.connect(client_name="mcp")


def _error_text(exc: Exception) -> str:
    """The client's message with its error code (S25)."""
    text = str(exc) or type(exc).__name__
    code = getattr(exc, "code", None)
    return f"{text} (code: {code})" if code else text


def _call_raw(name: str, /, _wait_s: float | None = None, **args: object) -> object:
    """Make one API call; errors become tool errors (isError results)
    carrying the program's text and code. _wait_s: how long this call may
    take (a longer wait than the client's default, for a call that runs that
    long by design)."""
    args = {k: v for k, v in args.items() if v is not None}
    try:
        conn = _connect()
        try:
            if _wait_s is not None and hasattr(conn, "call_timeout_s"):
                conn.call_timeout_s = max(float(conn.call_timeout_s), _wait_s)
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


def _call(name: str, /, _wait_s: float | None = None, **args: object) -> str:
    """One API call; the result as JSON text."""
    return _json(_call_raw(name, _wait_s=_wait_s, **args))


_Wait = Annotated[
    bool | None,
    Field(
        description="true: after the call, wait until the program has settled "
        "(as gremlin_wait_idle does) and add settled to the answer: true once "
        "settled, false when the wait ran out (the change itself was still "
        "made). Leave out to answer at once."
    ),
]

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
    with gremlin_run_command and gremlin_window_open. Also lists open_ids:
    the page and editor ids gremlin_window_open takes with args."""
    return _call("commands")


@_tool(_DESTRUCTIVE)
def gremlin_run_command(
    id: Annotated[
        str, Field(description="The menu command id, from gremlin_commands.")
    ],
    wait: _Wait = None,
) -> str:
    """Run a main window menu command by its id, as if the user chose it from
    the menu (any command, including ones that change or close things).
    Answers {"ran": true|false}: false when the command can't be used now. An
    id that isn't a main window command is an error (not_found). For a
    command that opens a window, gremlin_window_open also waits for it. With
    wait true the answer also has settled."""
    return _call("command.run", id=id, wait=wait)


@_tool(_READ)
def gremlin_actions(
    window: _Window,
    page: Annotated[
        str | None,
        Field(
            description="Show this page of the window first, then list its "
            "actions (the page names come from the first answer)."
        ),
    ] = None,
) -> str:
    """List the actions of one window: each button, menu item, link and
    acting check box, with its id, shown text, whether it can be used now and
    why not. A closed window is opened first. Use the ids with
    gremlin_action_run; they replace pressing buttons by their text."""
    return _call("action.list", window=window, page=page)


@_tool(_DESTRUCTIVE)
def gremlin_action_run(
    window: _Window,
    action: Annotated[str, Field(description="The action id, from gremlin_actions.")],
    args: Annotated[
        dict[str, Any] | None,
        Field(
            description="The action's arguments (for example the row of a "
            "row action), as listed by gremlin_actions."
        ),
    ] = None,
    confirm: Annotated[
        bool | None,
        Field(
            description="true: answer Yes to the question a destructive "
            "action asks (it is logged). Left out, the question is asked "
            "as when clicked."
        ),
    ] = None,
    wait: _Wait = None,
) -> str:
    """Run one action of a window with no click (any action, including ones
    that change or delete things). Answers {"ran": true} when its code has
    returned, or {"ran": false, "reason"} when it can't be used now. An
    unknown action id is an error (not_found). With wait true the answer
    also has settled."""
    return _call(
        "action.run",
        window=window,
        action=action,
        args=args,
        confirm=confirm,
        wait=wait,
    )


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
            description="The id that opens the window: a menu command id or "
            "an open id (from gremlin_commands)."
        ),
    ],
    args: Annotated[
        dict[str, Any] | None,
        Field(
            description="For page and editor ids that need a device or "
            "binding (for example the device and binding to open)."
        ),
    ] = None,
    wait: _Wait = None,
) -> str:
    """Open a window by running its menu command, or open a page or editor
    by its open id with args, where the program normally opens it. An id
    that isn't a main window command is not_found, a command that can't be
    used now is not_ready, and a command that opens no window is refused
    (use gremlin_run_command for it). With wait true the answer also has
    settled."""
    return _call("window.open", id=id, args=args, wait=wait)


@_tool(_CHANGE_SAME)
def gremlin_window_close(window: _Window, wait: _Wait = None) -> str:
    """Close a window; answers once it has closed. Refused for the main window
    and for a window that stays open (for example one asking about unsaved
    changes; the error gives the reason). No such window is not_found. With
    wait true the answer also has settled."""
    return _call("window.close", window=window, wait=wait)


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
    args: dict[str, Any] = {"window": window, "at": at}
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
    args: dict[str, Any] = {"window": window, "from": start, "to": end}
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
) -> str:
    """Quit the program (the ordinary quit: the profile stops running, the Device Helper
    closes). It answers first and quits a moment later, so the answer is
    the last one this program gives. While the profile or a window has
    unsaved edits it answers busy, naming them, unless discard is true;
    save saves the profile only (not a window's edits, so those still make
    it busy); save on an Untitled profile is not_ready."""
    return _call("program.exit", save=save, discard=discard)


@_tool(_DESTRUCTIVE)
def gremlin_program_restart(
    save: Annotated[
        bool | None, Field(description="Save the open profile first.")
    ] = None,
    discard: Annotated[
        bool | None, Field(description="Restart without saving unsaved changes.")
    ] = None,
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
    return _call("program.restart", save=save, discard=discard, qt_env=qt_env)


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


# Plugins -------------------------------------------------------------------

_PluginId = Annotated[
    str, Field(description="The plugin's id, from gremlin_plugins_list.")
]
_PluginOpt = Annotated[
    str | None, Field(description="Only this plugin (an id from gremlin_plugins_list).")
]


@_tool(_READ)
def gremlin_plugins_list() -> str:
    """The plugins: id, name, maker, whether each is on and why not."""
    return _call("plugins.list")


@_tool(_DESTRUCTIVE)
def gremlin_plugins_enable(
    plugin: _PluginId, confirm: _Confirm = None, wait: _Wait = None
) -> str:
    """Turn a plugin on. This loads the plugin's program file and runs its
    code, so it is refused unless confirm is true. With wait true the answer
    also has settled."""
    return _call("plugins.enable", plugin=plugin, confirm=confirm, wait=wait)


@_tool(_CHANGE_SAME)
def gremlin_plugins_disable(plugin: _PluginId, wait: _Wait = None) -> str:
    """Turn a plugin off: its worker stops and its calls are refused until it is
    turned on again. With wait true the answer also has settled."""
    return _call("plugins.disable", plugin=plugin, wait=wait)


@_tool(_DESTRUCTIVE)
def gremlin_plugins_call(
    plugin: _PluginId,
    method: Annotated[str, Field(description="The plugin method to call.")],
    args: Annotated[
        dict[str, Any] | None, Field(description="The method's arguments.")
    ] = None,
) -> str:
    """Call a method of a plugin that is on, with the same worker and time
    limit as its window. A plan that writes files is returned, not applied:
    applying it needs the Plugins window's own confirmation. A plugin that
    is off is not_ready."""
    return _call("plugins.call", plugin=plugin, method=method, args=args)


@_tool(_READ)
def gremlin_plugins_notices(plugin: _PluginOpt = None) -> str:
    """The notices plugins have raised and not been dismissed."""
    return _call("plugins.notices", plugin=plugin)


@_tool(_CHANGE_SAME)
def gremlin_plugins_dismiss(
    id: Annotated[
        int,
        Field(ge=0, description="The notice's id, from gremlin_plugins_notices."),
    ],
) -> str:
    """Dismiss one plugin notice."""
    return _call("plugins.dismiss", id=id)


@_tool(_READ)
def gremlin_plugins_snapshots(plugin: _PluginOpt = None) -> str:
    """The plugin's keybind snapshots (its snapshots method); the Elite
    Dangerous plugin when none is named."""
    return _call("plugins.snapshots", plugin=plugin)


@_tool(_READ)
def gremlin_plugins_events(
    plugin: _PluginOpt = None,
    limit: Annotated[
        int | None,
        Field(ge=1, le=100, description="How many steps (default 20)."),
    ] = None,
) -> str:
    """The last steps plugins ran with their times: window and API calls and
    the program's pushed calls (event, files_changed, tick)."""
    return _call("plugins.events", plugin=plugin, limit=limit)


# Profile data --------------------------------------------------------------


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


@_tool(_DESTRUCTIVE)
def gremlin_bindings_connect(
    from_: Annotated[
        str,
        Field(
            alias="from",
            description="A box's id, or a binding's id for its start.",
        ),
    ],
    point: Annotated[
        str | None,
        Field(description="The out point's name (left out for a box with one)."),
    ] = None,
    to: Annotated[str | None, Field(description="The box it goes to.")] = None,
    action: Annotated[
        dict[str, Any] | None,
        Field(
            description='A new box at the end instead of to: {"type": a tag from '
            'gremlin_actions_types, "settings": {..}}.'
        ),
    ] = None,
    order: Annotated[
        int | None,
        Field(ge=1, description="Its place among the point's connections, from 1."),
    ] = None,
    wait: _Wait = None,
) -> str:
    """Draw one connection as the Binding Flow Editor does: from a box (or a
    binding's start) to a box (to), or to a new box (action) made in the same
    step. A loop with no Wait box, or a box that doesn't take what arrives, is
    refused with the reason. Undoable with gremlin_undo. With wait true the
    answer also has settled."""
    return _call(
        "bindings.connect",
        **{"from": from_},
        point=point,
        to=to,
        action=action,
        order=order,
        wait=wait,
    )


@_tool(_DESTRUCTIVE)
def gremlin_bindings_disconnect(
    id: Annotated[
        str, Field(description="The connection's id, from gremlin_bindings_get.")
    ],
    wait: _Wait = None,
) -> str:
    """Remove one connection; the boxes it joined stay, also one nothing
    reaches any more. Undoable with gremlin_undo. With wait true the answer
    also has settled."""
    return _call("bindings.disconnect", id=id, wait=wait)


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
def gremlin_drivers_status(
    devices: Annotated[
        bool | None, Field(description="List vJoy's devices (default true).")
    ] = None,
) -> str:
    """vJoy, ViGEmBus and HidHide: installed and bundled versions and state.
    It never installs anything."""
    return _call("drivers.status", devices=devices)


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


# More window tools ---------------------------------------------------------


@_tool(_READ)
def gremlin_window_popups() -> str:
    """The open popups and menus in all windows, with their items."""
    return _call("window.popups")


@_tool(_READ)
def gremlin_menu_read(
    window: Annotated[
        str | None, Field(description="Only this window (its shown title).")
    ] = None,
    menu: Annotated[
        str | None,
        Field(description="A QML Menu's objectName: read it even when closed."),
    ] = None,
) -> str:
    """The open menus and their entries, or one QML Menu by its objectName."""
    return _call("menu.read", window=window, menu=menu)


@_tool(_READ)
def gremlin_window_errors(
    window: Annotated[str | None, Field(description="Only this window.")] = None,
    since: _After = None,
    clear: Annotated[bool | None, Field(description="Empty the list.")] = None,
    all: Annotated[
        bool | None, Field(description="Also the known harmless messages.")
    ] = None,
    component: Annotated[
        str | None, Field(description="Only messages naming this QML file (a part).")
    ] = None,
    allow: Annotated[
        list[str] | None,
        Field(description="More harmless texts for this call (parts of a line)."),
    ] = None,
) -> str:
    """QML warnings and errors the program logged (binding loops, type
    errors), known harmless ones hidden. Answers errors and next."""
    return _call(
        "window.errors",
        window=window,
        since=since,
        clear=clear,
        all=all,
        component=component,
        allow=allow,
    )


@_tool(_READ)
def gremlin_window_wait(
    window: _Window,
    item: Annotated[str | None, Field(description="An item's name or text.")] = None,
    text: Annotated[
        str | None, Field(description="Text anywhere in the window.")
    ] = None,
    enabled: Annotated[bool | None, Field(description="With item: enabled.")] = None,
    gone: Annotated[bool | None, Field(description="Wait until it is gone.")] = None,
    stable: Annotated[
        bool | None, Field(description="Wait until two reads are equal.")
    ] = None,
    popup: Annotated[str | None, Field(description="A popup's name.")] = None,
    timeout_ms: Annotated[
        int | None,
        Field(ge=1, le=30000, description="At most 30000 (default 10000)."),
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
        gone=gone,
        stable=stable,
        popup=popup,
        timeout_ms=timeout_ms,
    )


@_tool(_READ)
def gremlin_window_find(
    window: _Window,
    item: Annotated[str, Field(description="An objectName or the shown text.")],
    by: Annotated[
        Literal["name", "text"] | None,
        Field(
            description="Only objectNames or only texts (default: names, else texts)."
        ),
    ] = None,
    limit: Annotated[
        int | None, Field(ge=1, le=500, description="At most this many (default 50).")
    ] = None,
) -> str:
    """Find every shown item called item (objectName or text) with its
    position. No match is an empty list, not an error (use
    gremlin_window_wait to make absence an error)."""
    return _call("window.find", window=window, item=item, by=by, limit=limit)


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
        int | Literal["page", "-page"] | None,
        Field(description="Pixels down (negative up), or a page."),
    ] = None,
) -> str:
    """Scroll a list or area in a window to the top, the bottom or an item, or
    by pixels or a page; inside the program only."""
    return _call("window.scroll", window=window, item=item, to=to, target=target, by=by)


@_tool(_DESTRUCTIVE)
def gremlin_window_close_all() -> str:
    """Close every window but the main one. Answers closed and stayed (a
    window asking about unsaved changes stays). Test mode only."""
    return _call("window.close_all")


# Batch 2 (2026-12-19, Tier 2; spec 13 S85 onwards, D-CONTROL-API-2): trace and
# performance, support, options and Help, devices and modules, device packs and
# the Library, profile parts, Logical Device and Xbox. Argument names follow the
# batch 2 studies (claude/plans/2026-12-19-control-api/study2-*.md) and are
# rechecked against the calls' CallSpecs when the batch is merged.

_Device = Annotated[str, Field(description="A device id or shown name.")]
_DeviceOpt = Annotated[
    str | None, Field(description="A device id or shown name; leave out for all.")
]


# Trace and performance -----------------------------------------------------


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
    confirm: _Confirm = None,
) -> str:
    """Restart the program with Qt's QML debug server on (only for that run;
    never remembered), or with now true start it without a restart. The same
    unsaved-changes rules as gremlin_program_restart; the restart form is
    refused in test mode and without confirm true."""
    return _call(
        "qml.debug.start",
        services=services,
        transport=transport,
        save=save,
        discard=discard,
        now=now,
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


# Support, options and Help ---------------------------------------------------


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


# Devices, modules and calibration -------------------------------------------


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


# Device packs and the Library -----------------------------------------------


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


# Profile parts: settings, scripts, modes -------------------------------------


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


# Logical Device and Xbox -----------------------------------------------------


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


# The tools of the Future rows (more_tools.py) go last: they use this module's
# helpers and register through them.
import more_tools  # noqa: E402

more_tools.register(sys.modules[__name__])


if __name__ == "__main__":
    mcp.run("stdio")
