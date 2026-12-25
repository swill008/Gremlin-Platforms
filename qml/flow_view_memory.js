// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library

// What the Binding Flow Editor keeps of its view for the next time it opens (16 S55, S141;
// WindowPlacement's tool row `binding-flow-editor`, WindowBindingFlowEditor.qml keepView()
// and _restoreView()): the Setup filter, Fade Highlights, View › Show Only a Mode
// (D-16-MODE-DIM: kept for the program), the grid rows the window holds (View › Grid › Show
// Grid and Size, Snap to Grid, Snap to Entities and Show Guides, D-16-NO-BANDS, 16 S59:
// program-wide). Switching the map to a moved control is a program
// option (16 S106), kept by the program, not here. The views (the one shown, each one's zoom, pan
// and selection) are the profile's (16 S55), not kept here. Pure: the FlowEditor, the window
// (`grid`) and the kept object come in as arguments; nothing here is in the profile.

function _parse(text) {
    try {
        return JSON.parse(String(text || ""))
    } catch (e) {
        return null
    }
}

// The view to keep now: {filter, fadeHighlights, modeFocus}; `modeFocus` "" for All Modes. With
// `grid` (the window) also its gridOn, gridSize, snapOn, snapEntOn and guidesOn.
function kept(editor, grid) {
    var setup = _parse(editor.setupJson) || {}
    var out = {
        filter: String(setup.filter || "all"),
        fadeHighlights: !!editor.fadeHighlights,
        modeFocus: String(editor.modeFocus || "")
    }
    if (grid) {
        out.gridOn = !!grid.gridOn
        out.gridSize = grid.gridSize
        out.snapOn = !!grid.snapOn
        out.snapEntOn = !!grid.snapEntOn
        out.guidesOn = !!grid.guidesOn
    }
    return out
}

// Puts a kept view back on `editor` and its grid rows on `grid` (the window; kept() of an
// earlier session, or null). A mode the profile no
// longer has is refused by setModeFocus (not_found), so the editor stays at All Modes.
function restore(editor, kept, grid) {
    var k = kept || {}
    if (k.filter && k.filter !== "all")
        editor.setupFilter(String(k.filter), "")
    // On by default (D-16-LIGHTS-PER-CONTROL): only a kept "off" changes it.
    if (k.fadeHighlights === false)
        editor.setFadeHighlights(false)
    if (k.modeFocus)
        editor.setModeFocus(String(k.modeFocus))
    if (grid)
        _restoreGrid(grid, k)
}

// The grid rows: only a kept value changes the defaults (a size of 1 and up).
function _restoreGrid(grid, k) {
    if (k.gridOn === true || k.gridOn === false)
        grid.gridOn = k.gridOn
    if (k.gridSize >= 1)
        grid.gridSize = Math.round(k.gridSize)
    if (k.snapOn === true || k.snapOn === false)
        grid.snapOn = k.snapOn
    if (k.snapEntOn === true || k.snapEntOn === false)
        grid.snapEntOn = k.snapEntOn
    if (k.guidesOn === true || k.guidesOn === false)
        grid.guidesOn = k.guidesOn
}
