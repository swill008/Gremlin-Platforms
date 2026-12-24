# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The binding pages' Qt bridges (16 S149; 15 PLG-PANE-CHECK): source pins, no Qt.

A binding is edited in the Binding Flow Editor, so no page row holds a draft: the
bridges declare no pane call, property or signal, and the base
(`ControlLayoutModel`) declares the three row calls `editInFlow`, `insertKinds` and
`insertItem` that the four page models (Device Bindings, Keyboard, Logical Device,
OSC; each `#[base = ControlLayoutModel]`) inherit. The behaviour behind them is held
by the Rust tests of `binding_pages/control_layout`.

Each test fails on the old code: every bridge declared the pane calls, the base had
no row calls, the plugins port held the pane check and `layout_pages.rs` made pane
models.
"""

from __future__ import annotations

import pathlib
import re

_ROOT = pathlib.Path(__file__).resolve().parents[2]
_UI = "native/crates/ui/"

_BRIDGES = [
    _UI + "src/control_layout_model.rs",
    _UI + "src/hardware_layout_model.rs",
    _UI + "src/keyboard_layout_model.rs",
    _UI + "src/logical_layout_model.rs",
    _UI + "src/osc_layout_model.rs",
]
_PANE_WORDS = [
    "begin_pane",
    "begin_new_action",
    "pane_dirty",
    "commit_pane",
    "discard_pane",
    "end_pane",
    "pane_model",
    "pane_lost",
    "pane_key",
    "pane_changed",
    "make_pane_model",
    "drop_pane_model",
    "layout_pane",
    "apply_edit",
    "delete_action",
    "register_page_edit",
]


def _read(relative: str) -> str:
    return (_ROOT / relative).read_text(encoding="utf-8")


def test_no_bridge_declares_a_pane_call() -> None:
    """S149: no bridge names a pane call, property, signal or sink method."""
    for path in _BRIDGES:
        text = _read(path)
        for word in _PANE_WORDS:
            assert not re.search(rf"\b{word}\b", text), f"{path} still names {word}"


def test_the_base_declares_the_three_row_calls() -> None:
    """S149: `ControlLayoutModel` declares the three invokables with 3.16's types
    (a receiver of `Pin<&mut ..>`, as `key_at`, since a driver call needs it), and the
    page models, which inherit them, do not declare them again."""
    base = _read(_BRIDGES[0])
    for line in (
        "fn edit_in_flow(self: Pin<&mut ControlLayoutModel>, row: i32) -> QString;",
        "fn insert_kinds(self: Pin<&mut ControlLayoutModel>, row: i32) -> QString;",
        "fn insert_item(self: Pin<&mut ControlLayoutModel>, row: i32, "
        "tag: &QString) -> QString;",
    ):
        assert re.search(r"#\[qinvokable\]\s+" + re.escape(line), base), line
    for call in (
        "EditInFlow(i64::from(row))",
        "InsertKinds(i64::from(row))",
        "InsertItem(i64::from(row)",
    ):
        assert f"BaseCall::{call}" in base, call
    for path in _BRIDGES[1:]:
        text = _read(path)
        for name in ("edit_in_flow", "insert_kinds", "insert_item"):
            assert name not in text, f"{path} declares {name} again"
    for path in _BRIDGES[1:]:
        assert "#[base = ControlLayoutModel]" in _read(path), path
    # The Device Bindings `canDelete` only asked the pane; the Keyboard model's stays.
    assert not re.search(r"\bcan_delete\b", _read(_BRIDGES[1]))


def test_the_base_wakes_a_page_restore_on_the_qt_thread() -> None:
    """D3: the model's Undo list only queues a page restore; the base's wake posts
    `BaseCall::RestoreQueued` to the Qt thread (never inside the model's lock)."""
    base = _read(_BRIDGES[0])
    assert "impl cxx_qt::Threading for ControlLayoutModel {}" in base
    assert "set_restore_wake(" in base
    assert "thread.queue(" in base
    assert "BaseCall::RestoreQueued" in base


def test_the_plugins_port_has_no_pane_check() -> None:
    """15 PLG-PANE-CHECK: the check reads the Binding Flow Editor's drafts (API's
    `settings_have_edits`), so the port holds no pane check and the base installs
    none."""
    port = _read(_UI + "src/plugins_port.rs")
    for word in ("PaneCheck", "PANE_CHECK", "install_pane_check", "pane_has_changes"):
        assert word not in port, word
    base = _read(_BRIDGES[0])
    assert "plugins_port::" not in base
    assert "any_pane_has_edits" not in base
    assert "register_live" not in base


def test_layout_pages_makes_no_pane_models() -> None:
    """S149: the makers build backends only; the C++ helper and its header lost the pane
    pointer function."""
    pages = _read(_UI + "src/layout_pages.rs")
    assert "QtPaneModels" not in pages
    assert "PaneModels" not in pages
    for path in (
        _UI + "src/binding_pages.cpp",
        _UI + "include/gremlin_ui_binding_pages.h",
    ):
        assert "gremlin_ui_layout_pane" not in _read(path), path
