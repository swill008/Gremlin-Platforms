// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Bindings in the Library's details (10 S79): every bound input by mode, with a find box and a
// mode choice. To look only.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Style

ColumnLayout {
    id: _view

    property var contents: null
    property bool narrow: false
    // The line under the list: where the bindings are edited.
    property string footnote: ""

    readonly property var _modes: contents ? (contents.bindings || []) : []
    readonly property var _modeNames: _modes.map(m => m.mode)
    // The mode shown ("" = all), kept by its name while the contents are read again.
    property string _mode: ""
    // The opened "+N more" lines, {"mode\ninput": true}; null until one is.
    property var _opened: null

    spacing: Style.dp(8)

    function _has(row, words) {
        var texts = [row.input, row.friendly, row.action, row.output]
        for (var more of (row.more || []))
            texts.push(more.action, more.output)
        var all = texts.join(" ").toLowerCase()
        return words.every(w => all.indexOf(w) >= 0)
    }

    // One flat list, so only the rows in view are made.
    readonly property var _rows: {
        var words = _find.query.toLowerCase().split(/\s+/).filter(w => w.length)
        var one = _modeNames.indexOf(_mode) >= 0 ? _mode : ""
        var out = []
        for (var group of _modes) {
            if (one.length && group.mode !== one)
                continue
            var list = (group.rows || []).filter(r => _has(r, words))
            if (!list.length)
                continue
            out.push({ kind: "mode", text: group.mode,
                       note: list.length === 1 ? "1 input" : list.length + " inputs" })
            var from = out.length
            for (var row of list) {
                var key = group.mode + "\n" + row.input
                var more = row.more || []
                var open = (_opened || {})[key] === true
                out.push({ kind: "row", key: key, input: row.input, friendly: row.friendly,
                           action: row.action, output: row.output, more: more.length, open: open })
                if (open)
                    for (var m of more)
                        out.push({ kind: "row", key: "", action: m.action, output: m.output, more: 0 })
            }
            out[from].first = true
            out[out.length - 1].last = true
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
    on_ModeChanged: _list.positionViewAtBeginning()
    // Another item: nothing of it is opened yet.
    onContentsChanged: if (!contents) _opened = null
    readonly property int _found: _rows.filter(r => r.kind === "row" && r.key.length).length

    // library.bindings.find: the find box's own text.
    function setFind(text) { if (_find.text !== text) _find.text = text }

    function _toggle(key) {
        var next = Object.assign({}, _opened || {})
        next[key] = next[key] !== true
        _opened = next
    }

    GridLayout {
        Layout.fillWidth: true
        columns: _view.narrow ? 2 : 3
        columnSpacing: Style.dp(10)
        rowSpacing: Style.dp(6)
        SearchBox {
            id: _find
            objectName: "libraryBindingsFind"
            fieldName: "libraryBindingsFindField"
            Layout.fillWidth: true
            Layout.columnSpan: _view.narrow ? 2 : 1
            Layout.alignment: Qt.AlignTop
            // Ctrl+F goes to the list's search.
            findShortcut: false
            placeholder: "Find an input or action…"
            count: _view._found
            property string actionId: "library.bindings.find"
            onQueryChanged: _list.positionViewAtBeginning()
            // Typing runs the action (the same path as the control API); it sets the same text again.
            onTextChanged: if (field.activeFocus) Window.window.act(actionId, { text: text })
        }
        Label {
            text: "Mode"
            font.bold: true
            color: Style.fg
            Layout.alignment: Qt.AlignTop
            Layout.topMargin: Style.dp(5)
        }
        ComboBox {
            objectName: "libraryBindingsMode"
            Layout.alignment: Qt.AlignTop
            Layout.fillWidth: _view.narrow
            Layout.preferredWidth: Style.dp(220)
            model: ["All modes"].concat(_view._modeNames)
            currentIndex: _view._modeNames.indexOf(_view._mode) + 1
            onActivated: (index) => _view._mode = index > 0 ? _view._modeNames[index - 1] : ""
        }
    }

    Item {
        Layout.fillWidth: true
        Layout.fillHeight: true

        EmptyState {
            anchors.fill: parent
            visible: _view.contents !== null && _list.count === 0
            text: _view.contents && _view.contents.ok === false ? (_view.contents.error || "")
                : _find.query.length ? "Nothing matches." : (_view.contents && _view.contents.nothing) || "There are no bindings."
        }

        ListView {
            id: _list
            objectName: "libraryBindingsList"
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
                width: _list.width - Style.dp(14)
                height: !isRow ? Style.dp(index === 0 ? 20 : 36)
                    : _view.narrow ? Style.dp(50) : Style.dp(31)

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

                    // Narrow: the input and its name over the action and its target.
                    GridLayout {
                        anchors.fill: parent
                        anchors.topMargin: _view.narrow ? Style.dp(3) : 0
                        anchors.bottomMargin: _view.narrow ? Style.dp(4) : 0
                        anchors.leftMargin: Style.dp(10)
                        anchors.rightMargin: Style.dp(10)
                        columns: _view.narrow ? 2 : 4
                        columnSpacing: Style.dp(10)
                        rowSpacing: 0
                        Label {
                            Layout.fillWidth: true
                            Layout.preferredWidth: Style.dp(100)
                            text: _item.modelData.input || ""
                            elide: Text.ElideRight
                            textFormat: Text.PlainText
                            font.bold: true
                            color: Style.fgStrong
                        }
                        Label {
                            Layout.fillWidth: true
                            Layout.preferredWidth: Style.dp(170)
                            horizontalAlignment: _view.narrow ? Text.AlignRight : Text.AlignLeft
                            text: _item.modelData.friendly || ""
                            elide: Text.ElideRight
                            textFormat: Text.PlainText
                            color: Style.fgMuted
                        }
                        RowLayout {
                            Layout.fillWidth: true
                            Layout.preferredWidth: Style.dp(220)
                            spacing: Style.dp(8)
                            Label {
                                Layout.fillWidth: true
                                Layout.maximumWidth: implicitWidth
                                text: _item.modelData.action || ""
                                elide: Text.ElideRight
                                textFormat: Text.PlainText
                                color: Style.fg
                            }
                            Label {
                                objectName: "libraryBindingsMore"
                                visible: (_item.modelData.more || 0) > 0
                                text: _item.modelData.open === true ? "Show less" : "+" + _item.modelData.more + " more"
                                font.pixelSize: Style.dp(13)
                                color: Style.link
                                MouseArea {
                                    property string noAction: "Only shows more or fewer lines in this list."
                                    anchors.fill: parent
                                    anchors.margins: -Style.dp(4)
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: _view._toggle(_item.modelData.key)
                                }
                            }
                            Item { Layout.fillWidth: true }
                        }
                        Label {
                            id: _output
                            Layout.fillWidth: true
                            Layout.preferredWidth: Style.dp(170)
                            horizontalAlignment: Text.AlignRight
                            text: _item.modelData.output || ""
                            elide: Text.ElideRight
                            textFormat: Text.PlainText
                            color: Style.fgSoft
                            HoverHandler { id: _outputHover }
                            ToolTip.visible: _outputHover.hovered && _output.truncated
                            ToolTip.text: _output.text
                        }
                    }
                }
            }

            footer: Label {
                width: _list.width - Style.dp(14)
                visible: _list.count > 0
                topPadding: Style.dp(10)
                leftPadding: Style.dp(2)
                wrapMode: Text.Wrap
                text: _view.footnote
                font.pixelSize: Style.dp(12)
                color: Style.fgMuted
            }
        }
    }
}
