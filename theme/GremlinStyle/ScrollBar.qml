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

    // Only when there is something to scroll (gripe 104), whatever the policy:
    // "always on" still draws nothing for a view that fits.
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
            when: control.policy === T.ScrollBar.AlwaysOn || (control.active && control.size < 1.0)
        }
    ]

    transitions: [
        Transition {
            to: "active"
            NumberAnimation { targets: [control.contentItem, control.background]; property: "opacity"; to: 1.0 }
        },
        Transition {
            from: "active"
            SequentialAnimation {
                PropertyAction{ targets: [control.contentItem, control.background]; property: "opacity"; value: 1.0 }
                PauseAnimation { duration: 3000 }
                NumberAnimation { targets: [control.contentItem, control.background]; property: "opacity"; to: 0.0 }
            }
        }
    ]
}
