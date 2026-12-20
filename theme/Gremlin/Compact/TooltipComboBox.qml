// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Window
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Templates as T
import Gremlin.Base as Base
import Gremlin.Compact as Compact
import Gremlin.Style
import Gremlin.Menus as Menus

Compact.ComboBox {
    id: control

    property bool enableTooltips: true
    property int scrollStep: 3

    delegate: Menus.DropdownRow {
        noAction: "Only picks a value of the drop-down list."
        combo: control

        Base.WrappingTooltip {
            text: parent.text
            visible: parent.hovered && control.enableTooltips
        }
    }

    popup: Menus.DropdownPopup {
        combo: control
        scrollStep: control.scrollStep
    }

    Base.WrappingTooltip {
        text: control.currentText
        visible: _hoverHandler.hovered && control.enableTooltips
    }

    HoverHandler {
        id: _hoverHandler
        acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
    }
}
