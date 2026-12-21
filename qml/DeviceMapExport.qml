// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's print and export: the print setup's shape and size, the
// renderer jobs, the PNG / JPG / PDF export, the printer, Print & Export's previews
// and its window.
// Part of DialogDeviceMappingEditor.qml (_dmExport); names it uses are the editor's.

import QtQuick

QtObject {
    // The print area's shape on the chosen paper (width / height inside the
    // margins), or 0 for "fit" (any shape).
    function printAspect() {
        var p = paperInches[printSetup.paper]
        if (!p)
            return 0
        var m = 2 * (marginInches[printSetup.margin] || 0)
        var w = (printSetup.landscape ? p[1] : p[0]) - m
        var h = (printSetup.landscape ? p[0] : p[1]) - m
        return h > 0 ? w / h : 0
    }

    // A Print & Export setting changed: kept with the map; a new paper or
    // orientation reshapes the print area round its middle.
    function setPrint(key, value) {
        var next = {}
        for (var k in printSetup)
            next[k] = printSetup[k]
        next[key] = value
        printSetup = next
        var e = _ed()
        if (e) {
            e.printAspect = printAspect()
            if (key === "paper" || key === "landscape" || key === "margin")
                e.reshapePrintArea()
        }
        _dmView.persistUi()
    }

    // Export pixels for each editor pixel on screen: the scale over the
    // bottom background picture's own pixels (none: the page 1920 px wide,
    // 07 S83); the renderer works it out. The same export at any window size.
    function exportFactor() {
        var e = _ed()
        if (!e)
            return 1
        return _renderer.exportFactor(e, printSetup.scale)
    }

    // The export's size in pixels: the print area at the scale, no side
    // over 16384.
    function exportPixels() {
        var e = _ed()
        if (!e)
            return { w: 0, h: 0 }
        var r = e.printAreaRect()
        var f = exportFactor()
        f = Math.min(f, 16384 / Math.max(1, r.w, r.h))
        return { w: Math.max(1, Math.round(r.w * f)), h: Math.max(1, Math.round(r.h * f)) }
    }

    // A job for the renderer: the map as it is now (the whole page with
    // whole), at pixels (the export's size unless given), on Print &
    // Export's background; onPicture(grab result, or null) once drawn.
    function renderJob(onPicture, pixels, whole) {
        var e = _ed()
        if (!e)
            return null
        return {
            snap: _renderer.snapshot(e, whole === true),
            pixels: pixels || exportPixels(),
            light: printSetup.light === true,
            includeBg: printSetup.includeBg !== false,
            onPicture: onPicture
        }
    }

    // A PNG, JPG or PDF of the print area, written in the background
    // (07 S101); its result comes with _hw.areaSaved.
    function exportTo(url, format) {
        if (exportBusy)
            return
        var px = exportPixels()
        var setup = JSON.stringify(printSetup)
        var target = String(url)
        var job = renderJob(function(result) {
            _editorWin._exportDrawing = false
            if (!result) {
                console.warn("Device Mapping Editor export failed: " + target)
                exportFailed("The export failed because the map couldn't be drawn.")
                return
            }
            _editorWin._exportTarget = target
            if (!_hw.saveAreaAsync(result.image, px.w, px.h, target, format, setup))
                console.warn("Device Mapping Editor export not started (one is running): " + target)
        }, px)
        if (!job)
            return
        _exportDrawing = true
        _renderer.enqueue(job)
    }

    // An export failed (72): said in Print & Export while it is open (the
    // window the user is working in), else on the message line.
    function exportFailed(text) {
        if (_printWin.visible)
            _printWin.failure = text
        else
            say(text, true)
    }

    // Print: the print area, then Windows' printer dialog.
    function printNow() {
        var px = exportPixels()
        var setup = JSON.stringify(printSetup)
        var title = targetName.length ? targetName : "Device map"
        var job = renderJob(function(result) {
            if (result)
                _hw.printImage(result.image, px.w, px.h, title, setup)
        }, px)
        if (job)
            _renderer.enqueue(job)
    }

    // Print & Export's preview, at most maxW x maxH pixels; done(grab
    // result) once drawn. kind "page": the whole page (cut to the print
    // area as it moves); "area": the print area as the export draws it.
    function renderPreview(kind, maxW, maxH, done) {
        var e = _ed()
        if (!e)
            return
        var whole = kind === "page"
        var r = whole ? e.spaceRect() : exportPixels()
        var k = Math.min(maxW / Math.max(1, r.w), maxH / Math.max(1, r.h))
        if (!whole)
            k = Math.min(1, k)
        var size = { w: Math.max(1, Math.round(r.w * k)), h: Math.max(1, Math.round(r.h * k)) }
        var job = renderJob(done, size, whole)
        if (!job)
            return
        job.preview = kind
        _renderer.enqueue(job)
    }

    // A preview of this kind waiting to be drawn is no longer wanted.
    function dropPreview(kind) {
        _renderer.drop(kind)
    }

    function openPrintExport() {
        if (!_printWin.visible)
            _printAreaBefore = printAreaOn
        setPrintAreaShown(true)
        _printWin.show()
        _printWin.raise()
        _printWin.requestActivate()
    }

    // The file dialogs, for Print & Export's buttons.
    function openExportFile(kind) {
        if (kind === "pdf")
            _exportPdfDialog.open()
        else if (kind === "jpg")
            _exportJpgDialog.open()
        else
            _exportPngDialog.open()
    }
}
