# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""A device that isn't plugged in can be edited (03 S46, S88, S96, S109, S150,
S151; D-OFFLINE-EDIT), through the program's own window calls: its card's menu,
Device Bindings, Module Setup (with and without the stored controls),
Sensitivity, the Device Mapping Editor and the Device Library's Copy and Undo.

The sticks here are test-mode sticks whose Windows id is known before they are
plugged in: the next `test.plug` makes the stick with the next number, so a
folder written for that id is "a device seen before, not plugged in now".
`test.plug` with that id plugs the same stick in, also after `test.unplug`.
"""

from __future__ import annotations

import copy
import json
import re
import shutil
import time
import xml.etree.ElementTree as ElementTree
from collections.abc import Callable, Iterator
from dataclasses import dataclass
from pathlib import Path
from typing import Any

import pytest
from behaviour.harness import Program  # pyright: ignore[reportMissingImports]

from . import card_helpers as ch
from . import pack_helpers as ph
from . import window_tools as wt
from . import wtools
from .harness import POLL_S, WAIT_S, Item, Ui, named, texts
from .test_library_copy_undo_names import (
    LIBRARY,
    _inputs,
    _open_copy,
    _open_profile,
    _save_as,
    _says,
)

SETUP = "Input Module Setup"
NOTE = (
    "This device isn't connected. You can edit it, and your changes will "
    "take effect when it's reconnected."
)
FULL_LIST = "Connect this device to view its full controls."
TALL = (1000, 2400)
BLANK_IN_SETUP = [200, 60]  # the explaining text under the title


@dataclass
class Stick:
    name: str
    id: str
    folder: Path
    axes: int
    buttons: int
    hats: int

    def module(self) -> dict[str, Any]:
        return ch.doc(self.folder / "module.json")

    def device(self) -> dict[str, Any]:
        return ch.doc(self.folder / "device.json")


def _guid_text(number: int) -> str:
    """The id of the fake stick with this number (as the program makes it)."""
    return (
        f"7e57{number:04x}-{number & 0xFFFF:04x}-7e57-7e57-"
        f"0000000000{number & 0xFF:02x}"
    )


def _next_id(program: Program) -> str:
    """The id the next `test.plug` makes: a stick plugged and unplugged again
    shows the number in use, the next one is that plus one."""
    probe = program.call("test.plug", name="Probe Stick", axes=1, buttons=1, hats=0)
    program.call("test.unplug", device=probe["device"])
    return _guid_text(int(str(probe["device"])[4:8], 16) + 1)


def make_stick(
    program: Program,
    name: str,
    *,
    axes: int = 2,
    buttons: int = 4,
    hats: int = 0,
    ticked: dict[str, list[int]] | None = None,
    controls: bool = True,
) -> Stick:
    """A device folder for a stick that isn't plugged in yet: its module file
    claims `ticked` (default: axis 1, buttons 1 and 2), its device.json holds
    the stored numbers of controls unless `controls` is false."""
    stick_id = _next_id(program)
    folder = ph.modules(program) / name
    folder.mkdir(parents=True, exist_ok=True)
    claim = {"axes": [1], "buttons": [1, 2], "hats": [], "keys": [], "friendly": {}}
    claim.update(ticked or {})
    (folder / "module.json").write_text(
        json.dumps(
            {
                "kind": "control.hardware",
                "device": name,
                "direction": "source",
                "boundGuidLocal": "{" + stick_id.upper() + "}",
                "claim": claim,
                "nodes": [],
            },
            indent=2,
        ),
        encoding="utf-8",
    )
    ident: dict[str, Any] = {"format": 1, "id": ph.device_hex(stick_id), "name": name}
    if controls:
        ident["controls"] = {
            "buttons": buttons,
            "axes": axes,
            "hats": hats,
            "axisIds": list(range(1, axes + 1)),
        }
    (folder / "device.json").write_text(json.dumps(ident), encoding="utf-8")
    return Stick(name, stick_id, folder, axes, buttons, hats)


def replug(program: Program, stick: Stick) -> None:
    """Plugs the stick in, for the first time or again: the folder's own id."""
    answer = program.call(
        "test.plug", name=stick.name, axes=stick.axes, buttons=stick.buttons,
        hats=stick.hats, device=stick.id,
    )  # fmt: skip
    assert str(answer["device"]).lower() == stick.id, answer


def wait_until(
    what: str, ready: Callable[[], object], timeout_s: float = WAIT_S
) -> None:
    deadline = time.monotonic() + timeout_s
    while not ready():
        assert time.monotonic() < deadline, f"Waited for {what}"
        time.sleep(POLL_S)


@pytest.fixture
def base(program: Program, ui: Ui) -> Iterator[None]:
    before = set(ph.folders(program))
    ph.restore_seed(program, before)
    # The cards of the sticks plugged in so far push a new card below the window's edge.
    program.call("command.run", id="view.home")
    wtools.resize(ui, ch.main_title(program), *TALL)
    yield
    ui.close_all()
    for device in program.call("devices"):
        if str(device["name"]).startswith("Off ") and device["plugged_in"]:
            program.call("test.unplug", device=device["guid"])
    ph.restore_seed(program, before)
    wtools.resize(ui, ch.main_title(program), 800, 800)


def wire_profile(program: Program, stick: Stick, buttons: list[int]) -> Path:
    return ph.load_profile(
        program, [(n, "Default", "vjoy", n, stick.id) for n in buttons]
    )


def card_to_show(ui: Ui, program: Program, stick: Stick) -> None:
    """Waits until Home has the stick's card."""
    program.call("command.run", id="view.home")
    ch.wait_card(ui, program, stick.name)


def stick_inputs(program: Program, path: Path, stick: Stick) -> list[int]:
    """The button numbers the saved profile holds under the stick's id."""
    program.call("profile.save")
    found = [
        int(row.findtext("input-id") or 0)
        for row in ElementTree.parse(path).getroot().iter("input")
        if (row.findtext("device-id") or "").lower() == stick.id
        and row.findtext("input-type") == "button"
    ]
    return sorted(found)


def saved_text(program: Program, path: Path) -> str:
    program.call("profile.save")
    return path.read_text(encoding="utf-8")


def has_note(items: list[Item]) -> bool:
    return named(items, "notConnectedNote") is not None


def card_menu(ui: Ui, program: Program, name: str) -> dict[str, bool]:
    """Every entry of the card's menu (its submenus opened) -> not greyed. A
    greyed entry is drawn in another colour than Hide Card, which never is."""
    ch.open_menu(ui, program, name)
    found: dict[str, bool] = {}
    for sub in ("Module", "View", "Cards", "Device"):
        ch.open_submenu(ui, program, sub)
        rows = [
            r
            for r in wtools.read(ui, ch.main_title(program))
            if r.get("popup") and r["kind"] == "text" and r.get("text")
        ]
        usual = next(r["color"] for r in rows if r["text"] == "Hide Card")
        for row in rows:
            if str(row["text"])[:1] not in "▸▾":
                found[str(row["text"])] = row["color"] == usual
    return found


def close_menu(ui: Ui, program: Program) -> None:
    wtools.key(ui, ch.main_title(program), "Esc")
    wait_until("the menu to close", lambda: not ch.popup(ui, program))


def open_bindings(ui: Ui, program: Program, stick: Stick) -> list[Item]:
    card = ch.wait_card(ui, program, stick.name)
    wtools.click(ui, ch.main_title(program), wtools.centre(card), count=2)
    return wtools.wait(
        ui,
        ch.main_title(program),
        lambda r: has_note(r) and bool(wtools.named_all(r, "rowName")),
        "Device Bindings with its note",
    )


def open_setup(ui: Ui, program: Program, stick: Stick) -> list[Item]:
    ch.open_menu(ui, program, stick.name)
    ch.choose(ui, program, "Module Setup…", "Module")
    return wtools.wait(
        ui,
        SETUP,
        lambda r: bool(setup_boxes(r)),
        "Module Setup's rows",
    )


def setup_boxes(items: list[Item]) -> list[Item]:
    """The name boxes of Module Setup's rows, top to bottom."""
    return sorted((i for i in items if i["kind"] == "field"), key=lambda i: i["y"])


def setup_rows(items: list[Item]) -> dict[str, tuple[Item, Item]]:
    """Module Setup's rows by their label -> (checkbox, name box)."""
    boxes = setup_boxes(items)
    rows: dict[str, tuple[Item, Item]] = {}
    for box in boxes:
        same = [i for i in items if abs(i["y"] - box["y"]) < 20 and i["x"] < box["x"]]
        tick = next(i for i in same if i["kind"] == "check")
        label = next(i for i in same if i["kind"] == "text" and i.get("text"))
        rows[str(label["text"])] = (tick, box)
    return rows


def label_of(rows: dict[str, tuple[Item, Item]], word: str) -> str:
    found = [label for label in rows if label.lower().replace(" ", "") == word]
    assert found, f"no row {word!r} in {list(rows)}"
    return found[0]


def assert_rest_kept(stick: Stick, before: dict[str, Any]) -> None:
    """A save fills in values the file didn't have; what it had stays."""
    now = stick.module()
    for key in before.keys() - {"claim"}:
        assert now[key] == before[key], key


def save_module(ui: Ui) -> None:
    """Save Module by its action, once the action is enabled."""
    wait_until(
        "Save Module to be enabled",
        lambda: any(
            a["id"] == "moduleSetup.save" and a["enabled"] for a in ui.actions(SETUP)
        ),
    )
    ui.act(SETUP, "moduleSetup.save")


def click_row(ui: Ui, item: Item) -> None:
    wtools.click(ui, SETUP, wtools.centre(item))


def checked(ui: Ui, word: str) -> bool:
    rows = setup_rows(wtools.read(ui, SETUP))
    return bool(rows[label_of(rows, word)][0]["checked"])


# 1. The card's menu --------------------------------------------------------------


def test_the_card_of_an_unplugged_stick_greys_only_what_needs_the_stick(
    program: Program, ui: Ui, base: None
) -> None:
    stick = make_stick(program, "Off Menu Stick")
    wire_profile(program, stick, [1, 2])
    card_to_show(ui, program, stick)
    assert "Not connected" in ch.card_texts(ui, program, stick.name)
    menu = card_menu(ui, program, stick.name)
    enabled = (
        "Open Device Bindings", "Device Mapping Editor", "Module Setup…",
        "Sensitivity…", "Auto Mapping Tool", "Search this device", "Export Device…",
        "Import Device…", "Copy Setup to Another Stick…", "Change vJoy Output…",
    )  # fmt: skip
    greyed = ("Calibration", "vJoy Viewer", "Device Information",
              "Swap with Another Stick…")  # fmt: skip
    for entry in enabled:
        assert menu.get(entry) is True, (entry, menu)
    for entry in greyed:
        assert menu.get(entry) is False, (entry, menu)
    close_menu(ui, program)


def test_a_double_click_on_the_card_opens_device_bindings(
    program: Program, ui: Ui, base: None
) -> None:
    stick = make_stick(program, "Off Double Stick")
    wire_profile(program, stick, [1, 2])
    card_to_show(ui, program, stick)
    items = open_bindings(ui, program, stick)
    assert NOTE in texts(items)
    program.call("command.run", id="view.home")


# 2. Device Bindings --------------------------------------------------------------


def test_device_bindings_edits_an_unplugged_stick_and_keeps_them_on_replug(
    program: Program, ui: Ui, base: None
) -> None:
    stick = make_stick(program, "Off Bindings Stick")
    path = wire_profile(program, stick, [1, 2])
    card_to_show(ui, program, stick)
    items = open_bindings(ui, program, stick)
    rows = wtools.named_all(items, "rowName")
    assert len(rows) >= 2, texts(items)
    assert len(wtools.named_all(items, "bindingBox")) >= 2, texts(items)
    main = ch.main_title(program)
    second = next(r for r in rows if re.search(r"\b2\b", str(r["text"])))
    ui.act(main, "bindings.row.deleteActions", confirm=True, row=str(second["text"]))
    wait_until("the action to go", lambda: stick_inputs(program, path, stick) == [1])
    replug(program, stick)
    items = wtools.wait(
        ui, main, lambda r: not has_note(r), "the note to go after the replug"
    )
    assert len(wtools.named_all(items, "rowName")) >= 2, texts(items)
    assert stick_inputs(program, path, stick) == [1]
    program.call("command.run", id="view.home")


# 3. Module Setup -----------------------------------------------------------------


def test_module_setup_saves_one_change_in_an_unplugged_stick(
    program: Program, ui: Ui, base: None
) -> None:
    stick = make_stick(program, "Off Setup Stick")
    wire_profile(program, stick, [1, 2])
    card_to_show(ui, program, stick)
    before = stick.module()
    ident = stick.device()
    items = open_setup(ui, program, stick)
    assert NOTE in texts(items) and has_note(items)
    rows = setup_rows(items)
    assert len(rows) == 6, list(rows)  # 2 axes and 4 buttons, selected or not
    assert not rows[label_of(rows, "button3")][0]["checked"]
    click_row(ui, rows[label_of(rows, "button2")][0])
    wtools.click(ui, SETUP, wtools.centre(rows[label_of(rows, "button1")][1]))
    wt.typed(ui, SETUP, "Fire")
    wtools.click(ui, SETUP, BLANK_IN_SETUP)
    wait_until("the unticked row", lambda: not checked(ui, "button2"))
    save_module(ui)
    wait_until("Module Setup to close", lambda: SETUP not in ui.titles())
    claim = copy.deepcopy(before["claim"])
    claim["buttons"] = [1]
    claim["friendly"] = {"button:1": "Fire"}
    wait_until("the module file", lambda: stick.module()["claim"] == claim)
    assert_rest_kept(stick, before)
    assert stick.device() == ident, "device.json must stay as it was"


def test_an_unsaved_edit_stays_when_the_stick_is_plugged_in(
    program: Program, ui: Ui, base: None
) -> None:
    stick = make_stick(program, "Off Edit Stick")
    wire_profile(program, stick, [1, 2])
    card_to_show(ui, program, stick)
    before = stick.module()
    items = open_setup(ui, program, stick)
    rows = setup_rows(items)
    click_row(ui, rows[label_of(rows, "button1")][0])
    wait_until("the untick", lambda: not checked(ui, "button1"))
    replug(program, stick)
    items = wtools.wait(
        ui, SETUP, lambda r: not has_note(r), "the note to go after the replug"
    )
    assert not checked(ui, "button1"), "the unsaved untick is gone"
    assert len(setup_rows(items)) == 6
    assert FULL_LIST not in texts(items)
    assert stick.module() == before, "nothing was saved"
    ui.act(SETUP, "moduleSetup.cancel")
    wtools.wait(
        ui, SETUP, lambda r: any(i.get("text") == "Discard" for i in r), "the question"
    )
    ui.press(SETUP, "Discard")
    wait_until("Module Setup to close", lambda: SETUP not in ui.shown_titles())


# 4. Module Setup without the stored controls ------------------------------------


def test_module_setup_lists_only_the_ticked_rows_when_no_controls_are_stored(
    program: Program, ui: Ui, base: None
) -> None:
    stick = make_stick(program, "Off Short Stick", controls=False)
    wire_profile(program, stick, [1, 2])
    card_to_show(ui, program, stick)
    before = stick.module()
    items = open_setup(ui, program, stick)
    assert FULL_LIST in texts(items)
    rows = setup_rows(items)
    assert len(rows) == 3, list(rows)  # axis 1, buttons 1 and 2
    assert all(tick["checked"] for tick, _box in rows.values())
    wtools.click(ui, SETUP, wtools.centre(rows[label_of(rows, "button2")][1]))
    wt.typed(ui, SETUP, "Alt")
    wtools.click(ui, SETUP, BLANK_IN_SETUP)
    save_module(ui)
    wait_until("Module Setup to close", lambda: SETUP not in ui.titles())
    claim = copy.deepcopy(before["claim"])
    claim["friendly"] = {"button:2": "Alt"}
    wait_until("the module file", lambda: stick.module()["claim"] == claim)
    assert_rest_kept(stick, before)


# 5. Sensitivity ------------------------------------------------------------------


def test_sensitivity_from_the_card_edits_an_unplugged_stick(
    program: Program, ui: Ui, base: None
) -> None:
    stick = make_stick(program, "Off Axis Stick", ticked={"axes": [1, 2]})
    wire_profile(program, stick, [1])
    card_to_show(ui, program, stick)
    ch.open_menu(ui, program, stick.name)
    ch.choose(ui, program, "Sensitivity…", "Module")
    title = f"Sensitivity — {stick.name}"
    items = wtools.wait(
        ui, title,
        lambda r: any(str(i["name"]).startswith("sensitivityAxis_") for i in r),
        "the axes",
    )  # fmt: skip
    axes = [i for i in items if str(i["name"]).startswith("sensitivityAxis_")]
    assert len(axes) == stick.axes, texts(items)
    assert has_note(items)
    wtools.click(ui, title, str(axes[0]["name"]))
    wtools.set_value(ui, title, "sensitivity_CurvatureBox", 40)
    ui.act(title, "sensitivity.save")
    path = program.home / "profiles" / "pack.xml"
    wait_until(
        "the change in the saved profile",
        lambda: "<name>curvature</name>" in saved_text(program, path),
    )
    assert stick.id in saved_text(program, path).lower()
    # Plugged in while the window is open: the line goes, the axes stay.
    program.call("command.run", id="view.home")
    ch.open_menu(ui, program, stick.name)
    ch.choose(ui, program, "Sensitivity…", "Module")
    wtools.wait(ui, title, has_note, "the note")
    replug(program, stick)
    items = wtools.wait(ui, title, lambda r: not has_note(r), "the note to go")
    assert any(str(i["name"]).startswith("sensitivityAxis_") for i in items)
    ui.act(title, "sensitivity.cancel")


# 6. Device Mapping Editor ---------------------------------------------------------


def test_device_mapping_editor_opens_on_an_unplugged_stick(
    program: Program, ui: Ui, base: None
) -> None:
    stick = make_stick(program, "Off Map Stick")
    wire_profile(program, stick, [1, 2])
    card_to_show(ui, program, stick)
    ch.open_menu(ui, program, stick.name)
    ch.choose(ui, program, "Device Mapping Editor")
    wait_until(
        "the Device Mapping Editor",
        lambda: any(t.startswith("Device Mapping Editor") for t in ui.titles()),
    )
    title = next(t for t in ui.titles() if t.startswith("Device Mapping Editor"))
    items = wtools.wait(ui, title, has_note, "the note")
    shown = texts(items)
    assert not any("plug in" in t.lower() for t in shown), shown  # no cover
    assert stick.name in title, title


def test_a_twins_map_is_saved_in_its_own_folder(
    program: Program, ui: Ui, base: None
) -> None:
    """Two sticks of one name, the first plugged in: the map drawn for the one
    that isn't goes in its own folder, and its checkboxes stay as they were."""
    here = make_stick(program, "Off Twin Stick")
    replug(program, here)
    away = make_stick(program, "Off Twin Stick (2)", ticked={"buttons": [3]})
    old = away.module() | {"device": here.name}  # the driver's plain name
    (away.folder / "module.json").write_text(json.dumps(old), encoding="utf-8")
    wire_profile(program, away, [3])
    card_to_show(ui, program, away)
    other = here.module()
    ch.open_menu(ui, program, away.name)
    ch.choose(ui, program, "Device Mapping Editor")
    title = f"Device Mapping Editor — {away.name}"
    wait_until("the Device Mapping Editor", lambda: title in ui.titles())
    wtools.wait(ui, title, has_note, "the note")
    place_chip(ui, title, "Button 3")
    wtools.key(ui, title, "Ctrl+S")
    wait_until("the chip in the file", lambda: len(away.module()["nodes"]) == 1)
    assert away.module()["claim"] == old["claim"]
    assert here.module() == other, "the connected stick's file was changed"


def place_chip(ui: Ui, title: str, text: str) -> None:
    """Edit Mapping, then the chip dragged from the list onto the page."""
    wtools.click(ui, title, "dmeViewOnlyEdit")
    items = wtools.wait(
        ui,
        title,
        # The list slides in from the left.
        lambda r: (
            any(i.get("text") == text and i["x"] > 0 for i in r)
            and r[0]["x"] == 0
            and any(i["name"] == "poolFilter" and i["x"] == 9 for i in r)
        ),
        "the chip",
    )
    chip = next(i for i in items if i.get("text") == text)
    wtools.drag(ui, title, wtools.centre(chip), [520, 420])


# 8. A stick unplugged while the program runs ------------------------------------


def test_a_stick_unplugged_edited_and_plugged_in_again(
    program: Program, ui: Ui, base: None
) -> None:
    stick = make_stick(program, "Off Round Stick")
    replug(program, stick)
    path = wire_profile(program, stick, [1, 2])
    card_to_show(ui, program, stick)
    assert "Not connected" not in ch.card_texts(ui, program, stick.name)
    items = open_setup(ui, program, stick)
    assert not has_note(items)
    full = list(setup_rows(items))
    program.call("test.unplug", device=stick.id)
    items = wtools.wait(ui, SETUP, has_note, "the note after the unplug")
    assert list(setup_rows(items)) == full, "the same controls, from the folder"
    click_row(ui, setup_rows(items)[label_of(setup_rows(items), "button4")][0])
    wait_until("the tick", lambda: checked(ui, "button4"))
    save_module(ui)
    wait_until("Module Setup to close", lambda: SETUP not in ui.titles())
    wait_until(
        "the module file", lambda: stick.module()["claim"]["buttons"] == [1, 2, 4]
    )
    replug(program, stick)
    items = open_setup(ui, program, stick)
    wtools.wait(ui, SETUP, lambda r: not has_note(r), "no note once it is back")
    assert list(setup_rows(items)) == full
    assert checked(ui, "button4")
    assert stick_inputs(program, path, stick) == [1, 2], "its bindings"


# 9. Device Library: Copy to it, then Undo ---------------------------------------


def test_copy_to_an_unplugged_stick_and_undo(
    program: Program, ui: Ui, base: None
) -> None:
    stick = make_stick(
        program, "Off Copy Stick", axes=6, buttons=64, hats=2,
        ticked={"buttons": [1, 2, 5]},
    )  # fmt: skip
    path = _open_profile(program, "offcopy", ph.MODES)
    _open_copy(ui)
    wtools.set_value(ui, LIBRARY, "libraryCopyTo", f"{stick.name} (Not connected)")
    wait_until(
        "the page's OK to be enabled",
        lambda: any(
            a["id"] == "library.page.accept" and a["enabled"]
            for a in ui.actions(LIBRARY)
        ),
    )
    ui.act(LIBRARY, "library.page.accept")
    wtools.wait(
        ui, LIBRARY, lambda r: _says(r).startswith("Copied."), "the copy's message"
    )
    new = _save_as(program, program.home / "profiles" / "offcopy new.xml")
    assert _inputs(new, stick.id) == 2
    ui.act(LIBRARY, "library.undo")
    wtools.wait(
        ui, LIBRARY, lambda r: _says(r).startswith("Undone."), "the undo's message"
    )
    program.call("profile.save")
    assert _inputs(new, stick.id) == 0, "the copied bindings are still there"
    assert path.is_file()
    shutil.rmtree(stick.folder, ignore_errors=True)
