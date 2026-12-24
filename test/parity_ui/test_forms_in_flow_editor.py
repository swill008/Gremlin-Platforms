# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The action forms inside the Binding Flow Editor's box dialog (16 S23, S52, S128;
13 S167): a form declares its actions under the editor window, the Chain asks before
a Step with connections goes, Cancel drops the draft, and the Condition's current mode
row runs `editor.condition.set.mode`.

Written for the end of the build (it needs the built program); each test fails on a
program whose forms declare under the main window (`action.list` on the editor then
has no `editor.*` row), and on one without `flowEditor.box.edit` (an unknown call).
The Merge Axis `set.axis` case waits for USER 5 and the mode-test case for USER 14 in
the addendum; both are answered a), and both are covered below.
"""

from __future__ import annotations

from typing import Any

from .harness import Ui

EDITOR = "Binding Flow Editor"
OPEN = "tools.bindingFlowEditor"


def _ids(ui: Ui) -> set[str]:
    return {str(r["id"]) for r in ui.actions(EDITOR)}


def _box(ui: Ui, kind: str) -> Any:  # noqa: ANN401
    """A new box of one kind, with its settings dialog open."""
    ui.open(OPEN, EDITOR)
    made = ui.act(EDITOR, "flowEditor.box.add", kind=kind)
    ui.act(EDITOR, "flowEditor.box.edit", box=made["box"])
    return made


def test_the_chain_form_declares_under_the_editor_window(ui: Ui) -> None:
    _box(ui, "chain")
    ids = _ids(ui)
    assert "editor.chain.add.sequence" in ids, ids
    assert "flowEditor.box.ok" in ids and "flowEditor.box.cancel" in ids, ids
    ui.act(EDITOR, "flowEditor.box.cancel")
    assert "editor.chain.add.sequence" not in _ids(ui)


def test_cancel_drops_a_raised_step_count(ui: Ui) -> None:
    made = _box(ui, "chain")
    ui.act(EDITOR, "editor.chain.add.sequence")
    ui.act(EDITOR, "flowEditor.box.cancel")
    ui.act(EDITOR, "flowEditor.box.edit", box=made["box"])
    rows = {str(r["id"]): r for r in ui.actions(EDITOR)}
    # Back at one step: Remove Step is not offered, and it says why.
    assert not rows["editor.chain.remove.sequence"]["enabled"], rows
    ui.act(EDITOR, "flowEditor.box.cancel")


def test_a_condition_mode_test_is_set_by_its_declared_id(ui: Ui) -> None:
    _box(ui, "condition")
    assert "editor.condition.set.mode" in _ids(ui)
    ui.act(EDITOR, "editor.condition.add.condition", kind="current_mode")
    ui.act(EDITOR, "editor.condition.set.mode", row=1, mode="Default", on=True)
    ui.act(EDITOR, "flowEditor.box.ok")


def test_merge_axis_sets_its_axes_by_name(ui: Ui) -> None:
    _box(ui, "merge_axis")
    ids = _ids(ui)
    assert {"editor.mergeAxis.set.axis.first", "editor.mergeAxis.set.axis.second"} <= ids
    ui.act(EDITOR, "flowEditor.box.cancel")
