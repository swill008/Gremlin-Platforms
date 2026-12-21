// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts

import Gremlin.Style
import Gremlin.UI

// A choice with an optional tooltip (S136).
RadioButton {
    property string tip: ""
    autoExclusive: false
    checkable: false
    ToolTip.visible: hovered && tip.length > 0
    ToolTip.text: tip
}
