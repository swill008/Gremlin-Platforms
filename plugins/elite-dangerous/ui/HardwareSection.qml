// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Their hardware (15 S23', step 1 of an import): one line per device in the imported keybinds,
// with how many commands use it and a drop-down of the user's own devices, or "Nothing: leave
// these empty". The swap is global: every command, every area, button for button. A keyboard,
// a mouse or a vJoy device needs no swap, so its line shows a note instead of a drop-down.
//
//   HardwareSection { devices: [...]; myDevices: [...]; onSwapChosen: (key, swap) => ... }
//
// devices   [{key, name, commands, kind, swap: {guid?, name?, empty?}, auto}]  (plugin `hardware`)
// myDevices [{guid, name, vid, pid, plugged}]                                   (bridge `devices`)
// swapChosen(key, swap): swap is {guid, name} for one of mine or {empty: true} for nothing.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Shared
import Gremlin.Style

ColumnLayout {
    id: _root
    objectName: "eliteHardware"

    property var devices: []
    property var myDevices: []
    signal swapChosen(string key, var swap)

    visible: !!devices && devices.length > 0
    spacing: Style.dp(8)

    function _noSwap(kind) {
        return kind === "keyboard" || kind === "mouse" || kind === "vjoy"
    }

    function _note(kind) {
        return kind === "keyboard" ? qsTr("A keyboard needs no change.")
            : kind === "mouse" ? qsTr("A mouse needs no change.")
            : qsTr("vJoy stays vJoy.")
    }

    // The row's drop-down index: 0 is Nothing, then my devices in order; -1 until chosen.
    function _indexOf(swap) {
        if (!swap)
            return -1
        if (swap.empty)
            return 0
        for (var i = 0; i < myDevices.length; i++) {
            if (myDevices[i].guid === swap.guid)
                return i + 1
        }
        return -1
    }

    readonly property var _choices: [qsTr("Nothing: leave these empty")]
        .concat((myDevices || []).map(d => d.name + (d.plugged === false ? qsTr(" (not plugged in)") : "")))

    SectionHeading {
        Layout.fillWidth: true
        text: qsTr("Their hardware")
        help: qsTr("The devices in these keybinds. Pick one of yours for each, and every command that uses theirs moves to yours, button for button. Choose Nothing to leave those commands empty.")
    }

    Repeater {
        model: _root.devices
        delegate: RowLayout {
            id: _line
            required property var modelData
            required property int index
            objectName: "eliteHardwareRow_" + index
            Layout.fillWidth: true
            spacing: Style.dp(12)

            Label {
                Layout.preferredWidth: Style.dp(260)
                text: _line.modelData.name
                textFormat: Text.PlainText
                elide: Text.ElideRight
                font.bold: true
                color: Style.fgStrong
            }
            Label {
                Layout.preferredWidth: Style.dp(110)
                text: _line.modelData.commands === 1 ? qsTr("1 command")
                    : qsTr("%1 commands").arg(_line.modelData.commands)
                color: Style.fgMuted
            }
            Label {
                text: "\u2192"
                color: Style.fgMuted
            }
            Label {
                visible: _root._noSwap(_line.modelData.kind)
                Layout.fillWidth: true
                text: _root._note(_line.modelData.kind)
                color: Style.fgMuted
            }
            ComboBox {
                id: _box
                objectName: "eliteHardwareSwap_" + _line.index
                visible: !_root._noSwap(_line.modelData.kind)
                Layout.preferredWidth: Style.dp(300)
                model: _root._choices
                currentIndex: _root._indexOf(_line.modelData.swap)
                displayText: currentIndex < 0 ? qsTr("Choose one of yours") : currentText
                onActivated: (i) => {
                    if (i === 0)
                        _root.swapChosen(_line.modelData.key, { empty: true })
                    else {
                        var d = _root.myDevices[i - 1]
                        _root.swapChosen(_line.modelData.key, { guid: d.guid, name: d.name })
                    }
                }
            }
            Item {
                visible: !_root._noSwap(_line.modelData.kind)
                Layout.fillWidth: true
            }
        }
    }
}
