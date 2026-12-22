// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's own calls: the control API's action list (act and its
// registration), the handlers the menu items share with those actions, the Help guide, the
// kept copy, Edit's commands and the sizes of the device-map copies (01 S216).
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

    // 01 S216: each copy of the device-map data the editor holds now, with its size in
    // characters (a list as its JSON text), for the Trace tab's Memory › Windows lines. Read
    // only when the window walk asks (DialogDeviceMappingEditor.qml gremlinMemoryCopies).
    function memoryCopies() {
        var e = _editorWin._ed()
        var copies = [
            ["live nodes", _editorWin.liveNodes],
            ["edit nodes", _editorWin.workNodes],
            ["editor nodes", e ? e.nodes : null],
            ["undo history", e ? e.hist : null],
            ["edit start", _editorWin.editBase],
            ["file parts", _editorWin._fileParts],
            ["kept copy", _editorWin.keptCopy],
            ["editor copy", e ? e.copiedNodes : null],
            ["recovery copy", _editorWin._lastRecovery],
            ["recovery waiting", _editorWin._pendingRecovery]
        ]
        var out = []
        for (var i = 0; i < copies.length; i++) {
            var chars = _charsOf(copies[i][1])
            if (chars > 0)
                out.push({ name: copies[i][0], chars: chars })
        }
        return out
    }

    function _charsOf(value) {
        if (value === undefined || value === null)
            return 0
        if (typeof value === "string")
            return value.length
        try {
            var text = JSON.stringify(value)
            return text ? text.length : 0
        } catch (err) {
            return 0
        }
    }
}
