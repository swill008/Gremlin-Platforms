# SPDX-License-Identifier: GPL-3.0-only
"""01 S250, S65 (tour T20, T28; picture 7-log-files-window-after.png): Debug ›
Log Files… sits right below Live Log Reader, comes from the one command list and
opens the Log Files window, which declares an action for each of its buttons and
links. 02 S115 (picture 8): the Input Tester's Logs tab points to Options › Logs.
Each test fails on the old code, which had no Log Files window and no pointer
line. Pure file reading; no Qt."""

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
    # Rows are found by the one shared lookup (13 S124), never by a lookup of its own.
    assert 'import "row_lookup.js" as RowLookup' in window
    assert "RowLookup.find(" in window


def test_the_input_tester_logs_tab_points_to_options_logs() -> None:
    logs = _text("tester/LogsView.qml")
    assert 'text: "Log file settings: see Gremlin-Platforms Options › Logs"' in logs
    assert "Open folder" in logs
    assert "older copy" not in logs
