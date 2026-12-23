// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls

// The tristate checkbox of a section in the Import list. `_win` is the window.

CheckBox {
    required property var _win
    actionId: "devicePack.import.section"
    property var section
    tristate: true
    checkState: {
        var rev = _win.tickRev
        return _win.groupState(section)
    }
    // A tristate box asks here for its next state; the action does the selecting.
    nextCheckState: function() {
        var turnOn = _win.groupState(section) !== Qt.Checked
        _win.act(actionId, { row: String((section || {}).title || ""), checked: turnOn })
        return turnOn ? Qt.Checked : Qt.Unchecked
    }
}
