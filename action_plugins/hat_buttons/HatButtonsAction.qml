// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Backend
import Gremlin.Profile
import Gremlin.Style
import "../../qml"
import "../../qml/action_kinds.js" as ActionKinds

Item {
    id: _hat
    property HatButtonsModel action

    Component.onCompleted: ActionKinds.attach(_hat, "hatButtons", [
        ActionKinds.press("editor.hatButtons.set.buttonCount.four", "4 way",
            function(n, a) { n.setButtonCount(4) },
            { checked: function(n) { return n.action.buttonCount == 4 },
              destructive: true, undoable: false }),
        ActionKinds.press("editor.hatButtons.set.buttonCount.eight", "8 way",
            function(n, a) { n.setButtonCount(8) },
            { checked: function(n) { return n.action.buttonCount == 8 } }),
    ])
    Component.onDestruction: ActionKinds.detach(_hat, "hatButtons")

    // 4 way asks first when it would remove the diagonals' connections (05 S49).
    function setButtonCount(count) {
        if (count !== 4) {
            _hat.action.buttonCount = count
            return
        }
        // The diagonals' connections would go: ask first.
        var lost = _hat.action.connectionsLostBy(4)
        if (!lost) {
            _hat.action.buttonCount = 4
            return
        }
        _modeGate.confirmThen("Switch to 4 way",
            (lost === 1 ? "1 connection" : lost + " connections")
            + " from the diagonal directions (North-East, South-East, South-West, North-West) will be removed. North, East, South and West keep theirs.",
            "Switch to 4 way", function() { _hat.action.buttonCount = 4 }, null, true)
    }

    implicitHeight: _content.height

    ColumnLayout {
        id: _content

        anchors.left: parent.left
        anchors.right: parent.right

        RowLayout {
            Label {
                text: "Button mode"
            }
            RadioButton {
                autoExclusive: false
                checkable: false
                text: "4 way"
                checked: _hat.action.buttonCount == 4

                actionId: "editor.hatButtons.set.buttonCount.four"
                onClicked: ActionKinds.run(_hat, actionId)
            }
            RadioButton {
                autoExclusive: false
                checkable: false
                text: "8 way"
                checked: _hat.action.buttonCount == 8

                actionId: "editor.hatButtons.set.buttonCount.eight"
                onClicked: ActionKinds.run(_hat, actionId)
            }
        }

        FormPointsNote {
            line: "Each direction is one of this box's connection points: connect them on the chart."
        }
    }

    // Asks before 4 way drops the diagonals' connections.
    DismissibleDialog {
        id: _modeGate
    }
}
