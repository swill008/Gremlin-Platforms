# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

from PySide6 import QtCore

import gremlin.ui.highlight_option  # noqa: F401
import gremlin.ui.input_pairing  # noqa: F401
import gremlin.ui.type_aliases as ta
import gremlin.ui.window_placement  # noqa: F401
import gremlin.ui.xbox_device_model  # noqa: F401
import gremlin.ui.xbox_output_list  # noqa: F401  # the Xbox Output View's list
import gremlin.ui.xbox_viewer  # noqa: F401
from gremlin import rust_ui
from gremlin.device_aliases import (  # noqa: F401 - the names live there now
    GROUP,
    NAME,
    SECTION,
    _ensure,
    _load,
    _same_key,
    _save,
    _stored_key,
    display_name,
    forget,
    set_alias,
)
from gremlin.signal import signal
from gremlin.ui.device import QML_IMPORT_MAJOR_VERSION, QML_IMPORT_NAME

assert QML_IMPORT_NAME == "Gremlin.Device"
assert QML_IMPORT_MAJOR_VERSION == 1

# StatusCard (Home) makes the Rust OscCardStatus: Gremlin.Backend must be registered
# wherever the Gremlin.Device names are (the app installs its backend at start-up).
rust_ui.load()


@ta.QmlElement
class DeviceNames(QtCore.QObject):
    changed = QtCore.Signal()

    def __init__(self, parent: QtCore.QObject | None = None) -> None:
        super().__init__(parent)
        # The one "shown name changed" notice (D-01-OWNER-NOTICES).
        signal.deviceNamesChanged.connect(self.changed)

    @QtCore.Slot(str, str, result=str)
    def display(self, key: str, default: str) -> str:
        return display_name(key, default)
