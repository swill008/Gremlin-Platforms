# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Three faults found at the end of the Export / Import Device fixes, through
the program's own window calls (claude/plans/2026-12-17-copy-undo-names-plan.md):
the modes of Copy to Another Stick (10 S23), Undo after Save Profile As
(10 S41) and the name of a second stick with a name already in use (03 S5, S132).
"""

from __future__ import annotations

import time
from pathlib import Path
from xml.etree import ElementTree

from behaviour.harness import (  # pyright: ignore[reportMissingImports]
    STICK_ID,
    Program,
)

from . import library_helpers as lh
from . import pack_helpers as ph
from . import wtools
from .harness import WAIT_S, Item, Ui, named

LIBRARY = "Device Library"


def _main(program: Program) -> str:
    return str(program.call("window.list")[0]["title"])


def _open_profile(
    program: Program, name: str, modes: tuple[tuple[str, str], ...]
) -> Path:
    path = program.home / "profiles" / f"{name}.xml"
    path.parent.mkdir(exist_ok=True)
    if program.call("state").get("unsaved"):
        program.call("profile.save")
    wires = [(1, mode, "vjoy", 1) for mode, _ in modes]
    path.write_text(ph.profile_xml(wires, modes), encoding="utf-8")
    program.call("profile.load", path=str(path))
    return path


def _inputs(path: Path, device: str) -> int:
    root = ElementTree.parse(path).getroot()
    return sum(
        1
        for row in root.iter("input")
        if (row.findtext("device-id") or "").lower() == device.lower()
    )


def _save_as(program: Program, path: Path) -> Path:
    path.unlink(missing_ok=True)
    program.call("test.answer_dialog", path=str(path))
    program.call("command.run", id="file.saveAs")
    deadline = time.monotonic() + WAIT_S
    while not path.is_file():
        assert time.monotonic() < deadline, f"{path} was not saved"
        time.sleep(0.1)
    return path


def _says(items: list[Item]) -> str:
    """The Device Library's message line; "" while there is none."""
    found = wtools.named_all(items, "messageText")
    return str(found[0]["text"]) if found else ""


def _open_copy(ui: Ui) -> list[Item]:
    """The Test Stick's Copy to Another Stick window."""
    ui.open("tools.deviceLibrary", LIBRARY)
    wtools.resize(ui, LIBRARY, 1500, 1300)
    items = wtools.wait(
        ui,
        LIBRARY,
        lambda r: any(i["text"] == "Test Stick" for i in r),
        "the Test Stick's row",
    )
    row = next(
        i
        for i in items
        if i["text"] == "Test Stick" and str(i["name"]).startswith("libraryRowName")
    )
    # real click: selecting a list row has no action
    wtools.click_when_still(ui, LIBRARY, str(row["name"]))
    wtools.wait(
        ui,
        LIBRARY,
        lambda r: bool(wtools.named_all(r, "libraryButton_save")),
        "the pane's buttons of the chosen row",
    )
    ui.act(LIBRARY, "library.copy")
    return wtools.wait(
        ui,
        LIBRARY,
        lambda r: bool(wtools.named_all(r, "libraryCopyMode:Default")),
        "the modes to copy",
    )


def test_many_modes_stay_inside_the_copy_window(program: Program, ui: Ui) -> None:
    if len(program.call("devices")) < 3:
        program.call("test.plug", name="Copy Stick", axes=6, buttons=64, hats=2)
    modes = (("Default", ""),) + tuple((f"A long mode {n}", "") for n in range(40))
    _open_profile(program, "many", modes)
    _open_copy(ui)
    items = wtools.wait(
        ui,
        LIBRARY,
        lambda r: wtools.first(r, "libraryCopyModeBox")["width"] > 100,
        "the window's layout",
    )
    box = wtools.first(items, "libraryCopyModeBox")
    right = box["x"] + box["width"]
    ticks = [i for i in items if str(i["name"]).startswith("libraryCopyMode:")]
    assert len(ticks) == 41
    for tick in ticks:
        assert tick["x"] + tick["width"] <= right, tick
    combo = wtools.first(items, "libraryCopyTo")
    assert combo["x"] + combo["width"] <= right + 1, combo
    assert box["height"] <= 140 * max(1, program.call("state").get("scale", 1))
    ui.act(LIBRARY, "library.page.cancel")


def test_undo_follows_the_profile_to_its_new_name(program: Program, ui: Ui) -> None:
    plugged = [d for d in program.call("devices") if d["name"] == "Copy Stick"]
    if plugged:
        other = str(plugged[0]["guid"])
    else:
        other = str(
            program.call("test.plug", name="Copy Stick", axes=6, buttons=64, hats=2)[
                "device"
            ]
        )
    _open_profile(program, "undo", ph.MODES)
    _open_copy(ui)
    ui.act(LIBRARY, "library.page.accept")
    wtools.wait(
        ui,
        LIBRARY,
        lambda r: _says(r).startswith("Copied."),
        "the copy's message",
    )
    new = _save_as(program, program.home / "profiles" / "undo new name.xml")
    assert _inputs(new, other) == 2
    ui.act(LIBRARY, "library.undo")
    items = wtools.wait(
        ui,
        LIBRARY,
        lambda r: _says(r).startswith("Undone."),
        "the undo's message",
    )
    assert "undo new name" in _says(items)
    program.call("profile.save")
    assert _inputs(new, other) == 0, "the copied bindings are still there"
    assert _inputs(new, STICK_ID) == 2


def _copy_stick(program: Program) -> str:
    plugged = [d for d in program.call("devices") if d["name"] == "Copy Stick"]
    if plugged:
        return str(plugged[0]["guid"])
    answer = program.call("test.plug", name="Copy Stick", axes=6, buttons=64, hats=2)
    return str(answer["device"])


def _swap(program: Program, ui: Ui, name: str) -> tuple[Path, str]:
    """The Test Stick swapped with the Copy Stick in the open profile, not saved."""
    other = _copy_stick(program)
    path = _open_profile(program, name, ph.MODES)
    _open_copy(ui)
    ui.act(LIBRARY, "library.page.cancel")
    # Swap is under More in the pane's button row (10 S80).
    ui.act(LIBRARY, "library.swap")
    lh.wait_page(ui, "swap")
    ui.act(LIBRARY, "library.page.accept")
    wtools.wait(
        ui, LIBRARY, lambda r: _says(r).startswith("Swapped."), "the swap's message"
    )
    return path, other


def _undo(ui: Ui) -> str:
    ui.act(LIBRARY, "library.undo")
    items = wtools.wait(
        ui, LIBRARY, lambda r: _says(r).startswith("Undone."), "the undo's message"
    )
    return _says(items)


def test_undo_of_a_swap_leaves_a_file_it_was_never_saved_in(
    program: Program, ui: Ui
) -> None:
    old, other = _swap(program, ui, "swap old")
    before = old.read_bytes()
    new = _save_as(program, program.home / "profiles" / "swap new.xml")
    assert (_inputs(new, STICK_ID), _inputs(new, other)) == (0, 2)
    _undo(ui)
    program.call("profile.save")
    assert (_inputs(new, STICK_ID), _inputs(new, other)) == (2, 0)
    assert old.read_bytes() == before, "the old file never had the swap"
    # Redo swaps only the profile that Undo changed.
    ui.act(LIBRARY, "library.redo")
    wtools.wait(
        ui, LIBRARY, lambda r: not _says(r).startswith("Undone."), "the redo's message"
    )
    program.call("profile.save")
    assert (_inputs(new, STICK_ID), _inputs(new, other)) == (0, 2)
    assert old.read_bytes() == before


def test_undo_of_a_discarded_swap_changes_no_file(program: Program, ui: Ui) -> None:
    old, _other = _swap(program, ui, "swap discarded")
    before = old.read_bytes()
    program.call("test.answer_dialog", path=str(old))
    program.call("command.run", id="file.load")
    main = _main(program)
    ui.wait(
        main, lambda r: any(i["text"] == "Discard" for i in r), "the question to save"
    )
    # real click: the question to save has no action id
    ui.press(main, "Discard")
    deadline = time.monotonic() + WAIT_S
    while program.call("state").get("unsaved"):
        assert time.monotonic() < deadline, "the swap was not discarded"
        time.sleep(0.1)
    assert "never saved in swap discarded" in _undo(ui)
    assert not program.call("state").get("unsaved"), "the open profile was changed"
    assert old.read_bytes() == before


def _cards(program: Program, ui: Ui) -> list[str]:
    program.call("command.run", id="view.home")
    items = wtools.read(ui, _main(program))
    return [str(i["text"]) for i in items if i["name"] == "cardTitle"]


def test_a_second_stick_imported_as_new_gets_its_own_card(
    program: Program, ui: Ui
) -> None:
    first = "7e57aaaa-000a-7e57-7e57-00000000000a"
    second = "7e57bbbb-000b-7e57-7e57-00000000000b"
    folder = ph.write_device(program, "Pilot", "Pilot", first, [1, 2]).parent
    ph.load_profile(program, [(1, "Default", "vjoy", 1, first)])
    ph.open_window(ui)
    ph.choose_device(ui, "Pilot")
    files = program.home / "b3files"
    files.mkdir(exist_ok=True)
    ph.export_to(ui, program, files / "pilot.gmap")
    ph.with_other_id(files / "pilot.gmap", files / "second.gmap", ph.device_hex(second))
    ph.open_file(ui, program, files / "second.gmap")
    # One device here has the file's name, so Onto an existing device is
    # chosen at first (08 S59a); this test imports a second stick as new.
    ui.act(ph.TITLE, "devicePack.target.new")
    ph.wait_rows(
        ui,
        lambda r: named(r, "packTargetNew")["checked"] is True,  # type: ignore[index]
        "As a new device",
    )
    ph.press_import(ui)
    ui.act(ph.TITLE, "devicePack.warn.confirm")
    ph.wait_message(ui, "Saved")
    ui.close(ph.TITLE)
    deadline = time.monotonic() + WAIT_S
    while sorted(c for c in _cards(program, ui) if c.startswith("Pilot")) != [
        "Pilot",
        "Pilot (2)",
    ]:
        assert time.monotonic() < deadline, _cards(program, ui)
        time.sleep(0.2)
    assert (folder.parent / "Pilot (2)" / "module.json").is_file()
