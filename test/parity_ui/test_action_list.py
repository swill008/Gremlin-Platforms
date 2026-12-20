# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The one action list (13 S115-S128; D-13-ACTION-LIST, to-do 214) through
the control API: `action.list` and `action.run` for every window, with no
click. The tests use only what the program says at run time (ids come from
`action.list`) except the ids that are certain: the main window keeps its
menu command ids (`tools.options`, `tools.history`, S120).

Every test here fails on a program without the action list: `action.list`
is an unknown call.
"""

from __future__ import annotations

import re
import time
from typing import Any

import mcp_ctl_client as ctl  # pyright: ignore[reportMissingImports]
from behaviour.harness import Program  # pyright: ignore[reportMissingImports]

from . import card_helpers as ch
from .harness import POLL_S, WAIT_S, Item, Ui

# S120: <window>.<verb>[.<object>], each part lower camelCase.
ID_PATTERN = re.compile(r"^[a-z][A-Za-z0-9]*(\.[a-z][A-Za-z0-9]*)+$")
# Never run these with confirm: they end the program or touch the real PC.
UNSAFE = ("exit", "quit", "reset", "driver", "hidhide", "display")

OPTIONS = "Options"
HISTORY = "History"


def actions(ui: Ui, window: str, **args: Any) -> list[dict[str, Any]]:  # noqa: ANN401
    answer = ui.call("action.list", window=window, **args)
    assert answer["window"], answer
    return list(answer["actions"])


def by_id(rows: list[dict[str, Any]]) -> dict[str, dict[str, Any]]:
    return {str(r["id"]): r for r in rows}


def refused(ui: Ui, name: str, **args: Any) -> ctl.CallError:  # noqa: ANN401
    try:
        ui.call(name, **args)
    except ctl.CallError as e:
        return e
    raise AssertionError(f"{name} {args} was not refused")


def test_the_main_window_lists_its_actions_with_ids_of_the_scheme(
    program: Program, ui: Ui
) -> None:
    main = ch.main_title(program)
    rows = actions(ui, main)
    assert rows, "the main window lists no actions"
    ids = [str(r["id"]) for r in rows]
    assert len(ids) == len(set(ids)), "an action id is listed twice"
    bad = [i for i in ids if not ID_PATTERN.match(i)]
    assert not bad, bad
    # S120: the main window keeps its menu command ids.
    assert "tools.options" in ids and "tools.history" in ids, ids
    for r in rows:
        for key in ("id", "text", "enabled", "destructive"):
            assert key in r, (key, r)


def test_a_disabled_action_says_why(program: Program, ui: Ui) -> None:
    main = ch.main_title(program)
    rows = actions(ui, main)
    off = [r for r in rows if not r["enabled"]]
    assert off, "no disabled action in the main window (a profile is open?)"
    for r in off:
        assert str(r.get("reason", "")).strip(), r
    # S121: running it does nothing and says why.
    answer = ui.call("action.run", window=main, action=off[0]["id"])
    assert answer["ran"] is False
    assert str(answer["reason"]).strip()


def test_run_opens_a_window_and_an_unknown_id_is_refused(
    program: Program, ui: Ui
) -> None:
    main = ch.main_title(program)
    assert OPTIONS not in ui.titles()
    answer = ui.call("action.run", window=main, action="tools.options")
    assert answer["ran"] is True, answer
    ui.wait_for(OPTIONS)
    ui.close(OPTIONS)
    ui.wait_for(OPTIONS, gone=True)
    # S118: an unknown id is not_found and names the window.
    err = refused(ui, "action.run", window=main, action="nope.nothing")
    assert err.code == "not_found", err.code
    assert "nope.nothing" in str(err)


def test_list_on_a_closed_window_opens_it_first(program: Program, ui: Ui) -> None:
    assert HISTORY not in ui.titles()
    rows = actions(ui, HISTORY)
    assert rows, "History lists no actions"
    assert HISTORY in ui.titles(), "S119: the window was not opened"
    ids = [str(r["id"]) for r in rows]
    assert all(ID_PATTERN.match(i) for i in ids), ids
    assert len(ids) == len(set(ids))
    ui.close(HISTORY)
    ui.wait_for(HISTORY, gone=True)


def test_a_destructive_action_asks_then_runs_with_confirm(
    program: Program, ui: Ui
) -> None:
    # History's Clear History asks a question (08 S12b). Its id is found at
    # run time: the destructive, enabled action whose id says clear.
    ui.call("option.set", key="global/general/check-for-updates", value=True)
    ui.call("option.set", key="global/general/check-for-updates", value=False)
    rows = actions(ui, HISTORY)
    clear = [
        r
        for r in rows
        if r["destructive"] and "clear" in str(r["id"]).lower() and r["enabled"]
    ]
    assert clear, [(r["id"], r["destructive"], r["enabled"]) for r in rows]
    action = str(clear[0]["id"])
    assert not any(u in action.lower() for u in UNSAFE), action
    # Without confirm: the same question a click opens, and it is a message.
    asked = ui.call("action.run", window=HISTORY, action=action)
    assert asked["ran"] is True and asked.get("asked"), asked
    deadline = time.monotonic() + WAIT_S
    kinds: list[str] = []
    while time.monotonic() < deadline:
        kinds = [str(p.get("popupKind")) for p in ui.popups()]
        if "message" in kinds:
            break
        time.sleep(POLL_S)
    assert "message" in kinds, kinds
    # Answer No through the box's own action (S123), nothing is cleared.
    no = ui.call("action.run", window=HISTORY, action="message.cancel")
    assert no["ran"] is True, no
    assert "message" not in [p.get("popupKind") for p in ui.popups()]
    # With confirm: true the question is answered Yes and the log says so.
    mark = int(ui.call("log.mark", text="action-list")["mark"])
    done = ui.call("action.run", window=HISTORY, action=action, confirm=True)
    assert done["ran"] is True and not done.get("asked"), done
    lines = ui.call("log.since", after=mark, contains="confirm: true")["lines"]
    assert any("answered Yes" in str(line) for line in lines), lines
    ui.close(HISTORY)
    ui.wait_for(HISTORY, gone=True)


def test_confirm_on_an_action_that_does_not_ask_is_bad_args(
    program: Program, ui: Ui
) -> None:
    main = ch.main_title(program)
    err = refused(ui, "action.run", window=main, action="tools.options", confirm=True)
    assert err.code == "bad_args", err.code


def test_a_row_action_takes_the_row(program: Program, ui: Ui) -> None:
    # S124: an action that declares a `row` argument refuses a name that
    # matches nothing with not_found. Found at run time in the Library.
    rows = actions(ui, "Device Library")
    with_row = [r for r in rows if any(a["name"] == "row" for a in r.get("args", []))]
    assert with_row, [r["id"] for r in rows]
    action = str(with_row[0]["id"])
    err = refused(
        ui,
        "action.run",
        window="Device Library",
        action=action,
        args={"row": "No such device row"},
    )
    assert err.code in ("not_found", "bad_args"), err.code
    err = refused(ui, "action.run", window="Device Library", action=action)
    assert err.code == "bad_args", err.code  # the required row is missing
    ui.close("Device Library")
    ui.wait_for("Device Library", gone=True)


def test_window_read_rows_carry_the_action_and_exempt(program: Program, ui: Ui) -> None:
    # S127 (2): an acting row gives `action`, an id in the window's list.
    main = ch.main_title(program)
    listed = by_id(actions(ui, main))
    items: list[Item] = ui.call("window.read", window=main, details=True)["items"]
    with_action = [i for i in items if i.get("action")]
    assert with_action, "no row of the main window gives an `action`"
    unknown = [i["action"] for i in with_action if i["action"] not in listed]
    assert not unknown, unknown
    for i in items:
        if "exempt" in i:
            assert i["exempt"] is True, i


def test_popups_carry_their_kind(program: Program, ui: Ui) -> None:
    # S117: every popup row names its kind.
    main = ch.main_title(program)
    ui.call("action.run", window=main, action="tools.options")
    ui.wait_for(OPTIONS)
    for p in ui.call("window.list"):
        if p.get("popup"):
            assert p.get("popupKind") in (
                "message",
                "menu",
                "tooltip",
                "list",
                "palette",
                "popup",
            ), p
    for p in ui.popups():
        assert "popupKind" in p, p
    ui.close(OPTIONS)
    ui.wait_for(OPTIONS, gone=True)


def test_a_named_item_with_no_text_is_listed(program: Program, ui: Ui) -> None:
    # S115: an item with an objectName is a row whether or not it shows text.
    # Home's empty area (`homeEmptyArea`) is named and has no text; no window
    # of this empty test home has a named empty text label (the vJoy Viewer's
    # mode badge shows only with vJoy devices), so the guard on named empty
    # texts stays with `rs:ui::window_plumbing` and this checks the live row.
    main = ch.main_title(program)
    items = ui.read(main)
    empty = [i for i in items if i.get("name") == "homeEmptyArea"]
    assert empty, "the named item with no text is not listed"
    assert empty[0].get("text") == "", empty[0]
