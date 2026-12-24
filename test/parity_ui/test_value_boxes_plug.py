# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Value boxes of the action editors are reachable by name (13 S129; to-do
216, group plug). A control that holds a value (text box, drop-down, number
box, slider) has an objectName unique in its window, so `window.set` and
`window.type` reach it without a click.

Each test opens one action's editor from Device Bindings the way a person does
(card, row, the action's line) and sets its boxes by their new names. Every
test fails on a program whose editors name no value box (the item is not
found) and passes on one that does.
"""

from __future__ import annotations

import re
from pathlib import Path

from behaviour.harness import Program  # pyright: ignore[reportMissingImports]

from . import card_helpers as ch
from . import wtools
from .harness import Item, Ui, named
from .test_edit_unplugged import (  # noqa: F401
    base,
    make_stick,
    wait_until,
)

PROFILES = Path(__file__).resolve().parents[1] / "behaviour" / "profiles"
RIG_STICK = "7e570001-0001-7e57-7e57-000000000001"


def open_editor(
    program: Program, ui: Ui, profile: str, kind: str, number: int, line: str
) -> str:
    """Loads a behaviour profile onto a stick, opens its Device Bindings, picks
    the row of `kind` `number`, opens it in the Binding Flow Editor and opens the
    settings editor of its box named `line`; returns the Binding Flow Editor's
    title (the editor is shown in it, not in the main window).

    Fails today: the pane's click path is gone with the tree editor, and
    `bindings.row.editInFlow` and `flowEditor.box.edit` do not exist yet."""
    stick = make_stick(
        program,
        f"Off Box {profile[:-4]}",
        axes=2,
        buttons=8,
        ticked={"axes": [1], "buttons": [1, 2, 3, 4, 5, 6, 7]},
    )
    text = (PROFILES / profile).read_text(encoding="utf-8")
    path = program.home / "profiles" / "v216.xml"
    path.parent.mkdir(exist_ok=True)
    if program.call("state").get("unsaved"):
        program.call("profile.save")
    path.write_text(text.replace(RIG_STICK, stick.id), encoding="utf-8")
    program.call("profile.load", path=str(path))
    program.call("command.run", id="view.home")
    main = ch.main_title(program)
    card = ch.wait_card(ui, program, stick.name)
    wtools.click(ui, main, wtools.centre(card), count=2)
    word = r"X Axis" if kind == "axis" else rf"Button {number}$"
    items = wtools.wait(
        ui,
        main,
        lambda r: any(
            i["name"] == "rowName" and re.search(word, str(i["text"])) for i in r
        ),
        f"the row of {kind} {number}",
        timeout_s=6.0,
    )
    row = next(
        i for i in items if i["name"] == "rowName" and re.search(word, str(i["text"]))
    )
    # 16 S54, S163, 13 S167, S174: a row opens nothing in the page; Edit in Flow
    # Editor opens the one Binding Flow Editor window at the row's control, and
    # the box's settings editor opens from there (`flowEditor.box.edit`),
    # declaring its actions under that window.
    ui.act(main, "bindings.select", row=str(row["text"]))
    ui.act(main, "bindings.row.editInFlow", row=str(row["text"]))
    editor = next_title(ui, "Binding Flow Editor")
    start = next(
        b
        for b in program.call(
            "bindings.list", device=stick.id, input={"type": kind, "id": number}
        )["bindings"]
    )
    box = next(
        x
        for x in program.call("bindings.get", id=start["id"])["boxes"]
        if x["name"] == line
    )
    ui.act(editor, "flowEditor.box.edit", box=box["id"])
    return editor


def next_title(ui: Ui, part: str) -> str:
    """The title of the shown window that contains `part`, waiting for it."""
    found: list[str] = []

    def shown() -> bool:
        found[:] = [t for t in ui.shown_titles() if part in t]
        return bool(found)

    wait_until(f"a window titled '{part}'", shown)
    return found[0]


def has(ui: Ui, main: str, name: str) -> Item:
    """The shown item with this objectName; fails when none is."""
    found = named(wtools.read(ui, main), name)
    assert found is not None, f"{name} is not in the editor"
    return found


def leave(program: Program, ui: Ui, editor: str) -> None:
    """Discards the open box settings, so the editor closes without asking","    Save or Discard (05 S26), then goes home."""
    ui.act(editor, "flowEditor.box.cancel")
    program.call("command.run", id="view.home")


def test_float_boxes_are_reachable_by_their_name(
    program: Program,
    ui: Ui,
    base: None,  # noqa: F811
) -> None:
    # A float box's inner box goes by its name plus "Field".
    main = open_editor(program, ui, "tempo.xml", "button", 1, "Tempo")
    wait_until("tempo box", lambda: named(wtools.read(ui, main), "tempoThresholdField"))
    assert float(wtools.set_value(ui, main, "tempoThresholdField", 0.25)) == 0.25
    leave(program, ui, main)
    main = open_editor(program, ui, "chain.xml", "button", 1, "Chain")
    wait_until("chain box", lambda: named(wtools.read(ui, main), "chainTimeoutField"))
    assert float(wtools.set_value(ui, main, "chainTimeoutField", 5)) == 5.0
    leave(program, ui, main)


def test_description_text_box_takes_typing(
    program: Program,
    ui: Ui,
    base: None,  # noqa: F811
) -> None:
    main = open_editor(
        program, ui, "amore_description_reference.xml", "button", 4, "Description"
    )
    wait_until(
        "description box", lambda: named(wtools.read(ui, main), "descriptionText")
    )
    ui.type(main, "descriptionText", "typed by name")
    wait_until(
        "the text to show",
        lambda: (
            "typed by name" in str(has(ui, main, "descriptionText").get("text", ""))
        ),
    )
    leave(program, ui, main)


def test_axis_sensitivity_slider_and_number_box(
    program: Program,
    ui: Ui,
    base: None,  # noqa: F811
) -> None:
    main = open_editor(
        program, ui, "avjoy_axis_sensitivity.xml", "axis", 1, "Axis Sensitivity"
    )
    wait_until(
        "slider", lambda: named(wtools.read(ui, main), "axisSensitivityCurvatureSlider")
    )
    assert wtools.set_value(ui, main, "axisSensitivityCurvatureSlider", 40) == 40
    assert wtools.set_value(ui, main, "axisSensitivityCurvature", 25) == 25
    assert wtools.set_value(ui, main, "axisSensitivityRange", 80) == 80
    leave(program, ui, main)


def test_change_mode_drop_down_by_text_and_index(
    program: Program,
    ui: Ui,
    base: None,  # noqa: F811
) -> None:
    main = open_editor(
        program, ui, "aother_change_mode.xml", "button", 1, "Change Mode"
    )
    wait_until("drop-down", lambda: named(wtools.read(ui, main), "changeModeType"))
    assert wtools.set_value(ui, main, "changeModeType", "Cycle") == "Cycle"
    assert wtools.set_value(ui, main, "changeModeType", 0) == "Switch"
    leave(program, ui, main)


def test_macro_repeat_drop_down_and_count_box(
    program: Program,
    ui: Ui,
    base: None,  # noqa: F811
) -> None:
    main = open_editor(program, ui, "macro.xml", "button", 1, "Macro")
    wait_until(
        "macro drop-down", lambda: named(wtools.read(ui, main), "macroRepeatMode")
    )
    shown = False
    for index in range(4):
        wtools.set_value(ui, main, "macroRepeatMode", index)
        if named(wtools.read(ui, main), "macroRepeatCount") is not None:
            shown = True
            break
    assert shown, "no repeat mode shows the count box"
    assert wtools.set_value(ui, main, "macroRepeatCount", 3) == 3
    leave(program, ui, main)


def test_condition_drop_downs_and_a_per_condition_box(
    program: Program,
    ui: Ui,
    base: None,  # noqa: F811
) -> None:
    main = open_editor(program, ui, "condition_untimed.xml", "button", 1, "Condition")
    wait_until(
        "condition box", lambda: named(wtools.read(ui, main), "conditionNewKind")
    )
    assert wtools.set_value(ui, main, "conditionNewKind", 0)
    names = [str(i.get("name")) for i in wtools.read(ui, main)]
    assert any(
        re.fullmatch(r"condition\d+Comparator(Lower|Upper)", n) for n in names
    ) or any(n == "conditionLogicalOperator" for n in names), names
    leave(program, ui, main)


def test_map_to_mouse_boxes_in_loaders_are_named(
    program: Program,
    ui: Ui,
    base: None,  # noqa: F811
) -> None:
    main = open_editor(
        program, ui, "aother_map_to_mouse.xml", "button", 1, "Map to Mouse"
    )
    wait_until(
        "the Motion choice",
        lambda: any(i.get("text") == "Motion" for i in wtools.read(ui, main)),
    )
    ui.press(main, "Motion")
    wait_until(
        "the speed box",
        lambda: named(wtools.read(ui, main), "mapToMouseButtonMinSpeed"),
    )
    assert wtools.set_value(ui, main, "mapToMouseButtonDirection", 90) == 90
    leave(program, ui, main)
