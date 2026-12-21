// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Conflicts tab (15 S34): every key that does two things at the same moment. A sentence at
// the top, then one card per pair: the key as a chip with the shared situation beside it and
// Keep Both at the top right, then the two commands one per line (name, its area in grey, a
// Go to link and its own Change <name> button).
//
//   ConflictsView { pairs: [{control, context, signA, signB, a: {command, name, area, areaName}, b: {...}}]
//                   accepted: ["commandA|commandB|control|signA|signB", ...]
//                   mode: "open" (the Conflicts tab) or "accepted" (the Accepted tab)
//                   onGoTo: (commandId) => ...; onChange: (commandId) => ...
//                   onKeep: (key) => ...; onUndo: (key) => ...
//                   unbound: [{command, name, area, areaName, group}]  (the Accepted tab, S53)
//                   onUndoUnbound: (commandId) => ... }
//
// Keep Both asks the window to remember the pair (a choice, not a change to Elite); the pair
// then shows on the Accepted tab with a blue Undo. A rebind changes its key, so it is open again.
// The Accepted tab has two sections: ACCEPTED CONFLICTS (the pairs) and ACCEPTED NOT BOUND
// (commands left without a key on purpose: name, area / group, Go to, Undo).

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Shared
import Gremlin.Style

Item {
    id: _root
    objectName: "eliteConflicts"

    property var pairs: []
    // The keys of the pairs the user chose to keep.
    property var accepted: []
    property string mode: "open"
    // The commands accepted as unbound (S53), shown on the Accepted tab.
    property var unbound: []
    signal undoUnbound(string commandId)
    readonly property bool _acceptedMode: mode === "accepted"
    signal goTo(string commandId)
    signal change(string commandId)
    signal keep(string key)
    signal undo(string key)

    // A pair's key: both commands, the control and each side's control sign, so a rebind is a new pair.
    function pairKey(p) {
        return p.a.command + "|" + p.b.command + "|" + p.control + "|" + (p.signA || "") + "|" + (p.signB || "")
    }
    function _isKept(p) {
        return (accepted || []).indexOf(pairKey(p)) >= 0
    }
    function _shownName(p) {
        return p.a.name + " / " + p.b.name
    }
    function _find(list, row) {
        for (var i = 0; i < list.length; i++)
            if (pairKey(list[i]) === row || _shownName(list[i]) === row)
                return list[i]
        return null
    }

    readonly property var _open: (pairs || []).filter(p => !_isKept(p))
    readonly property var _kept: (pairs || []).filter(p => _isKept(p))
    readonly property int openCount: _open.length
    readonly property int keptCount: _kept.length
    readonly property int unboundCount: (unbound || []).length
    // The Accepted tab's number: the kept pairs and the accepted unbound commands together.
    readonly property int acceptedCount: keptCount + unboundCount

    // The pair named by its two commands' names ("A / B") or by its key, and keep it.
    function keepBoth(row) {
        var p = _find(_open, row)
        if (!p)
            return false
        keep(pairKey(p))
        return true
    }
    function undoKeep(row) {
        var p = _find(_kept, row)
        if (!p)
            return false
        undo(pairKey(p))
        return true
    }
    function pairNames() {
        return _open.map(_shownName)
    }
    function acceptedNames() {
        return _kept.map(_shownName)
    }
    function unboundNames() {
        return (unbound || []).map(u => u.name)
    }
    // Undo the accepted unbound command with this shown name (or id).
    function undoUnboundRow(row) {
        var key = String(row).toLowerCase()
        var list = unbound || []
        for (var i = 0; i < list.length; i++)
            if (String(list[i].name).toLowerCase() === key || list[i].command === row) {
                undoUnbound(list[i].command)
                return true
            }
        return false
    }

    readonly property var _rows: _acceptedMode ? _kept : _open

    function _area(side) {
        return side.areaName || side.area || ""
    }

    // The shared situation in plain words: the pair's context, else the two areas' names.
    function _context(p) {
        if (p.context)
            return p.context
        var x = _area(p.a), y = _area(p.b)
        return x === y || !y ? x : (!x ? y : qsTr("%1 and %2").arg(x).arg(y))
    }

    readonly property string _summary: _acceptedMode
        ? qsTr("ACCEPTED CONFLICTS (%1)").arg(_rows.length)
        : _rows.length === 0
        ? qsTr("No key does two things at the same moment.")
        : _rows.length === 1
            ? qsTr("1 key does two things at the same moment. Pressing one does both.")
            : qsTr("%1 keys do two things at the same moment. Pressing one does both.").arg(_rows.length)

    implicitHeight: Style.dp(200)

    ColumnLayout {
        anchors.fill: parent
        spacing: Style.dp(14)

        ColumnLayout {
            Layout.fillWidth: true
            spacing: Style.dp(2)
            Label {
                objectName: "eliteConflictsSummary"
                Layout.fillWidth: true
                text: _root._summary
                textFormat: Text.PlainText
                wrapMode: Text.WordWrap
                font.bold: _root._acceptedMode
                color: Style.fgStrong
            }
            Label {
                objectName: "eliteConflictsNote"
                Layout.fillWidth: true
                text: _root._acceptedMode
                    ? (_root._rows.length > 0 ? "" : qsTr("No accepted conflicts."))
                    : qsTr("Keys shared between different situations (W for UI Panel Up and Move Forward) are normal in Elite and are not listed.")
                visible: text !== ""
                textFormat: Text.PlainText
                wrapMode: Text.WordWrap
                color: Style.fgMuted
            }
        }

        ListView {
            id: _list
            objectName: "eliteConflictsList"
            Layout.fillWidth: true
            Layout.fillHeight: true
            visible: _root._rows.length > 0 || _root._acceptedMode
            clip: true
            spacing: Style.dp(16)
            boundsBehavior: Flickable.StopAtBounds
            model: _root._rows
            ListWheel { target: _list }  // S44
            ScrollBar.vertical: ScrollBar {}

            // The second section of the Accepted tab (S53): commands left without a key.
            footer: Item {
                id: _foot
                objectName: "eliteUnboundSection"
                visible: _root._acceptedMode
                width: _list.width - Style.dp(14)
                height: visible ? _ucol.implicitHeight + Style.dp(16) : 0
                ColumnLayout {
                    id: _ucol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.topMargin: Style.dp(16)
                    spacing: Style.dp(8)
                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 1
                        color: Style.line
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Style.dp(14)
                        Label {
                            objectName: "eliteUnboundHeading"
                            text: qsTr("ACCEPTED NOT BOUND (%1)").arg(_root.unboundCount)
                            textFormat: Text.PlainText
                            font.bold: true
                            color: Style.fgStrong
                        }
                        Label {
                            objectName: "eliteUnboundNote"
                            Layout.fillWidth: true
                            text: qsTr("Commands you chose to leave without a key. They don't count in Not bound.")
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            color: Style.fgMuted
                        }
                    }
                    Label {
                        objectName: "eliteUnboundEmpty"
                        visible: _root.unboundCount === 0
                        text: qsTr("No commands accepted as Not bound.")
                        textFormat: Text.PlainText
                        color: Style.fgMuted
                    }
                    Repeater {
                        model: _root.unbound || []
                        delegate: Rectangle {
                            id: _urow
                            required property var modelData
                            required property int index
                            objectName: "eliteUnboundRow_" + index
                            Layout.fillWidth: true
                            implicitHeight: _urowLay.implicitHeight + Style.dp(16)
                            color: Style.bgCard
                            border.color: Style.line
                            radius: Style.dp(4)
                            RowLayout {
                                id: _urowLay
                                anchors.fill: parent
                                anchors.leftMargin: Style.dp(14)
                                anchors.rightMargin: Style.dp(14)
                                spacing: Style.dp(10)
                                RowLayout {
                                    Layout.preferredWidth: parent.width * 0.5
                                    Layout.maximumWidth: parent.width * 0.5
                                    spacing: Style.dp(8)
                                    Label {
                                        objectName: "eliteUnboundName_" + _urow.index
                                        text: _urow.modelData.name
                                        textFormat: Text.PlainText
                                        elide: Text.ElideRight
                                        Layout.maximumWidth: parent.width * 0.7
                                        color: Style.fg
                                    }
                                    Label {
                                        objectName: "eliteUnboundArea_" + _urow.index
                                        Layout.fillWidth: true
                                        text: qsTr("(%1 / %2)").arg(_urow.modelData.areaName || _urow.modelData.area)
                                                  .arg(_urow.modelData.group)
                                        textFormat: Text.PlainText
                                        elide: Text.ElideRight
                                        color: Style.fgMuted
                                    }
                                }
                                Button {
                                    objectName: "eliteUnboundGo_" + _urow.index
                                    actionId: "plugin.eliteDangerous.conflict.goTo"
                                    flat: true
                                    text: qsTr("Go to")
                                    Accessible.name: qsTr("Go to %1").arg(_urow.modelData.name)
                                    contentItem: Label {
                                        text: parent.text
                                        color: Style.link
                                        horizontalAlignment: Text.AlignHCenter
                                        verticalAlignment: Text.AlignVCenter
                                    }
                                    onClicked: _root.goTo(_urow.modelData.command)
                                }
                                Item { Layout.fillWidth: true }
                                Button {
                                    objectName: "eliteUnboundUndo_" + _urow.index
                                    actionId: "plugin.eliteDangerous.unbound.undo"
                                    flat: true
                                    text: qsTr("Undo")
                                    Accessible.name: qsTr("Undo accepting %1 as not bound").arg(_urow.modelData.name)
                                    contentItem: Label {
                                        text: parent.text
                                        color: Style.link
                                        horizontalAlignment: Text.AlignHCenter
                                        verticalAlignment: Text.AlignVCenter
                                    }
                                    onClicked: _conflictsCode.undoUnbound(_urow.modelData.command)
                                }
                            }
                        }
                    }
                }
            }

            delegate: Rectangle {
                id: _item
                required property var modelData
                required property int index
                objectName: "eliteConflictRow_" + index
                width: _list.width - Style.dp(14)
                implicitHeight: _col.implicitHeight + Style.dp(28)
                height: implicitHeight
                color: Style.bgCard
                border.color: Style.line
                radius: Style.dp(4)

                ColumnLayout {
                    id: _col
                    anchors.fill: parent
                    anchors.margins: Style.dp(14)
                    spacing: Style.dp(10)

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Style.dp(12)
                        Rectangle {
                            objectName: "eliteConflictKey_" + _item.index
                            implicitWidth: _keyLabel.implicitWidth + Style.dp(20)
                            implicitHeight: _keyLabel.implicitHeight + Style.dp(10)
                            color: Style.bgWell
                            border.color: Style.fgStrong
                            radius: Style.dp(4)
                            Label {
                                id: _keyLabel
                                anchors.centerIn: parent
                                text: _item.modelData.control
                                textFormat: Text.PlainText
                                font.bold: true
                                color: Style.fgStrong
                            }
                        }
                        Label {
                            objectName: "eliteConflictContext_" + _item.index
                            Layout.fillWidth: true
                            text: _root._context(_item.modelData)
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            color: Style.fgMuted
                        }
                        Button {
                            objectName: "eliteConflictKeep_" + _item.index
                            visible: !_root._acceptedMode
                            actionId: "plugin.eliteDangerous.conflict.keepBoth"
                            text: qsTr("Keep Both")
                            onClicked: _root.keepBoth(_root.pairKey(_item.modelData))
                        }
                        Label {
                            objectName: "eliteConflictAccepted_" + _item.index
                            visible: _root._acceptedMode
                            text: qsTr("Accepted: you keep both")
                            textFormat: Text.PlainText
                            color: Style.okText
                        }
                        Button {
                            objectName: "eliteConflictUndo_" + _item.index
                            visible: _root._acceptedMode
                            actionId: "plugin.eliteDangerous.conflict.undoKeep"
                            flat: true
                            text: qsTr("Undo")
                            contentItem: Label {
                                text: parent.text
                                color: Style.link
                                horizontalAlignment: Text.AlignHCenter
                                verticalAlignment: Text.AlignVCenter
                            }
                            onClicked: _root.undoKeep(_root.pairKey(_item.modelData))
                        }
                    }

                    Repeater {
                        model: [
                            {side: _item.modelData.a, tag: "A"},
                            {side: _item.modelData.b, tag: "B"}
                        ]
                        delegate: RowLayout {
                            id: _cmd
                            required property var modelData
                            Layout.fillWidth: true
                            Layout.leftMargin: Style.dp(8)
                            spacing: Style.dp(10)
                            RowLayout {
                                // One fixed column, so every Go to and Change button lines up (the approved picture).
                                Layout.preferredWidth: _col.width * 0.4
                                Layout.minimumWidth: _col.width * 0.4
                                Layout.maximumWidth: _col.width * 0.4
                                spacing: Style.dp(8)
                                Label {
                                    Layout.fillWidth: false
                                    Layout.maximumWidth: parent.width * 0.7
                                    text: _cmd.modelData.side.name
                                    textFormat: Text.PlainText
                                    elide: Text.ElideRight
                                    color: Style.fg
                                }
                                Label {
                                    objectName: "eliteConflictArea" + _cmd.modelData.tag + "_" + _item.index
                                    Layout.fillWidth: true
                                    visible: text !== ""
                                    text: _root._area(_cmd.modelData.side)
                                          ? qsTr("(%1)").arg(_root._area(_cmd.modelData.side)) : ""
                                    textFormat: Text.PlainText
                                    elide: Text.ElideRight
                                    color: Style.fgMuted
                                }
                            }
                            Button {
                                objectName: "eliteConflictGo" + _cmd.modelData.tag + "_" + _item.index
                                actionId: "plugin.eliteDangerous.conflict.goTo"
                                flat: true
                                text: qsTr("Go to")
                                Accessible.name: qsTr("Go to %1").arg(_cmd.modelData.side.name)
                                contentItem: Label {
                                    text: parent.text
                                    color: Style.link
                                    horizontalAlignment: Text.AlignHCenter
                                    verticalAlignment: Text.AlignVCenter
                                }
                                onClicked: _root.goTo(_cmd.modelData.side.command)
                            }
                            Button {
                                visible: !_root._acceptedMode
                                objectName: "eliteConflictChange" + _cmd.modelData.tag + "_" + _item.index
                                actionId: "plugin.eliteDangerous.conflict.change"
                                text: qsTr("Change %1").arg(_cmd.modelData.side.name)
                                onClicked: _root.change(_cmd.modelData.side.command)
                            }
                            Item { Layout.fillWidth: true }
                        }
                    }
                }
            }
        }

        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true
            visible: _root._rows.length === 0
        }
    }
}
