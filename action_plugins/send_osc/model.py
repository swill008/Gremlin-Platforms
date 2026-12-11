# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Send OSC's editor (UI side; registered by gremlin.ui.action_models)."""

from __future__ import annotations

from typing import (
    TYPE_CHECKING,
    cast,
)

from PySide6 import QtCore

from action_plugins.send_osc import (
    FIXED,
    SendOscData,
    _targets,
    address_error,
    clean_values,
)
from gremlin import (
    osc_output,
)
from gremlin.base_classes import (
    AbstractActionData,
)
from gremlin.ui.action_model import (
    ActionModel,
    SequenceIndex,
)

if TYPE_CHECKING:
    from gremlin.ui.profile import InputItemBindingModel


class SendOscModel(ActionModel):
    targetChanged = QtCore.Signal()
    addressChanged = QtCore.Signal()
    valuesChanged = QtCore.Signal()
    inputMinChanged = QtCore.Signal()
    inputMaxChanged = QtCore.Signal()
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
        # A target renamed in OSC Setup while the editor is open
        # (D-09-SENDOSC-TARGET-NAME).
        from gremlin.signal import signal

        signal.oscServerSettingsChanged.connect(self._targets_changed)
        # OSC output on/off, targets gone: the ⚠ follows the output layer's
        # notice (D-05-CANT-SEND-LIVE).
        signal.cantSendChanged.connect(self.cantSendTextChanged)

    @QtCore.Slot()
    def _targets_changed(self) -> None:
        self._osc.refresh_target_name()
        self.targetChanged.emit()

    @property
    def _osc(self) -> SendOscData:
        return cast("SendOscData", self._data)

    def _qml_path_impl(self) -> str:
        return (
            "file:///"
            + QtCore.QFile("core_plugins:send_osc/SendOscAction.qml").fileName()
        )

    def _action_behavior(self) -> str:
        return str(
            self._binding_model.get_action_model_by_sidx(
                self._parent_sequence_index.index
            ).actionBehavior
        )

    @QtCore.Property(list, notify=targetChanged)
    def targetChoices(self) -> list:
        """[{id, name}] of every target, then "Reply to sender"; a missing
        target last, by its saved name (D-09-SENDOSC-TARGET-NAME)."""
        targets = _targets()
        self._osc.refresh_target_name(targets)
        choices = []
        for t in targets:
            name = t.get("name") or "Target"
            where = f"{t.get('host')}:{t.get('port')}"
            choices.append({"id": str(t["id"]), "name": f"{name} ({where})"})
        choices.append({"id": osc_output.REPLY, "name": "Reply to sender"})
        if self._osc.target not in [c["id"] for c in choices]:
            name = self._osc.target_name or "Missing target"
            choices.append({"id": self._osc.target, "name": name})
        return choices

    def _get_target(self) -> str:
        return self._osc.target

    @QtCore.Property(str, notify=cantSendTextChanged)
    def cantSendText(self) -> str:
        """Why this target can't be sent to ("" when it can), for the red ⚠
        tooltip (D-05-CANT-SEND-ALL)."""
        from gremlin.modules import output

        return (
            output.osc_cant_send_text(self._osc.target, name=self._osc.target_name)
            or ""
        )

    def _set_target(self, value: str) -> None:
        if str(value) != self._osc.target:
            self._osc.target = str(value)
            self.targetChanged.emit()
            self.cantSendTextChanged.emit()

    def _get_address(self) -> str:
        return self._osc.address

    def _set_address(self, value: str) -> None:
        if str(value) != self._osc.address:
            self._osc.address = str(value)
            self.addressChanged.emit()

    def _get_address_error(self) -> str:
        return address_error(self._osc.address)

    def _get_values(self) -> list:
        return [dict(v) for v in self._osc.values]

    def _put_values(self, values: list) -> None:
        cleaned = clean_values(values)
        if cleaned != self._osc.values:
            self._osc.values = cleaned
            self.valuesChanged.emit()

    @QtCore.Slot()
    def addValue(self) -> None:
        self._put_values(
            self._get_values() + [{"source": FIXED, "value": "1", "type": "auto"}]
        )

    @QtCore.Slot(int)
    def removeValue(self, index: int) -> None:
        values = self._get_values()
        if 0 <= index < len(values):
            del values[index]
            self._put_values(values)

    @QtCore.Slot(int, str, str)
    def setValueField(self, index: int, field: str, text: str) -> None:
        values = self._get_values()
        if 0 <= index < len(values) and field in ("source", "value", "type"):
            values[index][field] = text
            self._put_values(values)

    def _get_input_min(self) -> float:
        return self._osc.input_min

    def _set_input_min(self, value: float) -> None:
        if float(value) != self._osc.input_min:
            self._osc.input_min = float(value)
            self.inputMinChanged.emit()

    def _get_input_max(self) -> float:
        return self._osc.input_max

    def _set_input_max(self, value: float) -> None:
        if float(value) != self._osc.input_max:
            self._osc.input_max = float(value)
            self.inputMaxChanged.emit()

    target = QtCore.Property(
        str, fget=_get_target, fset=_set_target, notify=targetChanged
    )
    address = QtCore.Property(
        str, fget=_get_address, fset=_set_address, notify=addressChanged
    )
    addressError = QtCore.Property(str, fget=_get_address_error, notify=addressChanged)
    values = QtCore.Property(list, fget=_get_values, notify=valuesChanged)
    inputMin = QtCore.Property(
        float, fget=_get_input_min, fset=_set_input_min, notify=inputMinChanged
    )
    inputMax = QtCore.Property(
        float, fget=_get_input_max, fset=_set_input_max, notify=inputMaxChanged
    )


model = SendOscModel
