# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Map to Xbox's editor (UI side; registered by gremlin.ui.action_models).

The editor model is Rust (`MapToXboxModel` in the Rust UI module, table-driven:
native/crates/ui/src/action_editors/simple.rs); its fields are read from and
written to the action's data by gremlin.ui.rust_action_editors. The target
and the lists the output module knows (targets, pads, the can't-send text)
are read here."""

from __future__ import annotations

from typing import TYPE_CHECKING, cast

from PySide6 import QtCore

from action_plugins.map_to_xbox import MapToXboxData, targets_for
from gremlin import signal
from gremlin.modules import output
from gremlin.modules.output import XboxTarget
from gremlin.ui import rust_action_editors

if TYPE_CHECKING:
    from gremlin.ui.rust_action_editors import _Record


def _data(rec: _Record) -> MapToXboxData:
    return cast(MapToXboxData, rec.data)


def _qml_path(_rec: object) -> str:
    return (
        "file:///"
        + QtCore.QFile("core_plugins:map_to_xbox/MapToXboxAction.qml").fileName()
    )


def _item_index(rec: _Record) -> int | None:
    """The input row's number for `inputItemChanged`; None when it has none
    (Python's _notify_item let that pass)."""
    try:
        return int(rec.binding.parent().enumeration_index)
    except Exception:  # noqa: BLE001 - as _notify_item
        return None


def _set_xbox_target(rec: _Record, target: str) -> dict | None:
    """`xboxTarget = target`: None when it is the same, else the row to
    redraw (xboxTargetChanged and targetChoicesChanged go out first)."""
    parsed = XboxTarget.from_string(target)
    data = _data(rec)
    if parsed == data.xbox_target:
        return None
    data.xbox_target = parsed
    return {"item": _item_index(rec)}


def _target_choices(rec: _Record) -> list:
    """The Xbox controls this input can drive (targets_for); a saved target
    outside them stays listed so the action keeps working."""
    data = _data(rec)
    items = targets_for(data.behavior_type)
    if data.xbox_target not in items:
        items = [*items, data.xbox_target]
    return [{"value": item.value, "label": item.label} for item in items]


def _pad_choices(rec: _Record) -> list:
    """The pads that are on (Xbox Setup's count) by name, plus the pad this
    action already uses, so a pad outside the count stays listed with its ⚠
    until it is moved (D-XBOX-PADS)."""
    current = int(_data(rec).xbox_device_id)
    pads = {*output.xbox_pads_on(), current}
    return [{"value": pad, "label": output.xbox_pad_label(pad)} for pad in sorted(pads)]


class _Relay(QtCore.QObject):
    """The program's notices the editor's ⚠ and pad list follow: a child of
    the Rust model, so the connections end with it."""

    def __init__(self, qobject: QtCore.QObject) -> None:
        super().__init__(qobject)
        self._model = qobject
        # Xbox output modules added or removed, the driver: the pad names and
        # the ⚠ follow the output layer's notice (D-05-CANT-SEND-LIVE).
        signal.signal.cantSendChanged.connect(self.cant_send_changed)
        # The pad count changed in Xbox Setup: the pad list and the ⚠ too.
        signal.signal.xboxPadsChanged.connect(self.cant_send_changed)

    @QtCore.Slot()
    def cant_send_changed(self) -> None:
        QtCore.QMetaObject.invokeMethod(self._model, "cantSendTextChanged")


def _created(rec: _Record) -> None:
    assert rec.qobject is not None
    rec.extra["relay"] = _Relay(rec.qobject)


rust_action_editors.register_tag(
    "map-to-xbox",
    {
        "qml_path": _qml_path,
        "created": _created,
        "xboxTarget": lambda rec: _data(rec).xbox_target.value,
        "setXboxTarget": _set_xbox_target,
        "xboxTargetKind": lambda rec: _data(rec).xbox_target.kind,
        "targetChoices": _target_choices,
        "padChoices": _pad_choices,
        "cantSendText": lambda rec: (
            output.xbox_cant_send_text(int(_data(rec).xbox_device_id)) or ""
        ),
        "padLabel": lambda rec: output.xbox_pad_label(int(_data(rec).xbox_device_id)),
    },
)

MapToXboxModel = rust_action_editors.RustModel("map-to-xbox", "MapToXboxModel")

model = MapToXboxModel
