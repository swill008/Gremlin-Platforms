# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""What the Export / Import Device tests (test_device_pack_window.py,
test_device_pack_words.py) share: a profile and device folders written into
the test program's own temporary user folder, the window's combo box and
import list driven by clicks, and the .gmap and profile files read back.
Nothing here imports the program's code."""

from __future__ import annotations

import json
import shutil
import struct
import time
import uuid
import xml.etree.ElementTree as ElementTree
import zlib
from collections.abc import Callable
from pathlib import Path
from typing import Any

from behaviour.harness import (  # pyright: ignore[reportMissingImports]
    STICK,
    STICK_ID,
    USER_SEED,
    Program,
)

from . import window_tools as wt
from .harness import POLL_S, WAIT_S, Item, Ui, named, texts

TITLE = "Export / Import Device"
NOTICE = "Open Profile"
# The seeded vJoy device 1 has this many buttons.
VJOY_BUTTONS = 128
# The wires every test starts from: Default has two (a vJoy button and a
# Logical Device button), Combat one.
BASE = [
    (1, "Default", "vjoy", 1),
    (2, "Combat", "vjoy", 2),
    (5, "Default", "logical", 9),
]
MODES = (("Default", ""), ("Combat", "Default"))


def modules(program: Program) -> Path:
    return program.home / "Gremlin Platforms" / "modules"


def device_hex(device_id: str) -> str:
    return device_id.replace("-", "").upper()


def centre(row: Item) -> list[int]:
    return [row["x"] + row["width"] // 2, row["y"] + row["height"] // 2]


# the files the program reads


def profile_xml(
    wires: list[tuple[Any, ...]],
    modes: tuple[tuple[str, str], ...] = MODES,
) -> str:
    """A profile with button wires: (button, mode, "vjoy" | "logical",
    target number[, device id]); the stick is the Test Stick by default."""
    inputs: list[str] = []
    actions: list[str] = []
    for wire in wires:
        button, mode, kind, target = wire[:4]
        device = wire[4] if len(wire) > 4 else STICK_ID
        root = str(uuid.uuid5(uuid.NAMESPACE_DNS, f"root{device}{button}{mode}"))
        leaf = str(uuid.uuid5(uuid.NAMESPACE_DNS, f"leaf{device}{button}{mode}"))
        inputs.append(
            f"<input><device-id>{device}</device-id><input-type>button</input-type>"
            f"<mode>{mode}</mode><input-id>{button}</input-id><action-configuration>"
            f"<root-action>{root}</root-action><behavior>button</behavior>"
            "</action-configuration></input>"
        )
        actions.append(
            f'<action id="{root}" type="root"><actions><action-id>{leaf}</action-id>'
            '</actions><property type="string"><name>action-label</name>'
            "<value>Root</value></property>"
            '<property type="activation-mode"><name>activation-mode</name>'
            "<value>disallowed</value></property></action>"
        )
        if kind == "vjoy":
            actions.append(
                f'<action id="{leaf}" type="map-to-vjoy">'
                '<property type="int"><name>vjoy-device-id</name><value>1</value>'
                '</property><property type="int"><name>vjoy-input-id</name>'
                f"<value>{target}</value></property>"
                '<property type="input_type"><name>vjoy-input-type</name>'
                "<value>button</value></property>"
                '<property type="bool"><name>button-inverted</name>'
                "<value>False</value></property>"
                '<property type="string"><name>action-label</name>'
                "<value>Map to vJoy</value></property>"
                '<property type="activation-mode"><name>activation-mode</name>'
                "<value>both</value></property></action>"
            )
        else:
            actions.append(
                f'<action id="{leaf}" type="map-to-logical-device">'
                '<property type="int"><name>logical-input-id</name>'
                f"<value>{target}</value></property>"
                '<property type="input_type"><name>logical-input-type</name>'
                "<value>button</value></property>"
                '<property type="bool"><name>button-inverted</name>'
                "<value>False</value></property>"
                '<property type="string"><name>action-label</name>'
                "<value>Map to Logical Device</value></property>"
                '<property type="activation-mode"><name>activation-mode</name>'
                "<value>both</value></property></action>"
            )
    mode_list = "".join(
        f'<mode parent="{parent}">{name}</mode>' if parent else f"<mode>{name}</mode>"
        for name, parent in modes
    )
    return (
        '<?xml version="1.0" ?>\n<profile version="16">'
        f"<inputs>{''.join(inputs)}</inputs>"
        "<settings><startup-mode>Default</startup-mode>"
        "<macro-default-delay>0.05</macro-default-delay></settings>"
        f"<library>{''.join(actions)}</library><modes>{mode_list}</modes>"
        "<scripts/><devices/></profile>"
    )


def load_profile(program: Program, wires: list[tuple[Any, ...]]) -> Path:
    """Loads a profile with these wires; the load notice (01 S195: a Logical
    Device input the program doesn't have, or a vJoy button the vJoy device
    doesn't have, naming the device) is answered with OK."""
    path = program.home / "profiles" / "pack.xml"
    path.parent.mkdir(exist_ok=True)
    if program.call("state").get("unsaved"):
        # An import changed the open profile: keep it, as the program asks.
        program.call("profile.save")
    path.write_text(profile_xml(wires), encoding="utf-8")
    program.call("profile.load", path=str(path))
    if any(
        w[2] == "logical" or (w[2] == "vjoy" and w[3] > VJOY_BUTTONS) for w in wires
    ):
        # The program says so while Logical Device has no button 9, or the
        # vJoy device has fewer buttons than the wire names.
        deadline = time.monotonic() + 3.0
        while time.monotonic() < deadline:
            # The notice is a window of its own titled NOTICE, or a popup
            # of the main window (then pressed through its owner).
            shown = [
                w
                for w in program.call("window.list")
                if w["visible"] and (w["title"] == NOTICE or w.get("popup"))
            ]
            if shown:
                owner = shown[0].get("window") or shown[0]["title"]
                program.call("window.press", window=owner, button="OK")
                break
            time.sleep(POLL_S)
    return path


def wires_of(program: Program, path: Path) -> dict[str, list[int]]:
    """{mode: the Test Stick's wired buttons} from the profile saved now."""
    program.call("profile.save")
    found: dict[str, list[int]] = {}
    for element in ElementTree.parse(path).getroot().iter("input"):
        if (element.findtext("device-id") or "").lower() != STICK_ID:
            continue
        if element.findtext("input-type") != "button":
            continue
        found.setdefault(element.findtext("mode") or "", []).append(
            int(element.findtext("input-id") or 0)
        )
    return {mode: sorted(buttons) for mode, buttons in found.items()}


def stick_module_text(buttons: list[int] | None = None) -> str:
    doc = json.loads(
        (USER_SEED / "Gremlin Platforms" / "modules" / STICK / "module.json").read_text(
            encoding="utf-8"
        )
    )
    doc["claim"] = {
        "buttons": buttons or [1, 2, 5],
        "axes": [],
        "hats": [],
        "keys": [],
        "friendly": {"button:1": "Trigger"},
    }
    doc["layout"] = {"groups": ["G40"]}
    doc["ui"] = {"viewPct": 80, "printArea": {"fx": 0, "fy": 0, "fw": 1, "fh": 1}}
    doc["nodes"] = []
    return json.dumps(doc, indent=2)


def write_if_changed(path: Path, text: str) -> None:
    """Writes a file only when its text differs: the program watches its
    module folders, and every test starting from the same files would make
    it read them again for nothing."""
    path.chmod(0o666) if path.exists() else None
    if not path.exists() or path.read_text(encoding="utf-8") != text:
        path.write_text(text, encoding="utf-8")


def write_device(
    program: Program,
    folder: str,
    name: str,
    device_id: str,
    claim: list[int],
    module: str = "",
) -> Path:
    """A stick's own folder: its device.json (the id) and module file."""
    base = modules(program) / folder
    base.mkdir(parents=True, exist_ok=True)
    (base / "device.json").write_text(
        json.dumps({"format": 1, "id": device_hex(device_id), "name": name}),
        encoding="utf-8",
    )
    path = base / "module.json"
    if module:
        path.write_text(module, encoding="utf-8")
    else:
        path.write_text(
            json.dumps(
                {
                    "kind": "control.hardware",
                    "device": name,
                    "direction": "source",
                    "boundGuidLocal": "{" + device_id.upper() + "}",
                    "claim": {"buttons": claim, "axes": [], "hats": [], "keys": []},
                    "nodes": [],
                }
            ),
            encoding="utf-8",
        )
    return path


def png(width: int, height: int) -> bytes:
    """A solid-colour PNG."""

    def chunk(kind: bytes, data: bytes) -> bytes:
        body = kind + data
        return (
            struct.pack(">I", len(data))
            + body
            + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)
        )

    row = b"\x00" + b"\x33\x66\x99" * width
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(row * height))
        + chunk(b"IEND", b"")
    )


def restore_seed(program: Program, before: set[str]) -> None:
    """Back to the starting folders: the device folders a test made go, the
    files an import kept go, and the stick's and the output's module files
    are as they started."""
    root = modules(program)
    for folder in [p for p in root.iterdir() if p.is_dir() and p.name not in before]:
        shutil.rmtree(folder, ignore_errors=True)
    for name in (STICK, "vJoy 1"):
        shutil.rmtree(root / name / "imported", ignore_errors=True)
    shutil.rmtree(root / "vJoy 1" / "pictures", ignore_errors=True)
    seed = USER_SEED / "Gremlin Platforms" / "modules"
    write_if_changed(
        root / "vJoy 1" / "module.json",
        (seed / "vJoy 1" / "module.json").read_text(encoding="utf-8"),
    )
    write_if_changed(root / STICK / "module.json", stick_module_text())
    # An import that creates the missing Logical Device inputs writes its file.
    write_if_changed(
        root / "Logical Device" / "module.json",
        (seed / "Logical Device" / "module.json").read_text(encoding="utf-8"),
    )


def folders(program: Program) -> list[str]:
    return sorted(p.name for p in modules(program).iterdir() if p.is_dir())


def gmap(path: Path) -> dict[str, Any]:
    """What a .gmap holds: its label (gmap.json), the file names and the
    modes of its wires."""
    import zipfile

    with zipfile.ZipFile(path) as archive:
        names = archive.namelist()
        label = json.loads(archive.read("gmap.json"))
        wires = (
            json.loads(archive.read("bindings/wires.json"))
            if "bindings/wires.json" in names
            else {}
        )
    return {
        "names": names,
        "label": label,
        "wire_modes": [
            m.get("name") if isinstance(m, dict) else m for m in wires.get("modes", [])
        ],
    }


def with_other_id(
    source: Path, target: Path, new_id: str, name: str | None = None
) -> None:
    """A copy of a .gmap whose label names another device id (and, with
    `name`, another device name)."""
    import zipfile

    with zipfile.ZipFile(source) as src, zipfile.ZipFile(target, "w") as dst:
        for item in src.namelist():
            data = src.read(item)
            if item == "gmap.json":
                label = json.loads(data)
                label["id"] = new_id
                if name is not None:
                    label["device"] = label["deviceName"] = name
                data = json.dumps(label).encode()
            elif item == "module.json" and name is not None:
                doc = json.loads(data)
                doc["device"] = name
                data = json.dumps(doc).encode()
            dst.writestr(item, data)


# the window


def rows(ui: Ui, record: bool = False) -> list[Item]:
    return wt.rows(ui, TITLE, record=record)


def wait_rows(ui: Ui, ready: Callable[[list[Item]], object], what: str) -> list[Item]:
    """Reads the window (with details) until `ready(rows)`; returns that read.
    Only the last read goes in the transcript."""
    deadline = time.monotonic() + WAIT_S
    while True:
        try:
            items = rows(ui)
            if ready(items):
                return wt.rows(ui, TITLE)
        except Exception as e:  # noqa: BLE001 - the window is not up yet
            if "No window" not in str(e):
                raise
            items = []
        assert time.monotonic() < deadline, f"Waited for {what}: {texts(items)[:30]}"
        time.sleep(POLL_S)


def popup_rows(items: list[Item]) -> list[Item]:
    return [i for i in items if i.get("popup") and i["kind"] == "button"]


def open_list(ui: Ui, combo: str | list[int]) -> list[Item]:
    """Clicks a combo box (an item name or a point) until its list shows;
    returns the list's rows, in order."""
    for _ in range(4):
        # real click: the combo box has no action
        wt.click(ui, TITLE, combo)
        deadline = time.monotonic() + 1.5
        while time.monotonic() < deadline:
            shown = popup_rows(rows(ui))
            if shown:
                return shown
            time.sleep(POLL_S)
    raise AssertionError(f"The list of {combo!r} did not open: {texts(rows(ui))}")


def export_combo(items: list[Item]) -> list[int]:
    """The Export tab's device box (it has no name): the first unnamed
    field or text row across the top of the tab, as wide as the window."""
    for i in items:
        if (
            i["kind"] in ("field", "text")
            and not i["name"]
            and 120 <= i["y"] < 200
            and i["width"] >= 500
        ):
            return centre(i)
    raise AssertionError(f"No device box on the Export tab: {texts(items)}")


def choose(ui: Ui, combo: str | list[int], label: str) -> None:
    """Picks `label` in a combo box's list."""
    shown = open_list(ui, combo)
    row = next((r for r in shown if r["text"] == label), None)
    assert row, (label, texts(shown))
    # real click: a list row of the combo box has no action
    wt.click(ui, TITLE, centre(row))
    deadline = time.monotonic() + WAIT_S
    while popup_rows(rows(ui)):
        assert time.monotonic() < deadline, "the list stayed open"
        time.sleep(POLL_S)


def labels(ui: Ui, combo: str | list[int]) -> list[str]:
    """The labels of a combo box's list, in order (the list is closed again)."""
    shown = texts(open_list(ui, combo))
    wt.key(ui, TITLE, "Esc")
    deadline = time.monotonic() + WAIT_S
    while popup_rows(rows(ui)):
        assert time.monotonic() < deadline, "the list stayed open"
        time.sleep(POLL_S)
    return shown


def open_window(ui: Ui) -> list[Item]:
    ui.open("tools.devicePack", TITLE)
    return wait_rows(
        ui, lambda r: any(i["name"] == "packExportButton" for i in r), "the tab"
    )


def choose_device(ui: Ui, label: str) -> list[Item]:
    """On the Export tab: picks the device and waits until its modes show."""
    choose(ui, export_combo(rows(ui)), label)
    return wait_rows(
        ui,
        lambda r: any(i["name"].startswith("exportMode:") for i in r),
        f"the modes of {label}",
    )


def export_modes(items: list[Item]) -> dict[str, bool]:
    """{mode: ticked} of the Export tab's mode checks."""
    return {
        i["name"].split(":", 1)[1]: bool(i["checked"])
        for i in items
        if i["name"].startswith("exportMode:")
    }


def message(ui: Ui) -> dict[str, str]:
    """The shared message line: its text, its link and its colour."""
    items = rows(ui)
    text = named(items, "messageText")
    link = named(items, "messageUndo")
    return {
        "text": str(text["text"]) if text else "",
        "link": str(link["text"]) if link else "",
        "color": str(text["color"]) if text else "",
    }


def wait_message(
    ui: Ui, what: str, ready: Callable[[dict[str, str]], object] | None = None
) -> dict[str, str]:
    deadline = time.monotonic() + WAIT_S
    while True:
        shown = message(ui)
        if shown["text"] and (ready is None or ready(shown)):
            ui.transcript.append({"message": TITLE, "text": shown["text"][:60]})
            return shown
        assert time.monotonic() < deadline, f"no message for {what}: {shown}"
        time.sleep(POLL_S)


def export_to(
    ui: Ui,
    program: Program,
    path: Path,
    author: str = "",
    note: str = "",
    untick: tuple[str, ...] = (),
) -> dict[str, str]:
    """Types the notes, unticks modes, answers the save dialog and presses
    Export…; returns the message line once it says the file was written."""
    if author:
        ui.type(TITLE, "packAuthor", author)
    if note:
        ui.type(TITLE, "packNote", note)
    for mode in untick:
        # real click: a mode tick has no action
        ui.press(TITLE, f"exportMode:{mode}")
    path.parent.mkdir(exist_ok=True)
    program.call("test.answer_dialog", path=str(path))
    ui.act(TITLE, "devicePack.export")
    return wait_message(
        ui, "the export", lambda m: not m["text"].startswith("Exporting")
    )


def open_file(ui: Ui, program: Program, path: Path, tab: bool = True) -> list[Item]:
    """On the Import tab: answers the file dialog with `path`, presses
    Choose File… and waits for the file's sections."""
    if tab:
        ui.act(TITLE, "devicePack.tab.import")
    program.call("test.answer_dialog", path=str(path))
    ui.act(TITLE, "devicePack.chooseFile")
    return wait_rows(
        ui,
        lambda r: (
            any(i["text"] == "Actions" and i["x"] == 80 for i in r)
            and any(i["name"] == "packNotes" for i in r)
        ),
        "the file's sections",
    )


def sections(items: list[Item]) -> list[str]:
    """The titles of the import list's section rows."""
    listing = named(items, "packList")
    top = listing["y"] if listing else 0
    return [
        str(i["text"])
        for i in items
        if i["kind"] == "text" and i["x"] == 80 and i["text"] and i["y"] >= top
    ]


def section_tick(items: list[Item], title: str) -> Item:
    """The check box in front of a section row of the import list."""
    row = next(
        i for i in items if i["kind"] == "text" and i["x"] == 80 and i["text"] == title
    )
    for i in items:
        if (
            i["kind"] == "check"
            and i["x"] < 60
            and i["y"] <= row["y"] <= i["y"] + i["height"]
        ):
            return i
    raise AssertionError(f"No tick before {title}: {texts(items)}")


def untick(ui: Ui, title: str) -> None:
    check = section_tick(rows(ui), title)
    while True:  # the list moves when the target above it changes
        time.sleep(POLL_S * 2)
        now = section_tick(rows(ui), title)
        if now["y"] == check["y"]:
            break
        check = now
    assert check["checked"], title
    # real click: an import tick has no action
    wt.click(ui, TITLE, centre(check))
    deadline = time.monotonic() + WAIT_S
    while section_tick(rows(ui), title)["checked"]:
        assert time.monotonic() < deadline, f"{title} stayed ticked"
        time.sleep(POLL_S)


def press_import(ui: Ui) -> list[Item]:
    """Presses Import and waits for the question; returns its rows."""
    ui.act(TITLE, "devicePack.import")
    return wait_rows(
        ui, lambda r: named(r, "packReplace") is not None, "the Replace question"
    )


def import_question(ui: Ui) -> list[Item]:
    """Presses Import; returns the question's rows (Replace, or Import for a
    new device), or None-like empty list when the program refused at once."""
    ui.act(TITLE, "devicePack.import")
    deadline = time.monotonic() + WAIT_S
    while True:
        items = rows(ui)
        if named(items, "packReplace") is not None or message(ui)["text"]:
            return wt.rows(ui, TITLE)
        assert time.monotonic() < deadline, "no question and no message"
        time.sleep(POLL_S)


def warning(items: list[Item]) -> str:
    """The question as the user reads it: the list and the lines under it."""
    found = (named(items, name) for name in ("packWarningText", "packWarningFoot"))
    return "\n".join(str(row["text"]) for row in found if row)
