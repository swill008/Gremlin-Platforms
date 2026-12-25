# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The MCP tools of windows and UI driving, menu commands and actions (moved
from server.py by subject, job 65; no change).

server.py imports this module last and registers its tools in its own order
(_ORDER) through tool_kit.register_ordered; each tool runs as a copy whose
_call is the server's, so it goes through the same client (and the same test
fakes) as every other tool."""

from __future__ import annotations

import pathlib
from typing import Annotated, Any, Literal

from mcp.server.mcpserver import Image
from pydantic import Field
from tool_kit import Tools, _call, _call_raw, _json
from tool_types import _CHANGE, _CHANGE_SAME, _DESTRUCTIVE, _READ, _After, _Wait

_TOOLS = Tools()
_tool = _TOOLS.tool


_Window = Annotated[
    str,
    Field(
        description="The window's shown title, case-insensitive (see gremlin_windows)."
    ),
]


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
    window is not_found. On the Binding Flow Editor the answer also has
    flowEditor, the editor's chart (modes, bindings, central, guides, boxes,
    connections) as an object."""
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
