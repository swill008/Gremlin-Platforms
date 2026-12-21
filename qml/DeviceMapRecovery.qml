// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's unsaved-edit recovery: what it keeps while editing, the
// offer to put it back, and putting it back.
// Part of DialogDeviceMappingEditor.qml (_dmRecovery); names it uses are the editor's.

import QtQuick
import Gremlin.Backend
import Gremlin.Device
import Gremlin.Style
import Gremlin.Menus
import Gremlin.UI

QtObject {
    function recoveryPayload() {
        return JSON.stringify({
            nodes: editorNodesNow()
        })
    }

    // Writes a recovery copy when there are unsaved changes; with none left
    // (everything undone), removes it.
    function recoveryNow() {
        if (!editing || !targetName.length)
            return
        if (!isDirty()) {
            if (_lastRecovery.length) {
                _hw.clearRecovery(targetName)
                _lastRecovery = ""
            }
            return
        }
        var payload = recoveryPayload()
        if (payload === _lastRecovery)
            return
        if (_hw.saveRecovery(targetName, payload))
            _lastRecovery = payload
    }

    function clearRecovery() {
        _lastRecovery = ""
        if (targetName.length)
            _hw.clearRecovery(targetName)
    }

    function _offerRecoverySteps() {
        if (editing || !targetName.length)
            return false
        var text = _hw.loadRecovery(targetName)
        if (!text.length)
            return false
        var doc = null
        try { doc = JSON.parse(text) } catch (e) { doc = null }
        if (!doc || !doc.nodes)
            return false
        var same = false
        try {
            same = JSON.stringify(doc.nodes) === JSON.stringify(liveNodes)
        } catch (e2) {}
        if (same) {
            _hw.clearRecovery(targetName)
            return false
        }
        _pendingRecovery = doc
        var when = String(doc.savedAt || "").replace("T", " at ")
        _recoverGate.choose("Unsaved Edits Found",
                            "The Device Mapping Editor has edits to " + targetName + (when.length ? " from " + when : "")
                            + " that you never saved, probably because the program closed unexpectedly.\n\n"
                            + "Restore opens them for editing, and you save to keep them. Discard deletes them.",
                            "Restore", "Discard")
        _recoverGate.cancelText = "Not now"
        return true
    }

    // Not now: the copy and its pictures stay as they are, offered again the
    // next time this device's map opens.
    function putOffRecovery() {
        _pendingRecovery = null
    }

    function restoreRecovery() {
        var doc = _pendingRecovery
        _pendingRecovery = null
        // (Only ever this device's copy: another device showing puts the
        // offer off, dropRecoveryOffer. The copy is found by module file, so
        // a stick renamed since keeps its copy under the old name.)
        if (!doc || editing)
            return
        _dmEdit._startEdit()
        // This session carries on with the copy: Save or Cancel removes it.
        _lastRecovery = JSON.stringify(doc)
        // The restored work is unsaved: compared with the saved map.
        _baseWanted = false
        // Both planes come back (their pictures kept in the edit's
        // temporary folder, 07 S36).
        var nodes = JSON.parse(JSON.stringify(doc.nodes || []))
        hydrateOverlays(nodes)
        workNodes = nodes
        Qt.callLater(function() {
            var e = _ed()
            if (e && e.seedHist)
                e.seedHist()
            _dmPool.refreshReservoir()
        })
    }
}
