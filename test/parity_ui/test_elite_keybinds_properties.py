# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Elite window, Keybinds Properties and friendly names (15 S50).

A Properties... button after Import Keybinds... opens a box for the chosen keybinds: a Name
box (your own keybinds can be named too), the file, Elite's preset name, when and from where they
were imported, the command totals, each device with its command count, and whether they are
active. A friendly name typed there is what the Keybinds drop-down shows first, with Elite's name
and "imported" after it. Also through `action.run` (`keybinds.properties`, `keybinds.rename`).

The keybinds are the user's real file (native/crates/plugin_elite/tests/fixtures/
real_bindings/Custom.4.2.binds), imported from a copy in the test's own temporary home. Run it
with GREMLIN_BEHAVIOUR_PROGRAM and GREMLIN_RESOURCE_DIR naming one built program. The old build
had no button, no box, no rename and no `friendlyName`."""

from __future__ import annotations

import re
import shutil
from typing import Any

from . import wtools
from .harness import Item, named, texts
from .test_elite_real_keybinds import (  # noqa: F401  (rig is the module fixture)
    ELITE_WINDOW,
    REAL,
    Rig,
    open_real_general,
    rig,
)
from .test_plugins_window import wait_until

PROPS = "plugin.eliteDangerous.keybinds.properties"
RENAME = "plugin.eliteDangerous.keybinds.rename"
CLOSE = "plugin.eliteDangerous.keybinds.properties.close"
IMPORT = "plugin.eliteDangerous.import.keybinds"
FRIENDLY = "VKB Gladiator pair"
STATE: dict[str, Any] = {}


def combo(items: list[Item]) -> str:
    """The Keybinds drop-down's shown text (the box itself reads empty; its text follows)."""
    for n, x in enumerate(items):
        if x.get("name") == "eliteKeybinds":
            return str(
                x.get("text")
                or (items[n + 1].get("text") if n + 1 < len(items) else "")
            )
    return ""


def ensure_imported(rig: Rig) -> None:
    """The real keybinds imported once and chosen (the window ends on them)."""
    if "name" in STATE:
        # Imported already; a test run before may have closed the window or chosen
        # your own keybinds, so open it and pick the imported ones again.
        if ELITE_WINDOW not in rig.ui.titles():
            from .test_plugins_window import elite_ready

            elite_ready(rig)
        close_box(rig)
        if "(imported)" not in combo(rig.read(ELITE_WINDOW)):
            choose_imported(rig)
        return
    open_real_general(rig)
    folder = rig.base / "Downloads"
    folder.mkdir(exist_ok=True)
    path = folder / "Real.binds"
    shutil.copyfile(REAL / "Custom.4.2.binds", path)
    rig.ui.act(ELITE_WINDOW, IMPORT, path=str(path))
    items = rig.wait(
        ELITE_WINDOW,
        lambda i: "(imported)" in combo(i),
        "the imported keybinds chosen",
    )
    shown = combo(items)
    STATE["name"] = shown.removesuffix(" (imported)")
    STATE["default"] = shown


def reopen(rig: Rig) -> None:
    """The Elite window closed and opened again: it starts on Elite's own keybinds."""
    rig.ui.close(ELITE_WINDOW)
    wait_until("the window to close", lambda: ELITE_WINDOW not in rig.ui.titles())
    from .test_plugins_window import elite_ready

    elite_ready(rig)
    rig.wait(
        ELITE_WINDOW,
        lambda i: combo(i) != "" and "(imported)" not in combo(i),
        "Elite's own keybinds chosen",
    )


def dropdown(rig: Rig) -> list[str]:
    """The texts of the Keybinds drop-down's rows."""
    wtools.click(rig.ui, ELITE_WINDOW, "eliteKeybinds")
    wait_until("the drop-down", lambda: bool(rig.ui.popup_texts()))
    rows = rig.ui.popup_texts()
    wtools.key(rig.ui, ELITE_WINDOW, "Escape")
    wait_until("the drop-down to close", lambda: not rig.ui.popup_texts())
    return rows


def choose_imported(rig: Rig) -> None:
    """Picks the imported keybinds in the drop-down (a real click on its row)."""
    wtools.click(rig.ui, ELITE_WINDOW, "eliteKeybinds")
    wait_until("the drop-down", lambda: bool(rig.ui.popup_texts()))
    row = next(t for t in rig.ui.popup_texts() if "imported" in t)
    wtools.click(rig.ui, ELITE_WINDOW, row)
    rig.wait(
        ELITE_WINDOW,
        lambda i: "imported" in combo(i),
        "the imported keybinds chosen",
    )


def open_box(rig: Rig) -> list[Item]:
    rig.ui.press(ELITE_WINDOW, "eliteKeybindsPropertiesButton")
    return rig.wait(
        ELITE_WINDOW,
        lambda i: named(i, "eliteKeybindsName") is not None,
        "the Properties box",
    )


def box_open(rig: Rig) -> bool:
    """The box is a popup: its rows are in the Elite window's read only while it is shown."""
    return named(rig.read(ELITE_WINDOW), "eliteKeybindsName") is not None


def close_box(rig: Rig) -> None:
    if box_open(rig):
        rig.ui.act(ELITE_WINDOW, CLOSE)
    wait_until("the box to close", lambda: not box_open(rig))


def reset_name(rig: Rig) -> None:
    rig.ui.act(ELITE_WINDOW, RENAME, name="")
    wait_until("the default name", lambda: STATE["default"] in dropdown(rig))


def test_properties_shows_the_counts_and_devices(rig: Rig) -> None:
    """S50: the box names the file, the preset, where it came from, 422 commands and how many
    are bound, each device with its count (0 shows "none") and "Not active in Elite".
    Failed on the old build: no Properties button."""
    ensure_imported(rig)
    items = open_box(rig)
    t = texts(items)
    assert "Keybinds Properties" in t, t
    assert any(re.fullmatch(r"\d+; \d+ of them bound", x) for x in t), t
    assert any(x.endswith(".binds") for x in t), t
    imported = str(named(items, "eliteKeybindsImported")["text"])
    assert re.match(r"\d{1,2} \w{3} \d{4}, \d\d:\d\d, from Downloads", imported), (
        imported
    )
    devices = [
        x for x in items if str(x.get("name", "")).startswith("eliteKeybindsDevice_")
    ]
    counts = [
        x
        for x in items
        if str(x.get("name", "")).startswith("eliteKeybindsDeviceCount_")
    ]
    assert len(counts) >= 3, t
    assert all(re.fullmatch(r"none|\d+ commands?", str(c["text"])) for c in counts), t
    assert "none" in [c["text"] for c in counts], (
        "an unused Xbox-style controller shows none"
    )
    assert "Xbox-style controller" in t, t
    assert devices
    assert (
        (named(items, "eliteKeybindsActive") or {})
        .get("text", "")
        .startswith("Not active in Elite")
    ), t
    assert named(items, "eliteKeybindsName")["text"] == ""
    close_box(rig)


def test_a_friendly_name_shows_first_in_the_drop_down_and_is_kept(rig: Rig) -> None:
    """S50: typing a name and pressing Enter saves it; the drop-down shows it, then Elite's
    name and "imported" in brackets; it is still there after the window is reopened; an empty
    name brings the default back. Failed on the old build: no box, no friendly name."""
    ensure_imported(rig)
    assert STATE["default"] in dropdown(rig)
    open_box(rig)
    rig.ui.type(ELITE_WINDOW, "eliteKeybindsName", FRIENDLY)
    wtools.key(rig.ui, ELITE_WINDOW, "Return", "eliteKeybindsName")
    want = f"{FRIENDLY} ({STATE['name']}, imported)"
    wait_until("the friendly name in the drop-down", lambda: want in dropdown(rig))
    assert STATE["default"] not in dropdown(rig)
    close_box(rig)
    reopen(rig)
    assert want in dropdown(rig), dropdown(rig)
    choose_imported(rig)
    items = open_box(rig)
    assert named(items, "eliteKeybindsName")["text"] == FRIENDLY
    rig.ui.type(ELITE_WINDOW, "eliteKeybindsName", "")
    wtools.key(rig.ui, ELITE_WINDOW, "Return", "eliteKeybindsName")
    wait_until("the default name back", lambda: STATE["default"] in dropdown(rig))
    close_box(rig)


def test_your_own_keybinds_can_be_named_and_cleared(rig: Rig) -> None:
    """S50: Elite's own keybinds show "Your keybinds" in the Name box, active; typing a name
    puts it in the drop-down in place of "Your keybinds" (the presets stay in brackets); an empty
    name brings "Your keybinds" back. Failed on the old build: the Name box was read-only and
    the rename was refused."""
    ensure_imported(rig)
    reopen(rig)
    own = next(t for t in dropdown(rig) if t.startswith("Your keybinds"))
    suffix = own.removeprefix("Your keybinds")
    items = open_box(rig)
    name = named(items, "eliteKeybindsName")
    assert name["text"] == "Your keybinds", name
    assert (
        named(items, "eliteKeybindsImported") is None
        or not named(items, "eliteKeybindsImported")["visible"]
    )
    assert str(named(items, "eliteKeybindsActive")["text"]) == "Active in Elite."
    rig.ui.type(ELITE_WINDOW, "eliteKeybindsName", "My ship")
    wtools.key(rig.ui, ELITE_WINDOW, "Return", "eliteKeybindsName")
    wait_until(
        "the own name in the drop-down", lambda: f"My ship{suffix}" in dropdown(rig)
    )
    assert own not in dropdown(rig)
    close_box(rig)
    reopen(rig)
    assert f"My ship{suffix}" in dropdown(rig), "kept after the window is reopened"
    answer = rig.ui.act(ELITE_WINDOW, RENAME, name="")
    assert answer.get("ran") is True, answer
    wait_until("Your keybinds back", lambda: own in dropdown(rig))


def test_properties_and_rename_through_the_control_api(rig: Rig) -> None:
    """S50 (13 S119-S123): `keybinds.properties` opens the box, `keybinds.rename` sets the
    chosen keybinds' friendly name and an empty name clears it."""
    ensure_imported(rig)
    reopen(rig)
    choose_imported(rig)
    ids = [a["id"] for a in rig.ui.actions(ELITE_WINDOW)]
    assert PROPS in ids and RENAME in ids, ids
    rig.ui.act(ELITE_WINDOW, PROPS)
    rig.wait(
        ELITE_WINDOW, lambda i: named(i, "eliteKeybindsName") is not None, "the box"
    )
    close_box(rig)
    rig.ui.act(ELITE_WINDOW, RENAME, name="Via action")
    want = f"Via action ({STATE['name']}, imported)"
    wait_until("the friendly name", lambda: want in dropdown(rig))
    reset_name(rig)
