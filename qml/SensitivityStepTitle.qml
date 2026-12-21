// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts

import Gremlin.Style
import Gremlin.UI

// A step's name.
Label {
    font.bold: true
    font.pixelSize: Math.round(Style.fontSize * 1.25)
    color: Style.fgStrong
}
