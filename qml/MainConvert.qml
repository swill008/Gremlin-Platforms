// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// ONE-TIME (OT-8): the main window's part for the update window (16 S277, S303-S305; 01 S263,
// S264): the program opens it at a start with old files (`ConvertGate`), a start in the tray or
// minimized waits until the main window is opened (S281), and a person's open of one old file
// (File > Load Profile, Import Device, Make Active) runs it for that file and goes on
// (S303) or says it once (S304). A profile the program opens by itself never comes here (S305).
// Part of Main.qml (_mainConvert); names it uses are the window's, found through the window's
// context. Main.qml forwards convertOne, sayOldLayout and loadProfileByPerson to these.

import QtQuick
import QtQuick.Window

import Gremlin.Backend
import "helpers.js" as Helpers

QtObject {
    id: _convert

    // The update window while it is open (one at a time), and whether the start waits for the
    // main window to be opened.
    property var _window: null
    // What to do when the open window closes, from every convertOne that asked while it was open.
    property var _thens: []
    property bool _waiting: false

    // The program's way to open the window: now, or when the main window is opened.
    readonly property ConvertGate _gate: ConvertGate {}

    readonly property Connections _fromProgram: Connections {
        target: _convert._gate
        function onOpenRequested(path) { _convert._open(path, null) }
        function onWaitRequested() {
            _convert._waiting = true
            _convert._openIfWaiting()
        }
    }

    // The main window shown and not minimized: the waiting window opens (01 S264).
    readonly property Connections _fromWindow: Connections {
        target: _root
        function onVisibilityChanged() { _convert._openIfWaiting() }
    }

    function _openIfWaiting() {
        if (!_waiting || !_root.visible)
            return
        if (_root.visibility === Window.Minimized || _root.visibility === Window.Hidden)
            return
        _waiting = false
        _open("", null)
    }

    // The window, for `path` (one file a person opened; "" for every old file) and what to
    // do when it closes: then(true) after a conversion that passed for every file, else
    // then(false).
    function _open(path, then) {
        if (_window) {
            // One window at a time: this caller is answered when it closes (it is modal, so only
            // the control API can get here).
            if (then)
                _thens.push(then)
            _window.raise()
            _window.requestActivate()
            return _window
        }
        _thens = then ? [then] : []
        var win = Helpers.createHere("ConvertFilesWindow.qml", { "onlyFile": path })
        if (!win)
            return null
        _window = win
        // No saved place (01 S265): centred on the main window.
        win.x = _root.x + Math.round((_root.width - win.width) / 2)
        // Centred on the main window's middle line, kept there and on the screen as the height
        // changes (the list, the progress and the report differ in height).
        win.centreY = _root.y + _root.height / 2
        win.finished.connect(function(ran, all) {
            var waiting = _convert._thens
            _convert._window = null
            _convert._thens = []
            for (var i = 0; i < waiting.length; ++i)
                waiting[i](all)
        })
        return win
    }

    // 16 S303: the window with that one file ("" from a page that can't name the file: every old
    // file); then(true) after a conversion that passed, then(false) after Not Now (S304).
    function convertOne(path, then) {
        return _open(path, then)
    }

    // 16 S304: the sentence once, over the window the person was working in, with Update Files….
    function sayOldLayout(path, host) {
        var parentWindow = host || _root
        var comp = Qt.createComponent("OldLayoutMessage.qml")
        if (comp.status !== Component.Ready) {
            console.log(comp.errorString())
            return null
        }
        var box = comp.createObject(parentWindow.contentItem, { "path": path })
        if (!box)
            return null
        box.updateFiles.connect(function() { _convert.convertOne(path, null) })
        box.closed.connect(function() { box.destroy() })
        box.open()
        return box
    }

    // File > Load Profile and a Search result in another profile (16 S303): an old file goes
    // through the window and then opens; any other opens as before. Not Now says it once.
    function loadByPerson(url) {
        // The picker hands over a file: address; the file is read by its local path.
        var path = String(backend.toLocalPath(url))
        if (!backend.isOldLayoutProfile(path)) {
            backend.loadProfile(url)
            return
        }
        convertOne(path, function(done) {
            if (done)
                backend.loadProfile(path)
            else
                _convert.sayOldLayout(path, _root)
        })
    }

    // The last profile didn't open at start: true when it is one in the old layout (waiting to be
    // converted, 16 Q69): no Forget It question, and it stays the last profile (01 S266).
    function lastProfileFailed(path, reason) {
        // By the file itself, so a change of the sentence can't bring Forget It back; the
        // sentence too, for a file that can't be read again.
        return !!backend.isOldLayoutProfile(path)
            || String(reason).indexOf("This file uses the old layout") >= 0
    }
}
