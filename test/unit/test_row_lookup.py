# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""qml/row_lookup.js, the one place a row is found by its shown name or key
(01 S146 (1), 13 S124, T7).

Fails on the old code: the file did not exist, and the Trace tab (and ten other
windows) found a row by their own first-match loop, so a click on one stick's
"Out-of-step check" ticked another stick's.

Two kinds of test: the lookup's own answers, run in a QJSEngine; and a guard over
the QML sources, a ratchet: no window may find rows its own way, and the files
that still do are pinned in `NOT_MOVED_YET` (a file leaves the list when its
lookup moves; one that joins it is a new copy of the rule, which fails).
"""

from __future__ import annotations

import pathlib
import re
from collections.abc import Iterator

import pytest
import qt_app  # pyright: ignore[reportMissingImports]  (test/)
from PySide6 import (
    QtCore,
    QtQml,
)

_ROOT = pathlib.Path(__file__).resolve().parents[2]
_QML = _ROOT / "qml"
_SOURCE = _QML / "row_lookup.js"
_APPS: list[QtCore.QCoreApplication] = []

# The windows and trees that find rows through the shared lookup (ac5b98d5b's
# windows, the binding tree and the rig layers).
MOVED = (
    "ControlTree.qml",
    "RigLayersPanel.qml",
    "DialogHealth.qml",
    "DialogHelp.qml",
    "DialogHistory.qml",
    "DialogInputViewer.qml",
    "DialogSaveDiagnostics.qml",
    "DialogSearch.qml",
    "LiveLogTrace.qml",
    "WindowPlugins.qml",
    "WindowScreenSaverMode.qml",
)

# A comparison of a lower-cased text with another is how a window finds a row by
# name. These files still have one (some are not row lookups at all). Files
# outside the windows of ac5b98d5b were not part of T7 and move when someone
# takes them on.
NOT_MOVED_YET = frozenset(
    {
        "action_kinds.js",
        "ActionNode.qml",
        "ConfigGroup.qml",
        "control_menu.js",
        "DeviceBindingsPage.qml",
        "DialogAutoMappingTool.qml",
        "DialogCalibration.qml",
        "DialogConfigureModule.qml",
        "DialogDeviceMappingEditor.qml",
        "DialogHardwareHide.qml",
        "DialogManageModes.qml",
        "DialogOptions.qml",
        "DialogResetDevices.qml",
        "helpers.js",
        "LibraryPageCopy.qml",
        "LibraryPageSwap.qml",
        "LibraryPageTidy.qml",
        "LibraryProfiles.qml",
        "main_commands.js",
        "MainDevicePages.qml",
        "open_ids.js",
        "OptionActionSequenceOrdering.qml",
        "OptionDeviceMapLibrary.qml",
        "OptionProfileAutoLoading.qml",
        "rig_commands.js",
        "ScriptManager.qml",
        "StatusPage.qml",
        "WindowDeviceLibrary.qml",
        "WindowDrivers.qml",
        "XboxDevice.qml",
    }
)

_OWN_LOOKUP = re.compile(r"toLowerCase\(\)\s*===|===\s*[\w.\[\]()]*toLowerCase\(\)")


@pytest.fixture(scope="module")
def js() -> Iterator[QtQml.QJSEngine]:
    _APPS.append(qt_app.app())
    engine = QtQml.QJSEngine()
    # The file is a library (".pragma library"); the engine takes it as a script.
    result = engine.evaluate(_SOURCE.read_text(encoding="utf-8"), str(_SOURCE))
    assert not result.isError(), result.toString()
    engine.evaluate(
        """
        var sticks = [
          {key: "oos:a", name: "Stick A / Out-of-step check"},
          {key: "oos:b", name: "Stick B / Out-of-step check"},
          {key: "dev:a", name: "Stick A"},
          {key: "dup:1", name: "Twin"},
          {key: "dup:2", name: "twin"},
          {key: "two:1", name: ["Shown", "Mine"]},
          {key: "Pick", name: "Other"},
          {key: "pick:1", name: "Pick"},
        ];
        var keyOf = function(r) { return r.key };
        var nameOf = function(r) { return r.name };
        function attempt(wanted) {
          try { return "ok:" + find(sticks, wanted, keyOf, nameOf).key }
          catch (e) { return String(e.message) }
        }
        """
    )
    yield engine


def _attempt(js: QtQml.QJSEngine, wanted: str) -> str:
    return js.evaluate(f"attempt({wanted!r})").toString()


def test_a_key_finds_its_row_without_case(js: QtQml.QJSEngine) -> None:
    assert _attempt(js, "OOS:B") == "ok:oos:b"


def test_a_shown_name_finds_its_row_without_case(js: QtQml.QJSEngine) -> None:
    assert _attempt(js, "stick b / out-of-step CHECK") == "ok:oos:b"


def test_a_row_is_found_by_either_of_its_names(js: QtQml.QJSEngine) -> None:
    assert _attempt(js, "mine") == "ok:two:1"
    assert _attempt(js, "Shown") == "ok:two:1"


def test_no_row_is_not_found(js: QtQml.QJSEngine) -> None:
    assert _attempt(js, "Nothing") == "not_found: No row called 'Nothing'."


def test_a_name_that_fits_several_rows_is_refused_and_lists_their_keys(
    js: QtQml.QJSEngine,
) -> None:
    # The old Trace tab took the first row; this is the bug T7 found.
    expected = "bad_args: Several rows are called 'TWIN': dup:1, dup:2."
    assert _attempt(js, "TWIN") == expected


def test_a_key_beats_a_name_that_spells_the_same(js: QtQml.QJSEngine) -> None:
    # "Pick" is the key of one row and the name of another.
    assert _attempt(js, "Pick") == "ok:Pick"


def test_lookup_answers_without_throwing(js: QtQml.QJSEngine) -> None:
    got = js.evaluate(
        """
        JSON.stringify([lookup(sticks, "nope", keyOf, nameOf),
                        lookup(sticks, "twin", keyOf, nameOf)])
        """
    ).toString()
    assert '"code":"not_found"' in got
    assert '"code":"bad_args"' in got


def test_every_row_name_in_a_tree_is_its_own(js: QtQml.QJSEngine) -> None:
    # The rule behind the guard: a tree whose rows share a name has no row a
    # click can name. `duplicates` is what tests of a real tree call.
    names = js.evaluate(
        "duplicates(sticks, nameOf).join('|')",
    ).toString()
    assert names == "twin"
    clean = js.evaluate(
        "duplicates([{name: 'A'}, {name: 'B'}], nameOf).length"
    ).toInt()
    assert clean == 0


def _lookup_lines(path: pathlib.Path) -> list[str]:
    return [
        f"{path.relative_to(_ROOT)}:{n}"
        for n, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1)
        if _OWN_LOOKUP.search(line.split("//")[0])
    ]


def _sources() -> list[pathlib.Path]:
    return [
        p
        for p in sorted(_QML.rglob("*"))
        if p.suffix in (".qml", ".js") and "help" not in p.relative_to(_QML).parts
    ]


def test_no_window_defines_its_own_row_lookup() -> None:
    bad = []
    for path in _sources():
        rel = path.relative_to(_QML).as_posix()
        if path == _SOURCE or rel in NOT_MOVED_YET:
            continue
        bad += _lookup_lines(path)
    assert not bad, (
        "These find a row by comparing lower-cased names; use RowLookup.find "
        "(qml/row_lookup.js): " + ", ".join(bad)
    )


def test_a_file_that_moved_leaves_the_not_moved_list() -> None:
    gone = [
        rel
        for rel in sorted(NOT_MOVED_YET)
        if not _lookup_lines(_QML / rel)
    ]
    assert not gone, f"Remove from NOT_MOVED_YET, they no longer compare names: {gone}"


@pytest.mark.parametrize("name", MOVED)
def test_the_moved_windows_use_the_shared_lookup(name: str) -> None:
    text = (_QML / name).read_text(encoding="utf-8")
    assert 'import "row_lookup.js" as RowLookup' in text, name
    assert "RowLookup." in text.replace('import "row_lookup.js" as RowLookup', ""), name


# ---- keys of lines, `ask`, `choices` (rowlookup-fix) ---------------------------

def _eval_json(js: QtQml.QJSEngine, code: str) -> object:
    import json

    got = js.evaluate(f"JSON.stringify({code})")
    assert not got.isError(), got.toString()
    return json.loads(got.toString())


_LINES = (
    "[{rowKind: 'heading', groupKey: 'dev:1', title: 'Stick'},"
    " {rowKind: 'result', groupKey: 'dev:1', mode: 'Default', inputType: 2, inputId: 1,"
    "  bindingIndex: 0, role: 'in', path: [], inputLabel: 'Button 1'},"
    " {rowKind: 'result', groupKey: 'dev:1', mode: 'Combat', inputType: 2, inputId: 1,"
    "  bindingIndex: 0, role: 'in', path: [], inputLabel: 'Button 1'},"
    " {rowKind: 'result', groupKey: 'dev:1', mode: 'Combat', inputType: 2, inputId: 1,"
    "  bindingIndex: 0, role: 'in', path: [], inputLabel: 'Button 1'},"
    " {rowKind: 'heading', groupKey: 'dev:2', title: 'Pedals'},"
    " {rowKind: 'result', groupKey: 'dev:2', mode: 'Default', inputType: 2, inputId: 1,"
    "  bindingIndex: 0, role: 'in', path: ['a', 'b'], inputLabel: 'Button 1'}]"
)


def test_every_line_has_its_own_key_though_they_share_a_group_key(
    js: QtQml.QJSEngine,
) -> None:
    keys = _eval_json(js, f"lineKeys({_LINES})")
    assert isinstance(keys, list)
    assert len(set(keys)) == len(keys) == 6
    assert keys[0] == "heading:dev:1"
    assert keys[1].startswith("line:dev:1|Default|2|1|0|in|")
    # The same binding found twice is told apart by its order.
    assert keys[3] == keys[2] + "#2"
    assert keys[5].endswith("|a/b")


def test_a_key_finds_one_of_several_lines_called_the_same(
    js: QtQml.QJSEngine,
) -> None:
    js.evaluate(
        f"""
        var lines = {_LINES};
        var lkeys = lineKeys(lines);
        var idx = indices(lines.length);
        function lname(i) {{ return [String(lines[i].inputLabel || ''),
                                     String(lines[i].title || '')].filter(function(n) {{ return n.length; }}) }}
        function lkey(i) {{ return lkeys[i]; }}
        """
    )
    # The shown name fits four lines: refused, with their keys.
    refused = js.evaluate(
        "(function() { try { find(idx, 'button 1', lkey, lname); return 'ok' }"
        " catch (e) { return String(e.message) } })()"
    ).toString()
    assert refused.startswith("bad_args: Several rows are called 'button 1': line:dev:1|")
    # Each key finds exactly its own line.
    for i in (1, 2, 3, 5):
        assert js.evaluate(f"find(idx, lkey({i}), lkey, lname)").toInt() == i
    # A heading is found by its key and by its title.
    assert js.evaluate("find(idx, 'heading:dev:2', lkey, lname)").toInt() == 4
    assert js.evaluate("find(idx, 'Pedals', lkey, lname)").toInt() == 4


def test_ask_lets_an_ambiguous_name_through_so_the_run_says_why(
    js: QtQml.QJSEngine,
) -> None:
    got = _eval_json(
        js,
        """[ask(sticks, 'twin', keyOf, nameOf, function() { return false }),
            ask(sticks, 'nope', keyOf, nameOf, function() { return true }),
            ask(sticks, 'stick a', keyOf, nameOf, function(r) { return r.key === 'dev:a' }),
            ask(sticks, 'stick a', keyOf, nameOf, function() { return false }),
            ask(sticks, 'stick a', keyOf, nameOf)]""",
    )
    assert got == [True, False, True, False, True]


def test_choices_list_a_key_where_the_name_is_shared(js: QtQml.QJSEngine) -> None:
    got = _eval_json(js, "choices(sticks, keyOf, nameOf)")
    assert got == [
        "Stick A / Out-of-step check",
        "Stick B / Out-of-step check",
        "Stick A",
        "dup:1",
        "dup:2",
        "Shown",
        "Other",
        "Pick",
    ]


# ---- the windows' own code, run on stand-in rows (rowlookup-fix) ----------------

def _block(text: str, first: str, last: str) -> str:
    start = text.index(first)
    return text[start : text.index(last, start)]


def _window_engine(name: str, rows: str) -> QtQml.QJSEngine:
    """The window's own line functions (`_lineNames` to just before `_rowArg`),
    read from its QML file and run on stand-in rows with the real lookup."""
    text = (_QML / name).read_text(encoding="utf-8").replace("\r\n", "\n")
    code = _block(text, "    function _lineNames(i) {", "    function _rowArg(")
    engine = QtQml.QJSEngine()
    lib = engine.evaluate(_SOURCE.read_text(encoding="utf-8"), str(_SOURCE))
    assert not lib.isError(), lib.toString()
    # The library's functions, under the name the window imports it by.
    engine.evaluate(
        "var RowLookup = {find: find, lookup: lookup, ask: ask, indices: indices,"
        " lineKeys: lineKeys, choices: choices};"
        f"var _rows = {rows}; var current = -1;"
        "var _model = {get: function(i) { return _rows[i]; }};"
        "var _list = {count: _rows.length};"
        "var calls = [];"
        "var Commands = {runOwn: function(owner, id, args) {"
        " calls.push([id, args.row]); return {}; }};"
        "var _root = {_actions: 'w'};"
    )
    done = engine.evaluate(code + "\n_root._lineKey = _lineKey;")
    assert not done.isError(), done.toString()
    return engine


def _two_results_one_label() -> str:
    return (
        "[{rowKind: 'heading', groupKey: 'g', title: 'Stick'},"
        " {rowKind: 'result', groupKey: 'g', mode: 'A', inputType: 2, inputId: 1,"
        "  bindingIndex: 0, role: 'in', path: [], inputLabel: 'Button 1', customName: ''},"
        " {rowKind: 'result', groupKey: 'g', mode: 'B', inputType: 2, inputId: 1,"
        "  bindingIndex: 0, role: 'in', path: [], inputLabel: 'Button 1', customName: ''}]"
    )


@pytest.mark.parametrize("window", ["DialogSearch.qml", "DialogHealth.qml"])
def test_a_click_on_one_of_two_same_named_lines_finds_that_line(window: str) -> None:
    engine = _window_engine(window, _two_results_one_label())
    # What the window's click passes for line 2 (the one a name cannot tell from line 1).
    key = engine.evaluate("_lineKey(2)").toString()
    assert key.startswith("line:g|B|")
    # The window's own lookup finds it, and finds line 1 by its own key.
    assert engine.evaluate(f"_lineFor({key!r})").toInt() == 2
    assert engine.evaluate(f"_lineFor(_lineKey(1))").toInt() == 1
    # By the shown name it refuses (the API's caller reads the keys), but still "knows" it.
    refused = engine.evaluate(
        "(function() { try { _lineFor('Button 1'); return 'ok' }"
        " catch (e) { return String(e.message) } })()"
    ).toString()
    assert refused.startswith("bad_args: Several rows are called 'Button 1'")
    assert engine.evaluate("_lineKnown('Button 1')").toBool() is True
    assert engine.evaluate("_lineKnown('Nothing')").toBool() is False
    # A heading can be named, by its title or its key (health.fold.toggle).
    assert engine.evaluate("_lineFor('Stick')").toInt() == 0
    assert engine.evaluate("_lineFor(_lineKey(0))").toInt() == 0


def test_the_search_windows_clicks_pass_the_lines_key() -> None:
    engine = _window_engine("DialogSearch.qml", _two_results_one_label())
    text = (_QML / "DialogSearch.qml").read_text(encoding="utf-8").replace("\r\n", "\n")
    handlers = re.findall(r"^\s*(on(?:Picked|Opened|FoldClicked): \(i\) => .*)$", text, re.M)
    assert len(handlers) == 3, handlers
    for handler in handlers:
        # The window's own handler text, run for line 2.
        body = handler.split(": ", 1)[1]
        engine.evaluate("calls = [];")
        done = engine.evaluate(f"({body})(2)")
        assert not done.isError(), done.toString()
        asked = engine.evaluate("calls[0][1]").toString()
        # It reaches the lookup as a key, and the lookup finds that very line.
        assert engine.evaluate(f"_lineFor({asked!r})").toInt() == 2, handler


_CLICK_ROW_BY_NAME = re.compile(
    r"(?:runOwn|_act|runAction|_do)\([^\n]*\brow:\s*[^,}\n]*"
    r"(?:_lineNames|\.label\b|\binfo\.name\b|\.title\b|_devRow\.modelData\.name"
    r"|_wakeRow\.modelData\.name|\btitle\b\s*[,}]|\brow\.name\b)"
)

_CLICKS_BY_KEY = (
    "DialogSearch.qml",
    "DialogHealth.qml",
    "WindowPlugins.qml",
    "WindowScreenSaverMode.qml",
    "DialogInputViewer.qml",
    "InputViewerCard.qml",
    "search/SearchSidebar.qml",
    "DialogConfigureModule.qml",
    "DialogHardwareHide.qml",
)


@pytest.mark.parametrize("name", _CLICKS_BY_KEY)
def test_no_click_of_these_windows_passes_a_shown_name_as_the_row(name: str) -> None:
    text = (_QML / name).read_text(encoding="utf-8")
    bad = [
        f"{name}:{n}: {line.strip()}"
        for n, line in enumerate(text.splitlines(), 1)
        if _CLICK_ROW_BY_NAME.search(line.split("//")[0])
    ]
    assert not bad, "a click must pass the row's key: " + "; ".join(bad)


def test_plugins_and_screen_saver_mode_let_an_ambiguous_name_reach_the_run() -> None:
    for name in ("WindowPlugins.qml", "WindowScreenSaverMode.qml"):
        text = (_QML / name).read_text(encoding="utf-8")
        assert "_tryRow" not in text, name
        assert "RowLookup.ask(" in text, name
    ssm = (_QML / "WindowScreenSaverMode.qml").read_text(encoding="utf-8")
    assert "!!_win._find(" not in ssm and "var d = _win._find(" not in ssm


def test_the_input_viewer_names_its_cards_by_device_guid() -> None:
    window = (_QML / "DialogInputViewer.qml").read_text(encoding="utf-8")
    assert "c => c.deviceGuid" in window
    card = (_QML / "InputViewerCard.qml").read_text(encoding="utf-8")
    assert "{row: deviceGuid, checked: checked}" in card


def test_every_matchRow_call_goes_through_the_shared_lookup() -> None:
    commands = (_ROOT / "theme" / "Gremlin" / "Menus" / "commands.js").read_text(
        encoding="utf-8"
    )
    body = _block(commands.replace("\r\n", "\n"), "function matchRow(", "\n}\n")
    assert "RowLookup.lookup(" in body
    assert 'import "../../../qml/row_lookup.js" as RowLookup' in commands.replace(
        ".import", "import"
    )
    # A refusal from a window's own action never throws out of a click handler.
    run_own = _block(commands.replace("\r\n", "\n"), "function runOwn(", "\n}\n")
    assert "try {" in run_own and "a.run(given)" in run_own and "catch (e)" in run_own
