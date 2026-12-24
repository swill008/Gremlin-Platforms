// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The folder rows of the Elite window (15 S14, S33, S54): Elite's Bindings folder (Folder found,
// Browse…, Use This Folder, Read Again, Open Folder, Watch) and the Game folder (Browse…, Use This
// Game Folder, Open Folder, Found automatically).
// `win` is the Elite window (Main.qml): its state and functions, read and called as
// win.<name> exactly as Main.qml's own items do.
// folderField and gameField are the two boxes (the window fills and reads them).

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Shared
import Gremlin.Style

ColumnLayout {
    property var win: null
    property alias folderField: _folderField
    property alias gameField: _gameField
    Layout.fillWidth: true
    spacing: Style.dp(12)
    SectionHeading {
        Layout.fillWidth: true
        text: qsTr("Elite's Bindings folder")
        help: qsTr("Where Elite keeps its keybinds files, usually %LOCALAPPDATA%\\Frontier Developments\\Elite Dangerous\\Options\\Bindings. Change it only if Elite keeps them somewhere else. Read Again reads the files once more.")
    }
    RowLayout {
        Layout.fillWidth: true
        spacing: Style.dp(10)
        StatePill {
            objectName: "eliteFolderChip"
            visible: win._readKnown
            text: win._readOk ? qsTr("Folder found") : qsTr("Folder not found")
            tone: win._readOk ? "ok" : "warn"
        }
        TextField {
            id: _folderField
            objectName: "eliteFolderField"
            Layout.fillWidth: true
            Layout.preferredHeight: Style.dp(36)
            placeholderText: win._settings.standardFolder
            property bool edited: false     // typed in since the last saved value
            onTextEdited: edited = true
        }
        Button {
            objectName: "eliteBrowseBindingsFolder"
            actionId: "plugin.eliteDangerous.folder.browse"
            text: qsTr("Browse\u2026")
            onClicked: win.act("folder.browse")
        }
        Button {
            objectName: "eliteUseBindingsFolder"
            actionId: "plugin.eliteDangerous.folder.use"
            text: qsTr("Use This Folder")
            enabled: _folderField.text.length > 0
                && _folderField.text !== win._settings.bindingsFolder
            onClicked: win.act("folder.use", { path: _folderField.text })
        }
        Button {
            objectName: "eliteReadAgain"
            actionId: "plugin.eliteDangerous.folder.readAgain"
            text: qsTr("Read Again")
            onClicked: win.act("folder.readAgain")
        }
        Button {
            objectName: "eliteOpenBindingsFolder"
            actionId: "plugin.eliteDangerous.folder.open"
            text: qsTr("Open Folder")
            readonly property string path: _filesCode.folderPath(_folderField,
                win._settings.bindingsFolder || win._settings.standardFolder)
            enabled: path.length > 0 && plugin.pathExists(path)
            onClicked: win.act("folder.open")
        }
    }
    // A folder typed in can be read; Gremlin writes into it (Make Active, Rebind) only when
    // this is selected (33b). The standard folder needs no permission.
    RowLayout {
        Layout.fillWidth: true
        spacing: Style.dp(10)
        visible: win._typedFolder
        CheckBox {
            objectName: "eliteAllowWrite"
            actionId: "plugin.eliteDangerous.folder.allowWrite"
            text: qsTr("Allow writing to this folder")
            checked: win._settings.allowWriteBindingsFolder === true
            onToggled: win.act("folder.allowWrite", { value: checked })
        }
        HelpMark {
            noAction: "Only shows its help text; nothing to run"
            text: qsTr("Gremlin changes Elite's keybinds files (Make Active, Rebind in Elite) only in Elite's standard Bindings folder unless you select this for the folder you typed. Choosing another folder clears it.")
        }
        Item { Layout.fillWidth: true }
    }
    RowLayout {
        Layout.fillWidth: true
        spacing: Style.dp(10)
        CheckBox {
            objectName: "eliteWatch"
            actionId: "plugin.eliteDangerous.watch"
            text: qsTr("Watch Elite's keybinds in the background")
            checked: win._settings.watch !== false
            onToggled: win.act("watch", { value: checked })
        }
        HelpMark {
            noAction: "Only shows its help text; nothing to run"
            text: qsTr("When Elite saves its keybinds, Gremlin reads them again, even with this window closed. If a file changes outside Gremlin, a snapshot of the old one is kept first.")
        }
        Item { Layout.fillWidth: true }
    }

    SectionHeading {
        Layout.fillWidth: true
        text: qsTr("Game folder")
        help: qsTr("Where Elite is installed. Gremlin looks for it itself and reads the game's own keybinds from it. Type a folder here only when it is not found, or to use another one; a typed folder wins.")
    }
    RowLayout {
        Layout.fillWidth: true
        spacing: Style.dp(10)
        TextField {
            id: _gameField
            objectName: "eliteGameFolderField"
            Layout.fillWidth: true
            Layout.preferredHeight: Style.dp(36)
            placeholderText: win._settings.detectedGame
                ? win._settings.detectedGame : qsTr("Not found")
            property bool edited: false     // typed in since the last saved value
            onTextEdited: edited = true
        }
        Button {
            objectName: "eliteBrowseGameFolder"
            actionId: "plugin.eliteDangerous.gameFolder.browse"
            text: qsTr("Browse\u2026")
            onClicked: win.act("gameFolder.browse")
        }
        Button {
            objectName: "eliteUseGameFolder"
            actionId: "plugin.eliteDangerous.game.use"
            text: qsTr("Use This Game Folder")
            enabled: _gameField.text.length > 0
                && _gameField.text !== win._settings.gameFolder
            onClicked: win.act("game.use", { path: _gameField.text })
        }
        Button {
            objectName: "eliteOpenGameFolder"
            actionId: "plugin.eliteDangerous.game.open"
            text: qsTr("Open Folder")
            readonly property string path: _filesCode.folderPath(_gameField,
                win._settings.detectedGame)
            enabled: path.length > 0 && plugin.pathExists(path)
            onClicked: win.act("game.open")
        }
    }
    Label {
        objectName: "eliteGameFound"
        visible: !_gameField.text.length && !!win._settings.detectedGame
        color: Style.fgMuted
        text: qsTr("Found automatically in %1.").arg(win._settings.detectedFrom || "")
    }
}
