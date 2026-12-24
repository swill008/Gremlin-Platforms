# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The Trace tab's rows (01 S146, S219; 13 S124): each row declares its key, its
name and its tip in the Rust list (`trace_window/tree.rs`), every kind is selected
through its own setter (`TraceView::tick_row`), and the QML passes the row's key on a
click and finds a named row only through the shared lookup (`qml/row_lookup.js`).
Reads the sources; the rows' look is checked by test/parity_ui/test_trace_tab.py."""

from __future__ import annotations

import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parents[2]
QML = ROOT / "qml"
UI = ROOT / "native" / "crates" / "ui" / "src"


def _text(path: pathlib.Path) -> str:
    return path.read_text(encoding="utf-8")


def _tree() -> str:
    return _text(UI / "trace_window" / "tree.rs")


def test_the_rows_have_their_tips() -> None:
    src = _tree()
    assert "What the program's memory does at each window, page and tray change" in src
    assert "Qt's own memory and speed lines, written to qt.log" in src
    assert "How long windows, maps and files take to open" in src
    assert "How fast your sticks' inputs are handled" in src
    # The list shows the tip it is given, and the whole name when it is cut.
    lst = _text(QML / "LiveLogTraceList.qml")
    assert "required property string tip" in lst
    assert "_row.tip.length > 0 ? _row.tip" in lst
    assert "_name.truncated ? _row.rowText" in lst


def test_the_qt_categories_tip_says_when_qt_logging_rules_overrides_the_ticks() -> None:
    src = _tree()
    assert (
        "QT_LOGGING_RULES is set outside the program and overrides these "
        "selections" in src
    )
    assert "env.qt_rules_outside()" in src


def test_each_row_kind_ticks_through_its_own_view_call() -> None:
    src = _text(UI / "trace_window.rs")
    body = src[src.index("pub fn tick_row(") :]
    body = body[: body.index("\n    }\n")]
    for kind, call in (
        ("device", "self.set_device(device, on)"),
        ("oos", "self.set_out_of_step(device, on)"),
        ("control", "self.set_tick(device, part, row.index, on)"),
        ("memory", "self.set_memory_all(on)"),
        ("memory-part", "self.set_memory(part, on)"),
        ("qt-categories", "self.set_qt_categories_all(on)"),
        ("qt-category", "self.set_qt_category(part, on)"),
        ("trace-row", "self.set_row(part, on)"),
    ):
        assert f'"{kind}" => {call}' in body, kind


def test_a_qt_category_has_its_own_action_name() -> None:
    """The Memory part and the Memory row would both be "Memory" to
    liveLog.trace.select."""
    src = _tree()
    assert 'if part_kind == "qt-category"' in src
    assert 'row.name = format!("{text} / {}", row.text);' in src


def test_a_sticks_rows_carry_its_name_and_key() -> None:
    """T7: every Out-of-step row had one name, so a click found the first stick's."""
    src = _tree()
    assert 'oos.key = format!("oos:{}", dev.uid);' in src
    assert 'oos.name = format!("{} / {oos_text}", dev.name);' in src
    assert 'row.name = format!("{} / {text}", dev.name);' in src


def test_a_click_passes_the_rows_key_never_its_shown_name() -> None:
    lst = _text(QML / "LiveLogTraceList.qml")
    clicks = re.findall(
        r'runAction\("liveLog\.trace\.(?:select|toggleOpen)",\s*\{row: ([^,}]+)', lst
    )
    assert clicks, "the list's clicks"
    assert set(clicks) == {"_row.rowKey"}, clicks


def _click_selects(check: int, unplugged: bool) -> bool:
    """Evaluates the list's `clickSelects` (what a click on a row's checkbox
    asks) for one row, from the QML's own expression."""
    lst = _text(QML / "LiveLogTraceList.qml")
    # The first line's rest and the lines that go on with `||` or `&&`.
    found = re.search(
        r"readonly property bool clickSelects:(.*(?:\r?\n\s*(?:\|\||&&).*)*)", lst
    )
    assert found, "the list declares what a click asks"
    expression = " ".join(found.group(1).split())
    for qml, python in (
        ("!==", " != "),
        ("===", " == "),
        ("&&", " and "),
        ("||", " or "),
    ):
        expression = expression.replace(qml, python)
    expression = re.sub(r"!(?!=)", " not ", expression)
    names = {"check": check, "unplugged": unplugged}
    return bool(eval(expression, {"__builtins__": {}}, names))


def test_the_first_click_on_a_partly_selected_unplugged_device_clears_it() -> None:
    """After-checkpoint question 13 a: a device that isn't plugged in can't be
    traced and its note asks you to clear its checkboxes, so the first click on
    it partly selected clears it; a partly selected plugged-in row is still
    selected all. Fails on the old code: the click sent
    `checked: _row.check !== 2`, so the first click selected all and only the
    second cleared."""
    lst = _text(QML / "LiveLogTraceList.qml")
    assert "checked: _row.clickSelects}" in lst
    assert "checked: _row.check !== 2" not in lst
    assert _click_selects(1, unplugged=True) is False
    assert _click_selects(1, unplugged=False) is True
    for unplugged in (False, True):
        assert _click_selects(0, unplugged) is True
        assert _click_selects(2, unplugged) is False


def test_the_trace_tab_finds_rows_only_through_the_shared_lookup() -> None:
    trace = _text(QML / "LiveLogTrace.qml")
    assert 'import "row_lookup.js" as RowLookup' in trace
    assert "RowLookup.find(_rows(), row, _key, _name)" in trace
    for own in ("itemAtIndex", "_treeRow", "toLowerCase()"):
        assert own not in trace, own


def test_the_select_action_says_select_and_clear() -> None:
    """13 S160 (CA-4): the about text of `liveLog.trace.select`'s `checked` argument says
    select and clear, never "follow" (a word the glossary does not give for a control)."""
    src = _text(QML / "DialogLiveLog.qml")
    start = src.index('id: "liveLog.trace.select"')
    arg = src.index('name: "checked"', start)
    about = re.search(r'about: "([^"]*)"', src[arg:]).group(1)
    assert "select" in about and "clear" in about, about
    assert "follow" not in about, about
