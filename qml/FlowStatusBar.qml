// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Binding Flow Editor's status bar (16 S66, S63, S80, S86, S92, S106, S112), left to
// right: the zoom ("View 100%"), what is shown, the mode, then the last change, or the last
// event while the profile is running. While a box's settings are open it says "Editing: …
// (OK is one Undo step)"; a refused change says why in one red line (S80) until the next
// change. Every word comes from the editor (status_json, refusal, and lights_json's status
// while running); this file lays them out.
// Part of WindowBindingFlowEditor.qml (_statusBar); names it uses are the window's.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style

ToolBar {
    id: _bar
    Layout.fillWidth: true
    implicitHeight: Style.dp(22)
    topPadding: 0
    bottomPadding: 0

    readonly property var _st: _win.statusData
    readonly property string _refusal: String(_win.editor.refusal || "")
    // While the profile runs, the newest event's line (lights_json.status): a record sends
    // only the lights (lightsChanged), not status_json.
    readonly property string _event: {
        if (!_win.editor.running)
            return ""
        try {
            return String((JSON.parse(String(_win.editor.lightsJson || "{}")) || {}).status || "")
        } catch (e) {
            return ""
        }
    }
    // The one changing line: a refusal, else the open settings, else the last event or change.
    readonly property string _now: _refusal.length ? _refusal
                                   : String(_st.editing || _event || _st.last || "")

    component Part: Label {
        color: Style.fg
        font.pixelSize: Style.dp(11)
        elide: Text.ElideRight
        visible: text.length > 0
        HoverHandler { id: _hover }
        ToolTip.visible: _hover.hovered && truncated
        ToolTip.text: text
    }

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: Style.dp(6)
        anchors.rightMargin: Style.dp(6)
        spacing: Style.dp(18)

        Part {
            objectName: "flowStatusView"
            text: String(_bar._st.view || "")
            Layout.maximumWidth: Style.dp(90)
        }
        Part {
            objectName: "flowStatusShown"
            text: String(_bar._st.shown || "")
            Layout.maximumWidth: _bar.width * 0.3
        }
        Part {
            objectName: "flowStatusMode"
            text: String(_bar._st.mode || "")
            Layout.maximumWidth: _bar.width * 0.15
        }
        Part {
            objectName: "flowStatusNow"
            text: _bar._now
            color: _bar._refusal.length ? Style.dangerText : Style.fg
            Layout.fillWidth: true
        }
        Part {
            objectName: "flowStatusPressed"
            text: String(_bar._st.pressed || "")
            color: Style.fgMuted
            Layout.maximumWidth: _bar.width * 0.25
        }
        Part {
            objectName: "flowStatusRunning"
            text: String(_bar._st.running_note || "")
            color: Style.warn
            Layout.maximumWidth: Style.dp(180)
        }
        Item {
            Layout.fillWidth: true
            visible: !_bar._now.length
        }
    }
}
