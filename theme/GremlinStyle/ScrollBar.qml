// Copyright (C) 2017 The Qt Company Ltd.
// SPDX-License-Identifier: LicenseRef-Qt-Commercial OR LGPL-3.0-only OR GPL-2.0-only OR GPL-3.0-only
// Qt-Security score:significant reason:default

import QtQuick
import QtQuick.Templates as T
import QtQuick.Controls.Universal as U

import Gremlin.Style

T.ScrollBar {
    id: control

    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding)

    // Shown whenever there is something to scroll (01 S195, T8), whatever the
    // policy: never only while in use, so rows below the fold are never silently
    // hidden. A view that fits draws nothing. Only AlwaysOff hides it.
    visible: control.policy !== T.ScrollBar.AlwaysOff && control.size < 1.0
    minimumSize: orientation === Qt.Horizontal ? height / width : width / height

    // TODO: arrows

    contentItem: Rectangle {
        implicitWidth: control.interactive ? Style.dp(12) : Style.dp(6)
        implicitHeight: control.interactive ? Style.dp(12): Style.dp(6)

        color: control.pressed ? control.U.Universal.baseMediumColor :
               enabled && control.interactive && control.hovered ? control.U.Universal.baseMediumLowColor :
               control.U.Universal.chromeHighColor
        opacity: 0.0
    }

    background: Rectangle {
        implicitWidth: control.interactive ? Style.dp(12) : Style.dp(6)
        implicitHeight: control.interactive ? Style.dp(12): Style.dp(6)

        color: (Style.isDarkMode ? control.U.Universal.chromeLowColor : Style._light.scroll)
        visible: control.size < 1.0
        opacity: 0.0
    }

    states: [
        State {
            name: "active"
            when: control.policy !== T.ScrollBar.AlwaysOff && control.size < 1.0
        }
    ]

    transitions: [
        Transition {
            to: "active"
            NumberAnimation { targets: [control.contentItem, control.background]; property: "opacity"; to: 1.0 }
        }
    ]
}
