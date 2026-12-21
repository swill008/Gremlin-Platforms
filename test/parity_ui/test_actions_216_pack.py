# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""To-do 216 (13 S119-S123): the Device Pack ticks and device boxes, the Live
Log's Log and Show boxes and the Search window's "?" mark have actions. Each
test runs the action through `action.run` and reads the result a click gives
(the same window reads as test_device_pack_window.py, test_live_log_view.py and
test_search_help_mark.py). On a build without the action `action.run` answers
`not_found` and the test fails."""

from __future__ import annotations

from pathlib import Path
from typing import Any

from behaviour.harness import Program  # pyright: ignore[reportMissingImports]

from . import pack_helpers as ph
from . import test_live_log_view as ll
from . import wtools
from .harness import Ui, named
from .test_device_pack_window import (  # noqa: F401 - pytest fixtures and helpers
    HOME_COMBO,
    STICK,
    exported,
    pack,
)

PACK = ph.TITLE


def run(ui: Ui, window: str, action: str, **args: Any) -> dict[str, Any]:
    answer = ui.call("action.run", window=window, action=action, args=args)
    assert answer["ran"] is True, answer
    return answer


def listed(ui: Ui, window: str) -> dict[str, dict[str, Any]]:
    return {a["id"]: a for a in ui.call("action.list", window=window)["actions"]}


# --- Device Pack ---------------------------------------------------------------


def test_export_device_and_mode_ticks_by_action(
    program: Program, ui: Ui, pack: Path
) -> None:
    ph.open_window(ui)
    actions = listed(ui, PACK)
    assert STICK in actions["devicePack.export.device"]["args"][0]["choices"]
    run(ui, PACK, "devicePack.export.device", value=STICK)
    items = ph.wait_rows(
        ui,
        lambda r: any(i["name"].startswith("exportMode:") for i in r),
        "the modes of the stick",
    )
    modes = ph.export_modes(items)
    assert modes and all(modes.values()), modes
    mode = sorted(modes)[0]
    choices = listed(ui, PACK)["devicePack.export.mode"]["args"][0]["choices"]
    assert mode in choices
    run(ui, PACK, "devicePack.export.mode", row=mode, checked=False)
    items = ph.wait_rows(
        ui, lambda r: ph.export_modes(r).get(mode) is False, f"{mode} unticked"
    )
    assert named(items, f"exportMode:{mode}")["action"] == "devicePack.export.mode"  # type: ignore[index]
    run(ui, PACK, "devicePack.export.mode", row=mode, checked=True)
    ph.wait_rows(ui, lambda r: ph.export_modes(r).get(mode) is True, f"{mode} ticked")


def test_import_section_and_row_ticks_and_device_by_action(
    program: Program, ui: Ui, pack: Path
) -> None:
    stick = exported(ui, program)
    ph.open_window(ui)
    items = ph.open_file(ui, program, stick)
    title = "Input module"
    assert title in ph.sections(items)
    assert ph.section_tick(items, title)["checked"]
    actions = listed(ui, PACK)
    assert title in actions["devicePack.import.section"]["args"][0]["choices"]
    run(ui, PACK, "devicePack.import.section", row=title, checked=False)
    ph.wait_rows(
        ui, lambda r: not ph.section_tick(r, title)["checked"], f"{title} unticked"
    )
    rows = actions["devicePack.import.row"]["args"][0]["choices"]
    mine = [r for r in rows if r.startswith(title + " / ")]
    if mine:
        run(ui, PACK, "devicePack.import.row", row=mine[0], checked=True)
    run(ui, PACK, "devicePack.import.section", row=title, checked=True)
    ph.wait_rows(
        ui, lambda r: ph.section_tick(r, title)["checked"], f"{title} ticked again"
    )
    # The device box ("Put it on") is the existing-device target's.
    assert named(ph.rows(ui), HOME_COMBO)["value"] == STICK  # type: ignore[index]
    assert STICK in actions["devicePack.import.device"]["args"][0]["choices"]
    run(ui, PACK, "devicePack.import.device", value=STICK)
    assert named(ph.rows(ui), "packTargetName")["text"] == STICK  # type: ignore[index]


# --- Live Log ------------------------------------------------------------------


def test_live_log_log_and_show_boxes_by_action(program: Program, ui: Ui) -> None:
    ll._open_debug(program, ui)
    actions = listed(ui, ll.TITLE)
    assert "Events" in actions["liveLog.debug.file"]["args"][0]["choices"]
    run(ui, ll.TITLE, "liveLog.debug.file", value="Events")
    wtools.wait(
        ui,
        ll.TITLE,
        lambda i: ll._box(i, ll.LOG_BOX)["text"] == "Events",
        "the Log box on Events",
    )
    run(ui, ll.TITLE, "liveLog.debug.level", value="Error")
    wtools.wait(
        ui,
        ll.TITLE,
        lambda i: ll._box(i, ll.SHOW_BOX)["text"] == "Error",
        "the Show box on Error",
    )
    run(ui, ll.TITLE, "liveLog.debug.level", value="All")
    run(ui, ll.TITLE, "liveLog.debug.file", value="System")
    wtools.wait(
        ui,
        ll.TITLE,
        lambda i: ll._box(i, ll.SHOW_BOX)["text"] == "All",
        "the Show box on All",
    )


def test_live_log_trace_show_box_by_action(program: Program, ui: Ui) -> None:
    ui.open("debug.liveLog", ll.TITLE)
    assert listed(ui, ll.TITLE)["liveLog.trace.show"]["args"][0]["choices"] == [
        "All",
        "Warnings",
    ]
    ui.press(ll.TITLE, "Trace")
    run(ui, ll.TITLE, "liveLog.trace.show", value="Warnings")
    wtools.wait(
        ui,
        ll.TITLE,
        lambda i: any(r["kind"] == "field" and r["text"] == "Warnings" for r in i),
        "the Trace Show box on Warnings",
    )
    run(ui, ll.TITLE, "liveLog.trace.show", value="All")


# --- Search --------------------------------------------------------------------


def test_search_help_mark_by_action(program: Program, ui: Ui) -> None:
    title = "Search"
    ui.open("tools.search", title)
    assert "search.help" in listed(ui, title)

    def shown(r: list[Any]) -> bool:
        return any("Look for one thing only" in str(i.get("text", "")) for i in r)

    run(ui, title, "search.help", checked=True)
    wtools.wait(ui, title, shown, "the how-to-search list")
    run(ui, title, "search.help", checked=False)
    wtools.wait(ui, title, lambda r: not shown(r), "the list closed")
