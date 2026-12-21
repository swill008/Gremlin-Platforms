// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's own calls: the control API's action list (act and its
// registration), the handlers the menu items share with those actions, the Help guide, the
// kept copy and Edit's commands.
// Part of DialogDeviceMappingEditor.qml (_dmCalls); names it uses are the editor's.

import QtQuick
import QtQuick.Layouts

import Gremlin.Menus
import Gremlin.Style
import "helpers.js" as Helpers
import "confirm.js" as Confirm
import "rig_commands.js" as RigCommands

QtObject {
    function openColorField(field, hex, anchorItem) {
        if (!_colorPop)
            return
        _colorPop.openField(field, hex, anchorItem)
    }

    function act(id, args) {
        if (!_actions.length)
            return undefined
        return Commands.runOwn(_actions, "deviceMap." + id, args || {})
    }

    function _registerActions() {
        if (_actions.length)
            return
        _actions = Commands.openWindow(_editorWin, "deviceMap")
        Commands.defineActions(_actions, RigCommands.actions(_editorWin._ed, function(id) {
            if (id.indexOf("edit.") === 0)
                _editorWin.runEdit(id)
            else
                _dmCommands.runCmd(id)
        }))
        Commands.defineActions(_actions, _dmActions._windowActions())
    }

    function _unregisterActions() {
        if (!_actions.length)
            return
        var t = _actions
        _actions = ""
        Commands.closeWindow(t)
    }

    // The handlers the menu items had inline, now named so the menu and the
    // action share them.
    function armPrintArea() {
        var e = _ed()
        if (!e)
            return
        setPrintAreaShown(true)
        e.printAreaArm = true
        if (e.showFindMessage)
            e.showFindMessage("Drag on the map to set the print area. Esc cancels.")
    }

    function openPrintAreaColor() {
        var e = _ed()
        openColorField("printAreaColor", (e && e.printAreaColor.length) ? e.printAreaColor : String(Style.dangerBright), null)
    }

    function askDeleteTemplate(name) {
        Confirm.ask(_editorWin.contentItem, {
            title: "Delete template “" + name + "”?",
            text: "Layouts you made from it don't change.",
            undoable: false,
            action: "Delete Template",
            onAccept: function() {
                _hw.deleteTemplate(name)
                _editorWin.refreshTemplates()
            }
        })
    }

    // Reset Layout (07 S61): the shared question (01 S140).
    function askResetLayout() {
        return Confirm.ask(_editorWin.contentItem, {
            title: "Reset the layout?",
            text: "This clears everything from the map: chips, leaders, hotspots, drawings, text boxes, images and tables. Your actions don't change. Choose File › Cancel to leave without keeping the reset, or Save to keep the empty map.",
            note: "Ctrl+Z brings the layout back.",
            action: "Reset Layout",
            onAccept: function() { _dmView.resetLayout() }
        })
    }

    // Help (F1): the one Help window on the Device Mapping Editor chapter (01 S128).
    function openGuide() {
        Helpers.createComponent("DialogHelp.qml", { chapter: "device-mapping-editor" })
    }

    function carryCopy(card) {
        Qt.callLater(function() {
            var e = card ? card.editorItem : null
            if (!e)
                return
            if (keptCopy.length) {
                e.copiedNodes = keptCopy
                e.clipSerial = keptCopySerial
            }
            // Both, whichever changes last: the copy and the clipboard
            // count it was made at (a stale count pasted the clipboard's
            // picture instead of the copy on the next device).
            function keep() {
                _editorWin.keptCopy = e.copiedNodes || []
                _editorWin.keptCopySerial = e.clipSerial
            }
            e.copiedNodesChanged.connect(keep)
            e.clipSerialChanged.connect(keep)
        })
    }

    // Edit > Cut / Copy / Paste / Duplicate / Delete / Select All and their
    // keys (07 S136 S137): through rig_commands.js, as the right-click rows,
    // so Repeat sees menus and keys. The Chips pool and the selection follow
    // from the editor's nodesChanged / historyChanged (deferHistory), for
    // every way in (menus, keys, right-click).
    function runEdit(id) {
        var e = _ed()
        if (!editing || !e)
            return
        if (id === "edit.delete") {
            _dmCommands.deleteOrBreak()
            return
        }
        if (RigCommands.enabled(e, id)) {
            statusActed(true)
            RigCommands.run(e, id)
        }
    }
}
