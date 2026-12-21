// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's Mirror Layout and Copy Layout (from another device's map).
// Part of DialogDeviceMappingEditor.qml (_dmLayouts); names it uses are the editor's.

import QtQuick

QtObject {
    function mirrorNow() {
        var e = _ed()
        if (!e || !editing)
            return
        e.mirrorLayout(_opts.values["mirror-pictures"] === true)
        say("Mirrored left to right. Undo puts it back.")
    }

    function openCopyLayout(row) {
        _copyFrom = row
        _copyDlg.open()
    }

    // withBg: Copy the background too (07 S76); without it this device's
    // background stays.
    function copyLayoutFrom(row, mirror, withBg) {
        if (!row)
            return
        // The pictures it uses wait in this device's edit and are copied
        // into its folder on Save (07 S109).
        var text = row.template ? _hw.templateNodes(row.name, targetName)
                                : _hw.layoutNodes(row.slug, targetName)
        if (!text.length)
            return
        var nodes = []
        try { nodes = JSON.parse(text) } catch (e) { return }
        if (!editing) {
            // Edit starts from the current map first, so its undo history
            // holds it before the copy replaces it.
            _dmEdit.enterEdit()
            // Unsaved edits from a crash were offered first.
            if (!editing)
                return
            // The copy is a change: compared with the saved map.
            _baseWanted = false
            Qt.callLater(function() { _replaceLayout(nodes, mirror, row, withBg === true) })
            return
        }
        _replaceLayout(nodes, mirror, row, withBg === true)
    }

    // How many chips (group members too) are for controls this device
    // does not have (07 Q8); 0 when its controls aren't known.
    function lackingChips(list) {
        var e = _ed()
        if (!e || !targetGuid.length)
            return 0
        var have = _hw.deviceControls(targetGuid)
        if (!have || !have.known)
            return 0
        var count = 0
        function check(kind, hw) {
            var number = Number(hw)
            if (!(number > 0))
                return
            var ids = have[e.leafKind(kind)] || []
            for (var k = 0; k < ids.length; k++) {
                if (Number(ids[k]) === number)
                    return
            }
            count++
        }
        for (var i = 0; i < (list || []).length; i++) {
            var n = list[i]
            if (!n || e.isDraw(n))
                continue
            var mem = n.members || []
            if (mem.length) {
                for (var m = 0; m < mem.length; m++)
                    check(e.memberKind(n, mem[m]), mem[m].hwId)
            } else if (n.hwId !== undefined) {
                check(n.kind, n.hwId)
            }
        }
        return count
    }

    // What Copy Device Map and Apply Template say after the copy: chips for
    // controls this device lacks (07 Q8).
    function copyNotes(list, row) {
        var text = ""
        var lacking = lackingChips(list)
        if (lacking === 1)
            text += " 1 chip is for a control this device doesn't have."
        else if (lacking > 1)
            text += " " + lacking + " chips are for controls this device doesn't have."
        return text
    }

    function _isBg(n) {
        return !!n && n.plane === "background"
    }

    function _replaceLayout(nodes, mirror, row, withBg) {
        var before = _ed()
        if (before && before.flushPendingStep)
            before.flushPendingStep()
        // The undo position before the copy: the copy (and its mirroring)
        // is one step after it (S78).
        var startAt = before ? before.histAt : -1
        // This device's background stays unless it is copied too (07 S76).
        var own = []
        if (!withBg) {
            var cur = (before && before.nodes) ? before.nodes : (workNodes || [])
            own = JSON.parse(JSON.stringify(cur.filter(_isBg)))
            hydrateOverlays(own)
            nodes = nodes.filter(function(n) { return !_isBg(n) })
        }
        hydrateOverlays(nodes)
        // Mirroring turns the copy only: the kept background joins after it.
        var later = mirror && own.length > 0
        workNodes = later ? nodes : own.concat(nodes)
        Qt.callLater(function() {
            var e = _ed()
            if (!e)
                return
            if (mirror)
                e.mirrorLayout(_opts.values["mirror-pictures"] === true)
            else
                e.bump()
            if (later) {
                workNodes = own.concat((e.nodes || []).filter(function(n) { return !_isBg(n) }))
                e.bump()
            }
            if (e === before && e.squashHistSince)
                e.squashHistSince(startAt)
            _dmPool.refreshReservoir()
            say("Layout copied. Save to keep it, or choose Undo to put the old one back."
                              + copyNotes(e.nodes, row))
        })
    }

    function saveTemplateAs(name, replace) {
        var clean = String(name || "").trim()
        if (!clean.length)
            return
        if (!replace && _hw.templateExists(clean)) {
            _templateReplace.pendingName = clean
            _templateReplace.confirm("Replace Template", "A template called " + clean + " exists. Replace it with this layout?", "Replace")
            return
        }
        var ok = _hw.saveTemplate(clean, JSON.stringify(layoutNow() || []), targetName)
        refreshTemplates()
        say(ok ? "Saved as template " + clean + "." : (backend ? backend.lastWriteFailure() : "The template couldn't be written, so it wasn't saved. Your changes are still open here."), !ok)
    }
}
