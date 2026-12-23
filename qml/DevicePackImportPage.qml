// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style

// The Import tab of Export / Import Device: the file, who made it, where it goes, and the
// list of sections and rows to select. `_win` is the window (DialogDevicePack.qml).

ColumnLayout {
    id: _page
    required property var _win
    property alias importDevice: _importDevice
    property alias saveAs: _saveAs
    spacing: Style.dp(8)
    RowLayout {
        Layout.fillWidth: true
        Button {
            objectName: "packChooseFile"
            actionId: "devicePack.chooseFile"
            text: "Choose File…"
            onClicked: _win.act(actionId)
        }
        Item { Layout.fillWidth: true }
    }
    RowLayout {
        Layout.fillWidth: true
        spacing: Style.dp(16)
        Rectangle {
            // Smaller in a low window, so Import below stays in view.
            readonly property real side: Math.max(Style.dp(96), Math.min(Style.dp(200),
                                             _win.height - Style.dp(600)))
            Layout.preferredWidth: side
            Layout.preferredHeight: side
            Layout.alignment: Qt.AlignTop
            color: Style.bgCard
            border.color: Style.line
            radius: Style.dp(4)
            visible: _win.importPhoto.length > 0 && _win.mode === "import"
            Image {
                anchors.fill: parent
                anchors.margins: Style.dp(8)
                source: _win.importPhoto
                asynchronous: true
                sourceSize.width: Style.dp(200)
                sourceSize.height: Style.dp(200)
                fillMode: Image.PreserveAspectFit
            }
        }
        ColumnLayout {
            Layout.fillWidth: true
            Label {
                textFormat: Text.PlainText
                text: _win.importName.length ? importName : "No file open"
                color: Style.foreground
                font.pixelSize: Style.dp(18)
                font.bold: true
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            Label {
                text: _win.importTarget === "existing"
                      ? "This is the Windows name in the file. The device you choose below is the one that gets the changes."
                      : "Windows name in the file."
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
                color: Style.fgMuted
                visible: _win.importName.length > 0
            }
            // Who made the pack, when, and their note.
            Label {
                objectName: "packNotes"
                textFormat: Text.PlainText
                visible: text.length > 0
                text: {
                    var n = _win.packNotes || {}
                    var by = []
                    if (n.author)
                        by.push("By " + n.author)
                    if (n.exportedOn)
                        by.push(n.exportedOn)
                    if (n.program)
                        by.push("Gremlin-Platforms " + n.program)
                    var lines = []
                    if (by.length)
                        lines.push(by.join(" \u00b7 "))
                    if (n.note)
                        lines.push(n.note)
                    return lines.join("\n")
                }
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
                color: Style.fg
            }
            // A driver the pack needs isn't found: say so at once.
            Label {
                objectName: "packDrivers"
                visible: _win.packDrivers.length > 0
                text: _win.packDrivers.join("\n")
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
                color: Style.warn
            }
        }
    }
    // Where it goes (D-FIXLIST-B2 3a): a new device folder, or
    // merged onto a device here (preview, Replace, Restore Import).
    RowLayout {
        Layout.fillWidth: true
        spacing: Style.dp(16)
        RadioButton {
            objectName: "packTargetNew"
            actionId: "devicePack.target.new"
            text: "As a new device"
            checked: _win.importTarget === "new"
            onClicked: _win.act(actionId)
        }
        RadioButton {
            objectName: "packTargetExisting"
            actionId: "devicePack.target.existing"
            text: "Onto an existing device"
            checked: _win.importTarget === "existing"
            onClicked: _win.act(actionId)
        }
        Item { Layout.fillWidth: true }
    }
    RowLayout {
        Layout.fillWidth: true
        visible: _win.importTarget === "existing"
        Label { text: "Put it on"; color: Style.foreground }
        // One target: picking a device fills the name below, and
        // typing a name picks that device (or none, if it is new).
        ComboBox {
            id: _importDevice
            objectName: "packImportDevice"
            Layout.fillWidth: true
            model: _win.deviceModel
            // Named as on Home (twins "(2)", 08 S106a); the name
            // below is the device's own name.
            textRole: "label"
            displayText: currentIndex < 0 ? "(the name typed below)" : currentText
            property string actionId: "devicePack.import.device"
            onActivated: (index) => _win.act(actionId, { value: currentText })
        }
    }
    TextField {
        id: _saveAs
        Layout.fillWidth: true
        objectName: "packTargetName"
        placeholderText: _win.importTarget === "new"
                         ? "Name of the new device"
                         : "Device name on this machine (or pick one above)"
        onTextEdited: {
            // The typed name beats the row (08 S62), but a text that still
            // names the chosen row's device keeps its id (a twin stays itself).
            var keep = false
            if (_win.importGuid.length) {
                var chosenRow = _win.rowFor("", _win.importGuid)
                keep = chosenRow >= 0 && _win.foldName(_win.deviceModel.get(chosenRow).name)
                       === _win.foldName(text)
            }
            if (!keep)
                _win.importGuid = ""
            if (_win.importTarget === "existing")
                _importDevice.currentIndex = keep ? _win.rowFor("", _win.importGuid)
                                                  : _win.importRowOf(text)
        }
    }
    RowLayout {
        Layout.fillWidth: true
        Layout.leftMargin: 0
        spacing: Style.dp(8)
        Button {
            id: _openAll
            actionId: "devicePack.openAll"
            text: "Open All"
            enabled: _win.sections.length > 0
            onClicked: _win.act(actionId)
        }
        Button {
            id: _closeAll
            actionId: "devicePack.closeAll"
            text: "Close All"
            enabled: _win.sections.length > 0
            onClicked: _win.act(actionId)
        }
        DisabledReason { target: _openAll; reason: "Open a file first." }
        DisabledReason { target: _closeAll; reason: "Open a file first." }
        Item { Layout.fillWidth: true }
    }
    ScrollView {
        id: _scroll
        objectName: "packList"
        Layout.fillWidth: true
        Layout.fillHeight: true
        // The list takes the room left and scrolls: its content's
        // height must not push it up over the buttons above.
        Layout.preferredHeight: Style.dp(120)
        // About 3 rows, also after a long import report (D-XI-FIXES 23).
        Layout.minimumHeight: Style.dp(96)
        clip: true
        ScrollBar.horizontal.policy: ScrollBar.AlwaysOff
        ColumnLayout {
            width: _scroll.availableWidth
            spacing: Style.dp(8)
            Repeater {
                model: _win.sections
                delegate: ColumnLayout {
                    required property var modelData
                    required property int index
                    property string sectionKey: "s:" + (modelData.id || index)
                    Layout.fillWidth: true
                    spacing: Style.dp(4)
                    Rectangle {
                        Layout.fillWidth: true
                        height: Style.dp(32)
                        color: Style.bgRaised
                        radius: Style.dp(3)
                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: Style.dp(6)
                            anchors.rightMargin: Style.dp(8)
                            spacing: Style.dp(6)
                            DevicePackMark { section: modelData; _win: _page._win }
                            Item {
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                RowLayout {
                                    anchors.fill: parent
                                    spacing: Style.dp(6)
                                    Label {
                                        text: {
                                            var rev = _win.openRev
                                            return _win.isFoldedOpen(sectionKey) ? "\u25BC" : "\u25B6"
                                        }
                                        color: Style.fg
                                        font.pixelSize: Style.dp(10)
                                    }
                                    Label {
                                        textFormat: Text.PlainText
                                        text: modelData.title || ""
                                        color: Style.fg
                                        font.pixelSize: Style.dp(13)
                                        font.bold: true
                                        Layout.fillWidth: true
                                        elide: Text.ElideRight
                                    }
                                }
                                MouseArea {
                                    property string actionId: "devicePack.toggleFold"
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: _win.act(actionId, { row: sectionKey })
                                }
                            }
                        }
                    }
                    ColumnLayout {
                        visible: {
                            var rev = _win.openRev
                            return _win.isFoldedOpen(sectionKey)
                        }
                        Layout.fillWidth: true
                        Layout.leftMargin: Style.dp(28)
                        spacing: Style.dp(4)
                        TextField {
                            visible: modelData.kind === "output"
                            Layout.fillWidth: true
                            placeholderText: "Output name on this machine"
                            objectName: "packOutputTarget_" + (modelData.id || "")
                            Component.onCompleted: text = _win.targets[modelData.id] || modelData.target || ""
                            onTextEdited: _win.targets[modelData.id] = text
                        }
                        Repeater {
                            id: itemRows
                            property string sectionId: modelData.id || ""
                            property string sectionTitle: modelData.title || ""
                            model: modelData.items || []
                            delegate: ColumnLayout {
                                required property var modelData
                                required property int index
                                property string rowKey: "r:" + itemRows.sectionId + "/" + (modelData.id || index)
                                Layout.fillWidth: true
                                spacing: Style.dp(2)
                                Rectangle {
                                    Layout.fillWidth: true
                                    height: Style.dp(28)
                                    color: Style.bgCard
                                    border.color: Style.line
                                    radius: Style.dp(3)
                                    RowLayout {
                                        anchors.fill: parent
                                        anchors.leftMargin: Style.dp(6)
                                        anchors.rightMargin: Style.dp(8)
                                        spacing: Style.dp(6)
                                        CheckBox {
                                            actionId: "devicePack.import.row"
                                            checked: {
                                                var rev = _win.tickRev
                                                return _win.checks[modelData.id] === true
                                            }
                                            onToggled: _win.act(actionId, {
                                                row: itemRows.sectionTitle + " / " + (modelData.title || ""),
                                                checked: checked })
                                        }
                                        Item {
                                            Layout.fillWidth: true
                                            Layout.fillHeight: true
                                            RowLayout {
                                                anchors.fill: parent
                                                spacing: Style.dp(6)
                                                Label {
                                                    text: {
                                                        var rev = _win.openRev
                                                        return _win.isFoldedOpen(rowKey) ? "\u25BC" : "\u25B6"
                                                    }
                                                    color: Style.fgMuted
                                                    font.pixelSize: Style.dp(10)
                                                }
                                                Label {
                                                    textFormat: Text.PlainText
                                                    text: modelData.title || ""
                                                    color: Style.fg
                                                    Layout.fillWidth: true
                                                    elide: Text.ElideRight
                                                }
                                            }
                                            MouseArea {
                                                property string actionId: "devicePack.toggleFold"
                                                anchors.fill: parent
                                                cursorShape: Qt.PointingHandCursor
                                                onClicked: _win.act(actionId, { row: rowKey })
                                            }
                                        }
                                    }
                                }
                                ColumnLayout {
                                    visible: {
                                        var rev = _win.openRev
                                        return _win.isFoldedOpen(rowKey)
                                    }
                                    Layout.fillWidth: true
                                    Layout.leftMargin: Style.dp(28)
                                    spacing: Style.dp(4)
                                    Image {
                                        visible: modelData.kind === "image" && (modelData.url || "").length > 0
                                        Layout.preferredWidth: Style.dp(480)
                                        Layout.preferredHeight: Style.dp(320)
                                        Layout.maximumWidth: _scroll.availableWidth - Style.dp(56)
                                        fillMode: Image.PreserveAspectFit
                                        asynchronous: true
                                        sourceSize.width: Style.dp(480)
                                        sourceSize.height: Style.dp(320)
                                        source: modelData.url || ""
                                    }
                                    Label {
                                        visible: modelData.kind !== "image"
                                        textFormat: Text.PlainText
                                        text: modelData.body || ""
                                        color: Style.fg
                                        wrapMode: Text.WordWrap
                                        Layout.fillWidth: true
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    RowLayout {
        Button {
            id: _importButton
            objectName: "packImport"
            actionId: "devicePack.import"
            text: "Import"
            enabled: _win.importReason().length === 0
            onClicked: _win.act(actionId)
        }
        DisabledReason { target: _importButton; reason: _win.importReason() }
        Button {
            id: _undoButton
            objectName: "packUndo"
            actionId: "devicePack.restoreImport"
            text: "Restore Import"
            visible: _win.canUndo
            // The profile is not edited while it runs (04 S49).
            enabled: !_win.running && !_win._importing
            onClicked: _win.act(actionId)
        }
        DisabledReason {
            target: _undoButton
            reason: _win.running ? "Stop the profile to import." : ""
        }
    }
}
