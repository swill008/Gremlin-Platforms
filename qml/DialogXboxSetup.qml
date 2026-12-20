// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Backend
import Gremlin.Device
import Gremlin.Style
import Gremlin.UI

import "confirm.js" as Confirm
import "helpers.js" as Helpers
import Gremlin.Menus

// Xbox Setup (D-XBOX-PADS): the ViGEmBus check and how many Xbox pads the
// program sends to (1-4). OK applies, Cancel leaves it. Lowering the count
// while a removed pad still has Map to Xbox bindings asks first; the
// bindings are kept either way.
ApplicationWindow {
    font.pixelSize: Style.fontSize
    id: _win
    objectName: "xboxSetupWindow"

    // Opens at the size it was left at (capped to the screen).
    ToolWindowMemory {
        host: _win
        name: "xboxSetup"
        defaultWidth: _win.minimumWidth
        defaultHeight: _win.minimumHeight
    }
    width: 620
    height: 300
    minimumWidth: Style.fitWidth(Style.dp(560), Screen)
    minimumHeight: Style.fitHeight(Style.dp(280), Screen)
    title: "Xbox Setup"
    color: Style.background
    U.Universal.theme: Style.theme

    EscapeCloses { host: _win }

    // The Rust XboxSetupModel (Gremlin.Backend); it lives as long as this window.
    readonly property XboxSetupModel _setup: XboxSetupModel {}

    // Declared actions (13 S119-S125): this window's key is "xboxSetup". The
    // two driver-check buttons (XboxDriverCheck, used only here) name theirs.
    property string _actions: ""
    function _act(id, args) { return Commands.runOwn(_actions, id, args || {}) }
    Component.onCompleted: {
        _actions = Commands.openWindow(_win, "xboxSetup")
        Commands.defineActions(_actions, [
            { id: "xboxSetup.openDrivers", text: "Open Drivers",
              run: function() { Helpers.createComponent("WindowDrivers.qml") } },
            { id: "xboxSetup.testDriver", text: "Test",
              run: function() { _driverCheck.openTest() } },
            { id: "xboxSetup.ok", text: "OK", destructive: true, undoable: true,
              args: [{ name: "pads", type: "int", required: false,
                       about: "The number of Xbox pads to use; without it the box's value is used." }],
              enabled: function(a) { return a.pads === undefined || (a.pads >= 1 && a.pads <= _setup.maxPads) },
              reason: function() { return "The number of pads is from 1 to " + _setup.maxPads + "." },
              run: function(a) {
                  if (a.pads !== undefined)
                      _count.value = a.pads
                  _win.accept()
              } },
            { id: "xboxSetup.cancel", text: "Cancel", run: function() { _win.close() } }
        ])
    }
    Component.onDestruction: Commands.closeWindow(_actions)
    onClosing: Commands.closeWindow(_actions)

    // The open lowering question (01 S140), for tests.
    property var _question: null
    readonly property XboxSetupModel setup: _setup
    readonly property alias chosenCount: _count.value

    // OK: applies the count; lowering past bound pads asks first.
    function accept() {
        var n = _count.value
        var left = n < _setup.padCount ? _setup.bindingsOutside(n) : []
        if (left.length === 0) {
            _setup.apply(n)
            _win.close()
            return
        }
        _question = Confirm.ask(_body, {
            title: "Use " + n + (n === 1 ? " Xbox pad?" : " Xbox pads?"),
            text: (left.length === 1 ? "This binding sends to a pad that will be off:"
                                     : "These bindings send to pads that will be off:")
                  + "\n\n" + left.join("\n"),
            note: "The bindings stay. Map to Xbox shows ⚠ until you move them "
                  + "or raise the number of pads.",
            action: "Yes",
            onAccept: function() {
                _win._question = null
                _setup.apply(n)
                _win.close()
            },
            onCancel: function() { _win._question = null }
        })
    }

    ColumnLayout {
        id: _body
        anchors.fill: parent
        anchors.margins: Style.dp(16)
        spacing: Style.dp(12)

        XboxDriverCheck {
            id: _driverCheck
            Layout.fillWidth: true
            // Open Drivers (06 S188).
            onDriversRequested: _win._act("xboxSetup.openDrivers")
            onTestRequested: _win._act("xboxSetup.testDriver")
        }

        RowLayout {
            spacing: Style.dp(10)
            Label { text: "Number of Xbox pads"; color: Style.fg }
            SpinBox {
                id: _count
                objectName: "xboxSetupPadCount"
                from: 1
                to: _setup.maxPads
                value: _setup.padCount
            }
        }
        Label {
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            color: Style.fgMuted
            font.pixelSize: Style.dp(12)
            text: "Pad 1 is the Xbox 360 Controller. Pads 2–4 are Xbox 360 2, 3 and 4. "
                  + "The program sends only to the pads that are on."
        }

        Item { Layout.fillHeight: true }

        RowLayout {
            Layout.alignment: Qt.AlignRight
            spacing: Style.dp(8)
            Button {
                objectName: "xboxSetupOk"
                actionId: "xboxSetup.ok"
                text: "OK"
                onClicked: _win._act("xboxSetup.ok")
            }
            Button {
                objectName: "xboxSetupCancel"
                actionId: "xboxSetup.cancel"
                text: "Cancel"
                onClicked: _win._act("xboxSetup.cancel")
            }
        }
    }
}
