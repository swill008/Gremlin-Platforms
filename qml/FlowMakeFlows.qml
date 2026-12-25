// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Binding Flow Editor's part of making flows (16 S177-S187, S205): the Save as Flow box, the
// question a name Mine holds asks (S183), and the file boxes of Import Flow… and Export Flow…
// (`files`, a FlowFileBoxes the panel's GflowDrop and the Library window use too). It changes
// nothing in the profile (S179): the editor cuts the selected boxes and the store keeps them.
//
// Group C-UI's; the window places it as `FlowMakeFlows { id: _makeFlows; editor: _editor }` and
// declares flow_make_actions.js, whose ids call saveAsFlow(), saveNow(args) and the file
// boxes. Every sentence is the editor's (Rust); this file only lays them out.

import QtQuick

import Gremlin.Menus

Item {
    id: _root
    width: 0
    height: 0
    visible: false

    // The window's FlowEditor.
    property var editor: null
    readonly property alias files: _files
    readonly property alias box: _box
    readonly property var _window: Window.window

    // What was typed when the name question came, to show the box again on Cancel (C-Q7 a).
    property var _pending: null

    function _json(text) {
        try {
            return JSON.parse(String(text || "")) || {}
        } catch (e) {
            return {}
        }
    }

    // Save as Flow… (File, the chart's menu, the Mine heading's menu, a drop of the selected
    // boxes on Mine): opens the box with Name already the first box's name (C-Q3 a). "" when it
    // opened, else the reason it can't (S177).
    function saveAsFlow() {
        var why = String(editor.saveFlowReason || "")
        if (why.length)
            return why
        _box.show(editor.saveFlowForm())
        return ""
    }

    // Saves now, with no box (the API's name argument; the box's Save): {saved, name},
    // {asked}, or {refused}. A taken name opens the question (S183).
    function saveNow(args) {
        var a = {
            name: String(args.name === undefined ? "" : args.name),
            description: String(args.description === undefined ? "" : args.description),
            level: String(args.level === undefined ? "" : args.level),
            clash: String(args.clash === undefined ? "ask" : args.clash)
        }
        var r = _json(editor.saveFlow(a.name, a.description, a.level, a.clash))
        if (r.saved !== undefined) {
            _select(r.saved)
        } else if (r.asked !== undefined) {
            _pending = a
            _clash.choose(String(r.asked), "This can't be undone.", "Replace", "Keep Both")
        }
        return r
    }

    // The new row selected, in the panel too (S178). B's panel gives selectKey(key).
    function _select(key) {
        var panel = _window ? _window.libraryPanel : null
        if (panel && typeof panel.selectKey === "function")
            panel.selectKey(String(key))
    }

    // The key of a flow row named by its shown name or its key (13 S124; several rows of one
    // name: bad_args, S210); a Plain action is no flow (B16). The panel's allRows() are the
    // editor's own rows (library_json), which name their kind ("flow" or "plain").
    function keyOf(item) {
        var panel = _window ? _window.libraryPanel : null
        var rows = panel && typeof panel.allRows === "function" ? panel.allRows() : []
        var hit = Commands.matchRow(rows, String(item), function(r) { return String(r.name) },
                                    function(r) { return String(r.key) })
        if (hit.kind !== "flow")
            throw Commands.fail("bad_args", "Only a flow can be exported.")
        return String(hit.key)
    }

    // Import Flow… selects the first flow it added (S185), in the panel too.
    function _imported(result) {
        var added = result.added || []
        if (added.length)
            _select(added[0].key)
    }

    FlowSaveAsFlow {
        id: _box
        onSaved: (name, description, level) => {
            var r = _root.saveNow({ name: name, description: description, level: level })
            // The name question comes after the box has closed; Cancel there shows it again.
            if (r.refused !== undefined)
                _say.inform("Save as Flow", String(r.refused))
        }
    }

    FlowFileBoxes {
        id: _files
        backend: _root.editor
        onImported: (result) => _root._imported(result)
    }

    // 16 S183: "A flow called <name> is already in Mine." with Replace, Keep Both and Cancel
    // (message.yes, message.discard, message.cancel). Cancel is back to the box (C-Q7 a).
    DismissibleDialog {
        id: _clash
        objectName: "flowNameQuestion"
        onConfirmed: _root._again("replace")
        onDiscarded: _root._again("keepBoth")
        onCancelled: {
            var p = _root._pending
            _root._pending = null
            if (p)
                _box.show(_root.editor.saveFlowForm(), { name: p.name, description: p.description,
                                                         level: p.level === "" ? "advanced" : p.level })
        }
    }

    function _again(clash) {
        var p = _pending
        _pending = null
        if (!p)
            return
        p.clash = clash
        var r = saveNow(p)
        if (r.refused !== undefined)
            _say.inform("Save as Flow", String(r.refused))
    }

    DismissibleDialog {
        id: _say
        objectName: "flowSaveMessage"
    }
}
