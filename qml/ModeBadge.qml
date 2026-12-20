// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Backend
import Gremlin.Style

// The mode, shown the same way everywhere (04 S102, D-04-MODE-NOTICE): the
// header "Mode: <name>" with "(held)" while a Temporary change holds it,
// greyed "Not running" while no profile runs, and the pill (info colour,
// about 1.5 s, the cause in its text) after each change. Everything comes
// ready-made from the one shared object; this item only draws it.
//
// `notice` is that object (every ModeNotice shows the same state). Pages
// leave it alone; a window that can show a mode picked by hand (the Device
// Mapping Editor's Labels Mode) sets `fixedMode`: the header then names it
// and the pill stays hidden.
Item {
    id: _root

    property ModeNotice notice: _own
    property string fixedMode: ""
    // The header's text size; the pill follows.
    property int fontSize: Style.dp(12)

    readonly property ModeNotice _own: ModeNotice {}
    readonly property bool _fixed: fixedMode.length > 0
    readonly property bool _running: _fixed || (notice && notice.running)
    readonly property string headerText: {
        if (!_running)
            return "Not running"
        var name = _fixed ? fixedMode : (notice ? String(notice.modeName) : "")
        return "Mode: " + name + (!_fixed && notice && notice.held ? " (held)" : "")
    }
    readonly property bool pillVisible: !_fixed && _running && notice
                                        && notice.pillShown && String(notice.pillText).length > 0

    objectName: "modeBadge"
    implicitWidth: _row.implicitWidth
    implicitHeight: _row.implicitHeight

    Row {
        id: _row
        spacing: Style.dp(8)
        anchors.verticalCenter: parent.verticalCenter

        Label {
            objectName: "modeBadgeHeader"
            text: _root.headerText
            color: _root._running ? Style.fg : Style.fgMuted
            font.pixelSize: _root.fontSize
            anchors.verticalCenter: parent.verticalCenter
        }

        Rectangle {
            objectName: "modeBadgePill"
            visible: _root.pillVisible
            radius: height / 2
            color: Style.infoFillDeep
            border.color: Style.info
            implicitWidth: _pillText.implicitWidth + Style.dp(14)
            implicitHeight: _pillText.implicitHeight + Style.dp(4)
            anchors.verticalCenter: parent.verticalCenter

            Label {
                id: _pillText
                anchors.centerIn: parent
                text: _root.notice ? String(_root.notice.pillText) : ""
                color: Style.info
                font.pixelSize: _root.fontSize
            }
        }
    }
}
