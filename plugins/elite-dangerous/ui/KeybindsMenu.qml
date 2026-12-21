// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The right-click menu of an entry in the Elite window's Keybinds drop-down (15 S51), on the
// program's shared ContextMenu.
//
// Rows: Properties..., Rename... (imported only), Make Active (not the active keybinds), Undo in
// Elite (only the active keybinds), Compare with Active (not the active keybinds), Duplicate,
// Export..., Show in Folder, Delete (imported only; asks first). For your own keybinds Rename
// and Delete stay on show, greyed, and say why on hover. `fileName` names the file Duplicate
// and Export copy when it is one of Elite's own (your keybinds can use several presets).
// Dividers (MenuModel.separator()) sit between Properties/Rename, the Make Active group,
// Duplicate/Export/Show in Folder and Delete. Each row carries the id of the action it runs (13 S119). Choosing a row emits chosen(key),
// one of: properties, rename, makeActive, undoInElite, compare, duplicate, export,
// showInFolder, delete. The owner does the work.
//
//   KeybindsMenu { id: _menu; onChosen: (key) => ... }
//   _menu.entry = <a keybinds item>; _menu.openAt(row, mouse.x, mouse.y)

import QtQuick

import Gremlin.Menus

ContextMenu {
    id: _root
    objectName: "eliteKeybindsMenu"

    property var entry: null
    // The file of Elite's own keybinds that Duplicate and Export copy ("Custom.4.2.binds").
    property string fileName: ""
    property bool canUndo: false
    property bool busy: false
    signal chosen(string key)

    function _pick(key) {
        return function() { _root.chosen(key) }
    }

    build: function() {
        var it = _root.entry
        if (!it) return MenuModel.menu("eliteKeybinds", "", [])
        var own = it.source !== "imported"
        var title = it.friendlyName ? it.friendlyName : it.name
        var copy = own && _root.fileName.length ? " " + _root.fileName : ""
        return MenuModel.menu("eliteKeybinds", title, [
            MenuModel.action(qsTr("Properties\u2026"), _root._pick("properties"), true,
                             { actionId: "plugin.eliteDangerous.keybinds.menu.properties" }),
            MenuModel.action(qsTr("Rename\u2026"), _root._pick("rename"), !own,
                             { shownOff: true, actionId: "plugin.eliteDangerous.keybinds.menu.rename",
                               tip: qsTr("Your own keybinds keep their name.") }),
            MenuModel.separator(),
            it.active ? null : MenuModel.action(qsTr("Make Active"), _root._pick("makeActive"),
                             !_root.busy, { actionId: "plugin.eliteDangerous.keybinds.menu.makeActive" }),
            it.active ? MenuModel.action(qsTr("Undo in Elite"), _root._pick("undoInElite"),
                             _root.canUndo && !_root.busy,
                             { shownOff: true, actionId: "plugin.eliteDangerous.keybinds.menu.undoInElite",
                               tip: qsTr("There is no change to Elite's files to undo.") }) : null,
            it.active ? null : MenuModel.action(qsTr("Compare with Active"), _root._pick("compare"), true,
                             { actionId: "plugin.eliteDangerous.keybinds.menu.compare" }),
            MenuModel.separator(),
            MenuModel.action(qsTr("Duplicate") + copy, _root._pick("duplicate"), true,
                             { actionId: "plugin.eliteDangerous.keybinds.menu.duplicate" }),
            MenuModel.action(qsTr("Export%1\u2026").arg(copy), _root._pick("export"), true,
                             { actionId: "plugin.eliteDangerous.keybinds.menu.export", hint: qsTr("save a .binds copy to share") }),
            MenuModel.action(qsTr("Show in Folder"), _root._pick("showInFolder"), true,
                             { actionId: "plugin.eliteDangerous.keybinds.menu.showInFolder" }),
            MenuModel.separator(),
            MenuModel.action(qsTr("Delete"), _root._pick("delete"), !own,
                             { shownOff: true, danger: true, actionId: "plugin.eliteDangerous.keybinds.menu.delete",
                               hint: qsTr("imported only; asks first"),
                               tip: qsTr("Your own keybinds are Elite's files; Gremlin does not delete them.") })
        ])
    }
}
