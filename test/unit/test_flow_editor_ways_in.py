# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The main window's ways in to the Binding Flow Editor (16 S54, S139-S148; 01 S58, S255-S260;
13 S161, S162).

These read the QML, JavaScript and Rust source (the windows need the built program to run).
Each check fails on the code before the change: there was no Flow Editor button, menu item or
command row, no `openBindingFlowEditor`, Run and the tools still worked around an open action
pane, and `window.open` could not hand a menu command any arguments.
"""

from __future__ import annotations

import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parents[2]
QML = ROOT / "qml"
NATIVE = ROOT / "native" / "crates"


def _qml(name: str) -> str:
    return (QML / name).read_text(encoding="utf-8")


def _rust(path: str) -> str:
    return (NATIVE / path).read_text(encoding="utf-8")


def _button(source: str, button_id: str) -> str:
    """The text of the JGToolButton block that has this id."""
    start = source.index(f"id: {button_id}")
    begin = source.rindex("JGToolButton {", 0, start)
    end = source.index("\n            }", start)
    return source[begin:end]


def _command_row(source: str, command_id: str) -> str:
    start = source.index(f'id: "{command_id}"')
    end = source.index("} },", start)
    return source[start:end]


# ---- the toolbar button (S139, S140, S255, S256) ----


def test_toolbar_has_the_flow_editor_button_right_after_mapping_editor() -> None:
    toolbar = _qml("MainToolbar.qml")
    buttons = re.search(r"readonly property var buttons: \[(.*?)\]", toolbar, re.S)
    assert buttons
    names = [n.strip() for n in buttons.group(1).split(",")]
    assert names.index("_flowEditorButton") == names.index("_deviceMappingEditorButton") + 1
    button = _button(toolbar, "_flowEditorButton")
    assert 'actionId: "tools.bindingFlowEditor"' in button
    assert "compact: mainWindow.toolbarCompact" in button
    assert 'caption: "Flow Editor"' in button
    assert (
        'tooltip: qsTr("Binding Flow Editor: build bindings as boxes and connections, '
        'and watch them work")'
    ) in button
    assert 'Commands.trigger("tools.bindingFlowEditor")' in button
    # Bootstrap Icons' diagram-3 (read from gfx/bootstrap-icons.otf's cmap), not the map icon.
    assert 'text: "\\uF2EE"' in button
    assert "\\uF47F" not in button


def test_the_flow_button_adds_only_its_icon_to_the_narrowest_window() -> None:
    main = _qml("Main.qml")
    toolbar = _qml("MainToolbar.qml")
    # The smallest window still comes from the icon-only toolbar and the floor, nothing more.
    assert "Math.ceil(_toolbar.widthFor(false))" in main
    assert "Style.dp(1300)" in main
    # The width is worked out from the buttons list, so the new button counts only its icon.
    assert "compactWidth" in toolbar and "buttons[i].compactWidth" in toolbar
    assert "_flowEditorButton" in toolbar


# ---- the menu and the command row (S143, S257, S259) ----


def test_tools_mapping_lists_the_flow_editor_after_the_mapping_editor() -> None:
    menu = _qml("MainMenuBar.qml")
    mapping = menu[menu.index('title: qsTr("Mapping")'):]
    mapping = mapping[: mapping.index("        }")]
    ids = re.findall(r'command: "([\w.]+)"', mapping)
    # Stage 2 puts the Action Library right after the Binding Flow Editor (16 S143; 01 S258).
    assert ids[:5] == [
        "tools.logical",
        "tools.deviceMappingEditor",
        "tools.bindingFlowEditor",
        "tools.actionLibrary",
        "tools.autoMappingTool",
    ]


def test_the_command_row_is_a_window_with_the_palette_words() -> None:
    row = _command_row((QML / "main_commands.js").read_text(encoding="utf-8"),
                       "tools.bindingFlowEditor")
    assert 'text: "Binding Flow Editor"' in row  # no "..." after it (S257)
    assert 'group: "Tools › Mapping"' in row
    assert "window: true" in row
    words = re.search(r'keywords: "([^"]*)"', row)
    assert words
    for word in ("flow", "connection", "library"):
        assert word in words.group(1).split()
    # window.open may name a control (13 S162).
    assert 'optional: ["device", "control", "mode"]' in row


def test_help_links_may_open_the_flow_editor() -> None:
    links = _qml("help_links.js")
    allowed = links[links.index("var _allowedOpen"):links.index("]", links.index("var _allowedOpen"))]
    assert '"tools.bindingFlowEditor"' in allowed


# ---- one window, opened and raised (S54, S141, S142) ----


def test_main_opens_the_one_window_and_forwards_the_call() -> None:
    windows = _qml("MainWindows.qml")
    start = windows.index("function openBindingFlowEditor(device, control, mode)")
    body = windows[start:windows.index("\n    }\n", start)]
    # createHere returns the open window (and raises it), so there is never a second one.
    assert 'Helpers.createHere("WindowBindingFlowEditor.qml"' in body
    assert "createComponent" not in body
    assert "win.showControl(" in body and "win.showEverything()" in body
    # The editor answers an object {error, code}, never JSON text (13 S162): text reads as "opened".
    assert "JSON.stringify" not in body and "String(win.showControl" not in body
    assert 'code: "not_ready"' in body
    main = _qml("Main.qml")
    assert "function openBindingFlowEditor(device, control, mode)" in main
    assert "_mainWindows.openBindingFlowEditor(device, control, mode)" in main


def test_the_window_has_its_key_and_the_update_window_is_not_ready() -> None:
    commands = (QML / "main_commands.js").read_text(encoding="utf-8")
    assert 'flowEditor: "tools.bindingFlowEditor"' in commands
    start = commands.index("function openWindowByName")
    body = commands[start:commands.index("\n}\n", start)]
    assert 'code: "not_ready"' in body
    assert "The update window opens only when there are files to update." in body
    assert '"convert"' in commands


# ---- Run just runs; Load, New and Quit ask the editor about open settings (05 S26, answer 7 a) ----


def test_run_just_runs_and_load_new_quit_ask_the_editors_settings_guard() -> None:
    run = _qml("MainRun.qml")
    assert "guardSettings" not in run and "windowOf" not in run
    assert "backend.toggleActiveState()" in run
    main = _qml("Main.qml")
    assert "editor.guardSettings(proceed)" in main
    # The question is not part of the page-switch flow (it would ask on every page change).
    leave = main[main.index("function continueDisplayLeave"):main.index("function askBoxSettings")]
    assert "guardSettings" not in leave
    save = _qml("MainProfileSave.qml")
    new = save[save.index("function requestNewProfile"):save.index("function saveCurrentProfile")]
    recent = save[save.index("function loadRecent"):save.index("function quitGremlin")]
    quit_ = save[save.index("function quitGremlin"):save.index("function guardUnsavedChanges")]
    for body in (new, recent, quit_):
        assert "askBoxSettings(" in body
    # Cancel on Quit arms no restart or install: the guard comes before them.
    assert quit_.index("askBoxSettings(") < quit_.index("setRestartOnExit")
    assert "askBoxSettings(" in _qml("MainDialogs.qml")


# ---- the pane code is gone (S54, S147: nothing opens in a pane any more) ----

_PANE_WORDS = (
    "closeActionPanes",
    "_closeActionPanesThenRun",
    "_saveChangedPanes",
    "_paneOf",
    "actionPanes",
    "paneChanged",
    "_runGate",
    "_actionPaneGate",
    "actionPaneGate",
    "runGate",
    "actionPane.openAt",
)

_SHELL_FILES = (
    "Main.qml",
    "MainPanes.qml",
    "MainRun.qml",
    "MainDialogs.qml",
    "MainPageHost.qml",
    "MainGoTo.qml",
    "MainWindows.qml",
    "helpers.js",
    "open_ids.js",
    "DialogAutoMappingTool.qml",
    "DialogDevicePack.qml",
    "DialogHistory.qml",
    "SensitivityWindow.qml",
)


def test_no_shell_file_works_around_an_open_action_pane() -> None:
    found = [
        f"{name}: {word}"
        for name in _SHELL_FILES
        for word in _PANE_WORDS
        if word in _qml(name)
    ]
    assert not found, found
    assert "editor.bindingAction" not in _qml("open_ids.js")


def test_a_search_result_shows_and_flashes_the_row_without_opening_a_pane() -> None:
    main = _qml("Main.qml")
    timer = main[main.index("id: _goToTimer"):]
    timer = timer[: timer.index("\n    }\n")]
    assert "tree.showKey(go.key)" in timer
    assert "openAt" not in timer


def test_the_main_window_forwards_the_update_window_calls() -> None:
    main = _qml("Main.qml")
    assert "MainConvert { id: _mainConvert }" in main
    assert "if (_mainConvert.lastProfileFailed(path, why))" in main
    for name in ("convertOne", "sayOldLayout", "loadProfileByPerson"):
        assert f"function {name}(" in main
    # A person's Load and a Search result in another profile go through the update window.
    assert "mainWindow.loadProfileByPerson(file)" in _qml("MainDialogs.qml")
    assert "loadProfileByPerson(path)" in _qml("MainGoTo.qml")
    pack = _qml("DialogDevicePack.qml")
    assert "info.old_layout === true" in pack and "main.convertOne(" in pack
    # Opening a .gmap from the old layout (peek_pack_zip) updates it first, then opens it again.
    opened = pack[pack.index("function openFile(url)"):]
    assert "if (info.old_layout)" in opened[: opened.index("Nothing stays open")]
    assert "convertOne(info.path" in opened and "openFile(oldUrl)" in opened
    # File > Recent updates an old-layout file first (16 S303).
    recent = _qml("MainProfileSave.qml")
    recent = recent[recent.index("function loadRecent"):recent.index("function quitGremlin")]
    assert "backend.isOldLayoutProfile(file)" in recent and "convertOne(file," in recent
    # What's New waits for the update window (01 S268).
    banner = main[main.index("id: _whatsNewBanner"):]
    banner = banner[: banner.index("onOpenNotes")]
    assert "_mainConvert._window === null" in banner and "!_mainConvert._waiting" in banner
    # The command bridge reads the command's answer as an object.
    assert "JSON.parse(answer)" not in main


# ---- window.open hands a menu command its optional arguments (13 S162) ----


def test_the_control_api_hands_a_menu_command_its_optional_arguments() -> None:
    main = _qml("Main.qml")
    assert 'optional: c.optional || []' in main
    # The id and the arguments (JSON text, "") are two arguments; Commands.trigger takes the third.
    assert "function _apiRunCommand(id, args)" in main
    assert "Commands.trigger(String(id), undefined, " in main
    window_calls = _rust("ui/src/window_plumbing/tools/window_calls.rs")
    assert "pub optional: Vec<String>" in window_calls
    commands = _rust("ui/src/main_window/backend/commands.rs")
    assert "args: &str" in commands
    assert "fn js_call_run(&mut self, command_id: &str, args: &str)" in _rust(
        "ui/src/main_window/backend/host.rs"
    )
    assert "pub optional: Vec<String>" in _rust("ui/src/main_window/backend/types.rs")
    assert "optional: strings(" in _rust("app/src/shell/window_calls.rs")
    model = _rust("ui/src/backend_model.rs")
    assert "fn is_old_layout_profile(self: &Backend, path: &QString) -> bool;" in model
