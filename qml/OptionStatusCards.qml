// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Backend
import Gremlin.Device
import Gremlin.Style
import Gremlin.UI
import QtQuick.Window
import Gremlin.Menus

Item {
    id: _root

    implicitHeight: _row.implicitHeight
    implicitWidth: Style.dp(420)


    // Declared actions (13 S119-S125), added under the hosting window's owner
    // (a window that shows this page gives its owner token as actionOwner).
    readonly property string _own: Window.window && Window.window.actionOwner
        ? Window.window.actionOwner + "/optionStatusCards" : ""
    readonly property var _runs: ({
        "options.statusCards.resetSizes": function(a) { _sizes.resetAll() }
    })
    // A click runs its declared action; with no hosting owner, its own code.
    function _act(id, args) {
        if (_own !== "")
            Commands.runOwn(_own, id, args || {})
        else
            _runs[id](args || {})
    }
    Component.onCompleted: {
        if (_own !== "")
            Commands.defineActions(_own, [
                { id: "options.statusCards.resetSizes", text: "Reset All Card Sizes",
                  run: _runs["options.statusCards.resetSizes"] }
            ])
    }
    Component.onDestruction: {
        if (_own !== "")
            Commands.removeOwner(_own)
    }

    // Only the reset; the card list itself lives on Home.
    // Made by ModelFactory (PYSIDE-1407); it lives as long as this row.
    readonly property CardSizes _sizes: CardSizes {}

    RowLayout {
        id: _row
        anchors.fill: parent
        spacing: Style.dp(8)

        Button {
            actionId: "options.statusCards.resetSizes"
            text: "Reset All Card Sizes"
            onClicked: _root._act("options.statusCards.resetSizes")
        }
    }
}
