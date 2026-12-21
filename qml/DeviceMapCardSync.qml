// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's link with its map card: deferred refreshes after the card
// changes, its edit steps and guides, and Fit to Photo Frame.
// Part of DialogDeviceMappingEditor.qml (_dmSync); names it uses are the editor's.

import QtQuick
import Gremlin.Backend
import Gremlin.Device
import Gremlin.Style
import Gremlin.Menus
import Gremlin.UI

QtObject {
    function guidesFromEditor() {
        var e = _ed()
        if (!e)
            return
        guidesX = e.rulerGuidesX.slice()
        guidesY = e.rulerGuidesY.slice()
        persistUi()
        noteEditStep()
    }

    // A print area or guide change in Edit is an undo step (07 Q3); Undo
    // itself adds none (the editor is restoring then).
    function noteEditStep() {
        var e = _ed()
        if (editing && e && e.pushHist)
            e.pushHist()
    }

    function deferSelected() {
        Qt.callLater(applySelected)
    }

    function deferReservoir() {
        Qt.callLater(_dmPool.refreshReservoir)
    }

    function deferFace() {
        Qt.callLater(function() {
            applyGridToEditor()
            _dmPool.refreshReservoir()
        })
    }

    function deferHistory() {
        Qt.callLater(function() {
            applySelected()
            _dmPool.refreshReservoir()
            if (editing)
                notePhoto(editorNodesNow())
        })
    }

    function fitToPhotoFrame() {
        if (fittedThisEdit)
            return
        var e = _ed()
        _dmScene.sceneShiftList(editing ? workNodes : liveNodes)
        fittedThisEdit = true
        // An undo step for the moved nodes (bump repaints too).
        if (editing && e && e.bump) {
            e.bump()
            fitHistAt = e.histAt
            say("Fitted to the image frame. Undo puts it back.")
        } else if (e && e.repaint) {
            e.repaint()
        }
    }

    function noteHistoryForFit() {
        var e = _ed()
        if (fittedThisEdit && fitHistAt >= 0 && e && e.histAt < fitHistAt) {
            fittedThisEdit = false
            fitHistAt = -1
        }
    }
}
