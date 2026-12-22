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

import datetime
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
from .harness import POLL_S, WAIT_S, Item, Ui, has_text, named, need, texts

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
ELITE_WINDOW = "Elite Dangerous: Commands"  # the title of its own window
SLOW = "Slow example"
# objectNames the gripe-2 build adds (contract gripes2/CONTRACT.md, study-qml.md).
# Guesses are marked; if Q1/Q2 name one differently, fix it here only.
N_OPEN_BINDINGS = "eliteOpenBindingsFolder"  # study-qml item 2
N_OPEN_GAME = "eliteOpenGameFolder"  # study-qml item 2
N_NOT_BOUND = "eliteNotBound"  # study-qml item 7
N_WATCH = "eliteWatch"  # study-qml item 9
N_CONFLICTS_TAB = "eliteConflictsTab"  # study-qml item 10 (may be unnamed)
N_HARDWARE = "eliteHardware"  # existing
N_HW_RESET = "eliteHardwareReset"  # study-qml item 12
N_HW_APPLY = "eliteHardwareApply"  # study-qml item 12
DASH = "\u2014"
# The command the Elite window maps: Landing Gear is Ctrl+L in the fixture files.
COMMAND = "Landing Gear"
LINK = "elite-dangerous:LandingGearToggle"
EA = "plugin.eliteDangerous."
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
        need(self.program, "profile.save")
        return str(need(self.program, "profile.get", part="xml")["xml"])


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


@pytest.fixture(autouse=True)
def no_window_left_open(rig: Rig) -> None:
    """Every test starts with no window open: an earlier test's Elite window (or its
    popup) is not left for this one, whatever the order."""
    rig.ui.close_all()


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
    if PLUGINS not in rig.ui.shown_titles():
        rig.ui.open("plugins.window", PLUGINS)
    return rig.wait(
        PLUGINS, lambda i: named(i, "pluginsList") is not None, "the plugins list"
    )


def pick(rig: Rig, plugin_id: str) -> None:
    """Picks a plugin's row, the way a click does."""
    open_plugins(rig)
    rig.ui.act(PLUGINS, "plugins.select", row=plugin_id)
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
        "the Enable button",
    )
    rig.ui.act(PLUGINS, "plugins.enable", row=plugin_id)
    return rig.wait(
        PLUGINS,
        lambda items: named(items, "confirmTitle") is not None,
        "the Enable question",
    )


def turn_on(rig: Rig, plugin_id: str) -> None:
    ask_turn_on(rig, plugin_id)
    rig.ui.act(PLUGINS, "message.yes")
    wait_state(rig, plugin_id, "On")


def ensure_state(rig: Rig, plugin_id: str, state: str) -> None:
    """Leaves the plugin "On" or "Off", whatever an earlier test (any order) left."""
    open_plugins(rig)
    if row_state(rig, plugin_id) == state:
        return
    if state == "On":
        turn_on(rig, plugin_id)
        return
    rig.ui.close_all()  # the plugin's own window shows "The plugin is off"
    open_plugins(rig)
    pick(rig, plugin_id)
    rig.ui.act(PLUGINS, "plugins.disable", row=plugin_id)
    wait_state(rig, plugin_id, "Off")


def commands(rig: Rig) -> list[str]:
    answer = rig.program.call("commands")
    entries = answer["commands"] if isinstance(answer, dict) else answer
    return [str(c.get("id")) for c in entries]


def open_plugin_window(rig: Rig, plugin_id: str, title: str) -> list[Item]:
    """Pick the plugin in the Plugins window and press Settings (was Open)."""
    pick(rig, plugin_id)
    rig.wait(
        PLUGINS,
        lambda i: (named(i, "libraryButton_open") or {}).get("enabled") is True,
        "the Settings button",
    )
    rig.ui.act(PLUGINS, "plugins.open", row=plugin_id)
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
    ensure_state(rig, "example", "Off")
    ensure_state(rig, "elite-dangerous", "Off")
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
    # The card shows the plugin's lines together in one text.
    assert "Offer three keyboard shortcuts (Select All, Copy, Paste) as commands." in (
        (named(details, "pluginCan") or {}).get("text") or ""
    )
    assert (named(details, "libraryButton_on") or {}).get("text") == "Enable"
    # Off: nothing is loaded and no menu item is made (S3).
    assert (named(details, "libraryButton_open") or {}).get("enabled") is False
    # G1: the button that opens the plugin's window says Settings, not Open.
    assert (named(details, "libraryButton_open") or {}).get("text") == "Settings"
    assert "plugin.open.example" not in commands(rig)
    assert rig.state_file().get("example", {}).get("on") is not True


def test_turn_on_asks_first_and_cancel_keeps_it_off(rig: Rig) -> None:
    """S5: Enable asks, naming the plugin, its maker, version and DLL file;
    Cancel changes nothing."""
    ensure_state(rig, "example", "Off")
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
    rig.ui.act(PLUGINS, "message.cancel")
    after = rig.wait(
        PLUGINS, lambda i: named(i, "confirmTitle") is None, "the question closed"
    )
    assert (named(after, "pluginState_example") or {}).get("text") == "Off"
    assert rig.state_file().get("example", {}).get("on") is not True
    assert "plugin.open.example" not in commands(rig)


def test_turn_on_and_confirm_turns_it_on(rig: Rig) -> None:
    """S3, S5: confirming turns it on: the state file says so (with the DLL's
    hash) and the Plugins menu gets its item."""
    ensure_state(rig, "example", "Off")
    turn_on(rig, "example")
    state = rig.state_file()["example"]
    assert state["on"] is True
    assert re.fullmatch(r"[0-9a-f]{64}", str(state["sha256"])), state
    wait_until("the Plugins menu item", lambda: "plugin.open.example" in commands(rig))
    after = rig.read(PLUGINS)
    assert (named(after, "libraryButton_off") or {}).get("text") == "Disable"
    assert (named(after, "libraryButton_open") or {}).get("enabled") is True


def test_the_example_window_opens_without_a_qml_error(rig: Rig) -> None:
    """S8: Open shows the plugin's own window, drawn from its QML, with the
    commands its DLL listed."""
    ensure_state(rig, "example", "On")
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


def chip_text(rig: Rig) -> str:
    return str((named(rig.read(ELITE_WINDOW), "eliteFolderChip") or {}).get("text", ""))


def use_folder(rig: Rig, folder: Path) -> None:
    """Types the folder into Elite's Bindings folder field and presses Use This
    Folder (objectName eliteUseBindingsFolder: the text is now close to
    "Use This Game Folder", so the button is found by its name)."""
    rig.ui.type(ELITE_WINDOW, "eliteFolderField", str(folder))
    rig.wait(
        ELITE_WINDOW,
        lambda i: (named(i, "eliteUseBindingsFolder") or {}).get("enabled") is True,
        "Use This Folder enabled",
    )
    rig.ui.act(ELITE_WINDOW, EA + "folder.use", path=str(folder))


_LOG_FOLDERS: list[int] = []  # one new folder per use: Use This Folder is
# disabled while the field already holds the same path


def use_folder_with_log(rig: Rig, log_text: str) -> Path:
    """Copies the fake Elite files to a NEW folder, writes a
    BindingLoadingErrors.log with `log_text` there and points Elite at it."""
    _LOG_FOLDERS.append(1)
    folder = rig.base / f"elite-log-{len(_LOG_FOLDERS)}" / "Bindings"
    folder.mkdir(parents=True)
    for name in ELITE_FILES:
        shutil.copyfile(FIXTURES / name, folder / name)
    (folder / "BindingLoadingErrors.log").write_text(log_text, encoding="utf-8")
    use_folder(rig, folder)
    return folder


def set_elite_folder(rig: Rig) -> None:
    field = named(rig.read(ELITE_WINDOW), "eliteFolderField") or {}
    if field.get("text") == str(rig.elite):
        # Already the fake folder: Use This Folder is off for the same path, so wait
        # for the window's read of it to finish instead.
        try:
            rig.wait(
                ELITE_WINDOW,
                lambda i: (
                    (named(i, "eliteFolderChip") or {}).get("text") == "Folder found"
                ),
                "the folder found",
                5,
            )
            return
        except AssertionError:
            # Still reading, or the read was missed: Use This Folder stays off for the
            # same path (correct), so read it again as a person would.
            rig.ui.act(ELITE_WINDOW, "plugin.eliteDangerous.folder.readAgain")
            rig.wait(
                ELITE_WINDOW,
                lambda i: (
                    (named(i, "eliteFolderChip") or {}).get("text") == "Folder found"
                ),
                "the folder found after Read Again",
            )
            return
    use_folder(rig, rig.elite)
    rig.wait(
        ELITE_WINDOW,
        lambda i: (named(i, "eliteFolderChip") or {}).get("text") == "Folder found",
        "the folder found again",
    )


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
    rig.ui.act(ELITE_WINDOW, EA + "tab.select", row="Ship")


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
    rig.ui.act(ELITE_WINDOW, EA + "command.select", row=COMMAND)
    rig.wait(
        ELITE_WINDOW,
        lambda i: (
            not has_text(i, "Pick a command in the list.")
            and (named(i, "elitePressControl") or {}).get("enabled") is True
        ),
        "the command picked",
    )


def press_popup_open(items: list[Item]) -> bool:
    """The press popup is shown: its items carry the popup's objectName in
    `popup` (a Popup has no item of its own with that name)."""
    return any(x.get("popup") == "elitePressPopup" for x in items)


def press_control(rig: Rig) -> None:
    rig.ui.act(ELITE_WINDOW, EA + "press.control")
    rig.wait(
        ELITE_WINDOW,
        lambda i: press_popup_open(i),
        "the press popup",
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
    rig.ui.act(ELITE_WINDOW, EA + "map")
    rig.wait(
        ELITE_WINDOW,
        lambda i: any(str(x.get("text", "")).startswith("Added:") for x in i),
        "the Added line",
    )


def find_tab(items: list[Item], label: str) -> Item | None:
    """A tab button by its text start (tabs may carry a count) and size."""
    return next(
        (
            x
            for x in items
            if str(x.get("text", "")).startswith(label)
            and x.get("kind") != "text"
            and x.get("width", 0) > 0
        ),
        None,
    )


def on_commands_tab(items: list[Item]) -> bool:
    """A commands tab is current: the Find box shows (Compare and Conflicts hide it)."""
    f = named(items, "eliteFind")
    return f is not None and f.get("visible", True) is not False


def test_the_elite_window_opens_on_general_not_compare(rig: Rig) -> None:
    """G4: the first time, the Elite window opens on General (a commands tab,
    Find shown), never on Compare, and with nothing picked Compare says what
    to do. Failed on the old build: the static Compare tab was index 0, so the
    window opened on Compare with "There's no difference between them."."""
    # The window remembers the last commands tab (Compare never): put it on General
    # and close the window, whatever the earlier tests chose.
    elite_ready(rig)
    rig.ui.act(ELITE_WINDOW, EA + "tab.select", row="General")
    rig.ui.close(ELITE_WINDOW)
    wait_until("the window closed", lambda: ELITE_WINDOW not in rig.ui.titles())
    items = elite_ready(rig)
    items = rig.wait(ELITE_WINDOW, on_commands_tab, "a commands tab current")
    general = find_tab(items, "General")
    assert general is not None, texts(items)
    assert general.get("checked") is not False, general
    assert not has_text(items, "There's no difference between them."), texts(items)
    compare = find_tab(items, "Compare")
    assert compare is not None, texts(items)
    rig.ui.act(ELITE_WINDOW, EA + "tab.select", row="Compare")
    items = rig.wait(
        ELITE_WINDOW,
        lambda i: (
            has_text(i, "Pick keybinds to compare with yours.")
            or has_text(i, "Import keybinds to compare them with yours.")
        ),
        "the empty Compare text",
    )
    assert not has_text(items, "There's no difference between them."), texts(items)
    # Compare is never remembered: close and open again.
    rig.ui.close(ELITE_WINDOW)
    wait_until("the window closed", lambda: ELITE_WINDOW not in rig.ui.titles())
    elite_ready(rig)
    rig.wait(ELITE_WINDOW, on_commands_tab, "a commands tab current after reopening")


def test_the_elite_window_lists_commands_from_the_fake_folder(rig: Rig) -> None:
    """S14, S15, S17: with the folder set to the fake one, the areas show how
    many commands each file holds, and the Ship tab lists Landing Gear with
    what Elite binds it to. G10: no "Can map" tag any more (a command that can
    be mapped has no tag; only Mapped and Not offered are shown)."""
    elite_ready(rig)
    set_elite_folder(rig)
    rig.wait(
        ELITE_WINDOW,
        lambda i: has_text(i, "Ship 12") and has_text(i, "On Foot 1"),
        "the areas' command counts",
    )
    open_ship_tab(rig)
    # Open at first: the group with something to do (Yaw Left, bound to a vJoy
    # button and a key); the group "Other" (the two ids the table lacks) is folded
    # and says what is in it.
    items = rig.wait(
        ELITE_WINDOW,
        lambda i: (
            has_text(i, "Yaw Left")
            and has_text(i, "vJoy 1 \u00b7 Button 5")
            and has_text(i, "A")
        ),
        "Yaw Left with what Elite binds it to, one column a kind",
    )
    assert has_text(items, "Keyboard") and has_text(items, "Controller"), texts(items)
    assert not has_text(items, "Can map"), texts(items)
    assert has_text(items, "Flight Rotation")
    assert has_text(items, "Other") and has_text(items, "2 commands")
    # Find opens the group with a match: Landing Gear, on Left Control + L.
    rig.ui.type(ELITE_WINDOW, "eliteFind", "Landing")
    items = rig.wait(
        ELITE_WINDOW,
        lambda i: has_text(i, COMMAND) and has_text(i, "Left Control + L"),
        "Landing Gear with its key after Find",
    )
    assert not has_text(items, "Can map"), texts(items)
    no_load_error(rig, "elite-dangerous")


def test_the_elite_window_clears_its_error_once_the_folder_is_set(rig: Rig) -> None:
    """S14: after Use This Folder worked, no error is left on the window. Failed on the
    first build (the error from the first read stayed, 2026-12-19)."""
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
    set_elite_folder(rig)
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
    # Maps one itself: Undo has something to take away whatever ran before.
    elite_ready(rig)
    set_elite_folder(rig)
    # An empty profile, so no earlier test's mapped binding is left to outlive Undo.
    rig.profile.write_text(ph.profile_xml([]), encoding="utf-8")
    rig.program.call("profile.load", path=str(rig.profile))
    pick_command(rig)
    press_control(rig)
    map_it(rig)
    rig.wait(
        ELITE_WINDOW,
        lambda i: (named(i, "libraryButton_undo") or {}).get("enabled") is True,
        "Undo enabled",
    )
    rig.ui.act(ELITE_WINDOW, EA + "undo")
    # Undo stays enabled when an earlier change of the plugin (its keybinds files)
    # can still be taken back, so the proof is the profile, not the button.
    rig.wait(
        ELITE_WINDOW,
        lambda i: has_text(i, "The plugin's last change was taken back."),
        "the undo note",
    )
    wait_until("the link gone", lambda: LINK not in rig.saved_profile())
    xml = rig.saved_profile()
    assert LINK not in xml
    assert "plugin-command" not in xml
    assert "map-to-keyboard" not in xml


def test_the_link_survives_save_and_reload(rig: Rig) -> None:
    """S10: map again, Save Profile, load the file again: the link is still on
    the binding, and the Elite window shows the command as Mapped."""
    elite_ready(rig)
    set_elite_folder(rig)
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


# --- gripes G1-G11: what changed in the windows (contract 2026-12-19) ---


def test_the_details_are_one_box_a_section_with_wrapped_text(rig: Rig) -> None:
    """G2, S12: the Plugins window's details show one box a section (objectNames
    pluginCan, pluginReads, pluginWrites, pluginWhere) with the text wrapped
    inside, never cut with "…". Failed on the old build: the details were a box
    a line (the Library's card) with no such objectNames, and long lines were
    elided. G-writes: the Elite plugin's "It can change" section shows (S27)."""
    elite_ready(rig)
    pick(rig, "elite-dangerous")
    items = rig.wait(
        PLUGINS,
        lambda i: (
            bool((named(i, "pluginCan") or {}).get("text"))
            and bool((named(i, "pluginWrites") or {}).get("text"))
        ),
        "the details' sections",
    )
    for name in ("pluginCan", "pluginReads", "pluginWrites", "pluginWhere"):
        item = named(items, name)
        assert item is not None, (name, texts(items))
        text = str(item.get("text", ""))
        assert text, name
        assert "\u2026" not in text and "..." not in text, (name, text)
    assert "Bindings" in str(named(items, "pluginWrites")["text"])
    assert has_text(items, "It can change")


def test_the_plugins_window_layout_has_bullets_and_a_visible_where(
    rig: Rig,
) -> None:
    """Gripe 2-3: the list takes about a third of the window, "What it can do"
    is one text with a line for each bullet, and "Where it is" is one line and
    visible without scrolling. Failed on the old build: the list was 0.42 of the
    width, the lines ran together and Where it is was cut off below."""
    elite_ready(rig)
    pick(rig, "elite-dangerous")
    items = rig.wait(
        PLUGINS,
        lambda i: bool((named(i, "pluginWhere") or {}).get("text")),
        "the details",
    )
    # The read joins a box's lines with spaces, so count the bullet marks drawn
    # inside the box: one for each line of the plugin's "can" list.
    box = named(items, "pluginCan")
    marks = [
        i
        for i in items
        if i.get("text") == "\u2022" and box["y"] <= i["y"] <= box["y"] + box["height"]
    ]
    assert len(marks) >= 2, (box, marks)
    where = named(items, "pluginWhere")
    assert "\n" not in str(where["text"]) and "\u00b7" in str(where["text"]), where
    assert where.get("visible", True) is not False, where
    # Elite lists ten things it can do and five files it reads, which at the
    # default 980 x 760 run to 990 high (the picture's window was taller); check
    # that nothing hides Where it is at a window tall enough for that content.
    wtools.resize(rig.ui, PLUGINS, 980, 1080)
    items = rig.wait(
        PLUGINS,
        lambda i: bool((named(i, "pluginWhere") or {}).get("text")),
        "the details at the default size",
    )
    where = named(items, "pluginWhere")
    geo = wtools.geometry(rig.ui, PLUGINS)
    assert where["y"] + where["height"] <= geo["height"], (where, geo)
    lst = named(items, "pluginsList")
    assert lst is not None and lst["width"] < 0.4 * geo["width"], (lst, geo)


def test_the_plugins_list_right_click_menu(rig: Rig) -> None:
    """G8: right-click on a plugin in the Plugins window opens a menu with
    Settings, Disable (Enable when off), Open Plugin's Folder and Remove….
    Failed on the old build: the list had no menu (objectName pluginMenu)."""
    open_plugins(rig)
    # real click: the right-click menu is what is tested
    wtools.click(rig.ui, PLUGINS, "pluginRow_elite-dangerous", button="right")
    rig.ui.wait_for(PLUGINS, stable=True)
    shown = rig.ui.popup_texts()
    for want in ("Settings", "Open Plugin's Folder", "Remove\u2026"):
        assert want in shown, shown
    assert "Disable" in shown or "Enable" in shown, shown
    wtools.key(rig.ui, PLUGINS, "Escape")
    rig.ui.wait_for(PLUGINS, stable=True)
    assert not rig.ui.popups(), "the menu stayed open after Esc"


def test_the_folder_chip_and_list_follow_what_the_read_found(rig: Rig) -> None:
    """G5, G6: a folder with no StartPreset.4.start shows the amber "Folder not
    found" chip (eliteFolderChip), the list says "Bindings Not Found" and the
    area counts are cleared; the good folder gives "Folder found" again. Failed
    on the old build: the chip said "Folder found" whenever a path was typed, and
    the old list and counts stayed after a failed read."""
    elite_ready(rig)
    set_elite_folder(rig)
    rig.wait(ELITE_WINDOW, lambda i: has_text(i, "Ship 12"), "the counts")
    empty = rig.base / "elite" / "NoStartPreset"
    empty.mkdir(parents=True, exist_ok=True)
    rig.ui.type(ELITE_WINDOW, "eliteFind", "")
    try:
        use_folder(rig, empty)
        items = rig.wait(
            ELITE_WINDOW,
            lambda i: (
                (named(i, "eliteFolderChip") or {}).get("text") == "Folder not found"
            ),
            "the Folder not found chip",
        )
        items = rig.wait(
            ELITE_WINDOW,
            lambda i: has_text(i, "Bindings Not Found"),
            "Bindings Not Found in the list",
        )
        assert not has_text(items, "Ship 12"), texts(items)
        assert not has_text(items, "On Foot 1"), texts(items)
        assert not has_text(items, "Yaw Left"), texts(items)
    finally:
        use_folder(rig, rig.elite)
    after = rig.wait(
        ELITE_WINDOW,
        lambda i: (
            (named(i, "eliteFolderChip") or {}).get("text") == "Folder found"
            and has_text(i, "Ship 12")
        ),
        "Folder found and the counts back",
    )
    assert not has_text(after, "Bindings Not Found"), texts(after)


def test_the_elite_window_names_both_folders(rig: Rig) -> None:
    """G3, G4: the Elite window has Elite's Bindings folder (eliteFolderField)
    and a Game folder row (eliteGameFolderField, eliteUseGameFolder). Failed on
    the old build: it had one field called "Elite folder"."""
    elite_ready(rig)
    items = rig.read(ELITE_WINDOW)
    assert named(items, "eliteGameFolderField") is not None, texts(items)
    assert named(items, "eliteUseGameFolder") is not None, texts(items)
    assert named(items, "eliteUseBindingsFolder") is not None, texts(items)
    assert has_text(items, "Elite's Bindings folder"), texts(items)
    assert has_text(items, "Game folder"), texts(items)
    assert not has_text(items, "Elite folder"), texts(items)


def test_press_to_bind_control_opens_a_popup_that_esc_closes(rig: Rig) -> None:
    """G9, G8: the press button says "Press to Bind Control"; pressing it opens
    the popup (elitePressPopup) with "Press a control…" and "Esc to cancel";
    Esc closes only the popup and the window stays open. Failed on the old
    build: the button said "Press a control now…" and Esc had no popup to close."""
    elite_ready(rig)
    set_elite_folder(rig)
    pick_command(rig)
    button = named(rig.read(ELITE_WINDOW), "elitePressControl")
    assert button is not None and button.get("text") == "Press to Bind Control"
    rig.ui.act(ELITE_WINDOW, EA + "press.control")
    items = rig.wait(
        ELITE_WINDOW,
        lambda i: press_popup_open(i) and has_text(i, "Esc to cancel"),
        "the press popup",
    )
    assert has_text(items, "Press a control\u2026"), texts(items)
    assert not has_text(items, "Press a control now\u2026"), texts(items)
    wtools.key(rig.ui, ELITE_WINDOW, "Escape")
    rig.wait(
        ELITE_WINDOW,
        lambda i: not has_text(i, "Esc to cancel"),
        "the popup closed by Esc",
    )
    assert ELITE_WINDOW in rig.ui.titles()
    assert named(rig.read(ELITE_WINDOW), "elitePressControl") is not None


def test_vjoy_order_rows_have_a_check_button(rig: Rig) -> None:
    """G11: each vJoy Order row has a button "Check" (eliteCheck_0, ...).
    Failed on the old build: no such objectName (the row's button had another
    name and text)."""
    elite_ready(rig)
    set_elite_folder(rig)
    items = rig.wait(
        ELITE_WINDOW,
        lambda i: named(i, "eliteCheck_0") is not None,
        "the first vJoy Order row's Check button",
    )
    assert (named(items, "eliteCheck_0") or {}).get("text") == "Check"


# --- gripe list 2 (2026-12-19 evening): what changed in the windows ---


def test_the_command_list_has_keyboard_and_controller_columns(rig: Rig) -> None:
    """Gripe 2-1: each group heading names two columns, Keyboard and
    Controller; a command that can take a controller control but has none
    shows "\u2014" in the Controller column and its key in the Keyboard column.
    Failed on the old build: one joined text ("vJoy 1 Button 5, A"), no column
    headings, no dash."""
    elite_ready(rig)
    set_elite_folder(rig)
    open_ship_tab(rig)
    rig.ui.type(ELITE_WINDOW, "eliteFind", "Landing")
    items = rig.wait(
        ELITE_WINDOW,
        lambda i: has_text(i, COMMAND) and has_text(i, "Left Control + L"),
        "Landing Gear with its key",
    )
    assert has_text(items, "Keyboard") and has_text(items, "Controller"), texts(items)
    assert has_text(items, DASH), texts(items)
    # The key and the dash are separate cells: no joined text.
    assert not any(", " in t and "Left Control" in t for t in texts(items))
    rig.ui.type(ELITE_WINDOW, "eliteFind", "")


def test_open_folder_buttons_follow_the_folder(rig: Rig) -> None:
    """Gripe 2-2: both folder rows have an Open Folder button, enabled when
    the folder exists and disabled when the typed one is missing. Failed on the
    old build: no such buttons."""
    elite_ready(rig)
    set_elite_folder(rig)
    items = rig.read(ELITE_WINDOW)
    for name in (N_OPEN_BINDINGS, N_OPEN_GAME):
        assert named(items, name) is not None, (name, texts(items))
    assert named(items, N_OPEN_BINDINGS)["text"] == "Open Folder"
    assert named(items, N_OPEN_BINDINGS).get("enabled") is True
    missing = rig.base / "elite" / "NoSuchFolder"
    rig.ui.type(ELITE_WINDOW, "eliteFolderField", str(missing))
    try:
        rig.wait(
            ELITE_WINDOW,
            lambda i: (named(i, N_OPEN_BINDINGS) or {}).get("enabled") is False,
            "Open Folder disabled for a missing folder",
        )
    finally:
        rig.ui.type(ELITE_WINDOW, "eliteFolderField", str(rig.elite))
    rig.wait(
        ELITE_WINDOW,
        lambda i: (named(i, N_OPEN_BINDINGS) or {}).get("enabled") is True,
        "Open Folder enabled again",
    )


def test_the_header_has_no_path_and_the_chip_is_with_the_folder(rig: Rig) -> None:
    """Gripe 2-6: the Folder found chip sits in the Bindings folder row and the
    header repeats no path; the path is only in the folder field. Failed on the
    old build: chip and path were in the header line."""
    elite_ready(rig)
    set_elite_folder(rig)
    items = rig.read(ELITE_WINDOW)
    field = named(items, "eliteFolderField")
    chip = named(items, "eliteFolderChip")
    assert field is not None and chip is not None, texts(items)
    assert field.get("text") == str(rig.elite)
    others = [
        i
        for i in items
        if i.get("name") != "eliteFolderField"
        and str(i.get("text", "")) == str(rig.elite)
    ]
    assert not others, others
    # Same row as the field (the header is far above it).
    assert abs(chip["y"] - field["y"]) < max(field["height"], chip["height"]), (
        chip,
        field,
    )


def test_not_bound_filters_the_list_and_counts_the_tabs(rig: Rig) -> None:
    """Gripe 2-7: the Not bound tick box (text starts "Not bound" with a
    count) keeps only commands with nothing bound; the tabs then show their
    not-bound numbers, and unticking brings "Ship 12" back. Failed on the old
    build: no such box."""
    elite_ready(rig)
    set_elite_folder(rig)
    open_ship_tab(rig)
    rig.wait(ELITE_WINDOW, lambda i: has_text(i, "Yaw Left"), "Yaw Left listed")
    box = named(rig.read(ELITE_WINDOW), N_NOT_BOUND)
    assert box is not None, texts(rig.read(ELITE_WINDOW))
    assert str(box["text"]).startswith("Not bound"), box
    rig.ui.act(ELITE_WINDOW, EA + "filter.notBound", value=True)
    try:
        items = rig.wait(
            ELITE_WINDOW,
            lambda i: not has_text(i, "Yaw Left") and not has_text(i, "Ship 12"),
            "bound commands hidden and the tabs recounted",
        )
        assert find_tab(items, "Ship") is not None, texts(items)
        # Cargo Scoop is the one Ship command with nothing bound, so its group
        # says "1 not bound" and shows only it. (Landing Gear's name may still
        # show in the Map to Control panel from an earlier test.)
        assert has_text(items, "Cargo Scoop"), texts(items)
        assert any("\u00b7 1 not bound" in t for t in texts(items)), texts(items)
        assert re.search(r"\d", str(named(items, N_NOT_BOUND)["text"])), items
    finally:
        rig.ui.act(ELITE_WINDOW, EA + "filter.notBound", value=False)
    rig.wait(
        ELITE_WINDOW,
        lambda i: has_text(i, "Ship 12") and has_text(i, "On Foot 1"),
        "the tab labels back with the box off",
    )


def test_watch_is_on_by_default_and_there_is_a_conflicts_tab(rig: Rig) -> None:
    """Gripe 2-9, 2-10: the setting "Watch Elite's keybinds in the background"
    is ticked by default, and a Conflicts tab exists. Failed on the old build:
    neither."""
    elite_ready(rig)
    items = rig.read(ELITE_WINDOW)
    watch = named(items, N_WATCH)
    assert watch is not None, texts(items)
    assert "Watch" in str(watch["text"]), watch
    assert watch.get("checked") is True, watch
    assert named(items, N_CONFLICTS_TAB) is not None or find_tab(items, "Conflicts"), (
        texts(items)
    )


def test_the_hardware_section_shows_for_your_keybinds(rig: Rig) -> None:
    """Gripe 2-5, 2-12: with Your keybinds the window shows one Hardware
    section with Reset to Default and Apply (both off until a pick changes).
    Failed on the old build: the section showed only for imported keybinds."""
    elite_ready(rig)
    set_elite_folder(rig)
    items = rig.wait(
        ELITE_WINDOW, lambda i: named(i, N_HARDWARE) is not None, "the Hardware section"
    )
    assert has_text(items, "Hardware"), texts(items)
    reset = named(items, N_HW_RESET)
    apply = named(items, N_HW_APPLY)
    assert reset is not None and reset["text"] == "Reset to Default", texts(items)
    assert apply is not None and apply["text"] == "Apply", texts(items)
    assert reset.get("enabled") is False and apply.get("enabled") is False


# --- S7: a call over its limit --------------------------------------------------------


def test_a_call_over_its_limit_marks_the_plugin_not_answering(rig: Rig) -> None:
    """S7: a plugin call that takes longer than the manifest's limit is
    reported and the plugin shows Not answering; the program carries on."""
    rig.ui.close_all()
    ensure_state(rig, "example-slow", "Off")
    ensure_state(rig, "example", "On")
    turn_on(rig, "example-slow")
    open_plugin_window(rig, "example-slow", SLOW)
    # real click: the plugin's own button has no action
    rig.ui.press(SLOW, "sleepButton")
    wait_state(rig, "example-slow", "Not answering")
    # The program still answers, and the other plugin is untouched.
    assert rig.program.call("state") is not None
    assert row_state(rig, "example") == "On"


def test_missing_devices_not_found_message(rig: Rig) -> None:
    """15 S43: Elite's log says "Missing devices: GamePad"; the Missing devices
    box's Details lists it as "an Xbox-style controller" with a Show in
    Hardware button and the closing "Plug it in, or use Hardware..." line.
    Failed on the old build: Details only had the bare device name and no
    button."""
    elite_ready(rig)
    use_folder_with_log(rig, "Missing devices: GamePad\n")
    try:
        rig.wait(
            ELITE_WINDOW,
            lambda i: named(i, "eliteMissingDetails") is not None,
            "the Details button",
        )
        rig.ui.act(ELITE_WINDOW, EA + "missing.details")
        items = rig.wait(
            ELITE_WINDOW,
            lambda i: named(i, "eliteNotFoundText_0") is not None,
            "the not-found card",
        )
        # The log's GamePad is not used by the fixture keybinds: a plain bullet, no button.
        # The card is the device the fixture keybinds use that is not plugged in now.
        items = rig.wait(
            ELITE_WINDOW,
            lambda i: has_text(i, "An Xbox-style controller was missing."),
            "the log line in plain words",
        )
        assert has_text(items, "Your keybinds no longer use it."), texts(items)
        assert has_text(
            items,
            "Elite won't load these keybinds until these are plugged in or moved.",
        ), texts(items)
        assert has_text(items, "Why this matters"), texts(items)
        button = named(items, "eliteShowInHardware_0")
        assert button is not None, texts(items)
        assert button["text"] == "Show in Hardware", button
        assert has_text(
            items, "Plug it in, or use Hardware to move its binds to another device."
        ), texts(items)
    finally:
        wtools.key(rig.ui, ELITE_WINDOW, "Escape")


# --- 15 S43: the older-report sentence -----------------------------------------

STALE_WHY = (
    "Elite only writes this report when it rejects keybinds, and doesn't clear it "
    "afterwards. Nothing newer means it has loaded them since."
)


def _report_older_than_keybinds(rig: Rig, log_offset_s: float) -> Path:
    """Copies the fake Elite files to a NEW folder, sets the keybinds files to 10 min
    ago and the log's time to `log_offset_s` from the keybinds (negative: older), then
    points Elite at it. Times are set on the temp copy with os.utime."""
    _LOG_FOLDERS.append(1)
    folder = rig.base / f"elite-stale-{len(_LOG_FOLDERS)}" / "Bindings"
    folder.mkdir(parents=True)
    for name in ELITE_FILES:
        shutil.copyfile(FIXTURES / name, folder / name)
    keybinds_at = time.time() - 600
    for name in ELITE_FILES:
        os.utime(folder / name, (keybinds_at, keybinds_at))
    log = folder / "BindingLoadingErrors.log"
    log.write_text("Missing devices: GamePad\n", encoding="utf-8")
    log_at = keybinds_at + log_offset_s
    os.utime(log, (log_at, log_at))
    use_folder(rig, folder)
    return log


def _open_details_and_read(rig: Rig, log: Path) -> list[Item]:
    rig.wait(
        ELITE_WINDOW,
        lambda i: named(i, "eliteMissingDetails") is not None,
        "the Details button",
    )
    rig.ui.act(ELITE_WINDOW, EA + "missing.details")
    # The folder was just switched: wait until the box shows THIS folder's report time.
    stamp = datetime.datetime.fromtimestamp(log.stat().st_mtime)
    shown = f"{stamp.day} {stamp:%b %Y, %H:%M}"
    return rig.wait(
        ELITE_WINDOW,
        lambda i: (
            named(i, "eliteMissingClose") is not None
            and (named(i, "eliteMissingLogTime") or {}).get("text") == shown
        ),
        "the Missing devices box with the report's time",
    )


def test_an_older_report_says_elite_only_writes_it_on_rejects(rig: Rig) -> None:
    """15 S43: a report older than the keybinds is labelled, and the box adds the grey
    line about Elite writing the report only when it rejects keybinds. Failed on the old
    build: the box had no such line."""
    rig.ui.close_all()
    elite_ready(rig)
    set_elite_folder(rig)
    log = _report_older_than_keybinds(rig, -3600)
    try:
        items = _open_details_and_read(rig, log)
        stale = named(items, "eliteMissingStale")
        assert stale is not None and stale.get("visible") is not False, texts(items)
        why = named(items, "eliteMissingStaleWhy")
        assert why is not None and why.get("text") == STALE_WHY, texts(items)
    finally:
        wtools.key(rig.ui, ELITE_WINDOW, "Escape")


def test_a_report_not_older_than_the_keybinds_has_no_such_line(rig: Rig) -> None:
    """15 S43: the line is shown only with the "older" label; a report not older than
    the keybinds gets neither. Passes on both builds; it guards against showing the line
    by default."""
    rig.ui.close_all()
    elite_ready(rig)
    set_elite_folder(rig)
    log = _report_older_than_keybinds(rig, 60)
    try:
        items = _open_details_and_read(rig, log)
        why = named(items, "eliteMissingStaleWhy")
        assert why is None or why.get("visible") is False, texts(items)
        assert not has_text(items, STALE_WHY), texts(items)
        stale = named(items, "eliteMissingStale")
        assert stale is None or stale.get("visible") is False, texts(items)
    finally:
        wtools.key(rig.ui, ELITE_WINDOW, "Escape")
