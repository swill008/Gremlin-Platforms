// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The missing-devices line (15, gripe list 2 item 8): an amber line "N devices these keybinds use
// are not plugged in: A, B" with a Details... button. Details shows which devices and how many
// commands use each, and what Elite itself wrote in BindingLoadingErrors.log, in plain words
// (the raw line is in a tooltip). Elite skips a keybinds file it can't fully load, which is why
// binds seem to vanish. Hidden when nothing is missing and the log has no lines.
//
//   MissingDevices { missing: [{name, vid, pid, perArea}]; log: [{raw, plain}] }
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
        if (Array.isArray(pa)) {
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
                        delegate: Label {
                            required property var modelData
                            required property int index
                            objectName: "eliteMissingLog_" + index
                            Layout.fillWidth: true
                            text: modelData.plain && modelData.plain.length > 0 ? modelData.plain : modelData.raw
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: Style.fg
                            ToolTip.visible: _hover.hovered && !!modelData.raw
                            ToolTip.text: modelData.raw || ""
                            HoverHandler { id: _hover }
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
