# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Map to Xbox's editor (UI side; registered by gremlin.ui.action_models)."""

from __future__ import annotations

from typing import TYPE_CHECKING, cast

from PySide6 import QtCore

from action_plugins.map_to_xbox import (
    TRIGGER_FULL,
    TRIGGER_UPPER,
    MapToXboxData,
    targets_for,
)
from gremlin import signal
from gremlin.base_classes import (
    AbstractActionData,
)
from gremlin.modules import output
from gremlin.modules.output import XboxTarget
from gremlin.ui.action_model import ActionModel, SequenceIndex

if TYPE_CHECKING:
    from gremlin.ui.profile import InputItemBindingModel


class MapToXboxModel(ActionModel):
    xboxDeviceIdChanged = QtCore.Signal()
    xboxTargetChanged = QtCore.Signal()
    buttonInvertedChanged = QtCore.Signal()
    triggerRangeChanged = QtCore.Signal()
    targetChoicesChanged = QtCore.Signal()
    # The pad names and the ⚠: re-read on a pad pick (xboxDeviceIdChanged
    # is the edit) and on the can't-send notice (not an edit).
    cantSendTextChanged = QtCore.Signal()

    display_only_signals = frozenset({"cantSendTextChanged"})

    def __init__(
        self,
        data: AbstractActionData,
        binding_model: InputItemBindingModel,
        action_index: SequenceIndex,
        parent_index: SequenceIndex,
        parent: QtCore.QObject,
    ) -> None:
        super().__init__(data, binding_model, action_index, parent_index, parent)
        # Xbox output modules added or removed, the driver: the pad names
        # and the ⚠ follow the output layer's notice (D-05-CANT-SEND-LIVE).
        signal.signal.cantSendChanged.connect(self.cantSendTextChanged)
        # The pad count changed in Xbox Setup: the pad list and the ⚠ too.
        signal.signal.xboxPadsChanged.connect(self.cantSendTextChanged)

    def _qml_path_impl(self) -> str:
        return (
            "file:///"
            + QtCore.QFile("core_plugins:map_to_xbox/MapToXboxAction.qml").fileName()
        )

    def _action_behavior(self) -> str:
        return self._binding_model.get_action_model_by_sidx(
            self._parent_sequence_index.index
        ).actionBehavior

    def _notify_item(self) -> None:
        try:
            signal.signal.inputItemChanged.emit(
                self._binding_model.parent().enumeration_index
            )
        except Exception:
            pass

    def _get_xbox_device_id(self) -> int:
        return self._data.xbox_device_id

    def _set_xbox_device_id(self, xbox_device_id: int) -> None:
        ident = int(xbox_device_id)
        if ident == self._data.xbox_device_id:
            return
        self._data.xbox_device_id = ident
        self.xboxDeviceIdChanged.emit()
        self.targetChoicesChanged.emit()
        self.cantSendTextChanged.emit()
        self._notify_item()

    def _get_xbox_target(self) -> str:
        return self._data.xbox_target.value

    def _set_xbox_target(self, target: str) -> None:
        parsed = XboxTarget.from_string(target)
        if parsed == self._data.xbox_target:
            return
        self._data.xbox_target = parsed
        self.xboxTargetChanged.emit()
        self.targetChoicesChanged.emit()
        self._notify_item()

    def _get_xbox_target_kind(self) -> str:
        return self._data.xbox_target.kind

    def _get_button_inverted(self) -> bool:
        return self._data.button_inverted

    def _set_button_inverted(self, button_inverted: bool) -> None:
        if button_inverted == self._data.button_inverted:
            return
        self._data.button_inverted = button_inverted
        self.buttonInvertedChanged.emit()
        self._notify_item()

    def _get_trigger_range(self) -> str:
        return self._data.trigger_range

    def _set_trigger_range(self, trigger_range: str) -> None:
        value = TRIGGER_UPPER if trigger_range == TRIGGER_UPPER else TRIGGER_FULL
        if value == self._data.trigger_range:
            return
        self._data.trigger_range = value
        self.triggerRangeChanged.emit()
        self._notify_item()

    def _get_target_choices(self) -> list:
        """The Xbox controls this input can drive (targets_for); a saved
        target outside them stays listed so the action keeps working."""
        items = targets_for(self._data.behavior_type)
        if self._data.xbox_target not in items:
            items = [*items, self._data.xbox_target]
        return [{"value": item.value, "label": item.label} for item in items]

    def _get_pad_choices(self) -> list:
        """The pads that are on (Xbox Setup's count) by name, plus the pad
        this action already uses, so a pad outside the count stays listed
        with its ⚠ until it is moved (D-XBOX-PADS)."""
        current = int(cast("MapToXboxData", self._data).xbox_device_id)
        pads = {*output.xbox_pads_on(), current}
        return [
            {"value": pad, "label": output.xbox_pad_label(pad)} for pad in sorted(pads)
        ]

    def _get_cant_send_text(self) -> str:
        """Why this pad can't be sent to ("" when it can), for the red ⚠
        tooltip (D-05-CANT-SEND-ALL)."""
        pad = int(cast("MapToXboxData", self._data).xbox_device_id)
        return output.xbox_cant_send_text(pad) or ""

    def _get_pad_label(self) -> str:
        pad = int(cast("MapToXboxData", self._data).xbox_device_id)
        return output.xbox_pad_label(pad)

    xboxDeviceId = QtCore.Property(
        int,
        fget=_get_xbox_device_id,
        fset=_set_xbox_device_id,
        notify=xboxDeviceIdChanged,
    )
    xboxTarget = QtCore.Property(
        str, fget=_get_xbox_target, fset=_set_xbox_target, notify=xboxTargetChanged
    )
    xboxTargetKind = QtCore.Property(
        str, fget=_get_xbox_target_kind, notify=xboxTargetChanged
    )
    buttonInverted = QtCore.Property(
        bool,
        fget=_get_button_inverted,
        fset=_set_button_inverted,
        notify=buttonInvertedChanged,
    )
    triggerRange = QtCore.Property(
        str,
        fget=_get_trigger_range,
        fset=_set_trigger_range,
        notify=triggerRangeChanged,
    )
    targetChoices = QtCore.Property(
        "QVariant", fget=_get_target_choices, notify=targetChoicesChanged
    )
    padChoices = QtCore.Property(
        "QVariant", fget=_get_pad_choices, notify=cantSendTextChanged
    )
    cantSendText = QtCore.Property(
        str, fget=_get_cant_send_text, notify=cantSendTextChanged
    )
    padLabel = QtCore.Property(str, fget=_get_pad_label, notify=cantSendTextChanged)


model = MapToXboxModel
