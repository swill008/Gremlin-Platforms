// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The bordered box a page uses for what it can't do or what to check: a title and bullet lines.
// Hidden when there are no lines. The page sets objectName.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style

Rectangle {
    id: _root

    property string title: ""
    property var lines: []

    visible: lines.length > 0
    Layout.fillWidth: true
    implicitHeight: _col.implicitHeight + Style.dp(20)
    color: Style.bgWell
    border.color: Style.warn
    radius: Style.dp(4)

    ColumnLayout {
        id: _col
        anchors.fill: parent
        anchors.margins: Style.dp(10)
        spacing: Style.dp(2)
        RowLayout {
            Text { text: "\uf33a"; font.family: Style.iconFont; color: Style.warn }
            Label { text: _root.title; font.bold: true; color: Style.fgStrong }
        }
        Repeater {
            model: _root.lines
            delegate: Label {
                required property var modelData
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                text: "•  " + modelData
                font.pixelSize: Style.dp(12)
                color: Style.fg
            }
        }
    }
}
