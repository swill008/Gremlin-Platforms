# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The ten container forms hold only their own settings (Spec: 16 S23, S129, S130,
S131; 05 S191, S192, S49), read from the source, no Qt.

Condition, Tempo, Double Tap, Split Axis, Axis Delta, Dual Axis Deadzone, Merge Axis,
Chain, Smart Toggle and Hat as Buttons used to hold lists of child actions; their
branches are now the box's connection points, connected on the chart, and each form
says so in one line. A form opened in the Binding Flow Editor's dialog has only its
own ids to go by (no host item named `_root`).
"""

from __future__ import annotations

import pathlib
import re

_ROOT = pathlib.Path(__file__).resolve().parents[2]
_FORMS = _ROOT / "action_plugins"

_TEN = {
    "condition/ConditionAction.qml": "True and False are this box's two connection points",
    "tempo/TempoAction.qml": "Short press and Long press are this box's two connection points",
    "double_tap/DoubleTapAction.qml": "Single tap and Double tap are this box's two connection points",
    "split_axis/SplitAxisAction.qml": "Lower and Upper are this box's two connection points",
    "axis_delta/AxisDeltaAction.qml": "Positive and Negative are this box's two connection points",
    "dual_axis_deadzone/DualAxisDeadzoneAction.qml": "First and Second are this box's two connection points",
    "merge_axis/MergeAxisAction.qml": "This box has one connection point, for the merged axis",
    "chain/ChainAction.qml": "Each step is one of this box's connection points",
    "smart_toggle/SmartToggleAction.qml": "This box has one connection point",
    "hat_buttons/HatButtonsAction.qml": "Each direction is one of this box's connection points",
}


def _code(path: pathlib.Path) -> str:
    """The file's code with // comments taken out (a word in a comment is no use)."""
    text = path.read_text(encoding="utf-8-sig")
    return "\n".join(re.sub(r"(?<!:)//.*$", "", ln) for ln in text.splitlines())


def _forms() -> list[pathlib.Path]:
    return sorted(_FORMS.glob("**/*.qml"))


def test_no_form_has_a_child_list() -> None:
    banned = re.compile(
        r"\b(ActionNode|ActionDragDropArea|ActionSelector)\b"
        r"|\b(getActions|appendAction|dropAction)\("
    )
    found = {
        f"{p.relative_to(_ROOT).as_posix()}: {m.group(0)}"
        for p in _forms()
        for m in banned.finditer(_code(p))
    }
    assert not found, sorted(found)


def test_merge_and_dual_forms_keep_only_the_two_axes() -> None:
    banned = re.compile(
        r"mergeActionList|deadzoneActionList|newMergeAxis|newDeadzone|deadzoneListModel"
        r"|icons\.add_new|icons\.rename|[Rr]ename|Use This Axis|RecordButton"
    )
    for rel in ("merge_axis/MergeAxisAction.qml", "dual_axis_deadzone/DualAxisDeadzoneAction.qml"):
        code = _code(_FORMS / rel)
        assert not banned.findall(code), (rel, banned.findall(code))
        # First axis and Second axis are set by the press-to-pick listener.
        assert code.count("InputListener {") == 2, rel
        assert "First axis" in code and "Second axis" in code or "axis1" in code, rel


def test_the_axis_ids_stay_as_the_apis_way_to_set_an_axis() -> None:
    for kind, rel in (
        ("mergeAxis", "merge_axis/MergeAxisAction.qml"),
        ("dualAxisDeadzone", "dual_axis_deadzone/DualAxisDeadzoneAction.qml"),
    ):
        code = _code(_FORMS / rel)
        for which in ("first", "second"):
            assert f"editor.{kind}.set.axis.{which}" in code, (rel, which)
        for gone in ("add.", "rename."):
            assert f"editor.{kind}.{gone}" not in code, (rel, gone)


def test_reference_form_is_gone() -> None:
    assert not (_FORMS / "reference").exists()
    for p in _forms():
        assert "ReferenceAction" not in _code(p), p


def test_the_ten_forms_say_where_the_points_are() -> None:
    note = _code(_ROOT / "qml" / "FormPointsNote.qml")
    assert "wrapMode" in note and "Layout.fillWidth" in note
    for rel, words in _TEN.items():
        text = (_FORMS / rel).read_text(encoding="utf-8-sig")
        assert "FormPointsNote {" in _code(_FORMS / rel), rel
        assert words in text, (rel, words)
        assert "connect it on the chart." in text or "connect them on the chart." in text, rel


def test_a_form_uses_only_its_own_ids() -> None:
    # A form's root id is not always `_root` (Chain's is `_edit`, Hat Buttons' `_hat`):
    # `_root.` there resolved only through the old action node's context, which is gone.
    for p in _forms():
        if not p.name.endswith("Action.qml"):
            continue
        code = _code(p)
        if re.search(r"\b_root\.", code):
            assert re.search(r"\bid:\s*_root\b", code), p.relative_to(_ROOT).as_posix()


def test_chain_and_hat_ask_before_they_drop_connections() -> None:
    chain = _code(_FORMS / "chain/ChainAction.qml")
    assert "connectionsLostBy" in chain and "confirmThen" in chain
    assert "chainCount" not in chain and "addSequence" not in chain
    hat = _code(_FORMS / "hat_buttons/HatButtonsAction.qml")
    assert "connectionsLostBy" in hat and "actionsDroppedBy" not in hat


def test_map_to_mouse_reads_the_type_from_its_own_model() -> None:
    code = _code(_FORMS / "map_to_mouse/MapToMouseAction.qml")
    assert "inputBinding" not in code
    assert "actionBehavior" in code


def test_the_condition_has_a_mode_test_row() -> None:
    code = _code(_FORMS / "condition/ConditionAction.qml")
    assert 'roleValue: "current_mode"' in code
    assert "editor.condition.set.mode" in code
    assert "shownMode" in code and "addCondition(v, n.shownMode)" in code


def test_the_kinds_come_from_the_registry_and_forms_declare_per_window() -> None:
    kinds = _code(_ROOT / "qml" / "action_kinds.js")
    for gone in ("var kinds", "var order", "var titles", "var internal", "function kindOf"):
        assert gone not in kinds, gone
    assert 'type + "@" + token' in kinds
    assert "tokenOfItem" in kinds
    commands = _code(_ROOT / "theme" / "Gremlin" / "Menus" / "commands.js")
    assert "function tokenOfItem(" in commands and "function refused(" in commands
    ordering = _code(_ROOT / "qml" / "OptionActionSequenceOrdering.qml")
    assert "action_kinds.js" not in ordering and "ActionRegistry" in ordering
