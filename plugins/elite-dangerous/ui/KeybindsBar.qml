// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Keybinds bar of the Elite window (15 S22, S26, S50, S51): which keybinds are on show (the drop-down
// with each entry's right-click menu), Import Keybinds…, Properties…, Make Active and Undo in
// Elite, and which keybinds are active in Elite.
// `win` is the Elite window (Main.qml): its state and functions, read and called as
// win.<name> exactly as Main.qml's own items do.
// kbMenu is the window's KeybindsMenu; box is the drop-down (the window reads and sets its row).

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style

RowLayout {
    property var win: null
    property var kbMenu: null
    property alias box: _kbBox
    Layout.fillWidth: true
    Layout.topMargin: Style.dp(6)
    spacing: Style.dp(10)
    Label { text: qsTr("Keybinds"); color: Style.fgMuted }
    ComboBox {
        id: _kbBox
        objectName: "eliteKeybinds"
        // Takes the space the buttons leave, up to its text, so the row never
        // pushes the page wider than the window.
        Layout.fillWidth: true
        Layout.minimumWidth: Style.dp(120)
        Layout.preferredWidth: Style.dp(120)
        Layout.maximumWidth: Math.max(Style.dp(300), win._kbTextWidth + Style.dp(56))
        ToolTip.visible: hovered && win._kbTextWidth + Style.dp(56) > width
        ToolTip.text: currentText
        popup.width: Math.max(width, win._kbTextWidth + Style.dp(56))
        // The list stays open behind the right-click menu.
        popup.closePolicy: win._kbMenuIndex >= 0 ? Popup.NoAutoClose
            : (Popup.CloseOnEscape | Popup.CloseOnPressOutsideParent)
        // The menu takes the keyboard focus and a ComboBox hides its list when
        // it loses focus: while a menu is up for a row, the list is put back
        // (without taking the focus from the menu).
        popup.onClosed: {
            if (win._kbMenuIndex >= 0 && kbMenu.entry) {
                _kbBox.popup.focus = false
                Qt.callLater(function () {
                    if (win._kbMenuIndex >= 0) _kbBox.popup.open()
                })
            } else {
                _kbBox.popup.focus = true
            }
        }
        textRole: "text"
        model: (win._kb.items || []).map(function (it) {
            var n = _kbCode._kbNote(it)
            return { text: _kbCode._kbTitle(it) + (n ? " " + n : ""),
                     title: _kbCode._kbTitle(it), note: n }
        })
        delegate: ItemDelegate {
            required property var modelData
            required property int index
            width: ListView.view ? ListView.view.width : implicitWidth
            text: modelData.text
            noAction: "Only picks a row of the Keybinds drop-down; the drop-down's chosen row is its value."
            highlighted: _kbBox.highlightedIndex === index || win._kbMenuIndex === index
            property bool menuRow: win._kbMenuIndex === index
            // Readable mark that the open right-click menu acts on this row.
            MouseArea {
                objectName: "eliteKeybindsMenuRow_" + index
                visible: parent.menuRow
                enabled: false
                width: 2; height: 2
                property string noAction: "Marks the row the right-click menu acts on."
            }
            // Right-click: the menu of this entry (S51).
            MouseArea {
                objectName: "eliteKeybindsRow_" + index
                anchors.fill: parent
                acceptedButtons: Qt.RightButton
                property string noAction: "Opens the entry's right-click menu, whose rows are the actions."
                onClicked: function (mouse) {
                    _kbCode.openKbMenu(win._kb.items[index], parent, mouse.x, mouse.y, index)
                }
            }
            contentItem: RowLayout {
                spacing: Style.dp(8)
                Label {
                    text: modelData.title
                    color: Style.fgStrong
                    elide: Text.ElideRight
                }
                Label {
                    visible: modelData.note.length > 0
                    text: modelData.note
                    color: Style.fgMuted
                    font.pixelSize: Style.dp(12)
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }
                Item { Layout.fillWidth: modelData.note.length === 0 }
            }
        }
        onActivated: function (i) {
            win._kbId = win._kb.items[i].id
            _kbCode._switchKeybinds()
        }
    }
    Button {
        objectName: "eliteImportKeybinds"
        actionId: "plugin.eliteDangerous.import.keybinds"
        text: qsTr("Import Keybinds…")
        onClicked: win.act("import.keybinds")
    }
    Button {
        objectName: "eliteKeybindsPropertiesButton"
        actionId: "plugin.eliteDangerous.keybinds.properties"
        text: qsTr("Properties…")
        enabled: !!_kbCode._kbItem()
        onClicked: win.act("keybinds.properties")
    }
    Button {
        objectName: "eliteMakeActive"
        actionId: "plugin.eliteDangerous.make.active"
        text: qsTr("Make Active")
        enabled: !!_kbCode._kbItem() && !_kbCode._kbItem().active && !win._filesBusy
        onClicked: win.act("make.active")
    }
    Button {
        objectName: "eliteUndoFiles"
        actionId: "plugin.eliteDangerous.undo.files"
        text: qsTr("Undo in Elite")
        enabled: win._filesUndo && !win._filesBusy
        onClicked: win.act("undo.files")
    }
    // Only when the keybinds on show are not the ones Elite uses.
    Label {
        Layout.fillWidth: true
        elide: Text.ElideRight
        color: Style.fgMuted
        visible: text.length > 0
        text: {
            if (!win._kb.active || win._kb.active === win._kbId)
                return ""
            var items = win._kb.items || []
            for (var i = 0; i < items.length; i++)
                if (items[i].id === win._kb.active)
                    return qsTr("Active in Elite: %1").arg(items[i].name)
            return ""
        }
    }
}
