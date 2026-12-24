# SPDX-License-Identifier: GPL-3.0-only
"""01 S250, S65 (tour T20, T28; picture 7-log-files-window-after.png): Debug ›
Log Files… sits right below Live Log Reader, comes from the one command list and
opens the Log Files window, which declares an action for each of its buttons and
links. 02 S115 (picture 8): the Input Tester's Logs tab points to Options › Logs.
Each test fails on the old code, which had no Log Files window and no pointer
line. Pure file reading; no Qt."""

import re
from pathlib import Path

_ROOT = Path(__file__).resolve().parents[2]
_QML = _ROOT / "qml"


def _text(name: str) -> str:
    return (_QML / name).read_text(encoding="utf-8")


def test_log_files_is_right_below_live_log_reader() -> None:
    menus = _text("MainMenuBar.qml")
    debug = menus[menus.index('title: qsTr("Debug")') :]
    debug = debug[: debug.index("ThemedMenu {")]
    items = [line.strip() for line in debug.splitlines() if "ThemedMenuItem" in line]
    assert items[:2] == [
        'ThemedMenuItem { command: "debug.liveLog" }',
        'ThemedMenuItem { command: "debug.logFiles" }',
    ]


def test_the_command_opens_the_log_files_window() -> None:
    commands = _text("main_commands.js")
    start = commands.index('id: "debug.logFiles"')
    row = commands[start : commands.index("{ id:", start + 10)]
    assert 'text: "Log Files\\u2026"' in row
    assert 'group: "Debug"' in row and "window: true" in row
    assert 'openTool("WindowLogFiles.qml")' in row
    # action.list and window.open find it by its window key (13 S119, S120).
    assert 'logFiles: "debug.logFiles"' in commands
    live = commands.index('id: "debug.liveLog"')
    assert live < start < commands.index('id: "debug.tracing"')


def test_the_window_declares_every_button_and_link() -> None:
    window = _text("WindowLogFiles.qml")
    assert 'Commands.openWindow(_win, "logFiles")' in window
    for action in (
        "logFiles.suggested",
        "logFiles.all",
        "logFiles.none",
        "logFiles.select",
        "logFiles.group.select",
        "logFiles.group.fold",
        "logFiles.sort",
        "logFiles.show",
        "logFiles.empty",
        "logFiles.clear",
        "logFiles.clearAll",
        "logFiles.openFolder",
        "logFiles.cancel",
    ):
        assert f'id: "{action}"' in window, action
        assert f'"{action}"' in window.split("Commands.defineActions", 1)[1], action
    # Clear All Logs is the shared red button; clearing asks the shared question
    # (01 S140).
    assert "DangerButton {" in window
    assert window.count("Confirm.ask(") == 2
    _assert_removals_only_after_the_question(window)
    # Rows are found by the one shared lookup (13 S124), never by a lookup of its own.
    assert 'import "row_lookup.js" as RowLookup' in window
    assert "RowLookup.find(" in window


_REMOVALS = ("clearAll", "clearSelected", "emptyLog")


def _accept_bodies(text: str) -> list[str]:
    """The brace span after each `onAccept: function() {`."""
    bodies = []
    for found in re.finditer(r"onAccept:\s*function\(\)\s*\{", text):
        depth, end = 1, found.end()
        while depth and end < len(text):
            depth += {"{": 1, "}": -1}.get(text[end], 0)
            end += 1
        bodies.append(text[found.end() : end - 1])
    return bodies


def _assert_removals_only_after_the_question(window: str) -> None:
    """01 S250: Clear and Empty run only from a Confirm.ask onAccept, one call site each."""
    accepted = "\n".join(_accept_bodies(window))
    for name in _REMOVALS:
        call = re.compile(rf"\b_files\.{name}\(")
        assert len(call.findall(window)) == 1, name
        assert len(call.findall(accepted)) == 1, f"{name} runs outside onAccept"


def test_the_removals_run_only_from_the_confirm_answer() -> None:
    window = _text("WindowLogFiles.qml")
    _assert_removals_only_after_the_question(window)
    # A doctored copy: Clear All wired straight to the button must be caught (the old
    # Confirm.ask count alone still passed it).
    doctored = window.replace(
        'onClicked: Commands.runOwn(_win._actions, "logFiles.clearAll")',
        "onClicked: _files.clearAll()",
    )
    assert doctored != window
    try:
        _assert_removals_only_after_the_question(doctored)
    except AssertionError:
        return
    raise AssertionError("a Clear wired outside onAccept was not caught")


def test_the_input_tester_logs_tab_points_to_options_logs() -> None:
    logs = _text("tester/LogsView.qml")
    assert 'text: "Log file settings: see Gremlin-Platforms Options › Logs"' in logs
    assert "Open folder" in logs
    assert "older copy" not in logs
