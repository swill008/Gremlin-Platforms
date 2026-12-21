# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Elite window, Browse... for the folders (15 S54).

A Browse... button stands beside Elite's Bindings folder box and the Game folder box, before Use
This Folder / Use This Game Folder. It opens the program's folder chooser; the chosen folder fills
the box and Use This Folder then applies it as before. Each is also an action
(`folder.browse`, `gameFolder.browse`); given a `path` it fills the box without the chooser.
The old build had no Browse... buttons and no such actions."""

from __future__ import annotations

import shutil

from .harness import named
from .test_elite_real_keybinds import (  # noqa: F401  (rig is the module fixture)
    ELITE_WINDOW,
    REAL,
    Rig,
    alive,
    rig,
)
from .test_plugins_window import elite_ready, wait_until

P = "plugin.eliteDangerous."


def field(rig: Rig, name: str) -> str:
    return str((named(rig.read(ELITE_WINDOW), name) or {}).get("text", ""))


def test_browse_buttons_exist_and_the_actions_fill_the_boxes(rig: Rig) -> None:
    elite_ready(rig)
    items = rig.read(ELITE_WINDOW)
    for button, use in (("eliteBrowseBindingsFolder", "eliteUseBindingsFolder"),
                        ("eliteBrowseGameFolder", "eliteUseGameFolder")):
        b = named(items, button)
        u = named(items, use)
        assert b is not None and u is not None, (button, use)
        assert str(b["text"]) == "Browse\u2026", b
        assert b["x"] < u["x"], "Browse comes before Use This Folder"
    ids = [a["id"] for a in rig.ui.actions(ELITE_WINDOW)]
    assert P + "folder.browse" in ids and P + "gameFolder.browse" in ids, ids

    folder = rig.base / "browse-bindings" / "Bindings"
    folder.mkdir(parents=True, exist_ok=True)
    for f in REAL.iterdir():
        shutil.copyfile(f, folder / f.name)
    answer = rig.ui.act(ELITE_WINDOW, P + "folder.browse", path=str(folder))
    assert answer.get("ran") is True, answer
    wait_until("the box filled", lambda: field(rig, "eliteFolderField") == str(folder))
    rig.wait(ELITE_WINDOW,
             lambda i: (named(i, "eliteUseBindingsFolder") or {}).get("enabled") is True,
             "Use This Folder enabled")
    rig.ui.act(ELITE_WINDOW, P + "folder.use", path=field(rig, "eliteFolderField"))
    rig.wait(ELITE_WINDOW,
             lambda i: (named(i, "eliteFolderChip") or {}).get("text") == "Folder found",
             "the folder applied")

    game = rig.base / "browse-game"
    game.mkdir(exist_ok=True)
    answer = rig.ui.act(ELITE_WINDOW, P + "gameFolder.browse", path=str(game))
    assert answer.get("ran") is True, answer
    wait_until("the game box filled", lambda: field(rig, "eliteGameFolderField") == str(game))
    alive(rig)


def test_a_typed_folder_has_allow_writing_to_this_folder(rig: Rig) -> None:
    """33b: a typed Bindings folder shows "Allow writing to this folder" (off at first);
    ticking it, through the action, is kept; another folder clears it. The old build had
    neither the box nor the action."""
    elite_ready(rig)
    folder = rig.base / "allow-write" / "Bindings"
    folder.mkdir(parents=True, exist_ok=True)
    for f in REAL.iterdir():
        shutil.copyfile(f, folder / f.name)
    rig.ui.act(ELITE_WINDOW, P + "folder.use", path=str(folder))
    items = rig.wait(ELITE_WINDOW, lambda i: named(i, "eliteAllowWrite") is not None,
                     "the Allow writing box")
    box = named(items, "eliteAllowWrite")
    assert str(box["text"]) == "Allow writing to this folder", box
    assert box.get("checked") is not True, box
    answer = rig.ui.act(ELITE_WINDOW, P + "folder.allowWrite", value=True)
    assert answer.get("ran") is True, answer
    rig.wait(ELITE_WINDOW, lambda i: (named(i, "eliteAllowWrite") or {}).get("checked") is True,
             "the box ticked")
    other = rig.base / "allow-write-2" / "Bindings"
    other.mkdir(parents=True, exist_ok=True)
    for f in REAL.iterdir():
        shutil.copyfile(f, other / f.name)
    rig.ui.act(ELITE_WINDOW, P + "folder.use", path=str(other))
    rig.wait(ELITE_WINDOW, lambda i: (named(i, "eliteAllowWrite") or {}).get("checked") is not True,
             "the box cleared by another folder")
    alive(rig)
