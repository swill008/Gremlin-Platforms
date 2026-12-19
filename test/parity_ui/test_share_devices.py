# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Sharing a stick between two people, end to end (D-SHARE-DEVICES; 01 S208,
03 S152-S153, 05 S183-S184, 08 S59a S132 S136-S139, 10 S14 S41 S48 S69-S71).

Two programs run one after the other, each on its own user folder, as two PCs:

* PC A (the `sent` fixture) makes a stick of its own, "Share Stick", with
  names, a map chip and a picture, two modes and one action of each kind a
  device file has to carry; it picks a sound through the Play Sound editor and
  exports the stick from Tools > Export / Import Device and from the Device
  Library. Both files are checked as files.
* PC B (the `PC` class) has another stick with the same name and another id
  (a probe stick is plugged and unplugged first, so the next stick gets the
  next number) and imports the file every route there is.

The ids come from the test rig: the Test Stick is number 1, A's stick is 2,
B's is 3. The audit scripts these were made from are in
claude/audits/2026-12-18-sharing-devices/. Everything is read the way a person
reads it (window.read) and pressed the way a person presses it; the vJoy
buttons come from test.read_outputs.

Every wait is bounded. Names of items that other agents chose are the
constants below: if a test fails on a name, correct it here.
"""

from __future__ import annotations

import collections
import json
import re
import time
import uuid
import wave
import xml.etree.ElementTree as ET
import zipfile
from collections.abc import Callable, Iterator
from dataclasses import dataclass
from pathlib import Path
from typing import Any
from xml.sax.saxutils import escape

import pytest
from behaviour.harness import (  # pyright: ignore[reportMissingImports]
    STICK_ID,
    AnotherCopyOpen,
    Program,
)

from . import card_helpers as ch
from . import library_helpers as lh
from . import pack_helpers as ph
from . import wtools
from .harness import POLL_S, WAIT_S, Item, Ui, named
from .test_library_copy_undo_names import LIBRARY, _says

# --- names other agents chose (contract CONTRACT.md); correct them here -------------
# The Library's Copy window: the box "Send them to" (S-LIB), the vJoy it is set to.
COPY_SEND_TO = "libraryCopySendTo"
SEND_TO_VJOY = "vJoy 1"
# The ticked box of Copy and of the import question starts with these words.
CREATE_TICK_START = "Create the"
# The plug-in question (08 S153): its title and buttons (S-ADOPT).
ASK_TITLE = "Apply the imported setup?"
ASK_APPLY = "Apply"
ASK_NOT_NOW = "Not Now"
# The editors (S-SOUND, S-LINK): the button that picks a sound, the one that
# closes the pane, and the Link… buttons.
SELECT_FILE = "Select File"
EDITOR_OK = "OK"
LINK = "Link…"
# Health (S-LINK): its window, command, and the line of its check.
HEALTH = "Health"
HEALTH_COMMAND = "tools.health"
HEALTH_STATUS = "healthStatus"
HEALTH_LINE = "healthLineMouse:"
# The file links (qml/FileLinks.qml in the base).
FILE_LINK_TITLE = "fileLinkTitle"
FILE_LINK_PATH = "fileLinkPath"
FILE_LINK_STATE = "fileLinkState"
FILE_LINK_BUTTON = "fileLinkButton"
# Text of the library's messages.
LIBRARY_RUNNING = "is running"

NAME = "Share Stick"
OTHER_ID = "ABCDEF01020311F08004444553540000"
WAV_NAME = "beep.wav"
RUN_ARGS = "--quiet --demo"
MODES_A = (("Default", ""), ("Combat", "Default"))
# What a file has: the modes the extra actions are put in.
EXTRA_MODES = {"Merge": "merge_axis", "Cond": "condition_axis_hat"}
PROFILES = Path(__file__).resolve().parents[1] / "behaviour" / "profiles"
LABELS = {
    "map-to-vjoy": "Map to vJoy",
    "map-to-keyboard": "Map to Keyboard",
    "run-command": "Run Command",
    "play-sound": "Play Sound",
    "load-profile": "Load Profile",
}


def stick_id(number: int) -> str:
    """The id of the fake stick with this number (as the test rig makes it)."""
    return (
        f"7e57{number:04x}-{number & 0xFFFF:04x}-7e57-7e57-"
        f"0000000000{number & 0xFF:02x}"
    )


A_ID = stick_id(2)
B_ID = stick_id(3)


# --- small tools --------------------------------------------------------------------


def wait_until(
    what: str, ready: Callable[[], object], timeout_s: float = WAIT_S
) -> None:
    deadline = time.monotonic() + timeout_s
    while not ready():
        assert time.monotonic() < deadline, f"Waited for {what}"
        time.sleep(POLL_S)


def all_text(items: list[Item]) -> str:
    return "\n".join(str(i.get("text", "")) for i in items if i.get("text"))


def start(home: Path) -> Program:
    program = Program(home)
    try:
        program.start()
    except AnotherCopyOpen as e:
        pytest.skip(str(e))
    return program


def tiny_wav(path: Path) -> bytes:
    path.parent.mkdir(parents=True, exist_ok=True)
    with wave.open(str(path), "wb") as out:
        out.setnchannels(1)
        out.setsampwidth(2)
        out.setframerate(8000)
        out.writeframes(b"\x00\x00" * 400)
    return path.read_bytes()


def load_text_profile(program: Program, path: Path) -> None:
    """Loads a profile file and answers the notices the load shows with OK."""
    program.call("profile.load", path=str(path))
    deadline = time.monotonic() + 3.0
    while time.monotonic() < deadline:
        for w in program.call("window.list"):
            if w["visible"] and (w["title"] == ph.NOTICE or w.get("popup")):
                try:
                    program.call(
                        "window.press",
                        window=w.get("window") or w["title"],
                        button="OK",
                    )
                except Exception:  # noqa: BLE001, S110 - a popup that has no OK
                    pass
        time.sleep(POLL_S)


def still_row(
    ui: Ui,
    title: str,
    pred: Callable[[Item], bool],
    what: str,
    timeout_s: float = WAIT_S,
) -> Item:
    """The first row `pred` finds, once three reads in a row find it in the
    same place (a list slides for a moment after it opens)."""
    deadline = time.monotonic() + timeout_s
    places: list[Any] = []
    while True:
        found = [i for i in wtools.read(ui, title) if pred(i)]
        places.append((found[0]["x"], found[0]["y"]) if found else None)
        if found and len(places) >= 3 and len(set(places[-3:])) == 1:
            return found[0]
        assert time.monotonic() < deadline, f"Waited for {what}"
        time.sleep(0.1)


# --- PC A: the sender ---------------------------------------------------------------


def _props(*items: tuple[str, str, str]) -> str:
    return "".join(
        f'<property type="{t}"><name>{n}</name><value>{escape(v)}</value></property>'
        for t, n, v in items
    )


def add_binding(
    root: ET.Element,
    device: str,
    mode: str,
    button: int,
    kind: str,
    body: str,
    activation: str = "press",
) -> None:
    """A button of `device` in `mode` with one action of this kind."""
    seed = f"{device}{mode}{button}"
    top = str(uuid.uuid5(uuid.NAMESPACE_DNS, "root" + seed))
    leaf = str(uuid.uuid5(uuid.NAMESPACE_DNS, "leaf" + seed))
    inputs = root.find("inputs")
    library = root.find("library")
    assert inputs is not None and library is not None
    inputs.append(
        ET.fromstring(
            f"<input><device-id>{device}</device-id><input-type>button</input-type>"
            f"<mode>{mode}</mode><input-id>{button}</input-id><action-configuration>"
            f"<root-action>{top}</root-action><behavior>button</behavior>"
            "</action-configuration></input>"
        )
    )
    library.append(
        ET.fromstring(
            f'<action id="{top}" type="root"><actions><action-id>{leaf}</action-id>'
            "</actions>"
            + _props(
                ("string", "action-label", "Root"),
                ("activation-mode", "activation-mode", "disallowed"),
            )
            + "</action>"
        )
    )
    library.append(
        ET.fromstring(
            f'<action id="{leaf}" type="{kind}">{body}'
            + _props(
                ("string", "action-label", LABELS[kind]),
                ("activation-mode", "activation-mode", activation),
            )
            + "</action>"
        )
    )


def vjoy_body(device: int, button: int) -> str:
    return _props(
        ("int", "vjoy-device-id", str(device)),
        ("int", "vjoy-input-id", str(button)),
        ("input_type", "vjoy-input-type", "button"),
        ("bool", "button-inverted", "False"),
    )


def key_body(scan: int) -> str:
    return (
        "<input>"
        + _props(("int", "scan-code", str(scan)), ("bool", "is-extended", "False"))
        + "</input>"
    )


def _children(root: ET.Element, tag: str) -> list[ET.Element]:
    found = root.find(tag)
    return list(found) if found is not None else []


def sender_profile(path: Path, home: Path, wav: Path) -> Path:
    """The sender's profile: every kind of action a device file carries."""
    root = ET.fromstring(
        ph.profile_xml(
            [
                (1, "Default", "vjoy", 1, A_ID),
                (5, "Default", "logical", 9, A_ID),
                (6, "Combat", "vjoy", 6, A_ID),
            ],
            MODES_A,
        )
    )
    # Map to vJoy on a vJoy that B's PC doesn't have, and the keyboard.
    add_binding(root, A_ID, "Default", 4, "map-to-vjoy", vjoy_body(2, 5), "both")
    add_binding(root, A_ID, "Default", 7, "map-to-keyboard", key_body(37), "both")
    add_binding(root, A_ID, "Default", 8, "map-to-keyboard", key_body(24), "both")
    # A program with arguments in the sender's home folder.
    add_binding(
        root,
        A_ID,
        "Default",
        20,
        "run-command",
        _props(
            ("string", "executable", str(home / "tools" / "hello.exe")),
            ("string", "arguments", RUN_ARGS),
        ),
    )
    # The sound is picked through the editor afterwards: it starts at a file
    # outside every device folder.
    add_binding(
        root,
        A_ID,
        "Default",
        21,
        "play-sound",
        _props(("string", "filename", str(wav)), ("int", "volume", "50")),
    )
    other = home / "profiles" / "other.xml"
    other.parent.mkdir(exist_ok=True)
    other.write_text(ph.profile_xml([]), encoding="utf-8")
    add_binding(
        root,
        A_ID,
        "Default",
        22,
        "load-profile",
        _props(("string", "load-profile", str(other))),
    )
    # Merge Axis and a Condition, each on this stick, as the behaviour
    # suite's profiles have them.
    modes = root.find("modes")
    inputs = root.find("inputs")
    library = root.find("library")
    assert modes is not None and inputs is not None and library is not None
    for mode, stem in EXTRA_MODES.items():
        text = (PROFILES / f"{stem}.xml").read_text(encoding="utf-8-sig")
        source = ET.fromstring(text.replace(STICK_ID, A_ID))
        for row in list(_children(source, "inputs")):
            if (row.findtext("device-id") or "") != A_ID:
                continue
            mode_el = row.find("mode")
            assert mode_el is not None
            mode_el.text = mode
            inputs.append(row)
        have = {a.get("id") for a in library}
        for action in list(_children(source, "library")):
            assert action.get("id") not in have, (mode, action.get("id"))
            library.append(action)
        el = ET.SubElement(modes, "mode")
        el.set("parent", "Default")
        el.text = mode
    ET.ElementTree(root).write(path, encoding="utf-8", xml_declaration=True)
    return path


def sender_module(png_name: str) -> str:
    """The sender's module file: ticks, names, a picture and a map chip."""
    picture = {
        "kind": "draw",
        "id": "d_share1",
        "shape": "image",
        "src": f"pictures/{png_name}",
        "plane": "background",
        "locked": False,
        "sockets": [],
        "fx": 0.2,
        "fy": 0.1,
        "fw": 0.5,
        "fh": 0.8,
    }
    chip = {
        "id": "b_share1",
        "kind": "btn",
        "hwId": 1,
        "prefix": "",
        "label": "",
        "friendly": "Trigger",
        "hotFx": 0.33,
        "hotFy": 0.36,
        "chipFx": 0.38,
        "chipFy": 0.35,
        "pin": "right",
        "spines": [],
        "curve": True,
        "chipSize": 18,
        "chipShape": "circle",
        "chipFill": "filled",
        "hotSize": 9,
        "hotShape": "round",
        "hotFill": "filled",
        "leaders": [],
        "hotHidden": True,
    }
    return json.dumps(
        {
            "kind": "control.hardware",
            "device": NAME,
            "space": "world",
            "page": 32000,
            "pageW": 32000,
            "pageH": 18000,
            "photoWell": 0.75,
            "direction": "source",
            "boundGuidLocal": "{" + A_ID.upper() + "}",
            "boundName": NAME,
            "claim": {
                "buttons": [1, 2, 3, 4, 5, 6, 7, 8, 20, 21, 22],
                "axes": [1, 2],
                "hats": [1],
                "keys": [],
                "friendly": {"button:1": "Trigger", "button:2": "Pinkie"},
            },
            "nodes": [picture, chip],
        }
    )


def pick_sound_in_editor(ui: Ui, program: Program, wav: Path) -> None:
    """Device Bindings of the stick > Button 21 > its Play Sound action >
    Select File (answered with `wav`) > OK."""
    main = ch.main_title(program)
    wtools.resize(ui, main, 1000, 2400)
    card = ch.wait_card(ui, program, NAME)
    wtools.click(ui, main, wtools.centre(card), count=2)
    items = wtools.wait(
        ui,
        main,
        lambda r: any(
            i["name"] == "rowName" and re.search(r"\b21\b", str(i["text"])) for i in r
        ),
        "the row of Button 21",
    )
    row = next(
        i
        for i in items
        if i["name"] == "rowName" and re.search(r"\b21\b", str(i["text"]))
    )
    # The action's line shows after the row is picked, or after a double click.
    found = False
    for count in (1, 2):
        wtools.click(ui, main, wtools.centre(row), count=count)
        try:
            wtools.wait(
                ui,
                main,
                lambda r: any(i["text"] == "Play Sound" for i in r),
                "the Play Sound line",
                timeout_s=4.0,
            )
            found = True
            break
        except AssertionError:
            continue
    assert found, "Button 21 shows no Play Sound line"
    line = next(i for i in wtools.read(ui, main) if i["text"] == "Play Sound")
    wtools.click(ui, main, wtools.centre(line))
    wtools.wait(
        ui,
        main,
        lambda r: any(i["text"] == SELECT_FILE for i in r),
        "Select File in the Play Sound editor",
    )
    program.call("test.answer_dialog", path=str(wav))
    ui.press(main, SELECT_FILE)
    kept = ph.modules(program) / NAME / "sounds" / wav.name
    wait_until(f"{kept} (the sound kept in the stick's folder)", kept.is_file)
    ui.press(main, EDITOR_OK)
    program.call("command.run", id="view.home")


def logical_rows(data: bytes | None) -> list[tuple[str, int, str]]:
    """The Logical Device's inputs; the program gives a row without an id one."""
    doc = json.loads(data or b"{}")
    rows = doc.get("logical-device", {}).get("controls", [])
    return [(row["type"], row["id"], row["label"]) for row in rows]


@dataclass
class Sent:
    """What PC A made: the two files and what they must not contain."""

    home: Path
    window_file: Path
    library_file: Path
    wav: bytes
    run_path: str


def library_export_current(ui: Ui, program: Program, target: Path) -> None:
    ui.open("tools.deviceLibrary", LIBRARY)
    wtools.resize(ui, LIBRARY, 1300, 1300)
    items = wtools.wait(
        ui,
        LIBRARY,
        lambda r: any(
            i["text"] == NAME and str(i["name"]).startswith("libraryRowName") for i in r
        ),
        "the stick's row in the Library",
    )
    name = next(
        str(i["name"])
        for i in items
        if i["text"] == NAME and str(i["name"]).startswith("libraryRowName")
    )
    wtools.click_when_still(ui, LIBRARY, name)
    target.unlink(missing_ok=True)
    program.call("test.answer_dialog", path=str(target))
    wtools.click(ui, LIBRARY, name, button="right")
    entry = still_row(
        ui,
        LIBRARY,
        lambda i: (
            bool(i.get("popup"))
            and i["kind"] == "text"
            and str(i["text"]).startswith("Export…")
        ),
        "the row menu's Export…",
    )
    wtools.click(ui, LIBRARY, wtools.centre(entry))
    wait_until(f"{target.name} to be written", target.is_file, 20.0)
    ui.close_all()


@pytest.fixture(scope="module")
def sent(tmp_path_factory: pytest.TempPathFactory) -> Iterator[Sent]:
    home = tmp_path_factory.mktemp("sender")
    files = tmp_path_factory.mktemp("share-files")
    program = start(home)
    try:
        ui = Ui(program)
        wav_file = home / "Sounds" / WAV_NAME
        wav = tiny_wav(wav_file)
        # The stick's own folder, written before it is plugged in (as the
        # program finds a device it knew).
        folder = ph.write_device(
            program, NAME, NAME, A_ID, [1], module=sender_module("photo.png")
        ).parent
        (folder / "pictures").mkdir(exist_ok=True)
        (folder / "pictures" / "photo.png").write_bytes(ph.png(40, 30))
        probe = program.call("test.plug", name=NAME, axes=8, buttons=128, hats=1)
        assert str(probe["device"]).lower() == A_ID, probe
        profile = sender_profile(home / "a profile.xml", home, wav_file)
        load_text_profile(program, profile)
        pick_sound_in_editor(ui, program, wav_file)
        program.call("profile.save")
        # Tools > Export / Import Device.
        window_file = files / "friend1.gmap"
        ph.open_window(ui)
        ph.choose_device(ui, NAME)
        wrote = ph.export_to(ui, program, window_file, author="Sam", note="A note")
        assert wrote["text"].startswith("Wrote "), wrote
        ui.close_all()
        # The Device Library's Export Current Setup.
        library_file = files / "lib-export.gmap"
        library_export_current(ui, program, library_file)
        yield Sent(
            home, window_file, library_file, wav, str(home / "tools" / "hello.exe")
        )
    finally:
        program.stop()


# --- PC A's two files ---------------------------------------------------------------


@pytest.mark.parametrize("route", ["window", "library"])
def test_both_exports_are_complete_and_name_nobody(sent: Sent, route: str) -> None:
    """08 S136, S138; 10 S14: the sound is inside, there is no exact copy of the
    folder, and neither the sender's home path nor its folder name is in the
    file; the program path is written as <user>."""
    path = sent.window_file if route == "window" else sent.library_file
    with zipfile.ZipFile(path) as archive:
        names = archive.namelist()
        assert not [n for n in names if n.split("/")[0] == "exact" or "/exact/" in n], (
            names
        )
        sounds = [n for n in names if n.endswith("sounds/" + WAV_NAME)]
        assert sounds, names
        assert archive.read(sounds[0]) == sent.wav
        text = ""
        for member in names:
            if member.lower().endswith((".png", ".jpg", ".jpeg", ".wav", ".gif")):
                continue
            body = archive.read(member).decode("utf-8-sig", "replace")
            lowered = body.lower()
            home = str(sent.home).lower()
            for shape in (home, home.replace("\\", "\\\\"), home.replace("\\", "/")):
                assert shape not in lowered, (member, shape)
            assert sent.home.name.lower() not in lowered, (member, sent.home.name)
            if member.lower().endswith(".json"):
                text += body
    # The program's path comes as <user>\tools\hello.exe, written as JSON text.
    assert "&lt;user&gt;" in text and "hello.exe" in text, text[:400]
    assert RUN_ARGS in text


# --- PC B: the receiver -------------------------------------------------------------


class PC:
    """A second PC: its own user folder, a probe stick plugged and unplugged so
    the next stick has number 3, and the profile "b profile" open."""

    def __init__(
        self, home: Path, *, own: bool = True, module: bool = True, sender: bool = False
    ) -> None:
        self.home = home
        self.G = home / "Gremlin Platforms"
        self.p = start(home)
        self.ui = Ui(self.p)
        # `sender`: the PC the file came from, so the stick has the file's id.
        self.gid = A_ID if sender else B_ID
        if not sender:
            probe = self.p.call("test.plug", name="Other", axes=1, buttons=1, hats=0)
            self.p.call("test.unplug", device=probe["device"])
        if module:
            ph.write_device(self.p, NAME, NAME, self.gid, [1, 2, 3])
        if own:
            self.plug()
        self.prof = home / "b profile.xml"
        wires = [
            (40, "Default", "vjoy", 40, self.gid),
            (3, "Default", "vjoy", 3, self.gid),
        ]
        self.prof.write_text(
            ph.profile_xml(wires if own else [], (("Default", ""),)),
            encoding="utf-8",
        )
        load_text_profile(self.p, self.prof)
        self.folder = ph.modules(self.p) / NAME
        self.logical = ph.modules(self.p) / "Logical Device" / "module.json"

    def plug(self) -> None:
        got = self.p.call("test.plug", name=NAME, axes=8, buttons=128, hats=1)
        assert str(got["device"]).lower() == self.gid, got

    def replug(self) -> None:
        got = self.p.call(
            "test.plug", name=NAME, axes=8, buttons=128, hats=1, device=self.gid
        )
        assert str(got["device"]).lower() == self.gid, got

    def main(self) -> str:
        return ch.main_title(self.p)

    # what the program wrote

    def saved(self) -> ET.Element:
        self.p.call("profile.save")
        return ET.parse(self.prof).getroot()

    def inputs(self, device: str | None = None) -> list[tuple[str, str, int]]:
        """(mode, type, number) of the stick's inputs in the saved profile."""
        want = (device or self.gid).lower()
        return sorted(
            (
                e.findtext("mode") or "",
                e.findtext("input-type") or "",
                int(e.findtext("input-id") or 0),
            )
            for e in self.saved().iter("input")
            if (e.findtext("device-id") or "").lower() == want
        )

    def modes(self) -> list[str]:
        modes = self.saved().find("modes")
        return [m.text or "" for m in (modes if modes is not None else [])]

    def logical_buttons(self) -> list[int]:
        doc = json.loads(self.logical.read_text(encoding="utf-8-sig"))
        rows = doc["logical-device"]["controls"]
        return [row["id"] for row in rows if row["type"] == "button"]

    def profile_text(self) -> str:
        self.p.call("profile.save")
        return self.prof.read_text(encoding="utf-8")

    def values(self, kind: str, name: str) -> list[str]:
        """The property `name` of every action of this type in the profile."""
        found = []
        for action in self.saved().iter("action"):
            if action.get("type") != kind:
                continue
            for prop in action.iter("property"):
                if prop.findtext("name") == name:
                    found.append(prop.findtext("value") or "")
        return found

    def logical_bytes(self) -> bytes | None:
        return self.logical.read_bytes() if self.logical.is_file() else None

    def sound(self) -> Path:
        return self.folder / "sounds" / WAV_NAME

    # the run

    def start_run(self) -> None:
        self.p.call("profile.save")
        self.p.call("run.start")
        deadline = time.monotonic() + 5.0
        while not self.p.call("state").get("run") and time.monotonic() < deadline:
            time.sleep(POLL_S)
        time.sleep(0.5)
        self.p.call("test.reset")

    def stop_run(self) -> None:
        self.p.call("run.stop")

    def vjoy_down(self) -> dict[str, list[int]]:
        out = self.p.call("test.read_outputs")["vjoy"]
        return {str(k): sorted(int(b) for b in v["buttons"]) for k, v in out.items()}

    def press(
        self, button: int, want: tuple[str, int] | None = None
    ) -> dict[str, list[int]]:
        """Holds a button; with `want` (vJoy, button) waits until it is down.
        Returns the vJoy buttons down while it was held."""
        self.p.call(
            "test.send_input", device=self.gid, kind="button", id=button, value=True
        )
        deadline = time.monotonic() + (4.0 if want else 0.8)
        seen = self.vjoy_down()
        while time.monotonic() < deadline:
            seen = self.vjoy_down()
            if want and want[1] in seen.get(want[0], []):
                break
            time.sleep(POLL_S)
        self.p.call(
            "test.send_input", device=self.gid, kind="button", id=button, value=False
        )
        time.sleep(0.2)
        return seen

    def assert_out(self, button: int, vjoy: str, number: int) -> None:
        seen = self.press(button, (vjoy, number))
        assert number in seen.get(vjoy, []), (button, vjoy, number, seen)

    def log_mark(self) -> int:
        answer = self.p.call("log", which="system", lines=1)
        file = Path(answer["file"])
        return file.stat().st_size if file.is_file() else 0

    def log_since(self, mark: int) -> str:
        answer = self.p.call("log", which="system", lines=1)
        file = Path(answer["file"])
        if not file.is_file():
            return ""
        return file.read_bytes()[mark:].decode("utf-8", "replace")


@pytest.fixture
def make_pc(tmp_path_factory: pytest.TempPathFactory) -> Iterator[Callable[..., PC]]:
    made: list[PC] = []

    def make(tag: str, **kw: bool) -> PC:
        pc = PC(tmp_path_factory.mktemp(tag), **kw)
        made.append(pc)
        return pc

    yield make
    for pc in made:
        try:
            pc.ui.close_all()
        finally:
            pc.p.stop()


# --- B: the import window -----------------------------------------------------------


def open_import(pc: PC, path: Path) -> list[Item]:
    ph.open_window(pc.ui)
    return ph.open_file(pc.ui, pc.p, path)


def import_asking(pc: PC, path: Path) -> list[Item]:
    """Opens the file and presses Import; returns the question's rows."""
    open_import(pc, path)
    return ph.press_import(pc.ui)


def import_done(pc: PC) -> dict[str, str]:
    """Presses Replace; waits for the message with Restore Import."""
    pc.ui.press(ph.TITLE, "packReplace")
    return ph.wait_message(pc.ui, "the import", lambda m: m["link"] == "Restore Import")


@pytest.mark.parametrize("module", [True, False], ids=["set-up", "never-set-up"])
def test_1_window_import_onto_the_one_stick_of_that_name(
    sent: Sent, make_pc: Callable[..., PC], module: bool
) -> None:
    """08 S59a, S132, S136, S137, S139; 05 S184; 03 S152."""
    pc = make_pc("b1", module=module)
    inputs_before = pc.inputs()
    modes_before = pc.modes()
    logical_before = pc.logical_bytes()
    items = open_import(pc, sent.window_file)
    assert named(items, "packTargetExisting")["checked"] is True  # type: ignore[index]
    assert named(items, "packImportDevice")["value"] == NAME  # type: ignore[index]
    assert named(items, "packTargetName")["text"] == NAME  # type: ignore[index]
    question = ph.press_import(pc.ui)
    shown = all_text(question)
    # The program with its arguments and Link…, unlinked, the path as <user>.
    titles = [str(i["text"]) for i in wtools.named_all(question, FILE_LINK_TITLE)]
    program_title = next(t for t in titles if "starts this program" in t)
    assert RUN_ARGS in program_title, titles
    paths = [str(i["text"]) for i in wtools.named_all(question, FILE_LINK_PATH)]
    assert "<user>\\tools\\hello.exe" in paths, paths
    states = {str(i["text"]) for i in wtools.named_all(question, FILE_LINK_STATE)}
    assert states == {"Not linked"}, states
    buttons = [str(i["text"]) for i in wtools.named_all(question, FILE_LINK_BUTTON)]
    assert buttons and set(buttons) == {LINK}, buttons
    # What else the file does: keys and the sound.
    assert "Types keys" in shown, shown
    assert "Brings 1 sound" in shown and WAV_NAME in shown, shown
    import_done(pc)
    # The sound is in B's stick folder, kept there.
    assert pc.sound().read_bytes() == sent.wav
    # Programs come unlinked, the path as it came; a sound is named by the
    # device folder, a user path is nowhere.
    runs = pc.values("run-command", "executable")
    assert runs and all(v.startswith("<unlinked>") for v in runs), runs
    assert any("hello.exe" in v for v in runs), runs
    loads = pc.values("load-profile", "load-profile")
    assert loads and all(v.startswith("<unlinked>") for v in loads), loads
    sounds = pc.values("play-sound", "filename")
    assert sounds and all(v.endswith(WAV_NAME) and "sounds" in v for v in sounds), (
        sounds
    )
    text = pc.profile_text().lower()
    assert str(sent.home).lower() not in text
    assert A_ID.lower() not in text
    # The buttons come out of vJoy; the unlinked program starts nothing and
    # logs nothing.
    pc.start_run()
    pc.assert_out(1, "1", 1)
    mark = pc.log_mark()
    pc.press(20)
    time.sleep(1.0)
    assert "hello" not in pc.log_since(mark).lower()
    pc.stop_run()
    # Restore Import takes everything back.
    pc.ui.press(ph.TITLE, "packUndo")
    ph.wait_message(pc.ui, "the restore", lambda m: m["text"].startswith("Restored"))
    assert not pc.sound().exists()
    assert pc.inputs() == inputs_before
    assert pc.modes() == modes_before
    if logical_before is not None:
        assert logical_rows(pc.logical_bytes()) == logical_rows(logical_before)
    assert not [v for v in pc.values("run-command", "executable")], (
        "the actions are back out"
    )


def test_2_two_sticks_of_the_name_choose_nothing(
    sent: Sent, make_pc: Callable[..., PC]
) -> None:
    pc = make_pc("b2", module=False)
    second = pc.p.call("test.plug", name=NAME, axes=8, buttons=128, hats=1)
    other = str(second["device"]).lower()
    assert other != pc.gid
    wait_until(
        "the second stick",
        lambda: any(str(d["guid"]).lower() == other for d in pc.p.call("devices")),
    )
    items = open_import(pc, sent.window_file)
    assert named(items, "packTargetNew")["checked"] is True  # type: ignore[index]
    assert named(items, "packTargetExisting")["checked"] is False  # type: ignore[index]
    assert named(items, "packImportDevice") is None


# --- B: the stick is plugged in after the import (03 S153) --------------------------


def imported_folder(pc: PC) -> Path | None:
    """The module folder an import as a new device made (its device.json has
    the mark "imported")."""
    root = ph.modules(pc.p)
    for folder in root.iterdir():
        device = folder / "device.json"
        if device.is_file() and "imported" in json.loads(
            device.read_text(encoding="utf-8-sig")
        ):
            return folder
    return None


def device_hex_of(folder: Path) -> str:
    return str(
        json.loads((folder / "device.json").read_text("utf-8-sig"))["id"]
    ).upper()


def import_before_the_stick(pc: PC, sent: Sent) -> None:
    items = open_import(pc, sent.window_file)
    assert named(items, "packTargetNew")["checked"] is True  # type: ignore[index]
    ph.press_import(pc.ui)
    import_done(pc)
    pc.ui.close_all()
    wait_until("the imported folder", lambda: imported_folder(pc) is not None)


def ask_rows(pc: PC) -> list[Item]:
    return wtools.wait(
        pc.ui,
        pc.main(),
        lambda r: (
            any(i["text"] == ASK_NOT_NOW for i in r)
            and any(i["text"] == ASK_APPLY for i in r)
        ),
        "the question about the imported setup",
        timeout_s=WAIT_S * 2,
    )


def test_3a_import_then_plug_in_asks_and_apply_moves_the_setup(
    sent: Sent, make_pc: Callable[..., PC]
) -> None:
    pc = make_pc("b3a", own=False, module=False)
    import_before_the_stick(pc, sent)
    assert pc.inputs() == []
    assert device_hex_of(imported_folder(pc)) == ph.device_hex(A_ID)  # type: ignore[arg-type]
    pc.plug()
    shown = all_text(ask_rows(pc))
    assert ASK_TITLE in shown, shown
    assert "Sam" in shown and NAME in shown, shown
    assert "autosave" in shown, shown
    pc.ui.press(pc.main(), ASK_APPLY)
    wait_until(
        "the bindings on B's stick",
        lambda: ("Default", "button", 1) in pc.inputs(),
        WAIT_S * 2,
    )
    wait_until(
        "the folder with B's id",
        lambda: any(
            (f / "device.json").is_file() and device_hex_of(f) == ph.device_hex(pc.gid)
            for f in ph.modules(pc.p).iterdir()
        ),
    )
    assert imported_folder(pc) is None, "the mark is gone"
    assert A_ID.lower() not in pc.profile_text().lower()
    pc.start_run()
    pc.assert_out(1, "1", 1)
    pc.stop_run()


def test_3b_not_now_changes_nothing_and_is_not_asked_again(
    sent: Sent, make_pc: Callable[..., PC]
) -> None:
    pc = make_pc("b3b", own=False, module=False)
    import_before_the_stick(pc, sent)
    folder = imported_folder(pc)
    assert folder is not None
    pc.plug()
    ask_rows(pc)
    pc.ui.press(pc.main(), ASK_NOT_NOW)
    wtools.wait(
        pc.ui,
        pc.main(),
        lambda r: not any(i["text"] == ASK_NOT_NOW for i in r),
        "the question to close",
    )
    assert pc.inputs() == []
    assert device_hex_of(folder) == ph.device_hex(A_ID)
    # Unplugged and plugged in again: not asked a second time.
    pc.p.call("test.unplug", device=pc.gid)
    time.sleep(1.0)
    pc.replug()
    deadline = time.monotonic() + 4.0
    while time.monotonic() < deadline:
        rows = wtools.read(pc.ui, pc.main())
        assert not any(i["text"] in (ASK_NOT_NOW, ASK_APPLY) for i in rows)
        time.sleep(0.3)
    assert pc.inputs() == []
    assert device_hex_of(folder) == ph.device_hex(A_ID)


# --- B: the Device Library ----------------------------------------------------------


def lib_records(pc: PC) -> list[dict[str, Any]]:
    path = pc.G / "device library" / "library.json"
    if not path.is_file():
        return []
    return list(json.loads(path.read_text(encoding="utf-8-sig"))["devices"])


def lib_open(pc: PC) -> None:
    pc.ui.open("tools.deviceLibrary", LIBRARY)
    wtools.resize(pc.ui, LIBRARY, 1300, 1300)


def lib_import(pc: PC, path: Path, *, own: bool = False) -> dict[str, Any]:
    """File > Import Device… in the Library; returns the record it made. own:
    the file is of a stick of this PC (the page offers no separate device), so
    it is added to that stick and the record is the stick's."""
    ui = pc.ui
    lib_open(pc)
    before = {r["key"] for r in lib_records(pc)}
    before_setups = {s["key"] for r in lib_records(pc) for s in r["setups"]}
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
    # The import page (10 S76): "A separate device" keeps these tests' meaning,
    # a device known by the id in the file; Import stores it.
    lh.wait_page(ui, "import")
    wtools.wait(
        ui,
        LIBRARY,
        lambda r: not any(i["text"] == "Checking…" for i in r),
        "the import page's file",
    )
    if not own:
        wtools.set_value(ui, LIBRARY, "libraryPageStick", lh.SEPARATE)
    ui.press(LIBRARY, "libraryButton_main")
    if own:
        wait_until(
            "the new configuration",
            lambda: {s["key"] for r in lib_records(pc) for s in r["setups"]}
            - before_setups,
            20.0,
        )
        lh.wait_page_closed(ui, "import", 30.0)
        return next(
            r
            for r in lib_records(pc)
            if any(s["key"] not in before_setups for s in r["setups"])
        )
    wait_until(
        "the new record", lambda: {r["key"] for r in lib_records(pc)} - before, 20.0
    )
    lh.wait_page_closed(ui, "import", 30.0)
    return next(r for r in lib_records(pc) if r["key"] not in before)


def lib_select(pc: PC, rec: dict[str, Any]) -> None:
    wtools.click_when_still(pc.ui, LIBRARY, f"libraryRowName_{rec['key']}")
    wtools.wait(
        pc.ui,
        LIBRARY,
        lambda r: bool(wtools.named_all(r, "libraryButton_save")),
        "the Copy button of the chosen row",
    )


def lib_copy_to_b(pc: PC, rec: dict[str, Any]) -> list[Item]:
    """Select the record, Copy…, choose B's stick; returns the window's rows."""
    ui = pc.ui
    lib_select(pc, rec)
    lh.press_button(ui, "copy")
    wtools.wait(
        ui,
        LIBRARY,
        lambda r: bool(wtools.named_all(r, "libraryCopyTo")),
        "the Copy window",
    )
    for label in (NAME, f"{NAME} [{ph.device_hex(pc.gid)[:8]}]"):
        try:
            wtools.set_value(ui, LIBRARY, "libraryCopyTo", label)
            break
        except Exception:  # noqa: BLE001 - the label with the id, then
            continue
    else:
        raise AssertionError("B's stick is not in the To box")
    return wtools.wait(
        ui,
        LIBRARY,
        lambda r: any("Before you copy" in str(i["text"]) for i in r),
        "the warnings of Copy",
    )


def says(pc: PC) -> str:
    return _says(wtools.read(pc.ui, LIBRARY))


def wait_says(pc: PC, start: str, what: str) -> str:
    result = ""

    def ready() -> bool:
        nonlocal result
        result = says(pc)
        return result.startswith(start)

    wait_until(what, ready, 30.0)
    return result


def test_4_library_copy_to_b_sends_missing_vjoy_to_vjoy_1_and_undo_redo(
    sent: Sent, make_pc: Callable[..., PC]
) -> None:
    """10 S41, S69; 08 S136."""
    pc = make_pc("b4")
    ui = pc.ui
    rec = lib_import(pc, sent.window_file)
    inputs_before = pc.inputs()
    modes_before = pc.modes()
    logical_before = pc.logical_bytes()
    rows = lib_copy_to_b(pc, rec)
    shown = all_text(rows)
    assert "vJoy 2 isn't on this PC" in shown, shown
    assert "Send them to" in shown, shown
    assert re.search(r"Makes \d+ modes", shown), shown
    assert "Types keys" in shown and WAV_NAME in shown, shown
    # Programs with Link… in the question, not linked.
    assert wtools.named_all(rows, FILE_LINK_BUTTON), shown
    box = wtools.named_all(rows, COPY_SEND_TO)
    if box:
        wtools.set_value(ui, LIBRARY, COPY_SEND_TO, SEND_TO_VJOY)
    create = next(
        (
            i
            for i in rows
            if i["kind"] == "check" and str(i["text"]).startswith(CREATE_TICK_START)
        ),
        None,
    )
    assert create is not None, shown
    if not create["checked"]:
        wtools.click(ui, LIBRARY, wtools.centre(create))
    ui.press(LIBRARY, "libraryButton_main")
    wait_says(pc, "Copied.", "the copy's message")
    # The setup is B's: bindings, modes, a Logical Device input, the sound.
    assert ("Default", "button", 1) in pc.inputs()
    assert {"Combat", "Merge", "Cond"} <= set(pc.modes())
    assert pc.sound().read_bytes() == sent.wav
    claimed = pc.logical_buttons()
    assert 9 in claimed, claimed
    assert A_ID.lower() not in pc.profile_text().lower()
    pc.start_run()
    pc.assert_out(1, "1", 1)
    pc.assert_out(4, "1", 5)  # vJoy 2 here is vJoy 1
    pc.stop_run()
    after = pc.inputs()
    # Undo takes everything back: inputs, modes, Logical Device inputs, sounds.
    ui.press(LIBRARY, "undoBarUndo")
    wait_says(pc, "Undone.", "the undo's message")
    assert pc.inputs() == inputs_before
    assert pc.modes() == modes_before
    if logical_before is not None:
        assert logical_rows(pc.logical_bytes()) == logical_rows(logical_before)
    assert 9 not in pc.logical_buttons()
    assert not pc.sound().exists()
    # Redo brings it back.
    ui.press(LIBRARY, "undoBarRedo")
    wait_until(
        "the redo",
        lambda: bool(says(pc)) and not says(pc).startswith("Undone."),
        30.0,
    )
    wait_until("the bindings back", lambda: pc.inputs() == after, 30.0)
    assert {"Combat", "Merge", "Cond"} <= set(pc.modes())
    assert pc.sound().read_bytes() == sent.wav
    assert 9 in pc.logical_buttons()
    pc.start_run()
    pc.assert_out(1, "1", 1)
    pc.stop_run()


def test_5_library_make_active_puts_the_bindings_in_the_open_profile(
    sent: Sent, make_pc: Callable[..., PC]
) -> None:
    """10 S48, S81: a device file of this very stick is made active (its bindings
    go into the open profile)."""
    pc = make_pc("b5", sender=True)
    ui = pc.ui
    old = {s["key"] for r in lib_records(pc) for s in r["setups"]}
    rec = lib_import(pc, sent.window_file, own=True)
    assert pc.inputs() == [("Default", "button", 3), ("Default", "button", 40)]
    # The configuration has no name (the file had none): its row shows its
    # date (10 S73); Make Active (10 S81) puts it on the stick.
    setup = next(s["key"] for s in rec["setups"] if s["key"] not in old)
    lh.select_setup(ui, rec["key"], setup)
    lh.press_button(ui, "active")
    lh.wait_page(ui, "active")
    ask = wtools.wait(
        ui,
        LIBRARY,
        lambda r: not any(i["text"] == "Checking…" for i in r),
        "the Make Active page's checks",
    )
    question = all_text(ask)
    assert "open profile" in question and "b profile" in question, question
    ui.press(LIBRARY, "libraryButton_main")
    wait_until(
        "the bindings in the open profile",
        lambda: ("Default", "button", 1) in pc.inputs(),
        30.0,
    )
    pc.start_run()
    pc.assert_out(1, "1", 1)
    pc.stop_run()


def test_6_copy_while_the_profile_runs_is_refused_and_writes_nothing(
    sent: Sent, make_pc: Callable[..., PC]
) -> None:
    """10 S71."""
    pc = make_pc("b6")
    ui = pc.ui
    rec = lib_import(pc, sent.window_file)
    inputs_before = pc.inputs()
    modes_before = pc.modes()
    logical_before = pc.logical_bytes()
    pc.start_run()
    try:
        lib_select(pc, rec)
        try:
            lh.press_button(ui, "copy")
            wtools.wait(
                ui,
                LIBRARY,
                lambda r: bool(wtools.named_all(r, "libraryButton_main")),
                "the Copy window",
                timeout_s=4.0,
            )
            ui.press(LIBRARY, "libraryButton_main")
        except Exception:  # noqa: BLE001 - refused at the button
            pass
        wait_until(
            "the refusal",
            lambda: LIBRARY_RUNNING in all_text(wtools.read(ui, LIBRARY)),
            10.0,
        )
    finally:
        pc.stop_run()
    assert pc.inputs() == inputs_before
    assert pc.modes() == modes_before
    assert not pc.sound().exists()
    if logical_before is not None:
        assert logical_rows(pc.logical_bytes()) == logical_rows(logical_before)


def test_7_two_files_of_one_model_stay_two_devices_and_removing_one_keeps_b(
    sent: Sent, make_pc: Callable[..., PC], tmp_path: Path
) -> None:
    """10 S70."""
    pc = make_pc("b7")
    ui = pc.ui
    second = tmp_path / "friend2.gmap"
    ph.with_other_id(sent.window_file, second, OTHER_ID)
    module_before = (pc.folder / "module.json").read_bytes()
    first = lib_import(pc, sent.window_file)
    other = lib_import(pc, second)
    assert first["key"] != other["key"]
    assert first["guid"] != other["guid"], (first, other)
    name = f"libraryRowName_{first['key']}"
    wtools.click_when_still(ui, LIBRARY, name)
    wtools.click(ui, LIBRARY, name, button="right")
    entry = still_row(
        ui,
        LIBRARY,
        lambda i: (
            bool(i.get("popup"))
            and i["kind"] == "text"
            and str(i["text"]).startswith("Remove from Library")
        ),
        "the menu's Remove from Library",
    )
    wtools.click(ui, LIBRARY, wtools.centre(entry))
    ask = wtools.wait(
        ui,
        LIBRARY,
        lambda r: any(
            i.get("popup")
            and i["kind"] == "button"
            and str(i["text"]).startswith("Remove")
            for i in r
        ),
        "the Remove question",
    )
    go = next(
        i
        for i in ask
        if i.get("popup")
        and i["kind"] == "button"
        and str(i["text"]).startswith("Remove")
    )
    wtools.click(ui, LIBRARY, wtools.centre(go))
    wait_until(
        "the record to go",
        lambda: first["key"] not in {r["key"] for r in lib_records(pc)},
        20.0,
    )
    assert other["key"] in {r["key"] for r in lib_records(pc)}
    # B's own stick keeps its folder, its id and its module file.
    assert device_hex_of(pc.folder) == ph.device_hex(pc.gid)
    assert (pc.folder / "module.json").read_bytes() == module_before


# --- B: Health's Not linked (01 S208) ------------------------------------------------


def test_8_health_lists_not_linked_and_link_points_the_program_at_the_file(
    sent: Sent, make_pc: Callable[..., PC]
) -> None:
    pc = make_pc("b8")
    ui = pc.ui
    import_asking(pc, sent.window_file)
    import_done(pc)
    ui.close_all()
    target = pc.home / "linked" / "hello.exe"
    target.parent.mkdir()
    target.write_bytes(b"MZ")
    ui.open(HEALTH_COMMAND, HEALTH)

    def status(items: list[Item]) -> str:
        found = wtools.named_all(items, HEALTH_STATUS)
        return str(found[0]["text"]) if found else ""

    items = wtools.wait(
        ui,
        HEALTH,
        lambda r: (
            bool(re.search(r"\d+ files? not linked", status(r)))
            and any(i["text"].startswith("Not linked") for i in r)
        ),
        "the Not linked check and the count in the top line",
    )
    # The toolbar's number, once the program has counted: vJoy 2 is missing here.
    wait_until("the toolbar's number", lambda: pc.p.call("state")["health"] > 0)
    number = pc.p.call("state")["health"]
    count = int(re.search(r"(\d+) files? not linked", status(items)).group(1))  # type: ignore[union-attr]
    assert count == 2, status(items)  # Run Command and Load Profile
    # Find the line of the program (its Why says so) and press Link….
    # A line is a row with an object name only: click it by that name.
    chosen = False
    for number_of_line in range(2, 30):  # 0 and 1 are headings, a click folds them
        try:
            wtools.click(ui, HEALTH, f"{HEALTH_LINE}{number_of_line}")
        except Exception:  # noqa: BLE001 - there is no such line
            continue
        try:
            shown = wtools.wait(
                ui,
                HEALTH,
                lambda r: any("starts a program" in str(i["text"]) for i in r),
                "the Why of the program",
                timeout_s=2.0,
            )
        except AssertionError:
            continue
        assert any(i["text"] == LINK for i in shown), all_text(shown)
        chosen = True
        break
    assert chosen, "no line starts a program"
    pc.p.call("test.answer_dialog", path=str(target))
    ui.press(HEALTH, LINK)

    def linked() -> bool:
        return any(
            Path(v.replace("/", "\\")) == target
            for v in pc.values("run-command", "executable")
        )

    wait_until("the program to be linked to the picked file", linked, 20.0)
    wait_until(
        "one file less in the top line",
        lambda: "1 file not linked" in status(wtools.read(ui, HEALTH)),
        20.0,
    )
    # Not linked isn't a fault: the toolbar's number stays.
    assert pc.p.call("state")["health"] == number
    # Plain checks of the shape so a rename shows up here and not elsewhere.
    assert (
        collections.Counter(str(i["name"]) for i in wtools.read(ui, HEALTH))[
            HEALTH_STATUS
        ]
        == 1
    )


def test_9_a_logical_input_an_import_made_works_at_once(
    sent: Sent, make_pc: Callable[..., PC], tmp_path: Path
) -> None:
    """08 S122: the stick's button 5 sends to Logical Device button 9, which the
    import makes; button 9 presses vJoy button 33 in the next Run. Fails on the
    old code: a Run knew the Logical Device as it was when the program started."""
    pc = make_pc("b9")
    import_asking(pc, sent.window_file)
    import_done(pc)
    pc.ui.close_all()
    pc.p.call("profile.save")
    assert 9 in pc.logical_buttons()
    logical = "f0af472f-8e17-493b-a1eb-7333ee8543f2"
    path = tmp_path / "through.xml"
    path.write_text(
        ph.profile_xml(
            [(5, "Default", "logical", 9, pc.gid), (9, "Default", "vjoy", 33, logical)],
            (("Default", ""),),
        ),
        encoding="utf-8",
    )
    pc.prof = path
    load_text_profile(pc.p, path)
    pc.start_run()
    pc.assert_out(5, "1", 33)
    pc.stop_run()
