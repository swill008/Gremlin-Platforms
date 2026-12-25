# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""Making flows, read from the source (16 S177-S187; 13 S178; contract C 5.4).

The Save as Flow box keeps its Name to 40 characters and Advanced at first, every word it
shows comes from Rust, and while it is open the window declares `message.save` and
`message.cancel`. The drop hands every file to the one check, the store's. Both file boxes
remember the one `flow` folder, and the menu and chart rows run `flowEditor.flow.save`.
Fails on the code before stage 2: the files do not exist.
"""

from __future__ import annotations

import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parents[2]
QML = ROOT / "qml"


def _text(name: str) -> str:
    return (QML / name).read_text(encoding="utf-8")


def _code(text: str) -> str:
    return "\n".join(line.split("//")[0] for line in text.splitlines())


def test_the_box_keeps_name_to_40_and_advanced_at_first() -> None:
    src = _code(_text("FlowSaveAsFlow.qml"))
    name = src[src.index('objectName: "flowSaveName"') :].split("}", 1)[0]
    assert "maximumLength: 40" in name
    advanced = src[src.index('objectName: "flowSaveAdvanced"') :].split("}", 1)[0]
    assert "checked: true" in advanced
    assert 'objectName: "flowSaveSimple"' in src and 'objectName: "flowSaveDescription"' in src


def test_every_word_of_the_box_comes_from_rust() -> None:
    src = _code(_text("FlowSaveAsFlow.qml"))
    assert "form.saved_to" in src and "form.note" in src and "form.name" in src
    # The sentences are the editor's: none is written here.
    for sentence in ("Saved to Action Library", "open end", "Whoever inserts", "Select boxes first"):
        assert sentence not in src, sentence


def test_the_box_declares_message_save_and_cancel_while_open() -> None:
    src = _code(_text("FlowSaveAsFlow.qml"))
    assert 'popupKind: "message"' in src
    assert 'id: "message.save"' in src and 'id: "message.cancel"' in src
    for arg in ("name", "description", "level"):
        assert f'name: "{arg}"' in src
    assert "Commands.defineMessage(" in src and "Commands.removeOwner(" in src
    assert 'actionId: "message.save"' in src and 'actionId: "message.cancel"' in src


def test_the_drop_hands_every_url_to_import_files_with_no_check_of_its_own() -> None:
    src = _code(_text("GflowDrop.qml"))
    assert "importFiles(urls)" in src
    for own_check in (".gflow", "endsWith", "toLowerCase", "indexOf(", "test("):
        assert own_check not in src, f"the drop checks the extension itself: {own_check}"


def test_both_file_boxes_use_the_flow_folder_memory() -> None:
    src = _code(_text("FlowFileBoxes.qml"))
    pickers = re.findall(r"FilePicker\s*\{[^}]*\}", src, re.S)
    assert len(pickers) == 2
    for picker in pickers:
        assert 'kind: "flow"' in picker, picker
    assert any('mode: "openMany"' in p for p in pickers)
    assert any('mode: "save"' in p and 'defaultSuffix: "gflow"' in p for p in pickers)
    rust = (ROOT / "native/crates/ui/src/folder_memory.rs").read_text(encoding="utf-8")
    assert '"flow",' in rust
    picker = _code(_text("FilePicker.qml"))
    assert 'mode === "openMany" ? FileDialog.OpenFiles' in picker and "signal pickedMany" in picker


def test_the_name_question_is_the_shared_one_and_cancel_returns_to_the_box() -> None:
    src = _code(_text("FlowMakeFlows.qml"))
    assert '_clash.choose(String(r.asked), "This can\'t be undone.", "Replace", "Keep Both")' in src
    assert 'onConfirmed: _root._again("replace")' in src
    assert 'onDiscarded: _root._again("keepBoth")' in src
    cancelled = src[src.index("onCancelled:") :]
    assert "_box.show(" in cancelled.split("function _again")[0]


def test_the_menu_and_chart_rows_run_flow_save() -> None:
    bar = _code(_text("FlowMenuBar.qml"))
    assert 'actionId: "flowEditor.flow.save"' in bar and 'text: "Save as Flow…"' in bar
    assert 'saveFlowReason.length === 0' in bar
    assert "Stage 2 rows" not in _text("FlowMenuBar.qml")
    menu = _code(_text("FlowCanvasMenu.qml"))
    assert 'actionId: "flowEditor.flow.save"' in menu and 'qsTr("Save as Flow…")' in menu
    assert '_run("flow.save", {})' in menu
    # Greyed with the editor's reason, never for the Run (no `_editing()` in the row).
    start = menu.index("function _saveFlowRow")
    row = menu[start : menu.index("    function ", start + 1)]
    assert "_editing" not in row and "saveFlowReason" in row


def test_the_window_declares_the_make_actions_and_places_the_pieces() -> None:
    window = _code(_text("WindowBindingFlowEditor.qml"))
    assert 'import "flow_make_actions.js" as FlowMakeActions' in window
    # The window's one list: the frame's actions, then each group's (the Library's, these, the values').
    concat = re.search(r"FlowActions\.list\(_win\)\.concat\(([^\n]*)\)\)", window)
    assert concat and "FlowMakeActions.list(_win)" in concat.group(1), "the make actions join the window's list"
    assert "FlowMakeFlows { id: _makeFlows; editor: _editor }" in window
    assert "readonly property alias makeFlows: _makeFlows" in window


def test_the_three_ids_are_declared_with_the_window_key() -> None:
    src = _code(_text("flow_make_actions.js"))
    assert 'id: "flowEditor." + id' in src
    assert re.findall(r'\ba\("([A-Za-z.]+)"', src) == ["flow.save", "flow.import", "flow.export"]
    # None is greyed for the Run (13 S175): no `edit(` helper, no "The profile is running.".
    assert "RUNNING" not in src and "running" not in src.lower()
