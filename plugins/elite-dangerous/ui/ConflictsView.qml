// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Conflicts tab (15, gripe list 2 item 10): every control used by two commands that can be
// active together. Each row names the control, both commands with their area, an Expected tag
// when the overlap is meant (for instance a button that is a different thing in two modes), and
// the quick fixes Change <A>, Change <B> and Keep Both. Go to jumps to a command in its list.
//
//   ConflictsView { pairs: [{control, a: {command, name, area}, b: {...}, expected}]
//                   onGoTo: (commandId) => ...; onChange: (commandId) => ... }
//
// Keep Both just hides the pair here for this session (it is a choice, not a change to Elite).

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Shared
import Gremlin.Style

Item {
    id: _root
    objectName: "eliteConflicts"

    property var pairs: []
    // Pairs the user chose to keep, as "commandA|commandB|control".
    property var _kept: ({})
    signal goTo(string commandId)
    signal change(string commandId)

    function _key(p) {
        return p.a.command + "|" + p.b.command + "|" + p.control
    }

    // The pair named by its two commands' names ("A / B") or by its key, and keep it.
    function keepBoth(row) {
        for (var i = 0; i < (pairs || []).length; i++) {
            var p = pairs[i]
            if (_key(p) === row || p.a.name + " / " + p.b.name === row) {
                var k = Object.assign({}, _kept)
                k[_key(p)] = true
                _kept = k
                return true
            }
        }
        return false
    }

    function pairNames() {
        return (pairs || []).filter(p => !_kept[_key(p)]).map(p => p.a.name + " / " + p.b.name)
    }

    readonly property var _rows: (pairs || []).filter(p => !_kept[_key(p)])

    function _who(side) {
        return side.name + (side.area ? qsTr(" (%1)").arg(side.area) : "")
    }

    implicitHeight: Style.dp(200)

    EmptyState {
        anchors.fill: parent
        visible: _rows.length === 0
        text: qsTr("No control is used by two commands that can be active together.")
    }

    ListView {
        id: _list
        objectName: "eliteConflictsList"
        anchors.fill: parent
        visible: _root._rows.length > 0
        clip: true
        spacing: Style.dp(6)
        boundsBehavior: Flickable.StopAtBounds
        model: _root._rows
        ScrollBar.vertical: ScrollBar {}

        delegate: Rectangle {
            id: _item
            required property var modelData
            required property int index
            objectName: "eliteConflictRow_" + index
            width: _list.width - Style.dp(14)
            implicitHeight: _col.implicitHeight + Style.dp(20)
            height: implicitHeight
            color: Style.bgCard
            border.color: Style.line

            ColumnLayout {
                id: _col
                anchors.fill: parent
                anchors.margins: Style.dp(10)
                spacing: Style.dp(6)

                RowLayout {
                    Layout.fillWidth: true
                    spacing: Style.dp(10)
                    Label {
                        Layout.fillWidth: true
                        text: _item.modelData.control
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                        font.bold: true
                        color: Style.fgStrong
                    }
                    StatePill {
                        objectName: "eliteConflictExpected_" + _item.index
                        visible: !!_item.modelData.expected
                        text: qsTr("Expected")
                        tone: "ok"
                    }
                }
                RowLayout {
                    Layout.fillWidth: true
                    spacing: Style.dp(10)
                    Label {
                        Layout.fillWidth: true
                        Layout.preferredWidth: 1
                        text: _root._who(_item.modelData.a)
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                        color: Style.fg
                    }
                    Label {
                        text: qsTr("and")
                        color: Style.fgMuted
                    }
                    Label {
                        Layout.fillWidth: true
                        Layout.preferredWidth: 1
                        text: _root._who(_item.modelData.b)
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                        color: Style.fg
                    }
                }
                Flow {
                    Layout.fillWidth: true
                    spacing: Style.dp(10)
                    Button {
                        objectName: "eliteConflictGoA_" + _item.index
                        actionId: "plugin.eliteDangerous.conflict.goTo"
                        text: qsTr("Go to %1").arg(_item.modelData.a.name)
                        onClicked: _root.goTo(_item.modelData.a.command)
                    }
                    Button {
                        objectName: "eliteConflictGoB_" + _item.index
                        actionId: "plugin.eliteDangerous.conflict.goTo"
                        text: qsTr("Go to %1").arg(_item.modelData.b.name)
                        onClicked: _root.goTo(_item.modelData.b.command)
                    }
                    Button {
                        objectName: "eliteConflictChangeA_" + _item.index
                        actionId: "plugin.eliteDangerous.conflict.change"
                        text: qsTr("Change %1").arg(_item.modelData.a.name)
                        onClicked: _root.change(_item.modelData.a.command)
                    }
                    Button {
                        objectName: "eliteConflictChangeB_" + _item.index
                        actionId: "plugin.eliteDangerous.conflict.change"
                        text: qsTr("Change %1").arg(_item.modelData.b.name)
                        onClicked: _root.change(_item.modelData.b.command)
                    }
                    Button {
                        objectName: "eliteConflictKeep_" + _item.index
                        actionId: "plugin.eliteDangerous.conflict.keepBoth"
                        text: qsTr("Keep Both")
                        onClicked: {
                            _root.keepBoth(_root._key(_item.modelData))
                        }
                    }
                }
            }
        }
    }
}
