// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Backend
import Gremlin.Base
import Gremlin.Device
import Gremlin.Profile
import Gremlin.Style
import Gremlin.UI

import Gremlin.Menus

ThemedMenuBar {
    // The main window: Recent and the plugins that are on.
    required property var mainWindow

    ThemedMenu {
        title: qsTr("File")

        ThemedMenuItem { command: "file.new" }
        ThemedMenuItem { command: "file.load" }
        ThemedMenu {
            id: _recentMenu
            title: qsTr("Recent")

            Instantiator {
                model: backend ? backend.recentProfiles : []
                delegate: ThemedMenuItem {
                    required property var modelData
                    actionId: "main.recent.load"
                    text: mainWindow.fileNameOf(modelData)
                    PointerTip {
                        text: modelData
                        show: true
                    }
                    onTriggered: () => { mainWindow.loadRecent(modelData) }
                }
                onObjectAdded: (index, object) => _recentMenu.insertItem(index, object)
                onObjectRemoved: (index, object) => _recentMenu.removeItem(object)
            }
        }
        ThemedMenuItem { command: "file.save" }
        ThemedMenuItem { command: "file.saveAs" }
        ThemedMenuSeparator {}
        ThemedMenuItem { command: "file.programFolder" }
        ThemedMenuItem { command: "file.dataFolder" }
        ThemedMenuSeparator {}
        ThemedMenuItem { command: "file.exit" }
    }

    ThemedMenu {
        title: qsTr("View")

        ThemedMenuItem { command: "view.home" }
        ThemedMenuItem { command: "view.deviceBindings" }
        ThemedMenuSeparator {}
        ThemedMenu {
            title: qsTr("Home Layout")
            ThemedMenuItem { command: "view.layout.single" }
            ThemedMenuItem { command: "view.layout.side" }
            ThemedMenuItem { command: "view.layout.stacked" }
        }
        ThemedMenuSeparator {}
        ThemedMenuItem { command: "view.palette" }
    }

    ThemedMenu {
        title: qsTr("Tools")

        ThemedMenu {
            title: qsTr("Viewers")
            ThemedMenuItem { command: "tools.vjoyViewer" }
            ThemedMenuItem { command: "tools.inputTester" }
        }
        ThemedMenu {
            title: qsTr("Device Setup")
            ThemedMenuItem { command: "tools.calibration" }
            ThemedMenuItem { command: "tools.hidhide" }
            ThemedMenuItem { command: "tools.configureInput" }
            ThemedMenuItem { command: "tools.configureOutput" }
            ThemedMenuItem { command: "tools.deviceInfo" }
            ThemedMenuItem { command: "tools.deviceLibrary" }
            ThemedMenuItem { command: "tools.devicePack" }
        }
        ThemedMenu {
            title: qsTr("Mapping")
            ThemedMenuItem { command: "tools.logical" }
            ThemedMenuItem { command: "tools.deviceMappingEditor" }
            ThemedMenuItem { command: "tools.bindingFlowEditor" }
            ThemedMenuItem { command: "tools.actionLibrary" }
            ThemedMenuItem { command: "tools.autoMappingTool" }
            ThemedMenuItem { command: "tools.manageModes" }
            ThemedMenuItem { command: "tools.search" }
            ThemedMenuItem { command: "tools.health" }
        }
        ThemedMenuSeparator {}
        ThemedMenuItem { command: "tools.oscMonitor" }
        ThemedMenuItem { command: "tools.screenSaverMode" }
        ThemedMenuItem { command: "tools.drivers" }
        ThemedMenuItem { command: "tools.history" }
        ThemedMenuItem { command: "tools.options" }
    }

    ThemedMenu {
        id: _pluginsMenu
        title: qsTr("Plugins")

        ThemedMenuItem { command: "plugins.window" }
        ThemedMenuSeparator { visible: mainWindow.enabledPlugins.length > 0 }
        Instantiator {
            model: mainWindow.enabledPlugins
            delegate: ThemedMenuItem {
                required property var modelData
                command: "plugin.open." + modelData.id
            }
            // After Plugins… and its separator.
            onObjectAdded: (index, object) => _pluginsMenu.insertItem(index + 2, object)
            onObjectRemoved: (index, object) => _pluginsMenu.removeItem(object)
        }
    }

    ThemedMenu {
        title: qsTr("Debug")

        ThemedMenuItem { command: "debug.liveLog" }
        // 01 S250: right below Live Log Reader.
        ThemedMenuItem { command: "debug.logFiles" }
        ThemedMenuItem { command: "debug.tracing" }
        ThemedMenuItem { command: "debug.qmlDebugServer" }
        ThemedMenuItem { command: "debug.saveWindowState" }
    }

    ThemedMenu {
        title: qsTr("Help")

        ThemedMenuItem { command: "help.guide" }
        ThemedMenuItem { command: "help.updates" }
        ThemedMenuItem { command: "help.whatsNew" }
        ThemedMenuItem { command: "help.diagnostics" }
        ThemedMenuItem { command: "help.about" }
    }
}
