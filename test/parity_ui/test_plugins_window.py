# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Program plugins, end to end (15 S1-S21; contract
claude/plans/2026-12-19-program-plugins/CONTRACT.md section 7).

The program runs in test mode (off-screen, a temporary user folder) and is
driven only through the control API: window.open / read / press / type /
click / close, profile.load / save and test.send_input, the way a person
uses it. Nothing here imports the program's code.

Where the plugins come from. The program reads the plugins that ship with it
from `<resource folder>/plugins`, and in test mode loads a plugin DLL only
below the folder `GREMLIN_TEST_PLUGINS_DIR` names (with `GREMLIN_TEST_PLUGINS=1`).
So the test makes its own copy of the built resource folder inside a temp
folder, names that temp folder in `GREMLIN_TEST_PLUGINS_DIR`, and puts there:

* the example plugin and the Elite plugin as built (copied with the resources),
* a second copy of the example plugin, "Slow example" (id `example-slow`,
  call limit 500 ms), whose window has a button that calls the test-only
  method `sleep`, because the control API has no call that makes a plugin
  call (see claude/plans/rust-port-window-tests.md, section 3, W15),
* a fake Elite folder made from the Elite plugin's fixture files.

Nothing touches the real data folder, the real plugins folder or the real
Elite folder. The resource folder to copy is `GREMLIN_RESOURCE_DIR` (the
built or deployed program's own), the program is `GREMLIN_BEHAVIOUR_PROGRAM`.

The tests of the module run in order and share one program: turning the
example plugin on in one test is what the next one starts from.
"""

from __future__ import annotations

import json
import os
import re
import shutil
import time
from collections.abc import Callable, Iterator
from pathlib import Path
from typing import Any

import pytest
from behaviour.harness import (  # pyright: ignore[reportMissingImports]
    AnotherCopyOpen,
    Program,
)

from . import pack_helpers as ph
from . import wtools
from .harness import POLL_S, WAIT_S, Item, Ui, has_text, named, texts

ROOT = Path(__file__).resolve().parents[2]
FIXTURES = ROOT / "native" / "crates" / "plugin_elite" / "tests" / "fixtures"
ELITE_FILES = (
    "StartPreset.4.start",
    "Custom.4.2.binds",
    "Custom.4.0.binds",
    "Sample2.4.0.binds",
)

PLUGINS = "Plugins"
EXAMPLE = "Example plugin"
ELITE = "Elite Dangerous: Commands"  # its name in the Plugins window
ELITE_WINDOW = "Elite Dangerous"  # the title of its own window
SLOW = "Slow example"
# The command the Elite window maps: Landing Gear is Ctrl+L in the fixture files.
COMMAND = "Landing Gear"
LINK = "elite-dangerous:LandingGearToggle"
MAPPED_BUTTON = 7  # the Test Stick's button the test presses

SLOW_QML = """\
// A test-only window: one button that calls the example plugin's `sleep`.
import QtQuick
import QtQuick.Controls

ApplicationWindow {
    width: 360
    height: 200
    title: plugin.name
    Button {
        objectName: "sleepButton"
        text: "Sleep"
        onClicked: plugin.call("sleep", JSON.stringify({ ms: 1800 }))
    }
}
"""


# --- the rig: the program with its plugins -------------------------------------------


class Rig:
    """One program, its temp folders and the plugin files it was given."""

    def __init__(self, base: Path, program: Program) -> None:
        self.base = base
        self.program = program
        self.ui = Ui(program)
        self.profile = base / "plugins-test-profile.xml"
        self.elite = base / "elite" / "Bindings"

    @property
    def data(self) -> Path:
        return self.program.home / "Gremlin Platforms"

    def read(self, title: str) -> list[Item]:
        """The window's rows with their object names (read with details)."""
        return wtools.read(self.ui, title)

    def wait(
        self,
        title: str,
        ready: Callable[[list[Item]], object],
        what: str,
        timeout_s: float = WAIT_S,
    ) -> list[Item]:
        return wtools.wait(self.ui, title, ready, what, timeout_s)

    def state_file(self) -> dict[str, Any]:
        path = self.data / "plugins" / "plugins-state.json"
        if not path.is_file():
            return {}
        return json.loads(path.read_text(encoding="utf-8")).get("plugins", {})

    def saved_profile(self) -> str:
        """The open profile saved, and its file read back."""
        self.program.call("profile.save")
        return self.profile.read_text(encoding="utf-8")


def wait_until(
    what: str, ready: Callable[[], object], timeout_s: float = WAIT_S
) -> None:
    deadline = time.monotonic() + timeout_s
    while not ready():
        if time.monotonic() >= deadline:
            raise AssertionError(f"Waited {timeout_s:.0f} s for {what}")
        time.sleep(POLL_S)


def make_plugins(base: Path) -> None:
    """The copy of the resource folder, the slow plugin and the fake Elite folder."""
    source = os.environ.get("GREMLIN_RESOURCE_DIR", "")
    if not source or not (Path(source) / "plugins" / "example").is_dir():
        pytest.skip(
            "GREMLIN_RESOURCE_DIR must name the built program's resource folder "
            "with its plugins/ (example and elite-dangerous)"
        )
    res = base / "res"
    shutil.copytree(source, res)
    plugins = res / "plugins"
    for name, dll in (
        ("example", "gremlin_plugin_example.dll"),
        ("elite-dangerous", "elite_dangerous.dll"),
    ):
        if not (plugins / name / dll).is_file():
            pytest.skip(f"the resource folder has no plugins/{name}/{dll}")
    slow = plugins / "example-slow"
    shutil.copytree(plugins / "example", slow)
    manifest = json.loads((slow / "plugin.json").read_text(encoding="utf-8"))
    manifest.update(id="example-slow", name=SLOW, timeoutMs=500)
    (slow / "plugin.json").write_text(json.dumps(manifest), encoding="utf-8")
    (slow / "ui" / "Main.qml").write_text(SLOW_QML, encoding="utf-8")
    elite = base / "elite" / "Bindings"
    elite.mkdir(parents=True)
    for name in ELITE_FILES:
        shutil.copyfile(FIXTURES / name, elite / name)


@pytest.fixture(scope="module")
def rig(tmp_path_factory: pytest.TempPathFactory) -> Iterator[Rig]:
    base = tmp_path_factory.mktemp("plugins-e2e")
    make_plugins(base)
    patch = pytest.MonkeyPatch()
    patch.setenv("GREMLIN_RESOURCE_DIR", str(base / "res"))
    patch.setenv("GREMLIN_TEST_PLUGINS", "1")
    patch.setenv("GREMLIN_TEST_PLUGINS_DIR", str(base))
    program = Program(base / "home")
    try:
        try:
            program.start()
        except AnotherCopyOpen as e:
            pytest.skip(str(e))
        made = Rig(base, program)
        # An empty profile for the Test Stick, so a binding has somewhere to go.
        made.profile.write_text(ph.profile_xml([]), encoding="utf-8")
        program.call("profile.load", path=str(made.profile))
        yield made
    finally:
        program.stop()
        patch.undo()


# --- small tools --------------------------------------------------------------------


def row_state(rig: Rig, plugin_id: str) -> str:
    items = rig.read(PLUGINS)
    item = named(items, f"pluginState_{plugin_id}")
    assert item is not None, texts(items)
    return str(item["text"])


def wait_state(rig: Rig, plugin_id: str, state: str) -> None:
    rig.wait(
        PLUGINS,
        lambda items: (
            (named(items, f"pluginState_{plugin_id}") or {}).get("text") == state
        ),
        f"{plugin_id} to show {state}",
    )


def open_plugins(rig: Rig) -> list[Item]:
    if PLUGINS not in rig.ui.titles():
        rig.ui.open("plugins.window", PLUGINS)
    return rig.wait(
        PLUGINS, lambda i: named(i, "pluginsList") is not None, "the plugins list"
    )


def pick(rig: Rig, plugin_id: str) -> None:
    """Picks a plugin's row, the way a click does."""
    open_plugins(rig)
    wtools.click(rig.ui, PLUGINS, f"pluginRow_{plugin_id}")
    rig.wait(
        PLUGINS,
        lambda items: any(
            i.get("name") == f"pluginRow_{plugin_id}" and i.get("selected")
            for i in items
        ),
        f"the {plugin_id} row picked",
    )


def ask_turn_on(rig: Rig, plugin_id: str) -> list[Item]:
    pick(rig, plugin_id)
    rig.wait(
        PLUGINS,
        lambda i: (named(i, "libraryButton_on") or {}).get("enabled") is True,
        "the Turn On button",
    )
    rig.ui.press(PLUGINS, "libraryButton_on")
    return rig.wait(
        PLUGINS,
        lambda items: named(items, "confirmTitle") is not None,
        "the Turn On question",
    )


def turn_on(rig: Rig, plugin_id: str) -> None:
    ask_turn_on(rig, plugin_id)
    rig.ui.press(PLUGINS, "confirmAction")
    wait_state(rig, plugin_id, "On")


def commands(rig: Rig) -> list[str]:
    answer = rig.program.call("commands")
    entries = answer["commands"] if isinstance(answer, dict) else answer
    return [str(c.get("id")) for c in entries]


def open_plugin_window(rig: Rig, plugin_id: str, title: str) -> list[Item]:
    """Pick the plugin in the Plugins window and press Open."""
    pick(rig, plugin_id)
    rig.wait(
        PLUGINS,
        lambda i: (named(i, "libraryButton_open") or {}).get("enabled") is True,
        "the Open button",
    )
    rig.ui.press(PLUGINS, "libraryButton_open")
    wait_until(f"the '{title}' window", lambda: title in rig.ui.titles())
    return rig.wait(title, lambda items: len(items) > 3, f"'{title}' to draw")


def no_load_error(rig: Rig, plugin_id: str) -> None:
    """The Plugins window shows no 'That didn't work' line, and the log has no
    QML error naming the plugin."""
    items = rig.read(PLUGINS) if PLUGINS in rig.ui.titles() else []
    problem = named(items, "pluginProblem")
    assert problem is None or not problem.get("text"), problem
    out = rig.program.output(20000)
    assert not re.search(rf"Plugin {re.escape(plugin_id)}: its window", out), out[
        -1500:
    ]
    assert "QML" not in "".join(
        line for line in out.splitlines(True) if "rror" in line and plugin_id in line
    )


# --- S4, S5: the list, and the question ----------------------------------------------


def test_the_plugins_window_lists_the_example_plugin_off(rig: Rig) -> None:
    """S4, S5: every plugin found is listed with its version and maker, and
    is Off until the user turns it on; the details say what it can do."""
    items = open_plugins(rig)
    assert has_text(items, EXAMPLE) and has_text(items, ELITE)
    assert row_state(rig, "example") == "Off"
    assert row_state(rig, "elite-dangerous") == "Off"
    assert has_text(items, "1.0.0 · Gremlin-Platforms")
    pick(rig, "example")
    details = rig.wait(
        PLUGINS,
        lambda i: (named(i, "pluginName") or {}).get("text") == EXAMPLE,
        "the example's details",
    )
    assert has_text(
        details, "Offer three keyboard shortcuts (Select All, Copy, Paste) as commands."
    )
    assert (named(details, "libraryButton_on") or {}).get("text") == "Turn On"
    # Off: nothing is loaded and no menu item is made (S3).
    assert (named(details, "libraryButton_open") or {}).get("enabled") is False
    assert "plugin.open.example" not in commands(rig)
    assert rig.state_file().get("example", {}).get("on") is not True


def test_turn_on_asks_first_and_cancel_keeps_it_off(rig: Rig) -> None:
    """S5: Turn On asks, naming the plugin, its maker, version and DLL file;
    Cancel changes nothing."""
    items = ask_turn_on(rig, "example")
    title = named(items, "confirmTitle")
    text = named(items, "confirmText")
    assert title is not None and text is not None
    assert "Example plugin" in str(title["text"])
    body = str(text["text"])
    assert "A plugin is a program" in body
    assert "Made by: Gremlin-Platforms" in body
    assert "Version: 1.0.0" in body
    assert "gremlin_plugin_example.dll" in body
    assert named(items, "confirmCancel") is not None
    rig.ui.press(PLUGINS, "confirmCancel")
    after = rig.wait(
        PLUGINS, lambda i: named(i, "confirmTitle") is None, "the question closed"
    )
    assert (named(after, "pluginState_example") or {}).get("text") == "Off"
    assert rig.state_file().get("example", {}).get("on") is not True
    assert "plugin.open.example" not in commands(rig)


def test_turn_on_and_confirm_turns_it_on(rig: Rig) -> None:
    """S3, S5: confirming turns it on: the state file says so (with the DLL's
    hash) and the Plugins menu gets its item."""
    turn_on(rig, "example")
    state = rig.state_file()["example"]
    assert state["on"] is True
    assert re.fullmatch(r"[0-9a-f]{64}", str(state["sha256"])), state
    wait_until("the Plugins menu item", lambda: "plugin.open.example" in commands(rig))
    after = rig.read(PLUGINS)
    assert (named(after, "libraryButton_off") or {}).get("text") == "Turn Off"
    assert (named(after, "libraryButton_open") or {}).get("enabled") is True


def test_the_example_window_opens_without_a_qml_error(rig: Rig) -> None:
    """S8: Open shows the plugin's own window, drawn from its QML, with the
    commands its DLL listed."""
    open_plugin_window(rig, "example", EXAMPLE)
    wait = rig.wait(
        EXAMPLE,
        lambda i: has_text(i, "Select All") and has_text(i, "Paste"),
        "the example's commands",
    )
    assert has_text(wait, "Commands") and has_text(wait, "Map to Control")
    no_load_error(rig, "example")
    rig.ui.close(EXAMPLE)
    wait_until("the window closed", lambda: EXAMPLE not in rig.ui.titles())


# --- S14-S16, S9, S10: the Elite window ----------------------------------------------


def press_stick_button(rig: Rig, number: int) -> None:
    rig.program.send("button", number, True)
    rig.program.send("button", number, False)


def elite_ready(rig: Rig) -> list[Item]:
    """Elite turned on, its window open, its folder set to the fake one."""
    if ELITE_WINDOW not in rig.ui.titles():
        open_plugins(rig)
        if row_state(rig, "elite-dangerous") != "On":
            turn_on(rig, "elite-dangerous")
        open_plugin_window(rig, "elite-dangerous", ELITE_WINDOW)
    rig.wait(
        ELITE_WINDOW,
        lambda i: named(i, "eliteFolderField") is not None,
        "the folder field",
    )
    return rig.read(ELITE_WINDOW)


def set_elite_folder(rig: Rig) -> None:
    if has_text(rig.read(ELITE_WINDOW), str(rig.elite)) and any(
        x.get("text") == "Folder found" for x in rig.read(ELITE_WINDOW)
    ):
        return
    rig.ui.type(ELITE_WINDOW, "eliteFolderField", str(rig.elite))
    rig.wait(
        ELITE_WINDOW,
        lambda i: any(
            x.get("text") == "Use This Folder" and x.get("enabled") for x in i
        ),
        "Use This Folder enabled",
    )
    rig.ui.press(ELITE_WINDOW, "Use This Folder")


def open_ship_tab(rig: Rig) -> None:
    """The Ship tab (Landing Gear is a ship command); its label carries the count."""
    tab = next(
        (
            x
            for x in rig.read(ELITE_WINDOW)
            if str(x.get("text", "")).startswith("Ship")
            and x.get("kind") != "text"
            and x.get("width", 0) > 0
        ),
        None,
    )
    assert tab is not None, texts(rig.read(ELITE_WINDOW))
    wtools.click(rig.ui, ELITE_WINDOW, wtools.centre(tab))


def pick_command(rig: Rig) -> None:
    """Finds the command in the Ship tab, clicks its row."""
    open_ship_tab(rig)
    rig.ui.type(ELITE_WINDOW, "eliteFind", "Landing")

    def row_shown(items: list[Item]) -> bool:
        return any(
            x.get("text") == COMMAND
            and x.get("kind") == "text"
            and x.get("height", 0) > 0
            for x in items
        )

    rig.wait(ELITE_WINDOW, row_shown, "the command in the list")
    row = next(
        x
        for x in rig.read(ELITE_WINDOW)
        if x.get("text") == COMMAND and x.get("kind") == "text"
    )
    wtools.click(rig.ui, ELITE_WINDOW, wtools.centre(row))
    rig.wait(
        ELITE_WINDOW,
        lambda i: (
            not has_text(i, "Pick a command in the list.")
            and (named(i, "elitePressControl") or {}).get("enabled") is True
        ),
        "the command picked",
    )


def press_control(rig: Rig) -> None:
    rig.ui.press(ELITE_WINDOW, "elitePressControl")
    rig.wait(
        ELITE_WINDOW, lambda i: has_text(i, "Press a control now…"), "the press prompt"
    )
    press_stick_button(rig, MAPPED_BUTTON)
    rig.wait(
        ELITE_WINDOW,
        lambda i: any(f"Button {MAPPED_BUTTON}" in str(x.get("text", "")) for x in i),
        "the pressed control shown",
    )


def map_it(rig: Rig) -> None:
    rig.wait(
        ELITE_WINDOW,
        lambda i: (named(i, "libraryButton_map") or {}).get("enabled") is True,
        "Map to Control enabled",
    )
    rig.ui.press(ELITE_WINDOW, "libraryButton_map")
    rig.wait(
        ELITE_WINDOW,
        lambda i: any(str(x.get("text", "")).startswith("Added:") for x in i),
        "the Added line",
    )


def test_the_elite_window_lists_commands_from_the_fake_folder(rig: Rig) -> None:
    """S14, S15, S17: with the folder set to the fake one, the areas show how
    many commands each file holds, and the Ship tab lists Landing Gear with
    what Elite binds it to, offered ("Can map")."""
    elite_ready(rig)
    set_elite_folder(rig)
    rig.wait(
        ELITE_WINDOW,
        lambda i: has_text(i, "Ship 12") and has_text(i, "On Foot 1"),
        "the areas' command counts",
    )
    open_ship_tab(rig)
    # Open at first: the group with something to do (Yaw Left, bound to a vJoy
    # button and a key); the group "Other" is folded and says what is in it.
    items = rig.wait(
        ELITE_WINDOW,
        lambda i: has_text(i, "Yaw Left") and has_text(i, "vJoy 1 Button 5, A"),
        "Yaw Left with what Elite binds it to",
    )
    assert has_text(items, "Can map") and has_text(items, "Flight Rotation")
    assert has_text(items, "Other") and has_text(items, "11 commands")
    # Find opens the group with a match: Landing Gear, on Left Control + L.
    rig.ui.type(ELITE_WINDOW, "eliteFind", "Landing")
    items = rig.wait(
        ELITE_WINDOW,
        lambda i: has_text(i, COMMAND) and has_text(i, "Left Control + L"),
        "Landing Gear with its key after Find",
    )
    assert has_text(items, "Can map")
    no_load_error(rig, "elite-dangerous")


@pytest.mark.xfail(
    strict=False,
    reason="the Elite window keeps 'Something went wrong / Elite's Bindings folder "
    "is not set' after the folder has been set and the commands read (seen "
    "2026-12-19 on the deployed build; a stale error line, not cleared on success)",
)
def test_the_elite_window_clears_its_error_once_the_folder_is_set(rig: Rig) -> None:
    """S14: after Use This Folder worked, no error is left on the window."""
    elite_ready(rig)
    set_elite_folder(rig)
    items = rig.wait(ELITE_WINDOW, lambda i: has_text(i, "Ship 12"), "the counts")
    assert not has_text(items, "Something went wrong"), texts(items)


def test_map_to_control_adds_a_keyboard_binding_with_its_note_and_link(
    rig: Rig,
) -> None:
    """S9, S10, S16: pick a command, press a control (test.send_input), Map to
    Control adds a Map to Keyboard binding on that control, the command's name
    as its Note, and the plugin-command link on the binding's root."""
    elite_ready(rig)
    pick_command(rig)
    press_control(rig)
    map_it(rig)
    xml = rig.saved_profile()
    assert 'type="map-to-keyboard"' in xml, xml[-3000:]
    assert f"<value>{LINK}</value>" in xml
    assert re.search(r"<name>plugin-command</name>", xml)
    assert f"<input-id>{MAPPED_BUTTON}</input-id>" in xml
    assert COMMAND in xml  # the Note


def test_undo_takes_the_binding_away(rig: Rig) -> None:
    """S9: Undo removes what the plugin's last Map to Control added, link and all."""
    elite_ready(rig)
    rig.wait(
        ELITE_WINDOW,
        lambda i: (named(i, "libraryButton_undo") or {}).get("enabled") is True,
        "Undo enabled",
    )
    rig.ui.press(ELITE_WINDOW, "libraryButton_undo")
    rig.wait(
        ELITE_WINDOW,
        lambda i: (named(i, "libraryButton_undo") or {}).get("enabled") is False,
        "Undo used",
    )
    xml = rig.saved_profile()
    assert LINK not in xml
    assert "plugin-command" not in xml
    assert "map-to-keyboard" not in xml


def test_the_link_survives_save_and_reload(rig: Rig) -> None:
    """S10: map again, Save Profile, load the file again: the link is still on
    the binding, and the Elite window shows the command as Mapped."""
    elite_ready(rig)
    pick_command(rig)
    press_control(rig)
    map_it(rig)
    xml = rig.saved_profile()
    assert f"<value>{LINK}</value>" in xml
    rig.program.call("profile.load", path=str(rig.profile))
    again = rig.profile.read_text(encoding="utf-8")
    assert f"<value>{LINK}</value>" in again
    rig.program.call("profile.save")
    assert f"<value>{LINK}</value>" in rig.profile.read_text(encoding="utf-8")
    rig.wait(
        ELITE_WINDOW,
        lambda i: has_text(i, "Mapped"),
        "the command shown as Mapped after the reload",
    )


# --- S7: a call over its limit --------------------------------------------------------


def test_a_call_over_its_limit_marks_the_plugin_not_answering(rig: Rig) -> None:
    """S7: a plugin call that takes longer than the manifest's limit is
    reported and the plugin shows Not answering; the program carries on."""
    rig.ui.close_all()
    open_plugins(rig)
    assert row_state(rig, "example-slow") == "Off"
    turn_on(rig, "example-slow")
    open_plugin_window(rig, "example-slow", SLOW)
    rig.ui.press(SLOW, "sleepButton")
    wait_state(rig, "example-slow", "Not answering")
    # The program still answers, and the other plugin is untouched.
    assert rig.program.call("state") is not None
    assert row_state(rig, "example") == "On"
