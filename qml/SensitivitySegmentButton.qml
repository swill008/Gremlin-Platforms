// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts

import Gremlin.Style
import Gremlin.UI

// One side of a joined two-button switch ([Basic][Advanced],
// [Normal][Precision]): lit when chosen; its text in tint otherwise.
Button {
    property color tint: Style.fg
    property string tip: ""
    highlighted: checked
    leftPadding: Style.dp(16)
    rightPadding: Style.dp(16)
    U.Universal.foreground: checked ? Style.onColor : tint
    ToolTip.visible: hovered && tip.length > 0
    ToolTip.text: tip
}
