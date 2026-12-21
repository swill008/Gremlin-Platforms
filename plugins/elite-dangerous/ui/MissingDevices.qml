// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The missing-devices line (15, gripe list 2 item 8): an amber line "N devices these keybinds use
// are not plugged in: A, B" with a Details... button. Details shows which devices and how many
// commands use each, and what Elite itself wrote in BindingLoadingErrors.log, in plain words
// (the raw line is in a tooltip). Elite skips a keybinds file it can't fully load, which is why
// binds seem to vanish. Hidden when nothing is missing and the log has no lines.
//
//   MissingDevices { missing: [{name, vid, pid, perArea}]; log: [{raw, plain, kind, params}] }
//
// A "Missing devices" log line lists each device Elite did not find: what it is (joystick, Xbox-style
// controller), your own device that matches it, how many commands use it with up to 3 examples,
// and a Show in Hardware link (signal showInHardware(row); action
// plugin.eliteDangerous.missing.showInHardware {row}; 15 S43).
//
// detailsOpen is true while the Details window is open (the window's Esc must wait for it).

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style

Rectangle {
    id: _root
    objectName: "eliteMissingDevices"

    property var missing: []
    property var log: []
    readonly property bool detailsOpen: _popup.opened

    readonly property var _missing: missing || []
    readonly property var _log: log || []

    // How many commands use a device: a plain number, or per area ({area: n} / [{count}]).
    function commandsOf(device) {
        var pa = device.perArea
        if (pa === undefined || pa === null)
            return device.commands === undefined ? 0 : device.commands
        if (typeof pa === "number")
            return pa
        var total = 0
        if (typeof pa === "object" && typeof pa.length === "number") {
            for (var i = 0; i < pa.length; i++)
                total += typeof pa[i] === "number" ? pa[i] : (pa[i].count || 0)
        } else {
            for (var k in pa)
                total += typeof pa[k] === "number" ? pa[k] : (pa[k].count || 0)
        }
        return total
    }

    readonly property string _summary: {
        var names = _missing.map(d => d.name)
        if (names.length === 0)
            return qsTr("Elite reported problems loading your keybinds.")
        return (names.length === 1
            ? qsTr("1 device these keybinds use is not plugged in: %1")
            : qsTr("%1 devices these keybinds use are not plugged in: %2").arg(names.length))
            .arg(names.join(", "))
    }

    visible: _missing.length > 0 || _log.length > 0
    Layout.fillWidth: true
    implicitHeight: _row.implicitHeight + Style.dp(20)
    color: Style.bgWell
    border.color: Style.warn
    border.width: 1
    radius: Style.dp(4)

    // Show in Hardware: closes Details and asks the window to scroll to and highlight the row of
    // that device (its Elite name, e.g. "GamePad" or "231D0200") in the Hardware section.
    signal showInHardware(string row)
    onShowInHardware: _popup.close()

    // The Elite names of the devices the log says were not found (for the action's row list).
    /// A list from the program arrives as an array-like object, not a JS Array: Array.isArray
    /// is false for it, so copy it into one.
    function _asList(v) {
        return v && typeof v === "object" && typeof v.length === "number"
            ? Array.prototype.slice.call(v) : []
    }

    function notFoundRows() {
        var rows = []
        for (var i = 0; i < _log.length; i++) {
            var ps = _log[i].kind === "missing_devices" ? _asList(_log[i].params) : []
            for (var j = 0; j < ps.length; j++)
                if (ps[j] && ps[j].row)
                    rows.push(ps[j].row)
        }
        return rows
    }

    function showDetails() { _popup.open() }
    function hideDetails() { _popup.close() }

    RowLayout {
        id: _row
        anchors.fill: parent
        anchors.margins: Style.dp(10)
        spacing: Style.dp(8)
        Text { text: "\uf33a"; font.family: Style.iconFont; color: Style.warn }
        Label {
            objectName: "eliteMissingText"
            Layout.fillWidth: true
            text: _root._summary
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            color: Style.fgStrong
        }
        Button {
            objectName: "eliteMissingDetails"
            actionId: "plugin.eliteDangerous.missing.details"
            text: qsTr("Details\u2026")
            onClicked: _root.showDetails()
        }
    }

    Popup {
        id: _popup
        objectName: "eliteMissingPopup"
        parent: Overlay.overlay
        anchors.centerIn: parent
        modal: true
        padding: Style.dp(14)
        width: Math.min(Style.dp(560), (parent ? parent.width : Style.dp(600)) - Style.dp(40))
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        background: Rectangle { color: Style.background; border.color: Style.line; border.width: 1 }

        ColumnLayout {
            anchors.fill: parent
            spacing: Style.dp(8)

            Label {
                Layout.fillWidth: true
                font.bold: true
                color: Style.fgStrong
                text: qsTr("Missing devices")
            }
            Label {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                color: Style.fgMuted
                text: qsTr("Elite skips a keybinds file it can't load completely. When a device these keybinds use is not plugged in, its binds can seem to vanish. Plug the device in, or move its commands to another device in Hardware.")
            }

            Label {
                visible: _root._missing.length > 0
                Layout.topMargin: Style.dp(6)
                font.bold: true
                color: Style.fg
                text: qsTr("Not plugged in")
            }
            Repeater {
                model: _root._missing
                delegate: RowLayout {
                    required property var modelData
                    required property int index
                    objectName: "eliteMissingRow_" + index
                    Layout.fillWidth: true
                    spacing: Style.dp(10)
                    Label {
                        Layout.fillWidth: true
                        text: modelData.name
                        textFormat: Text.PlainText
                        elide: Text.ElideRight
                        color: Style.fgStrong
                    }
                    Label {
                        readonly property int n: _root.commandsOf(modelData)
                        text: n === 1 ? qsTr("1 command") : qsTr("%1 commands").arg(n)
                        color: Style.fgMuted
                    }
                }
            }

            Label {
                visible: _root._log.length > 0
                Layout.topMargin: Style.dp(6)
                font.bold: true
                color: Style.fg
                text: qsTr("What Elite said")
            }
            ScrollView {
                id: _logScroll
                visible: _root._log.length > 0
                Layout.fillWidth: true
                Layout.preferredHeight: Math.min(Style.dp(200), _logCol.implicitHeight)
                contentWidth: availableWidth
                clip: true
                ColumnLayout {
                    id: _logCol
                    width: _logScroll.availableWidth
                    spacing: Style.dp(4)
                    Repeater {
                        model: _root._log
                        delegate: ColumnLayout {
                            id: _line
                            required property var modelData
                            required property int index
                            // A "Missing devices" line carries one structured entry per device
                            // (raw, kindText, matched, count, examples, row, sentence).
                            readonly property var devices: modelData.kind === "missing_devices"
                                ? _root._asList(modelData.params).filter(d => d && typeof d === "object" && d.sentence)
                                : []
                            Layout.fillWidth: true
                            spacing: Style.dp(4)
                            Label {
                                objectName: "eliteMissingLog_" + _line.index
                                visible: _line.devices.length === 0
                                Layout.fillWidth: true
                                text: _line.modelData.plain && _line.modelData.plain.length > 0 ? _line.modelData.plain : _line.modelData.raw
                                textFormat: Text.PlainText
                                wrapMode: Text.Wrap
                                color: Style.fg
                                ToolTip.visible: _hover.hovered && !!_line.modelData.raw
                                ToolTip.text: _line.modelData.raw || ""
                                HoverHandler { id: _hover }
                            }
                            Label {
                                visible: _line.devices.length > 0
                                Layout.fillWidth: true
                                text: qsTr("Elite did not find:")
                                color: Style.fg
                            }
                            Repeater {
                                model: _line.devices
                                delegate: RowLayout {
                                    required property var modelData
                                    required property int index
                                    objectName: "eliteNotFoundRow_" + _line.index + "_" + index
                                    Layout.fillWidth: true
                                    spacing: Style.dp(10)
                                    Label {
                                        objectName: "eliteNotFoundText_" + _line.index + "_" + index
                                        Layout.fillWidth: true
                                        text: modelData.sentence
                                        textFormat: Text.PlainText
                                        wrapMode: Text.Wrap
                                        color: Style.fg
                                    }
                                    Button {
                                        objectName: "eliteShowInHardware_" + _line.index + "_" + index
                                        actionId: "plugin.eliteDangerous.missing.showInHardware"
                                        text: qsTr("Show in Hardware")
                                        onClicked: _root.showInHardware(modelData.row)
                                    }
                                }
                            }
                            Label {
                                visible: _line.devices.length > 0
                                Layout.fillWidth: true
                                text: qsTr("Plug it in, or use Hardware to move its binds to another device.")
                                wrapMode: Text.Wrap
                                color: Style.fgMuted
                            }
                        }
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                Item { Layout.fillWidth: true }
                Button {
                    objectName: "eliteMissingClose"
                    actionId: "plugin.eliteDangerous.missing.close"
                    text: qsTr("Close")
                    onClicked: _root.hideDetails()
                }
            }
        }
    }
}
