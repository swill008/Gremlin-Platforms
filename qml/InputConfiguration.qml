// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Backend
import Gremlin.Device
import Gremlin.Profile
import Gremlin.Style
import Gremlin.UI
import "control_menu.js" as ControlMenu

Item {
    id: _root

    property InputItemModel inputItemModel
    // The one edit lock (06 S13): nothing is edited while the profile runs.
    readonly property EditLock _lock: EditLock {}
    readonly property bool editorLocked: _lock.locked
    enabled: true
    opacity: editorLocked ? 0.55 : 1.0
    implicitHeight: Style.dp(200)

    // The action list (13 S119): this part's actions, declared under the
    // window's token (the window sets `_actions`); gone when it unloads.
    property string _actionOwner: ""
    function _declareActions() {
        ControlMenu.undeclare(_actionOwner)
        _actionOwner = ControlMenu.declare(_root.Window.window, "editor.bindings", [
            { id: "editor.binding.remove", text: "Remove this binding", page: "editor",
              args: [{ name: "binding", type: "int", required: true, about: "The binding's number in the editor, from 0." }],
              destructive: true, undoable: false,
              enabled: function() { return !editorLocked },
              reason: function() { return "The profile is running; stop it to edit." },
              run: function(a) { _bindingAt(a.binding).removeBinding() } },
            { id: "editor.binding.move", text: "Move the binding", page: "editor",
              args: [{ name: "binding", type: "int", required: true, about: "The binding to move, from 0." },
                     { name: "to", type: "int", required: true, about: "The binding it goes next to, from 0." },
                     { name: "where", type: "choice", required: true, choices: ["before", "after"],
                       about: "Before or after that binding." }],
              enabled: function() { return !editorLocked },
              reason: function() { return "The profile is running; stop it to edit." },
              run: function(a) {
                  var from = _bindingAt(a.binding)
                  _bindingAt(a.to).dropOn(from.sequenceId, String(a.where))
              } }
        ])
    }
    Connections {
        target: _root.Window.window
        ignoreUnknownSignals: true
        function on_ActionsChanged() { _root._declareActions() }
    }
    function _bindingAt(i) {
        var item = _list.itemAtIndex(Number(i))
        if (!item)
            throw new Error("not_found: No binding number " + i + ".")
        return item.bindingItem
    }
    Component.onCompleted: _declareActions()
    Component.onDestruction: ControlMenu.undeclare(_actionOwner)

    // The model always comes from the page (the action panes, the catalog).
    // The Keyboard page uses the shared ActionPane (05 S128).

    ColumnLayout {
        anchors.fill: parent
        spacing: Style.dp(8)

        JGListView {
            id: _list
            Layout.fillHeight: true
            Layout.fillWidth: true
            scrollbarAlwaysVisible: true
            enabled: !editorLocked
            model: _root.inputItemModel
            delegate: _entryDelegate
        }

        Component {
            id: _entryDelegate

            Item {
                height: _binding.height
                width: _binding.width

                required property int index
                required property var modelData
                property ListView view: ListView.view
                property alias bindingItem: _binding

                InputItemBinding {
                    id: _binding

                    implicitWidth: view.width
                    enabled: !editorLocked

                    inputBinding: modelData
                    inputItemModel: _root.inputItemModel
                }
            }
        }
    }
}
