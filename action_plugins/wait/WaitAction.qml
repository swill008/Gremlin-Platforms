// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style
import "../../qml"
import "../../qml/action_kinds.js" as ActionKinds


// The Wait box's settings (16 S29-S32): its wait time, at least 10 ms, and Repeat with Macro's
// words. With no loop through the box it is a plain delay, so Repeat and its rounds are greyed
// (16 S31).
Item {
    id: _root

    // The box's editor model, with `waitMs`, `repeatMode` and `repeatCount` (the Wait box's
    // `wait-ms`, `repeat-mode` and `repeat-count`).
    property var action
    // True when a loop of connections passes through the box: the settings dialog sets it from
    // the box it opens (`in_loop`).
    property bool inLoop: false

    readonly property string _plainDelay:
        "No loop passes through this Wait box, so it is a plain delay: Repeat is greyed."

    // One of Repeat's three words (06 S65), greyed off a loop.
    function _repeat(id, text, value) {
        var spec = ActionKinds.choice(id, text, "repeatMode", value)
        spec.enabled = function(n) { return n.inLoop }
        spec.reason = function(n) { return n._plainDelay }
        return spec
    }

    Component.onCompleted: ActionKinds.attach(_root, "wait", [
        ActionKinds.press("editor.wait.set.waitTime", "Wait time",
            function(n, a) { n.action.waitMs = a.ms },
            { args: [{ name: "ms", type: "int", required: true,
                       about: "The wait time in ms, at least 10." }],
              enabled: function(n, a) { return a.ms === undefined || a.ms >= 10 },
              reason: function(n, a) { return "The wait time is at least 10 ms." } }),
        _repeat("editor.wait.set.repeat.hold", "Hold", "hold"),
        _repeat("editor.wait.set.repeat.count", "Count", "count"),
        _repeat("editor.wait.set.repeat.toggle", "Toggle", "toggle"),
        ActionKinds.press("editor.wait.set.rounds", "Rounds",
            function(n, a) { n.action.repeatCount = a.rounds },
            { args: [{ name: "rounds", type: "int", required: true,
                       about: "How many rounds Count plays in all, at least 1." }],
              enabled: function(n, a) {
                  return n.inLoop && n.action.repeatMode === "count"
                      && (a.rounds === undefined || a.rounds >= 1)
              },
              reason: function(n, a) {
                  if (!n.inLoop)
                      return n._plainDelay
                  if (n.action.repeatMode !== "count")
                      return "Rounds are set only for Count."
                  return "Count plays at least 1 round."
              } }),
    ])
    Component.onDestruction: ActionKinds.detach(_root, "wait")

    implicitHeight: _content.height

    ColumnLayout {
        id: _content

        anchors.left: parent.left
        anchors.right: parent.right

        RowLayout {
            Label {
                Layout.preferredWidth: Style.dp(110)

                text: "Wait time (ms)"
            }

            JGSpinBox {
                objectName: "waitTime"

                from: 10
                to: 3600000
                stepSize: 10
                value: _root.action.waitMs

                onValueModified: () => ActionKinds.run(_root, "editor.wait.set.waitTime", {ms: value})
            }

            LayoutHorizontalSpacer {}
        }

        RowLayout {
            enabled: _root.inLoop

            Label {
                Layout.preferredWidth: Style.dp(110)

                text: "Repeat"
            }

            RadioButton {
                autoExclusive: false
                checkable: false
                text: "Hold"
                actionId: "editor.wait.set.repeat.hold"

                checked: _root.action.repeatMode === "hold"
                onClicked: ActionKinds.run(_root, actionId)
            }
            RadioButton {
                autoExclusive: false
                checkable: false
                text: "Count"
                actionId: "editor.wait.set.repeat.count"

                checked: _root.action.repeatMode === "count"
                onClicked: ActionKinds.run(_root, actionId)
            }
            RadioButton {
                autoExclusive: false
                checkable: false
                text: "Toggle"
                actionId: "editor.wait.set.repeat.toggle"

                checked: _root.action.repeatMode === "toggle"
                onClicked: ActionKinds.run(_root, actionId)
            }

            Label {
                text: "Rounds"
                visible: _root.action.repeatMode === "count"
            }

            JGSpinBox {
                objectName: "waitRounds"
                visible: _root.action.repeatMode === "count"

                from: 1
                to: 1000
                value: _root.action.repeatCount

                onValueModified: () => ActionKinds.run(_root, "editor.wait.set.rounds", {rounds: value})
            }

            LayoutHorizontalSpacer {}
        }

        Label {
            Layout.fillWidth: true

            visible: !_root.inLoop
            text: _root._plainDelay
            color: Style.fgMuted
            font.pixelSize: Style.dp(11)
            wrapMode: Text.WordWrap
        }
    }
}
