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
        "LiveLogTrace.qml",  # TRACE-UI moves it (T7): then delete this line, add it to MOVED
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
    assert (
        _attempt(js, "TWIN") == "bad_args: Several rows are called 'TWIN': dup:1, dup:2."
    )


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
