# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""What the Device Library tests share since D-LIB-CONFIGS (10 S72-S82; contract
claude/plans/2026-12-19-library-configurations/CONTRACT.md): the Library's pane
buttons (one row, the less used under More), its pages, its rows, and
library.json read back. Nothing here imports the program's code.

Names other agents chose (the contract's objectNames) are the constants and
strings below: if a test fails on a name, correct it here."""

from __future__ import annotations

import re
import time
from collections.abc import Callable
from typing import Any

from behaviour.harness import Program  # pyright: ignore[reportMissingImports]

from . import wtools
from .harness import POLL_S, WAIT_S, Item, Ui, need

LIBRARY = "Device Library"
# What each pane button under More says (S80), to find it in the open menu.
MORE_TEXT = {
    "save": "Save Configuration to Library…",
    "active": "Make Active",
    "editBindings": "Edit Bindings…",
    "copy": "Copy to Another Stick…",
    "export": "Export…",
    "delete": "Delete…",
    "remove": "Remove from Library…",
    "swap": "Swap with Another Stick…",
    "output": "Change vJoy Output…",
}
EDITED = "edited since saved"
SEPARATE = "A separate device"


def records(program: Program) -> list[dict[str, Any]]:
    """The Library's device records, from `library.list` (not the file in the
    data folder: the Rust port may store it another way). A setup's `name`
    and a device's `active` setup are filled in from `title` and the setup's
    `active` flag when the call words them so."""
    # `library.list` is the Library page's list: it also shows the built-in
    # outputs (vJoy, OSC, ...) and every plugged-in stick, stored or not.
    # The library file only ever held stored devices, so a built-in row and
    # a plugged-in stick without configurations are left out.
    devices = [
        d
        for d in need(program, "library.list")["devices"]
        if d.get("state") != "builtin"
        and not (d.get("state") == "connected" and not d.get("setups"))
    ]
    for dev in devices:
        for setup in dev.get("setups", []):
            setup.setdefault("name", setup.get("title"))
        if not isinstance(dev.get("active"), dict):
            on = [s["key"] for s in dev.get("setups", []) if s.get("active")]
            dev["active"] = {"setup": on[0]} if on else {}
    return devices


def norm_id(text: str) -> str:
    return re.sub(r"[^0-9a-f]", "", str(text).lower())


def record_of(program: Program, guid: str) -> dict[str, Any]:
    """The Library record of the stick with this id; fails when there is none."""
    for rec in records(program):
        if norm_id(rec.get("guid", "")) == norm_id(guid):
            return rec
    raise AssertionError(f"no Library record for {guid}: {records(program)}")


def autosaves(rec: dict[str, Any]) -> list[dict[str, Any]]:
    """The program's own autosaves: one the user kept (renamed, described or
    saved, S13, S75) is `own` and no longer one."""
    return [
        s
        for s in rec.get("setups", [])
        if s.get("origin") == "autosave" and not s.get("own")
    ]


def own_setups(rec: dict[str, Any]) -> list[dict[str, Any]]:
    gone = {s["key"] for s in autosaves(rec)}
    return [s for s in rec.get("setups", []) if s["key"] not in gone]


def active_key(rec: dict[str, Any]) -> str:
    return str((rec.get("active") or {}).get("setup", ""))


def key_named(rec: dict[str, Any], name: str) -> str:
    found = [s["key"] for s in own_setups(rec) if s.get("name") == name]
    assert len(found) == 1, (name, [s.get("name") for s in rec.get("setups", [])])
    return str(found[0])


def wait_until(
    what: str, ready: Callable[[], object], timeout_s: float = WAIT_S
) -> None:
    deadline = time.monotonic() + timeout_s
    while not ready():
        assert time.monotonic() < deadline, f"Waited for {what}"
        time.sleep(POLL_S)


# reading the window


def read(ui: Ui) -> list[Item]:
    return wtools.read(ui, LIBRARY)


def shown(ui: Ui) -> str:
    """Everything the window says, one text per line."""
    return "\n".join(str(i["text"]) for i in read(ui) if i.get("text"))


def has(ui: Ui, name: str) -> bool:
    return bool(wtools.named_all(read(ui), name))


def wait_has(
    ui: Ui, name: str, what: str = "", timeout_s: float = WAIT_S
) -> list[Item]:
    return wtools.wait(
        ui,
        LIBRARY,
        lambda r: bool(wtools.named_all(r, name)),
        what or f"'{name}' in the Library",
        timeout_s,
    )


def wait_gone(ui: Ui, name: str, what: str = "", timeout_s: float = WAIT_S) -> None:
    wtools.wait(
        ui,
        LIBRARY,
        lambda r: not wtools.named_all(r, name),
        what or f"'{name}' to go from the Library",
        timeout_s,
    )


def wait_shown(ui: Ui, text: str, what: str = "", timeout_s: float = WAIT_S) -> None:
    """Until the window shows `text` (case does not matter)."""
    wtools.wait(
        ui,
        LIBRARY,
        lambda r: text.lower() in "\n".join(str(i["text"]) for i in r).lower(),
        what or f"'{text}' in the Library",
        timeout_s,
    )


def wait_not_shown(
    ui: Ui, text: str, what: str = "", timeout_s: float = WAIT_S
) -> None:
    wtools.wait(
        ui,
        LIBRARY,
        lambda r: text.lower() not in "\n".join(str(i["text"]) for i in r).lower(),
        what or f"'{text}' to go from the Library",
        timeout_s,
    )


# opening, rows


def open_library(ui: Ui) -> None:
    ui.open("tools.deviceLibrary", LIBRARY)
    wtools.resize(ui, LIBRARY, 1500, 1300)
    wtools.wait(
        ui,
        LIBRARY,
        lambda r: any(str(i["name"]).startswith("libraryRowName_") for i in r),
        "the Library's rows",
    )


def device_item(ui: Ui, name: str) -> str:
    """The object name of the device row that shows `name`."""
    items = wtools.wait(
        ui,
        LIBRARY,
        lambda r: any(
            str(i["name"]).startswith("libraryRowName_") and i["text"] == name
            for i in r
        ),
        f"the row of {name}",
    )
    return next(
        str(i["name"])
        for i in items
        if str(i["name"]).startswith("libraryRowName_") and i["text"] == name
    )


def device_key(ui: Ui, name: str) -> str:
    return device_item(ui, name)[len("libraryRowName_") :]


def select_device(ui: Ui, name: str) -> str:
    item = device_item(ui, name)
    wtools.click_when_still(ui, LIBRARY, item)
    wait_has(ui, "libraryButton_save", "the pane's buttons")
    return item[len("libraryRowName_") :]


def select_setup(ui: Ui, dev_key: str, key: str) -> None:
    """Selects a configuration's row (the device's caret opens the rows)."""
    if not has(ui, f"libraryRowName_{key}"):
        wtools.click(ui, LIBRARY, f"libraryCaret_{dev_key}")
    wtools.click_when_still(ui, LIBRARY, f"libraryRowName_{key}")
    wait_has(ui, "libraryButton_editBindings", "the pane's buttons")


def open_fold(ui: Ui, dev_key: str) -> None:
    if not has(ui, f"libraryFold_{dev_key}"):
        wtools.click(ui, LIBRARY, f"libraryCaret_{dev_key}")
    wtools.click_when_still(ui, LIBRARY, f"libraryFold_{dev_key}")


# the pane's buttons and the pages


def press_button(ui: Ui, button: str) -> None:
    """Presses a pane button; one that doesn't fit is under More."""
    name = f"libraryButton_{button}"
    items = read(ui)
    plain = [i for i in wtools.named_all(items, name) if not i.get("popup")]
    if plain:
        ui.press(LIBRARY, name)
        return
    ui.press(LIBRARY, "libraryButton_more")
    text = MORE_TEXT.get(button, "")
    deadline = time.monotonic() + WAIT_S
    places: list[Any] = []
    while True:
        # (the menu's own container row also carries the first entry's text)
        rows = [i for i in read(ui) if i.get("popup") and i["kind"] != "item"]
        row = next(
            (
                i
                for i in rows
                if i.get("name") == name or (text and i.get("text") == text)
            ),
            None,
        )
        # The menu slides open: click once three reads agree on its place.
        places.append((row["x"], row["y"]) if row else None)
        if row and len(places) >= 3 and len(set(places[-3:])) == 1:
            wtools.click(ui, LIBRARY, wtools.centre(row))
            return
        assert time.monotonic() < deadline, f"no '{button}' button or More entry"
        time.sleep(POLL_S)


def buttons(ui: Ui) -> list[str]:
    """The ids of the pane's buttons shown now (not those under More)."""
    return [
        str(i["name"])[len("libraryButton_") :]
        for i in read(ui)
        if str(i["name"]).startswith("libraryButton_") and not i.get("popup")
    ]


def wait_page(ui: Ui, page: str) -> list[Item]:
    return wait_has(ui, f"libraryPage_{page}", f"the {page} page")


def wait_page_closed(ui: Ui, page: str, timeout_s: float = WAIT_S) -> None:
    wait_gone(ui, f"libraryPage_{page}", f"the {page} page to close", timeout_s)


def replace_text(ui: Ui, field: str, text: str) -> None:
    """Puts `text` in a page's box in place of what it shows."""
    wtools.click(ui, LIBRARY, field)
    wtools.key(ui, LIBRARY, "Ctrl+A")
    ui.type(LIBRARY, field, text)


def save_configuration(
    ui: Ui, name: str = "", description: str = "", profile: str | None = None
) -> None:
    """Pane > Save Configuration to Library… with the page filled in: Name,
    Description, "Bindings from" (None: as chosen at first)."""
    press_button(ui, "save")
    wait_page(ui, "save")
    if name:
        replace_text(ui, "libraryPageName", name)
    if description:
        replace_text(ui, "libraryPageDescription", description)
    if profile is not None:
        wtools.set_value(ui, LIBRARY, "libraryPageProfile", profile)
    ui.press(LIBRARY, "libraryButton_main")
    wait_page_closed(ui, "save")


def make_active(ui: Ui, edits: str = "") -> list[Item]:
    """Pane > Make Active; `edits` is "new" | "replace" | "drop" when the page
    asks about edits. Returns the page's rows before the main button."""
    press_button(ui, "active")
    items = wait_page(ui, "active")
    wtools.wait(
        ui,
        LIBRARY,
        lambda r: not any(i["text"] == "Checking…" for i in r),
        "the Make Active page's checks",
    )
    if edits and has(ui, f"libraryEdits_{edits}"):
        wtools.click(ui, LIBRARY, f"libraryEdits_{edits}")
    items = read(ui)
    ui.press(LIBRARY, "libraryButton_main")
    wait_page_closed(ui, "active", WAIT_S * 3)
    return items


def says(ui: Ui) -> str:
    found = wtools.named_all(read(ui), "messageText")
    return str(found[0]["text"]) if found else ""
