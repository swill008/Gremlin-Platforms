// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library

// What the Binding Flow Editor keeps of its view for the next time it opens (16 S55, S141;
// WindowPlacement's tool row `binding-flow-editor`, WindowBindingFlowEditor.qml keepView()
// and _restoreView()): the Setup filter, Follow Presses, Fade Highlights, View › Show Only a
// Mode (D-16-MODE-DIM: kept for the program like Follow Presses) and the control shown. Pure:
// the FlowEditor and the kept object come in as arguments; nothing here is in the profile.

function _parse(text) {
    try {
        return JSON.parse(String(text || ""))
    } catch (e) {
        return null
    }
}

// The view to keep now: {filter, followPresses, fadeHighlights, modeFocus, shown}, `shown`
// the control shown ({device, control, mode}) or null; `modeFocus` "" for All Modes.
function kept(editor, shown) {
    var setup = _parse(editor.setupJson) || {}
    return {
        filter: String(setup.filter || "all"),
        followPresses: !!editor.followPresses,
        fadeHighlights: !!editor.fadeHighlights,
        modeFocus: String(editor.modeFocus || ""),
        shown: shown
    }
}

// Puts a kept view back on `editor` (kept() of an earlier session, or null): answers the control
// shown again, or null. A mode the profile no longer has is refused by setModeFocus (not_found),
// so the editor stays at All Modes.
function restore(editor, kept) {
    var k = kept || {}
    if (k.filter && k.filter !== "all")
        editor.setupFilter(String(k.filter), "")
    if (k.followPresses)
        editor.setFollowPresses(true)
    // On by default (D-16-LIGHTS-PER-CONTROL): only a kept "off" changes it.
    if (k.fadeHighlights === false)
        editor.setFadeHighlights(false)
    if (k.modeFocus)
        editor.setModeFocus(String(k.modeFocus))
    if (!k.shown || !k.shown.device)
        return null
    var s = k.shown
    var r = String((s.control ? editor.showControl(s.device, s.control, s.mode || "")
                              : editor.setupSelect(s.device + "/")) || "")
    return r.length ? null : s
}
