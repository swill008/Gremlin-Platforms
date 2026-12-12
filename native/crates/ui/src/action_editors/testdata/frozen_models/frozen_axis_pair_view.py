# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""The editor half of what Merge Axis and Dual Axis Deadzone share: the QML
side of an axis, and the instance pick list, "+" and switching (05 RB14). The
run-time half is action_plugins/axis_pair.py."""

from __future__ import annotations

import uuid
from typing import TYPE_CHECKING, Any, cast

from action_plugins.axis_pair import AxisRef, next_label
from gremlin import util
from gremlin.ui.profile import (
    LabelValueSelectionModel,
    reuse_or_replace_selection_model,
)
from test.unit.frozen_input_identifier import InputIdentifier

if TYPE_CHECKING:
    from gremlin.ui.action_model import ActionModel


class AxisView:
    """The QML side of one AxisRef: one InputIdentifier per editor axis,
    kept up to date (a new QObject on every read would pile up)."""

    def __init__(self, parent: ActionModel) -> None:
        self._view = InputIdentifier(parent=parent)

    def show(self, ref: Any) -> InputIdentifier:  # noqa: ANN401
        fields = (
            getattr(ref, "device_guid", None),
            getattr(ref, "input_type", None),
            getattr(ref, "input_id", None),
        )
        view = self._view
        if (view.device_guid, view.input_type, view.input_id) != fields:
            view.device_guid, view.input_type, view.input_id = fields
            view.changed.emit()
        return view


def pick_list(
    model: ActionModel,
    data_cls: type,
    current: LabelValueSelectionModel | None,
) -> LabelValueSelectionModel:
    """The instances the editor offers: the one shown, those in the input
    being edited (the pane edits copies; "+" makes one no input uses yet)
    and those an input uses, by label. current (the list handed out last)
    is reused while it holds the same entries."""
    actions = sorted(
        model.library.pick_list(
            lambda a: isinstance(a, data_cls),
            model.action_data,
            model._binding_model.input_item_binding.input_item,
        ),
        key=lambda x: getattr(x, "label", ""),
    )
    return reuse_or_replace_selection_model(
        current,
        [getattr(a, "label", "") for a in actions],
        [str(a.id) for a in actions],
        model,
    )


def new_instance(model: ActionModel, data_cls: type) -> Any | None:  # noqa: ANN401
    """ "+": always a new one, added by the library and numbered after the
    action's name ("Merge Axis 2"), so each has its own name (05 Q14)."""
    action: Any = model.library.create(
        data_cls.name, model._binding_model.behavior_type, reuse=False
    )
    if action is None:
        return None
    action.label = next_label(model.library, data_cls)
    return action


def switch_instance(model: ActionModel, uuid_str: str, axes: tuple[str, str]) -> None:
    """Shows another instance in the editor's place.

    The one left has this input taken off its axes (axes: the data's two
    attribute names), unless another input still uses it: clearing an axis
    would leave it unfinished there, and a save would drop it.
    """
    data = model.action_data
    if util.parse_id_or_uuid(uuid_str) == data.id:
        return
    item = model._binding_model.input_item_binding.input_item
    here = AxisRef(item.device_id, item.input_type, cast(int, item.input_id))
    if not model.library.used_elsewhere(data, item):
        for name in axes:
            if here == getattr(data, name):
                setattr(data, name, AxisRef())

    # Put the picked one in its place; a shared one is edited as a copy
    # until OK (decision A4).
    action_id = cast(uuid.UUID, util.parse_id_or_uuid(uuid_str))
    picked = model.adopt_action(model.library.get_action(action_id))
    model._binding_model.append_action(picked, model.sequence_index)
    model._binding_model.remove_action(model.sequence_index)
    model._binding_model.rootActionChanged.emit()
