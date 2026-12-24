// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// A file or folder chooser that opens in the last folder used for its kind
// of file and remembers the chosen folder (01 S143, D-01-SHARED-PIECES).
//
//   FilePicker {
//       id: _pick
//       kind: "device"        // see ui folder_memory.rs KINDS
//       mode: "open"               // "open" | "openMany" | "save" | "folder"
//       title: "Open Device Pack"
//       nameFilters: ["Device packs (*.zip)"]
//       folder: _hw.exportFolderUrl()   // used when nothing is remembered
//       onPicked: (selected) => ...
//   }
//   _pick.open()
//
// "openMany" lets the user choose several files (Import Flow…, 16 S185): it ends with
// pickedMany(urls) (the list of URLs, in the order the dialog gave them) instead of picked.

import QtCore
import QtQuick
import QtQuick.Dialogs

import Gremlin.UI

import "helpers.js" as Helpers

Item {
    id: _root

    // Which memory slot: device, picture, profile, script, export,
    // module-file, log, diagnostics, template, flow, other.
    property string kind: "other"
    property string mode: "open"
    property string title: ""
    property var nameFilters: []
    property string defaultSuffix: ""
    property string acceptLabel: ""
    // Save: the suggested file (its name is kept, in the remembered folder).
    property url currentFile
    // The folder to open in when none is remembered for this kind.
    property url folder
    // The folder to open in whatever is remembered (Link…, 05 S184).
    property string startIn: ""
    // The last pick (file, or folder in "folder" mode).
    readonly property url selected: _root._selected
    property url _selected

    signal picked(url selected)
    // "openMany": every file chosen.
    signal pickedMany(var urls)
    signal cancelled()

    width: 0
    height: 0
    visible: false

    // The folder the dialog opens in: remembered, else the given one, else
    // the suggested file's folder.
    function startFolder() {
        if (startIn)
            return startIn
        var remembered = _memory.lastFolder(kind)
        if (remembered)
            return remembered
        var given = String(folder)
        if (given)
            return given
        var file = String(currentFile)
        var cut = file.lastIndexOf("/")
        return cut > 0 ? file.substring(0, cut) : ""
    }

    function dialog() {
        return mode === "folder" ? _folderDialog : _fileDialog
    }

    // Sets the dialog up without showing it.
    function prepare() {
        var start = startFolder()
        if (mode === "folder") {
            if (start)
                _folderDialog.currentFolder = start
            return _folderDialog
        }
        _fileDialog.fileMode = mode === "save" ? FileDialog.SaveFile
            : mode === "openMany" ? FileDialog.OpenFiles : FileDialog.OpenFile
        if (start)
            _fileDialog.currentFolder = start
        var file = String(currentFile)
        if (mode === "save" && file) {
            var name = file.substring(file.lastIndexOf("/") + 1)
            // With nothing remembered or given, suggest the name in the
            // user's Documents folder rather than dropping it.
            var base = start ? String(start)
                : String(StandardPaths.writableLocation(StandardPaths.DocumentsLocation))
            if (base && name)
                _fileDialog.selectedFile = base + "/" + name
        }
        return _fileDialog
    }

    function open() {
        prepare().open()
    }

    // A picked URL as the local path text (the shared converter: %20, %25
    // and the like come back as the characters they stand for).
    function localPath(url) {
        return _memory.toLocalPath(String(url))
    }

    // The files an "openMany" dialog chose, as URLs; their folder is remembered once.
    function _acceptMany(urls) {
        if (!urls || !urls.length)
            return
        _memory.remember(kind, urls[0])
        _selected = urls[0]
        pickedMany(urls)
    }

    function _accept(url) {
        if (!url)
            return
        _memory.remember(kind, url)
        _selected = url
        picked(url)
    }

    readonly property FolderMemory _memory: ModelFactory.create("FolderMemory", _root)

    FileDialog {
        id: _fileDialog
        objectName: "filePickerFileDialog"
        title: _root.title
        nameFilters: _root.nameFilters
        defaultSuffix: _root.defaultSuffix
        acceptLabel: _root.acceptLabel
        onAccepted: {
            if (_root.mode === "openMany") {
                var urls = []
                for (var i = 0; i < _fileDialog.selectedFiles.length; i++)
                    urls.push(_fileDialog.selectedFiles[i])
                _root._acceptMany(urls)
            } else {
                _root._accept(Helpers.fileDialogUrl(_fileDialog))
            }
        }
        onRejected: _root.cancelled()
    }

    FolderDialog {
        id: _folderDialog
        objectName: "filePickerFolderDialog"
        title: _root.title
        acceptLabel: _root.acceptLabel
        // The chosen folder; the shown one if the dialog gave none.
        onAccepted: _root._accept(String(selectedFolder) || String(currentFolder))
        onRejected: _root.cancelled()
    }
}
