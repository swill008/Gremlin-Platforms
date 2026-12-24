# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Action Library's ways in and its declared ids (16 S143, S144, S149, S151, S157; 01 S258; 13 S162,
S179; Stage 2 contract, group B, LIBWAYS, section 5.5), read from the QML source.

The ways in are LIBWAYS's own and fail on the base: Tools > Mapping has no Action Library row, there is
no `tools.actionLibrary` command and no `openActionLibrary`. The pins on files that other B groups write
skip until those files are on the branch, and each skip names the group it waits for (LIBWIN: the window
and its ids; LIBPANEL: the panel's ids and foot line), so a missing file is never a silent pass.

`actionLibrary.useInFlowEditor` is not here: it lands with D2 (Stage 2 contract 2.3), so at this stage
no file may declare or mention it.
"""

from __future__ import annotations

import re
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
QML = ROOT / "qml"

# The nine window ids of 13 S179 (Show in Folder is B-Q5 a), less Use in Flow Editor (D2).
WINDOW_IDS = {
    "actionLibrary.select",
    "actionLibrary.filter",
    "actionLibrary.duplicateToMine",
    "actionLibrary.rename",
    "actionLibrary.describe",
    "actionLibrary.export",
    "actionLibrary.importFlow",
    "actionLibrary.delete",
    "actionLibrary.showInFolder",
}
# The panel's ids that are B's (13 S176; B-Q6 a), under the editor's key.
PANEL_IDS = {
    "flowEditor.library.select",
    "flowEditor.library.filter",
    "flowEditor.library.open",
    "flowEditor.library.duplicateToMine",
    "flowEditor.library.rename",
    "flowEditor.library.describe",
    "flowEditor.library.delete",
    "flowEditor.library.showInFolder",
}


def _text(name: str) -> str:
    return (QML / name).read_text(encoding="utf-8")


# TEMP (TMP-1250): removed at B1 merge (LIBWIN and LIBPANEL land with this group, so the skip is dead)
def _need(name: str, group: str) -> str:
    """The file's text, or a skip that names the group whose file it is."""
    path = QML / name
    if not path.is_file():
        pytest.skip(f"waiting for {group}: qml/{name} is not on this branch yet")
    return path.read_text(encoding="utf-8")


def _code(src: str) -> str:
    src = re.sub(r"/\*.*?\*/", "", src, flags=re.S)
    return re.sub(r"(?m)//.*$", "", src)


def _declared(src: str, key: str) -> list[str]:
    """Ids a list declares: `a("name", ...)` under `key.`, or a full `id: "key.name"`."""
    code = _code(src)
    short = [f"{key}.{i}" for i in re.findall(r'\ba\("([A-Za-z.]+)"', code)]
    full = re.findall(r'\bid:\s*"(' + re.escape(key) + r'\.[A-Za-z.]+)"', code)
    return short + full


def _row(commands: str, command_id: str) -> str:
    start = commands.index(f'id: "{command_id}"')
    return commands[start : commands.index("\n        { id:", start)]


# ---- the ways in (LIBWAYS) -------------------------------------------------------------------


def test_tools_mapping_lists_the_action_library_right_after_the_flow_editor() -> None:
    """16 S143; 01 S258: no "..." and no toolbar button of its own. Fails on the base: no such row."""
    menu = _text("MainMenuBar.qml")
    mapping = menu[menu.index('title: qsTr("Mapping")') :]
    mapping = mapping[: mapping.index("        }")]
    ids = re.findall(r'command: "([\w.]+)"', mapping)
    at = ids.index("tools.bindingFlowEditor")
    assert ids[at + 1] == "tools.actionLibrary"
    assert "tools.actionLibrary" not in _text("MainToolbar.qml")


def test_the_command_row_is_a_window_with_the_palette_words() -> None:
    """16 S143, S144, S149; 13 S162: the row, its words, and no arguments. Fails on the base."""
    commands = _text("main_commands.js")
    row = _row(commands, "tools.actionLibrary")
    assert 'text: "Action Library"' in row  # no "..." after it
    assert 'group: "Tools \u203a Mapping"' in row
    assert "window: true" in row
    assert "optional:" not in row  # window.open takes no arguments (13 S162)
    words = re.search(r'keywords: "([^"]*)"', row)
    assert words
    for word in ("flow", "connection", "library"):
        assert word in words.group(1).split()
    assert 'openActionLibrary("")' in row
    # It follows the Binding Flow Editor's row and comes before the Auto Mapping Tool's.
    order = [commands.index(f'id: "{i}"') for i in
             ("tools.bindingFlowEditor", "tools.actionLibrary", "tools.autoMappingTool")]
    assert order == sorted(order)


def test_the_window_has_its_key_for_window_open() -> None:
    """13 S120, S162: window.open may name it by its key. Fails on the base."""
    assert 'actionLibrary: "tools.actionLibrary"' in _text("main_commands.js")


def test_main_opens_the_one_window_and_forwards_the_row() -> None:
    """16 S151, S161: one window (createHere returns the open one); a row is selected when given;
    the answer is an object {error, code}, never text. Fails on the base."""
    windows = _text("MainWindows.qml")
    start = windows.index("function openActionLibrary(row)")
    body = windows[start : windows.index("\n    }\n", start)]
    assert 'Helpers.createHere("WindowActionLibrary.qml"' in body
    assert "createComponent" not in body
    assert "win.selectRow(" in body
    assert "JSON.stringify" not in body
    assert 'code: "not_ready"' in body
    assert "function openActionLibrary(row)" in _text("Main.qml")
    assert "_mainWindows.openActionLibrary(row)" in _text("Main.qml")
    # D2 owns the raise function's absence: Use in Flow Editor goes through D's opener (risk 5).
    assert "raiseBindingFlowEditor" not in windows


def test_help_may_open_the_action_library() -> None:
    """16 S149: Help's Open links may name it. Fails on the base."""
    links = _text("help_links.js")
    allowed = links[links.index("var _allowedOpen") : links.index("]", links.index("var _allowedOpen"))]
    assert '"tools.actionLibrary"' in allowed


def test_help_has_the_action_library_chapter_after_the_flow_editor_chapter() -> None:
    """The chapter file is in the book, in its place. Fails on the base: no chapter."""
    index = _text("help/index.js")
    assert '.import "action_library.js" as ActionLibrary' in index
    modules = index[index.index("return [") :]
    assert modules.index("BindingFlowEditor") < modules.index("ActionLibrary") < modules.index("FlowActionKinds")
    chapter = _text("help/action_library.js")
    assert 'id: "action-library", title: "Action Library"' in chapter
    assert 'open:tools.actionLibrary' in chapter
    # D2's words are not there yet: the button and the drag do not exist at this stage.
    assert "actionLibrary.useInFlowEditor" not in chapter


def test_no_file_mentions_use_in_flow_editor_as_an_action_library_id_yet() -> None:
    """Stage 2 contract 2.3: the id lands at D2 (the lead's call: no interim state). It passes on the
    base too: it only fails if a QML, JS or Rust file declares the id early."""
    sources = [*QML.glob("*.js"), *QML.glob("*.qml"), *(ROOT / "native" / "crates").glob("*/src/**/*.rs")]
    assert sources
    for path in sources:
        text = path.read_text(encoding="utf-8")
        if path.suffix == ".js":
            text = _code(text)
        assert "actionLibrary.useInFlowEditor" not in text, path.name


# ---- the window's ids and words (LIBWIN) -----------------------------------------------------


def test_the_window_declares_its_nine_ids_once_each() -> None:
    """13 S179, S210; B-Q5 a: nine at this stage, each declared once, none for Use in Flow Editor."""
    src = _need("action_library_actions.js", "LIBWIN")
    declared = _declared(src, "actionLibrary")
    assert len(declared) == len(set(declared)), [i for i in declared if declared.count(i) > 1]
    assert set(declared) == WINDOW_IDS, (
        f"missing: {sorted(WINDOW_IDS - set(declared))}, extra: {sorted(set(declared) - WINDOW_IDS)}"
    )


def test_the_window_has_its_key_its_memory_and_one_lookup() -> None:
    """16 S151, 13 S124: key actionLibrary, ToolWindowMemory `action-library`, rows by Commands.matchRow
    (no matcher of its own, the test_row_lookup.py rule)."""
    window = _need("WindowActionLibrary.qml", "LIBWIN")
    assert 'windowKey: "actionLibrary"' in window
    assert 'name: "action-library"' in window
    actions = _need("action_library_actions.js", "LIBWIN")
    assert "Commands.matchRow" in actions or "matchRow(" in actions
    for own in ("function matchRow", "function _matchRow", "function findRow"):
        assert own not in actions and own not in window


def test_export_is_always_export_flow() -> None:
    """16 S164 (the note on picture 11), glossary 285: the window's words say Export Flow..., never a bare
    Export..."""
    for name in ("WindowActionLibrary.qml", "ActionLibraryDetails.qml", "ActionLibraryItemMenu.qml",
                 "action_library_actions.js"):
        src = _need(name, "LIBWIN")
        assert not re.search(r'["\']Export(\.\.\.|\u2026)["\']', src), name


# ---- the panel's ids and foot line (LIBPANEL) ------------------------------------------------


def test_the_panel_declares_its_ids_once_each_under_the_editors_key() -> None:
    """13 S176; B-Q6 a: the panel's ids live in flow_library_actions.js, and flow_actions.js no longer
    holds them."""
    src = _need("flow_library_actions.js", "LIBPANEL")
    declared = _declared(src, "flowEditor")
    assert len(declared) == len(set(declared)), [i for i in declared if declared.count(i) > 1]
    assert set(declared) == PANEL_IDS, (
        f"missing: {sorted(PANEL_IDS - set(declared))}, extra: {sorted(set(declared) - PANEL_IDS)}"
    )
    # One owner of the row match: the action hands the row to the panel, whose selectRow matches it.
    assert "libraryPanel.selectRow(" in src and "matchRow(" not in src
    assert "Commands.matchRow(allRows()" in _text("FlowLibraryPanel.qml")
    assert not [i for i in _declared(_text("flow_actions.js"), "flowEditor") if i.startswith("flowEditor.library.")]


def test_the_panels_foot_line_points_to_the_action_library() -> None:
    """16 S157; words B25: "(i): more in the Action Library."."""
    panel = _need("flow_library_actions.js", "LIBPANEL") and _text("FlowLibraryPanel.qml")
    assert "(i): more in the Action Library." in panel
    assert "(i): more in the Library." not in panel
