// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The amber "already used" box (15 U7, drawing 7): "Button 5 is already used by Cargo Scoop in
// Ship." with Use Anyway, Change Mine and Change <command>. Hidden when `used` is empty.
//
//   InUseBox { used: [{command, name, area}]; controlText: "Button 5"; commandName: "Cargo Scoop" }
//
// used         the plugin's `in_use` answer
// controlText  what is used, as the user reads it ("Button 5"); default "This control"
// commandName  the other command's name on the third button; default the first one in `used`

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style

Rectangle {
    id: _root
    objectName: "eliteInUse"

    property var used: []
    property string controlText: ""
    property string commandName: ""
    // "map" or "rebind": which of the window's two boxes this is (part of the action ids).
    property string actionPrefix: "inUse"
    signal useAnyway()
    signal changeMine()
    signal changeOther()

    readonly property var _list: used || []
    readonly property string _other: commandName.length > 0 ? commandName
        : _list.length === 1 ? _list[0].name : qsTr("Theirs")
    readonly property string _who: _list.map(u => u.name
        + (u.area ? qsTr(" in %1").arg(u.area) : "")).join(qsTr(" and "))

    visible: _list.length > 0
    Layout.fillWidth: true
    implicitHeight: _col.implicitHeight + Style.dp(24)
    color: Style.bgWell
    border.color: Style.warn
    border.width: 1
    radius: Style.dp(4)

    ColumnLayout {
        id: _col
        anchors.fill: parent
        anchors.margins: Style.dp(12)
        spacing: Style.dp(6)

        RowLayout {
            spacing: Style.dp(8)
            Text { text: "\uf33a"; font.family: Style.iconFont; color: Style.warn }
            Label {
                objectName: "eliteInUseText"
                Layout.fillWidth: true
                text: qsTr("%1 is already used by %2.")
                    .arg(_root.controlText.length > 0 ? _root.controlText : qsTr("This control"))
                    .arg(_root._who)
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                font.bold: true
                color: Style.fgStrong
            }
        }
        Label {
            text: qsTr("Choose what to do with it:")
            color: Style.fgMuted
        }
        Flow {
            Layout.fillWidth: true
            spacing: Style.dp(10)
            Button {
                objectName: "eliteInUseAnyway"
                actionId: "plugin.eliteDangerous." + _root.actionPrefix + ".useAnyway"
                text: qsTr("Use Anyway")
                onClicked: _root.useAnyway()
            }
            Button {
                objectName: "eliteInUseMine"
                actionId: "plugin.eliteDangerous." + _root.actionPrefix + ".changeMine"
                text: qsTr("Change Mine")
                onClicked: _cmdCode.changeMine()
            }
            Button {
                objectName: "eliteInUseOther"
                actionId: "plugin.eliteDangerous." + _root.actionPrefix + ".changeOther"
                text: qsTr("Change %1").arg(_root._other)
                onClicked: _cmdCode.changeOther()
            }
        }
    }
}
