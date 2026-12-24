# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The in-place value editor's declared actions, read from the source (16 S83-S92, S324-S328,
the edit-on-the-chart contract section 4; 13 S119, S170, S175).

* `qml/flow_value_actions.js` declares the seven ids of section 4, once each, and no other.
* Every one is in `native/crates/app/tests/data/action_ids.txt` (the pinned public ids).
* The several-box menu row of the chart's box menu carries `flowEditor.boxes.edit` and is
  worded "Edit Settings of N Boxes..." (contract 2.3, question 3 a).
* The window adds the list: `WindowBindingFlowEditor.qml` concatenates
  `FlowValueActions.list(_win)` where it defines its actions.

Fails on today's code: `flow_value_actions.js` does not exist and none of the ids does.
"""

from __future__ import annotations

import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parents[2]
QML = ROOT / "qml"
IDS_FILE = ROOT / "native" / "crates" / "app" / "tests" / "data" / "action_ids.txt"

# Contract section 4: the new window actions (`flowEditor.box.ok` / `box.cancel` exist already).
VALUE_IDS = [
    "flowEditor.box.value.edit",
    "flowEditor.box.value.choices",
    "flowEditor.box.value.check",
    "flowEditor.box.value.set",
    "flowEditor.box.value.cancel",
    "flowEditor.boxes.edit",
    "flowEditor.boxes.set",
]


def _code(name: str) -> str:
    """A QML or JS file with its `//` comments cut (a comment may name an id)."""
    text = (QML / name).read_text(encoding="utf-8")
    return "\n".join(line.split("//")[0] for line in text.splitlines())


def _declared() -> list[str]:
    """The ids `flow_value_actions.js` declares: `a("box.value.edit", ...)` through the helper
    that prefixes `flowEditor.` (the pattern of `flow_actions.js`), or the full string as
    `id: "flowEditor...."` (the pattern of the Library's list)."""
    src = _code("flow_value_actions.js")
    short = ["flowEditor." + i for i in re.findall(r'\ba\("([A-Za-z.]+)"', src)]
    full = re.findall(r'\bid:\s*"(flowEditor\.[A-Za-z.]+)"', src)
    return short + full


def test_the_value_actions_are_the_section_4_ids_once_each() -> None:
    declared = _declared()
    assert len(declared) == len(set(declared)), [i for i in declared if declared.count(i) > 1]
    assert sorted(declared) == sorted(VALUE_IDS), (
        f"missing: {sorted(set(VALUE_IDS) - set(declared))}, "
        f"not in section 4: {sorted(set(declared) - set(VALUE_IDS))}"
    )


def test_every_value_id_is_pinned_in_the_action_ids_file() -> None:
    pinned = {
        line.strip()
        for line in IDS_FILE.read_text(encoding="utf-8").splitlines()
        if line.strip() and not line.startswith("#")
    }
    missing = [i for i in VALUE_IDS if i not in pinned]
    assert not missing, f"not in action_ids.txt (regenerate with write_action_ids): {missing}"


def test_a_value_id_is_declared_in_no_other_file() -> None:
    """One owner per id: `flow_actions.js` (the frame's) does not declare the value ids."""
    frame = _code("flow_actions.js")
    for short in (i.removeprefix("flowEditor.") for i in VALUE_IDS):
        assert f'a("{short}"' not in frame, f"{short} is declared in flow_actions.js too"


def test_the_window_adds_the_value_actions_to_its_list() -> None:
    window = _code("WindowBindingFlowEditor.qml")
    assert 'import "flow_value_actions.js" as FlowValueActions' in window
    assert "FlowValueActions.list(_win)" in window


def test_the_several_box_menu_row_carries_boxes_edit() -> None:
    menu = _code("FlowCanvasMenu.qml")
    # The row runs to its own options' actionId (its text may take the count with .arg(n)).
    row = re.search(
        r'MenuModel\.action\(\s*qsTr\("Edit Settings of [^"]*Boxes[^"]*"\).*?actionId:\s*"([^"]+)"',
        menu,
        re.S,
    )
    assert row, "the box menu has no 'Edit Settings of N Boxes...' row"
    assert row.group(1) == "flowEditor.boxes.edit"
    assert '_run("boxes.edit"' in row.group(0), "the row runs the declared action"
    # The single-box row stays for one box (16 S83).
    assert 'actionId: "flowEditor.box.edit"' in menu
