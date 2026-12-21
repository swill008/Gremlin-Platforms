// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's answer to Help's Show me > links: brings the window forward
// and shows the menu, panel or banner the link names.
// Part of DialogDeviceMappingEditor.qml (_dmReveal); names it uses are the editor's.

import QtQuick

QtObject {
    // Help's Show me › into this window (07 S126, D-07-PLANES-FOLLOWUP
    // Q1a): brings the window forward (on the first device when none is
    // shown), shows the place named and hands it to pulse: a menu's title
    // in the bar (dmeMenu…), the Chips or Layers side panel brought out
    // (chipsSide, layersSide), Properties under Layers (propsPanel), the
    // banner in Background mode (dmeBgBanner) or the Background row in
    // Layers in Foreground mode (dmeBgRow).
    // Returns "" or why not, which the message line says too.
    function revealForHelp(name, pulse) {
        var menu = _helpMenus.hasOwnProperty(name)
        if (!menu && ["chipsSide", "layersSide", "propsPanel", "dmeBgBanner", "dmeBgRow"].indexOf(name) < 0)
            return "No such place in the Device Mapping Editor: " + name
        show()
        raise()
        requestActivate()
        if (!targetName.length && _inputDeviceItems.count > 0) {
            var first = _inputDeviceItems.objectAt(0)
            openForDevice(first.name, first.guid)
        }
        var why = ""
        var needsEdit = !menu || _helpEditOnlyMenus.indexOf(name) >= 0
        if (needsEdit && !targetName.length)
            why = "Choose a device from the File menu first."
        else if (needsEdit && (!editing || !_ed()))
            why = "Start editing the map to see this."
        else if (name === "propsPanel" && !propsHasSelection)
            why = "Select an item to see its Properties."
        if (why !== "") {
            say(why)
            return why
        }
        var item = null
        if (menu) {
            item = _dmCommands.menuBarItem(name)
        } else if (name === "chipsSide") {
            // Chips folds by itself in Background mode (07 S130).
            _dmPlanes.setEditPlane("foreground")
            _chipsSide.unfold()
            item = _chipsSide
        } else if (name === "layersSide") {
            _layersSide.unfold()
            item = _layersSide
        } else if (name === "propsPanel") {
            propsOn = true
            _layersSide.unfold()
            item = _propsPanel
        } else if (name === "dmeBgBanner") {
            _dmPlanes.setEditPlane("background")
            item = _bgBanner
        } else if (name === "dmeBgRow") {
            _dmPlanes.setEditPlane("foreground")
            _layersSide.unfold()
            item = _layersPanel.bgRowPart("dmeBgRow")
        }
        if (!item || !item.visible)
            return "Can't show this now"
        if (typeof pulse === "function")
            pulse(item)
        return ""
    }
}
