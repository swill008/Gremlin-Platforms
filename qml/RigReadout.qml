// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import Gremlin.Style

// The readout beside the pointer during a resize, rotate, move or group
// drag (07 S151): sizes and moves in Properties' units (% of the page),
// angles in degrees. Chrome only: never in a print or export (S87).
// Split out of VkbRigEditor.qml (to-do 224); the editor gives it the
// pointer's place on the map (pointerX, pointerY).
Rectangle {
    id: _readout
    property var ed: null
    property real pointerX: 0
    property real pointerY: 0
    readonly property string label: { ed.anyTick; ed.turnAngle; return ed.gestureActive ? ed.readoutText() : "" }
    visible: ed.showChrome && label.length > 0
    z: 12
    x: Math.max(0, Math.min(ed.width - width, pointerX + Style.dp(16)))
    y: Math.max(0, Math.min(ed.height - height, pointerY + Style.dp(16)))
    width: _readoutText.implicitWidth + Style.dp(12)
    height: _readoutText.implicitHeight + Style.dp(6)
    radius: Style.dp(3)
    color: Style.bgRaised
    border.color: Style.lineStrong
    border.width: 1
    Text {
        id: _readoutText
        anchors.centerIn: parent
        color: Style.fgStrong
        font.pixelSize: Style.dp(11)
        text: _readout.label
    }
}
