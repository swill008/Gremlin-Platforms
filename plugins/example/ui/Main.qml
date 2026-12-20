// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The example plugin's window: what other makers copy (docs/plugins/guide.md).
// It uses only what a plugin window may use: the `plugin` object (the bridge to the
// DLL and to Gremlin) and the pieces of `Gremlin.Shared`. Four sections, each with a
// heading and a "?": the commands, the control, what will be added, and Undo.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Shared
import Gremlin.Style

ApplicationWindow {
    id: _root

    // Esc closes the window (EscapeCloses leaves a text field alone only if you set this).
    property bool leaveTextOnEscape: false

    // The command picked (its id), the control pressed (the JSON Gremlin sent), and
    // the request ids of the calls still waiting for an answer.
    property string pickedId: ""
    property var pressed: null
    property var binding: null
    property int _listId: -1
    property int _makeId: -1
    property var commands: []
    property string status: ""

    title: plugin.name
    color: Style.background
    minimumWidth: Style.dp(420)
    minimumHeight: Style.dp(300)

    ToolWindowMemory {
        host: _root
        name: "plugin-" + plugin.pluginId
        defaultWidth: Style.dp(560)
        defaultHeight: Style.dp(640)
    }
    EscapeCloses { host: _root }

    Component.onCompleted: _listId = plugin.call("list_commands", "{}")

    // The control the user pressed, or why pressing was refused.
    Connections {
        target: plugin
        function onControlPressed(json) {
            var control = _root.parse(json)
            if (control === null)
                return
            _root.pressed = control
            _root.binding = null
            _root.status = ""
        }
        function onPressRefused(text) { _root.status = text }
        function onAnswered(requestId, replyJson) {
            var reply = _root.parse(replyJson)
            if (reply === null)
                return
            if (requestId === _root._listId) {
                if (reply.ok && reply.result && reply.result.groups && reply.result.groups.length > 0)
                    _root.commands = reply.result.groups[0].commands || []
                else if (!reply.ok)
                    _root.status = _root.errorText(reply)
            } else if (requestId === _root._makeId) {
                if (!reply.ok) {
                    _root.status = _root.errorText(reply)
                    return
                }
                _root.binding = reply.result
                var preview = _root.parse(plugin.previewBindings(JSON.stringify(reply.result)))
                _root.status = preview !== null && preview.refused ? preview.refused : ""
            }
        }
    }

    // JSON text from the plugin or Gremlin as an object, or null (with a message) when it is not JSON.
    function parse(text) {
        try {
            return JSON.parse(text)
        } catch (e) {
            _root.status = qsTr("The answer could not be read.")
            return null
        }
    }

    function errorText(reply) {
        return reply.error && reply.error.text ? reply.error.text : qsTr("The plugin could not do that.")
    }

    function controlText(c) {
        return c === null ? "" : c.deviceName + ", " + c.kind + " " + c.id
    }

    // The window stacks and scrolls: nothing shrinks (docs/plugins/guide.md, "The look").
    ScrollView {
        anchors.fill: parent
        contentWidth: availableWidth

        ColumnLayout {
            width: parent.width
            spacing: Style.dp(18)

            // Section 1: the commands.
            ColumnLayout {
                Layout.fillWidth: true
                Layout.margins: Style.dp(12)
                spacing: Style.dp(6)

                SectionHeading {
                    Layout.fillWidth: true
                    text: qsTr("Commands")
                    help: qsTr("The plugin's commands. Pick one, then press a control below.")
                }
                ButtonGroup { id: _group }
                Repeater {
                    model: _root.commands
                    delegate: RowLayout {
                        required property var modelData
                        Layout.fillWidth: true
                        RadioButton {
                            Layout.fillWidth: true
                            text: modelData.name
                            ButtonGroup.group: _group
                            checked: _root.pickedId === modelData.id
                            onClicked: { _root.pickedId = modelData.id; _root.binding = null }
                        }
                        StatePill { text: qsTr("Keyboard"); tone: "soft" }
                    }
                }
            }

            // Section 2: press a control.
            ColumnLayout {
                Layout.fillWidth: true
                Layout.margins: Style.dp(12)
                spacing: Style.dp(6)

                SectionHeading {
                    Layout.fillWidth: true
                    text: qsTr("Control")
                    help: qsTr("Choose Press a control, then press a button on your stick. This cannot be done while the profile runs.")
                }
                RowLayout {
                    Layout.fillWidth: true
                    Button {
                        text: qsTr("Press a control")
                        enabled: !plugin.profileRunning
                        onClicked: plugin.pressControl("")
                    }
                    Button {
                        text: qsTr("Cancel")
                        onClicked: plugin.cancelPress()
                    }
                    Label {
                        Layout.fillWidth: true
                        elide: Text.ElideRight
                        color: Style.fgMuted
                        text: _root.pressed === null ? qsTr("Nothing pressed yet") : _root.controlText(_root.pressed)
                    }
                }
            }

            // Section 3: map it.
            ColumnLayout {
                Layout.fillWidth: true
                Layout.margins: Style.dp(12)
                spacing: Style.dp(6)

                SectionHeading {
                    Layout.fillWidth: true
                    text: qsTr("Map to Control")
                    help: qsTr("Asks the plugin for the binding, then Gremlin adds it. Undo takes it back.")
                }
                Button {
                    text: qsTr("Map to Control")
                    enabled: _root.pickedId !== "" && _root.pressed !== null && !plugin.profileRunning && !plugin.busy
                    onClicked: _root._makeId = plugin.call("make_binding",
                        JSON.stringify({ command: _root.pickedId, input: _root.pressed }))
                }
                Label {
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    visible: _root.binding !== null
                    text: _root.binding === null ? "" : qsTr("Will add: %1").arg(_root.binding.note)
                }
                Button {
                    visible: _root.binding !== null
                    text: qsTr("Add")
                    onClicked: {
                        var answer = _root.parse(plugin.addBindings(JSON.stringify(_root.binding)))
                        if (answer !== null)
                            _root.status = answer.ok ? qsTr("Added.") : (answer.refused || qsTr("Not added."))
                        _root.binding = null
                    }
                }
            }

            // Section 4: Undo and the message line.
            ColumnLayout {
                Layout.fillWidth: true
                Layout.margins: Style.dp(12)
                spacing: Style.dp(6)

                SectionHeading {
                    Layout.fillWidth: true
                    text: qsTr("Undo")
                    help: qsTr("Takes back the last binding this plugin added.")
                }
                Button {
                    text: qsTr("Undo")
                    enabled: plugin.canUndo
                    onClicked: { plugin.undo(); _root.status = qsTr("Undone.") }
                }
                Label {
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    color: Style.fgMuted
                    text: _root.status
                }
            }
        }
    }
}
