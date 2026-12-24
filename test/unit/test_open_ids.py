# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""13 S143: every page and editor of the main window has an open id.

The ids live in qml/open_ids.js, beside the one command list (main_commands.js),
and reach the control API through their own two Backend calls (`open_id_list`,
`run_open_id`; gap FT-OPENIDS-RUN), never through the menu command list.
These read the QML and Rust source (the windows need the built program to run).
Each check fails on the code before the change: there was no open_ids.js, no page
had an open id and `window.open` took menu commands only; then the open ids rode
in the command list as `open-id:` rows, so `command.run` on one answered
`ran: false` instead of `not_found`.
"""

from __future__ import annotations

import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parents[2]
QML = ROOT / "qml"
NATIVE = ROOT / "native" / "crates"
RUST_WINDOW_CALLS = NATIVE / "app" / "src" / "shell" / "window_calls.rs"
RUST_CTL_CALLS = NATIVE / "app" / "src" / "shell" / "ctl_calls.rs"
RUST_BACKEND_MODEL = NATIVE / "ui" / "src" / "backend_model.rs"
RUST_OPEN_IDS = NATIVE / "ui" / "src" / "main_window" / "backend" / "open_ids.rs"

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
    # 16 S150, 13 S166: the tree editor's open id goes with the pane.
    assert "editor.bindingAction" not in by_id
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
    # Only the control API's own open id bridge hands them over (list and run).
    assert 'import "open_ids.js" as OpenIds' in main
    assert "OpenIds.list()" in main
    assert "OpenIds.run(" in main
    assert main.count("OpenIds.") == 2
    start, end = main.index("function _apiOpenIdList"), main.index("function enterTray")
    assert "shortcutCommands" not in main[start:end]


def _function(source: str, name: str) -> str:
    """The body of the QML function `name`, up to the next function."""
    start = source.index(f"function {name}(")
    end = source.index("function ", start + 1)
    return source[start:end]


def test_the_command_list_never_carries_the_open_ids() -> None:
    # Fails on the old code: _apiCommandList ended `.concat(OpenIds.rows())` and
    # _apiRunCommand ran an "open-id:" id, so command.run on a page answered
    # ran: false.
    main = _text("Main.qml")
    for name in ("_apiCommandList", "_apiRunCommand"):
        assert "OpenIds" not in _function(main, name), name
    for path in (
        QML / "open_ids.js",
        QML / "Main.qml",
        RUST_WINDOW_CALLS,
        RUST_CTL_CALLS,
    ):
        assert "open-id:" not in path.read_text(encoding="utf-8"), path.name


def test_the_open_ids_have_their_own_two_backend_calls() -> None:
    # Fails on the old code: no setOpenIdBridge, open_id_list or run_open_id.
    main = _text("Main.qml")
    assert "backend.setOpenIdBridge(_apiOpenIdList, _apiOpenIdRun)" in main
    assert "OpenIds.list()" in _function(main, "_apiOpenIdList")
    assert "OpenIds.run(JSON.parse(" in _function(main, "_apiOpenIdRun")
    # open_ids.js lists {id, kind, args}: the keys the Backend's rules read.
    listed = _function(_text("open_ids.js"), "list")
    assert "{ id: e.id, kind: e.kind, args: e.args.slice() }" in listed
    rules = RUST_OPEN_IDS.read_text(encoding="utf-8")
    for key in ('"id"', '"kind"', '"args"'):
        assert f".get({key})" in rules, key
    model = RUST_BACKEND_MODEL.read_text(encoding="utf-8")
    assert "fn set_open_id_bridge(self: &Backend" in model
    for call in ("open_id_list", "run_open_id"):
        assert f'"{call}" => Some("Backend.{call}")' in model, call
    # window.open and commands read the open ids from their own call.
    window_calls = RUST_WINDOW_CALLS.read_text(encoding="utf-8")
    assert 'self.ask("open_id_list"' in window_calls
    assert 'self.ask("run_open_id"' in window_calls
    assert 'backend_call(p, "open_id_list"' in RUST_CTL_CALLS.read_text(
        encoding="utf-8"
    )


def test_the_flow_editor_opens_by_its_tools_id_not_the_pane_id() -> None:
    """13 S162, 16 S54, S141, S143, S150: the Binding Flow Editor is the main
    window's tools.bindingFlowEditor command (Tools > Mapping, beside the Device
    Mapping Editor, which is a tools.* window id too), opened by `window.open`
    like the other tools windows; the pane's `editor.bindingAction` open id and
    its helper functions are gone. Fails today: no such command, and
    open_ids.js still declares and runs the pane."""
    commands = _text("main_commands.js")
    ids = _text("open_ids.js")
    entry = re.search(
        r'\{\s*id:\s*"tools\.bindingFlowEditor",\s*text:\s*"([^"]*)",\s*'
        r'group:\s*"([^"]*)",\s*window:\s*true',
        commands,
    )
    assert entry, "tools.bindingFlowEditor is not a window command"
    assert entry.group(1) == "Binding Flow Editor"  # no "..." (16 S143)
    assert entry.group(2) == "Tools \u203a Mapping"
    # It follows Device Mapping Editor and comes before Auto Mapping Tool.
    order = [
        commands.index(f'id: "{i}"')
        for i in (
            "tools.deviceMappingEditor",
            "tools.bindingFlowEditor",
            "tools.actionLibrary",
            "tools.autoMappingTool",
        )
    ]
    assert order == sorted(order)
    # The pane's open id and its functions are gone (SHELL deletes them).
    for gone in ("editor.bindingAction", "_openBindingAction", "_bindingActionShows"):
        assert gone not in ids, gone
    # Stage 2 adds the Action Library right after it, text without "..." (16 S143; 01 S258;
    # 13 S162). Fails on the base: there is no such command.
    library = re.search(
        r'\{\s*id:\s*"tools\.actionLibrary",\s*text:\s*"([^"]*)",\s*'
        r'group:\s*"([^"]*)",\s*window:\s*true',
        commands,
    )
    assert library, "tools.actionLibrary is not a window command"
    assert library.group(1) == "Action Library"
    assert library.group(2) == "Tools \u203a Mapping"
    # The one window opens through MainWindows.qml (16 S54: one window).
    windows = _text("MainWindows.qml")
    assert "function openBindingFlowEditor(" in windows
