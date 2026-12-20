// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// A small heading over a few bordered rows, as the Library's details show them (10 S78). For a
// short list only; a long one is a ListView of CardRow.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Style

ColumnLayout {
    id: _card

    property string title: ""
    // [{text, detail, pill, tone, link}]; link is a word to click, the row goes with linkClicked.
    property var rows: []

    signal linkClicked(var row)

    spacing: Style.dp(5)

    component CardHeading: RowLayout {
        id: _heading
        property string text: ""
        // Small words at the right end.
        property string note: ""
        spacing: Style.dp(8)
        Label {
            Layout.fillWidth: true
            Layout.leftMargin: Style.dp(2)
            text: _heading.text
            textFormat: Text.PlainText
            elide: Text.ElideRight
            font.pixelSize: Style.dp(11)
            font.capitalization: Font.AllUppercase
            color: Style.fgMuted
        }
        Label {
            Layout.rightMargin: Style.dp(2)
            visible: text.length > 0
            text: _heading.note
            font.pixelSize: Style.dp(11)
            color: Style.fgMuted
        }
    }

    // One bordered line; first and last round the corners. Rows overlap by 1 px, so two
    // neighbours share their line.
    component CardFrame: Rectangle {
        property bool first: false
        property bool last: false
        color: Style.bgCard
        border.color: Style.line
        topLeftRadius: first ? Style.dp(3) : 0
        topRightRadius: first ? Style.dp(3) : 0
        bottomLeftRadius: last ? Style.dp(3) : 0
        bottomRightRadius: last ? Style.dp(3) : 0
    }

    component CardRow: CardFrame {
        id: _row
        property string text: ""
        property string detail: ""
        property string pill: ""
        property string tone: "soft"
        property string link: ""
        // The action the link runs (the window names it for a link's `what`).
        property string linkAction: ""
        signal linkClicked()

        implicitHeight: Style.dp(30)

        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: Style.dp(10)
            anchors.rightMargin: Style.dp(10)
            spacing: Style.dp(10)
            Label {
                id: _left
                Layout.fillWidth: true
                text: _row.text
                textFormat: Text.PlainText
                elide: Text.ElideRight
                color: Style.fg
                HoverHandler { id: _leftHover }
                ToolTip.visible: _leftHover.hovered && truncated
                ToolTip.text: text
            }
            Label {
                id: _rightText
                visible: text.length > 0
                Layout.maximumWidth: _row.width * 0.6
                text: _row.detail
                textFormat: Text.PlainText
                elide: Text.ElideRight
                font.pixelSize: Style.dp(13)
                color: Style.fgMuted
                HoverHandler { id: _rightHover }
                ToolTip.visible: _rightHover.hovered && truncated
                ToolTip.text: text
            }
            StatePill {
                visible: _row.pill.length > 0
                text: _row.pill
                tone: _row.tone
            }
            Label {
                visible: _row.link.length > 0
                text: _row.link
                font.pixelSize: Style.dp(13)
                font.underline: _linkMouse.containsMouse
                color: Style.link
                MouseArea {
                    id: _linkMouse
                    property string actionId: _row.linkAction
                    anchors.fill: parent
                    anchors.margins: -Style.dp(4)
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: _row.linkClicked()
                }
            }
        }
    }

    CardHeading {
        Layout.fillWidth: true
        text: _card.title
    }

    Column {
        Layout.fillWidth: true
        // A Column is as wide as its widest row, and each row is as wide as the Column: without
        // this its preferred width was its own width, and a shrinking card never settled (the
        // window froze in a layout loop, 10 G-LIB-LAYOUT-LOOP).
        Layout.preferredWidth: 0
        spacing: -1
        Repeater {
            model: _card.rows
            delegate: CardRow {
                required property var modelData
                required property int index
                width: parent ? parent.width : 0
                first: index === 0
                last: index === _card.rows.length - 1
                text: String(modelData.text || "")
                detail: String(modelData.detail || "")
                pill: String(modelData.pill || "")
                tone: String(modelData.tone || "soft")
                link: String(modelData.link || "")
                linkAction: Window.window && Window.window.linkAction ? Window.window.linkAction(String(modelData.what || "")) : ""
                onLinkClicked: _card.linkClicked(modelData)
            }
        }
    }
}
