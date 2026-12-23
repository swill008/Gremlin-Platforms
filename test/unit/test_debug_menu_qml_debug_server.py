# SPDX-License-Identifier: GPL-3.0-only
"""01 S241, S65: the Debug menu's checkable QML Debug Server item and the main window's
"QML debug server on" line (pictures debug-menu-qml-debug-server.png and
main-window-qml-debug-line.png). Each test fails on the old code, which had neither."""

from pathlib import Path

_ROOT = Path(__file__).resolve().parents[2]
_QML = _ROOT / "qml"


def _debug_menu() -> str:
    menus = (_QML / "MainMenuBar.qml").read_text(encoding="utf-8")
    debug = menus[menus.index('title: qsTr("Debug")') :]
    return debug[: debug.index("ThemedMenu {")]


def test_the_item_follows_tracing_and_comes_before_save_window_state() -> None:
    debug = _debug_menu()
    order = [
        debug.index('command: "debug.tracing"'),
        debug.index('command: "debug.qmlDebugServer"'),
        debug.index('command: "debug.saveWindowState"'),
    ]
    assert order == sorted(order)


def test_the_command_is_checkable_and_restarts_with_the_flags_once() -> None:
    commands = (_QML / "main_commands.js").read_text(encoding="utf-8")
    start = commands.index('id: "debug.qmlDebugServer"')
    row = commands[start : commands.index("{ id:", start + 10)]
    assert 'text: "QML Debug Server"' in row
    assert 'group: "Debug"' in row
    assert "checked: function()" in row and "backend.qmlDebugOn" in row
    # Ticked -> off, unticked -> on, then the restart (its unsaved-work question).
    assert "backend.setNextStartQmlDebug(!backend.qmlDebugOn)" in row
    assert "quitGremlin(true, false)" in row


def test_a_copy_that_cannot_restart_refuses_before_anything_is_kept_or_ended() -> (
    None
):
    """To-do 246: in a test copy the item ended the program and the restart then
    failed. The refusal (the program's one check, the same as qml.debug.start's)
    comes first."""
    commands = (_QML / "main_commands.js").read_text(encoding="utf-8")
    start = commands.index('id: "debug.qmlDebugServer"')
    row = commands[start : commands.index("{ id:", start + 10)]
    ask = row.index("backend.qmlDebugRestartRefusal()")
    set_next = row.index("backend.setNextStartQmlDebug")
    assert ask < row.index("_errorDialog.open()") < set_next
    assert row.index("return", ask) < set_next
    assert ask < row.index("quitGremlin(true, false)")


def test_the_status_bar_line_is_gold_at_the_right_end_and_only_while_on() -> None:
    footer = (_QML / "MainFooter.qml").read_text(encoding="utf-8")
    start = footer.index("id: _qmlDebugLine")
    line = footer[start:]
    assert 'text: "QML debug server on"' in line
    assert "backend.qmlDebugOn" in line.split("text:")[0]
    assert "color: Style.gold" in line
    # Last item of the footer's row: after the plugin notice line.
    assert start > footer.index("id: _noticeLine")
