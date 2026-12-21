// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's pictures: the background picture, the eyedropper, pasted
// pictures and the edit's unused pictures.
// Part of DialogDeviceMappingEditor.qml (_dmPictures); names it uses are the editor's.

import QtQuick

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

    // Background > Add Picture to Background… (07 S40): the top background
    // layer, fitted to the photo frame; the file waits in the edit's
    // temporary folder until Save. One Undo step.
    function addBackgroundPicture(fileUrl) {
        var e = _ed()
        if (!editing || !e || !targetName.length)
            return ""
        _hw.notePictureFolder(fileUrl)
        var why = _hw.pictureRefusal(fileUrl)
        if (why.length) {
            say(why, true)
            return ""
        }
        var rel = _hw.copyOverlay(fileUrl, targetName)
        if (!rel.length) {
            say("The background image couldn't be added.", true)
            return ""
        }
        var id = e.addOverlay(rel, _hw.imageUrl(rel),
                              { plane: "background", fitFrame: true, aspect: _hw.imageAspect(rel) })
        say("Added to the background. Undo takes it away.")
        return id
    }

    // New picture layers, each sized to its picture; a drop point centres
    // them there (several step down and right). One undo step for all.
    function addPictures(rels, at) {
        var e = _ed()
        if (!e || !rels || !rels.length) {
            say("There's no image here to add.", true)
            return
        }
        var ids = []
        for (var i = 0; i < rels.length; i++) {
            var opts = { aspect: _hw.imageAspect(rels[i]), noBump: true }
            if (at) {
                opts.fx = at.fx + i * 0.03
                opts.fy = at.fy + i * 0.03
            }
            ids.push(e.addOverlay(rels[i], _hw.imageUrl(rels[i]), opts))
        }
        e.setSelection(ids)
        e.bump()
    }

    // Picture files dropped on the map (from Explorer or another program).
    function dropPictures(urls, x, y, from) {
        var e = _ed()
        if (!e)
            return false
        if (!editing) {
            e.showFindMessage("Click Edit Mapping first, then drop the image again.")
            return false
        }
        var p = e.mapFromItem(from, x, y)
        var rels = _hw.importPictureFiles(urls, targetName)
        if (!rels || rels.length === 0) {
            // Nothing was an image: the store's own words for the first refused file (32).
            for (var i = 0; i < urls.length; i++) {
                var why = String(_hw.pictureRefusal(urls[i]) || "")
                if (why.length) {
                    say(why, true)
                    return false
                }
            }
        }
        addPictures(rels, { fx: e.xToFx(p.x), fy: e.yToFy(p.y) })
        return rels.length > 0
    }
}
