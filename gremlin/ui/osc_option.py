# -*- coding: utf-8; -*-
# SPDX-License-Identifier: GPL-3.0-only

"""OSC's server settings live in OSC's own file (D-09-OSC-FILE point 4) and are edited
in OSC's Module Setup by the Rust OscServerModel (native/crates/ui,
osc_server_model.rs); this file keeps the allow-list edits it asks for and Options'
one OSC line."""

from __future__ import annotations

from PySide6 import QtCore

import gremlin.ui.type_aliases as ta
from gremlin import osc_device_file
from gremlin.osc import OSC_GROUP, OSC_SECTION, local_ipv4_addresses
from gremlin.ui.option import BaseMetaConfigOptionWidget, MetaConfigOption

QML_IMPORT_NAME = "Gremlin.Config"
QML_IMPORT_MAJOR_VERSION = 1

SENDER_HINT = "Type an IP address (192.168.1.5) or a range (192.168.1.0/24)."


def add_sender(text: str) -> tuple[bool, str]:
    """Adds an IP address or CIDR range to the server's allow-list (S160),
    written at once. (True, "") when added or already there; (False, why)
    when refused. Raises OSError when the file can't be written."""
    entry = osc_device_file.sender_entry(text)
    if entry is None:
        return False, SENDER_HINT
    server = osc_device_file.read_server()
    senders = list(server.get("allow_senders") or [])
    if entry in senders:
        return True, f"{entry} is already in the list."
    server["allow_senders"] = [*senders, entry]
    osc_device_file.write_server(server, "OSC Module Setup")
    return True, ""


def remove_sender(entry: str) -> bool:
    """Removes one allow-list entry; False when it isn't there."""
    server = osc_device_file.read_server()
    senders = list(server.get("allow_senders") or [])
    wanted = osc_device_file.sender_entry(entry) or str(entry or "").strip()
    if wanted not in senders:
        return False
    server["allow_senders"] = [s for s in senders if s != wanted]
    osc_device_file.write_server(server, "OSC Module Setup")
    return True


def read_pc_addresses() -> list[str]:
    """This PC's addresses an app can send to Gremlin on (never empty)."""
    # 0.0.0.0 means "all addresses": an app can't send to it.
    own = [ip for ip in local_ipv4_addresses() if ip not in ("127.0.0.1", "0.0.0.0")]
    return own or ["127.0.0.1"]


@ta.QmlElement
class OscModuleSetupLink(QtCore.QObject, BaseMetaConfigOptionWidget):
    """Options' one OSC line: its button opens OSC's Module Setup."""

    def __init__(self, parent: ta.OQO = None) -> None:
        QtCore.QObject.__init__(self, parent)
        BaseMetaConfigOptionWidget.__init__(self)

    @QtCore.Slot(result=bool)
    def open(self) -> bool:
        from gremlin.signal import signal

        sig = getattr(signal, "openOscModuleSetup", None)
        if sig is None:
            return False
        sig.emit()
        return True

    def _qml_path(self) -> str:
        return "file:///" + QtCore.QFile("qml:OptionOscModuleSetup.qml").fileName()


MetaConfigOption().register(
    OSC_SECTION,
    OSC_GROUP,
    "module-setup",
    "OSC settings are in OSC › Module Setup.",
    OscModuleSetupLink,
)
