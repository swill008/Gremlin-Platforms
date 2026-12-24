# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Binding Flow Editor's names are written the same everywhere (16 S56, RB7,
RB8; D-TOUR-2026-12-23 T21).

1. No type is named bare `Connection` (RB7). A connection of the flow is a
   `BoxConnection` (one place, `core/flow`); a bare `Connection` is the operating
   system's pipe (`os_win/src/pipe.rs`) and the program bus's peer
   (`app/src/program_bus.rs`), the only two allowed, each by path. No QML file or
   component is named `Connection` (Qt's own `Connections {}` is another word).
2. No on-screen text, message, tooltip or Help line says "Flow window" (16 S56):
   the window is the Binding Flow Editor. Scanned: qml/ (with qml/help/), theme/,
   plugins/ (QML, JS, JSON) and the string literals of the Rust sources. NOT
   claude/: the spec, the glossary and page 16's proposals quote the phrase to
   forbid it. A "(was: ...)" history part may name it. The Help test
   test_help_binding_flow.py asserts the absence in the built Help book.
3. No "tick" in the words a person reads in the new flow code (RB8): the profile
   is running, there is no tick of the program. Only the files stage 1 adds are
   scanned (the globs below, so a new file is covered without editing this test:
   Rust, QML and the lowercase qml/flow_*.js files), and only the words on screen
   (RB8 "Words on screen: no tick"): the string literals of QML, JS and Rust and
   the text of JSON. NOT identifiers and NOT comments: a Timer's `tick()`
   callback and a ruler's `ticks` property are code names, and a comment about a
   poll's tick ("at the last tick") is not shown to anyone; they pass. A tick next to
   timer, clock, heartbeat, interval or per second is a real timer tick and stays.
   test_checkbox_words.py scans the text
   people read in the whole tree.

Each scan is also run on planted text (it finds the bad line and leaves the good
one), so a scan that goes blind fails here. No Qt is needed.
"""

from __future__ import annotations

import re
from pathlib import Path

import pytest

from test.unit import source_scan as scan

# --- 1. bare Connection ---------------------------------------------------------

BARE_CONNECTION_TYPE = re.compile(r"\b(?:struct|enum|union|type|trait)\s+Connection\b")
BARE_CONNECTION_QML = re.compile(r"\bConnection\s*\{")
# The OS pipe and the program bus's peer (RB7 names both); nothing else.
BARE_CONNECTION_ALLOWED = (
    "native/crates/os_win/src/pipe.rs",
    "native/crates/app/src/program_bus.rs",
)


def _bare_connection_rust(path: str, text: str) -> list[int]:
    if path in BARE_CONNECTION_ALLOWED:
        return []
    masked = scan.mask_comments(text, "rust")
    return [
        scan.line_of(masked, m.start()) for m in BARE_CONNECTION_TYPE.finditer(masked)
    ]


def test_no_type_is_named_bare_connection() -> None:
    # Fails on a tree where a new type is named `Connection`; the two allowed
    # paths are the only ones the tree holds today.
    found = []
    for path in scan.files("native/crates", ".rs"):
        found += [
            f"{scan.rel(path)}:{n}"
            for n in _bare_connection_rust(scan.rel(path), scan.read(path))
        ]
    for path in (
        scan.files("qml", ".qml", ".js")
        + scan.files("theme", ".qml", ".js")
        + scan.files("plugins", ".qml", ".js")
    ):
        if path.stem == "Connection" and path.suffix == ".qml":
            found.append(f"{scan.rel(path)}: a file named Connection.qml")
        masked = scan.mask_comments(scan.read(path), "js")
        found += [
            f"{scan.rel(path)}:{scan.line_of(masked, m.start())}: Connection {{"
            for m in BARE_CONNECTION_QML.finditer(masked)
        ]
    assert not found, (
        "a type is named bare Connection (RB7: BoxConnection):\n" + "\n".join(found)
    )


def test_the_two_allowed_bare_connections_still_exist_where_named() -> None:
    # If one is renamed, the allowance goes with it (no stale exception).
    for name in BARE_CONNECTION_ALLOWED:
        path = scan.ROOT / name
        assert path.exists(), name
        masked = scan.mask_comments(scan.read(path), "rust")
        assert BARE_CONNECTION_TYPE.search(masked), (
            f"{name} no longer defines Connection: drop it from the list"
        )


@pytest.mark.parametrize(
    "planted",
    [
        "pub struct Connection {",
        "struct Connection;",
        "pub enum Connection {",
        "pub(crate) type Connection = u32;",
        "pub trait Connection {",
    ],
)
def test_a_planted_bare_connection_is_found(planted: str) -> None:
    assert _bare_connection_rust("native/crates/core/src/flow.rs", planted)


@pytest.mark.parametrize(
    "fine",
    [
        "pub struct BoxConnection {",
        "pub struct ConnectionId(u32);",
        "// pub struct Connection {",
        "/// struct Connection",
        "let c: Connection = x;",
        "pub struct FlowConnection {",
    ],
)
def test_a_look_alike_is_not_a_bare_connection(fine: str) -> None:
    assert not _bare_connection_rust("native/crates/core/src/flow.rs", fine)


def test_a_bare_connection_in_an_allowed_file_is_not_a_hit() -> None:
    assert not _bare_connection_rust(
        BARE_CONNECTION_ALLOWED[0], "pub struct Connection {"
    )


def test_planted_qml_connection_component() -> None:
    assert BARE_CONNECTION_QML.search("    Connection {\n")
    assert not BARE_CONNECTION_QML.search("    Connections {\n")
    assert not BARE_CONNECTION_QML.search("    FlowConnection {\n")
    assert not BARE_CONNECTION_QML.search("    BoxConnection {\n")


# --- 2. "Flow window" --------------------------------------------------------------

FLOW_WINDOW = re.compile(r"\bflow\s+window\b", re.IGNORECASE)
# Named exceptions: file path -> why. None today; the Help test asserts the absence
# and lives in a Python file, which is not scanned.
FLOW_WINDOW_ALLOWED: dict[str, str] = {}


def _flow_window_in_text(text: str) -> list[int]:
    out = []
    for m in FLOW_WINDOW.finditer(text):
        start = text.rfind("\n", 0, m.start()) + 1
        end = text.find("\n", m.end())
        if "(was:" not in text[start : end if end >= 0 else len(text)]:
            out.append(scan.line_of(text, m.start()))
    return out


def _flow_window_in_rust(text: str) -> list[int]:
    return [
        n
        for n, body in scan.string_literals(text, "rust")
        if FLOW_WINDOW.search(body) and "(was:" not in body
    ]


def test_nothing_says_flow_window() -> None:
    # Fails on a tree where a screen, message, tooltip or Help line says it.
    found = []
    for folder in ("qml", "theme", "plugins"):
        for path in scan.files(folder, ".qml", ".js", ".json"):
            if scan.rel(path) in FLOW_WINDOW_ALLOWED:
                continue
            found += [
                f"{scan.rel(path)}:{n}" for n in _flow_window_in_text(scan.read(path))
            ]
    for path in scan.files("native/crates", ".rs"):
        if scan.rel(path) in FLOW_WINDOW_ALLOWED:
            continue
        found += [
            f"{scan.rel(path)}:{n}" for n in _flow_window_in_rust(scan.read(path))
        ]
    assert not found, (
        '"Flow window" is not the name (16 S56: Binding Flow Editor):\n'
        + "\n".join(found)
    )


def test_a_planted_flow_window_is_found_and_the_real_name_is_not() -> None:
    assert _flow_window_in_text('text: qsTr("Open the Flow window")')
    assert _flow_window_in_text("// the flow  window opens")
    assert not _flow_window_in_text('text: qsTr("Open the Binding Flow Editor")')
    assert not _flow_window_in_text("workflow windows")
    assert not _flow_window_in_text('"Flow window" (was: the old name)')
    assert _flow_window_in_rust('let s = "Close the Flow window";')
    assert not _flow_window_in_rust('let s = "Close the Binding Flow Editor";')
    # Rust comments are not on-screen text.
    assert not _flow_window_in_rust("// the Flow window\nlet s = 1;")


# --- 3. "tick" in the new flow code ------------------------------------------------

TICK = re.compile(
    r"\b(?:un)?tick(?:s|ed|ing)?\b|\btick[ -]?(?:box(?:es)?|list)s?\b", re.IGNORECASE
)
TIMER_WORDS = re.compile(
    r"\b(?:timers?|clocks?|intervals?|heartbeat)\b|per second",
    re.IGNORECASE,
)
# The files stage 1 adds, by glob (a new file is covered without editing the test).
NEW_CODE = (
    "native/crates/core/src/flow",
    "native/crates/ui/src/flow_editor",
    "native/crates/ui/src/convert_window",
    "native/crates/app/src/flow_editor_host",
    "native/crates/app/src/convert",
    "native/crates/app/tests/window_audit_flow",
    "native/crates/core/src/profile_model/flow_edit",
    "native/crates/core/src/profile_model/tests_flow_edit",
    "native/crates/ui/src/backends/flow_editor",
    "native/crates/ui/src/binding_pages/control_layout/flow_calls",
    "qml/Flow",
    "qml/flow_",
    "qml/MainConvert",
    "qml/ConvertFiles",
    "qml/WindowBindingFlowEditor",
    "test/qml/gremlin_style/tst_flow",
)
NEW_SUFFIXES = (".rs", ".qml", ".js", ".json")


def _new_code_files() -> list:
    found = []
    for prefix in NEW_CODE:
        folder, _, stem = prefix.rpartition("/")
        base = scan.ROOT / folder
        if not base.is_dir():
            continue
        for entry in sorted(base.iterdir()):
            if not entry.name.startswith(stem):
                continue
            if entry.is_dir():
                found += scan.files(scan.rel(entry), *NEW_SUFFIXES)
            elif entry.suffix in NEW_SUFFIXES:
                found.append(entry)
    return sorted(set(found))


def _ticks(text: str, language: str = "js") -> list[int]:
    """Lines of the words on screen that say tick: the string literals only (RB8).
    Code and comments are not read; JSON is read whole."""
    if language == "data":
        parts = list(enumerate(text.splitlines(), 1))
    else:
        parts = []
        for n, body in scan.string_literals(text, language):
            parts += [(n + i, line) for i, line in enumerate(body.split("\n"))]
    return [
        n for n, line in parts if TICK.search(line) and not TIMER_WORDS.search(line)
    ]


def _language(path: Path) -> str:
    return {".rs": "rust", ".json": "data"}.get(path.suffix, "js")


def test_no_tick_in_the_flow_code() -> None:
    # Fails on a tree where a new flow file says "tick" in a string or comment
    # for a checkbox or the program.
    found = []
    for path in _new_code_files():
        found += [
            f"{scan.rel(path)}:{n}" for n in _ticks(scan.read(path), _language(path))
        ]
    assert not found, (
        'RB8: no "tick" in the new flow code (select / clear):\n' + "\n".join(found)
    )


def test_the_new_code_globs_find_the_flow_files() -> None:
    # A scan over no files passes for the wrong reason.
    names = [scan.rel(p) for p in _new_code_files()]
    assert any(n.startswith("native/crates/core/src/flow") for n in names), names[:5]


def test_the_new_code_globs_cover_the_lowercase_flow_js_files() -> None:
    assert "qml/flow_" in NEW_CODE
    assert any(
        prefix.startswith("qml/") and prefix.endswith("_") for prefix in NEW_CODE
    )


def test_a_planted_tick_is_found_and_a_timer_tick_is_not() -> None:
    # Words a person reads: string literals (and JSON text).
    assert _ticks('text: qsTr("Create ticks")')
    assert _ticks("let s = 'untick the box';")
    assert _ticks('let s = "a ticked item";', "rust")
    assert _ticks('"the tick list"', "data")
    assert not _ticks('qsTr("a timer tick")')
    assert not _ticks('"one tick per second"')
    assert not _ticks("// the heartbeat ticks")
    assert not _ticks('"a stick, a ticket, a ticker"')
    assert not _ticks('qsTr("select the checkbox")')


def test_a_tick_in_a_comment_is_not_a_word_on_screen() -> None:
    # RB8 is "Words on screen: no tick": a comment about a poll's tick passes.
    assert not _ticks("// One tick: read the poll")
    assert not _ticks("// at the last tick")
    assert not _ticks("/* the tick list */", "rust")
    assert not _ticks("/// untick the box\nfn f() {}", "rust")
    assert not _ticks("// flow_find.js: tick the rows")
    # A comment beside a string: the string is still read.
    assert _ticks('// at the last tick\nlet s = "Create ticks";') == [2]


def test_a_tick_in_code_is_not_a_word_a_person_reads() -> None:
    # A Timer's callback and a ruler's property are identifiers, even with no
    # timer word on their line.
    assert not _ticks("function tick() {\n    Find.tick(a)\n}")
    assert not _ticks("onTriggered: _live.tick()")
    assert not _ticks("readonly property var ticks: marks")
    assert not _ticks("let ticks = 3; fn tick() {}", "rust")
    # Only the identifier is spared: the same line's string is still read.
    assert _ticks('Text { text: "Create ticks"; property var ticks: 1 }')
