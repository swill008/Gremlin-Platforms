// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's pictures: the background picture, the eyedropper, pasted
// pictures and the edit's unused pictures.
// Part of DialogDeviceMappingEditor.qml (_dmPictures); names it uses are the editor's.

import QtQuick
import Gremlin.Backend
import Gremlin.Device
import Gremlin.Style
import Gremlin.Menus
import Gremlin.UI

QtObject {
    // An edit ended (saved, cancelled or the window closed): its temporary
    // folder goes, with every picture it added and Save did not keep
    // (07 S107). Save already put the kept ones in the device's folder.
    function dropUnusedPictures() {
        if (!targetName.length)
            return
        releaseEditPictures()
        _hw.cancelEdit(targetName)
    }

    // Before an edit's temporary folder goes, the editor lets go of the
    // pictures only that edit shows: one still loading (just pasted or
    // dropped) would otherwise go on reading a file that is gone and warn
    // "Cannot open" (D-TESTLIST-1 item 3). Clearing a picture's address
    // stops its load at once; the saved map's own pictures are kept, so
    // they don't load again.
    function releaseEditPictures() {
        var e = _ed()
        var list = (e && e.nodes) || []
        var keep = {}
        var i
        var live = liveNodes || []
        for (i = 0; i < live.length; i++) {
            var l = live[i]
            if (l && l.srcUrl)
                keep[l.srcUrl] = true
            if (l && l.lookUrl)
                keep[l.lookUrl] = true
        }
        var changed = false
        for (i = 0; i < list.length; i++) {
            var n = list[i]
            if (!n || n.shape !== "image")
                continue
            if (n.srcUrl && !keep[n.srcUrl]) {
                n.srcUrl = ""
                changed = true
            }
            if (n.lookUrl && !keep[n.lookUrl]) {
                n.lookUrl = ""
                changed = true
            }
        }
        if (changed && e.repaint)
            e.repaint()
    }

    // Background > Clear Background (07 S41): every background layer goes
    // as one Undo step, without asking; Save removes unused picture files.
    function clearBackground() {
        var e = _ed()
        if (!editing || !e)
            return
        e.clearPlane("background")
        say("Background cleared. Undo puts it back.")
    }

    function startEyedropper(field) {
        eyedropField = field
        _colorPop.close()
        _eyedrop.forceActiveFocus()
    }

    function takeEyedrop(wx, wy) {
        var field = eyedropField
        eyedropField = ""
        var hex = _hw.colorAt(_editorWin, wx, wy)
        if (!hex.length)
            return
        var e = _ed()
        if (e)
            e.applyField(field, hex)
        _hw.noteColour(hex)
        _colorPop.openField(field, hex, null)
    }

    // The clipboard's picture as a new picture layer (Edit > Paste picture,
    // Ctrl+Shift+V, or the canvas menu).
    function pastePicture() {
        var e = _ed()
        if (!editing || !e)
            return
        addPictures(_hw.pasteClipboardPictures(targetName), undefined)
    }
}
