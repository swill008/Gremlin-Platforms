// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's view and options: the window's look saved per device, the
// edit's view, the grid and the options applied to the map.
// Part of DialogDeviceMappingEditor.qml (_dmView); names it uses are the editor's.

import QtQuick
import Gremlin.Style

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
            linkSize: linkSize,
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

    function applyViewToFace() {
        if (!faceLive)
            return
        var f = _cardLoader.item
        if (!f || !f.zoomFit)
            return
        var z = (viewPctSave || 1) * f.zoomFit
        f.zoom = Math.max(f.zoomMin, Math.min(f.zoomMax, z))
        f.panX = viewPanX
        f.panY = viewPanY
        if (f.clampPan)
            f.clampPan()
    }

    function applyUi(ui) {
        if (!ui)
            return
        if (ui.gridOn === true || ui.gridOn === false)
            gridOn = ui.gridOn
        if (ui.snapOn === true || ui.snapOn === false)
            snapOn = ui.snapOn
        if (ui.snapEntOn === true || ui.snapEntOn === false)
            snapEntOn = ui.snapEntOn
        if (ui.linkSize === true || ui.linkSize === false)
            linkSize = ui.linkSize
        if (ui.gridSize >= 1)
            gridSize = ui.gridSize
        if (ui.viewPct > 0)
            viewPctSave = ui.viewPct
        if (ui.panX === ui.panX)
            viewPanX = ui.panX
        if (ui.panY === ui.panY)
            viewPanY = ui.panY
        guidesX = Array.isArray(ui.guidesX) ? ui.guidesX : []
        guidesY = Array.isArray(ui.guidesY) ? ui.guidesY : []
        if (ui.guidesOn === true || ui.guidesOn === false)
            guidesOn = ui.guidesOn
        var a = ui.printArea
        printArea = (a && a.fw > 0 && a.fh > 0) ? { fx: +a.fx, fy: +a.fy, fw: +a.fw, fh: +a.fh } : null
        var p = ui.print || {}
        printSetup = {
            paper: (p.paper === "fit" || paperInches[p.paper]) ? p.paper : "fit",
            landscape: p.landscape === true,
            margin: marginInches[p.margin] !== undefined ? p.margin : "quarter",
            scale: (p.scale >= 10 && p.scale <= 800) ? Math.round(p.scale) : 100,
            light: p.light === true,
            // Include background (07 S123): on unless turned off.
            includeBg: p.includeBg !== false
        }
    }

    function editUiChanged() {
        return editing && _editUi !== null
            && JSON.stringify(editUiNow()) !== JSON.stringify(_editUi)
    }

    function persistUi() {
        // No device: nothing to keep them in (they used to go to a built-in
        // default device's file).
        if (!targetName.length)
            return
        var text = _hw.load(targetName)
        var doc = parseDoc(text)
        // No module file: zoom, grid, guides and the print area don't make
        // one (it showed up as an empty input module, or, in Edit, a file
        // with the old map). They wait here; Save writes them (07 S29, S96).
        if (!doc)
            return
        var ui = uiBag()
        if (editing) {
            // In Edit the print area, print setup and guides wait for Save.
            var kept = doc.ui || {}
            for (var i = 0; i < editUiKeys.length; i++) {
                var key = editUiKeys[i]
                if (kept[key] === undefined)
                    delete ui[key]
                else
                    ui[key] = kept[key]
            }
        }
        _hw.saveUi(targetName, JSON.stringify({ ui: ui }))
    }

    function applyGridToEditor() {
        if (!faceLive)
            return
        var e = _cardLoader.item ? _cardLoader.item.editorItem : null
        if (!e)
            return
        e.gridOn = gridOn
        e.snapOn = snapOn
        e.snapEntOn = snapEntOn
        e.linkSize = linkSize
        e.gridSize = gridSize
        e.rulerGuidesX = guidesX.slice()
        e.rulerGuidesY = guidesY.slice()
        e.guidesOn = guidesOn
        e.printArea = printArea
        e.printAspect = _dmExport.printAspect()
        applyOptionsToEditor()
        if (e.repaint)
            e.repaint()
        applyViewToFace()
        _dmPlanes.applyPlaneViewToEditor()
    }

    function setGridPref(key, val) {
        if (key === "gridOn") gridOn = val
        else if (key === "snapOn") snapOn = val
        else if (key === "snapEntOn") snapEntOn = val
        else if (key === "linkSize") linkSize = val
        else if (key === "gridSize") gridSize = val
        applyGridToEditor()
        persistUi()
    }

    function zoomToPage() {
        var e = _ed()
        var f = e ? e.face : null
        if (!f || !f.zoomToPage)
            return
        f.zoomToPage()
        _dmView.captureView()
        _dmView.persistUi()
    }

    function zoomToSelection() {
        var e = _ed()
        if (e && e.zoomToSelection()) {
            _dmView.captureView()
            _dmView.persistUi()
        }
    }

    function saveStyleAs(name) {
        var clean = String(name || "").trim()
        if (!clean.length)
            return
        var ok = _opts.saveStyle(clean, _styleKind, _styleFields)
        say(ok ? "Saved style " + clean + "." : (backend ? backend.lastWriteFailure() : "The style couldn't be written, so it wasn't saved. Your changes are still open here."), !ok)
    }
}
