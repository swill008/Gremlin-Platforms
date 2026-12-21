// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Compare in the Library's details (10 S79): a configuration beside another one of the device
// (the active one, as the stick has it now, at first). To look only.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Style

ColumnLayout {
    id: _view

    required property var lib
    property var details: null
    // The tab is shown: only then is anything read.
    property bool active: false
    property bool narrow: false

    // [{key, title, active}]; on the active configuration its own edits come first (key "now").
    property var _others: []
    property string _other: ""
    // The comparison's answer; null until it is there.
    property var _answer: null
    property int _ticket: 0
    property string _leftTitle: ""
    property string _rightTitle: ""
    property string _for: ""

    spacing: Style.dp(8)

    // library.compare.onlyDifferent: the box's own state.
    function setOnlyDifferent(on) { _only.checked = on }

    onActiveChanged: reload()
    onDetailsChanged: _clear()

    // Another configuration: its own comparison, from the start.
    function _clear() {
        var key = details ? (details.key || "") : ""
        if (_for === key)
            return
        _for = key
        _other = ""
        _answer = null
        _ticket = 0
    }

    // The tab was shown, or the selection or the Library changed.
    function reload() {
        if (!active || !lib || !details || details.kind !== "setup")
            return
        _clear()
        var all = lib.configurationsOf(details.deviceKey)
        var list = []
        if (details.active === true)
            list.push({ key: "now", title: "Your edits", active: false })
        for (var i = 0; i < all.length; i++)
            if (all[i].key !== details.key)
                list.push({ key: all[i].key, title: all[i].title, active: all[i].active === true })
        _others = list
        if (!list.some(o => o.key === _other)) {
            var first = list.find(o => o.key === "now" || o.active) || list[0]
            _other = first ? first.key : ""
        }
        _ask()
    }

    // The active configuration stands for the stick as it is now, on the left.
    function _ask() {
        var other = _others.find(o => o.key === _other)
        if (!other) {
            _answer = null
            return
        }
        var now = "now:" + details.deviceKey
        var left = other.key
        var right = details.key
        _leftTitle = other.title
        _rightTitle = details.title
        if (other.key === "now") {
            left = details.key
            right = now
            _leftTitle = details.title + " (saved)"
            _rightTitle = details.title + " (now)"
        } else if (other.active) {
            left = now
            _leftTitle = other.title + " (now)"
        } else if (details.active === true) {
            left = now
            right = other.key
            _leftTitle = details.title + " (now)"
            _rightTitle = other.title
        }
        _ticket = lib.compare(left, right)
    }

    Connections {
        target: _view.lib
        function onResult(res) {
            if (res.op !== "compare" || res.ticket !== _view._ticket)
                return
            // Read again with nothing new: the list stays as it is.
            var got = JSON.parse(JSON.stringify(res))
            delete got.ticket
            if (JSON.stringify(got) !== JSON.stringify(_view._answer))
                _view._answer = got
        }
    }

    // One flat list, so only the rows in view are made.
    readonly property var _rows: {
        var out = []
        for (var section of (_answer && _answer.sections ? _answer.sections : [])) {
            var different = section.rows.filter(r => r.change !== "same")
            var list = _only.checked ? different : section.rows
            if (!list.length)
                continue
            out.push({ kind: "section", text: section.title,
                       note: different.length === 1 ? "1 difference" : different.length + " differences" })
            for (var i = 0; i < list.length; i++)
                out.push(Object.assign({ kind: "row", first: i === 0, last: i === list.length - 1 }, list[i]))
        }
        return out
    }
    // Rows read again keep the list where it is.
    on_RowsChanged: {
        var at = _list.contentY
        _list.model = _rows
        _list.forceLayout()
        _list.contentY = at
        _list.returnToBounds()
    }
    Component.onCompleted: _list.model = _rows
    readonly property var _pills: ({
        "changed": ["Changed", "warn"], "added": ["Added", "ok"], "removed": ["Removed", "danger"]
    })

    GridLayout {
        Layout.fillWidth: true
        columns: _view.narrow ? 2 : 4
        columnSpacing: Style.dp(14)
        rowSpacing: Style.dp(6)
        Label { text: "Compare with"; font.bold: true; color: Style.fg }
        ComboBox {
            objectName: "libraryCompareWith"
            Layout.fillWidth: _view.narrow
            Layout.preferredWidth: Style.dp(300)
            enabled: _view._others.length > 0
            model: _view._others.map(o => o.title + (o.active ? " (active)" : ""))
            currentIndex: _view._others.findIndex(o => o.key === _view._other)
            onActivated: (index) => {
                _view._other = _view._others[index].key
                _view._answer = null
                _view._ask()
            }
        }
        CheckBox {
            id: _only
            objectName: "libraryOnlyDifferent"
            property string actionId: "library.compare.onlyDifferent"
            onToggled: Window.window.act(actionId, { checked: checked })
            Layout.columnSpan: _view.narrow ? 2 : 1
            text: "Only what's different"
            checked: true
        }
        Item { visible: !_view.narrow; Layout.fillWidth: true }
    }

    // The two sides' names, over their columns.
    RowLayout {
        visible: !_view.narrow && _list.count > 0
        Layout.fillWidth: true
        Layout.leftMargin: Style.dp(10)
        // The scroll bar's room, and the tags' column with its margins.
        Layout.rightMargin: Style.dp(14 + 8 + 72 + 10)
        spacing: Style.dp(10)
        Item { Layout.fillWidth: true; Layout.preferredWidth: Style.dp(300) }
        Label {
            Layout.fillWidth: true
            Layout.preferredWidth: Style.dp(260)
            text: _view._leftTitle
            textFormat: Text.PlainText
            elide: Text.ElideRight
            font.bold: true
            color: Style.fg
        }
        Label {
            Layout.fillWidth: true
            Layout.preferredWidth: Style.dp(260)
            text: _view._rightTitle
            textFormat: Text.PlainText
            elide: Text.ElideRight
            font.bold: true
            color: Style.fg
        }
    }

    Item {
        Layout.fillWidth: true
        Layout.fillHeight: true

        EmptyState {
            anchors.fill: parent
            visible: text.length > 0 && _list.count === 0
            text: !_view._others.length ? "This device has no other configuration to compare with."
                : !_view._answer ? ""
                : _view._answer.ok === false ? (_view._answer.error || "")
                : "There's no difference between them."
        }

        ListView {
            id: _list
            objectName: "libraryCompareList"
            anchors.fill: parent
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            spacing: -1
            ScrollBar.vertical: ScrollBar {
                policy: _list.contentHeight > _list.height ? ScrollBar.AlwaysOn : ScrollBar.AsNeeded
            }

            delegate: Item {
                id: _item
                required property var modelData
                required property int index
                readonly property bool isRow: modelData.kind === "row"
                readonly property var pill: _view._pills[modelData.change] || null
                width: _list.width - Style.dp(14)
                height: !isRow ? Style.dp(index === 0 ? 20 : 36)
                    : _view.narrow ? Style.dp(72) : Style.dp(30)

                LibraryCard.CardHeading {
                    visible: !_item.isRow
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    anchors.bottomMargin: Style.dp(4)
                    text: _item.modelData.text || ""
                    note: _item.modelData.note || ""
                }

                LibraryCard.CardFrame {
                    visible: _item.isRow
                    anchors.fill: parent
                    first: _item.modelData.first === true
                    last: _item.modelData.last === true

                    // Narrow: the name, then each side on its own line.
                    GridLayout {
                        anchors.left: parent.left
                        anchors.right: _tag.left
                        anchors.top: parent.top
                        anchors.bottom: parent.bottom
                        anchors.topMargin: _view.narrow ? Style.dp(4) : 0
                        anchors.bottomMargin: _view.narrow ? Style.dp(5) : 0
                        anchors.leftMargin: Style.dp(10)
                        anchors.rightMargin: Style.dp(10)
                        columns: _view.narrow ? 1 : 3
                        columnSpacing: Style.dp(10)
                        rowSpacing: 0
                        Label {
                            Layout.fillWidth: true
                            Layout.preferredWidth: Style.dp(300)
                            text: _item.modelData.name || ""
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            font.bold: true
                            color: Style.fgStrong
                        }
                        Label {
                            id: _leftText
                            Layout.fillWidth: true
                            Layout.preferredWidth: Style.dp(260)
                            text: (_view.narrow ? _view._leftTitle + ": " : "") + (_item.modelData.left || "—")
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            color: Style.fgMuted
                            HoverHandler { id: _leftHover }
                            ToolTip.visible: _leftHover.hovered && _leftText.truncated
                            ToolTip.text: _leftText.text
                        }
                        Label {
                            id: _rightText
                            Layout.fillWidth: true
                            Layout.preferredWidth: Style.dp(260)
                            text: (_view.narrow ? _view._rightTitle + ": " : "") + (_item.modelData.right || "—")
                            textFormat: Text.PlainText
                            elide: Text.ElideRight
                            color: Style.fg
                            HoverHandler { id: _rightHover }
                            ToolTip.visible: _rightHover.hovered && _rightText.truncated
                            ToolTip.text: _rightText.text
                        }
                    }
                    Item {
                        id: _tag
                        anchors.right: parent.right
                        anchors.rightMargin: Style.dp(8)
                        anchors.verticalCenter: parent.verticalCenter
                        width: Style.dp(72)
                        height: Style.dp(20)
                        StatePill {
                            anchors.right: parent.right
                            visible: _item.pill !== null
                            text: _item.pill ? _item.pill[0] : ""
                            tone: _item.pill ? _item.pill[1] : "soft"
                        }
                    }
                }
            }

            footer: Label {
                width: _list.width - Style.dp(14)
                visible: text.length > 0 && _list.count > 0
                topPadding: Style.dp(10)
                leftPadding: Style.dp(2)
                wrapMode: Text.Wrap
                text: _view._answer && _view._answer.same ? _view._answer.same.join(" ") : ""
                font.pixelSize: Style.dp(12)
                color: Style.fgMuted
            }
        }
    }
}
