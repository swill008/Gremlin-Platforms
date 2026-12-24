// Copyright (C) 2020 The Qt Company Ltd.
// SPDX-License-Identifier: LicenseRef-Qt-Commercial OR LGPL-3.0-only OR GPL-2.0-only OR GPL-3.0-only
// Qt-Security score:significant reason:default

import QtQuick
import QtQuick.Controls.impl
import QtQuick.Templates as T

import Gremlin.Style

T.ScrollView {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // Room for the vertical bar while it shows (the horizontal one overlays: its room would
    // depend on the room of the vertical one), so it never draws over the content
    // (09 S195, T26). A view that fits keeps no room. A view may set its own padding.
    // Read from the sizes, not from the bar's own state, which depends on this padding.
    // The state is set from the size changes, not bound: wrapping content gets narrower by the
    // room, so a binding would loop (room -> width -> content height -> room). Both states can
    // be self-consistent at one height; the state that holds stays. It is set a turn later, not inside
    // the change that asked for it, so the width is not changed from inside its own evaluation.
    property bool _room: false
    function _updateRoom() {
        _room = ScrollBar.vertical.policy !== T.ScrollBar.AlwaysOff && contentHeight > availableHeight
    }
    onContentHeightChanged: Qt.callLater(_updateRoom)
    onAvailableHeightChanged: Qt.callLater(_updateRoom)
    Component.onCompleted: _updateRoom()
    rightPadding: _room ? ScrollBar.vertical.implicitWidth : 0

    ScrollBar.vertical: ScrollBar {
        parent: control
        x: control.mirrored ? 0 : control.width - width
        y: control.topPadding
        height: control.availableHeight
        active: control.ScrollBar.horizontal.active
        // Here, not in a Connections on control.ScrollBar.vertical: reading the attached bar
        // from outside left its size at 0, so a view that fits drew a full-height bar.
        onPolicyChanged: Qt.callLater(control._updateRoom)
    }

    ScrollBar.horizontal: ScrollBar {
        parent: control
        x: control.leftPadding
        y: control.height - height
        width: control.availableWidth
        active: control.ScrollBar.vertical.active
    }
}
