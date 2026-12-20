// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Backend
import Gremlin.Config
import Gremlin.Style
import "control_menu.js" as ControlMenu

// OSC Module Setup's "Discovery" tab (D-09-OSC-DISCOVERY, D-09-OSC-TABS):
// Announce this PC, Find OSC devices and the found list with "Add as Target".
Flickable {
    id: _root
    objectName: "oscDiscoveryTab"

    required property OscServerModel server

    // The action list (13 S119): this part's actions, declared under the
    // window's token (the window sets `_actions`); gone when it unloads.
    property string _actionOwner: ""
    function _declareActions() {
        ControlMenu.undeclare(_actionOwner)
        _actionOwner = ControlMenu.declare(_root.Window.window, "moduleSetup.osc.discovery", [
            { id: "moduleSetup.osc.discovery.announce", text: "Announce this PC", page: "moduleSetup",
              args: [{ name: "on", type: "bool", required: true, about: "On or off." }],
              enabled: function() { return !!server.discoveryAvailable },
              reason: function() { return "Discovery isn't available on this PC." },
              checked: function() { return !!server.announce },
              run: function(a) { server.setValue("announce", !!a.on) } },
            { id: "moduleSetup.osc.discovery.findDevices", text: "Find OSC devices", page: "moduleSetup",
              args: [{ name: "on", type: "bool", required: true, about: "On or off." }],
              enabled: function() { return !!server.discoveryAvailable },
              reason: function() { return "Discovery isn't available on this PC." },
              checked: function() { return !!server.findDevices },
              run: function(a) { server.setValue("find_devices", !!a.on) } },
            { id: "moduleSetup.osc.discovery.addTarget", text: "Add as Target", page: "moduleSetup",
              args: [{ name: "device", type: "string", required: true, about: "The found device's name.",
                       choices: function() { return (server.foundDevices || []).map(function(d) { return d.name }) } }],
              enabled: function() { return !!server.findDevices },
              reason: function() { return "Turn on Find OSC devices first." },
              run: function(a) {
                  var d = (server.foundDevices || []).filter(function(x) { return x.name === String(a.device) })
                  if (d.length !== 1)
                      throw new Error((d.length ? "bad_args" : "not_found") + ": No single device called '" + a.device + "'.")
                  server.addFoundTarget(d[0].name, d[0].host, d[0].port)
              } }
        ])
    }
    Connections {
        target: _root.Window.window
        ignoreUnknownSignals: true
        function on_ActionsChanged() { _root._declareActions() }
    }
    Component.onCompleted: _declareActions()
    Component.onDestruction: ControlMenu.undeclare(_actionOwner)

    clip: true
    contentWidth: width
    contentHeight: _column.implicitHeight + Style.dp(24)
    boundsBehavior: Flickable.StopAtBounds
    ScrollBar.vertical: ScrollBar {
        policy: _root.contentHeight > _root.height ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff
    }

    ColumnLayout {
        id: _column
        x: Style.dp(14)
        y: Style.dp(12)
        width: _root.width - Style.dp(28)
        spacing: Style.dp(10)

        SectionHeading {
            text: "Discovery"
            Layout.fillWidth: true
        }

        Label {
            objectName: "oscDiscoveryUnavailable"
            visible: !_root.server.discoveryAvailable
            text: "Discovery isn't available on this PC."
            color: Style.fgMuted
        }

        CheckBox {
            actionId: "moduleSetup.osc.discovery.announce"
            objectName: "oscAnnounce"
            enabled: _root.server.discoveryAvailable
            text: "Announce this PC"
            checked: _root.server.announce
            onClicked: _root.server.setValue("announce", checked)
            PointerTip {
                text: "Lets OSC apps on your network find this PC and its port."
                show: parent.hovered
            }
        }

        CheckBox {
            actionId: "moduleSetup.osc.discovery.findDevices"
            objectName: "oscFindDevices"
            enabled: _root.server.discoveryAvailable
            text: "Find OSC devices"
            checked: _root.server.findDevices
            onClicked: _root.server.setValue("find_devices", checked)
            PointerTip {
                text: "Shows the OSC apps on your network that announce themselves."
                show: parent.hovered
            }
        }

        // The found devices, in a well.
        Rectangle {
            visible: _root.server.findDevices
            Layout.fillWidth: true
            implicitHeight: _found.implicitHeight + Style.dp(12)
            color: Style.bgWell
            border.color: Style.line
            radius: Style.dp(4)

            ColumnLayout {
                id: _found
                anchors {
                    left: parent.left
                    right: parent.right
                    top: parent.top
                    margins: Style.dp(6)
                }
                spacing: Style.dp(4)

                Label {
                    objectName: "oscFoundEmpty"
                    visible: _root.server.foundDevices.length === 0
                    text: _root.server.findDevices ? "No OSC devices found yet."
                                                    : "No OSC devices found yet. Turn on Find OSC devices above to look for apps on your network."
                    color: Style.fgMuted
                    Layout.margins: Style.dp(4)
                }

                Repeater {
                    model: _root.server.findDevices ? _root.server.foundDevices : []
                    delegate: RowLayout {
                        id: _device
                        required property var modelData
                        required property int index
                        objectName: "oscFound" + index
                        spacing: Style.dp(6)
                        Layout.fillWidth: true
                        Label {
                            objectName: "oscFoundName" + _device.index
                            text: _device.modelData.name
                            color: Style.fg
                            Layout.preferredWidth: Style.dp(180)
                            elide: Text.ElideRight
                        }
                        Label {
                            text: _device.modelData.host + ":" + _device.modelData.port
                            font.family: Style.monoFont
                            color: Style.fgMuted
                            Layout.fillWidth: true
                            elide: Text.ElideMiddle
                        }
                        Button {
                            actionId: "moduleSetup.osc.discovery.addTarget"
                            objectName: "oscFoundAdd" + _device.index
                            text: "Add as Target"
                            implicitHeight: Style.dp(28)
                            onClicked: _root.server.addFoundTarget(_device.modelData.name,
                                                                   _device.modelData.host,
                                                                   _device.modelData.port)
                        }
                    }
                }
            }
        }
    }
}
