# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

"""Send OSC's editor (UI side; registered by gremlin.ui.action_models).

The editor model is Rust (`SendOscModel` in the Rust UI module; the rules are in
native/crates/ui/src/action_editors/send_osc.rs). This is the data's side: the
action's fields, the targets of the OSC device file, the can't-send notice,
writing the editor's changes back, and the two program notices the editor
follows while it is open (a target renamed in OSC Setup, OSC output on or off)."""

from __future__ import annotations

from PySide6 import QtCore

from action_plugins.send_osc import SendOscData, _targets, clean_values
from gremlin.signal import signal
from gremlin.ui import rust_action_editors
from gremlin.ui.rust_action_editors import _Record


def _data(rec: _Record) -> SendOscData:
    data = rec.data
    assert isinstance(data, SendOscData)
    return data


def _state(rec: _Record) -> dict:
    """The fields the editor reads, as they are now."""
    data = _data(rec)
    return {
        "target": data.target,
        "target_name": data.target_name,
        "address": data.address,
        "values": [dict(v) for v in data.values],
        "input_min": data.input_min,
        "input_max": data.input_max,
    }


def _target_list(_rec: _Record) -> list[dict]:
    """Every target of the device file, its fields as the editor shows them."""
    return [
        {
            "id": str(t.get("id")),
            "name": str(t.get("name") or ""),
            "host": str(t.get("host")),
            "port": str(t.get("port")),
        }
        for t in _targets()
    ]


def _cant_send(rec: _Record) -> str:
    """Why this target can't be sent to ("" when it can)."""
    from gremlin.modules import output

    data = _data(rec)
    return output.osc_cant_send_text(data.target, name=data.target_name) or ""


def _write(rec: _Record, changed: dict) -> None:
    """What the rule changed, by assignment (which counts the edit as Python's
    own did); a target through the data's setter, which clears and refreshes
    its saved name."""
    data = _data(rec)
    if "target" in changed:
        data.target = changed["target"]
    elif "target_name" in changed:
        data.target_name = changed["target_name"]
    if "address" in changed:
        data.address = changed["address"]
    if "values" in changed:
        data.values = clean_values(changed["values"])
    if "input_min" in changed:
        data.input_min = float(changed["input_min"])
    if "input_max" in changed:
        data.input_max = float(changed["input_max"])


def _qml_path(_rec: _Record) -> str:
    return (
        "file:///" + QtCore.QFile("core_plugins:send_osc/SendOscAction.qml").fileName()
    )


class _Notices(QtCore.QObject):
    """The program notices the open editor follows; freed with the editor."""

    def __init__(self, rec: _Record) -> None:
        super().__init__(rec.qobject)
        self._rec = rec

    @QtCore.Slot()
    def targets_changed(self) -> None:
        """A target renamed in OSC Setup while the editor is open
        (D-09-SENDOSC-TARGET-NAME)."""
        assert self._rec.qobject is not None
        rust_action_editors.invoke(self._rec.qobject, "_targets_changed")


def _init(rec: _Record) -> None:
    """OSC output on/off or targets gone: the red warning follows the output
    layer's notice (D-05-CANT-SEND-LIVE)."""
    assert rec.qobject is not None
    notices = _Notices(rec)
    signal.oscServerSettingsChanged.connect(notices.targets_changed)
    QtCore.QObject.connect(
        signal,
        QtCore.SIGNAL("cantSendChanged()"),
        rec.qobject,
        QtCore.SIGNAL("cantSendTextChanged()"),
    )


rust_action_editors.register_tag(
    "send-osc",
    {
        "qml_path": _qml_path,
        "init": _init,
        "osc_state": _state,
        "osc_targets": _target_list,
        "osc_cant_send": _cant_send,
        "osc_write": _write,
    },
)

model = rust_action_editors.RustModel("send-osc", "SendOscModel")
