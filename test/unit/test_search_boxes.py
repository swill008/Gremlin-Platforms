# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""One standard for every search box (01 S141, gripes 42, 105, 115): each window
uses qml/SearchBox.qml and hands its `query` (tags and typed text) on, so no
window searches a tag as plain text or matches with a rule of its own."""

from __future__ import annotations

import re
from pathlib import Path

_QML = Path(__file__).resolve().parents[2] / "qml"

# Each use of the box and the window its Tag tick is remembered for; None: no
# tick and no tags (the user: "no tags in Layers and Chips").
_USES = {
    ("ControlFindBar.qml", "_findText"): "main",
    ("DialogDeviceMappingEditor.qml", "_poolFind"): None,
    ("DialogHistory.qml", "_search"): "history",
    ("DialogLiveLog.qml", "_debugFind"): "liveLog",
    ("DialogLiveLog.qml", "_monitorFind"): "liveLog",
    ("DialogOptions.qml", "_search"): "options",
    ("DialogSearch.qml", "_box"): "search",
    ("HelpSearchBar.qml", "_field"): "help",
    ("LibraryBindings.qml", "_find"): None,
    ("LiveLogTrace.qml", "_find"): "liveLog",
    ("LogicalPage.qml", "_search"): "assignHardware",
    ("OscMonitorPanel.qml", "_filter"): "oscMonitor",
    ("RigLayersPanel.qml", "_search"): None,
    ("ShortcutList.qml", "_search"): "mappingEditor",
    ("WindowDeviceLibrary.qml", "_search"): "library",
}


def _text(name: str) -> str:
    return (_QML / name).read_text(encoding="utf-8")


def _boxes(text: str) -> list[str]:
    out = []
    for start in re.finditer(r"^\s*SearchBox \{", text, re.MULTILINE):
        depth = 0
        for at in range(start.end() - 1, len(text)):
            depth += {"{": 1, "}": -1}.get(text[at], 0)
            if depth == 0:
                out.append(text[start.start() : at + 1])
                break
    return out


def test_every_search_box_is_the_shared_one_with_its_own_windows_tick() -> None:
    found = {}
    for path in sorted(_QML.rglob("*.qml")):
        for box in _boxes(path.read_text(encoding="utf-8")):
            name = re.search(r"\bid: (\w+)", box)
            tick = re.search(r'tagWindow: "(\w+)"', box)
            assert name, f"{path.name}: a SearchBox with no id"
            found[(path.name, name[1])] = tick[1] if tick else None
    assert found == _USES


def test_a_box_with_tags_is_read_through_its_query() -> None:
    for (file, name), tick in _USES.items():
        if tick is None:
            continue
        text = _text(file)
        box = next(b for b in _boxes(text) if f"id: {name}\n" in b)
        assert "onQueryChanged" in box, f"{file}: {name} does not follow the query"
        assert "onTextChanged" not in box, f"{file}: {name} follows only the typed text"
        # The typed text alone only where the box is filled or it is shown.
        if file not in ("DialogSearch.qml", "HelpSearchBar.qml"):
            assert f"{name}.text" not in text, f"{file}: {name}.text has no tags"


def test_no_window_matches_with_a_rule_of_its_own() -> None:
    for path in sorted(_QML.glob("*.qml")):
        text = path.read_text(encoding="utf-8")
        assert "filterText.trim().toLowerCase()" not in text, path.name


def test_search_shows_the_approved_bar() -> None:
    search = _text("DialogSearch.qml")
    # 105: the plain TextField turned bright white when clicked.
    assert "TextField {" not in search
    order = [
        'objectName: "searchListenButton"',
        'objectName: "searchBox"',
        'objectName: "searchMatchCase"',
        'objectName: "searchSuggestionsOn"',
        'objectName: "searchStatus"',
    ]
    places = [search.index(name) for name in order]
    assert places == sorted(places)


def test_search_row_menu_reads_the_fixes_before_rows_are_hidden() -> None:
    search = _text("DialogSearch.qml")
    menu = search[search.index('objectName: "searchRowMenu"') :][:2500]
    assert "onAboutToShow" not in menu
    assert "beforeShow: function() { fixes = _root.fixesOf(_root.current) }" in menu
    # The rows are declared actions (actionId); each one's own enabled rule reads
    # the fixes of the result it is run on, so Remove / Change target stay off
    # for a result with nothing to fix.
    assert 'actionId: "search.removeBinding"' in menu
    assert 'actionId: "search.changeTarget"' in menu
    assert ").remove," in search
    assert ").changeTarget," in search


def test_search_looks_again_when_it_becomes_active() -> None:
    search = _text("DialogSearch.qml")
    active = search[search.index("onActiveChanged:") :][:400]
    assert "_model.lookAgain()" in active
