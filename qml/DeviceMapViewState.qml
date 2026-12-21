// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's view and options: the window's look saved per device, the
// edit's view, the grid and the options applied to the map.
// Part of DialogDeviceMappingEditor.qml (_dmView); names it uses are the editor's.

import QtQuick
import Gremlin.Backend
import Gremlin.Device
import Gremlin.Style
import Gremlin.Menus
import Gremlin.UI

QtObject {
    function resetLayout() {
        var e = _ed()
        if (e)
            e.pushHist()
        workNodes = []
        if (e)
            e.clearLayout()
        selectedId = ""
        Qt.callLater(_dmPool.refreshReservoir)
    }

    // View > Reset View and Ctrl+0.
    function resetViewNow() {
        var f = _cardLoader.item
        if (f && f.resetView)
            f.resetView()
        captureView()
        persistUi()
    }

    function captureView() {
        var f = _cardLoader.item
        if (!f)
            return
        viewPctSave = f.viewPct || 1
        viewPanX = f.panX || 0
        viewPanY = f.panY || 0
    }

    function uiBag() {
        captureView()
        return {
            gridOn: gridOn,
            snapOn: snapOn,
            snapEntOn: snapEntOn,
            gridSize: gridSize,
            viewPct: viewPctSave,
            panX: viewPanX,
            panY: viewPanY,
            guidesX: guidesX,
            guidesY: guidesY,
            guidesOn: guidesOn,
            printArea: printArea,
            print: printSetup
        }
    }

    // Editor settings from Options (Edit → Device Map Options…).
    function applyOptionsToEditor() {
        var e = _cardLoader.item ? _cardLoader.item.editorItem : null
        if (!e)
            return
        var o = _opts.values
        if (o["undo-steps"] > 0)
            e.histCap = o["undo-steps"]
        var ink = String(o["print-area-color"] || "")
        e.printAreaColor = /^#[0-9A-Fa-f]{6}$/.test(ink) ? ink : String(Style.dangerBright)
        if (o["rotate-snap"] > 0)
            e.rotateSnap = o["rotate-snap"]
        e.savedStyles = _opts.styles
        e.poolHit = function(wx, wy) {
            if (!_poolFloat.visible)
                return false
            var p = _poolFloat.mapFromItem(null, wx, wy)
            return p.x >= 0 && p.y >= 0 && p.x <= _poolFloat.width && p.y <= _poolFloat.height
        }
        var f = e.face
        if (f && o["zoom-speed"] > 0)
            f.zoomSpeed = o["zoom-speed"]
        if (f)
            f.rulersOn = o["rulers"] === true
        e.findOn = o["press-to-find"] !== false
        e.findAxes = o["find-axes"] === true
        _dmPlanes.applyPlaneViewToEditor()
        _dmCommands.applyFavouritesToEditor()
        _dmScene.giveLookMaker(e)
        refreshActionLabels()
    }

    function labelsFor(mode) {
        var o = _opts.values
        return _hw.actionLabels(targetGuid, mode, o["description-first"] !== false, o["several-actions"] === "All")
    }

    function refreshActionLabels() {
        var e = _ed()
        if (!e)
            return
        var o = _opts.values
        e.chipTextMode = String(o["chip-text"] || "Name")
        e.unboundText = String(o["unbound"] || "Name")
        e.actionLabels = (e.chipTextMode === "Name" || !targetGuid.length) ? ({}) : labelsFor(labelModeNow)
        e.bump()
    }

    function editUiNow() {
        return {
            printArea: printArea,
            print: printSetup,
            guidesX: guidesX.slice(),
            guidesY: guidesY.slice()
        }
    }

    function noteEditUiBase() {
        _editUi = JSON.parse(JSON.stringify(editUiNow()))
    }

    // Cancel: the print area, print setup and guides go back to how the
    // edit found them.
    function restoreEditUi() {
        if (!_editUi)
            return
        var b = _editUi
        _editUi = null
        printArea = b.printArea ? { fx: +b.printArea.fx, fy: +b.printArea.fy,
                                    fw: +b.printArea.fw, fh: +b.printArea.fh } : null
        printSetup = b.print
        guidesX = (b.guidesX || []).slice()
        guidesY = (b.guidesY || []).slice()
        applyGridToEditor()
    }
}
