# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""13 S143: every page and editor of the main window has an open id.

The ids live in qml/open_ids.js, beside the one command list (main_commands.js).
These read the QML source (the windows need the built program to run). Each check
fails on the code before the change: there was no open_ids.js, no page had an open
id and `window.open` took menu commands only.
"""

from __future__ import annotations

import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parents[2]
QML = ROOT / "qml"
RUST_WINDOW_CALLS = (
    ROOT / "native" / "crates" / "app" / "src" / "shell" / "window_calls.rs"
)

_ENTRY = re.compile(
    r'\{\s*id:\s*"(?P<id>[\w.]+)",\s*kind:\s*"(?P<kind>page|editor)",'
    r'\s*file:\s*"(?P<file>[\w.]*)",'
    r"\s*args:\s*\[(?P<args>[^\]]*)\]"
)


def _text(name: str) -> str:
    return (QML / name).read_text(encoding="utf-8")


def declared(source: str) -> list[dict[str, object]]:
    """The open id entries declared in open_ids.js text."""
    return [
        {
            "id": m["id"],
            "kind": m["kind"],
            "file": m["file"],
            "args": re.findall(r'"([^"]+)"', m["args"]),
        }
        for m in _ENTRY.finditer(source)
    ]


def page_files(host: str) -> set[str]:
    """The page files MainPageHost.qml loads (source: "X.qml" or sourceComponent)."""
    files = set(re.findall(r'\bsource:\s*"(\w+\.qml)"', host))
    names = re.findall(r"\bsourceComponent:\s*(\w+)\s*\{", host)
    files |= {f"{name}.qml" for name in names}
    return files


def pages_without_open_id(host: str, ids: str) -> list[str]:
    covered = {e["file"] for e in declared(ids) if e["kind"] == "page"}
    return sorted(page_files(host) - covered)


def test_every_page_has_an_open_id() -> None:
    host = _text("MainPageHost.qml")
    assert len(page_files(host)) >= 6, "the page loaders were not found"
    assert pages_without_open_id(host, _text("open_ids.js")) == []


def test_the_guard_fails_on_a_page_with_no_open_id() -> None:
    host = _text("MainPageHost.qml")
    ids = _text("open_ids.js")
    without_keyboard = ids.replace('file: "KeyboardPage.qml"', 'file: ""')
    assert pages_without_open_id(host, without_keyboard) == ["KeyboardPage.qml"]
    # A new page loader with no entry is found too.
    with_new = host.replace(
        'source: "OscPage.qml"', 'source: "OscPage.qml"\n source: "NewPage.qml"'
    )
    assert pages_without_open_id(with_new, ids) == ["NewPage.qml"]


def test_the_ids_are_unique_and_the_editors_are_declared() -> None:
    entries = declared(_text("open_ids.js"))
    ids = [e["id"] for e in entries]
    assert len(ids) == len(set(ids))
    assert all(str(e["id"]).startswith(f"{e['kind']}.") for e in entries)
    by_id = {e["id"]: e for e in entries}
    assert by_id["editor.bindingAction"]["args"] == ["device", "binding"]
    assert by_id["editor.sensitivity"]["args"] == ["device"]
    assert by_id["page.keyboard"]["args"] == []
    assert by_id["page.deviceBindings"]["args"] == ["device"]
    # Every declared entry has the open and shows functions it is run with.
    source = _text("open_ids.js")
    assert source.count("open: function") == len(entries)
    assert source.count("shows: function") == len(entries)


def test_the_menu_shortcuts_and_palette_never_read_the_open_ids() -> None:
    for name in ("main_commands.js", "MainMenuBar.qml", "MainToolbar.qml"):
        text = _text(name)
        assert "OpenIds" not in text and "open_ids" not in text, name
    main = _text("Main.qml")
    # Only the control API's bridge hands them over, in the list and in the run.
    assert 'import "open_ids.js" as OpenIds' in main
    assert ".concat(OpenIds.rows())" in main
    assert "OpenIds.run(" in main
    assert main.count("OpenIds.") == 5
    start, end = main.index("_apiCommandList"), main.index("_apiRunCommand")
    assert "shortcutCommands" not in main[start:end]


def test_the_group_is_the_one_the_rust_side_reads() -> None:
    group = re.search(r'var OPEN_GROUP = "([^"]+)"', _text("open_ids.js"))
    rust = RUST_WINDOW_CALLS.read_text(encoding="utf-8")
    const = re.search(r'pub\(crate\) const OPEN_GROUP: &str = "([^"]+)"', rust)
    assert group and const and group[1] == const[1]
