// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Map to Control panel of the Elite window (15 S16-S18, S28): the picked command, the
// control pressed, the Mode, what will be added, the In Use box, Add beside or Replace, Map to
// Control and Undo; below it Rebind in Elite when the pressed control is already used.
// `win` is the Elite window (Main.qml): its state and functions, read and called as
// win.<name> exactly as Main.qml's own items do.
// modeBox is the Mode drop-down (the window reads its row).

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Shared
import Gremlin.Style

ColumnLayout {
    property var win: null
    property alias modeBox: _modeBox
    Layout.fillWidth: true
    Layout.preferredWidth: 5
    Layout.alignment: Qt.AlignTop
    spacing: Style.dp(12)

    SectionHeading {
        Layout.fillWidth: true
        text: qsTr("Map to Control")
        help: qsTr("Pick a command, press a control and check what will be added. Nothing changes until you press Map to Control, and Undo takes the last mapping back.")
    }
    EmptyState {
        visible: !win._sel
        Layout.fillWidth: true
        Layout.preferredHeight: Style.dp(120)
        text: qsTr("Pick a command in the list.")
    }
    ColumnLayout {
        visible: !!win._sel
        Layout.fillWidth: true
        spacing: Style.dp(12)

        Label {
            Layout.fillWidth: true
            elide: Text.ElideRight
            font.pixelSize: Style.dp(16)
            font.bold: true
            color: Style.fgStrong
            text: win._sel ? win._sel.name : ""
        }
        Label {
            Layout.fillWidth: true
            elide: Text.ElideRight
            color: Style.fgMuted
            text: win._sel
                ? _rowsCode.areaName() + " · " + win._selGroup + " · "
                  + _rowsCode.boundText(win._sel)
                : ""
        }

        Label { text: qsTr("Control"); color: Style.fgMuted; font.pixelSize: Style.dp(12) }
        RowLayout {
            Layout.fillWidth: true
            spacing: Style.dp(10)
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: Style.dp(40)
                color: Style.bgWell
                border.color: Style.line
                radius: Style.dp(4)
                Label {
                    anchors.fill: parent
                    anchors.leftMargin: Style.dp(10)
                    verticalAlignment: Text.AlignVCenter
                    elide: Text.ElideRight
                    color: win._control ? Style.fgStrong : Style.fgMuted
                    text: win._control ? _cmdCode.controlText(win._control)
                                         : qsTr("No control yet")
                }
            }
            Button {
                id: _pressButton
                objectName: "elitePressControl"
                actionId: "plugin.eliteDangerous.press.control"
                text: qsTr("Press to Bind Control")
                enabled: !plugin.profileRunning
                onClicked: win.act("press.control")
                ToolTip.visible: hovered && plugin.profileRunning
                ToolTip.text: qsTr("The profile is running. Stop it to press a control.")
            }
        }
        Label {
            visible: win._pressText.length > 0
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            color: Style.warn
            text: win._pressText
        }

        Label { text: qsTr("Mode"); color: Style.fgMuted; font.pixelSize: Style.dp(12) }
        ComboBox {
            id: _modeBox
            objectName: "eliteMode"
            Layout.fillWidth: true
            model: win._modes.all
            onActivated: _cmdCode.applyPreview()
        }

        RowLayout {
            spacing: Style.dp(6)
            Label {
                text: qsTr("What will be added")
                color: Style.fgMuted
                font.pixelSize: Style.dp(12)
            }
            HelpMark {
                noAction: "Only shows its help text; nothing to run"
                text: qsTr("This is what Map to Control will do in the open profile, in the mode above. A vJoy output that is not selected yet gets selected for you.")
            }
        }
        Rectangle {
            Layout.fillWidth: true
            implicitHeight: _addCol.implicitHeight + Style.dp(20)
            color: Style.bgWell
            border.color: Style.line
            radius: Style.dp(4)
            ColumnLayout {
                id: _addCol
                anchors.fill: parent
                anchors.margins: Style.dp(10)
                spacing: Style.dp(6)
                Label {
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    color: Style.fgMuted
                    visible: !win._preview
                    text: !win._sel || win._sel.offer !== "none"
                        ? qsTr("Bind a control to see what will be added.") : ""
                }
                Label {
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    color: Style.warn
                    visible: !!win._preview && !!win._preview.refused
                    text: win._preview ? (win._preview.refused || "") : ""
                }
                Label {
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    color: Style.fg
                    visible: !!win._preview && !!win._preview.now
                    text: qsTr("This control now does: %1")
                        .arg(win._preview ? (win._preview.now || "") : "")
                }
                Repeater {
                    model: win._preview && !win._preview.refused
                        ? (win._preview.willAdd || []) : []
                    delegate: Label {
                        required property string modelData
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        color: Style.fgStrong
                        text: modelData
                    }
                }
                Repeater {
                    model: win._preview && !win._preview.refused
                        ? (win._preview.willSelect || []) : []
                    delegate: Label {
                        required property string modelData
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        color: Style.fgMuted
                        text: qsTr("Will be selected: %1").arg(modelData)
                    }
                }
            }
        }
        InUseBox {
            objectName: "eliteInUseMap"
            visible: !!win._inUse && win._inUse["for"] === "map" && !win._inUseOk
            Layout.fillWidth: true
            used: win._inUse ? win._inUse.used : []
            commandName: win._inUse && win._inUse.used.length ? win._inUse.used[0].name : ""
            controlText: win._inUse && win._inUse.used.length
                ? (win._inUse.used[0].control || "") : ""
            actionPrefix: "inUse.map"
            onUseAnyway: win.act("inUse.map.useAnyway")
            onChangeMine: win.act("inUse.map.changeMine")
            onChangeOther: win.act("inUse.map.changeOther")
        }
        ColumnLayout {
            visible: !!win._preview && !!win._preview.now
            spacing: 0
            RadioButton {
                objectName: "eliteAddBeside"
                actionId: "plugin.eliteDangerous.preview.addBeside"
                text: qsTr("Add beside what it does now")
                checked: !win._replace
                onClicked: win.act("preview.addBeside")
            }
            RadioButton {
                objectName: "eliteReplace"
                actionId: "plugin.eliteDangerous.preview.replace"
                text: qsTr("Replace what it does now")
                checked: win._replace
                onClicked: win.act("preview.replace")
            }
        }

        LibraryButtons {
            Layout.fillWidth: true
            items: [
                { id: "map", text: qsTr("Map to Control"), kind: "main", actionId: "plugin.eliteDangerous.map",
                  enabled: !!win._request && !!win._preview
                      && !win._preview.refused && !plugin.profileRunning
                      && (!win._inUse || win._inUseOk),
                  tip: plugin.profileRunning
                      ? qsTr("The profile is running. Stop it first.")
                      : !win._control ? qsTr("Bind a control first.")
                      : (win._preview && win._preview.refused) || "" },
                { id: "undo", text: qsTr("Undo"), kind: "plain", actionId: "plugin.eliteDangerous.undo",
                  enabled: plugin.canUndo && !plugin.profileRunning,
                  tip: qsTr("Nothing to undo yet.") }
            ]
            onChosen: id => win.act(id)
        }
    }

    // Rebind in Elite: shown only when the control pressed is already used.
    ColumnLayout {
        visible: !!win._inUse && win._inUse["for"] === "rebind"
        Layout.fillWidth: true
        spacing: Style.dp(8)
        Label {
            Layout.fillWidth: true
            elide: Text.ElideRight
            font.bold: true
            color: Style.fgStrong
            text: qsTr("Rebind %1 in Elite").arg(win._rebindCmd ? win._rebindCmd.name : "")
        }
        InUseBox {
            objectName: "eliteInUseRebind"
            Layout.fillWidth: true
            used: win._inUse ? win._inUse.used : []
            commandName: win._inUse && win._inUse.used.length ? win._inUse.used[0].name : ""
            controlText: win._inUse && win._inUse.used.length
                ? (win._inUse.used[0].control || "") : ""
            actionPrefix: "inUse.rebind"
            onUseAnyway: win.act("inUse.rebind.useAnyway")
            onChangeMine: win.act("inUse.rebind.changeMine")
            onChangeOther: win.act("inUse.rebind.changeOther")
        }
    }
}
