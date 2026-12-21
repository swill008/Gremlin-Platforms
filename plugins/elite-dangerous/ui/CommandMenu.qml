// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The right-click menus of the Elite window (15 G8), on the program's shared ContextMenu.
//
// A command row (heading: false) lists Map to Control..., Find uses..., Go to Binding and
// Remove Binding (only when `mapped`), Accept Not Bound (greyed unless the command has nothing
// bound, S53), Copy Name, Copy Key, Rebind in Elite... and Undo.
// A group heading (heading: true) lists Open All, Close All, Close Other Groups and
// Accept All Not Bound in This Group (greyed when the group has none, S53).
// Each row carries the id of the action it runs (opts.actionId, 13 S126).
// Choosing a row emits chosen(action), one of: bind, find, goto, remove, copy-name, copy-key,
// rebind, undo, accept-unbound, open-all, close-all, close-others. The owner does the work.
//
//   CommandMenu { id: _menu; onChosen: (action) => ... }
//   _menu.command = row.cmd; _menu.mapped = ...; _menu.openAt(row, mouse.x, mouse.y)

import QtQuick

import Gremlin.Menus

ContextMenu {
    id: _root
    objectName: "eliteCommandMenu"

    property var command: null
    property bool mapped: false
    property bool heading: false
    // Undo has nothing to undo until something was done.
    property bool canUndo: true
    // Accept Not Bound needs a command with nothing bound (and not accepted yet).
    property bool canAcceptUnbound: false
    // Accept All Not Bound in This Group needs at least one such command in the group.
    property bool canAcceptGroup: false
    signal chosen(string action)

    function _pick(action) {
        return function() { _root.chosen(action) }
    }

    build: function() {
        var title = _root.command ? String(_root.command.name || _root.command.title || "") : ""
        if (_root.heading) {
            return MenuModel.menu("eliteGroup", title, [
                MenuModel.action(qsTr("Open All"), _root._pick("open-all"), true, { actionId: "plugin.eliteDangerous.groups.openAll" }),
                MenuModel.action(qsTr("Close All"), _root._pick("close-all"), true, { actionId: "plugin.eliteDangerous.groups.closeAll" }),
                MenuModel.action(qsTr("Close Other Groups"), _root._pick("close-others"), true, { actionId: "plugin.eliteDangerous.group.closeOthers" }),
                MenuModel.action(qsTr("Accept All Not Bound in This Group"), _root._pick("accept-unbound"), _root.canAcceptGroup,
                                 { shownOff: true, tip: qsTr("Every command in this group already has a key or button, or is accepted."),
                                   actionId: "plugin.eliteDangerous.unbound.acceptGroup" })
            ])
        }
        var m = _root.mapped
        return MenuModel.menu("eliteCommand", title, [
            MenuModel.action(qsTr("Map to Control\u2026"), _root._pick("bind"), true,
                             { actionId: "plugin.eliteDangerous.command.map" }),
            MenuModel.action(qsTr("Find uses\u2026"), _root._pick("find"), true,
                             { actionId: "plugin.eliteDangerous.command.findUses" }),
            m ? MenuModel.action(qsTr("Go to Binding"), _root._pick("goto"), true,
                             { actionId: "plugin.eliteDangerous.command.goTo" }) : null,
            m ? MenuModel.action(qsTr("Remove Binding"), _root._pick("remove"), true,
                             { actionId: "plugin.eliteDangerous.command.removeBinding", danger: true }) : null,
            MenuModel.action(qsTr("Accept Not Bound"), _root._pick("accept-unbound"), _root.canAcceptUnbound,
                             { shownOff: true, tip: qsTr("This command has a key or button, or is already accepted."),
                               actionId: "plugin.eliteDangerous.unbound.accept" }),
            MenuModel.action(qsTr("Copy Name"), _root._pick("copy-name"), true,
                             { actionId: "plugin.eliteDangerous.command.copyName" }),
            MenuModel.action(qsTr("Copy Key"), _root._pick("copy-key"), true,
                             { actionId: "plugin.eliteDangerous.command.copyKey" }),
            MenuModel.action(qsTr("Rebind in Elite\u2026"), _root._pick("rebind"), true,
                             { actionId: "plugin.eliteDangerous.command.rebind" }),
            MenuModel.action(qsTr("Undo"), _root._pick("undo"), _root.canUndo,
                             { shownOff: true, tip: qsTr("Nothing to undo."), actionId: "plugin.eliteDangerous.undo" })
        ])
    }
}
