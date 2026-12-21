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
import "window_actions.js" as WindowActions

// Xbox Setup (D-XBOX-PADS): the ViGEmBus check, the Xbox output switch (03 S147)
// and how many Xbox pads the program sends to (1-4). OK applies, Cancel leaves it. Lowering the count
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
            { id: "xboxSetup.output", text: "Xbox output",
              args: [{ name: "on", type: "bool", required: true,
                       about: "True to send to Xbox pads, false to send to none." }],
              checked: function() { return _output.checked },
              run: function(a) { _output.checked = !!a.on } },
            { id: "xboxSetup.ok", text: "OK", destructive: true, undoable: true,
              args: [{ name: "pads", type: "int", required: false,
                       about: "The number of Xbox pads to use; without it the box's value is used." },
                     { name: "output", type: "bool", required: false,
                       about: "Xbox output on or off; without it the switch's state is used." }],
              enabled: function(a) { return a.pads === undefined || (a.pads >= 1 && a.pads <= _setup.maxPads) },
              reason: function() { return "The number of pads is from 1 to " + _setup.maxPads + "." },
              run: function(a) {
                  if (a.pads !== undefined)
                      _count.value = a.pads
                  if (a.output !== undefined)
                      _output.checked = !!a.output
                  _win.accept()
              } },
            { id: "xboxSetup.cancel", text: "Cancel", run: function() { _win.close() } }
        ])
    }
    Component.onDestruction: _actions = WindowActions.closeWindow(_actions)
    onClosing: _actions = WindowActions.closeWindow(_actions)

    readonly property XboxSetupModel setup: _setup

    // OK: applies the count and the switch; lowering past bound pads asks first.
    function accept() {
        var n = _count.value
        var on = _output.checked
        var left = n < _setup.padCount ? _setup.bindingsOutside(n) : []
        if (left.length === 0) {
            _setup.apply(n, on)
            _win.close()
            return
        }
        Confirm.ask(_body, {
            title: "Use " + n + (n === 1 ? " Xbox pad?" : " Xbox pads?"),
            text: (left.length === 1 ? "This binding sends to a pad that will be off:"
                                     : "These bindings send to pads that will be off:")
                  + "\n\n" + left.join("\n"),
            note: "The bindings stay. Map to Xbox shows ⚠ until you move them "
                  + "or raise the number of pads.",
            action: "Yes",
            onAccept: function() {
                _setup.apply(n, on)
                _win.close()
            }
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

        // Both rows share the label column, so the switch and the box start at the same edge.
        GridLayout {
            columns: 2
            columnSpacing: Style.dp(10)
            rowSpacing: Style.dp(12)

            Label { text: "Xbox output"; color: Style.fg }
            Switch {
                id: _output
                objectName: "xboxSetupOutput"
                actionId: "xboxSetup.output"
                text: checked ? "On" : "Off"
                Component.onCompleted: checked = _setup.outputOn
                onClicked: _win._act("xboxSetup.output", { on: checked })
            }

            Label {
                text: "Number of Xbox pads"
                color: Style.fg
                opacity: _output.checked ? 1 : 0.5
            }
            SpinBox {
                id: _count
                objectName: "xboxSetupPadCount"
                enabled: _output.checked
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
            text: _output.checked
                  ? "Pad 1 is the Xbox 360 Controller. Pads 2–4 are Xbox 360 2, 3 and 4. "
                    + "The program sends only to the pads that are on."
                  : "Xbox output is off: no Xbox pad is plugged in, so games see no Xbox controller. "
                    + "Map to Xbox bindings are kept and send nothing."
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
