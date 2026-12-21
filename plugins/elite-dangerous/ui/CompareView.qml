// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The plugin's own Compare (15 S25, drawing 5): sections with a Changed, Added or Removed row
// for each command that differs, the two sides side by side. The Library is untouched; the
// rows have the shape of the Library's Diff.
//
//   CompareView { result: {sections: [{title, rows: [{name, left, right, change}]}], counts}
//                 leftTitle: "My keybinds"; rightTitle: "Mining layout"; emptyText: "Pick keybinds to compare with yours." }

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Shared
import Gremlin.Style

Item {
    id: _root
    objectName: "eliteCompare"

    property var result: null
    property string leftTitle: ""
    property string rightTitle: ""
    // Shown when there is nothing to list: "no difference", or why nothing is being compared.
    property string emptyText: qsTr("There's no difference between them.")

    readonly property var _pills: ({
        "changed": [qsTr("Changed"), "warn"],
        "added": [qsTr("Added"), "ok"],
        "removed": [qsTr("Removed"), "danger"]
    })

    // One flat list: a heading row per section, then its rows.
    readonly property var _rows: {
        var out = []
        var sections = _root.result && _root.result.sections ? _root.result.sections : []
        for (var s = 0; s < sections.length; s++) {
            var rows = sections[s].rows || []
            if (!rows.length)
                continue
            out.push({ kind: "section", text: sections[s].title })
            for (var i = 0; i < rows.length; i++)
                out.push(Object.assign({ kind: "row" }, rows[i]))
        }
        return out
    }

    implicitHeight: Style.dp(200)

    ColumnLayout {
        anchors.fill: parent
        spacing: Style.dp(4)

        RowLayout {
            visible: _root._rows.length > 0
            Layout.fillWidth: true
            Layout.leftMargin: Style.dp(10)
            Layout.rightMargin: Style.dp(10) + Style.dp(80)
            spacing: Style.dp(10)
            Item { Layout.fillWidth: true; Layout.preferredWidth: Style.dp(300) }
            Label {
                Layout.fillWidth: true
                Layout.preferredWidth: Style.dp(220)
                text: _root.leftTitle
                textFormat: Text.PlainText
                elide: Text.ElideRight
                font.bold: true
                color: Style.fg
            }
            Label {
                Layout.fillWidth: true
                Layout.preferredWidth: Style.dp(220)
                text: _root.rightTitle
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
                visible: _list.count === 0
                text: _root.emptyText
            }

            ListView {
                id: _list
                objectName: "eliteCompareList"
                anchors.fill: parent
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                model: _root._rows
                ListWheel { target: _list }  // S44
                ScrollBar.vertical: ScrollBar {}

                delegate: Item {
                    id: _item
                    required property var modelData
                    required property int index
                    readonly property bool isRow: modelData.kind === "row"
                    readonly property var pill: _root._pills[modelData.change] || null
                    width: _list.width - Style.dp(14)
                    height: isRow ? Style.dp(30) : Style.dp(index === 0 ? 24 : 40)

                    Label {
                        visible: !_item.isRow
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.bottom: parent.bottom
                        anchors.bottomMargin: Style.dp(4)
                        text: _item.isRow ? "" : _item.modelData.text
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                        font.bold: true
                        color: Style.fgStrong
                    }
                    Rectangle {
                        visible: _item.isRow
                        anchors.fill: parent
                        color: Style.bgCard
                        border.color: Style.line

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: Style.dp(10)
                            anchors.rightMargin: Style.dp(10)
                            spacing: Style.dp(10)
                            Label {
                                Layout.fillWidth: true
                                Layout.preferredWidth: Style.dp(300)
                                text: _item.isRow ? _item.modelData.name : ""
                                textFormat: Text.PlainText
                                elide: Text.ElideRight
                                color: Style.fgStrong
                            }
                            Label {
                                Layout.fillWidth: true
                                Layout.preferredWidth: Style.dp(220)
                                text: _item.isRow ? (_item.modelData.left || "\u2014") : ""
                                textFormat: Text.PlainText
                                elide: Text.ElideRight
                                color: Style.fg
                            }
                            Label {
                                Layout.fillWidth: true
                                Layout.preferredWidth: Style.dp(220)
                                text: _item.isRow ? (_item.modelData.right || "\u2014") : ""
                                textFormat: Text.PlainText
                                elide: Text.ElideRight
                                color: Style.fg
                            }
                            StatePill {
                                Layout.preferredWidth: Style.dp(70)
                                visible: !!_item.pill
                                text: _item.pill ? _item.pill[0] : ""
                                tone: _item.pill ? _item.pill[1] : "soft"
                            }
                            Item { visible: !_item.pill; Layout.preferredWidth: Style.dp(70) }
                        }
                    }
                }
            }
        }
    }
}
