// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The example plugin's window: what other makers copy (docs/plugins/guide.md).
// It uses only what a plugin window may use: the `plugin` object (the bridge to the
// DLL and to Gremlin) and the pieces of `Gremlin.Shared`. Four sections, each with a
// heading and a "?": the commands, the control, what will be added, and Undo.
// Every control has an objectName and an action (docs/plugins/guide.md, "The window's actions").

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Menus
import Gremlin.Shared
import Gremlin.Style

ApplicationWindow {
    id: _root
    objectName: "examplePluginWindow"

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

    // The window's actions: one list the controls and the control API share (13 S126). The id is
    // plugin.<pluginId>.<verb>[.<object>]; a hyphen in the plugin id becomes camelCase.
    // A control's click calls act(id, args), which runs the same function as the API's action.run.
    property string _actions: ""
    readonly property string _idp: Commands.pluginKey(plugin.pluginId) + "."
    function act(id, args) { return Commands.runOwn(_actions, _idp + id, args || ({})) }

    function _commandNames() {
        return _root.commands.map(function (c) { return c.name })
    }

    function _declare() {
        var P = _idp
        return [
            // A row action takes `row`: the command's shown name (13 S124).
            { id: P + "command.select", text: qsTr("Select Command"),
              args: [{ name: "row", type: "choice", required: true,
                       about: qsTr("The command's shown name."), choices: _commandNames }],
              run: function (a) {
                  for (var i = 0; i < _root.commands.length; i++)
                      if (String(_root.commands[i].name).toLowerCase() === String(a.row).toLowerCase()) {
                          _root.pickedId = _root.commands[i].id
                          _root.binding = null
                          return
                      }
              } },
            { id: P + "control.press", text: qsTr("Press a control"),
              enabled: function () { return !plugin.profileRunning },
              reason: function () { return qsTr("The profile is running. Stop it to press a control.") },
              run: function () { plugin.pressControl("") } },
            { id: P + "control.cancel", text: qsTr("Cancel"), run: function () { plugin.cancelPress() } },
            { id: P + "binding.make", text: qsTr("Map to Control"),
              enabled: function () {
                  return _root.pickedId !== "" && _root.pressed !== null && !plugin.profileRunning && !plugin.busy },
              reason: function () {
                  return plugin.profileRunning ? qsTr("The profile is running. Stop it first.")
                      : _root.pickedId === "" ? qsTr("Pick a command first.")
                      : _root.pressed === null ? qsTr("Press a control first.")
                      : qsTr("The plugin is busy.") },
              run: function () {
                  _root._makeId = plugin.call("make_binding",
                      JSON.stringify({ command: _root.pickedId, input: _root.pressed })) } },
            { id: P + "binding.add", text: qsTr("Add"),
              enabled: function () { return _root.binding !== null },
              reason: function () { return qsTr("Map to Control first.") },
              run: function () {
                  var answer = _root.parse(plugin.addBindings(JSON.stringify(_root.binding)))
                  if (answer !== null)
                      _root.status = answer.ok ? qsTr("Added.") : (answer.refused || qsTr("Not added."))
                  _root.binding = null } },
            { id: P + "undo", text: qsTr("Undo"), undoable: true,
              enabled: function () { return plugin.canUndo },
              reason: function () { return qsTr("Nothing to undo yet.") },
              run: function () { plugin.undo(); _root.status = qsTr("Undone.") } }
        ]
    }

    Component.onCompleted: {
        _actions = Commands.openWindow(_root, Commands.pluginKey(plugin.pluginId))
        Commands.defineActions(_actions, _declare())
        _listId = plugin.call("list_commands", "{}")
    }
    onClosing: Commands.closeWindow(_actions)
    Component.onDestruction: Commands.closeWindow(_actions)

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
                    objectName: "exampleCommandsHeading"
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
                            objectName: "exampleCommand_" + modelData.id
                            actionId: "plugin.example.command.select"
                            Layout.fillWidth: true
                            text: modelData.name
                            ButtonGroup.group: _group
                            checked: _root.pickedId === modelData.id
                            onClicked: _root.act("command.select", { row: modelData.name })
                        }
                        StatePill { objectName: "exampleKind_" + modelData.id; text: qsTr("Keyboard"); tone: "soft" }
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
                    objectName: "exampleControlHeading"
                    help: qsTr("Choose Press a control, then press a button on your stick. This cannot be done while the profile runs.")
                }
                RowLayout {
                    Layout.fillWidth: true
                    Button {
                        objectName: "examplePress"
                        actionId: "plugin.example.control.press"
                        text: qsTr("Press a control")
                        enabled: !plugin.profileRunning
                        onClicked: _root.act("control.press")
                    }
                    Button {
                        objectName: "exampleCancel"
                        actionId: "plugin.example.control.cancel"
                        text: qsTr("Cancel")
                        onClicked: _root.act("control.cancel")
                    }
                    Label {
                        objectName: "examplePressed"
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
                    objectName: "exampleMapHeading"
                    help: qsTr("Asks the plugin for the binding, then Gremlin adds it. Undo takes it back.")
                }
                Button {
                    objectName: "exampleMap"
                    actionId: "plugin.example.binding.make"
                    text: qsTr("Map to Control")
                    enabled: _root.pickedId !== "" && _root.pressed !== null && !plugin.profileRunning && !plugin.busy
                    onClicked: _root.act("binding.make")
                }
                Label {
                    objectName: "exampleWillAdd"
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    visible: _root.binding !== null
                    text: _root.binding === null ? "" : qsTr("Will add: %1").arg(_root.binding.note)
                }
                Button {
                    objectName: "exampleAdd"
                    actionId: "plugin.example.binding.add"
                    visible: _root.binding !== null
                    text: qsTr("Add")
                    onClicked: _root.act("binding.add")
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
                    objectName: "exampleUndoHeading"
                    help: qsTr("Takes back the last binding this plugin added.")
                }
                Button {
                    objectName: "exampleUndo"
                    actionId: "plugin.example.undo"
                    text: qsTr("Undo")
                    enabled: plugin.canUndo
                    onClicked: _root.act("undo")
                }
                Label {
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    color: Style.fgMuted
                    objectName: "exampleStatus"
                    text: _root.status
                }
            }
        }
    }
}
