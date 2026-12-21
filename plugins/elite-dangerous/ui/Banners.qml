// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The top of the Elite window (15 S11, S32, S43, S52): the window's name with Working…, what went
// wrong, the Missing devices box with Elite's load report, and the last note.
// `win` is the Elite window (Main.qml): its state and functions, read and called as
// win.<name> exactly as Main.qml's own items do.
// missingBox is the MissingDevices box (the window's actions open and close its Details).

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Shared
import Gremlin.Style

ColumnLayout {
    property var win: null
    property alias missingBox: _missingBox
    spacing: Style.dp(10)

    RowLayout {
        Layout.fillWidth: true
        spacing: Style.dp(10)
        Label {
            text: qsTr("Elite Dangerous")
            font.pixelSize: Style.dp(18)
            font.bold: true
            color: Style.fgStrong
        }
        Item { Layout.fillWidth: true }
        Label {
            visible: win._working
            text: qsTr("Working…")
            color: Style.fgMuted
        }
    }
    LibraryWarnings {
        objectName: "eliteErrors"
        title: qsTr("Something went wrong")
        lines: win._error.length ? [win._error]
            : (win._readKnown && !win._readOk && win._settings.bindingsProblem)
                ? [win._settings.bindingsProblem] : []
    }
    MissingDevices {
        id: _missingBox
        objectName: "eliteMissingDevices"
        Layout.fillWidth: true
        missing: win._missing.missingNow || []
        log: win._missing.log || []
        check: win._missing
        onShowInHardware: function (row) { _hwCode._showDeviceInHardware(row) }
        onDismissReport: _reload.dismissReport()
    }
    Label {
        visible: win._note.length > 0
        Layout.fillWidth: true
        wrapMode: Text.Wrap
        color: Style.okText
        text: win._note
    }
}
