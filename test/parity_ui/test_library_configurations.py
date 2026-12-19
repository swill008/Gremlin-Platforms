# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Several configurations per device in the Device Library, end to end
(D-LIB-CONFIGS; 10 S72-S82; contract
claude/plans/2026-12-19-library-configurations/CONTRACT.md, pictures beside it).

The program runs in test mode (a temporary user folder, off-screen) and is
driven only through the control API: window reads, presses, typing and clicks,
the way a person uses it. Sticks and profiles are made as in
test_share_devices.py (the `PC` class there is one simulated PC; the `sent`
fixture there is the device file a second PC made). library.json is read back
for what was stored; the vJoy buttons come from test.read_outputs.

Written before the build: nothing here has run yet. Names other agents chose
(the contract's objectNames and the page texts) are the constants in
library_helpers.py and below; if a test fails on a name, correct it there.
"""

# ruff: noqa: F811 - the fixtures come from test_share_devices.py

from __future__ import annotations

import re
import time
from collections.abc import Callable
from pathlib import Path
from typing import Any

import pytest

from . import card_helpers as ch
from . import library_helpers as lh
from . import pack_helpers as ph
from . import window_tools as wt
from . import wtools
from .harness import Ui
from .library_helpers import LIBRARY, wait_until
from .test_share_devices import (  # noqa: F401 - the fixtures are used by name
    A_ID,
    NAME,
    PC,
    Sent,
    make_pc,
    sender_module,
    sent,
    start,
    still_row,
)

DATE = re.compile(r"\d{4}-\d{2}-\d{2}")
FOLD = re.compile(r"Autosaved Configurations \((\d+)\)")
# The question when a page with typed text is left (S77): any of these buttons.
LEAVE_ASKS = ("Leave Page",)
SAVE_ITEM = "Save Configuration to Library…"


# --- small tools --------------------------------------------------------------------


def wires(pc: PC, extra: tuple[int, ...] = ()) -> list[tuple[Any, ...]]:
    """The open profile's wires: the stick's buttons 40 and 3, and one more
    for each number in `extra` (button n to vJoy 1 button n)."""
    base = [
        (40, "Default", "vjoy", 40, pc.gid),
        (3, "Default", "vjoy", 3, pc.gid),
    ]
    return base + [(n, "Default", "vjoy", n, pc.gid) for n in extra]


def buttons_now(pc: PC) -> list[int]:
    return sorted(n for _mode, kind, n in pc.inputs() if kind == "button")


def reload(pc: PC, extra: tuple[int, ...] = ()) -> None:
    """The open profile's file is written with these wires and loaded again,
    so the open profile now has them (an edit of the bindings)."""
    if pc.p.call("state").get("unsaved"):
        pc.p.call("profile.save")
    pc.prof.write_text(
        ph.profile_xml(wires(pc, extra), (("Default", ""),)), encoding="utf-8"
    )
    pc.p.call("profile.load", path=str(pc.prof))
    want = sorted({3, 40, *extra})
    wait_until("the profile's new wires", lambda: buttons_now(pc) == want)


def restart(pc: PC) -> None:
    """The program is closed and started again on the same user folder."""
    pc.ui.close_all()
    pc.p.stop()
    pc.p = start(pc.home)
    pc.ui = Ui(pc.p)
    pc.replug()
    pc.p.call("profile.load", path=str(pc.prof))
    wait_until("the profile after the restart", lambda: buttons_now(pc) != [])


def rec_of(pc: PC) -> dict[str, Any]:
    return lh.record_of(pc.p, pc.gid)


def edited(pc: PC) -> bool:
    return lh.EDITED in lh.shown(pc.ui).lower()


def start_library(make_pc: Callable[..., PC], tag: str, **kw: bool) -> tuple[PC, str]:
    """A PC with its own stick; the Library open with the stick's row chosen."""
    pc = make_pc(tag, **kw)
    lh.open_library(pc.ui)
    return pc, lh.select_device(pc.ui, NAME)


def save_two(pc: PC, dev: str) -> tuple[str, str]:
    """Saves "One" (the base wires), edits the profile, saves "Two" (a second
    later, so the dates differ). Returns the two keys."""
    lh.save_configuration(pc.ui, "One")
    reload(pc, (41,))
    time.sleep(1.1)
    lh.save_configuration(pc.ui, "Two")
    rec = rec_of(pc)
    return lh.key_named(rec, "One"), lh.key_named(rec, "Two")


def open_import(pc: PC, path: Path) -> list[Any]:
    """File > Import Device… on `path`; returns the import page's rows."""
    ui = pc.ui
    pc.p.call("test.answer_dialog", path=str(path))
    wtools.click(ui, LIBRARY, [24, 16])
    row = still_row(
        ui,
        LIBRARY,
        lambda i: (
            bool(i.get("popup"))
            and i["kind"] == "button"
            and i["text"] == "Import Device…"
        ),
        "File > Import Device…",
    )
    wtools.click(ui, LIBRARY, wtools.centre(row))
    lh.wait_page(ui, "import")
    return wtools.wait(
        ui,
        LIBRARY,
        lambda r: not any(i["text"] == "Checking…" for i in r),
        "the import page's file",
    )


def import_main(pc: PC) -> None:
    pc.ui.press(LIBRARY, "libraryButton_main")
    lh.wait_page_closed(pc.ui, "import", 30.0)


# --- S72, S75: saving ---------------------------------------------------------------


def test_two_saves_make_two_configurations_and_the_newest_is_active(
    make_pc: Callable[..., PC],
) -> None:
    """S72, S73, S74, S75: each save with a name and a description makes one
    more configuration; the newest becomes the active one; the device's count
    counts configurations."""
    pc, dev = start_library(make_pc, "c1")
    lh.save_configuration(pc.ui, "First", "The first one")
    time.sleep(1.1)
    lh.save_configuration(pc.ui, "Second", "The second one")
    rec = rec_of(pc)
    mine = lh.own_setups(rec)
    assert sorted(s["name"] for s in mine) == ["First", "Second"], mine
    assert {s["name"]: s["description"] for s in mine} == {
        "First": "The first one",
        "Second": "The second one",
    }
    assert lh.active_key(rec) == lh.key_named(rec, "Second")
    assert all(s.get("made") and s.get("created") for s in mine), mine
    assert "madeBy" in mine[0] and mine[0]["madeBy"] == ""
    wtools.wait(
        pc.ui,
        LIBRARY,
        lambda r: any(
            i["name"] == f"libraryRowCount_{dev}"
            and str(i["text"]).startswith("2 configurations")
            for i in r
        ),
        "the device's count of two configurations",
    )
    lh.wait_shown(pc.ui, "Active")
    # The Autosaves chip is gone (S3, S74).
    assert not lh.has(pc.ui, "libraryFilter_autosaves")


def test_saving_the_profile_or_the_map_adds_nothing(
    make_pc: Callable[..., PC],
) -> None:
    """S72: only the user's own operations change the list."""
    pc, _dev = start_library(make_pc, "c2")
    lh.save_configuration(pc.ui, "Only")
    before = rec_of(pc)
    # Save Profile, with new wires; then a change of the stick's module file
    # (the map and the names), the way the map editor saves.
    reload(pc, (41,))
    pc.p.call("profile.save")
    ph.write_device(pc.p, NAME, NAME, pc.gid, [1, 2, 3, 4])
    time.sleep(2.0)
    after = rec_of(pc)
    assert [s["key"] for s in after["setups"]] == [s["key"] for s in before["setups"]]
    assert lh.active_key(after) == lh.active_key(before)


# --- S82: edited since saved --------------------------------------------------------


def test_a_binding_edit_shows_edited_and_save_or_make_active_clears_it(
    make_pc: Callable[..., PC],
) -> None:
    pc, dev = start_library(make_pc, "c3")
    ui = pc.ui
    lh.save_configuration(ui, "One")
    lh.wait_not_shown(ui, lh.EDITED)
    base = buttons_now(pc)
    reload(pc, (41,))
    lh.wait_shown(ui, lh.EDITED, "'edited since saved' after a binding edit")
    # Save makes a second configuration, the active one, not edited.
    time.sleep(1.1)
    lh.save_configuration(ui, "Two")
    lh.wait_not_shown(ui, lh.EDITED, "the mark to go after Save")
    reload(pc, (41, 42))
    lh.wait_shown(ui, lh.EDITED)
    # Make Active of the other one, dropping the edits: not edited either.
    one = lh.key_named(rec_of(pc), "One")
    lh.select_setup(ui, dev, one)
    lh.make_active(ui, "drop")
    wait_until("One's bindings", lambda: buttons_now(pc) == base, 30.0)
    lh.wait_not_shown(ui, lh.EDITED, "the mark to go after Make Active")
    assert lh.active_key(rec_of(pc)) == one


@pytest.mark.parametrize("choice", ["new", "replace", "drop"])
def test_the_three_edits_choices_each_do_what_they_say(
    make_pc: Callable[..., PC], choice: str
) -> None:
    """S81: Save my edits as a new configuration / Replace "Two" with my edits
    / Don't save my edits, asked when the stick has edits."""
    pc, dev = start_library(make_pc, "c4" + choice)
    ui = pc.ui
    one, two = save_two(pc, dev)
    reload(pc, (41, 42))
    lh.wait_shown(ui, lh.EDITED)
    lh.select_setup(ui, dev, one)
    lh.press_button(ui, "active")
    lh.wait_page(ui, "active")
    for name in ("new", "replace", "drop"):
        lh.wait_has(ui, f"libraryEdits_{name}", f"the '{name}' choice")
    page = lh.shown(ui)
    assert "Two" in page, page
    wtools.click(ui, LIBRARY, f"libraryEdits_{choice}")
    ui.press(LIBRARY, "libraryButton_main")
    lh.wait_page_closed(ui, "active", 30.0)
    wait_until("One's bindings", lambda: buttons_now(pc) == [3, 40], 30.0)
    rec = rec_of(pc)
    assert lh.active_key(rec) == one
    names = sorted(s["name"] for s in lh.own_setups(rec))
    if choice == "new":
        assert names == ["One", "Two", "Two (edited)"], names
        stored = lh.key_named(rec, "Two (edited)")
    else:
        assert names == ["One", "Two"], names
        stored = two
    # What each one holds now: put it on the stick and read the profile.
    lh.select_setup(ui, dev, stored)
    lh.make_active(ui)
    keeps_edits = choice != "drop"
    want = [3, 40, 41, 42] if keeps_edits else [3, 40, 41]
    wait_until("the stored bindings", lambda: buttons_now(pc) == want, 30.0)
    assert lh.active_key(rec_of(pc)) == stored


def test_the_edits_question_is_not_asked_without_edits(
    make_pc: Callable[..., PC],
) -> None:
    pc, dev = start_library(make_pc, "c4b")
    one, _two = save_two(pc, dev)
    lh.select_setup(pc.ui, dev, one)
    lh.press_button(pc.ui, "active")
    lh.wait_page(pc.ui, "active")
    assert not lh.has(pc.ui, "libraryEdits_new")
    pc.ui.press(LIBRARY, "libraryButton_cancel")
    lh.wait_page_closed(pc.ui, "active")
    assert lh.active_key(rec_of(pc)) != one


# --- S81: Make Active puts the bindings into the open profile -----------------------


def test_make_active_puts_the_bindings_in_the_open_profile_and_they_play(
    make_pc: Callable[..., PC],
) -> None:
    pc, dev = start_library(make_pc, "c5")
    ui = pc.ui
    lh.save_configuration(ui, "Base")
    time.sleep(1.1)
    reload(pc, (50,))
    lh.save_configuration(ui, "Other")
    assert buttons_now(pc) == [3, 40, 50]
    base = lh.key_named(rec_of(pc), "Base")
    lh.select_setup(ui, dev, base)
    lh.press_button(ui, "active")
    lh.wait_page(ui, "active")
    lh.wait_not_shown(ui, "Checking…", "the page's checks")
    text = lh.shown(ui)
    assert "open profile" in text, text  # the page says where they go
    assert "Default" in text, text  # and the modes it replaces
    ui.press(LIBRARY, "libraryButton_main")
    lh.wait_page_closed(ui, "active", 30.0)
    wait_until("the bindings in the open profile", lambda: buttons_now(pc) == [3, 40])
    pc.start_run()
    # The stick's module claims buttons 1, 2 and 3 only: 3 is the one that plays.
    pc.assert_out(3, "1", 3)
    pc.stop_run()


def test_nothing_reads_edited_right_after_save_or_make_active_or_a_restart(
    make_pc: Callable[..., PC],
) -> None:
    pc, dev = start_library(make_pc, "c6")
    ui = pc.ui
    one, two = save_two(pc, dev)
    time.sleep(1.5)
    assert not edited(pc), "right after Save"
    lh.select_setup(ui, dev, one)
    lh.make_active(ui, "drop")
    time.sleep(1.5)
    assert not edited(pc), "right after Make Active"
    assert lh.active_key(rec_of(pc)) == one
    pc.p.call("profile.save")
    restart(pc)
    lh.open_library(pc.ui)
    lh.select_device(pc.ui, NAME)
    time.sleep(1.5)
    assert not edited(pc), "after a restart"
    assert lh.active_key(rec_of(pc)) == one
    assert two != one


def test_undo_of_make_active_brings_the_earlier_active_one_back(
    make_pc: Callable[..., PC],
) -> None:
    pc, dev = start_library(make_pc, "c7")
    ui = pc.ui
    one, two = save_two(pc, dev)
    assert lh.active_key(rec_of(pc)) == two
    lh.select_setup(ui, dev, one)
    lh.make_active(ui, "drop")
    assert lh.active_key(rec_of(pc)) == one
    ui.press(LIBRARY, "undoBarUndo")
    wait_until(
        "the earlier active configuration",
        lambda: lh.active_key(rec_of(pc)) == two,
        30.0,
    )
    wait_until("its bindings", lambda: buttons_now(pc) == [3, 40, 41], 30.0)
    ui.press(LIBRARY, "undoBarRedo")
    wait_until("Redo", lambda: lh.active_key(rec_of(pc)) == one, 30.0)


# --- S76, S73: import ---------------------------------------------------------------


def test_import_onto_a_chosen_stick_with_edited_texts_stores_only(
    sent: Sent, make_pc: Callable[..., PC]
) -> None:
    pc = make_pc("c8")
    ui = pc.ui
    lh.open_library(ui)
    inputs_before = pc.inputs()
    rows = open_import(pc, sent.window_file)
    stick = wtools.first(rows, "libraryPageStick")
    assert NAME in str(stick.get("value", "")), stick  # the one of the same model
    lh.replace_text(ui, "libraryPageName", "Race setup")
    lh.replace_text(ui, "libraryPageMadeBy", "Alex")
    lh.replace_text(ui, "libraryPageDescription", "For the evening race")
    import_main(pc)
    rec = rec_of(pc)
    found = [s for s in rec["setups"] if s.get("name") == "Race setup"]
    assert len(found) == 1, rec["setups"]
    assert found[0]["madeBy"] == "Alex"
    assert found[0]["description"] == "For the evening race"
    assert lh.active_key(rec) == "", "an import is only stored"
    others = [
        r for r in lh.records(pc.p) if lh.norm_id(r["guid"]) != lh.norm_id(pc.gid)
    ]
    assert not others, "no new device"
    assert pc.inputs() == inputs_before


def test_import_as_a_separate_device(sent: Sent, make_pc: Callable[..., PC]) -> None:
    pc = make_pc("c9")
    ui = pc.ui
    lh.open_library(ui)
    before = {r["key"] for r in lh.records(pc.p)}
    open_import(pc, sent.window_file)
    wtools.set_value(ui, LIBRARY, "libraryPageStick", lh.SEPARATE)
    import_main(pc)
    new = [r for r in lh.records(pc.p) if r["key"] not in before]
    assert len(new) == 1, lh.records(pc.p)
    assert lh.norm_id(new[0]["guid"]) == lh.norm_id(A_ID)
    assert len(new[0]["setups"]) == 1 and lh.active_key(new[0]) == ""
    for rec in lh.records(pc.p):
        if lh.norm_id(rec["guid"]) == lh.norm_id(pc.gid):
            assert not lh.own_setups(rec), "B's own stick got nothing"


def test_a_file_with_no_name_shows_its_date(
    sent: Sent, make_pc: Callable[..., PC]
) -> None:
    pc = make_pc("c10")
    ui = pc.ui
    lh.open_library(ui)
    dev = lh.device_key(ui, NAME)
    open_import(pc, sent.window_file)
    assert not str(wtools.first(lh.read(ui), "libraryPageName").get("text", ""))
    import_main(pc)
    rec = rec_of(pc)
    new = [s for s in rec["setups"] if s.get("origin") != "autosave"]
    assert len(new) == 1 and new[0]["name"] == "", new
    lh.select_device(ui, NAME)
    wtools.click(ui, LIBRARY, f"libraryCaret_{dev}")
    item = lh.wait_has(ui, f"libraryRowName_{new[0]['key']}")
    title = next(i for i in item if i["name"] == f"libraryRowName_{new[0]['key']}")
    assert DATE.fullmatch(str(title["text"])), title


def test_name_description_made_by_and_dates_travel_through_export_and_import(
    make_pc: Callable[..., PC], tmp_path: Path
) -> None:
    pc, dev = start_library(make_pc, "c11")
    ui = pc.ui
    lh.save_configuration(ui, "Cockpit", "A wide description")
    key = lh.key_named(rec_of(pc), "Cockpit")
    lh.select_setup(ui, dev, key)
    out = tmp_path / "cockpit.gmap"
    out.unlink(missing_ok=True)
    pc.p.call("test.answer_dialog", path=str(out))
    lh.press_button(ui, "export")
    wait_until("the file", lambda: bool(pc.p.call("state")) and out.is_file(), 30.0)
    label = ph.gmap(out)["label"]
    assert label["name"] == "Cockpit", label
    assert label["note"] == "A wide description", label
    assert label.get("savedAt"), label
    assert label.get("madeBy", "") == "", label
    # Another PC: the page shows the file's texts; Made by is added.
    other = make_pc("c11b")
    lh.open_library(other.ui)
    rows = open_import(other, out)
    assert wtools.first(rows, "libraryPageName")["text"] == "Cockpit"
    assert wtools.first(rows, "libraryPageDescription")["text"] == "A wide description"
    lh.replace_text(other.ui, "libraryPageMadeBy", "Alex")
    import_main(other)
    got = [
        s
        for r in lh.records(other.p)
        for s in r["setups"]
        if s.get("name") == "Cockpit"
    ]
    assert len(got) == 1, lh.records(other.p)
    assert got[0]["description"] == "A wide description"
    assert got[0]["madeBy"] == "Alex"
    assert str(got[0]["made"])[:10] == str(label["savedAt"])[:10]
    # And on again: Made by travels in the next file.
    again = tmp_path / "again.gmap"
    again.unlink(missing_ok=True)
    other.p.call("test.answer_dialog", path=str(again))
    odev = lh.device_key(other.ui, NAME)
    lh.select_setup(other.ui, odev, got[0]["key"])
    lh.press_button(other.ui, "export")
    wait_until(
        "the second file (the message says: %s)" % lh.says(other.ui),
        lambda: bool(other.p.call("state")) and again.is_file(),
        30.0,
    )
    assert ph.gmap(again)["label"]["madeBy"] == "Alex"


# --- S74: the fold, search, keeping ---------------------------------------------------


def with_autosave(pc: PC, dev: str) -> tuple[str, str]:
    """Two configurations, then Make Active of the first (the program keeps an
    autosave first)."""
    one, two = save_two(pc, dev)
    lh.select_setup(pc.ui, dev, one)
    lh.make_active(pc.ui, "drop")
    wait_until(
        "an autosaved configuration", lambda: bool(lh.autosaves(rec_of(pc))), 30.0
    )
    return one, two


def test_the_fold_is_closed_at_first_counts_right_and_search_opens_it(
    make_pc: Callable[..., PC],
) -> None:
    pc, dev = start_library(make_pc, "c12")
    ui = pc.ui
    with_autosave(pc, dev)
    rec = rec_of(pc)
    auto = lh.autosaves(rec)
    # The device counts its configurations only.
    wtools.wait(
        ui,
        LIBRARY,
        lambda r: any(
            i["name"] == f"libraryRowCount_{dev}"
            and str(i["text"]).startswith("2 configurations")
            for i in r
        ),
        "two configurations, no autosaves counted",
    )
    if not lh.has(ui, f"libraryFold_{dev}"):
        wtools.click(ui, LIBRARY, f"libraryCaret_{dev}")
    lh.wait_has(ui, f"libraryFold_{dev}", "the fold line")
    match = FOLD.search(lh.shown(ui))
    assert match and int(match.group(1)) == len(auto), (lh.shown(ui), len(auto))
    for s in auto:
        assert not lh.has(ui, f"libraryRowName_{s['key']}"), "the fold starts closed"
    # Opened, it shows them with their own names.
    wtools.click_when_still(ui, LIBRARY, f"libraryFold_{dev}")
    lh.wait_has(ui, f"libraryRowName_{auto[0]['key']}", "an autosaved configuration")
    title = str(wtools.first(lh.read(ui), f"libraryRowName_{auto[0]['key']}")["text"])
    # Closed again; a search for its title opens the fold.
    wtools.click_when_still(ui, LIBRARY, f"libraryFold_{dev}")
    lh.wait_gone(ui, f"libraryRowName_{auto[0]['key']}")
    ui.type(LIBRARY, "searchField", title)
    lh.wait_has(ui, f"libraryRowName_{auto[0]['key']}", "the search to open the fold")


def test_keeping_an_autosaved_configuration_makes_it_the_users_own(
    make_pc: Callable[..., PC],
) -> None:
    pc, dev = start_library(make_pc, "c13")
    ui = pc.ui
    with_autosave(pc, dev)
    auto = lh.autosaves(rec_of(pc))
    lh.open_fold(ui, dev)
    lh.select_setup(ui, dev, auto[0]["key"])
    assert "save" in lh.buttons(ui), lh.buttons(ui)  # Save Configuration to Library…
    lh.save_configuration(ui, "Kept one", "Kept for good")
    rec = rec_of(pc)
    kept = [s for s in lh.own_setups(rec) if s["name"] == "Kept one"]
    assert len(kept) == 1 and kept[0]["key"] == auto[0]["key"], rec["setups"]
    assert kept[0]["description"] == "Kept for good"
    assert len(lh.autosaves(rec)) == len(auto) - 1


# --- S78, S79: the tabs --------------------------------------------------------------


def test_the_bindings_tab_lists_what_the_configuration_binds(
    make_pc: Callable[..., PC],
) -> None:
    pc, dev = start_library(make_pc, "c14")
    ui = pc.ui
    lh.save_configuration(ui, "Bound")
    lh.select_setup(ui, dev, lh.key_named(rec_of(pc), "Bound"))
    for tab in ("overview", "bindings", "map", "compare"):
        if tab != "compare":  # the active one has no edits: no Compare tab
            lh.wait_has(ui, f"libraryTab_{tab}", f"the {tab} tab")
    assert not lh.has(ui, "libraryTab_compare")
    wtools.click(ui, LIBRARY, "libraryTab_bindings")
    lh.wait_has(ui, "libraryBindingsFind")
    lh.wait_has(ui, "libraryBindingsMode")
    lh.wait_shown(ui, "Map to vJoy", "the action of the bound inputs")
    wtools.click(ui, LIBRARY, "libraryBindingsFind")
    wt.typed(ui, LIBRARY, "zzzznosuchinput")
    lh.wait_not_shown(ui, "Map to vJoy", "the find box to filter")


def test_the_device_map_tab_shows_the_map_as_stored(
    make_pc: Callable[..., PC],
) -> None:
    # The sender's stick has a map chip with the name "Trigger" on button 1.
    pc = make_pc("c15", sender=True)
    ph.write_device(pc.p, NAME, NAME, pc.gid, [1], module="")
    (pc.folder / "pictures").mkdir(exist_ok=True)
    (pc.folder / "pictures" / "photo.png").write_bytes(ph.png(40, 30))
    (pc.folder / "module.json").write_text(sender_module("photo.png"), "utf-8")
    time.sleep(1.5)
    lh.open_library(pc.ui)
    dev = lh.select_device(pc.ui, NAME)
    lh.save_configuration(pc.ui, "Mapped")
    lh.select_setup(pc.ui, dev, lh.key_named(rec_of(pc), "Mapped"))
    wtools.click(pc.ui, LIBRARY, "libraryTab_map")
    wtools.wait(
        pc.ui,
        LIBRARY,
        lambda r: any(str(i["name"]).startswith("libraryMap") for i in r),
        "the Device Map tab",
    )
    wtools.wait(
        pc.ui,
        LIBRARY,
        lambda r: any(
            i["name"] == "libraryMapLeft" and "Button 1" in str(i["text"]) for i in r
        ),
        "the label box of Button 1 on the map",
    )


def test_the_compare_tab_shows_the_differences_from_the_active_one(
    make_pc: Callable[..., PC],
) -> None:
    pc, dev = start_library(make_pc, "c16")
    ui = pc.ui
    one, two = save_two(pc, dev)  # Two is active and holds button 41 more
    lh.select_setup(ui, dev, one)
    wtools.click(ui, LIBRARY, "libraryTab_compare")
    lh.wait_has(ui, "libraryCompareWith")
    only = lh.wait_has(ui, "libraryOnlyDifferent")
    assert wtools.first(only, "libraryOnlyDifferent")["checked"] is True
    wtools.wait(
        ui,
        LIBRARY,
        lambda r: any(
            re.search(r"\b(Changed|Added|Removed)\b", str(i["text"])) for i in r
        ),
        "a difference tagged Changed, Added or Removed",
    )
    assert "Bindings" in lh.shown(ui)
    few = len(lh.read(ui))
    wtools.click(ui, LIBRARY, "libraryOnlyDifferent")
    wtools.wait(
        ui,
        LIBRARY,
        lambda r: (
            not wtools.first(r, "libraryOnlyDifferent")["checked"] and len(r) > few
        ),
        "the same rows too, once 'Only what's different' is off",
    )
    # The active one has a Compare tab only while it has edits (S78).
    lh.select_setup(ui, dev, two)
    assert not lh.has(ui, "libraryTab_compare")
    reload(pc, (41, 42))
    lh.wait_shown(ui, lh.EDITED)
    lh.wait_has(ui, "libraryTab_compare", "Compare on the edited active one")


# --- S80: Edit Bindings ---------------------------------------------------------------


def test_edit_bindings_opens_device_bindings_and_for_a_stored_one_make_active(
    make_pc: Callable[..., PC],
) -> None:
    pc, dev = start_library(make_pc, "c17")
    ui = pc.ui
    one, two = save_two(pc, dev)
    # A stored one: Make Active comes first.
    lh.select_setup(ui, dev, one)
    lh.press_button(ui, "editBindings")
    lh.wait_page(ui, "active")
    ui.press(LIBRARY, "libraryButton_cancel")
    lh.wait_page_closed(ui, "active")
    assert lh.active_key(rec_of(pc)) == two
    # The active one: Device Bindings of the stick opens at once.
    lh.select_setup(ui, dev, two)
    lh.press_button(ui, "editBindings")
    main = ch.main_title(pc.p)
    wtools.wait(
        ui,
        main,
        lambda r: any(
            i["name"] == "rowName" and re.search(r"\b3\b", str(i["text"])) for i in r
        ),
        "Device Bindings of the stick",
    )


# --- S77: pages ----------------------------------------------------------------------


def test_pages_go_back_with_back_and_esc_and_ask_when_something_was_typed(
    make_pc: Callable[..., PC],
) -> None:
    pc, _dev = start_library(make_pc, "c18")
    ui = pc.ui
    lh.press_button(ui, "save")
    lh.wait_page(ui, "save")
    ui.press(LIBRARY, "libraryPageBack")
    lh.wait_page_closed(ui, "save")
    lh.press_button(ui, "save")
    lh.wait_page(ui, "save")
    wtools.key(ui, LIBRARY, "Esc")
    lh.wait_page_closed(ui, "save")
    # Typed text: Back asks first; the answer leaves and nothing is stored.
    lh.press_button(ui, "save")
    lh.wait_page(ui, "save")
    ui.type(LIBRARY, "libraryPageName", "Typed")
    ui.press(LIBRARY, "libraryPageBack")
    items = wtools.wait(
        ui,
        LIBRARY,
        lambda r: any(str(i["text"]) in LEAVE_ASKS for i in r),
        "the question about the typed text",
    )
    assert lh.has(ui, "libraryPage_save"), "the page waits for the answer"
    answer = next(str(i["text"]) for i in items if str(i["text"]) in LEAVE_ASKS)
    ui.press(LIBRARY, answer)
    lh.wait_page_closed(ui, "save")
    for rec in lh.records(pc.p):
        assert not lh.own_setups(rec), "the typed page was left: nothing stored"


def test_delete_and_f2_do_nothing_while_a_page_is_open(
    make_pc: Callable[..., PC],
) -> None:
    pc, dev = start_library(make_pc, "c19")
    ui = pc.ui
    lh.save_configuration(ui, "Keep me")
    key = lh.key_named(rec_of(pc), "Keep me")
    lh.select_setup(ui, dev, key)
    lh.press_button(ui, "save")
    lh.wait_page(ui, "save")
    wtools.key(ui, LIBRARY, "Delete", item=f"libraryRow_{key}")
    wtools.key(ui, LIBRARY, "F2", item=f"libraryRow_{key}")
    time.sleep(0.5)
    items = lh.read(ui)
    assert not wtools.named_all(items, "libraryNameField"), "F2 started a rename"
    assert not [
        i for i in items if i.get("popup") and "delete" in str(i["text"]).lower()
    ], "Delete asked a question"
    assert lh.key_named(rec_of(pc), "Keep me") == key
    ui.press(LIBRARY, "libraryButton_cancel")
    lh.wait_page_closed(ui, "save")


# --- S75: the Home card's menu --------------------------------------------------------


def test_the_home_cards_menu_opens_the_save_page(make_pc: Callable[..., PC]) -> None:
    pc = make_pc("c20")
    ui = pc.ui
    wtools.resize(ui, ch.main_title(pc.p), 1000, 2400)
    rows = ch.open_menu(ui, pc.p, NAME)
    entries = ch.menu_texts(rows)
    if SAVE_ITEM not in entries:
        # It may sit in a submenu: open each heading until it shows.
        for head in [t for t in entries if t[:1] in "▸▾"]:
            ch.open_submenu(ui, pc.p, head[2:])
            if SAVE_ITEM in ch.menu_texts(ch.popup(ui, pc.p)):
                break
    assert SAVE_ITEM in ch.menu_texts(ch.popup(ui, pc.p)), entries
    ch.choose(ui, pc.p, SAVE_ITEM)
    ui.wait(LIBRARY, lambda r: True, "the Device Library window")
    lh.wait_page(ui, "save")
