// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// 01 S143 (D-01-SHARED-PIECES): one section heading style inside windows,
// a bold title with a thin line under it. 15 S11: `help` adds the one "?" mark (HelpMark) after
// the title.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style

ColumnLayout {
    id: _root

    property alias text: _title.text
    // One to three short sentences for the "?" mark; empty shows no mark.
    property string help: ""

    spacing: Style.dp(4)

    RowLayout {
        Layout.fillWidth: true
        spacing: Style.dp(6)

        Label {
            id: _title
            objectName: "sectionHeadingText"
            Layout.fillWidth: true
            elide: Text.ElideRight
            font.pixelSize: Style.dp(15)
            font.bold: true
            color: Style.fgStrong
        }

        HelpMark {
            objectName: "sectionHeadingHelp"
            noAction: "Only shows the section's help tip, as hovering does."
            text: _root.help
        }
    }

    Rectangle {
        objectName: "sectionHeadingRule"
        Layout.fillWidth: true
        Layout.preferredHeight: 1
        color: Style.line
    }
}
