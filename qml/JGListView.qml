// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls


ListView {

    // Prevent content being shown outside the widget's bounds.
    clip: true

    // The style's bar: shown whenever there is more to scroll (01 S195).
    ScrollBar.vertical: ScrollBar {}
    // Disable mobile device scrolling behaviors.
    flickableDirection: Flickable.VerticalFlick
    boundsBehavior: Flickable.StopAtBounds
}