# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The control rows on the binding pages (16 S115, S124-S126, S132, S136-S138,
S147): a click selects and nothing else, a double-click, Enter and Ctrl+E open
the Binding Flow Editor on the row's control, the row menu follows S132's order
and has no Add Action, and no row has a caret for an action tree. Each drives
the built program through the real window calls; each fails on a build whose
click still opens the action pane.

Spec: 16 S115, S124, S125, S126, S132, S136, S137, S138, S147.
"""

from __future__ import annotations

from behaviour.harness import (  # pyright: ignore[reportMissingImports]
    STICK,
    USER_SEED,
    Program,
)

from . import card_helpers as ch
from . import pack_helpers as ph
from . import wtools
from .harness import Ui
from .test_edit_unplugged import wait_until
from .test_share_devices import PROFILES

EDITOR = "Binding Flow Editor"
ROW = "X Axis"
REMOVED_IDS = (
    "bindings.action.open",
    "bindings.action.delete",
    "bindings.row.addAction",
)


def _page(program: Program, ui: Ui) -> str:
    """Loads a profile with one bound axis and shows the Test Stick's Device
    Bindings page; returns the main window's title."""
    ph.write_if_changed(
        ph.modules(program) / STICK / "module.json",
        (USER_SEED / "Gremlin Platforms" / "modules" / STICK / "module.json").read_text(
            encoding="utf-8"
        ),
    )
    path = program.home / "profiles" / "merge_axis.xml"
    path.parent.mkdir(exist_ok=True)
    source = (PROFILES / "merge_axis.xml").read_text(encoding="utf-8-sig")
    path.write_text(source, encoding="utf-8")
    if program.call("state").get("unsaved"):
        program.call("profile.save")
    program.call("profile.load", path=str(path))
    program.call("command.run", id="view.home")
    main = ch.main_title(program)
    ch.wait_card(ui, program, STICK)
    ui.act(main, "home.card.open", row=STICK)
    wtools.wait(
        ui, main, lambda r: any(i["text"] == ROW for i in r), "the X Axis row"
    )
    return main


def _editor_titles(ui: Ui) -> list[str]:
    return [t for t in ui.shown_titles() if EDITOR in t]


def _wait_editor(ui: Ui) -> str:
    """Waits until a Binding Flow Editor window is listed (its title is the
    program's, then the editor's name, then the file's); answers its title."""
    wait_until("the Binding Flow Editor", lambda: bool(_editor_titles(ui)))
    return _editor_titles(ui)[0]


def _close_editors(ui: Ui) -> None:
    for title in _editor_titles(ui):
        ui.close(title)


def test_a_click_selects_and_nothing_opens(program: Program, ui: Ui) -> None:
    # S124, S125: fails today, a click opens the action pane.
    main = _page(program, ui)
    before = set(ui.titles())
    wtools.click(ui, main, ROW)
    ui.idle()
    assert set(ui.titles()) == before
    assert not _editor_titles(ui)
    listed = {a["id"] for a in ui.actions(main)}
    assert not listed & set(REMOVED_IDS), listed & set(REMOVED_IDS)
    assert not [i for i in ui.read(main) if i["name"] == "actionPane"]


def test_no_parent_row_has_a_caret(program: Program, ui: Ui) -> None:
    # S124: fails today, the bound X Axis row has the arrow (a text of ▸ or ▾)
    # that unfolds its actions. The page has no group and no feedback row.
    main = _page(program, ui)
    items = wtools.read(ui, main)
    assert ROW in {str(i["text"]) for i in items}
    # Only a PARENT row's arrow is meant: a group row (Ungrouped) keeps the arrow
    # that folds its group (16 S123). A caret sits on its row's own line, so the
    # carets on the line of a row that is not a group row are the ones to find.
    groups = {"Ungrouped"}
    parents = [
        i for i in items
        if i["name"] == "rowName" and str(i["text"]) not in groups
    ]
    assert parents, "no parent row is shown"
    arrows = [
        i for i in items
        if str(i.get("text", "")) in ("▸", "▾")
        and i.get("visible", True)
        and any(p["y"] <= i["y"] + i["height"] // 2 <= p["y"] + p["height"]
                for p in parents)
    ]
    assert not arrows, arrows


def test_double_click_opens_the_editor_at_the_control(program: Program, ui: Ui) -> None:
    # S115, S136: fails today, a double-click does nothing.
    main = _page(program, ui)
    wtools.click(ui, main, ROW, count=2)
    _wait_editor(ui)
    _close_editors(ui)


def test_enter_and_ctrl_e_open_the_editor(program: Program, ui: Ui) -> None:
    # S115, S136, S138.
    main = _page(program, ui)
    wtools.click(ui, main, ROW)
    wtools.key(ui, main, "enter")
    _wait_editor(ui)
    _close_editors(ui)
    wtools.click(ui, main, ROW)
    wtools.key(ui, main, "ctrl+e")
    _wait_editor(ui)
    _close_editors(ui)


def test_the_row_menu_follows_s132(program: Program, ui: Ui) -> None:
    # S132, S134: fails today, the menu starts with Add Action.
    main = _page(program, ui)
    wtools.click(ui, main, ROW)
    wtools.click(ui, main, ROW, button="right")
    texts = wtools.wait_popup(ui, main, "Edit in Flow Editor")
    # X Axis has no name of its own, so Clear Name is not enabled (05 S132) and the
    # popup leaves an unavailable row out (menu_model.js); the model's own order, with
    # Clear Name, is the unit test test_control_menu.py's.
    want = ["Edit in Flow Editor", "Insert", "Rename", "History", "Find uses…"]
    at = [texts.index(w) for w in want]
    assert at == sorted(at), texts
    assert "Add Action" not in texts


def test_running_opens_for_looking(program: Program, ui: Ui) -> None:
    # S147: fails today, the locked row menu holds nothing for a row.
    main = _page(program, ui)
    program.call("run.start")
    try:
        wtools.click(ui, main, ROW, button="right")
        texts = wtools.wait_popup(ui, main, "Edit in Flow Editor")
        assert "Insert" not in texts
        assert "Rename" not in texts
    finally:
        program.call("run.stop")

