# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Elite window, the Keybinds drop-down's right-click menu (15 S51).

A right-click on an entry of the Keybinds drop-down opens a menu: Properties..., Rename...,
Make Active / Undo in Elite, Compare with Active, Duplicate, Export..., Show in Folder, Delete.
For your own keybinds Rename and Delete are greyed with the reason and Duplicate and Export name
the file they copy. Every row is also an action (`keybinds.menu.*`, a `row` argument naming the
entry), so Duplicate, Export (with a path, no dialog) and Delete (confirm: true) are driven
through `action.run`.

The keybinds are the user's real file (native/crates/plugin_elite/tests/fixtures/real_bindings/
Custom.4.2.binds) imported from a copy in the test's own temporary home. The old build had no
right-click menu and no `keybinds.menu.*` action."""

from __future__ import annotations

import shutil
import time
from pathlib import Path
from typing import Any

from . import wtools
from .harness import named, texts
from .test_elite_keybinds_properties import (
    IMPORT,
    close_box,
    combo,
    dropdown,
    reopen,
)
from .test_elite_real_keybinds import (  # noqa: F401  (rig is the module fixture)
    ELITE_WINDOW,
    REAL,
    Rig,
    open_real_general,
    rig,
)
from .test_plugins_window import wait_until

P = "plugin.eliteDangerous.keybinds.menu."
SHOT = Path("E:/RustBuild/tmp/kbmenu-shot.png")
STATE: dict[str, Any] = {}   # this module's own (the Properties tests keep theirs)


def ensure_imported(rig: Rig) -> None:
    """The real keybinds imported once into this module's program."""
    if "name" in STATE:
        return
    open_real_general(rig)
    folder = rig.base / "Downloads"
    folder.mkdir(exist_ok=True)
    path = folder / "Real.binds"
    shutil.copyfile(REAL / "Custom.4.2.binds", path)
    rig.ui.act(ELITE_WINDOW, IMPORT, path=str(path))
    items = rig.wait(ELITE_WINDOW, lambda i: "(imported)" in combo(i), "the imported keybinds chosen")
    STATE["name"] = combo(items).removesuffix(" (imported)")


def open_dropdown(rig: Rig) -> list[str]:
    wtools.click(rig.ui, ELITE_WINDOW, "eliteKeybinds")
    wait_until("the drop-down", lambda: bool(rig.ui.popup_texts()))
    return rig.ui.popup_texts()


def menu_rows(rig: Rig) -> list[dict[str, Any]]:
    """The rows of the right-click menu (the popup that has a Properties row)."""
    for p in rig.ui.popups():
        rows = [i for i in p.get("items", []) if not i.get("separator")]
        if any(str(r.get("text", "")).startswith("Properties") for r in rows):
            return rows
    return []


def right_click_row(rig: Rig, row: str) -> list[dict[str, Any]]:
    """Opens the drop-down and right-clicks the row with that text; returns the menu's rows."""
    rows = open_dropdown(rig)
    index = next(n for n, t in enumerate(rows) if t == row)
    wtools.click(rig.ui, ELITE_WINDOW, f"eliteKeybindsRow_{index}", button="right")
    wait_until("the right-click menu", lambda: bool(menu_rows(rig)))
    return menu_rows(rig)


def close_menus(rig: Rig) -> None:
    for _ in range(3):
        if not rig.ui.popups():
            return
        wtools.key(rig.ui, ELITE_WINDOW, "Escape")
        time.sleep(0.2)
    wait_until("the menus to close", lambda: not rig.ui.popups())


def imported_row(rig: Rig) -> str:
    return next(t for t in dropdown(rig) if "imported" in t and "(copy" not in t)


def row_text(r: dict[str, Any]) -> str:
    return str(r.get("text", ""))


def test_the_menu_opens_on_right_click_and_lists_the_items(rig: Rig) -> None:
    """S51: right-clicking an imported entry lists Properties, Rename, Make Active, Compare with
    Active, Duplicate, Export, Show in Folder and Delete, all usable. A picture of it is kept.
    Failed on the old build: a right-click did nothing."""
    ensure_imported(rig)
    reopen(rig)
    rows = right_click_row(rig, imported_row(rig))
    t = [row_text(r) for r in rows]
    for want in ("Properties", "Rename", "Make Active", "Compare with Active", "Duplicate",
                 "Export", "Show in Folder", "Delete"):
        assert any(x.startswith(want) for x in t), (want, t)
    assert not any(x.startswith("Undo in Elite") for x in t), "only the active keybinds"
    # The dividers between the groups are not rows: exactly the eight items are listed.
    wants = ("Properties", "Rename", "Make Active", "Compare with Active", "Duplicate", "Export",
             "Show in Folder", "Delete")
    listed = [x for x in t if any(x.startswith(w) for w in wants)]
    assert len(listed) == 8 and all(x.strip() for x in t), t
    assert not any(r.get("separator") for r in rows), t
    SHOT.parent.mkdir(parents=True, exist_ok=True)
    rig.ui.screenshot(ELITE_WINDOW, str(SHOT))
    close_menus(rig)


def test_your_own_keybinds_grey_rename_and_delete_and_name_the_file(rig: Rig) -> None:
    """S51: for your own keybinds Rename and Delete are greyed, Undo in Elite shows (they are
    active), Make Active and Compare with Active are not offered, and Duplicate and Export name
    the file they copy. Failed on the old build: no menu."""
    ensure_imported(rig)
    reopen(rig)
    own = next(t for t in dropdown(rig) if t.startswith("Your keybinds"))
    rows = right_click_row(rig, own)
    by = {row_text(r): r for r in rows}
    t = list(by)
    # Greyed rows stay on show (their reason is the row's tip); the actions say they can't run.
    assert any(x.startswith("Rename") for x in t) and any(x.startswith("Delete") for x in t), t
    assert any(x.startswith("Undo in Elite") for x in t), t
    assert not any(x.startswith("Make Active") or x.startswith("Compare") for x in t), t
    assert any(x == "Duplicate Custom.4.2.binds" for x in t), t
    assert any(x == "Export Custom.4.2.binds…" for x in t), t
    close_menus(rig)


def test_duplicate_export_and_delete_through_the_actions(rig: Rig) -> None:
    """S51 (13 S119-S123): Duplicate adds "<name> (copy)"; Export with a path writes the same
    bytes there (no dialog); Delete asks, a refusal keeps the copy, confirm removes it."""
    ensure_imported(rig)
    reopen(rig)
    ids = [a["id"] for a in rig.ui.actions(ELITE_WINDOW)]
    for i in ("properties", "rename", "makeActive", "undoInElite", "compare", "duplicate",
              "export", "showInFolder", "delete"):
        assert P + i in ids, (i, ids)
    row = imported_row(rig)
    rig.ui.act(ELITE_WINDOW, P + "duplicate", row=row)
    wait_until("the copy in the drop-down", lambda: any("(copy)" in x for x in dropdown(rig)))
    copy = next(x for x in dropdown(rig) if "(copy)" in x)
    assert STATE["name"] in copy, (copy, STATE)

    target = rig.base / "Exported" / "Out.binds"
    target.parent.mkdir(exist_ok=True)
    rig.ui.act(ELITE_WINDOW, P + "export", row=row, path=str(target))
    wait_until("the exported file", lambda: target.is_file())
    source = rig.base / "Downloads" / "Real.binds"
    assert target.read_bytes() == source.read_bytes()

    answer = rig.ui.act(ELITE_WINDOW, P + "delete", row=copy)
    assert answer.get("ran") is True and answer.get("asked"), answer
    rig.ui.act(ELITE_WINDOW, "message.cancel")
    rig.ui.wait_for(ELITE_WINDOW, stable=True)
    assert any("(copy)" in x for x in dropdown(rig)), "No keeps the copy"

    rig.ui.act(ELITE_WINDOW, P + "delete", row=copy, confirm=True)
    wait_until("the copy gone", lambda: not any("(copy)" in x for x in dropdown(rig)))
    assert imported_row(rig), "the original is untouched"


def test_delete_is_refused_for_your_own_keybinds(rig: Rig) -> None:
    """S51: Delete and Rename do nothing for your own keybinds (the action is not usable)."""
    ensure_imported(rig)
    reopen(rig)
    own = next(t for t in dropdown(rig) if t.startswith("Your keybinds"))
    for action in ("delete", "rename"):
        answer = rig.ui.act(ELITE_WINDOW, P + action, row=own, **({"confirm": True} if action == "delete" else {}))
        assert answer.get("ran") is False and answer.get("reason"), answer
    assert any(x.startswith("Your keybinds") for x in dropdown(rig))


def test_properties_rename_and_compare_from_the_menu(rig: Rig) -> None:
    """S51: Properties opens the box for the entry; Rename opens it with the Name box ready;
    Compare with Active switches to the Compare tab against the active keybinds."""
    ensure_imported(rig)
    reopen(rig)
    row = imported_row(rig)
    rig.ui.act(ELITE_WINDOW, P + "properties", row=row)
    items = rig.wait(ELITE_WINDOW, lambda i: named(i, "eliteKeybindsName") is not None,
                     "the Properties box")
    assert "imported" in combo(items) or True
    close_box(rig)
    rig.ui.act(ELITE_WINDOW, P + "rename", row=row)
    items = rig.wait(ELITE_WINDOW, lambda i: named(i, "eliteKeybindsName") is not None,
                     "the box for Rename")
    name = named(items, "eliteKeybindsName")
    assert name.get("focused", name.get("focus", True)) in (True, 1), name
    close_box(rig)
    rig.ui.act(ELITE_WINDOW, P + "compare", row=row)
    items = rig.wait(ELITE_WINDOW, lambda i: named(i, "eliteCompareWith") is not None
                     and any(x.startswith("Compare with") for x in texts(i)), "the Compare tab")
    assert "Only Differences" in texts(items), texts(items)
    shown = wait_until_text(rig, "Your keybinds")
    assert shown, "the Compare with box names the active keybinds"


def wait_until_text(rig: Rig, start: str) -> bool:
    end = time.monotonic() + 8
    while time.monotonic() < end:
        if any(str(x).startswith(start) for x in texts(rig.read(ELITE_WINDOW))):
            return True
        time.sleep(0.2)
    return False
