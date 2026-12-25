# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""An open Binding Flow Editor, opened again, is raised and left as it was (16 S141).

A PIN: it passes on the program as it stands (29b0aca2b), on purpose, because the
behaviour is already right; it keeps it so. The window is opened, its view is narrowed
(the zoom, and Options › Switch the Map to the Control You Move on), then it is opened again the same way (the menu command
`tools.bindingFlowEditor`, no control): one window, shown, and the view unchanged.
"""

from __future__ import annotations

from .harness import Ui

EDITOR = "Binding Flow Editor"
OPEN = "tools.bindingFlowEditor"


def _follow(ui: Ui) -> bool:
    rows = {str(r["id"]): r for r in ui.actions(EDITOR)}
    return bool(rows["flowEditor.option.followSwitch"]["checked"])


def _shown(ui: Ui) -> list[str]:
    return [t for t in ui.shown_titles() if t == EDITOR]


def test_opening_an_open_editor_again_raises_it_and_changes_nothing(ui: Ui) -> None:
    ui.open(OPEN, EDITOR)
    ui.act(EDITOR, "flowEditor.zoom", percent=150)
    ui.act(EDITOR, "flowEditor.option.followSwitch", on=True)
    ui.idle()
    before = ui.read(EDITOR)
    assert _follow(ui)

    ui.open(OPEN, EDITOR)
    ui.idle()

    assert _shown(ui) == [EDITOR], ui.shown_titles()
    assert _follow(ui), "opening it again changed the view (Switch the Map went off)"
    assert ui.read(EDITOR) == before, "opening it again changed what the window shows"
    ui.act(EDITOR, "flowEditor.option.followSwitch", on=False)
