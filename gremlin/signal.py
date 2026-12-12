# -*- coding: utf-8; -*-

# SPDX-License-Identifier: GPL-3.0-only

from __future__ import annotations

from collections.abc import Callable

from PySide6 import QtCore

from gremlin import common

# The Rust notice hub's `notice_send` once attach_hub() has run (J1-B, the hybrid's
# bridge, D-RUST-J-HANDOVER): every emit is forwarded to it once. None before.
_hub_send: Callable[[str, tuple], None] | None = None


def _forwarder(name: str) -> Callable[..., None]:
    def forward(*args: object) -> None:
        send = _hub_send
        if send is not None:
            send(name, args)

    return forward


# TEMP (TMP-5): removed at J3 (the switch); the hub bridge: attach_hub, close_hub,
# _hub_send, _forwarder
def attach_hub() -> None:
    """Joins this signal object to the Rust notice hub (gremlin_ui.notice_open).

    From then on each emit (Python's or QML's) is forwarded once to the hub's
    Rust subscribers, and a notice a Rust owner sends is emitted here once.
    Python's slots are called as before.
    """
    global _hub_send
    from gremlin import rust_ui

    module = rust_ui.load()
    module.notice_open(signal)
    _hub_send = module.notice_send


def close_hub() -> None:
    """Program end: the Rust hub sends nothing more and its queued notices
    are dropped, as Qt's posted calls went with the application. Python's
    signals still work. Nothing to do when the hub was never joined."""
    global _hub_send
    if _hub_send is None:
        return
    from gremlin import rust_ui

    rust_ui.load().notice_close()
    _hub_send = None


def display_error(message: str, details: str = "") -> None:
    """Display an error message in the UI.

    Args:
        message (str): The error message to display.
    """
    signal.showError.emit(message, details)


@common.SingletonDecorator
class Signal(QtCore.QObject):
    def __init__(self) -> None:
        super().__init__()
        # The hub's forwarders: each signal's first slot, called on the
        # sending thread (J1-B). They do nothing until attach_hub().
        direct = QtCore.Qt.ConnectionType.DirectConnection
        for name, value in vars(type(self)).items():
            if isinstance(value, QtCore.Signal):
                getattr(self, name).connect(_forwarder(name), direct)

    reloadCurrentInputItem = QtCore.Signal()

    inputItemChanged = QtCore.Signal(int)

    setInputIndex = QtCore.Signal(int)

    modesChanged = QtCore.Signal()
    # A mode renamed (old, new) or deleted (name): what names a mode follows.
    modeRenamed = QtCore.Signal(str, str)
    modeDeleted = QtCore.Signal(str)

    profileChanged = QtCore.Signal()

    logicalDeviceModified = QtCore.Signal()

    # The Logical Device was read again from its file (Discard, Restore,
    # Import, History Restore): its Undo steps no longer apply (D-04-LD-FILE).
    logicalDeviceReloaded = QtCore.Signal()

    # OSC's address list (its own file) changed in memory (D-09-OSC-FILE).
    oscDeviceModified = QtCore.Signal()
    # OSC's file was read again (Discard, Restore, Import, History Restore).
    oscDeviceReloaded = QtCore.Signal()
    # OSC's server settings (its file's "server" part) changed.
    oscServerSettingsChanged = QtCore.Signal()
    # What can't be sent may have changed (claims, vJoy driver, Xbox modules,
    # OSC settings, Logical Device file). Sent only by the output layer,
    # once per burst, on the main thread; every red ⚠ listens to it
    # (D-05-CANT-SEND-LIVE).
    cantSendChanged = QtCore.Signal()
    # Which inputs drive which outputs may have changed. Sent only by
    # gremlin.pairing, once per burst, on the main thread
    # (D-01-OWNER-NOTICES).
    bindingsChanged = QtCore.Signal()
    # A device's shown name (the user's name for it, a twin name) may have
    # changed. Sent only by gremlin.device_aliases, once per burst, on the
    # main thread (D-01-OWNER-NOTICES).
    deviceNamesChanged = QtCore.Signal()
    # A module file was saved, deleted or moved aside. Sent only by
    # gremlin.modules.store, once per burst, on the main thread
    # (D-01-OWNER-NOTICES).
    moduleFilesChanged = QtCore.Signal()
    # Xbox Setup's number of pads changed (D-XBOX-PADS). Sent only by
    # gremlin.modules.output.set_xbox_pad_count.
    xboxPadsChanged = QtCore.Signal()
    # Options' "OSC settings are in OSC › Module Setup" button: the main
    # window opens OSC's Module Setup, as its card does.
    openOscModuleSetup = QtCore.Signal()
    # The OSC page's "Feedback settings…": OSC's Module Setup on the named
    # tab ("Feedback") (09 S154).
    openOscModuleSetupAt = QtCore.Signal(str)
    # OSC Setup's Feedback tab "Edit on the OSC page": the main window shows
    # the OSC page (09 S154).
    openOscPage = QtCore.Signal()
    # OSC's feedback rows (its file's "feedback" part) changed
    # (D-09-OSC-FEEDBACK).
    oscFeedbackChanged = QtCore.Signal()
    # "Find OSC devices" found or lost a device (D-09-OSC-DISCOVERY).
    oscDevicesFound = QtCore.Signal()

    # An input's actions changed where inputItemChanged isn't sent (the
    # Logical Device's action editor): summaries of the profile's actions,
    # such as a card's Driven by, check again.
    actionsChanged = QtCore.Signal()

    configChanged = QtCore.Signal()

    uiScaleChanged = QtCore.Signal()

    showError = QtCore.Signal(str, str)

    showNotification = QtCore.Signal(str, str)


signal = Signal()
