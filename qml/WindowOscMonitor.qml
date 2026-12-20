// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Window

import Gremlin.Device
import Gremlin.Menus
import Gremlin.Style
import Gremlin.UI

// The OSC Monitor's Pop out window (D-09-OSC-MONITOR): the same panel the
// OSC page docks, in its own window. It holds OSC's port open while the
// window is open and releases it on close.
ApplicationWindow {
    id: _win
    font.pixelSize: Style.fontSize
    width: 1000
    height: 600
    minimumWidth: Style.fitWidth(Style.dp(700), Screen)
    minimumHeight: Style.fitHeight(Style.dp(400), Screen)
    title: qsTr("OSC Monitor")
    color: Style.background
    U.Universal.theme: Style.theme

    readonly property alias panel: _panel
    readonly property alias monitor: _panel.monitor

    property bool _open: true

    // The action list (13 S119): this window's key is "oscMonitor"; the panel
    // declares its actions under this token.
    property string _actions: ""
    Component.onCompleted: _actions = Commands.openWindow(_win, "oscMonitor")
    Component.onDestruction: {
        if (_actions.length) {
            Commands.closeWindow(_actions)
            _actions = ""
        }
    }

    // The Add window's model. Made by ModelFactory (PYSIDE-1407); lives as
    // long as this window.
    readonly property OscDeviceManagementModel _devices:
        ModelFactory.create("OscDeviceManagementModel", _win)

    ToolWindowMemory {
        host: _win
        name: "oscMonitor"
        defaultWidth: Style.dp(1000)
        defaultHeight: Style.dp(600)
    }

    onClosing: {
        _open = false
        if (_actions.length) {
            Commands.closeWindow(_actions)
            _actions = ""
        }
    }
    onVisibleChanged: if (visible) _open = true

    OscMonitorPanel {
        id: _panel
        anchors.fill: parent
        docked: false
        folded: false
        pageOpen: _win._open && _win.visible

        onAddAsInputRequested: (settings) => {
            _addDialog.openWith(settings)
            _addDialog.lastParameters = settings.values || ""
        }
    }

    OscAddDialog {
        id: _addDialog
        objectName: "oscMonitorAdd"

        deviceModel: _win._devices

        onAccepted: (settings) => {
            if (!_panel.editorLocked)
                deviceModel.createConfiguredInput(settings)
        }
    }
}
