// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Elite window: writing Elite's files (the plan, the host's answer, Undo) and the folder rows (open, Browse, revert).
// Part of Main.qml (_filesCode); names it uses are the window's, found through the window's context.
// Used by: CommandActions, FolderRows, HardwareLogic, Main, ReplyHandler, WindowActions.

import QtQuick

QtObject {
    // Hands a file request to the host (off the window thread); `then(reply)` runs when
    // plugin.filesDone answers it.
    function _filesRequest(id, then) {
        _filesCount += 1
        if (_filesEarly[id] !== undefined) {
            var json = _filesEarly[id]
            delete _filesEarly[id]
            _filesCount -= 1
            then(_j(json))
            return
        }
        _filesPending[id] = then
    }

    // Writes the files of a plan (backup, patch, read back: the host does it, off the window
    // thread) and says so; `then(ok)` runs once the host has answered. One at a time.
    function applyPlan(plan, doneText, then) {
        if (_filesBusy) {
            _error = qsTr("Gremlin is still changing Elite's files. Try again in a moment.")
            return
        }
        _filesRequest(plugin.applyFiles(JSON.stringify(plan)), function (res) {
            var ok = !(res.ok === false || res.error)
            if (!ok) {
                _error = (res.error && res.error.text) ? res.error.text : (res.error || qsTr("Gremlin could not change Elite's files."))
            } else {
                _lastUndo = "files"
                _filesUndo = true
                _note = doneText
            }
            if (then) then(ok)
        })
    }

    function undoFiles() {
        if (_filesBusy) return
        _error = ""
        _filesRequest(plugin.undoFiles(), function (res) {
            if (res.ok === false || res.error) {
                _error = (res.error && res.error.text) ? res.error.text : (res.error || res.text || qsTr("Gremlin could not undo that."))
                return
            }
            _filesUndo = false
            _lastUndo = ""
            _note = qsTr("Undone: Elite's files are as they were.")
            _lists = ({})
            ask("keybinds", {}, "keybinds")
            _reload.loadArea()
            _reload.refreshLinks()
        })
    }

    // Undo in the right-click menu takes back the last thing done.
    function undoLast() {
        if (_lastUndo === "files") undoFiles()
        else _cmdCode.undo()
    }

    function openFolder(path) {
        var r = _j(plugin.openPath(path))
        if (r.ok === false) _error = r.text || qsTr("Gremlin could not open that folder.")
    }

    function folderPath(field, fallback) {
        return field.text.trim() || fallback || ""
    }

    function folderOpenPath(game) {
        return game ? folderPath(_folders.gameField, _settings.detectedGame)
                    : folderPath(_folders.folderField, _settings.bindingsFolder || _settings.standardFolder)
    }

    // S54: Browse... opens the folder chooser at the folder in the box; the chosen folder fills the
    // box (Use This Folder applies it). A `path` fills the box without the chooser.
    function browseFolder(game, path) {
        var field = game ? _folders.gameField : _folders.folderField
        if (path !== undefined && String(path).length) {
            field.text = String(path)
            field.edited = true
            return
        }
        var start = String(field.text || (game ? _settings.gameFolder || _settings.detectedGame
                                               : _settings.bindingsFolder || _settings.standardFolder) || "")
        var pick = game ? _gamePick : _folderPick
        pick.startIn = start.length ? "file:///" + start.replace(/\\/g, "/") : ""
        pick.open()
    }

    function revertFolderFields() {
        _folders.folderField.edited = false
        _folders.gameField.edited = false
        _folders.folderField.text = _settings.bindingsFolder || ""
        _folders.gameField.text = _settings.gameFolder || ""
    }
}
