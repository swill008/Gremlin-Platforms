# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Every window and every main-window page opens (user, 2026-12-20: "a
permanent test that starts the program in test mode and opens every window
and page, failing if any does not load or the program stops").

Why: three windows once failed to load and the program once failed to start,
and no early test caught it. Each test here opens one window the way a user
does (the menu command, through `action.run` on the main window), waits for
it to be listed by `window.list`, asks `action.list` for its actions
(retrying `not_ready` briefly), reads it once with `window.read`, and closes
it. It fails, naming the window and quoting the program's own output, when

* the window does not appear,
* the program's output gains a QML or script error ("Cannot assign to
  non-existent property", "is not defined", ReferenceError, "Object ...
  destroyed", a `.qml:NN` line with a warning), or
* the program stops answering.

`test_every_window_command_is_covered` fails when the program lists a
window-opening command that is neither covered here nor skipped with a named
reason, so a new window cannot be added without a smoke test.

Windows that need a device are opened with a plugged-in test stick
(`test.plug`); the per-device Device Mapping Editor is opened through its Home
card. The Elite Dangerous: Commands plugin window is opened with the fake
bindings folder the plugin tests use. Nothing here imports the program's code.
"""

from __future__ import annotations

import re
import time
from collections.abc import Iterator

import mcp_ctl_client as ctl  # pyright: ignore[reportMissingImports]
import pytest
from behaviour.harness import Program  # pyright: ignore[reportMissingImports]

from . import card_helpers as ch
from .harness import POLL_S, WAIT_S, Ui
from .test_device_map_actions import open_editor
from .test_edit_unplugged import base  # noqa: F401  (base is a fixture)
from .test_plugins_window import (  # noqa: F401  (rig is a fixture)
    ELITE_WINDOW,
    Rig,
    elite_ready,
    rig,
)

# Command id -> the window it opens when the title is not what `window.list`
# shows first (None: any new visible window will do). Every window-opening
# command of the program is here or in SKIPPED.
WINDOW_COMMANDS = [
    "tools.vjoyViewer",
    "tools.calibration",
    "tools.hidhide",
    "tools.xboxSetup",
    "tools.drivers",
    "tools.configureInput",
    "tools.configureOutput",
    "tools.deviceInfo",
    "tools.deviceLibrary",
    "tools.devicePack",
    "tools.deviceMappingEditor",
    # 16 S54, S141, S143: one Binding Flow Editor window, opened with no
    # arguments as it was left (stage 1).
    "tools.bindingFlowEditor",
    # 16 S151; 01 S258: the one Action Library window (stage 2), opened with no arguments.
    "tools.actionLibrary",
    "tools.autoMappingTool",
    "tools.manageModes",
    "tools.search",
    "tools.health",
    "plugins.window",
    "tools.screenSaverMode",
    "tools.history",
    "tools.options",
    "tools.options.startupMacros",
    "tools.options.vjoy",
    "tools.options.scripts",
    "debug.liveLog",
    "debug.logFiles",
    "help.guide",
    "help.updates",
    "help.whatsNew",
    "help.diagnostics",
    "help.about",
]

# Commands that act on the selected Home card: the card picked first, as a user
# does. Tools > Output Module Setup opens Xbox Setup while the Xbox card is the
# selected one (03 S38b), and the xboxView page test leaves it selected, so the
# vJoy card is picked to test the module window itself.
SELECT_FIRST = {"tools.configureOutput": "vJoy 1"}

# Window-opening commands not opened here, each with its reason.
SKIPPED = {
    "tools.inputTester": (
        "starts the separate Input Tester program, not a window of this one "
        "(its own tests start it)"
    ),
    "view.palette": "a popup over the main window, not a window (no title)",
    "file.exit": "ends the program",
    "tools.oscMonitor": "is not a window: it shows the OSC page (page 'osc' below)",
}

# The main window's pages (`action.list {window: "main", page}`), S120.
PAGES = [
    "home",
    "bindings",
    "logical",
    "keyboard",
    "osc",
    "xboxView",
]
# Not a page: the Output View of a device opens from its Home card's own action
# (`showPage` answers false for 'outputView'; the Xbox one is page 'xboxView'),
# so there is no page key to list here.

# Lines of the program's output that mean a QML or script failed to load or
# run. Plain warnings of Qt about fonts or platform are not in this list.
QML_ERROR = re.compile(
    r"Cannot assign to non-existent property"
    r"|Cannot assign (?:object|\[?\w+\]?) to"
    r"|is not defined"
    r"|ReferenceError"
    r"|TypeError"
    r"|Object .{0,80} destroyed"
    r"|Unable to assign"
    r"|is not a type"
    r"|is not installed"
    r"|Cannot read property"
    r"|Binding loop"
    r"|\.qml:\d+:\d+: ",
    re.IGNORECASE,
)

# Output that is known and harmless (none today; add a line here, with the
# reason, rather than loosening QML_ERROR).
HARMLESS: tuple[re.Pattern[str], ...] = ()


def whole_output(program: Program) -> str:
    return program.output(10**7)


def new_errors(program: Program, since: int) -> list[str]:
    """The lines the program wrote after offset `since` that look like a QML
    or script error."""
    out = whole_output(program)[since:]
    return [
        line.strip()
        for line in out.splitlines()
        if QML_ERROR.search(line) and not any(h.search(line) for h in HARMLESS)
    ]


def alive(program: Program) -> None:
    """The program still runs and still answers a call."""
    tree = program._tree  # noqa: SLF001
    assert tree is not None and tree.process.poll() is None, (
        f"The program stopped (exit {tree.process.poll() if tree else '?'}). "
        f"Its last output:\n{last_output(program)}"
    )
    try:
        program.call("window.list")
    except (ctl.ClientError, ctl.CallError) as e:
        raise AssertionError(
            f"The program stopped answering ({e}). Its last output:\n"
            f"{last_output(program)}"
        ) from e


def shown(ui: Ui) -> list[str]:
    return ui.shown_titles()


def last_output(program: Program, lines: int = 25) -> str:
    """The program's last lines, without the font engine noise the off-screen
    Qt repeats."""
    kept = [
        line
        for line in program.output(200000).splitlines()
        if line.strip()
        and "QFontEngineFT" not in line
        and "does not support raise()" not in line
    ]
    return "\n".join(kept[-lines:])


def fail(program: Program, name: str, why: str) -> AssertionError:
    return AssertionError(
        f"{name}: {why}\nThe program's last output:\n{last_output(program)}"
    )


def open_by_command(program: Program, ui: Ui, command: str, before: list[str]) -> str:
    """Runs a main-menu command through the action list and waits for the new
    visible window; returns its title."""
    main = ch.main_title(program)
    try:
        answer = ui.call("action.run", window=main, action=command)
    except ctl.CallError as e:
        raise fail(program, command, f"action.run refused: {e}") from e
    if answer.get("ran") is not True:
        raise fail(program, command, f"the command did not run: {answer}")
    deadline = time.monotonic() + WAIT_S
    while time.monotonic() < deadline:
        alive(program)
        now = [t for t in shown(ui) if t not in before]
        if now:
            return now[0]
        time.sleep(POLL_S)
    raise fail(program, command, f"no new window appeared in {WAIT_S:.0f} s")


def smoke(program: Program, ui: Ui, name: str, title: str, since: int) -> None:
    """Window `title` is listed, its action list answers, one read works, and
    no QML error came out; then it is closed."""
    if title not in ui.titles():
        raise fail(program, name, f"'{title}' is not in window.list")
    try:
        ui.wait_for(title)
        items = ui.read(title)
    except (ctl.CallError, AssertionError) as e:
        raise fail(program, name, f"'{title}' did not load: {e}") from e
    errors = new_errors(program, since)
    if errors:
        raise fail(program, name, "QML errors in the output: " + " | ".join(errors))
    try:
        listed = ui.call("action.list", window=title)  # retries not_ready
        assert "actions" in listed, listed
    except (ctl.CallError, AssertionError) as e:
        raise fail(
            program,
            name,
            f"'{title}' is open and reads, but action.list does not answer it "
            f"within {WAIT_S:.0f} s: {e}",
        ) from e
    assert isinstance(items, list)
    errors = new_errors(program, since)
    if errors:
        raise fail(program, name, "QML errors in the output: " + " | ".join(errors))
    alive(program)
    try:
        ui.close(title)
        ui.wait_for(title, gone=True)
    except (ctl.CallError, AssertionError) as e:
        raise fail(program, name, f"'{title}' did not close: {e}") from e


# --- the commands --------------------------------------------------------------


@pytest.fixture
def stick(program: Program) -> Iterator[str]:
    """A plugged-in test stick, so the windows that need a device have one."""
    made = program.call("test.plug", name="Smoke Stick", axes=3, buttons=8, hats=1)
    yield str(made["device"])
    try:
        program.call("test.unplug", device=made["device"])
    except (ctl.CallError, ctl.ClientError):
        pass


def test_every_window_command_is_covered(program: Program) -> None:
    listed = program.call("commands")
    entries = listed["commands"] if isinstance(listed, dict) else listed
    windows = {str(c["id"]) for c in entries if c.get("window")}
    missing = windows - set(WINDOW_COMMANDS) - set(SKIPPED)
    assert not missing, (
        f"These menu commands open a window but have no smoke test here: "
        f"{sorted(missing)}. Add them to WINDOW_COMMANDS (or SKIPPED, with "
        f"the reason)."
    )
    gone = set(WINDOW_COMMANDS) - {str(c["id"]) for c in entries}
    assert not gone, f"WINDOW_COMMANDS names commands the program lacks: {gone}"


@pytest.mark.parametrize("command", WINDOW_COMMANDS)
def test_the_window_opens_and_loads(
    program: Program, ui: Ui, stick: str, command: str
) -> None:
    alive(program)
    if command in SELECT_FIRST:
        main = ch.main_title(program)
        ui.call("action.list", window=main, page="home")
        ui.act(main, "home.card.select", row=SELECT_FIRST[command])
    since = len(whole_output(program))
    before = shown(ui)
    title = open_by_command(program, ui, command, before)
    smoke(program, ui, command, title, since)


def test_the_device_mapping_editor_of_a_device_opens(
    program: Program,
    ui: Ui,
    base: None,  # noqa: F811
) -> None:
    """The editor of one device, opened through its Home card (the menu
    command above opens it without a device)."""
    since = len(whole_output(program))
    title = open_editor(program, ui, "Smoke Map Stick")
    smoke(program, ui, "Device Mapping Editor (a device)", title, since)


# --- the main window's pages ---------------------------------------------------


@pytest.mark.parametrize("page", PAGES)
def test_the_main_page_shows(program: Program, ui: Ui, stick: str, page: str) -> None:
    alive(program)
    main = ch.main_title(program)
    since = len(whole_output(program))
    try:
        listed = ui.call("action.list", window=main, page=page)
        assert "actions" in listed, listed
        ui.wait_for(main)
        items = ui.read(main)
    except (ctl.CallError, AssertionError) as e:
        raise fail(program, f"page {page}", f"did not load: {e}") from e
    assert items, f"page {page}: the main window shows nothing"
    errors = new_errors(program, since)
    if errors:
        raise fail(program, f"page {page}", "QML errors: " + " | ".join(errors))
    alive(program)
    ui.call("action.list", window=main, page="home")


# --- the Elite Dangerous: Commands plugin window --------------------------------


def test_the_elite_commands_window_opens(rig: Rig) -> None:  # noqa: F811
    """The plugin is turned on and its own window opened, with the fake
    bindings folder of the plugin tests."""
    program = rig.program
    since = len(whole_output(program))
    try:
        elite_ready(rig)
    except (ctl.CallError, AssertionError) as e:
        raise fail(program, "Elite Dangerous: Commands", f"did not load: {e}") from e
    try:
        listed = rig.ui.call("action.list", window=ELITE_WINDOW)
        assert "actions" in listed, listed
    except (ctl.CallError, AssertionError) as e:
        raise fail(program, "Elite Dangerous: Commands", f"action.list: {e}") from e
    errors = new_errors(program, since)
    if errors:
        raise fail(
            program, "Elite Dangerous: Commands", "QML errors: " + " | ".join(errors)
        )
    alive(program)
    rig.ui.close(ELITE_WINDOW)
    rig.ui.wait_for(ELITE_WINDOW, gone=True)
