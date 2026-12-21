// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's opening, switching and leaving: loading a device's map,
// the unsaved-changes check, discarding an edit, the blank map, and the switch to another
// device.
// Part of DialogDeviceMappingEditor.qml (_dmOpen); names it uses are the editor's.

import QtQuick

QtObject {
    // followChange: the file changed elsewhere and the map follows it (not
    // an opening: a kept edit folder is left alone, it may be another
    // window's).
    function loadLive(followChange) {
        _hw.responseBegin("map.load_live")
        try {
            return _loadLiveSteps(followChange)
        } finally {
            _hw.responseEnd("map.load_live")
            if (_canPaint) {
                _hw.responseMark("window.first_paint")
                _paintFrames = 2
                _editorWin.update()
            } else {
                _dropPaintMark()
            }
        }
    }

    function _loadLiveSteps(followChange) {
        if (_hw.setDeviceGuid)
            _hw.setDeviceGuid(targetGuid)
        // An edit that never finished (the program closed mid-edit, 07 S36):
        // its temporary folder is dropped, or a Save cut short is put back.
        // Kept while unsaved edits wait to be offered: Restore and Not now
        // keep its pictures, Discard drops them (_dmRecovery.putSavedMapBack).
        if (!followChange && !editing && targetName.length)
            _hw.recoverEdit(targetName)
        _fileParts = filePartsNow()
        var text = _hw.load(targetName)
        // A damaged module file is said in this window, not only in a box behind it (35).
        // Said once per file: a live reload doesn't repeat it.
        var damaged = String(_hw.moduleDamage(targetName) || "")
        var damageLine = damaged.length ? targetName + "'s module file is damaged." : ""
        if (damageLine.length && damageLine !== _damageSaid)
            say(damageLine, true)
        _damageSaid = damageLine
        _hw.responseBegin("map.parse")
        var doc = parseDoc(text)
        _hw.responseEnd("map.parse")
        if (!doc || !doc.nodes) {
            return false
        }
        // Both planes are nodes (07 S111).
        liveNodes = JSON.parse(JSON.stringify(doc.nodes))
        _hw.responseBegin("map.hydrate")
        hydrateOverlays(liveNodes)
        notePhoto(liveNodes)
        _hw.responseEnd("map.hydrate")
        _hw.responseBegin("map.apply_ui")
        if (doc.ui)
            _dmView.applyUi(doc.ui)
        _dmView.applyGridToEditor()
        _dmView.applyViewToFace()
        _hw.responseEnd("map.apply_ui")
        return true
    }

    function editorNodesNow() {
        var ed = _cardLoader.item ? _cardLoader.item.editorItem : null
        if (ed && ed.nodes && ed.nodes.length)
            return ed.nodes
        return workNodes
    }

    function isDirty() {
        if (!editing)
            return false
        // The print area, print setup or guides changed in this edit.
        if (_dmView.editUiChanged())
            return true
        // Both planes are nodes: a background change (a picture added,
        // replaced, moved or cleared) shows here too (07 S30). A new
        // picture always has a name of its own (07 S107).
        try {
            var now = JSON.stringify(editorNodesNow())
            var base = editBase !== null ? editBase : JSON.stringify(liveNodes)
            return now !== base
        } catch (e) {
            return true
        }
    }

    function discardEdit() {
        if (editing) {
            _dmEdit.endEditUnsaved()
            // So do the print area, print setup and guides (07 Q1).
            _dmView.restoreEditUi()
        }
        _editUi = null
        editBase = null
        _baseWanted = false
        editing = false
        workNodes = []
        selectedId = ""
        notePhoto(liveNodes)
        // The discarded edits leave no undo steps behind: start the history
        // again from the live map once it is back on screen.
        Qt.callLater(function() {
            var e = _ed()
            if (e)
                e.seedHist()
        })
    }

    function requestLeaveForAppQuit() {
        show()
        raise()
        requestActivate()
        if (_allowClose || !editing || !isDirty()) {
            if (!_allowClose)
                _dmEdit.endEditUnsaved()
            _allowClose = true
            close()
            Qt.quit()
            return
        }
        askLeave("appquit")
    }

    function finishLeave() {
        if (leaveKind === "close") {
            _dmPictures.dropUnusedPictures()
            editing = false
            _allowClose = true
            close()
        } else if (leaveKind === "switch") {
            finishSwitch(pendingDevice)
        } else if (leaveKind === "blank") {
            clearToBlank()
        } else if (leaveKind === "cancel") {
            // Saved: leave Edit (the saved map is what shows).
            discardEdit()
        } else if (leaveKind === "appquit") {
            _dmPictures.dropUnusedPictures()
            _allowClose = true
            close()
            Qt.quit()
        }
    }

    function currentNode() {
        var ed = _cardLoader.item ? _cardLoader.item.editorItem : null
        if (ed && ed.selectedId) {
            return ed.nodeAt(ed.selectedId)
        }
        return null
    }

    function applySelected() {
        var n = currentNode()
        selectedId = n ? n.id : ""
    }

    // No map: an empty background, never another device's pictures (07 S11).
    function showBlank() {
        liveNodes = []
        workNodes = []
        photoOverride = ""
    }

    function clearToBlank() {
        _hw.responseBegin("window.map_editor_blank")
        try {
            _clearToBlankSteps()
        } finally {
            _hw.responseEnd("window.map_editor_blank")
        }
    }

    function _clearToBlankSteps() {
        _dmRecovery.dropRecoveryOffer()
        discardEdit()
        faceLive = false
        _hw.responseBegin("card.swap")
        targetName = ""
        _hw.responseEnd("card.swap")
        loadedDevice = ""
        pendingDevice = ""
        showBlank()
    }

    function openBlank() {
        // On the device it was last on (a device that is gone: empty, as before).
        var last = rememberedDevice()
        if (last) {
            openForDevice(last.name, last.guid)
            return
        }
        if (editing && isDirty()) {
            pendingDevice = ""
            show()
            raise()
            requestActivate()
            askLeave("blank")
            return
        }
        clearToBlank()
        show()
        raise()
        requestActivate()
    }

    function finishSwitch(next) {
        _hw.responseBegin("window.map_editor_switch")
        try {
            _finishSwitchSteps(next)
        } finally {
            _hw.responseEnd("window.map_editor_switch")
        }
    }

    function _finishSwitchSteps(next) {
        var name = String(next || "")
        if (!name.length) {
            pendingDevice = ""
            return
        }
        _dmRecovery.dropRecoveryOffer()
        discardEdit()
        _hw.responseBegin("card.swap")
        // One card for the new device (cardKey follows both): with the name changed
        // first, a card for the new name and the old device was made and thrown away.
        targetName = ""
        targetGuid = pendingGuid
        targetName = name
        _hw.responseEnd("card.swap")
        loadedDevice = name
        rememberDevice(name, pendingGuid)
        // This device's own map only; never the previous device's (07 S11).
        if (!loadLive())
            showBlank()
        pendingDevice = ""
        Qt.callLater(_dmRecovery.offerRecovery)
    }

    // The device this window is on is kept, for the next time it opens (07 S2,
    // gripe 74).
    function rememberDevice(name, guid) {
        _opts.setLastDevice(String(name || ""), String(guid || ""))
    }

    // The device kept as the last one, as the device list has it now: {name,
    // guid}; null when none was kept or it is not there any more.
    function rememberedDevice() {
        var last = _opts.lastDevice() || {}
        var name = String(last.name || "")
        var guid = String(last.guid || "")
        if (!name.length)
            return null
        var rows = _devices.listRows() || []
        for (var i = 0; i < rows.length; i++) {
            var same = guid.length ? sameGuid(rows[i].guid, guid) : String(rows[i].name || "") === name
            if (same)
                return { name: String(rows[i].name || ""), guid: String(rows[i].guid || "") }
        }
        return null
    }

    function openForDevice(name, guid) {
        var next = String(name || "")
        pendingGuid = String(guid || "")
        if (!next.length)
            return
        if (next === loadedDevice && sameGuid(pendingGuid, targetGuid) && faceLive) {
            show()
            raise()
            requestActivate()
            return
        }
        if (editing && isDirty()) {
            pendingDevice = next
            show()
            raise()
            requestActivate()
            askLeave("switch")
            return
        }
        finishSwitch(next)
        show()
        raise()
        requestActivate()
    }
}
