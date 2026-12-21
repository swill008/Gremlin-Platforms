// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts

import Gremlin.Style
import Gremlin.UI

// A step's number in a filled circle.
Rectangle {
    required property real badge
    property string number: ""
    implicitWidth: badge
    implicitHeight: badge
    radius: width / 2
    color: Style.accent
    Label {
        anchors.centerIn: parent
        text: parent.number
        font.bold: true
        color: Style.onColor
    }
}
