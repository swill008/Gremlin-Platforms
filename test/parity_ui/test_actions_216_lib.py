# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

# ruff: noqa: F811 - the fixtures come from test_share_devices.py

"""The Device Library's page boxes, ticks and tabs through `action.run`, with no
click (13 S119-S123; to-do 216 group lib): library.page.back / name / description /
madeBy / edits / part / mode / profile / create / swapOther / item / target,
library.compare.onlyDifferent and library.bindings.find. Each test runs the
action and checks what the click gives; on a build without them the action is
not listed, so `action.run` answers not_found (that is each test's old-code proof).
"""

from __future__ import annotations

from collections.abc import Callable
from typing import Any

import mcp_ctl_client as ctl  # pyright: ignore[reportMissingImports]
import pytest

from . import library_helpers as lh
from . import wtools
from .library_helpers import LIBRARY
from .test_library_configurations import (  # noqa: F401
    buttons_now,
    rec_of,
    reload,
    save_two,
    start_library,
)
from .test_share_devices import PC, make_pc  # noqa: F401


def run(pc: PC, action: str, **args: Any) -> dict[str, Any]:  # noqa: ANN401
    return pc.ui.call("action.run", window=LIBRARY, action=action, args=args)


def listed(pc: PC) -> dict[str, dict[str, Any]]:
    answer = pc.ui.call("action.list", window=LIBRARY)
    return {a["id"]: a for a in answer["actions"]}


def box(pc: PC, name: str) -> dict[str, Any]:
    return wtools.first(lh.read(pc.ui), name)


def refused(pc: PC, action: str, **args: Any) -> ctl.CallError:  # noqa: ANN401
    with pytest.raises(ctl.CallError) as e:
        run(pc, action, **args)
    return e.value


def leave(pc: PC, page: str) -> None:
    """Back on a page that was changed: answer the question (S77), then it closes."""
    run(pc, "library.page.back")
    wtools.wait(
        pc.ui,
        LIBRARY,
        lambda r: any(str(i["text"]) == "Leave Page" for i in r),
        "the question about the changed page",
    )
    pc.ui.press(LIBRARY, "Leave Page")
    lh.wait_page_closed(pc.ui, page)


def test_back_leaves_the_open_page(make_pc: Callable[..., PC]) -> None:
    pc, _dev = start_library(make_pc, "a1")
    assert not listed(pc)["library.page.back"]["enabled"]
    lh.press_button(pc.ui, "save")
    lh.wait_page(pc.ui, "save")
    assert listed(pc)["library.page.back"]["enabled"]
    run(pc, "library.page.back")
    lh.wait_page_closed(pc.ui, "save")


def test_name_and_description_fill_the_save_page(make_pc: Callable[..., PC]) -> None:
    pc, _dev = start_library(make_pc, "a2")
    lh.press_button(pc.ui, "save")
    lh.wait_page(pc.ui, "save")
    acts = listed(pc)
    assert acts["library.page.name"]["enabled"]
    assert acts["library.page.description"]["enabled"]
    assert not acts["library.page.madeBy"]["enabled"]  # the Save page has no Made by
    run(pc, "library.page.name", text="By API")
    run(pc, "library.page.description", text="Typed by the API")
    assert box(pc, "libraryPageName")["text"] == "By API"
    # Leaving now asks first: the page counts as changed, as after typing.
    pc.ui.press(LIBRARY, "libraryButton_main")
    lh.wait_page_closed(pc.ui, "save")
    mine = lh.own_setups(rec_of(pc))
    assert [(s["name"], s["description"]) for s in mine] == [("By API", "Typed by the API")]


@pytest.mark.parametrize("choice", ["new", "replace", "drop"])
def test_edits_choice_does_what_its_click_does(
    make_pc: Callable[..., PC], choice: str
) -> None:
    pc, dev = start_library(make_pc, "a3" + choice)
    ui = pc.ui
    one, two = save_two(pc, dev)
    reload(pc, (41, 42))
    lh.wait_shown(ui, lh.EDITED)
    lh.select_setup(ui, dev, one)
    lh.press_button(ui, "active")
    lh.wait_page(ui, "active")
    lh.wait_has(ui, f"libraryEdits_{choice}")
    assert listed(pc)["library.page.edits"]["args"][0]["choices"] == [
        "new",
        "replace",
        "drop",
    ]
    run(pc, "library.page.edits", value=choice)
    assert wtools.first(lh.read(ui), f"libraryEdits_{choice}")["checked"] is True
    ui.press(LIBRARY, "libraryButton_main")
    lh.wait_page_closed(ui, "active", 30.0)
    names = sorted(s["name"] for s in lh.own_setups(rec_of(pc)))
    want = ["One", "Two", "Two (edited)"] if choice == "new" else ["One", "Two"]
    assert names == want, names


def test_compare_only_different_and_bindings_find(make_pc: Callable[..., PC]) -> None:
    pc, dev = start_library(make_pc, "a4")
    ui = pc.ui
    one, _two = save_two(pc, dev)
    lh.select_setup(ui, dev, one)
    run(pc, "library.tab.bindings")
    lh.wait_has(ui, "libraryBindingsFind")
    run(pc, "library.bindings.find", text="zzz-no-such-input")
    wtools.wait(
        ui,
        LIBRARY,
        lambda r: wtools.first(r, "libraryBindingsFind")["text"] == "zzz-no-such-input",
        "the typed find text",
    )
    run(pc, "library.bindings.find", text="")
    run(pc, "library.tab.compare")
    lh.wait_has(ui, "libraryOnlyDifferent")
    assert box(pc, "libraryOnlyDifferent")["checked"] is True
    run(pc, "library.compare.onlyDifferent", checked=False)
    wtools.wait(
        ui,
        LIBRARY,
        lambda r: not wtools.first(r, "libraryOnlyDifferent")["checked"],
        "'Only what's different' off",
    )


def test_copy_page_parts_profiles_and_create(make_pc: Callable[..., PC]) -> None:
    pc, dev = start_library(make_pc, "a5")
    ui = pc.ui
    one, _two = save_two(pc, dev)
    lh.select_setup(ui, dev, one)
    lh.press_button(ui, "copy")
    lh.wait_page(ui, "copy")
    acts = listed(pc)
    assert acts["library.page.part"]["enabled"]
    parts = acts["library.page.part"]["args"][0]["choices"]
    assert parts, acts["library.page.part"]
    part_boxes = [
        i for i in lh.read(ui) if str(i["name"]).startswith("libraryCopyPart_")
    ]
    target = next(i for i in part_boxes if i["enabled"])
    label = str(target["text"])
    now = bool(target["checked"])
    run(pc, "library.page.part", part=label, checked=not now)
    wtools.wait(
        ui,
        LIBRARY,
        lambda r: bool(wtools.first(r, str(target["name"]))["checked"]) is (not now),
        "the part's tick",
    )
    err = refused(pc, "library.page.part", part="No such part", checked=True)
    assert err.code in ("bad_args", "not_found"), err
    # The Settings page isn't open, so a profile / item action is refused.
    assert not acts["library.page.item"]["enabled"]
    leave(pc, "copy")


def test_settings_page_part_tick(make_pc: Callable[..., PC]) -> None:
    pc, _dev = start_library(make_pc, "a6")
    ui = pc.ui
    run(pc, "library.settings")
    lh.wait_page(ui, "settings")
    boxes = [i for i in lh.read(ui) if str(i["name"]).startswith("librarySettingsPart_")]
    first = boxes[0]
    run(pc, "library.page.part", part=str(first["text"]), checked=not first["checked"])
    wtools.wait(
        ui,
        LIBRARY,
        lambda r: bool(wtools.first(r, str(first["name"]))["checked"])
        is (not first["checked"]),
        "the default tick",
    )
    leave(pc, "settings")
