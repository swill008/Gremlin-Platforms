// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls

// The reason a greyed control is greyed, as a tooltip on that control (gripe 76).
// Qt gives a disabled control no hover of its own, so this handler sits on the
// control's PARENT (which stays enabled): declare it beside the control,
//
//     Button { id: _go; enabled: ok }
//     DisabledReason { target: _go; reason: ok ? "" : "Pick a device first." }
//
// Nothing is drawn and no space is taken (a handler is not an item). An empty
// reason shows nothing; an enabled control never shows it. The parent itself must be
// enabled, so put it on the nearest enabled container, not under a disabled one.
HoverHandler {
    id: _handler

    required property Item target
    property string reason: ""

    acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad

    // Whether the tip is wanted for a pointer at `pos` (in the parent's coordinates).
    function wants(isOver, pos) {
        if (!isOver || !target || target.enabled || !target.visible || reason.length === 0)
            return false
        return target.contains(target.mapFromItem(parent, pos.x, pos.y))
    }

    readonly property bool shown: wants(hovered, point.position)

    property ToolTip _tip: ToolTip {
        parent: _handler.target
        visible: _handler.shown
        text: _handler.reason
    }
}
