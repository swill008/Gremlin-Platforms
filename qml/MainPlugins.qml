// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The main window's plugins (15 S3, S4): one command per plugin that is on,
// their notices for the footer and Health, and opening a plugin's window.
// Main.qml keeps _pluginsModel, enabledPlugins and pluginNotices.
// Part of Main.qml (_mainPlugins); names it uses are the window's, found through the window's context.

import QtQuick
import Gremlin.Menus

QtObject {
    // The plugins' lines from _pluginsModel.noticesJson ([{id, pluginId, plugin,
    // level, text}], oldest first).
    function refreshPluginNotices() {
        var list = []
        try {
            list = JSON.parse(_pluginsModel.noticesJson)
        } catch (e) {
            list = []
        }
        _root.pluginNotices = list
    }

    // One command per plugin that is on (plugin.open.<id>, owner "plugins"): the menu, the
    // Command Palette and the control API all read them from the one command list.
    function refreshPluginCommands() {
        var list = []
        try {
            list = JSON.parse(_pluginsModel.enabledList())
        } catch (e) {
            list = []
        }
        Commands.removeOwner("plugins")
        Commands.defineAll(list.map(function(p) {
            return { id: "plugin.open." + p.id, text: p.name, group: "Plugins", window: true,
                     keywords: "plugin",
                     run: function() { openPlugin(p.id) } }
        }), "plugins")
        // After the commands exist, so each menu item finds its command.
        _root.enabledPlugins = list
    }

    // Opens a plugin's own window; a QML file that doesn't load says which file and line.
    function openPlugin(id) {
        var text = ""
        try {
            var r = JSON.parse(_pluginsModel.open(String(id)))
            if (r && r.ok === false)
                text = String(r.text || "")
        } catch (e) {
            text = "The plugin's window could not be opened."
        }
        if (text.length) {
            _notificationDialog.title = "Plugin"
            _notificationDialog.text = text
            _notificationDialog.open()
        }
    }
}
