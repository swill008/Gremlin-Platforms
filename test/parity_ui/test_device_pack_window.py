# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Tools > Export / Import Device through the program's own window calls
(08 S49-S114, D-FIXLIST-B2; D-RUST-J-WINDOW-TESTS, family D). The same checks
as test/unit/test_b2_e2e.py, test_b2_win.py, test_device_pack_window.py and
test_handson_G3_pack_window.py, which drove the PySide6 window and its QML
functions in a child process; these see only what a person sees
(window.read with details) and do only what a person does (window.click,
press, type, the test mode's file-dialog answer), so they run on the hybrid
program today (the Rust program, GREMLIN_BEHAVIOUR_PROGRAM empty).
The Test Stick (the test
mode's own stick) is the device; the files the program writes (the .gmap,
the device folders, the saved profile) are read from the temporary user
folder.

What moved and what could not (the control API has no tool for it yet) is
listed in claude/plans/rust-port-window-tests.md, family D.
"""

from __future__ import annotations

import time
from collections.abc import Iterator
from pathlib import Path

import pytest
from behaviour.harness import (  # pyright: ignore[reportMissingImports]
    STICK,
    STICK_ID,
    Program,
)

from . import pack_helpers as ph
from . import window_tools as wt
from .harness import WAIT_S, Ui, named, texts

T = ph.TITLE
HOME_COMBO = "packImportDevice"


@pytest.fixture
def pack(program: Program, ui: Ui) -> Iterator[Path]:
    """A profile with the base wires, the stick's module and the output's
    module as every test starts them; the folders a test adds go afterwards.
    Yields the profile's file."""
    before = set(ph.folders(program))
    ph.restore_seed(program, before)
    path = ph.load_profile(program, ph.BASE)
    yield path
    ui.close_all()
    ph.restore_seed(program, before)


def files(program: Program) -> Path:
    """Outside the program's folder (an export inside it is refused)."""
    path = program.home / "b2files"
    path.mkdir(exist_ok=True)
    return path


def exported(ui: Ui, program: Program, name: str = "stick.gmap", **kw: object) -> Path:
    """An export of the Test Stick with notes: returns the .gmap."""
    ph.open_window(ui)
    ph.choose_device(ui, STICK)
    target = files(program) / name
    ph.export_to(ui, program, target, **kw)  # type: ignore[arg-type]
    assert target.is_file()
    ui.close(T)
    return target


# --- entry points (test_b2_e2e, test_b2_win) -----------------------------------


def test_tools_item_opens_the_window_on_export(
    program: Program, ui: Ui, pack: Path
) -> None:
    listed = [c["text"] for c in program.call("commands") if "Device" in c["text"]]
    assert T in listed
    assert not [t for t in listed if "Device Pack" in t]
    items = ph.open_window(ui)
    assert T in ui.titles()
    tabs = {
        i["text"]: i["checked"]
        for i in items
        if i["kind"] == "check" and i["text"] in ("Export", "Import")
    }
    assert tabs == {"Export": True, "Import": False}, tabs


def _home_menu(ui: Ui, program: Program, card: str, entry: str) -> None:
    """Right-clicks a Home card and chooses Device > `entry`."""
    main = program.call("window.list")[0]["title"]
    items = wt.rows(ui, main, record=False)
    title = next(i for i in items if i["name"] == "cardTitle" and i["text"] == card)
    cardrow = next(
        i
        for i in items
        if i["name"] == "statusCard"
        and i["x"] <= title["x"] < i["x"] + i["width"]
        and i["y"] <= title["y"] < i["y"] + i["height"]
    )
    at = ph.centre(cardrow)
    answer = program.call("window.click", window=main, at=at, button="right")
    ui.transcript.append({"click": main, "at": at, "button": "right", "answer": answer})
    deadline = time.monotonic() + WAIT_S
    while True:
        # The submenu keeps the state it was left in: closed (▸) or open (▾).
        heads = [
            i["text"]
            for i in wt.rows(ui, main, record=False)
            if i.get("popup") and i["text"][2:] == "Device" and i["text"][:1] in "▸▾"
        ]
        if heads:
            break
        assert time.monotonic() < deadline, "no Device submenu"
        time.sleep(0.2)
    if heads[0].startswith("▸"):
        wt.click(ui, main, heads[0])
    deadline = time.monotonic() + WAIT_S
    while True:
        row = next(
            (
                i
                for i in wt.rows(ui, main, record=False)
                if i.get("popup") and i["text"] == entry
            ),
            None,
        )
        if row:
            break
        assert time.monotonic() < deadline, f"no menu entry {entry!r}"
        time.sleep(0.2)
    wt.click(ui, main, ph.centre(row))


def test_home_card_export_opens_the_export_tab_on_that_device(
    program: Program, ui: Ui, pack: Path
) -> None:
    _home_menu(ui, program, STICK, "Export Device…")
    items = ph.wait_rows(
        ui, lambda r: named(r, "packExportButton") is not None, "the tab"
    )
    tabs = {
        i["text"]: i["checked"]
        for i in items
        if i["kind"] == "check" and i["text"] in ("Export", "Import")
    }
    assert tabs == {"Export": True, "Import": False}, tabs
    assert STICK in texts(items)
    assert any(i["name"].startswith("exportMode:") for i in items)


def test_home_card_import_opens_the_import_tab_for_that_device(
    program: Program, ui: Ui, pack: Path
) -> None:
    _home_menu(ui, program, STICK, "Import Device…")
    items = ph.wait_rows(
        ui, lambda r: named(r, "packChooseFile") is not None, "the tab"
    )
    tabs = {
        i["text"]: i["checked"]
        for i in items
        if i["kind"] == "check" and i["text"] in ("Export", "Import")
    }
    assert tabs == {"Export": False, "Import": True}, tabs
    assert named(items, "packTargetExisting")["checked"] is True  # type: ignore[index]
    assert named(items, "packTargetName")["text"] == STICK  # type: ignore[index]
    assert named(items, HOME_COMBO)["value"] == STICK  # type: ignore[index]
    # A file opened after it goes onto the suggested device.
    ui.close(T)
    stick = exported(ui, program)
    _home_menu(ui, program, STICK, "Import Device…")
    ph.wait_rows(ui, lambda r: named(r, "packChooseFile") is not None, "the tab")
    items = ph.open_file(ui, program, stick, tab=False)
    assert named(items, "packTargetExisting")["checked"] is True  # type: ignore[index]
    assert named(items, "packTargetName")["text"] == STICK  # type: ignore[index]


# --- export (test_b2_e2e, test_device_pack_window) ------------------------------


def test_export_lists_the_modes_and_takes_notes(
    program: Program, ui: Ui, pack: Path
) -> None:
    ph.open_window(ui)
    items = ph.choose_device(ui, STICK)
    # The modes with wires and their counts, all ticked.
    shown = {
        i["name"]: (i["text"], bool(i["checked"]))
        for i in items
        if i["name"].startswith("exportMode:")
    }
    assert shown == {
        "exportMode:Combat": ("Combat (1)", True),
        "exportMode:Default": ("Default (2)", True),
    }, shown
    # Show Folder is for after an export.
    assert named(items, "packShowFolder") is None
    # The notes and the unticked mode are what the file carries.
    target = files(program) / "notes.gmap"
    ph.export_to(ui, program, target, author="Sam", note="My setup", untick=("Combat",))
    label = ph.gmap(target)["label"]
    assert label["madeBy"] == "Sam"
    assert label["note"] == "My setup"
    assert label["modes"] == ["Default"]
    # The chosen row's id goes with it (08 S106a).
    assert label["id"] == ph.device_hex(STICK_ID)
    assert named(ph.rows(ui), "packShowFolder") is not None


def test_export_writes_a_gmap_with_made_by_note_and_chosen_modes(
    program: Program, ui: Ui, pack: Path
) -> None:
    ph.open_window(ui)
    ph.choose_device(ui, STICK)
    target = files(program) / "pjoy.gmap"
    shown = ph.export_to(
        ui, program, target, author="Sam", note="My setup", untick=("Combat",)
    )
    assert shown["text"].startswith("Wrote "), shown
    assert str(target) in shown["text"]
    made = ph.gmap(target)
    assert made["label"]["device"] == STICK
    assert made["label"]["madeBy"] == "Sam"
    assert made["label"]["note"] == "My setup"
    assert made["label"]["modes"] == ["Default"]
    assert "Combat" not in made["wire_modes"]
    # No .zip anywhere (08 S49).
    assert [p.name for p in files(program).iterdir() if p.suffix == ".zip"] == []


def test_export_without_an_extension_is_a_gmap(
    program: Program, ui: Ui, pack: Path
) -> None:
    """The save chooser's default suffix is gmap (the filter itself needs a
    tool that reads a file dialog: see the family D notes)."""
    ph.open_window(ui)
    ph.choose_device(ui, STICK)
    target = files(program) / "plain"
    program.call("test.answer_dialog", path=str(target))
    ui.press(T, "packExportButton")
    shown = ph.wait_message(ui, "the export")
    assert shown["text"].startswith("Wrote "), shown
    assert shown["text"].rstrip(". )").split(" (")[0].endswith("plain.gmap"), shown
    assert (files(program) / "plain.gmap").is_file()
    assert not (files(program) / "plain.zip").exists()


def test_export_keeps_a_dot_in_the_name_and_adds_gmap(
    program: Program, ui: Ui, pack: Path
) -> None:
    """D-XI-FIXES decision 15: ".gmap" is added to the name as typed; what
    follows a dot is not replaced ("Throttle v2.1" was saved as "Throttle
    v2.gmap", which could overwrite another file)."""
    ph.open_window(ui)
    ph.choose_device(ui, STICK)
    target = files(program) / "Throttle v2.1"
    program.call("test.answer_dialog", path=str(target))
    ui.press(T, "packExportButton")
    shown = ph.wait_message(ui, "the export")
    assert shown["text"].startswith("Wrote "), shown
    assert (files(program) / "Throttle v2.1.gmap").is_file()
    assert not (files(program) / "Throttle v2.gmap").exists()


def test_export_carries_the_output_modules_pictures(
    program: Program, ui: Ui, pack: Path
) -> None:
    vjoy = ph.modules(program) / "vJoy 1"
    (vjoy / "pictures").mkdir(exist_ok=True)
    (vjoy / "pictures" / "face.png").write_bytes(ph.png(1, 1))
    doc = (vjoy / "module.json").read_text(encoding="utf-8")
    import json

    module = json.loads(doc)
    module["nodes"] = [{"id": "n1", "shape": "image", "src": "pictures/face.png"}]
    (vjoy / "module.json").write_text(json.dumps(module), encoding="utf-8")
    ph.open_window(ui)
    ph.choose_device(ui, STICK)
    target = files(program) / "pictures.gmap"
    ph.export_to(ui, program, target)
    names = ph.gmap(target)["names"]
    pictures = [
        n for n in names if n.startswith("bindings/outputs/") and "/pictures/" in n
    ]
    assert any(n.endswith("/pictures/face.png") for n in pictures), names


# --- import: the file's page ------------------------------------------------------


def test_import_shows_who_made_it_and_keeps_the_list_in_its_own_area(
    program: Program, ui: Ui, pack: Path
) -> None:
    stick = exported(ui, program, author="Sam", note="My setup")
    ph.open_window(ui)
    items = ph.open_file(ui, program, stick)
    notes = str(named(items, "packNotes")["text"])  # type: ignore[index]
    assert notes.startswith("By Sam"), notes
    assert notes.endswith("My setup"), notes
    assert ph.sections(items)[:3] == ["Input module", "Map settings", "Actions"]
    # Every section and row open: the list stays below Open All, and Import
    # below the list (it used to draw over the buttons).
    ui.press(T, "Open All")
    items = ph.wait_rows(ui, lambda r: len(ph.sections(r)) >= 3, "the open list")
    listing = named(items, "packList")
    open_all = next(i for i in items if i["text"] == "Open All")
    button = named(items, "packImport")
    assert listing and button
    assert listing["y"] >= open_all["y"] + open_all["height"] - 0.5
    assert button["y"] >= listing["y"] + listing["height"] - 0.5


def test_a_device_with_a_folder_goes_onto_it_and_the_ticks_show_for_both_targets(
    program: Program, ui: Ui, pack: Path
) -> None:
    stick = exported(ui, program)
    ph.open_window(ui)
    items = ph.open_file(ui, program, stick)
    assert named(items, "packTargetExisting")["checked"] is True  # type: ignore[index]
    assert named(items, "packTargetNew")["checked"] is False  # type: ignore[index]
    assert named(items, HOME_COMBO)["value"] == STICK  # type: ignore[index]
    assert named(items, "packTargetName")["text"] == STICK  # type: ignore[index]
    assert "Input module" in ph.sections(items)
    ui.press(T, "packTargetNew")
    items = ph.wait_rows(
        ui,
        lambda r: named(r, "packTargetNew")["checked"] is True,  # type: ignore[index]
        "As a new device",
    )
    assert named(items, HOME_COMBO) is None  # the device box is for existing
    assert "Input module" in ph.sections(ph.rows(ui))


def test_a_file_of_another_id_goes_onto_the_one_device_of_its_name(
    program: Program, ui: Ui, pack: Path
) -> None:
    """08 S59a (D-SHARE-DEVICES): no folder for the file's id, but exactly one
    device here has the file's name: Onto an existing device, with it."""
    stick = exported(ui, program)
    other = files(program) / "other.gmap"
    ph.with_other_id(stick, other, "ABCDEF01020311F08004444553540000")
    ph.open_window(ui)
    items = ph.open_file(ui, program, other)
    assert named(items, "packTargetExisting")["checked"] is True  # type: ignore[index]
    assert named(items, "packTargetNew")["checked"] is False  # type: ignore[index]
    assert named(items, HOME_COMBO)["value"] == STICK  # type: ignore[index]
    assert named(items, "packTargetName")["text"] == STICK  # type: ignore[index]


def test_a_file_whose_device_and_name_are_unknown_goes_as_a_new_device(
    program: Program, ui: Ui, pack: Path
) -> None:
    stick = exported(ui, program)
    other = files(program) / "nobody.gmap"
    ph.with_other_id(
        stick, other, "ABCDEF01020311F08004444553540000", name="Nobody Has This"
    )
    ph.open_window(ui)
    items = ph.open_file(ui, program, other)
    assert named(items, "packTargetNew")["checked"] is True  # type: ignore[index]
    assert named(items, "packTargetName")["text"] == "Nobody Has This"  # type: ignore[index]
    assert named(items, HOME_COMBO) is None


# --- import: As a new device, Onto an existing device -----------------------------


def test_as_new_device_for_a_device_with_a_folder_is_refused(
    program: Program, ui: Ui, pack: Path
) -> None:
    """A device folder is that device's identity (03 S128-S132): the same id
    as a new device writes nothing (lead, 2026-10-11)."""
    stick = exported(ui, program)
    module = ph.modules(program) / STICK / "module.json"
    before_bytes = module.read_bytes()
    before = ph.folders(program)
    ph.open_window(ui)
    items = ph.open_file(ui, program, stick)
    assert named(items, "packTargetExisting")["checked"] is True  # type: ignore[index]
    ui.press(T, "packTargetNew")
    # The refusal comes instead of the question (D-XI-FIXES, report G1): an
    # import that can't be done is never asked about first.
    asked = ph.import_question(ui)
    assert named(asked, "packReplace") is None, texts(asked)
    shown = ph.wait_message(ui, "the refusal", lambda m: "device folder" in m["text"])
    assert "already has a device folder" in shown["text"], shown
    assert named(ph.rows(ui), "packReplace") is None
    assert ph.folders(program) == before
    assert module.read_bytes() == before_bytes


def test_as_new_device_with_a_taken_name_makes_a_2_folder_and_restore_removes_it(
    program: Program, ui: Ui, pack: Path
) -> None:
    stick = exported(ui, program)
    twin = files(program) / "twin.gmap"
    ph.with_other_id(stick, twin, "ABCDEF01020311F08004444553540000")
    module = ph.modules(program) / STICK / "module.json"
    vjoy = ph.modules(program) / "vJoy 1" / "module.json"
    stick_before, vjoy_before = module.read_bytes(), vjoy.read_bytes()
    before = ph.folders(program)
    ph.open_window(ui)
    items = ph.open_file(ui, program, twin)
    # No folder for the file's id, but one device of its name (08 S59a):
    # Onto an existing device is chosen; the user takes As a new device.
    assert named(items, "packTargetExisting")["checked"] is True  # type: ignore[index]
    ui.press(T, "packTargetNew")
    items = ph.wait_rows(
        ui,
        lambda r: named(r, "packTargetNew")["checked"] is True,  # type: ignore[index]
        "As a new device",
    )
    # The output's tick off: its module file here is left alone.
    assert "vJoy 1" in ph.sections(items)
    ph.untick(ui, "vJoy 1")
    question = ph.press_import(ui)
    # The new device's question says how to take it back (Restore Import).
    assert (
        "You can remove the new device with Restore Import until an import "
        "changes something, you open another file or you close this window."
    ) in ph.warning(question)
    ui.press(T, "packReplace")
    ph.wait_message(ui, "the import", lambda m: "Test Stick" in m["text"])
    added = [f for f in ph.folders(program) if f not in before]
    assert added == [f"{STICK} (2)"], (added, ph.message(ui))
    # Its wires come along under the file's own id, connected or not.
    assert "weren't imported" not in ph.message(ui)["text"]
    assert module.read_bytes() == stick_before
    assert vjoy.read_bytes() == vjoy_before
    assert ph.message(ui)["link"] == "Restore Import"
    ui.press(T, "packUndo")
    ph.wait_message(ui, "the restore", lambda m: m["text"].startswith("Restored"))
    assert [f for f in ph.folders(program) if f not in before] == []


def _wire_the_machine(program: Program, path: Path) -> None:
    """This machine's wires differ from the file's: Default gets button 3."""
    ph.load_profile(
        program,
        [
            (1, "Default", "vjoy", 1),
            (3, "Default", "vjoy", 3),
            (5, "Default", "logical", 9),
        ],
    )


def test_import_onto_existing_merges_after_the_warning_and_restore_puts_it_back(
    program: Program, ui: Ui, pack: Path
) -> None:
    stick = exported(ui, program, author="Sam", note="My setup")
    _wire_the_machine(program, pack)
    assert ph.wires_of(program, pack) == {"Default": [1, 3, 5]}
    ph.open_window(ui)
    ph.open_file(ui, program, stick)
    items = ph.press_import(ui)
    text = ph.warning(items)
    assert "Default" in text, text
    assert "Import replaces these on Test Stick:" in text
    assert (
        "The actions of Test Stick in Default: 3 here, 2 from the file."
        in text
    )
    assert (
        "The actions of Test Stick in Combat: 0 here, 1 from the file."
        in text
    )
    assert "Logical Device inputs that don't exist here: Button 9" in text
    assert (
        "The previous module file is kept in the imported folder inside "
        "the device's folder."
    ) in text
    assert "The profile changes on disk only when you save it." in text
    assert named(items, "packCreateLogical") is not None
    # The words (D-TESTLIST-1 items 7 and 8): Restore Import, "file", never "pack".
    assert (
        "You can restore the device as it was with Restore Import until an "
        "import changes something, you open another file or you close this window."
    ) in text
    assert "Undo Import" not in text and "pack" not in text.lower(), text
    ui.press(T, "packReplace")
    shown = ph.wait_message(ui, "the import", lambda m: "Replaced" in m["text"])
    assert "Replaced the actions of Test Stick in Default" in shown["text"], shown
    assert shown["link"] == "Restore Import"
    assert named(ph.rows(ui), "packUndo") is not None
    # The file's Default wires replace this machine's (button 3 goes).
    assert ph.wires_of(program, pack) == {"Default": [1, 5], "Combat": [2]}
    ui.press(T, "packUndo")
    undone = ph.wait_message(
        ui, "the restore", lambda m: m["text"].startswith("Restored")
    )
    assert undone["text"].startswith(
        "Restored the device as it was before the import."
    ), undone
    assert named(ph.rows(ui), "packUndo") is None
    assert ph.wires_of(program, pack) == {"Default": [1, 3, 5]}


# --- a damaged module file (G3 S106) ------------------------------------------------


def test_a_damaged_device_stays_listed_and_says_why(
    program: Program, ui: Ui, pack: Path
) -> None:
    # A plugged stick whose module file can't be read.
    guid = program.call("test.plug", name="Alpha Stick", axes=2, buttons=4, hats=0)[
        "device"
    ]
    try:
        ph.write_device(program, "Alpha Stick", "Alpha Stick", guid, [1])
        (ph.modules(program) / "Alpha Stick" / "module.json").write_text(
            "{ not json", encoding="utf-8"
        )
        # The program lists the plugged stick once it has read the device
        # folder: wait for the device before the window is opened.
        deadline = time.monotonic() + WAIT_S
        while "Alpha Stick" not in str(program.call("devices")):
            assert time.monotonic() < deadline, "the program never listed the stick"
            time.sleep(0.2)
        ph.open_window(ui)
        items = ph.wait_rows(
            ui,
            lambda r: any(i["text"].startswith("File size") for i in r),
            "the first exportable device",
        )
        combo = ph.export_combo(items)
        listed = ph.labels(ui, combo)
        assert "Alpha Stick (file damaged)" in listed, listed
        assert listed[0] == "Alpha Stick (file damaged)"
        # It opens on the first device that can be exported, not the damaged one.
        first_ok = next(x for x in listed if not x.endswith("(file damaged)"))
        shown = [
            i
            for i in ph.rows(ui)
            if i["kind"] == "text" and i["x"] > 400 and i["y"] < 300
        ]
        assert first_ok in texts(shown), (first_ok, texts(shown))
        assert ph.message(ui)["text"] == ""
        # Picking it says why and takes Export away.
        ph.choose(ui, ph.export_combo(ph.rows(ui)), "Alpha Stick (file damaged)")
        shown_message = ph.wait_message(
            ui, "the damage", lambda m: "damaged" in m["text"]
        )
        assert "is damaged" in shown_message["text"], shown_message
        assert "Start Fresh" in shown_message["text"], shown_message
        button = named(ph.rows(ui), "packExportButton")
        assert button is None or not button["enabled"]
        # Back to a device with a file.
        ph.choose(ui, ph.export_combo(ph.rows(ui)), STICK)
        items = ph.wait_rows(
            ui,
            lambda r: any(i["name"].startswith("exportMode:") for i in r),
            "the stick",
        )
        assert named(items, "packExportButton")["enabled"]  # type: ignore[index]
    finally:
        ui.close_all()
        program.call("test.unplug", device=guid)


# --- the export itself (G3 S107) ------------------------------------------------------


def test_export_finishes_with_the_file_named_and_the_window_ready(
    program: Program, ui: Ui, pack: Path
) -> None:
    ph.open_window(ui)
    ph.choose_device(ui, STICK)
    target = files(program) / "g3 pack.gmap"
    shown = ph.export_to(ui, program, target)
    assert shown["text"].startswith("Wrote "), shown
    assert "g3 pack.gmap" in shown["text"], shown
    items = ph.rows(ui)
    assert named(items, "packExportBusy") is None
    assert named(items, "packExportButton")["enabled"]  # type: ignore[index]
    assert named(items, "packShowFolder") is not None
    assert target.is_file()


def test_a_failed_export_names_the_file_and_the_folder(
    program: Program, ui: Ui, pack: Path
) -> None:
    ph.open_window(ui)
    ph.choose_device(ui, STICK)
    blocker = files(program) / "a file"
    blocker.write_text("not a folder", encoding="utf-8")
    missing = blocker / "nope.gmap"
    program.call("test.answer_dialog", path=str(missing))
    ui.press(T, "packExportButton")
    shown = ph.wait_message(ui, "the failure")
    assert shown["text"].startswith(
        "Export failed. nope.gmap couldn't be written to "
    ), shown
    assert "a file" in shown["text"], shown
    assert named(ph.rows(ui), "packExportButton")["enabled"]  # type: ignore[index]


# --- the layout (UI8) ---------------------------------------------------------------


def test_the_window_has_no_layout_loop_with_a_long_name_and_a_photo(
    program: Program, ui: Ui, pack: Path
) -> None:
    """A long device name wraps beside the picture; resizing the window used
    to set off a layout loop (the picture's width followed the row's height),
    which Qt reports on the program's error output."""
    name = "Virpil Constellation Alpha Prime Right"
    guid = program.call("test.plug", name=name, axes=2, buttons=4, hats=0)["device"]
    try:
        base = ph.write_device(program, name, name, guid, [1])
        (base.parent / "pictures").mkdir()
        (base.parent / "pictures" / "photo.png").write_bytes(ph.png(300, 200))
        import json

        doc = json.loads(base.read_text(encoding="utf-8"))
        doc["nodes"] = [
            {"shape": "image", "plane": "background", "src": "pictures/photo.png"}
        ]
        base.write_text(json.dumps(doc), encoding="utf-8")
        start = program.log_path.stat().st_size
        ph.open_window(ui)
        ph.choose(ui, ph.export_combo(ph.rows(ui)), name)
        ph.wait_rows(
            ui,
            lambda r: any(i["text"].startswith("File size") for i in r),
            "the device",
        )
        for width, height in ((900, 600), (1300, 700), (1000, 900)):
            wt_size = program.call(
                "window.resize", window=T, width=width, height=height
            )
            ui.transcript.append({"resize": T, "size": [width, height]})
            assert wt_size["width"] > 0
        with program.log_path.open("rb") as handle:
            handle.seek(start)
            output = handle.read().decode("utf-8", "replace")
        assert "recursive rearrange" not in output.lower(), output[-800:]
    finally:
        program.call("test.unplug", device=guid)
