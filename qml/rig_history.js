// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The undo history and the pointer gesture that makes one step.
// Code-behind for VkbRigEditor.qml (imported without .pragma library): it
// uses the editor's ids, properties and functions directly, and each
// function here has a forwarder of the same name in the editor.

function beginGesture() {
    if (gestureActive)
        return
    // A waiting run of nudges keeps its own step, before the drag's.
    flushPendingStep()
    _gestureSnap = snapJson()
    gestureActive = true
}

// Ends the gesture: one step if the map changed since beginGesture().
// Safe to call when no gesture runs.
function endGesture() {
    if (!gestureActive)
        return
    gestureActive = false
    var changed = snapJson() !== _gestureSnap
    _gestureSnap = ""
    if (changed)
        pushHist()
}

// An undo step: the nodes of both planes (pictures, their look and the
// background among them), the print area and the ruler guides (07 S57).
// View settings (the plane being edited, the faint foreground, the
// Background row's eye and Opacity) are not part of it (P1a, P4a).
function snapJson() {
    try {
        return JSON.stringify({ nodes: nodes || [],
                                printArea: printArea,
                                guidesX: rulerGuidesX || [], guidesY: rulerGuidesY || [] })
    } catch (e) {
        return "[]"
    }
}

function seedHist() {
    hist = [snapJson()]
    histAt = 0
    historyChanged()
}

function replaceHistTop() {
    if (_restoring || !interactive)
        return
    flushPendingStep()
    var cur = hist || []
    if (histAt < 0 || histAt >= cur.length) {
        seedHist()
        return
    }
    var next = cur.slice()
    next[histAt] = snapJson()
    hist = next
    historyChanged()
}

// The steps made since position at become one (a command that changes
// the map in two goes, such as a mirrored copy: S78).
function squashHistSince(at) {
    var cur = hist || []
    if (at < 0 || histAt <= at + 1 || histAt >= cur.length)
        return
    var next = cur.slice(0, at + 1)
    next.push(cur[histAt])
    hist = next
    histAt = next.length - 1
    historyChanged()
}

function pushHist() {
    if (_restoring || !interactive || gestureActive)
        return
    // A run still waiting for its pause is its own step, before this
    // command's: Undo then takes back the command alone (S55).
    flushPendingStep()
    _pushSnap(snapJson())
}

function _pushSnap(s) {
    var cur = hist || []
    if (histAt >= 0 && histAt < cur.length && cur[histAt] === s)
        return
    var next = cur.slice(0, histAt + 1)
    next.push(s)
    // histCap is the steps back (S56): the start state is kept on top.
    if (next.length > histCap + 1)
        next = next.slice(next.length - histCap - 1)
    hist = next
    histAt = next.length - 1
    historyChanged()
}

function applySnap(s) {
    var doc = null
    try {
        doc = JSON.parse(s)
    } catch (e) {
        return
    }
    var next = Array.isArray(doc) ? doc : (doc.nodes || [])
    var list = nodes
    if (!list)
        return
    list.splice(0, list.length)
    for (var i = 0; i < next.length; i++)
        list.push(next[i])
    // Adjusted copies follow the look of that step.
    for (var k = 0; k < list.length; k++) {
        if (list[k] && list[k].look && isOverlay(list[k]))
            _queueLookUrl(list[k].id)
    }
    if (Array.isArray(doc))
        return
    // The print area and guides of that step; the window follows.
    if (doc.printArea !== undefined
            && JSON.stringify(doc.printArea) !== JSON.stringify(printArea)) {
        printArea = doc.printArea
        printAreaEdited(false)
    }
    if (doc.guidesX !== undefined
            && (JSON.stringify(doc.guidesX) !== JSON.stringify(rulerGuidesX || [])
                || JSON.stringify(doc.guidesY || []) !== JSON.stringify(rulerGuidesY || []))) {
        rulerGuidesX = (doc.guidesX || []).slice()
        rulerGuidesY = (doc.guidesY || []).slice()
        rulerGuidesEdited()
    }
}

// A run of live edits (the color picker) makes one undo step when it
// pauses, like a picture's look sliders. Its step is the state after its
// latest edit, kept now: a command may change the map before the run's
// step goes in.
function noteLiveEdit() {
    if (_restoring || !interactive)
        return
    _runSnap = snapJson()
    _runHist.restart()
}

// A step still waiting for a pause (nudges, live edits) goes into the
// history first, so Undo takes back exactly it.
function flushPendingStep() {
    if (!_runHist.running)
        return
    _runHist.stop()
    _landRun()
}

function _landRun() {
    var s = _runSnap
    _runSnap = ""
    if (!_restoring && interactive && s)
        _pushSnap(s)
}

function undo() {
    // Undo during a drag ends the drag first; its step is what goes back.
    stopGesture()
    flushPendingStep()
    if (!canUndo)
        return
    histAt = histAt - 1
    _restoring = true
    applySnap(hist[histAt])
    groupEditId = ""
    selectedMember = -1
    setSelection([])
    historyChanged()
    bump()
    _restoring = false
}

function redo() {
    // Undo during a drag ends the drag first; its step is what goes back.
    stopGesture()
    flushPendingStep()
    if (!canRedo)
        return
    histAt = histAt + 1
    _restoring = true
    applySnap(hist[histAt])
    groupEditId = ""
    selectedMember = -1
    setSelection([])
    historyChanged()
    bump()
    _restoring = false
}

// Stops a drag in progress (Undo/Redo or a lost mouse grab): the drag
// keeps what it did so far as its one step.
function stopGesture() {
    if (!gestureActive)
        return
    if (dragKind === "turn")
        endTurn()
    if (dragKind === "groupresize")
        endGroupResize()
    dragKind = ""
    banding = false
    poolHover = false
    guideDrag = null
    clearMoveGuides()
    endGesture()
}

// Esc during a drag (07 S150): everything goes back to how it was at the
// press, with no undo step; the selection stays (less items the drag
// made, such as Alt-drag copies). The map comes back the way Undo
// brings a step back (applySnap). Returns whether a drag was cancelled.
function cancelGesture() {
    if (!gestureActive)
        return false
    var snap = _gestureSnap
    var keep = (selectedIds || []).slice()
    gestureActive = false
    _gestureSnap = ""
    turnStart = null
    turnAngle = 0
    groupRz = null
    cropStart = null
    dragKind = ""
    banding = false
    poolHover = false
    guideDrag = null
    clearMoveGuides()
    if (snap && snapJson() !== snap) {
        _restoring = true
        applySnap(snap)
        var still = []
        for (var i = 0; i < keep.length; i++) {
            if (nodeAt(keep[i]))
                still.push(keep[i])
        }
        setSelection(still)
        bump()
        _restoring = false
    } else {
        repaint()
    }
    return true
}
