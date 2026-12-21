// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Keybinds Properties (15 S50): the box the Properties… button opens for the keybinds chosen in
// the drop-down. A Name box for a friendly name (your own keybinds can be named too), then the
// file, Elite's preset name, when and from where they were imported, how many commands there are
// and how many are bound, each device they use with its command count, and whether they are
// active in Elite.
//
//   KeybindsProperties { props: <the plugin's keybinds_properties answer>
//                        onRenameRequested: function (name) {...}; onCloseRequested: ... }

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style

Popup {
    id: _root
    objectName: "eliteKeybindsProperties"

    property var props: null
    // Rename... (S51): the box opens with the Name box ready to type in.
    property bool focusName: false
    // Saving the Name box: the new text (empty brings back the default name).
    signal renameRequested(string name)
    signal closeRequested()

    readonly property var _p: props || ({})
    readonly property bool _own: !!props && props.imported === null
    // What the Name box shows for your own keybinds until they are named; an empty box brings it back.
    readonly property string _default: _own ? qsTr("Your keybinds") : ""
    readonly property var _imp: (props && props.imported) ? props.imported : null

    function _when() {
        if (!_imp) return ""
        var parts = []
        if (_imp.time) parts.push(Qt.formatDateTime(new Date(_imp.time * 1000), "d MMM yyyy, HH:mm"))
        if (_imp.from) parts.push(qsTr("from %1").arg(_imp.from))
        return parts.join(", ")
    }

    function _countText(n) {
        return n === 0 ? qsTr("none") : (n === 1 ? qsTr("1 command") : qsTr("%1 commands").arg(n))
    }

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    focus: true
    padding: Style.dp(20)
    width: Math.min(Style.dp(560), (parent ? parent.width : Style.dp(560)) - Style.dp(40))
    height: Math.min(implicitHeight, (parent ? parent.height : Style.dp(700)) - Style.dp(40))
    closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside

    background: Rectangle { color: Style.background; border.color: Style.line; border.width: 1 }

    onOpened: if (focusName) { _name.forceActiveFocus(); _name.selectAll() }
    onAboutToShow: _name.text = _p.friendlyName || _default

    contentItem: ColumnLayout {
        spacing: Style.dp(10)

        Label {
            text: qsTr("Keybinds Properties")
            font.bold: true
            font.pixelSize: Style.dp(18)
            color: Style.fgStrong
        }
        Label {
            text: qsTr("NAME")
            font.bold: true
            font.pixelSize: Style.dp(12)
            color: Style.fgMuted
        }
        TextField {
            id: _name
            objectName: "eliteKeybindsName"
            // Enter or leaving the box runs this action (the control API's `keybinds.rename`).
            property string actionId: "plugin.eliteDangerous.keybinds.rename"
            Layout.fillWidth: true
            Layout.preferredHeight: Style.dp(36)
            selectByMouse: true
            // Enter or leaving the box saves; an unchanged name sends nothing.
            onEditingFinished: {
                var shown = (_root._own && text === _root._default) ? "" : text
                if (shown !== (_root._p.friendlyName || ""))
                    _root.renameRequested(shown)
            }
        }
        Label {
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            color: Style.fgMuted
            text: qsTr("Only the name Gremlin shows. Elite's files keep their own names.")
        }
        Rectangle { Layout.fillWidth: true; height: 1; color: Style.line }

        ScrollView {
            id: _scroll
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.preferredHeight: _body.implicitHeight
            contentWidth: availableWidth
            clip: true

            ColumnLayout {
                id: _body
                width: _scroll.availableWidth
                spacing: Style.dp(8)

                GridLayout {
                    Layout.fillWidth: true
                    columns: 2
                    columnSpacing: Style.dp(24)
                    rowSpacing: Style.dp(6)
                    Label { text: qsTr("File"); color: Style.fgMuted }
                    Label {
                        objectName: "eliteKeybindsFile"
                        Layout.fillWidth: true
                        elide: Text.ElideMiddle
                        textFormat: Text.PlainText
                        text: _root._p.file || ""
                    }
                    Label { text: qsTr("Elite's preset name"); color: Style.fgMuted }
                    Label {
                        objectName: "eliteKeybindsPreset"
                        Layout.fillWidth: true
                        elide: Text.ElideRight
                        textFormat: Text.PlainText
                        text: _root._p.presetName || ""
                    }
                    Label { text: qsTr("Imported"); color: Style.fgMuted; visible: !!_root._imp }
                    Label {
                        objectName: "eliteKeybindsImported"
                        visible: !!_root._imp
                        Layout.fillWidth: true
                        elide: Text.ElideRight
                        textFormat: Text.PlainText
                        text: _root._when()
                    }
                    Label { text: qsTr("Commands"); color: Style.fgMuted }
                    Label {
                        objectName: "eliteKeybindsCommands"
                        Layout.fillWidth: true
                        text: _root._p.commands
                            ? qsTr("%1; %2 of them bound").arg(_root._p.commands.total).arg(_root._p.commands.bound)
                            : ""
                    }
                }
                Rectangle { Layout.fillWidth: true; height: 1; color: Style.line }
                Label {
                    text: qsTr("DEVICES")
                    font.bold: true
                    font.pixelSize: Style.dp(12)
                    color: Style.fgMuted
                }
                Repeater {
                    model: _root._p.devices || []
                    delegate: RowLayout {
                        required property var modelData
                        required property int index
                        objectName: "eliteKeybindsDevice_" + index
                        Layout.fillWidth: true
                        spacing: Style.dp(24)
                        Label {
                            Layout.fillWidth: true
                            Layout.preferredWidth: 1
                            elide: Text.ElideRight
                            textFormat: Text.PlainText
                            text: modelData.name
                        }
                        Label {
                            objectName: "eliteKeybindsDeviceCount_" + index
                            Layout.fillWidth: true
                            Layout.preferredWidth: 1
                            color: Style.fgMuted
                            text: _root._countText(modelData.commands)
                        }
                    }
                }
            }
            ListWheel { target: _scroll.contentItem }
        }

        Rectangle { Layout.fillWidth: true; height: 1; color: Style.line }
        Label {
            objectName: "eliteKeybindsActive"
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            color: Style.fgMuted
            text: _root._p.active
                ? qsTr("Active in Elite.")
                : qsTr("Not active in Elite. Use Make Active to load them into Elite.")
        }
        Button {
            Layout.alignment: Qt.AlignRight
            objectName: "eliteKeybindsClose"
            actionId: "plugin.eliteDangerous.keybinds.properties.close"
            text: qsTr("Close")
            onClicked: _root.closeRequested()
        }
    }
}
