# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Edits a person made are never lost by the Device Library (D-LIB-CONFIGS;
10 S72-S82): the faults two reviews found, driven on the real program the way
a person uses it (see test_library_configurations.py for how the sticks,
profiles and pages are made). Each test names the spec statement it holds."""

# ruff: noqa: F811 - the fixtures come from test_share_devices.py

from __future__ import annotations

import json
import time
from collections.abc import Callable

import pytest

from . import library_helpers as lh
from . import pack_helpers as ph
from . import wtools
from .harness import idle, next_second
from .library_helpers import LIBRARY, wait_until
from .test_library_configurations import (
    buttons_now,
    rec_of,
    reload,
    save_two,
    start_library,
    wires,
)
from .test_share_devices import (  # noqa: F401 - the fixtures are used by name
    A_ID,
    NAME,
    PC,
    make_pc,
    sender_module,
    still_row,
)

BASE = [3, 40]


def rewire(pc: PC, extra: tuple[int, ...] = (), *, none: bool = False) -> None:
    """The open profile's file is written with these wires (none: no wire at
    all) and loaded again."""
    if pc.p.call("state").get("unsaved"):
        pc.p.call("profile.save")
    wl = [] if none else wires(pc, extra)
    pc.prof.write_text(ph.profile_xml(wl, (("Default", ""),)), encoding="utf-8")
    pc.p.call("profile.load", path=str(pc.prof))
    want = [] if none else sorted({3, 40, *extra})
    wait_until("the profile's wires", lambda: buttons_now(pc) == want)


def names(pc: PC) -> list[str]:
    return sorted(str(s.get("name", "")) for s in lh.own_setups(rec_of(pc)))


def edited_names(pc: PC) -> list[str]:
    return [n for n in names(pc) if n.endswith("(edited)")]


def active_name(pc: PC) -> str:
    rec = rec_of(pc)
    key = lh.active_key(rec)
    return next((str(s.get("name", "")) for s in rec["setups"] if s["key"] == key), "")


def edited_shown(pc: PC, dev: str, what: str) -> None:
    """The device's rows opened, until a row says 'edited since saved'."""
    keys = [s["key"] for s in rec_of(pc)["setups"]]
    if not any(lh.has(pc.ui, f"libraryRowName_{k}") for k in keys):
        wtools.click(pc.ui, LIBRARY, f"libraryCaret_{dev}")
    lh.wait_shown(pc.ui, lh.EDITED, what)


def make_key_active(pc: PC, dev: str, key: str, edits: str = "") -> None:
    lh.select_setup(pc.ui, dev, key)
    lh.make_active(pc.ui, edits)


def empty_then_edited(pc: PC, dev: str) -> tuple[str, str]:
    """ "Other" (the base wires) and "Empty" (the stick has no bindings) are
    saved, "Empty" active; then bindings are made (button 41): the stick is
    edited. Returns the keys of Other and Empty."""
    lh.save_configuration(pc.ui, "Other")
    next_second(pc.p)
    rewire(pc, none=True)
    lh.save_configuration(pc.ui, "Empty")
    rec = rec_of(pc)
    assert lh.active_key(rec) == lh.key_named(rec, "Empty")
    reload(pc, (41,))
    edited_shown(pc, dev, "'edited since saved' after the bindings")
    return lh.key_named(rec, "Other"), lh.key_named(rec, "Empty")


@pytest.mark.parametrize("choice", ["new", "replace"])
def test_1_bindings_made_since_a_configuration_with_none_are_kept(
    make_pc: Callable[..., PC], choice: str
) -> None:
    """S81, S82: a configuration saved when the stick had no bindings; bindings
    are made; Make Active of another with 'new' keeps them as 'Empty (edited)',
    with 'replace' keeps them in 'Empty' and the old contents as an autosave."""
    pc, dev = start_library(make_pc, "e1" + choice)
    other, empty = empty_then_edited(pc, dev)
    make_key_active(pc, dev, other, choice)
    wait_until("Other's bindings", lambda: buttons_now(pc) == BASE, 30.0)
    rec = rec_of(pc)
    assert lh.active_key(rec) == other
    if choice == "new":
        assert edited_names(pc) == ["Empty (edited)"], names(pc)
        stored = lh.key_named(rec, "Empty (edited)")
    else:
        assert edited_names(pc) == [], names(pc)
        stored = empty
        text = json.dumps(lh.autosaves(rec))
        assert "before replacing" in text, text
    make_key_active(pc, dev, stored)
    wait_until("the kept bindings", lambda: buttons_now(pc) == [3, 40, 41], 30.0)


def test_2_the_profile_it_was_made_from_is_gone(make_pc: Callable[..., PC]) -> None:
    """S81: the profile the active configuration came from is not here any
    more: Make Active with 'new' works and the edits are kept (with the open
    profile's bindings). S82: with that profile gone its bindings can't be
    compared, so the edit shown is one of the stick's settings (user,
    2026-12-19: "keep the program as is and fix the test")."""
    pc, dev = start_library(make_pc, "e2")
    one, two = save_two(pc, dev)
    other = pc.home / "c profile.xml"
    other.write_text(
        ph.profile_xml(wires(pc, (50,)), (("Default", ""),)), encoding="utf-8"
    )
    if pc.p.call("state").get("unsaved"):
        pc.p.call("profile.save")
    pc.p.call("profile.load", path=str(other))
    gone, pc.prof = pc.prof, other
    wait_until("the other profile", lambda: buttons_now(pc) == [3, 40, 50])
    gone.unlink()
    # The stick's settings are edited: a picture and a map chip in its module.
    (pc.folder / "pictures").mkdir(exist_ok=True)
    (pc.folder / "pictures" / "photo.png").write_bytes(ph.png(40, 30))
    module = sender_module("photo.png").replace(A_ID.upper(), pc.gid.upper())
    (pc.folder / "module.json").write_text(module, "utf-8")
    edited_shown(pc, dev, "'edited since saved' with the profile gone")
    make_key_active(pc, dev, one, "new")
    wait_until("One's bindings", lambda: buttons_now(pc) == BASE, 30.0)
    assert edited_names(pc) == ["Two (edited)"], names(pc)
    assert lh.active_key(rec_of(pc)) == one
    make_key_active(pc, dev, lh.key_named(rec_of(pc), "Two (edited)"))
    wait_until("the edits", lambda: buttons_now(pc) == [3, 40, 50], 30.0)


def test_3_undo_then_redo_of_make_active_with_new_makes_one_edited_one(
    make_pc: Callable[..., PC],
) -> None:
    """S81, S82: Undo puts the earlier configuration back; Redo does it again
    without a second '(edited)' configuration."""
    pc, dev = start_library(make_pc, "e3")
    other, empty = empty_then_edited(pc, dev)
    make_key_active(pc, dev, other, "new")
    assert edited_names(pc) == ["Empty (edited)"], names(pc)
    pc.ui.press(LIBRARY, "undoBarUndo")
    wait_until("Empty active again", lambda: lh.active_key(rec_of(pc)) == empty, 30.0)
    pc.ui.press(LIBRARY, "undoBarRedo")
    wait_until("Other active", lambda: lh.active_key(rec_of(pc)) == other, 30.0)
    idle(pc.p)
    assert edited_names(pc) == ["Empty (edited)"], names(pc)


def menu_click(pc: PC, menu: str, entry: str) -> None:
    ui = pc.ui
    bar = next(
        i
        for i in lh.read(ui)
        if i["text"] == menu and not i.get("popup") and i["kind"] == "button"
    )
    wtools.click(ui, LIBRARY, wtools.centre(bar))
    row = still_row(
        ui,
        LIBRARY,
        lambda i: bool(i.get("popup")) and i["kind"] == "button" and i["text"] == entry,
        f"{menu} > {entry}",
    )
    wtools.click(ui, LIBRARY, wtools.centre(row))


def test_4_autosave_limit_one_keeps_the_active_and_the_undo_target(
    make_pc: Callable[..., PC],
) -> None:
    """S82: the limit never removes the active configuration nor the one
    Undo of the last Make Active goes back to."""
    pc, dev = start_library(make_pc, "e4")
    ui = pc.ui
    menu_click(pc, "Settings", "Device Library Settings…")
    lh.wait_page(ui, "settings")
    wtools.set_value(ui, LIBRARY, "librarySettingsKeep", 1)
    ui.press(LIBRARY, "libraryButton_main")
    lh.wait_page_closed(ui, "settings")
    one, two = save_two(pc, dev)
    make_key_active(pc, dev, one, "drop")
    wait_until("an autosave", lambda: bool(lh.autosaves(rec_of(pc))), 30.0)
    auto = lh.autosaves(rec_of(pc))[-1]["key"]
    lh.open_fold(ui, dev)
    make_key_active(pc, dev, auto, "drop")
    wait_until("the autosave active", lambda: lh.active_key(rec_of(pc)) == auto, 30.0)
    make_key_active(pc, dev, two, "drop")
    wait_until("Two active", lambda: lh.active_key(rec_of(pc)) == two, 30.0)
    ui.press(LIBRARY, "undoBarUndo")
    wait_until(
        "the autosaved configuration active again",
        lambda: lh.active_key(rec_of(pc)) == auto,
        30.0,
    )
    assert any(s["key"] == auto for s in rec_of(pc)["setups"])


def test_5_clear_setup_leaves_none_active_and_undo_brings_the_mark_back(
    make_pc: Callable[..., PC],
) -> None:
    """S82: clearing the stick's setup leaves no active configuration but
    keeps the configurations; Undo puts the mark back."""
    pc, dev = start_library(make_pc, "e5")
    ui = pc.ui
    one, two = save_two(pc, dev)
    assert lh.active_key(rec_of(pc)) == two
    lh.select_device(ui, NAME)
    lh.press_button(ui, "clear")
    lh.wait_has(ui, "confirmAction", "the question")
    ui.press(LIBRARY, "confirmAction")
    wait_until("no active one", lambda: lh.active_key(rec_of(pc)) == "", 30.0)
    keys = {s["key"] for s in rec_of(pc)["setups"]}
    assert {one, two} <= keys, keys
    ui.press(LIBRARY, "undoBarUndo")
    wait_until("the mark back", lambda: lh.active_key(rec_of(pc)) == two, 30.0)


def holds_bindings(pc: PC, key: str) -> bool:
    rec = rec_of(pc)
    held = next(s for s in rec["setups"] if s["key"] == key).get("holds", [])
    return any("binding" in str(h).lower() for h in held)


def test_6_the_save_page_never_drops_the_bindings_pressed_at_once(
    make_pc: Callable[..., PC],
) -> None:
    """S75: the main button pressed at once keeps the open profile's bindings;
    'No bindings' stores none and the page's words follow the choice."""
    pc, dev = start_library(make_pc, "e6")
    ui = pc.ui
    lh.press_button(ui, "save")
    lh.wait_page(ui, "save")
    try:
        ui.press(LIBRARY, "libraryButton_main")  # at once, before the profiles
    except Exception:  # noqa: BLE001 - the button may not be pressable yet
        pass
    deadline = time.monotonic() + 2.0
    while time.monotonic() < deadline and lh.has(ui, "libraryPage_save"):
        time.sleep(0.2)
    if lh.has(ui, "libraryPage_save"):
        lh.wait_not_shown(ui, "Checking…")
        ui.press(LIBRARY, "libraryButton_main")
    lh.wait_page_closed(ui, "save")
    first = [s for s in rec_of(pc)["setups"]]
    assert len(first) == 1
    assert holds_bindings(pc, first[0]["key"]), first
    # 'No bindings'.
    next_second(pc.p)
    lh.press_button(ui, "save")
    lh.wait_page(ui, "save")
    lh.wait_shown(ui, "Bindings ·", "the page says it holds bindings")
    wtools.set_value(ui, LIBRARY, "libraryPageProfile", "No bindings")
    lh.wait_not_shown(ui, "Bindings ·", "the words to follow 'No bindings'")
    lh.wait_shown(ui, "It becomes the active configuration")
    ui.press(LIBRARY, "libraryButton_main")
    lh.wait_page_closed(ui, "save")
    newest = next(s for s in rec_of(pc)["setups"] if s["key"] != first[0]["key"])
    assert not holds_bindings(pc, newest["key"]), newest


def test_7_make_active_page_open_while_the_stick_is_edited(
    make_pc: Callable[..., PC],
) -> None:
    """S81: the edits made while the page is open are asked about, and the
    change works."""
    pc, dev = start_library(make_pc, "e7")
    ui = pc.ui
    one, two = save_two(pc, dev)
    lh.select_setup(ui, dev, one)
    lh.press_button(ui, "active")
    lh.wait_page(ui, "active")
    lh.wait_not_shown(ui, "Checking…")
    assert not lh.has(ui, "libraryEdits_new")
    reload(pc, (41, 42))
    lh.wait_has(ui, "libraryEdits_new", "the edits question after the edit")
    wtools.click(ui, LIBRARY, "libraryEdits_new")
    ui.press(LIBRARY, "libraryButton_main")
    lh.wait_page_closed(ui, "active", 30.0)
    wait_until("One's bindings", lambda: buttons_now(pc) == BASE, 30.0)
    assert edited_names(pc) == ["Two (edited)"], names(pc)
    assert lh.active_key(rec_of(pc)) == one


def list_texts(pc: PC) -> list[str]:
    """The texts of the rows shown inside the Bindings list."""
    items = lh.read(pc.ui)
    lst = wtools.first(items, "libraryBindingsList")
    x0, y0 = lst["x"], lst["y"]
    x1, y1 = x0 + lst["width"], y0 + lst["height"]
    return [
        str(i["text"])
        for i in items
        if i.get("text")
        and x0 <= i["x"] < x1
        and y0 <= i["y"] < y1
        and i["name"] != "libraryBindingsList"
    ]


def test_8_the_bindings_tab_keeps_its_place_after_a_refresh(
    make_pc: Callable[..., PC],
) -> None:
    """S78: a refresh of the list (the open profile changed) does not send the
    Bindings tab back to the top."""
    pc, dev = start_library(make_pc, "e8")
    ui = pc.ui
    many = tuple(range(41, 101))
    reload(pc, many)
    lh.save_configuration(ui, "Many")
    lh.select_setup(ui, dev, lh.key_named(rec_of(pc), "Many"))
    wtools.click(ui, LIBRARY, "libraryTab_bindings")
    lh.wait_has(ui, "libraryBindingsList")
    top = list_texts(pc)
    lst = wtools.first(lh.read(ui), "libraryBindingsList")
    x = lst["x"] + lst["width"] - 4
    wtools.drag(ui, LIBRARY, [x, lst["y"] + 8], [x, lst["y"] + lst["height"] // 2])
    wait_until("the list to scroll", lambda: list_texts(pc) != top)
    before = list_texts(pc)
    # A change of the open profile refreshes the Library.
    reload(pc, (*many, 101))
    idle(pc.p)
    assert list_texts(pc) == before, (before, list_texts(pc))
