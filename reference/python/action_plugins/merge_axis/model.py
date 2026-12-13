# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Merge Axis's editor (UI side; registered by gremlin.ui.action_models).

The editor model is Rust (`MergeAxisModel` in the Rust UI module; the rules are
in native/crates/ui/src/action_editors/axis_pair.rs and simple.rs). This is
the data's side: the operation list and what the axis pair editors share
(gremlin/ui/axis_pair_view.py)."""

from __future__ import annotations

from typing import cast

from PySide6 import QtCore

from action_plugins.merge_axis import MergeAxisData, MergeOperation
from gremlin.ui import axis_pair_view, rust_action_editors
from gremlin.ui.profile import (
    LabelValueSelectionModel,
    reuse_or_replace_selection_model,
)
from gremlin.ui.rust_action_editors import _address, _Record


def _operation_list(rec: _Record) -> int:
    """The list of all valid operation names, as words in alphabetical order;
    the values are the stored names. Reused while its entries stay the same."""
    operations = sorted(MergeOperation, key=MergeOperation.to_display)
    assert rec.qobject is not None
    current = reuse_or_replace_selection_model(
        cast("LabelValueSelectionModel | None", rec.extra.get("operations")),
        [MergeOperation.to_display(o) for o in operations],
        [MergeOperation.to_string(o) for o in operations],
        rec.qobject,
    )
    rec.extra["operations"] = current
    return _address(current)


def _simple_state(rec: _Record, fields: list[str]) -> dict:
    """The table's fields, the operation as the name profiles store (the table
    keeps `MergeOperation.to_string`, not the enum's own name)."""
    state = rust_action_editors._simple_state(rec, fields)
    data = rec.data
    assert isinstance(data, MergeAxisData)
    if "operation" in state["fields"]:
        state["fields"]["operation"] = MergeOperation.to_string(data.operation)
    return state


def _simple_write(
    rec: _Record, values: dict, in_place: list[str], set_again: bool = False
) -> None:
    """The table's changes into the data; the operation by its stored name."""
    rest = dict(values)
    operation = rest.pop("operation", None)
    rust_action_editors._simple_write(rec, rest, in_place, set_again)
    if operation is not None:
        assert isinstance(rec.data, MergeAxisData)
        rec.data.operation = MergeOperation.to_enum(operation)


def _qml_path(_rec: _Record) -> str:
    return (
        "file:///"
        + QtCore.QFile("core_plugins:merge_axis/MergeAxisAction.qml").fileName()
    )


rust_action_editors.register_tag(
    "merge-axis",
    {
        "qml_path": _qml_path,
        "ap_operation_list": _operation_list,
        "simple_state": _simple_state,
        "simple_write": _simple_write,
        **axis_pair_view.calls(MergeAxisData, ("axis_in1", "axis_in2")),
    },
)

model = rust_action_editors.RustModel("merge-axis", "MergeAxisModel")
