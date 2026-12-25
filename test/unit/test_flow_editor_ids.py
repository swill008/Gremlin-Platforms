# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""The Binding Flow Editor's frame and its declared actions, read from the source (16 S56-S61,
S101; 13 S161, S168-S177; Stage 1 contract 3.11 and the wave 2 addendum 2.2).

* `qml/flow_actions.js`, `qml/flow_library_actions.js` and `qml/flow_make_actions.js` declare
  exactly the editor's stage 1 ids of 3.11 (plus Keyboard Shortcuts…, wave 2 question 13 a), the
  docked Action Library's ids (13 S176) and Save as Flow…, Import Flow… and Export Flow… (stage 2,
  13 S178), once each.
* Every menu row, button, check, link and key in the frame's files runs one of them.
* The menus hold their rows in the spec's order with the spec's keys beside them, every key
  shown in a menu is bound to the same action, and Insert › Flow… is not shown yet (01 S66).
* No on-screen word says "Flow window" (16 S56).
* The Action Library's row drag is one system drag (16 S202, Stage 2 D-Q3 a): LibraryRowDrag.qml
  carries the row under the program's own data type, and the chart reads only that payload.
* Stage 2's insert ids (`qml/flow_insert_actions.js`, contract D 4): the box Before you insert's four
  answers and `flowEditor.connection.fromSetup`, with `flowEditor.flow.insert` moved there.
* The Keyboard Shortcuts window keeps the glossary's title and is found by its key
  `flowShortcuts` (action.list and action.run match a window's key).

The generic action guard (`native/crates/app/tests/action_guard.rs`) checks that a control
has an id at all; this adds "an id of 3.11, in the order and with the keys of S58-S60". Fails
on today's code: the window and its files do not exist.
"""

from __future__ import annotations

import pathlib
import re
from collections.abc import Iterator

QML = pathlib.Path(__file__).resolve().parents[2] / "qml"

# The frame's files (EDFRAME's): the chart's files (FlowCanvas and its parts) and the control
# box's form are other groups' and are not read here.
FRAME = [
    "WindowBindingFlowEditor.qml",
    "FlowMenuBar.qml",
    "FlowLeaderMenu.qml",
    "FlowKeys.qml",
    "FlowStatusBar.qml",
    "FlowSetupPanel.qml",
    "FlowLibraryPanel.qml",
    "FlowBoxSettings.qml",
    "FlowPanelState.qml",
    "FlowShortcuts.qml",
]

# Contract 3.11, the editor's ids that come with stage 1 (13 S168-S177), question 13 a,
# D-16-FREE-CONTROL and D-16-LIGHTS-PER-CONTROL.
STAGE1_IDS = {
    "flowEditor." + i
    for i in (
        "undo redo show.control show.everything setup.select setup.filter zoom "
        "zoomToSelection zoomFit panel.fold panel.pin panel.reset help "
        "select.box select.area select.all select.none "
        "box.move align distribute tidy.everything tidy.selection "
        "connection.moveEarlier connection.moveLater "
        "box.add box.delete box.duplicate delete box.edit "
        "library.select library.filter flow.insert "
        "window.close box.ok box.cancel gate.open "
        "box.set.label box.set.activateOnPress box.set.activateOnRelease "
        "binding.add binding.moveEarlier binding.moveLater shortcuts.open "
        # D-16-FREE-CONTROL (user, 2026-12-24): a Setup control let go on empty chart.
        "control.place "
        # D-16-LIGHTS-PER-CONTROL (user, 2026-12-24): View › Fade Highlights.
        "fadeHighlights "
        # D-16-FRAMES (user, 2026-12-24): the labelled frames (flow_frames.js, 16 S345).
        "frame.add frame.select frame.move frame.resize frame.rename frame.delete"
    ).split()
}
# D-16-NO-BANDS (the user, 2026-12-24: "lets add them all", grid questions 20-22 "approved as
# recommended"): View › Grid, Snap to Grid, Snap to Entities, Show Guides, Clear Guides (16 S59)
# and the ruler guides' gestures (16 S339; 13 S169, S171).
GRID_IDS = {
    "flowEditor." + i
    for i in (
        "grid.show grid.size snap.grid snap.entities guides.show guides.clear "
        "guide.add guide.move guide.remove grid.snap"
    ).split()
}
# Stage 2's insert ids (contract D 4; 13 S172, S177): declared with the library insert.
INSERT_IDS = {
    "flowEditor." + i
    for i in "connection.fromSetup".split()
}
# Making flows (13 S178; C-UI's `flow_make_actions.js`): Save as Flow…, Import Flow…, Export Flow….
MAKE_IDS = {"flowEditor.flow.save", "flowEditor.flow.import", "flowEditor.flow.export"}
# Edit on the chart (13 S190; contract edit-on-the-chart 4, `qml/flow_value_actions.js`).
VALUE_IDS = {
    "flowEditor." + i
    for i in "box.value.edit box.value.choices box.value.check box.value.set box.value.cancel boxes.edit boxes.set".split()
}
# The person's central boxes (16 S70; the user, 2026-12-24: "make a central box only when I
# choose it"): Make a Central Box, Split into Gates and a central box's move.
CENTRAL_IDS = {"flowEditor.gate.joinCentral", "flowEditor.central.split", "flowEditor.central.move"}
# D-16-GATES-RESIZE (the user, 2026-12-25: questions 31 a and 33 a): the resize handles' call, Reset Size (the
# first row of a box's right-click menu) and Arrange > Reset All Sizes (16 S372-S374).
SIZE_IDS = {"flowEditor.box.resize", "flowEditor.box.resetSize", "flowEditor.size.resetAll"}
# View › Show Only a Mode (D-16-MODE-DIM; the user, 2026-12-24: "lets add them
# all", "approved as recommended", questions 24 a, 25 a, 32 a): a mode's row and
# All Modes.
MODE_IDS = {"flowEditor.show.mode", "flowEditor.show.allModes"}
# The Options menu (the user, 2026-12-24: "these should be in a new menu for options, so we have
# a place to put them."; G7 question 68 a, G10 questions 71 and 72 a).
# The leaders (to-dos 272, 271; contract 2.5, `qml/flow_leader_actions.js`): drawing, ends, spines,
# shapes, looks, delete, select, copy and paste format, and the Options defaults.
LEADER_IDS = {
    "flowEditor." + i
    for i in (
        "leader.draw leader.detach leader.reconnect leader.moveEnd leader.spine.add leader.spine.move "
        "leader.spine.delete leader.spine.clear leader.segment leader.style leader.swapHeads leader.delete "
        "select.leader leader.copyFormat leader.pasteFormat option.leaderDefault option.resetLeaderDefaults"
    ).split()
}
# Options (G7, G10; Auto-Adjust Items While Resizing, LG8 59 a).
OPTIONS_IDS = {"flowEditor.option.followSwitch", "flowEditor.option.autoAdjust", "flowEditor.option.textSize",
               "flowEditor.option.resetTextSizes"}

# The next batch (the user, 2026-12-25, answers 62 a-65 a, 69 a, 70 a; contract 2.4): Reset Layout, the four
# layouts, Default Layout, Show Unbound Items and the Setup Unbound row's Show on Map.
NEXT_IDS = {
    "flowEditor." + i
    for i in "layout.apply layout.reset option.defaultLayout option.showUnbound unbound.show".split()
}

# The views (LG18, the user 2026-12-25, "approved all", 89 a-99 a; the view contract 2.7; 13 S169):
# open, switch to and close a view, and check a part of the Overview (qml/flow_view_actions.js).
VIEW_IDS = {"flowEditor." + i for i in "view.open view.switch view.close overview.check".split()}
# File › Save Profile (Ctrl+S), the main window's own save (16 S394; qml/flow_save_actions.js).
SAVE_IDS = {"flowEditor.profile.save"}

# The right-click rows (LG17, the user 2026-12-25, answers 78 a, 79 a; 13 S194): Cut, Copy, Paste
# Here, a box's Copy and Paste Format and Copy and Paste Settings, Select Same Kind, Show in Setup,
# New Frame from Selection, a control box's History…, and its Rename… and Clear Name (LG19, the user 2026-12-25:
# "so this wuld need one owner.") (qml/flow_clipboard_actions.js).
MENU_ROW_IDS = {
    "flowEditor." + i
    for i in (
        "cut copy paste box.copyFormat box.pasteFormat box.copySettings box.pasteSettings select.sameKind "
        "setup.reveal frame.fromSelection control.history control.rename control.clearName"
    ).split()
}

# The docked Action Library's stage 2 ids (13 S176; contract B 4.2, B-Q6 a), declared in
# qml/flow_library_actions.js beside the two Stage 1 ids it holds.
LIBRARY_IDS = {
    "flowEditor.library.open",
    "flowEditor.library.duplicateToMine",
    "flowEditor.library.rename",
    "flowEditor.library.describe",
    "flowEditor.library.delete",
    "flowEditor.library.showInFolder",
}

# The menus (16 S58-S60, S101): (action id, text or None when the text is the editor's, key).
MENUS: dict[str, list[tuple[str, str | None, str]]] = {
    "flowMenuFile": [
        ("flowEditor.profile.save", "Save Profile", "Ctrl+S"),
        ("flowEditor.flow.save", "Save as Flow…", ""),
        ("flowEditor.window.close", "Close", "Ctrl+W"),
    ],
    "flowMenuEdit": [
        ("flowEditor.undo", None, "Ctrl+Z"),
        ("flowEditor.redo", None, "Ctrl+Y"),
        ("flowEditor.select.all", "Select All", "Ctrl+A"),
        ("flowEditor.box.duplicate", "Duplicate", "Ctrl+D"),
        ("flowEditor.delete", "Delete", "Delete"),
    ],
    "flowMenuView": [
        ("flowEditor.zoom", "Zoom In", "Ctrl+="),
        ("flowEditor.zoom", "Zoom Out", "Ctrl+-"),
        ("flowEditor.zoom", "Reset View", "Ctrl+0"),
        ("flowEditor.show.everything", "Show Everything", ""),
        ("flowEditor.show.control", "Show Only the Picked Control", ""),
        # Show Only a Mode (D-16-MODE-DIM): All Modes, then a row per mode, no key.
        ("flowEditor.show.allModes", "All Modes", ""),
        ("flowEditor.show.mode", None, ""),
        ("flowEditor.fadeHighlights", "Fade Highlights", ""),
        ("flowEditor.guides.show", "Show Guides", "Ctrl+;"),
        ("flowEditor.guides.clear", "Clear Guides", ""),
        ("flowEditor.grid.show", "Show Grid", "Ctrl+'"),
        ("flowEditor.grid.size", None, ""),
        ("flowEditor.snap.grid", "Snap to Grid", "Ctrl+Shift+'"),
        ("flowEditor.snap.entities", "Snap to Entities", "Ctrl+Shift+;"),
        ("flowEditor.panel.fold", "Setup", "F6"),
        ("flowEditor.panel.fold", "Action Library", "F7"),
        ("flowEditor.panel.reset", "Reset Panels", ""),
    ],
    "flowMenuArrange": [
        ("flowEditor.tidy.everything", "Tidy Everything", ""),
        ("flowEditor.tidy.selection", "Tidy Selection", ""),
        # Reset Layout and Layout › (62 a, 63 a: "Arrange › Reset Layout", "Arrange › Layout ›").
        ("flowEditor.layout.reset", "Reset Layout", ""),
        ("flowEditor.layout.apply", None, ""),
        ("flowEditor.size.resetAll", "Reset All Sizes", ""),
        ("flowEditor.align", None, ""),
        ("flowEditor.distribute", "Distribute Across", ""),
        ("flowEditor.distribute", "Distribute Down", ""),
        ("flowEditor.zoomToSelection", "Zoom to Selection", "Ctrl+2"),
        ("flowEditor.zoomFit", "Zoom to Fit", "Ctrl+1"),
    ],
    # The Options menu: Switch the Map, Auto-Adjust Items While Resizing (LG8, 59 a), Text Size's
    # size rows (their words are made), Reset Text Sizes; no keys.
    "flowMenuOptions": [
        ("flowEditor.option.followSwitch", "Switch the Map to the Control You Move", ""),
        ("flowEditor.option.autoAdjust", "Auto-Adjust Items While Resizing", ""),
        # Show Unbound Items (69 a, 70 a).
        ("flowEditor.option.showUnbound", "Show Unbound Items", ""),
        ("flowEditor.option.textSize", None, ""),
        ("flowEditor.option.resetTextSizes", "Reset Text Sizes", ""),
        # Leader Defaults (L4): Shape and Weight rows, Color…, Outline, Arrowheads Start and End rows
        # (their words are made), Reset Leader Defaults.
        ("flowEditor.option.leaderDefault", None, ""),
        ("flowEditor.option.leaderDefault", None, ""),
        ("flowEditor.option.leaderDefault", "Color…", ""),
        ("flowEditor.option.leaderDefault", None, ""),
        ("flowEditor.option.leaderDefault", None, ""),
        ("flowEditor.option.leaderDefault", None, ""),
        ("flowEditor.option.resetLeaderDefaults", "Reset Leader Defaults", ""),
        # Default Layout › (63 a, 74 a): its four rows' words are made.
        ("flowEditor.option.defaultLayout", None, ""),
    ],
    "flowMenuHelp": [
        ("flowEditor.help", "Help", "F1"),
        ("flowEditor.shortcuts.open", "Keyboard Shortcuts…", "Ctrl+K"),
    ],
}
ALIGN = ["Align Left", "Align Center", "Align Right", "Align Top", "Align Middle", "Align Bottom"]


def _text(name: str) -> str:
    return (QML / name).read_text(encoding="utf-8")


def _code(text: str) -> str:
    return "\n".join(line.split("//")[0] for line in text.splitlines())


def _blocks(src: str, head: str) -> Iterator[str]:
    """Every `<head> {` block of src, braces matched, in order."""
    for m in re.finditer(r"(?m)^\s*" + re.escape(head) + r"\s*\{", src):
        depth, i = 0, m.end() - 1
        while i < len(src):
            if src[i] == "{":
                depth += 1
            elif src[i] == "}":
                depth -= 1
                if depth == 0:
                    break
            i += 1
        yield src[m.start() : i + 1]


def _prop(block: str, name: str) -> str | None:
    m = re.search(r"(?m)^\s*(?:property string )?" + re.escape(name) + r':\s*"([^"]*)"\s*$', block)
    return m.group(1) if m else None


def _actions_src() -> str:
    """flow_actions.js and the insert actions it adds (`.concat(InsertActions.actions(...))`)."""
    src = _code(_text("flow_actions.js"))
    assert "InsertActions.actions(w, arg, edit, answer, _withBox, _boxPoint)" in src
    return src + "\n" + _code(_text("flow_insert_actions.js"))


def _declared() -> list[str]:
    """Every id declared in qml/flow_actions.js (with the insert actions it adds), in each
    qml/flow_*actions.js beside it and in qml/flow_frames.js."""
    out: list[str] = []
    files = sorted(p.name for p in QML.glob("flow_*actions.js"))
    assert {"flow_actions.js", "flow_insert_actions.js", "flow_library_actions.js", "flow_make_actions.js"} <= set(files)
    assert "InsertActions.actions(w, arg, edit, answer, _withBox, _boxPoint)" in _code(_text("flow_actions.js"))
    for name in files:
        src = _code(_text(name))
        assert 'id: "flowEditor." + id' in src, f"{name}: the helper a(id, ...) declares the window's ids"
        out += ["flowEditor." + i for i in re.findall(r'\ba\("([A-Za-z.]+)"', src)]
    # D-16-FRAMES: the frames' specs (flow_frames.js), which list() puts in the same one list.
    assert "FlowFrames.actions(w, answer)" in _code(_text("flow_actions.js"))
    out += re.findall(r'\bid:\s*"(flowEditor\.[A-Za-z.]+)"', _code(_text("flow_frames.js")))
    return out


def test_the_actions_are_the_stage_1_ids_once_each() -> None:
    declared = _declared()
    wanted = STAGE1_IDS | INSERT_IDS | LIBRARY_IDS | MAKE_IDS | VALUE_IDS | CENTRAL_IDS | GRID_IDS
    wanted |= MODE_IDS | OPTIONS_IDS | LEADER_IDS | SIZE_IDS | NEXT_IDS | MENU_ROW_IDS | VIEW_IDS
    wanted |= SAVE_IDS
    assert len(declared) == len(set(declared)), [i for i in declared if declared.count(i) > 1]
    assert set(declared) == wanted, (
        f"missing: {sorted(wanted - set(declared))}, not in 3.11 or contract D 4: "
        f"{sorted(set(declared) - wanted)}"
    )


def test_every_control_of_the_frame_runs_a_declared_action() -> None:
    declared = set(_declared())
    for name in FRAME:
        src = _code(_text(name))
        for used in re.findall(r'actionId:\s*"([^"]*)"', src):
            assert used in declared, f"{name}: actionId {used!r} is not a declared flowEditor id"
        for head in ("Shortcut", "ThemedMenuItem", "Button", "CheckBox"):
            for block in _blocks(src, head):
                own = block.split("{", 1)[1]
                assert "actionId" in own or "noAction" in own, f"{name}: a {head} has no action"
        for block in _blocks(src, "MouseArea"):
            if "onClicked" in block:
                assert "actionId" in block or "noAction" in block, f"{name}: a link has no action"


def test_the_menus_hold_the_spec_rows_in_order_with_their_keys() -> None:
    src = _code(_text("FlowMenuBar.qml"))
    menus = {_prop(b, "objectName"): b for b in _blocks(src, "ThemedMenu")}
    for menu, want in MENUS.items():
        assert menu in menus, f"no {menu}"
        rows = [
            (_prop(b, "actionId"), _prop(b, "text"), _prop(b, "hint") or "")
            for b in _blocks(menus[menu], "ThemedMenuItem")
        ]
        got = [(a, t if w is not None else None, k) for (a, t, k), (_, w, _) in zip(rows, want)]
        assert got == want and len(rows) == len(want), f"{menu}: {rows}"
    arrange = menus["flowMenuArrange"]
    assert re.findall(r'\["(Align [A-Za-z]+)", "[a-z]+"\]', arrange) == ALIGN
    # Insert (16 S60, question 12 a): Action… lists the kinds that fit; Flow… is the Insert
    # group's row, not here yet. Save as Flow… is the File menu's (16 S58).
    insert = menus["flowMenuInsert"]
    assert 'title: "Action…"' in insert and 'actionId: "flowEditor.box.add"' in insert
    assert 'text: "Flow…"' not in src
    order = [a or "Leader" for a, _b in re.findall(
        r'title:\s*"(File|Edit|View|Insert|Arrange|Options|Help)"|^\s*(FlowLeaderMenu) \{\}', src, re.M)]
    assert order == ["File", "Edit", "View", "Insert", "Arrange", "Leader", "Options", "Help"]


def test_every_key_shown_in_a_menu_is_bound_to_the_same_action() -> None:
    keys = _code(_text("FlowKeys.qml"))
    bound: set[tuple[str, str]] = set()
    for block in _blocks(keys, "Shortcut"):
        action = _prop(block, "actionId") or ""
        for seq in re.findall(r'"((?:Ctrl\+|Shift\+)*[^"]+)"', block.split("onActivated")[0]):
            bound.add((action, seq))
    for rows in MENUS.values():
        for action, _text_, key in rows:
            if key:
                assert (action, key) in bound, f"{key} ({action}) is shown in a menu but not bound"


def test_no_word_says_flow_window() -> None:
    for name in FRAME + ["flow_actions.js"]:
        assert "Flow window" not in _text(name), name
    # The run state's words are the editor's (16 S57: Running / Stopped, glossary).
    window = _text("WindowBindingFlowEditor.qml")
    assert "run_word" in window and "Not running" not in window


# The arguments that name a box (13 S170, S172; addendum 2.1 `box_named`, 2.2); `itemArg` also
# names a gate or a lane's inherited chip (D-16-MOVE-ANY).
_BOX_ARGS = re.compile(r'\b(?:boxArg|itemArg)\b|arg\("(?:box|from|to|onto|after)"')


def test_every_run_naming_a_box_asks_box_named_first() -> None:
    """A run whose argument names a box resolves it through the editor's boxNamed (a label one
    box has, or not_found / bad_args as is), and a box move is Rust's move_box (16 S96)."""
    src = _actions_src()
    starts = [m.start() for m in re.finditer(r'\ba\("', src)]
    naming = []
    for start, end in zip(starts, starts[1:] + [len(src)]):
        part = src[start:end]
        if _BOX_ARGS.search(part):
            naming.append(re.match(r'a\("([^"]+)"', part).group(1))
            assert "_withBox(w, " in part, f"{naming[-1]}: names a box but does not ask boxNamed"
    assert {"select.box", "box.move", "box.add", "box.edit", "flow.insert"} <= set(naming)
    assert "w.editor.boxNamed(" in src and "w.editor.moveBox(" in src
    for name in FRAME + ["flow_actions.js"]:
        code = _code(_text(name))
        for gone in ("moveBoxes", "selectBoxByLabel", "pressOk", "pressCancel", "moveJson"):
            assert gone not in code, f"{name}: {gone} is gone (addendum 2.1, 2.2)"


def test_the_library_drag_is_a_system_drag_with_the_item_payload() -> None:
    """16 S202, Stage 2 D-Q3 a (reverses W2-SYNC 22:35's internal drag): every library row's drag
    is LibraryRowDrag.qml's one system drag carrying the row under the program's own data type,
    and the chart's drop reads that payload, never the dragged item."""
    drag = _code(_text("LibraryRowDrag.qml"))
    assert "Drag.dragType: Drag.Automatic" in drag and "Drag.mimeData: LibraryDrag.mime(row)" in drag
    assert "Drag.keys: [LibraryDrag.MIME]" in drag
    js = _code(_text("library_drag.js"))
    assert 'var MIME = "application/x-gremlin-library-item"' in js
    # The one row of the window and the panel (contract B 2.1) owns the drag, from anywhere on the row (S202).
    item = _code(_text("LibraryItemRow.qml"))
    row = next(b for b in _blocks(item, "LibraryRowDrag") if "id: _rowDrag" in b)
    assert "active: _area.drag.active" in row and "row: _row.dragRow" in row
    # G1.2 (question 67 a): no separate handle area; the row's one MouseArea fills the row and
    # carries the drag target, so a press anywhere on the row can start the drag.
    assert "_handleArea" not in item and "anchors.fill: _handle" not in item
    area = next(b for b in _blocks(item, "MouseArea") if "id: _area" in b)
    assert "anchors.fill: parent" in area and "drag.target:" in area
    panel = _code(_text("FlowLibraryPanel.qml"))
    assert "dragRow: _row.modelData.source" in next(_blocks(panel, "LibraryItemRow"))
    for name, src in (("FlowLibraryPanel.qml", panel), ("LibraryItemRow.qml", item)):
        for gone in ("_ghost", "flowItem", "Drag.Internal", "application/x-gremlin-flow-item"):
            assert gone not in src, f"{name}: {gone} was the stage 1 internal drag"
    canvas = _code(_text("FlowCanvas.qml"))
    assert "readonly property string dragKey: LibraryDrag.MIME" in canvas
    assert "LibraryDrag.item(event)" in canvas and "flowItem" not in canvas


def test_the_shortcuts_window_is_found_by_its_key() -> None:
    """The title stays "Keyboard Shortcuts" (glossary, U4), the Device Mapping Editor's too, so
    the control API names the Binding Flow Editor's copy by its key."""
    flow = _code(_text("FlowShortcuts.qml"))
    assert _prop(flow, "windowKey") == "flowShortcuts"
    assert not re.search(r"(?m)^\s*title:", flow), "the shared window's title is kept"
    shared = _code(_text("ShortcutsWindow.qml"))
    assert _prop(shared, "title") == "Keyboard Shortcuts"
    assert "Commands.openWindow(_win, _win.windowKey)" in shared
    commands = (QML.parent / "theme" / "Gremlin" / "Menus" / "commands.js").read_text(encoding="utf-8")
    names = next(_blocks(_code(commands), "function _names(w)"))
    assert "out.push(_fold(w.key))" in names, "action.list and action.run match a window's key"


def test_the_window_keeps_the_grid_rows_and_tells_rust_the_snap_grid() -> None:
    """D-16-NO-BANDS (16 S59, S340; 13 S169): View's grid rows and Show Guides are the window's
    own, program-wide, kept with the view and the Device Mapping Editor's defaults (all on, Size
    8); the window sends `flowEditor.grid.snap {on, size}` when it opens and at every change of
    Snap to Grid or the Size, so new items land on the grid. Fails on the old code: no grid."""
    window = _code(_text("WindowBindingFlowEditor.qml"))
    for line in ("property bool gridOn: true", "property int gridSize: 8", "property bool snapOn: true",
                 "property bool snapEntOn: true", "property bool guidesOn: true"):
        assert line in window, line
    assert 'act("grid.snap", { on: snapOn, size: gridSize })' in window
    assert "onSnapOnChanged: _tellGrid()" in window and "onGridSizeChanged: _tellGrid()" in window
    opened = next(_blocks(window, "Component.onCompleted:"))
    assert opened.index("_restoreView()") < opened.index("_tellGrid()")
    # Kept and put back by the view's one memory (flow_view_memory.js, merge pf9/modeqml), which
    # the window hands itself as `grid`.
    # The shown control is a view now (LG18): the window's `_shown` and `rememberShown` are gone.
    assert "ViewMemory.kept(_editor, " in window and "_shown" not in window
    assert "ViewMemory.restore(_editor, _parse(_place.toolRowState(\"binding-flow-editor\")), _win)" in window
    memory = _code(_text("flow_view_memory.js"))
    for key in ("gridOn", "gridSize", "snapOn", "snapEntOn", "guidesOn"):
        assert f"out.{key} = " in memory and f"grid.{key} = " in memory and f"k.{key}" in memory, key


def test_the_snap_keys_also_take_the_shifted_sign_as_the_mapping_editor_does() -> None:
    """07 S133 (the Device Mapping Editor's DeviceMapStatusBar.qml): on a US keyboard Qt can
    report Ctrl+Shift+' as Ctrl+" and Ctrl+Shift+; as Ctrl+:, so Snap to Grid and Snap to
    Entities bind both forms and run on an ambiguous match too. Fails on the old code: the
    keys did not exist (and the first copy had the Shift form only)."""
    keys = _code(_text("FlowKeys.qml"))
    want = {
        "flowEditor.snap.grid": ('sequences: ["Ctrl+Shift+\'", "Ctrl+\\""]', '"snap.grid"'),
        "flowEditor.snap.entities": ('sequences: ["Ctrl+Shift+;", "Ctrl+:"]', '"snap.entities"'),
    }
    found = {}
    for block in _blocks(keys, "Shortcut"):
        action = _prop(block, "actionId")
        if action in want:
            found[action] = block
    assert sorted(found) == sorted(want)
    for action, (sequences, run) in want.items():
        block = found[action]
        assert sequences in block, (action, block)
        assert "onActivatedAmbiguously:" in block and block.count(run) == 2, (action, block)


# The Leader menu and the leader right-click menu (to-do 272, L4, L5, L10, L11, Addendum B 1):
# the Device Mapping Editor's names, in its order, from the one builder both menus read.
LEADER_ROWS = [
    "Leader Color…", "Weight", "Add Straight Spine", "Add Curved Spine", "This Segment",
    "All Segments", "Clear All Spines", "Delete Spine", "Delete Leader", "Copy Format",
    "Paste Format", "Detach Output End", "Detach Input End", "Outline", "Arrowheads", "Start",
    "End", "Swap Heads",
]


def test_the_leader_rows_are_the_mapping_editors_names_in_order_from_one_builder() -> None:
    builder = _code(_text("flow_leader_menu.js"))
    names = re.findall(r'\b(?:M\.action|M\.pick|M\.submenu|styleRow|pickShape|endRow)\("([^"]+)"', builder)
    assert names == LEADER_ROWS, names
    assert "Colour" not in builder
    assert re.findall(r'M\.section\("(\w+)", "([^"]*)"', builder) == [
        ("leader", "Leader"), ("ends", "Leader Ends"), ("line", "Line")]
    # The menu bar's Leader menu and the right-click menu both read rows(); neither names a row.
    bar = _code(_text("FlowLeaderMenu.qml"))
    menu = _code(_text("FlowCanvasMenu.qml"))
    assert "LeaderMenu.rows(_win," in bar and "LeaderMenu.rows(_host()," in menu
    assert _prop(bar, "title") == "Leader" and _prop(bar, "objectName") == "flowMenuLeader"
    assert "Detach Output End" not in bar + menu
    # Reconnect to This Box is the box menu's row (L14).
    assert 'qsTr("Reconnect to This Box")' in menu and 'actionId: "flowEditor.leader.reconnect"' in menu


def test_every_leader_row_runs_a_declared_leader_action_and_its_keys_are_bound() -> None:
    declared = set(_declared())
    builder = _code(_text("flow_leader_menu.js"))
    used = set()
    used |= set(re.findall(r'actionId: "(flowEditor\.[A-Za-z.]+)"', builder))
    assert used and used <= declared, sorted(used - declared)
    for action, key in (("flowEditor.leader.copyFormat", "Ctrl+Alt+C"), ("flowEditor.leader.pasteFormat", "Ctrl+Alt+V")):
        assert f'hint: "{key}"' in builder
        assert any(
            _prop(b, "actionId") == action and f'sequence: "{key}"' in b
            for b in _blocks(_code(_text("FlowKeys.qml")), "Shortcut")
        ), (action, key)
        assert key in _text("FlowShortcuts.qml")


def test_the_replaced_connection_ids_are_gone() -> None:
    declared = set(_declared())
    for gone in ("connection.add", "connection.delete", "select.connection"):
        assert "flowEditor." + gone not in declared, gone
    # Move Earlier and Later stay, for attached leaders (16 S21).
    assert {"flowEditor.connection.moveEarlier", "flowEditor.connection.moveLater"} <= declared
    actions = _code(_text("flow_actions.js"))
    assert "selectConnection" not in actions and "deleteConnection" not in actions
    assert "LeaderActions.actions(w, arg, edit, answer, _withBox)" in actions


def test_the_leader_actions_call_the_contracts_editor_names() -> None:
    src = _code(_text("flow_leader_actions.js"))
    for call in (
        "drawLeader", "detachLeaderEnd", "reconnectLeaderEnd", "moveLeaderEnd", "addSpine", "moveSpine",
        "deleteSpine", "clearSpines", "setLeaderShape", "setLeaderStyle", "swapLeaderHeads", "deleteLeaders",
        "selectLeader", "copyLeaderFormat", "pasteLeaderFormat", "setOption", "resetLeaderDefaults",
    ):
        assert f"w.editor.{call}(" in src, call
    assert "leaderFormatHeld" in src


def test_the_next_batch_modules_are_joined_to_the_one_action_list() -> None:
    """Contract 2.4, section 3 seam 2: `flow_actions.js` imports the two new modules and
    concatenates their actions (the only change it gets); each module declares its ids with
    the editor's helper and answers what the editor's invokable answers. Fails on the base:
    the modules do not exist."""
    actions = _code(_text("flow_actions.js"))
    assert "flow_layout_actions.js" in actions and "as LayoutActions" in actions
    assert "flow_unbound_actions.js" in actions and "as UnboundActions" in actions
    assert ".concat(LayoutActions.actions(w, arg, answer))" in actions
    assert ".concat(UnboundActions.actions(w, arg, answer))" in actions
    layout = _code(_text("flow_layout_actions.js"))
    for call in ("applyLayout", "resetLayout", "setOption"):
        assert f"w.editor.{call}(" in layout, call
    assert "optionsJson" in layout
    unbound = _code(_text("flow_unbound_actions.js"))
    for call in ("showUnboundItem", "setOption"):
        assert f"w.editor.{call}(" in unbound, call
    assert "optionsJson" in unbound


def test_the_layout_menu_rows_have_the_contracts_words() -> None:
    """Contract 2.5 and 'New on-screen words': `flow_layout_menu.js` makes `Layout` with the four
    presets, and `Reset Layout`; the Setup menu and the map menu both render it."""
    rows = _code(_text("flow_layout_menu.js"))
    for word in ("Layout", "Reset Layout"):
        assert f'"{word}"' in rows, word
    # The four presets' words and keys are the layout actions' one list, which the menu reads.
    assert "LayoutActions.PRESETS" in rows and "LayoutActions.PRESET_LABELS" in rows
    presets = _code(_text("flow_layout_actions.js"))
    for word in ("Left to Right", "Top to Bottom", "Bands by Mode", "Bands by Device"):
        assert f'"{word}"' in presets, word
    for key in ("left-to-right", "top-to-bottom", "bands-by-mode", "bands-by-device"):
        assert f'"{key}"' in presets, key
    assert "flow_layout_menu.js" in _text("FlowCanvasMenu.qml")
    assert "flow_layout_menu.js" in _text("FlowSetupMenu.qml")


def test_the_canvas_tells_a_failed_gesture_through_the_editors_say_refusal() -> None:
    """Answer 71 a, contract 2.6: the window gives the canvas `say`, which calls the editor's
    `sayRefusal`; the canvas's one call runner answers what the action answered."""
    window = _code(_text("WindowBindingFlowEditor.qml"))
    assert re.search(r"say:\s*function\(\w+\)\s*\{[^}]*editor\.sayRefusal\(", window)
    canvas = _code(_text("FlowCanvas.qml"))
    assert "property var say" in canvas
    assert re.search(r"function _runCall\(call\)\s*\{[^}]*return [^}]*\brun\(call\.id", canvas, re.S)


def test_the_view_actions_are_joined_to_the_one_action_list() -> None:
    """LG18, contract 2.7 and section 1: `flow_actions.js` imports `flow_view_actions.js` and
    concatenates its actions (the only change it gets besides the three runs); the module
    declares the four ids with the editor's helper and answers what the editor's invokables
    answer; `show.control`, `show.everything` and `setup.select` no longer keep a shown control
    in the window (the view list is the one owner). Fails on the base: the module does not
    exist."""
    actions = _code(_text("flow_actions.js"))
    assert "flow_view_actions.js" in actions and "as ViewActions" in actions
    assert ".concat(ViewActions.actions(w, arg, answer))" in actions
    for gone in ("rememberShown", "rememberPick"):
        assert gone not in actions, f"flow_actions.js: {gone} is gone, the views keep the control"
    view = _code(_text("flow_view_actions.js"))
    for call in ("openView", "switchView", "closeView", "check"):
        assert f"w.editor.{call}(" in view, call
    declared = re.findall(r'\ba\("([A-Za-z.]+)"', view)
    assert sorted(declared) == sorted(i.removeprefix("flowEditor.") for i in VIEW_IDS), declared
    # Contract 2.7: view.open's arguments, and its lookup is show.control's (not_found, bad_args).
    open_run = view[view.index('a("view.open"'):]
    open_run = open_run[: open_run.index('a("view.switch"') if 'a("view.switch"' in open_run else None]
    assert 'arg("device", "string", true' in open_run and 'arg("control", "string", false' in open_run
    assert "Open View" in view and "Switch View" in view and "Close View" in view
    assert "Select or Clear in the Overview" in view
    assert 'arg("row", "string", true' in view and 'arg("on", "bool", false' in view
    for window in (_code(_text("WindowBindingFlowEditor.qml")), _code(_text("FlowSetupPanel.qml"))):
        assert "rememberShown" not in window and "rememberPick" not in window
