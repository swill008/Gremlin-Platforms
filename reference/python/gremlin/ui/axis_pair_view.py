# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The data side of what the Merge Axis and Dual Axis Deadzone editors share
(05 RB14): their Rust editors (native/crates/ui/src/action_editors/axis_pair.rs,
action_editor_models/group_b.rs) ask for the two axes and the QML views of
them, the instance pick list, "+" and switching instances through the
functions `calls` makes. The run-time half is action_plugins/axis_pair.py.

An input id that is not a number (a Logical Device input's UUID) crosses to
Rust as a number the module hands out (`_token`): Rust only compares them."""

from __future__ import annotations

import uuid
from collections.abc import Callable
from typing import TYPE_CHECKING, Any, cast

import shiboken6
from PySide6 import QtCore

from action_plugins.axis_pair import AxisRef, next_label
from gremlin import util
from gremlin.types import InputType
from gremlin.ui import input_identifier
from gremlin.ui.profile import (
    LabelValueSelectionModel,
    reuse_or_replace_selection_model,
)
from gremlin.ui.rust_action_editors import _address

if TYPE_CHECKING:
    from gremlin.base_classes import AbstractActionData
    from gremlin.ui.rust_action_editors import _Record

_TOKEN_BASE = 1 << 60
_tokens: list[Any] = []


def _token(input_id: Any) -> int | None:  # noqa: ANN401
    """The number Rust compares for an input id."""
    if input_id is None or (isinstance(input_id, int) and 0 <= input_id < _TOKEN_BASE):
        return input_id
    if input_id not in _tokens:
        _tokens.append(input_id)
    return _TOKEN_BASE + _tokens.index(input_id)


def _untoken(number: int | None) -> Any:  # noqa: ANN401
    if number is not None and number >= _TOKEN_BASE:
        return _tokens[number - _TOKEN_BASE]
    return number


def _wire(fields: input_identifier.Fields) -> list:
    guid, kind, number = fields
    return [
        None if guid is None else str(guid),
        None if kind is None else kind.name,
        _token(number),
    ]


def _ref(wire: list) -> AxisRef:
    guid, kind, number = wire
    return AxisRef(
        None if guid is None else uuid.UUID(guid),
        None if kind is None else InputType[kind],
        cast(Any, _untoken(number)),
    )


def _view(rec: _Record, idx: int) -> Any:  # noqa: ANN401
    """The one QML-side identifier per editor axis, kept up to date (a new
    QObject on every read would pile up)."""
    views = cast(dict, rec.extra.setdefault("views", {}))
    if idx not in views:
        views[idx] = input_identifier.make(parent=rec.qobject)
    return views[idx]


def init(rec: _Record) -> None:
    """Made with the editor, as the Python model made them."""
    _view(rec, 1)
    _view(rec, 2)


def calls(data_cls: type, axes: tuple[str, str]) -> dict[str, Callable[..., Any]]:
    """The backend functions of an axis pair editor for its data class and the
    data's two axis attribute names."""

    def state(rec: _Record) -> dict:
        data = rec.data
        return {
            "axes": [_wire(input_identifier.fields(getattr(data, n))) for n in axes],
            "views": [_wire(input_identifier.fields(_view(rec, i))) for i in (1, 2)],
        }

    def view_write(rec: _Record, idx: int, wire: list) -> None:
        ref = _ref(wire)
        guid, kind, number = ref.device_guid, ref.input_type, ref.input_id
        input_identifier.set_fields(_view(rec, idx), guid, kind, number)

    def view_address(rec: _Record, idx: int) -> int:
        return _address(_view(rec, idx))

    def axis_of(_rec: _Record, address: int) -> list:
        obj = shiboken6.wrapInstance(address, QtCore.QObject) if address else None
        return _wire(input_identifier.fields(obj))

    def axis_write(rec: _Record, idx: int, wire: list) -> None:
        # A copy: the page's current input changes after this.
        setattr(rec.data, axes[idx - 1], _ref(wire))

    def switch_facts(rec: _Record, uuid_str: str) -> dict:
        data = rec.data
        if util.parse_id_or_uuid(uuid_str) == data.id:
            return {"same": True}
        binding = rec.binding.input_item_binding
        item = binding.input_item
        here = AxisRef(item.device_id, item.input_type, cast(int, item.input_id))
        used = binding.library.used_elsewhere(data, item)
        return {
            "same": False,
            "used": bool(used),
            "here": _wire(input_identifier.fields(here)),
            "seq": rec.index.index,
        }

    def get_action(rec: _Record, uuid_str: str) -> None:
        action_id = util.parse_id_or_uuid(uuid_str)
        rec.extra["picked"] = rec.binding.input_item_binding.library.get_action(
            cast(uuid.UUID, action_id)
        )

    def adopt(rec: _Record, _arg: str) -> None:
        # Put the picked one in its place; a shared one is edited as a copy
        # until OK (decision A4).
        binding = rec.binding.input_item_binding
        picked = cast("AbstractActionData", rec.extra["picked"])
        rec.extra["picked"] = binding.library.adopt(binding.input_item, picked)

    def append_action(rec: _Record, _arg: str) -> None:
        picked = cast("AbstractActionData", rec.extra.pop("picked"))
        rec.binding.append_action(picked, rec.index)

    def new_instance(rec: _Record) -> str | None:
        """ "+": always a new one, added by the library and numbered after the
        action's name ("Merge Axis 2"), so each has its own name (05 Q14)."""
        library = rec.binding.input_item_binding.library
        action: Any = library.create(
            data_cls.name, rec.binding.behavior_type, reuse=False
        )
        if action is None:
            return None
        action.label = next_label(library, data_cls)
        return str(action.id)

    def pick_list(rec: _Record) -> int:
        """The instances the editor offers: the one shown, those in the input
        being edited (the pane edits copies; "+" makes one no input uses yet)
        and those an input uses, by label. The list handed out last is reused
        while it holds the same entries."""
        binding = rec.binding.input_item_binding
        actions = sorted(
            binding.library.pick_list(
                lambda a: isinstance(a, data_cls), rec.data, binding.input_item
            ),
            key=lambda x: getattr(x, "label", ""),
        )
        assert rec.qobject is not None
        current = reuse_or_replace_selection_model(
            cast("LabelValueSelectionModel | None", rec.extra.get("pick")),
            [getattr(a, "label", "") for a in actions],
            [str(a.id) for a in actions],
            rec.qobject,
        )
        rec.extra["pick"] = current
        return _address(current)

    return {
        "init": init,
        "ap_state": state,
        "ap_view_write": view_write,
        "ap_view_address": view_address,
        "ap_axis_of": axis_of,
        "ap_axis_write": axis_write,
        "ap_switch_facts": switch_facts,
        "ap_new_instance": new_instance,
        "ap_pick_list": pick_list,
        # Lines of the switch rule (see axis_pair.rs).
        "library.used_elsewhere": lambda rec, arg: None,
        "library.get_action": get_action,
        "library.adopt": adopt,
        "binding.append_action": append_action,
        "binding.remove_action": lambda rec, arg: rec.binding.remove_action(rec.index),
        "binding.rootActionChanged": lambda rec, arg: (
            rec.binding.rootActionChanged.emit()
        ),
    }
