// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts


ListView {
    id: view

    // Prevent content being shown outside the widget's bounds.
    clip: true

    // The style's bar: shown whenever there is more to scroll (09 S195). In a layout
    // it sits in room of its own beside the list (right margin while it shows), so it
    // never draws over the rows (T26); outside a layout it overlays as before.
    readonly property bool _inLayout: parent !== null && parent.hasOwnProperty("uniformCellSizes")
    Layout.rightMargin: _inLayout && _bar.visible ? _bar.width : 0
    ScrollBar.vertical: ScrollBar {
        id: _bar
        parent: _inLayout ? view.parent : view
        x: _inLayout ? view.x + view.width : view.width - width
        y: _inLayout ? view.y : 0
        height: view.height
    }
    // Disable mobile device scrolling behaviors.
    flickableDirection: Flickable.VerticalFlick
    boundsBehavior: Flickable.StopAtBounds
}