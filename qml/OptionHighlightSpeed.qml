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
    implicitWidth: Style.dp(252)


    // Declared actions (13 S119-S125), added under the hosting window's owner
    // (a window that shows this page gives its owner token as actionOwner).
    readonly property string _own: Window.window && Window.window.actionOwner
        ? Window.window.actionOwner + "/optionHighlightSpeed" : ""
    readonly property var _runs: ({
        "options.highlightSpeed.set": function(a) { if (_model) _model.setSpeed(a.speed) }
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
                { id: "options.highlightSpeed.set", text: "Highlight Speed",
                  args: [{ name: "speed", type: "choice", required: true,
                           about: "How fast a highlight pulses.", choices: function() { return ["Slow", "Medium", "Fast"] } }],
                  run: _runs["options.highlightSpeed.set"] }
            ])
    }
    Component.onDestruction: {
        if (_own !== "")
            Commands.removeOwner(_own)
    }

    // The Rust HighlightSpeedModel (Gremlin.Backend); it lives as long as this row.
    readonly property HighlightSpeedModel _model: HighlightSpeedModel {}

    RowLayout {
        id: _row

        anchors.fill: parent
        spacing: Style.dp(6)

        Repeater {
            model: ["Slow", "Medium", "Fast"]

            Button {
                actionId: "options.highlightSpeed.set"
                Layout.fillWidth: true
                Layout.preferredWidth: Style.dp(80)
                Layout.minimumWidth: Style.dp(64)

                text: modelData
                checked: _model && _model.speed === modelData
                checkable: true
                onClicked: () => _root._act("options.highlightSpeed.set", { speed: modelData })
            }
        }
    }
}
