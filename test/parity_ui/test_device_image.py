# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Device Image through the program's own window calls (03 S52, S88,
D-03-DEVICE-IMAGE; D-RUST-J-WINDOW-TESTS, family C): the Home card menu's Add
Device Image… / Change Device Image… / Remove Device Image (03 S52, S137,
D-GG4-IMAGE-NAMES) with the picker answered by the test mode's dialog answer
(`test.answer_dialog`), Home Undo / Redo, and Module Setup's Add Image… /
Remove Image that wait for Save Module. The same checks as
test/unit/test_device_image_e2e.py and the Module Setup window cases of
test/unit/test_device_image_setup.py, which drove the PySide6 windows in a
child process; these see what a person sees (window.read) and read the files
the program writes in its temporary user folder.

What could not move (the Device Mapping Editor's Save keeping the image, a
card's picture source) is listed in claude/plans/rust-port-window-tests.md,
family C.
"""

from __future__ import annotations

import json
import time
from collections.abc import Callable, Iterator
from pathlib import Path

import pytest
from behaviour.harness import (  # pyright: ignore[reportMissingImports]
    STICK,
    Program,
)

from . import card_helpers as ch
from . import pack_helpers as ph
from . import wtools
from .harness import POLL_S, WAIT_S, Ui, idle, named

SETUP = "Input Module Setup"
PICKER = "Choose Device Image"
# The window's own buttons (the answers' sizes tell the pictures apart).
RED, BLUE, YELLOW, WHITE = ((64, 32), (48, 24), (40, 20), (32, 16))
# A background rectangle (the generated picture is made of it) and a chip.
BG = {
    "kind": "draw", "id": "bg", "shape": "rect", "plane": "background",
    "fx": 0.1, "fy": 0.1, "fw": 0.6, "fh": 0.6, "rot": 0, "opacity": 1,
    "color": "#00FF00", "border": "#00FF00", "fill": "filled",
    "locked": False, "pinned": False, "sockets": [],
}  # fmt: skip
CHIP = {"kind": "btn", "id": "b1", "label": "Button 1", "chipFx": 0.8, "chipFy": 0.2}


class Stick:
    """The Test Stick's device folder and what the tests do to it."""

    def __init__(self, program: Program) -> None:
        self.program = program
        self.folder = ph.modules(program) / STICK
        self.module = self.folder / "module.json"
        self.pictures = self.folder / "pictures"
        self.picks = program.home / "picks"
        self.picks.mkdir(exist_ok=True)

    def pick(self, colour: tuple[int, int]) -> Path:
        """A picture to choose; each size is its own 'colour'."""
        path = self.picks / f"pick-{colour[0]}x{colour[1]}.png"
        if not path.is_file():
            path.write_bytes(ph.png(*colour))
        return path

    def doc(self) -> dict[str, object]:
        return ch.doc(self.module)

    def ref(self) -> str:
        return str(self.doc().get("deviceImage") or "")

    def image_bytes(self) -> bytes | None:
        ref = self.ref()
        path = self.folder / ref
        return path.read_bytes() if ref and path.is_file() else None

    def which(self) -> str:
        """Which picked picture the device image is, '' for none."""
        data = self.image_bytes()
        if data is None:
            return ""
        for name, size in (
            ("red", RED), ("blue", BLUE), ("yellow", YELLOW), ("white", WHITE),
        ):  # fmt: skip
            if data == self.pick(size).read_bytes():
                return name
        return "other"

    def files(self) -> list[str]:
        return sorted(p.name for p in self.pictures.glob("device-image*"))

    def snapshot(self) -> dict[str, bytes]:
        return {
            str(p.relative_to(self.folder)): p.read_bytes()
            for p in sorted(self.folder.rglob("*"))
            if p.is_file()
        }


@pytest.fixture
def stick(program: Program, ui: Ui) -> Iterator[Stick]:
    """The Test Stick with a module file whose map has a background, no
    picture folder; put back after the test."""
    made = Stick(program)

    def clear() -> None:
        """Back to no image through the card's own menu (the program does
        not read an image dropped from the file by hand)."""
        entries = card_entries(ui, program)
        if "Remove Device Image" in entries:
            ch.choose(ui, program, "Remove Device Image")
            until("the image removed", lambda: made.ref() == "")
        else:
            close_menu(ui, program)

    clear()
    for left in made.pictures.glob("device-image*"):
        left.unlink()
    doc = made.doc()
    doc["nodes"] = [BG, CHIP]
    made.module.write_text(json.dumps(doc, indent=2), encoding="utf-8")
    if not (made.pictures / "device-photo.png").is_file():
        # An earlier test's teardown (nodes emptied) made the program remove the
        # picture, and it does not watch the file written back by hand: a change
        # through the card menu (Add, then Remove) tells it to look again.
        picked(ui, program, made, "Add Device Image\u2026", RED)
        until("the image", lambda: made.which() == "red")
        home_item(ui, program, "Remove Device Image")
        until("the image removed", lambda: made.ref() == "")
    yield made
    ui.close_all()
    clear()
    for left in made.pictures.glob("device-image*"):
        left.unlink()
    doc = made.doc()
    doc["nodes"] = []
    made.module.write_text(json.dumps(doc, indent=2), encoding="utf-8")


def until(what: str, ready: Callable[[], object], seconds: float = WAIT_S) -> None:
    deadline = time.monotonic() + seconds
    while not ready():
        assert time.monotonic() < deadline, f"Waited {seconds:.0f} s for {what}"
        time.sleep(POLL_S)


def answer(program: Program, path: Path) -> None:
    program.call("test.answer_dialog", path=str(path))


def card_entries(ui: Ui, program: Program) -> list[str]:
    """The rows of the Test Stick card's Device submenu, left closed."""
    ch.open_menu(ui, program, STICK)
    ch.open_submenu(ui, program, "Device")
    return [str(i["text"]) for i in ch.popup(ui, program) if i["kind"] != "item"]


def close_menu(ui: Ui, program: Program) -> None:
    wtools.key(ui, ch.main_title(program), "Esc")
    until("the menu closed", lambda: not ch.popup(ui, program))


def home_item(ui: Ui, program: Program, entry: str) -> None:
    ch.open_menu(ui, program, STICK)
    ch.choose(ui, program, entry, "Device")


def picked(ui: Ui, program: Program, stick: Stick, entry: str, colour) -> None:  # noqa: ANN001
    """Chooses `entry` (Add Image… / Change Image…) with the picker
    answered by a picture of this size."""
    answer(program, stick.pick(colour))
    home_item(ui, program, entry)


# --- Home: Add, Change, Remove (test_device_image_e2e) ----------------------------


def test_the_stick_starts_with_its_generated_picture(
    program: Program, ui: Ui, stick: Stick
) -> None:
    # The main window makes pictures/device-photo.png from the map's
    # background; the module file names no Device Image.
    until(
        "the generated picture",
        lambda: (stick.pictures / "device-photo.png").is_file(),
        30,
    )
    assert stick.ref() == ""
    assert stick.files() == []


def test_home_add_image_names_the_image_and_the_card_menu_offers_change(
    program: Program, ui: Ui, stick: Stick
) -> None:
    entries = card_entries(ui, program)
    assert "Add Device Image…" in entries, entries
    assert "Remove Device Image" not in entries, entries
    close_menu(ui, program)
    picked(ui, program, stick, "Add Device Image…", RED)
    until("the image named", lambda: stick.ref() != "")
    assert stick.ref() == "pictures/device-image.png"
    assert stick.which() == "red"
    assert stick.files() == ["device-image.png"]
    entries = card_entries(ui, program)
    assert "Change Device Image…" in entries, entries
    assert "Remove Device Image" in entries, entries
    assert "Add Device Image…" not in entries
    close_menu(ui, program)


def test_home_change_image_replaces_it(program: Program, ui: Ui, stick: Stick) -> None:
    picked(ui, program, stick, "Add Device Image…", RED)
    until("the first image", lambda: stick.which() == "red")
    picked(ui, program, stick, "Change Device Image…", BLUE)
    until("the changed image", lambda: stick.which() == "blue")
    # The new one has its own name and the old file is gone.
    assert stick.ref() == "pictures/device-image_1.png"
    assert stick.files() == ["device-image_1.png"]


def test_home_remove_image_drops_the_key_and_the_file(
    program: Program, ui: Ui, stick: Stick
) -> None:
    picked(ui, program, stick, "Add Device Image…", RED)
    until("the image", lambda: stick.which() == "red")
    home_item(ui, program, "Remove Device Image")
    until("the image removed", lambda: stick.ref() == "")
    assert stick.files() == []
    assert "deviceImage" not in stick.doc()


def test_setting_the_image_makes_no_generated_picture_again(
    program: Program, ui: Ui, stick: Stick
) -> None:
    photo = stick.pictures / "device-photo.png"
    until("the generated picture", photo.is_file, 30)
    made = photo.stat().st_mtime_ns
    picked(ui, program, stick, "Add Device Image…", RED)
    until("the image", lambda: stick.which() == "red")
    home_item(ui, program, "Remove Device Image")
    until("the image removed", lambda: stick.ref() == "")
    # A wrongly started render would have been queued by now: wait for the
    # program's queued work to be over, then look at the file.
    idle(program)
    assert photo.stat().st_mtime_ns == made


def test_home_undo_and_redo_step_through_each_change(
    program: Program, ui: Ui, stick: Stick
) -> None:
    picked(ui, program, stick, "Add Device Image…", RED)
    until("the image", lambda: stick.which() == "red")
    picked(ui, program, stick, "Change Device Image…", BLUE)
    until("the changed image", lambda: stick.which() == "blue")
    home_item(ui, program, "Remove Device Image")
    until("the image removed", lambda: stick.ref() == "")

    def step(entry: str, ready: Callable[[], object], what: str) -> None:
        ch.open_menu(ui, program, STICK)
        ch.choose(ui, program, entry)
        until(what, ready)

    # Undo Remove: the changed image (and its file) is back.
    step("Undo", lambda: stick.which() == "blue", "Undo Remove Image")
    assert stick.files() == ["device-image_1.png"]
    # Undo Change: the first image is back, the changed one's file gone.
    step("Undo", lambda: stick.which() == "red", "Undo Change Image")
    assert stick.files() == ["device-image.png"]
    # Undo Add: no image.
    step("Undo", lambda: stick.ref() == "", "Undo Add Image")
    assert stick.files() == []
    # Redo puts each back.
    step("Redo", lambda: stick.which() == "red", "Redo Add Image")
    step("Redo", lambda: stick.which() == "blue", "Redo Change Image")
    step("Redo", lambda: stick.ref() == "", "Redo Remove Image")
    assert stick.files() == []


# --- Module Setup: Add / Remove wait for Save Module, Cancel leaves it ------------


def open_setup(ui: Ui, program: Program) -> list[dict]:
    ch.open_menu(ui, program, STICK)
    ch.choose(ui, program, "Module Setup…", "Module")
    return wtools.wait(
        ui, SETUP, lambda r: named(r, "moduleSetupImage") is not None, "Module Setup"
    )


def setup_rows(ui: Ui) -> list[dict]:
    return wtools.read(ui, SETUP)


def close_setup(ui: Ui) -> None:
    ui.close(SETUP)
    until("Module Setup closed", lambda: SETUP not in ui.titles())


def test_module_setup_add_image_waits_for_save_then_names_it(
    program: Program, ui: Ui, stick: Stick
) -> None:
    items = open_setup(ui, program)
    assert named(items, "moduleSetupImage")["text"] == "Add Device Image…"  # type: ignore[index]
    assert named(items, "moduleSetupRemoveImage") is None
    before = stick.snapshot()
    answer(program, stick.pick(YELLOW))
    ui.act(SETUP, "moduleSetup.image")
    items = wtools.wait(
        ui, SETUP,
        lambda r: named(r, "moduleSetupRemoveImage") is not None,
        "Remove Image after picking",
    )  # fmt: skip
    # Nothing in the device folder changes before Save (03 S52, 07 S107).
    assert stick.snapshot() == before and stick.ref() == ""
    assert named(items, "moduleSetupImage")["text"] == "Change Device Image…"  # type: ignore[index]
    ui.act(SETUP, "moduleSetup.save")
    until("the image named", lambda: stick.ref() != "")
    assert stick.ref() == "pictures/device-image.png"
    assert stick.which() == "yellow"
    assert stick.files() == ["device-image.png"]
    # The device map is not touched.
    assert stick.doc()["nodes"] == [BG, CHIP]


def test_module_setup_remove_image_waits_for_save_then_drops_it(
    program: Program, ui: Ui, stick: Stick
) -> None:
    picked(ui, program, stick, "Add Device Image…", RED)
    until("the image", lambda: stick.which() == "red")
    items = open_setup(ui, program)
    assert named(items, "moduleSetupImage")["text"] == "Change Device Image…"  # type: ignore[index]
    assert named(items, "moduleSetupRemoveImage") is not None
    ui.act(SETUP, "moduleSetup.removeImage")
    wtools.wait(
        ui, SETUP,
        lambda r: named(r, "moduleSetupRemoveImage") is None,
        "Remove Image gone from the window",
    )  # fmt: skip
    # Nothing is gone until Save.
    assert stick.which() == "red"
    ui.act(SETUP, "moduleSetup.save")
    until("the image dropped", lambda: stick.ref() == "")
    assert stick.files() == []
    assert "deviceImage" not in stick.doc()
    assert stick.doc()["nodes"] == [BG, CHIP]


def test_module_setup_discard_leaves_the_folder_as_it_was(
    program: Program, ui: Ui, stick: Stick
) -> None:
    open_setup(ui, program)
    before = stick.snapshot()
    answer(program, stick.pick(WHITE))
    ui.act(SETUP, "moduleSetup.image")
    wtools.wait(
        ui, SETUP, lambda r: named(r, "moduleSetupRemoveImage") is not None, "the pick"
    )
    # Closing asks what to do with the change; Discard leaves it.
    ui.act(SETUP, "moduleSetup.cancel")
    asked = wtools.wait(
        ui, SETUP,
        lambda r: any(i.get("text") == "Discard" for i in r if i["kind"] == "button"),
        "the question",
    )  # fmt: skip
    assert any(i["text"] == "Discard" for i in asked)
    ui.act(SETUP, "message.discard")
    until("Module Setup closed", lambda: SETUP not in ui.titles())
    assert stick.snapshot() == before
    assert stick.ref() == "" and stick.files() == []


# --- Output and Logical Device cards ------------------------------------------------


def test_output_cards_take_no_image(program: Program, ui: Ui, stick: Stick) -> None:
    ch.open_menu(ui, program, "vJoy 1")
    ch.open_submenu(ui, program, "Device")
    entries = [str(i["text"]) for i in ch.popup(ui, program) if i["kind"] != "item"]
    assert not [e for e in entries if "Image" in e], entries
    close_menu(ui, program)
