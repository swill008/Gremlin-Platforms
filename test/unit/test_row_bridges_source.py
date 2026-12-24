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
no row calls, the plugins port held the pane check, `layout_pages.rs` made pane
models, the sinks relayed `actions_changed`, the OSC model kept its own Undo, the
restore wake was a `Box` and the Logical Device sink sent every role.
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
    # 05 S48: the Device Bindings `canDelete` now asks whether the control has a binding
    # in the shown mode (no longer the pane), so it stays, as the Keyboard model's does,
    # and, like it, is a read of the engine (no step).
    hardware = _read(_BRIDGES[1])
    assert re.search(
        r"#\[qinvokable\]\s+fn can_delete\(self: &HardwareLayoutModel, "
        r"parent_key: &QString\) -> bool;",
        hardware,
    )
    assert "self.read(|e| e.can_delete(&key))" in hardware



def test_the_base_declares_row_input_for_the_row_drop() -> None:
    """16 S146 (contract D 3.8): the base declares `rowInput(row)`, which RowLibraryDrop's
    Fits check reads (`tree.layout.rowInput(index)`), as a driver call like the other row
    calls; the page models inherit it. Fails on the base: no bridge had it, so the row drop
    refused every item."""
    base = _read(_BRIDGES[0])
    line = "fn row_input(self: Pin<&mut ControlLayoutModel>, row: i32) -> QString;"
    assert re.search(r"#\[qinvokable\]\s+" + re.escape(line), base), line
    assert "BaseCall::RowInput(i64::from(row))" in base
    for path in _BRIDGES[1:]:
        assert "row_input" not in _read(path), f"{path} declares row_input again"
    qt_base = _read(_UI + "src/binding_pages/qt_base.rs")
    assert 'Self::RowInput(_) => "rowInput"' in qt_base
    assert "e.row_input(r)" in qt_base
    drop = (_ROOT / "qml" / "RowLibraryDrop.qml").read_text(encoding="utf-8")
    assert "tree.layout.rowInput(row.index)" in drop

def test_the_base_wakes_a_page_restore_on_the_qt_thread() -> None:
    """16 S88, B1: an Undo or Redo of a page step writes the layout into the place's
    backend and sends its redraw notice; the driver listens with the base's wake (a
    `Wake`, `Arc<dyn Fn() + Send + Sync>`, so the notice clones it out and calls it with
    no lock held), which posts `BaseCall::RestoreQueued` to the Qt thread (never inside
    the profile's lock)."""
    base = _read(_BRIDGES[0])
    assert "impl cxx_qt::Threading for ControlLayoutModel {}" in base
    assert "driver.set_restore_wake(Some(Arc::new(move ||" in base
    assert "set_restore_wake(Some(Box::new(" not in base
    assert "thread.queue(" in base
    assert "BaseCall::RestoreQueued" in base


def test_the_logical_sink_forwards_the_changed_roles() -> None:
    """05 S142: the Logical Device model's sink passes a role-limited `dataChanged`
    to the base, as the base's own sink sends it, not one for every role (the
    trait's default)."""
    logical = _read(_BRIDGES[3])
    assert re.search(
        r"fn data_changed_roles\(&mut self, first: usize, last: usize, "
        r"roles: &\[i32\]\) \{\s+self\.base\.data_changed_roles\(first, last, roles\);",
        logical,
    )


def test_the_sinks_and_the_host_keep_only_the_notification() -> None:
    """16 S120: a page's edit is announced by its backend once the profile's lock is let
    go, so no sink relays `actions_changed`; `LayoutHost` keeps only `notify`, so the
    base sends no `mode_renamed` (a renamed mode reaches the page as its notice)."""
    for path in _BRIDGES:
        text = _read(path)
        for word in ("actions_changed", "mode_renamed"):
            assert not re.search(rf"\b{word}\b", text), f"{path} still names {word}"


def test_the_osc_page_undoes_through_the_base() -> None:
    """16 S88: the OSC page's Undo and Redo are the base's `undo` and `redo` (the one
    list, then the page's re-read); the OSC model declares none of its own."""
    osc = _read(_BRIDGES[4])
    for word in ("osc_undo", "osc_redo"):
        assert word not in osc, word
    assert not re.search(r"\bfn (undo|redo)\(", osc)
    base = _read(_BRIDGES[0])
    for name in ("undo", "redo"):
        line = rf"#\[qinvokable\]\s+fn {name}\(self: Pin<&mut ControlLayoutModel>\);"
        assert re.search(line, base), name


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
