// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Backend
import Gremlin.Device
import Gremlin.Menus
import Gremlin.Style
import Gremlin.UI
import "control_menu.js" as ControlMenu
import "row_lookup.js" as RowLookup
import "window_actions.js" as WindowActions

ApplicationWindow {
    font.pixelSize: Style.fontSize
    id: _inputViewer

    // ToolWindowMemory sets the saved or default size when the window opens.
    width: 1200
    height: 800
    minimumWidth: Style.fitWidth(Style.dp(800), Screen)
    minimumHeight: Style.fitHeight(Style.dp(500), Screen)

    color: Style.background
    U.Universal.theme: Style.theme

    title: "vJoy Viewer"

    ToolWindowMemory {
        host: _inputViewer
        name: "vjoy-viewer"
        defaultWidth: Style.dp(1200)
        defaultHeight: Style.dp(800)
    }

    Shortcut { sequence: "Esc"; onActivated: {} }
    Shortcut { sequence: "Return"; onActivated: {} }
    Shortcut { sequence: "Enter"; onActivated: {} }

    // The Rust ModulePairDeviceModel (Gremlin.Backend); it lives as long as this window.
    readonly property ModulePairDeviceModel _devices: ModulePairDeviceModel {}

    // The window's declared actions (13 S119, S124). A card is named by its device's shown name.
    property string _acts: ""
    onClosing: _acts = WindowActions.closeWindow(_acts)
    Component.onDestruction: _acts = WindowActions.closeWindow(_acts)
    function _cards() {
        var out = []
        for (var i = 0; i < _cardList.count; i++) {
            var l = _cardList.itemAt(i)
            if (l && l.item)
                out.push(l.item)
        }
        return out
    }
    // The card a row argument names (the shared lookup, row_lookup.js: throws not_found, or
    // bad_args when several cards have that title; a card's key is its device's guid, which a
    // click passes); _cardKnown is for `enabled` (several cards: yes, the run says which).
    function _cardFor(row) {
        return RowLookup.find(_cards(), row, c => c.deviceGuid, c => c.title)
    }
    function _cardKnown(row) {
        return RowLookup.ask(_cards(), row, c => c.deviceGuid, c => c.title)
    }

    Component.onCompleted: () => {
        _acts = Commands.openWindow(_inputViewer, "viewer")
        Commands.defineActions(_acts, [
            // A chip's right-click menu (S124): Find uses… on what sends to that vJoy button.
            { id: "viewer.findUses", text: qsTr("Find uses…"),
              args: [ { name: "vjoy", type: "int", required: true, about: "The vJoy device's number." },
                      { name: "button", type: "int", required: true, about: "The button's number." } ],
              run: (a) => { ControlMenu.openSearch("vjoy:" + ControlMenu.quoted(a.vjoy + " button " + a.button)) } },
            { id: "viewer.axesOverTime", text: qsTr("Axes over time"),
              args: [ { name: "row", type: "string", required: true,
                        about: "The device's guid, or its shown name when only one card has it.",
                        choices: () => RowLookup.choices(_inputViewer._cards(), c => c.deviceGuid, c => c.title) },
                      { name: "checked", type: "bool", required: true,
                        about: "True to draw the axes over time." } ],
              enabled: (a) => !a || a.row === undefined || _inputViewer._cardKnown(a.row),
              reason: () => qsTr("No such device in the viewer."),
              run: (a) => { _inputViewer._cardFor(a.row).setTemporal(a.checked) } }
        ])
        if (_devices)
            _devices.reload()
    }

    ScrollView {
        id: _dynamicScroll
        anchors.fill: parent
        anchors.margins: Style.dp(12)

        Component.onCompleted: () => {
            _dynamicScroll.contentItem.boundsMovement = Flickable.StopAtBounds
            _dynamicScroll.contentItem.boundsBehavior = Flickable.StopAtBounds
        }

        ColumnLayout {
            id: _stateDisplay
            width: Math.max(_dynamicScroll.availableWidth, Style.dp(760))
            spacing: Style.dp(8)

            JGText {
                visible: _devices.count === 0
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
                opacity: 0.65
                text: "None of your connected devices send to vJoy yet."
            }

            Repeater {
                id: _cardList
                model: _devices
                delegate: Loader {
                    required property string guid
                    required property string name
                    required property string pairLabel
                    required property string deviceName
                    required property bool destEmpty

                    Layout.fillWidth: true
                    Layout.preferredHeight: item ? item.implicitHeight : 0
                    sourceComponent: _pairComp

                    property string _guid: guid
                    property string _name: name
                    property string _pair: pairLabel
                    property string _deviceName: deviceName
                    property bool _destEmpty: destEmpty
                }
            }
        }
    }

    Component {
        id: _pairComp
        InputViewerCard {
            deviceGuid: parent._guid
            deviceName: parent._deviceName
            title: parent._name
            runAction: (id, args) => Commands.runOwn(_inputViewer._acts, id, args)
            pairLabel: parent._pair
            destEmpty: parent._destEmpty
            width: parent.width
        }
    }
}
