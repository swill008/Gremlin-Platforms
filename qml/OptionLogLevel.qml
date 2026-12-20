// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Backend
import Gremlin.Style
import Gremlin.UI
import QtQuick.Window
import Gremlin.Menus

Item {
    id: _root

    implicitHeight: _row.implicitHeight
    implicitWidth: Style.dp(420)


    // Declared actions (13 S119-S125), added under the hosting window's owner
    // (a window that shows this page gives its owner token as actionOwner).
    readonly property string _own: Window.window && Window.window.actionOwner
        ? Window.window.actionOwner + "/optionLogLevel" : ""
    readonly property var _runs: ({
        "options.logLevel.set": function(a) { if (_model) _model.setLevel(a.level) }
    })
    // A click runs its declared action; with no hosting owner, its own code.
    function _act(id, args) {
        if (_own !== "")
            Commands.runOwn(_own, id, args || {})
        else
            _runs[id](args || {})
    }
    Component.onCompleted: {
        if (_own !== "")
            Commands.defineActions(_own, [
                { id: "options.logLevel.set", text: "Log Level",
                  args: [{ name: "level", type: "choice", required: true,
                           about: "How much the program writes to the log.",
                           choices: function() { return ["Off", "ALL", "Info", "Warning", "Error"] } }],
                  run: _runs["options.logLevel.set"] }
            ])
    }
    Component.onDestruction: {
        if (_own !== "")
            Commands.removeOwner(_own)
    }

    // The Rust LogLevelModel (Gremlin.Backend); it lives as long as this row.
    readonly property LogLevelModel _model: LogLevelModel {}

    RowLayout {
        id: _row

        anchors.fill: parent
        spacing: Style.dp(6)

        Repeater {
            model: ["Off", "ALL", "Info", "Warning", "Error"]

            Button {
                actionId: "options.logLevel.set"
                Layout.fillWidth: true
                Layout.preferredWidth: Style.dp(78)
                Layout.minimumWidth: Style.dp(64)

                text: modelData
                ToolTip.visible: hovered && modelData === "Off"
                ToolTip.text: "The program writes nothing to the log except errors, which go to system.log."
                checked: _model && _model.level === modelData
                checkable: true
                onClicked: () => _root._act("options.logLevel.set", { level: modelData })
            }
        }
    }
}
