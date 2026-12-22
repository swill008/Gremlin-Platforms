// Copyright (C) 2017 The Qt Company Ltd.
// SPDX-License-Identifier: LicenseRef-Qt-Commercial OR LGPL-3.0-only OR GPL-2.0-only OR GPL-3.0-only
// Qt-Security score:significant reason:default

import QtQuick
import QtQuick.Window
import QtQuick.Templates as T
import QtQuick.Controls.impl

import Gremlin.Menus as Menus
import Gremlin.Style

T.TabButton {
    id: control

    // 13 S119, S127: the action this control runs (its window's action list), or
    // why it has none. window.read rows give it as "action" (and "exempt").
    property string actionId: ""
    property string noAction: ""

    // 01 S227: a tab that runs no action of its own writes one USER line.
    Connections {
        target: control
        function onClicked() { Menus.Commands.tabUsed(control, control.Window.window) }
    }

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    padding: Style.dp(12) // PivotItemMargin
    spacing: Style.dp(8)

    icon.width: Style.dp(20)
    icon.height: Style.dp(20)

    contentItem: IconLabel {
        spacing: control.spacing
        mirrored: control.mirrored
        display: control.display

        icon: control.icon
        // The picked tab is white, the others light grey, not faded to 20% (gripe 102).
        defaultIconColor: control.checked || control.down ? Style.fgStrong
            : enabled && control.hovered ? Style.fg : Style.fgMuted
        text: control.text
        font: control.font
        color: defaultIconColor
    }
}
