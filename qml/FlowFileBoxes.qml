// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Windows file boxes of the flow files (16 S184-S187), shared by the Binding Flow Editor and
// the Action Library window: the Open box (several `.gflow` files at once), the Save box
// (`<name>.gflow`, starting in the last folder used, the one remembered folder "flow" of both
// windows, C-Q6 a) and the one message of refused files (S186, S187). The windows differ only in
// their `backend`: an object with importFlows(json), exportFlow(key, path) and exportName(key),
// which answer as ui/action_library_files.rs does (the editor's FlowEditor, or the Library
// window's model). The shared piece is owned by group C; B's window places it.
//
//   FlowFileBoxes { id: _files; backend: _editor; onImported: (result) => ... }
//   _files.importPick()          // Import Flow…
//   _files.importFiles(urls)     // files dropped from Explorer (GflowDrop)
//   _files.importPaths(paths)    // local paths: the control API's path argument
//   _files.exportPick(key)       // Export Flow…
//   _files.exportTo(key, path)   // the control API's path argument

import QtQuick

import Gremlin.Menus

Item {
    id: _root
    width: 0
    height: 0
    visible: false

    // importFlows(json), exportFlow(key, path), exportName(key).
    property var backend: null
    // The key of the item the Save box is exporting.
    property string _exportKey: ""

    // Import finished (box, drop or API): the answer {added: [{key, name}], refused, message}.
    // Its message, when there is one, has been shown.
    signal imported(var result)
    // Export wrote this local path.
    signal exported(string path)

    function _json(text) {
        try {
            return JSON.parse(String(text || "")) || {}
        } catch (e) {
            return {}
        }
    }

    // Import Flow… (16 S185): the Open box.
    function importPick() {
        _open.open()
    }

    // Files dropped or chosen, as URLs.
    function importFiles(urls) {
        var paths = []
        for (var i = 0; i < urls.length; i++)
            paths.push(_open.localPath(urls[i]))
        return importPaths(paths)
    }

    // Local paths: one call to the store, so one message for every refused file (S186). The
    // answer is the backend's; a message, when there is one, opens (S186; detail 3.8 e).
    function importPaths(paths) {
        if (!backend)
            return { added: [], refused: [], message: "" }
        var r = _json(backend.importFlows(JSON.stringify(paths)))
        if (r.refused && !Array.isArray(r.refused)) {
            // {refused: sentence}: the store isn't there.
            r = { added: [], refused: [String(r.refused)], message: String(r.refused) }
        }
        if (String(r.message || "").length)
            _message.inform("Import Flow", String(r.message))
        imported(r)
        return r
    }

    // Export Flow… (16 S184): the Save box, `<name>.gflow` in the last folder used.
    function exportPick(key) {
        _exportKey = String(key)
        _save.currentFile = String(backend ? backend.exportName(_exportKey) : "")
        _save.open()
    }

    // The item written to a local path (the API's path argument; the Save box's pick). Answers
    // {path} or {refused: sentence}.
    function exportTo(key, path) {
        var r = _json(backend ? backend.exportFlow(String(key), String(path)) : "")
        if (r.path !== undefined)
            exported(String(r.path))
        return r
    }

    FilePicker {
        id: _open
        objectName: "flowImportPicker"
        kind: "flow"
        mode: "openMany"
        title: "Import Flow"
        nameFilters: ["Flow files (*.gflow)"]
        onPickedMany: (urls) => _root.importFiles(urls)
    }

    FilePicker {
        id: _save
        objectName: "flowExportPicker"
        kind: "flow"
        mode: "save"
        title: "Export Flow"
        defaultSuffix: "gflow"
        nameFilters: ["Flow files (*.gflow)"]
        onPicked: (selectedFile) => {
            var r = _root.exportTo(_root._exportKey, _open.localPath(selectedFile))
            if (r.refused !== undefined)
                _message.inform("Export Flow", String(r.refused))
        }
    }

    // The one message: the refused files, each with its reason (S186, S187); message.ok.
    DismissibleDialog {
        id: _message
        objectName: "flowFilesMessage"
    }
}
