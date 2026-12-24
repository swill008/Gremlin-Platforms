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
    // A visible child of a layout is a cell of its own and this Qt has no Layout.ignore,
    // so in a layout the bar is a child of the layout's parent, placed by hand beside the list.
    readonly property bool _inLayout: parent !== null && parent.parent !== null
                                      && (parent.hasOwnProperty("uniformCellSizes")
                                          || parent.hasOwnProperty("uniformCellWidths"))
    Layout.rightMargin: _inLayout && _bar.visible ? _bar.width : 0
    ScrollBar.vertical: ScrollBar {
        id: _bar
        parent: view._inLayout ? view.parent.parent : view
        x: view._inLayout ? view.parent.x + view.x + view.width : view.width - width
        y: view._inLayout ? view.parent.y + view.y : 0
        height: view.height
        // Not a descendant of the layout here, so it follows the list's own visibility.
        opacity: view.visible ? 1 : 0
        enabled: view.visible
    }
    // Disable mobile device scrolling behaviors.
    flickableDirection: Flickable.VerticalFlick
    boundsBehavior: Flickable.StopAtBounds
}