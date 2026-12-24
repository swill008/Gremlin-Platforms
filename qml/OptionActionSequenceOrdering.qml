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
import "window_actions.js" as WindowActions

// Options → Actions → Add Action Menu: which actions the menu offers, under
// the same headings it uses (the action registry's), in two columns. Dragging an
// action by its handle reorders it among its own kind; the other actions
// keep their places (ActionSequenceOrdering.moveAmong).
Item {
    id: _root

    implicitHeight: _content.implicitHeight
    implicitWidth: _content.implicitWidth

    // The registry of kinds (3.10): each kind's name and heading, and the headings in
    // order with their titles. A stored name no kind has reads as "other".
    readonly property ActionRegistry _registry: ActionRegistry {}
    readonly property var _headings: JSON.parse(_registry.headingsJson)
    readonly property var _headingOfName: {
        var out = {}
        var kinds = JSON.parse(_registry.kindsJson)
        for (var i = 0; i < kinds.length; i++)
            out[kinds[i].name] = kinds[i].heading
        return out
    }
    function headingOf(name) {
        return _headingOfName[name] || "other"
    }
    function titleOf(heading) {
        for (var i = 0; i < _headings.length; i++) {
            if (_headings[i].heading === heading)
                return _headings[i].title
        }
        return ""
    }
    // The two columns: the first two headings on the left, the last two on the right.
    readonly property var _columns: [
        _headings.slice(0, 2).map(function(h) { return h.heading }),
        _headings.slice(2, 4).map(function(h) { return h.heading })
    ]


    // Declared actions (13 S119-S125), added under the hosting window's owner
    // (a window that shows this page gives its owner token as actionOwner).
    readonly property string _own: Window.window && Window.window.actionOwner
        ? Window.window.actionOwner + "/optionActionOrder" : ""
    readonly property var _runs: ({
        "options.actionOrder.reset": function(a) { _data.resetDefaults() },
        "options.actionOrder.show": function(a) {
            _data.setShown(_root._indexOf(a.row), !!a.shown)
        },
        "options.actionOrder.move": function(a) {
            var from = _root._indexOf(a.row)
            var before = a.before ? _root._indexOf(a.before) : -1
            _data.moveAmong(_root.rowsOf(_root.headingOf(_root.nameAt(from))), from, before)
        }
    })
    // A click runs its declared action; with no hosting owner, its own code.
    Component.onCompleted: {
        if (_own !== "")
            Commands.defineActions(_own, [
                { id: "options.actionOrder.reset", text: "Reset to Defaults",
                  run: _runs["options.actionOrder.reset"] },
                { id: "options.actionOrder.show", text: "Show or hide an action",
                  args: [{ name: "row", type: "string", required: true,
                           about: "The action's shown name.", choices: function() { return _root._names() } },
                         { name: "shown", type: "bool", required: true,
                           about: "True to offer the action, false to hide it." }],
                  enabled: function(a) { return _root._indexOf(a.row) >= 0 },
                  reason: function(a) { return "No action called " + a.row + "." },
                  checked: function() { return false },
                  run: _runs["options.actionOrder.show"] },
                { id: "options.actionOrder.move", text: "Move an action",
                  args: [{ name: "row", type: "string", required: true,
                           about: "The action's shown name.", choices: function() { return _root._names() } },
                         { name: "before", type: "string", required: false,
                           about: "The action of the same kind it goes in front of; empty puts it last." }],
                  enabled: function(a) { return _root._indexOf(a.row) >= 0 },
                  reason: function(a) { return "No action called " + a.row + "." },
                  run: _runs["options.actionOrder.move"] }
            ])
    }
    Component.onDestruction: {
        if (_own !== "")
            Commands.removeOwner(_own)
    }

    // The shown names of the stored actions, and the row of one (-1 none).
    function _names() {
        var out = []
        for (var i = 0; i < _data.rowCount(); i++)
            out.push(nameAt(i))
        return out
    }
    function _indexOf(name) {
        var n = String(name || "").toLowerCase()
        for (var i = 0; i < _data.rowCount(); i++)
            if (nameAt(i).toLowerCase() === n)
                return i
        return -1
    }

    // The Rust ActionSequenceOrdering (Gremlin.Backend); it lives as long as this row.
    readonly property ActionSequenceOrdering _data: ActionSequenceOrdering {}

    // Bumped whenever the stored list changes, so the groups re-read it.
    property int _rev: 0
    Connections {
        target: _data
        function onLayoutChanged() { _root._rev++ }
        function onModelReset() { _root._rev++ }
        function onDataChanged() { _root._rev++ }
    }

    // UserRole + 1 name, + 2 shown (ActionSequenceOrdering).
    function nameAt(row) { return String(_data.data(_data.index(row, 0), Qt.UserRole + 1)) }
    function shownAt(row) { return !!_data.data(_data.index(row, 0), Qt.UserRole + 2) }

    // The stored rows of one kind, in their order.
    function rowsOf(kind) {
        _rev
        var out = []
        for (var i = 0; i < _data.rowCount(); i++) {
            var name = nameAt(i)
            if (headingOf(name) === kind)
                out.push(i)
        }
        return out
    }

    readonly property var _counts: {
        _rev
        var shown = 0
        var all = 0
        for (var i = 0; i < _data.rowCount(); i++) {
            all++
            if (shownAt(i))
                shown++
        }
        return { shown: shown, all: all }
    }

    // The row being dragged and where it would go (a row of its kind, or -1
    // for after the last one).
    property int _dragRow: -1
    property int _dropBefore: -1
    property string _dragKind: ""

    ColumnLayout {
        id: _content
        anchors.left: parent.left
        anchors.right: parent.right
        spacing: Style.dp(6)

        Label {
            text: _root._counts.shown + " of " + _root._counts.all + " offered"
            color: Style.fgMuted
            font.pixelSize: Style.dp(12)
        }

        GridLayout {
            Layout.fillWidth: true
            columns: 2
            columnSpacing: Style.dp(40)
            rowSpacing: 0

            Repeater {
                // The first two headings on the left, the rest on the right.
                model: _root._columns

                ColumnLayout {
                    required property var modelData
                    Layout.alignment: Qt.AlignTop
                    Layout.fillWidth: true
                    spacing: 0

                    Repeater {
                        model: parent.modelData
                        delegate: _kindGroup
                    }
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            Item { Layout.fillWidth: true }
            Button {
                actionId: "options.actionOrder.reset"
                text: "Reset to Defaults"
                onClicked: WindowActions.act(_root._own, _root._runs, "options.actionOrder.reset")
            }
        }
    }

    Component {
        id: _kindGroup

        ColumnLayout {
            id: _group

            required property string modelData
            readonly property string kind: modelData
            readonly property var rows: _root.rowsOf(kind)

            visible: rows.length > 0
            spacing: 0

            Label {
                Layout.topMargin: Style.dp(6)
                text: _root.titleOf(_group.kind)
                color: Style.fgMuted
                font.pixelSize: Style.dp(12)
            }

            ColumnLayout {
                id: _list
                spacing: 0

                Repeater {
                    model: _group.rows

                    RowLayout {
                        id: _row

                        required property int modelData
                        readonly property int row: modelData

                        spacing: Style.dp(6)

                        // Where a drop before this row would land.
                        Rectangle {
                            Layout.preferredWidth: Style.dp(3)
                            Layout.preferredHeight: Style.dp(18)
                            color: _root._dragKind === _group.kind && _root._dropBefore === _row.row
                                ? Style.accent : "transparent"
                        }

                        Label {
                            text: ""
                            font.family: Style.iconFont
                            color: Style.fgMuted

                            MouseArea {
                                property string actionId: "options.actionOrder.move"
                                anchors.fill: parent
                                anchors.margins: -Style.dp(4)
                                cursorShape: Qt.SizeVerCursor
                                preventStealing: true

                                onPressed: {
                                    _root._dragRow = _row.row
                                    _root._dragKind = _group.kind
                                    _root._dropBefore = _row.row
                                }
                                onPositionChanged: (mouse) => {
                                    var p = mapToItem(_list, mouse.x, mouse.y)
                                    var before = -1
                                    var kids = _list.children
                                    for (var i = 0; i < kids.length; i++) {
                                        var k = kids[i]
                                        if (k.row === undefined)
                                            continue
                                        if (p.y < k.y + k.height / 2) {
                                            before = k.row
                                            break
                                        }
                                    }
                                    _root._dropBefore = before
                                }
                                onReleased: {
                                    WindowActions.act(_root._own, _root._runs, "options.actionOrder.move", {
                                        row: _root.nameAt(_root._dragRow),
                                        before: _root._dropBefore >= 0 ? _root.nameAt(_root._dropBefore) : ""
                                    })
                                    _root._dragRow = -1
                                    _root._dragKind = ""
                                }
                                onCanceled: {
                                    _root._dragRow = -1
                                    _root._dragKind = ""
                                }
                            }
                        }

                        CheckBox {
                            actionId: "options.actionOrder.show"
                            text: _root.nameAt(_row.row)
                            checked: { _root._rev; return _root.shownAt(_row.row) }
                            font.pixelSize: Style.dp(13)
                            padding: Style.dp(2)
                            onToggled: WindowActions.act(_root._own, _root._runs, "options.actionOrder.show", {
                                row: _root.nameAt(_row.row), shown: checked })
                        }
                    }
                }

                // A drop after the last action of this kind.
                Rectangle {
                    Layout.leftMargin: 0
                    Layout.preferredWidth: Style.dp(120)
                    Layout.preferredHeight: Style.dp(2)
                    color: _root._dragKind === _group.kind && _root._dropBefore === -1
                        ? Style.accent : "transparent"
                }
            }
        }
    }
}
