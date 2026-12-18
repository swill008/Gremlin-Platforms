// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The box under a Run Command or Load Profile editor whose program or profile came in a
// device file and isn't linked to a file on this PC yet (05 S184). It names the input the
// editor is for ("Button 1"); the pane's title holds it.
//
//   UnlinkedNote { kind: "program"; visible: unlinked }

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style

Rectangle {
    id: _root

    objectName: "unlinkedNote"

    // "program" (Run Command) or "profile" (Load Profile).
    property string kind: "program"

    // The input's own name: the title of the action pane this editor is in.
    function inputName() {
        for (var p = parent; p; p = p.parent) {
            if (p.paneTitle !== undefined && String(p.paneTitle).length)
                return String(p.paneTitle)
        }
        return "this input"
    }

    readonly property bool _profile: kind === "profile"
    // Worked out when the box shows (the pane may have another input's title by then).
    property string headline: ""
    readonly property string hint: "Choose Link… and pick the " + kind + " on this PC."

    function refresh() {
        headline = "This " + kind + " isn't linked, so " + inputName()
            + (_profile ? " doesn't open it." : " doesn't start it.")
    }

    Component.onCompleted: refresh()
    onVisibleChanged: if (visible) refresh()

    implicitHeight: _lines.implicitHeight + Style.dp(16)
    color: Style.bgRaised
    border.color: Style.warn
    border.width: 1
    radius: Style.dp(3)

    ColumnLayout {
        id: _lines
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        anchors.margins: Style.dp(8)
        spacing: Style.dp(2)

        Label {
            objectName: "unlinkedNoteHeadline"
            Layout.fillWidth: true
            textFormat: Text.PlainText
            text: _root.headline
            wrapMode: Text.Wrap
        }
        Label {
            objectName: "unlinkedNoteHint"
            Layout.fillWidth: true
            textFormat: Text.PlainText
            text: _root.hint
            wrapMode: Text.Wrap
            color: Style.fgMuted
        }
    }
}
