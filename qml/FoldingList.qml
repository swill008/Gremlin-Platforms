// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// 15 S8 (CONTRACT section 5): a long list in folding groups. A ListView over rows
//   { group, groupCount, groupSummary, ...your own fields }
// in the order they are to show; a group's rows are the ones with the same `group`, next to each
// other. Each group has a heading (name, count, summary, a fold mark; click or Enter folds it);
// the heading of the group at the top stays in view while its rows scroll. Open All and Close All
// sit above the list. A folded group's rows are not in the list at all, and the ListView makes
// only the rows in view.
//
//   FoldingList {
//       rows: [{ group: "Flight Rotation", groupCount: 12, groupSummary: "3 bound", name: "Yaw Left" }, ...]
//       rowDelegate: Component { Label { property var row; property int rowIndex; text: row.name } }
//   }
//
// The row component's root declares `property var row` and `property int rowIndex`; the list sets
// them. Folded groups are kept when `rows` changes (a refresh doesn't reopen them).

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style

Item {
    id: _root

    property var rows: []
    property Component rowDelegate: null
    // Groups not yet opened or closed by the user start closed when true.
    property bool startFolded: false
    // Shown when there are no rows.
    property string emptyText: ""
    property alias view: _view

    implicitWidth: Style.dp(300)
    implicitHeight: Style.dp(300)

    // Group name -> true (folded) or false; groups not in it follow startFolded.
    property var _folded: ({})

    readonly property var _groups: {
        var order = []
        var info = {}
        for (var i = 0; i < rows.length; i++) {
            var g = String(rows[i].group || "")
            if (!info[g]) {
                info[g] = { name: g, count: 0, summary: "" }
                order.push(g)
            }
            info[g].count += 1
            if (rows[i].groupCount !== undefined)
                info[g].count = rows[i].groupCount
            if (rows[i].groupSummary !== undefined && String(rows[i].groupSummary).length > 0)
                info[g].summary = String(rows[i].groupSummary)
        }
        return order.map(function(g) { return info[g] })
    }

    function isFolded(group) {
        return _folded[group] !== undefined ? _folded[group] : startFolded
    }

    function setFolded(group, on) {
        var next = Object.assign({}, _folded)
        next[group] = on
        _folded = next
    }

    function toggle(group) {
        setFolded(group, !isFolded(group))
    }

    function openAll() {
        var next = {}
        for (var i = 0; i < _groups.length; i++)
            next[_groups[i].name] = false
        _folded = next
    }

    function closeAll() {
        var next = {}
        for (var i = 0; i < _groups.length; i++)
            next[_groups[i].name] = true
        _folded = next
    }

    // The flat list the view shows: a heading entry per group, then its rows unless folded.
    readonly property var _flat: {
        var out = []
        var meta = {}
        for (var k = 0; k < _groups.length; k++)
            meta[_groups[k].name] = _groups[k]
        var last = null
        for (var i = 0; i < rows.length; i++) {
            var g = String(rows[i].group || "")
            if (g !== last) {
                out.push({ kind: "group", group: g, info: meta[g], folded: isFolded(g) })
                last = g
            }
            if (!isFolded(g))
                out.push({ kind: "row", group: g, row: rows[i], rowIndex: i })
        }
        return out
    }

    // The group at the top of the view, for the heading that stays in view.
    readonly property var _topEntry: {
        _view.contentY
        if (_flat.length === 0)
            return null
        var i = _view.indexAt(1, _view.contentY + 1)
        return i >= 0 && i < _flat.length ? _flat[i] : null
    }

    component GroupHeading: Rectangle {
        id: _h
        property var entry: null
        signal toggled()

        implicitHeight: Style.dp(34)
        color: Style.bgWell
        activeFocusOnTab: true
        Accessible.role: Accessible.Button
        Accessible.name: entry ? entry.group + (entry.folded ? ", closed" : ", open") : ""

        Rectangle { width: parent.width; height: 1; color: Style.line; anchors.bottom: parent.bottom }

        Keys.onReturnPressed: _h.toggled()
        Keys.onEnterPressed: _h.toggled()
        Keys.onSpacePressed: _h.toggled()

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: Style.dp(10)
            anchors.rightMargin: Style.dp(10)
            spacing: Style.dp(8)

            Text {
                text: _h.entry && _h.entry.folded ? "\uF285" : "\uF282"
                font.family: Style.iconFont
                font.pixelSize: Style.dp(12)
                color: Style.fgMuted
            }
            Label {
                Layout.fillWidth: true
                text: _h.entry ? _h.entry.group : ""
                textFormat: Text.PlainText
                elide: Text.ElideRight
                font.bold: true
                color: Style.fgStrong
            }
            Label {
                visible: _h.entry && _h.entry.info && _h.entry.info.summary.length > 0
                text: _h.entry && _h.entry.info ? _h.entry.info.summary : ""
                font.pixelSize: Style.dp(12)
                color: Style.fgMuted
            }
            Label {
                text: _h.entry && _h.entry.info ? String(_h.entry.info.count) : ""
                font.pixelSize: Style.dp(12)
                color: Style.fgMuted
            }
        }

        Rectangle {
            anchors.fill: parent
            color: "transparent"
            border.color: Style.fgStrong
            border.width: 2
            visible: _h.activeFocus
        }

        TapHandler { onTapped: { _h.forceActiveFocus(); _h.toggled() } }
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: Style.dp(6)

        RowLayout {
            Layout.fillWidth: true
            visible: _root._groups.length > 1
            spacing: Style.dp(6)
            Button {
                objectName: "foldingOpenAll"
                text: "Open All"
                onClicked: _root.openAll()
            }
            Button {
                objectName: "foldingCloseAll"
                text: "Close All"
                onClicked: _root.closeAll()
            }
            Item { Layout.fillWidth: true }
        }

        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true

            ListView {
                id: _view
                objectName: "foldingListView"
                anchors.fill: parent
                clip: true
                model: _root._flat
                boundsBehavior: Flickable.StopAtBounds
                ScrollBar.vertical: ScrollBar {}

                delegate: Item {
                    id: _cell
                    required property var modelData
                    width: ListView.view ? ListView.view.width : 0
                    height: modelData.kind === "group" ? _heading.implicitHeight : _row.rowHeight

                    GroupHeading {
                        id: _heading
                        visible: _cell.modelData.kind === "group"
                        width: parent.width
                        entry: _cell.modelData
                        onToggled: _root.toggle(_cell.modelData.group)
                    }

                    Loader {
                        id: _row
                        visible: _cell.modelData.kind === "row"
                        width: parent.width
                        sourceComponent: _cell.modelData.kind === "row" ? _root.rowDelegate : null
                        readonly property real rowHeight: item ? item.implicitHeight : 0
                    }

                    Binding {
                        target: _row.item
                        property: "row"
                        value: _cell.modelData.row
                        when: _row.item !== null && _cell.modelData.kind === "row"
                    }
                    Binding {
                        target: _row.item
                        property: "rowIndex"
                        value: _cell.modelData.rowIndex
                        when: _row.item !== null && _cell.modelData.kind === "row"
                    }
                }
            }

            // The heading of the group at the top, while its own heading has scrolled away.
            GroupHeading {
                objectName: "foldingStickyHeading"
                width: _view.width
                z: 2
                visible: _view.contentY > 0 && !!_root._topEntry && _root._topEntry.kind !== "group"
                entry: _root._topEntry ? { group: _root._topEntry.group,
                                           folded: false,
                                           info: _root._groups.find(g => g.name === _root._topEntry.group) } : null
                onToggled: if (_root._topEntry) _root.toggle(_root._topEntry.group)
            }

            Label {
                anchors.centerIn: parent
                visible: _root.rows.length === 0 && _root.emptyText.length > 0
                text: _root.emptyText
                color: Style.fgMuted
            }
        }
    }
}
