// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's chip pool: its filter, its list and dropping a pool entry
// on the map.
// Part of DialogDeviceMappingEditor.qml (_dmPool); names it uses are the editor's.

import QtQuick
import Gremlin.Style

QtObject {
    function poolHaystack(row) {
        if (!row)
            return ""
        var hw = row.hwId
        var kind = row.kind || "btn"
        var alias = ""
        if (kind === "axis")
            alias = "axis " + hw + " a" + hw
        else if (kind === "hat")
            alias = "hat " + hw + " h" + hw
        else
            alias = "button " + hw + " btn " + hw + " b" + hw
        return [
            row.friendly || "",
            row.hwName || "",
            row.fullName || "",
            row.dest && row.dest !== "—" ? row.dest : "",
            kind,
            String(hw),
            alias
        ].join(" ").toLowerCase()
    }

    function poolMatches(row, q) {
        if (!q.length)
            return true
        var hay = poolHaystack(row)
        if (hay.indexOf(q) >= 0)
            return true
        var toks = q.split(/\s+/)
        for (var i = 0; i < toks.length; i++) {
            if (!toks[i].length)
                continue
            if (hay.indexOf(toks[i]) < 0)
                return false
        }
        return true
    }

    function refreshReservoir() {
        if (!faceLive)
            return
        var e = _ed()
        var all = (e && e.catalog) ? e.catalog() : []
        var q = (poolFilter || "").trim().toLowerCase()
        var u = []
        for (var i = 0; i < all.length; i++) {
            var row = all[i]
            if (row.placed)
                continue
            if (!poolMatches(row, q))
                continue
            u.push(row)
        }
        resItems = u
    }

    function clearPoolFilter() {
        poolFilter = ""
    }

    function dropPool(vx, vy) {
        var kind = poolKind
        var hw = poolHw
        poolDrag = false
        var ed = _ed()
        if (!ed || !kind || !(hw > 0))
            return
        if (_poolFloat && _poolFloat.visible) {
            var lp = _poolFloat.mapFromItem(_mapHost, vx, vy)
            if (lp.x >= 0 && lp.y >= 0 && lp.x <= _poolFloat.width && lp.y <= _poolFloat.height)
                return
        }
        var local = ed.mapFromItem(_mapHost, vx, vy)
        if (local.x < 0 || local.y < 0 || local.x > ed.width || local.y > ed.height)
            return
        ed.addChiplet(kind, hw, local.x, local.y, _opts.values["chip-only"] === true)
        refreshReservoir()
    }

    function findInPool(label, kind, hwId) {
        if (_opts.values["find-filters-pool"] === true) {
            poolFilter = label
            return
        }
        var e = _ed()
        var leaf = (e && e.leafKind) ? e.leafKind : function(k) { return k }
        var at = -1
        for (var i = 0; i < resItems.length; i++) {
            var row = resItems[i]
            if (row && row.hwId === hwId && leaf(row.kind) === leaf(kind)) {
                at = i
                break
            }
        }
        if (at < 0) {
            if (e && (poolFilter || "").trim().length)
                e.showFindMessage(label + " isn't on the map yet. It's in the pool. Clear the filter to see it.")
            return
        }
        poolFlashKey = resItems[at].key
        _poolFlashTimer.restart()
        scrollPoolTo(at)
    }

    // Brings the pool entry at index i into view.
    function scrollPoolTo(i) {
        var item = _resRep.itemAt(i)
        if (!item)
            return
        var top = item.y - Style.dp(4)
        _resFlick.contentY = Math.max(0, Math.min(top, _resFlick.contentHeight - _resFlick.height))
    }
}
