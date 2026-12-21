// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Reading a device map for the Device Mapping Editor: the map document, its pictures'
// looks and overlays, and the scene shift of an older map.
// Part of DialogDeviceMappingEditor.qml (_dmScene); names it uses are the editor's.

import QtQuick
import Gremlin.Backend
import Gremlin.Device
import Gremlin.Style
import Gremlin.Menus
import Gremlin.UI

QtObject {
    // The editor makes a picture's look copy through this window's
    // HardwareProfile (adjustedPhotoUrl, 07 S43).
    function giveLookMaker(e) {
        if (e && typeof e.lookUrlFor !== "function")
            e.lookUrlFor = function(url, look) { return _hw.adjustedPhotoUrl(url, look) }
    }

    // The bottom background picture of a node list (07 S127): its address,
    // or "" when the background has no picture.
    function bottomPictureUrl(list) {
        for (var i = 0; i < (list || []).length; i++) {
            var n = list[i]
            if (n && n.plane === "background" && n.shape === "image" && n.src)
                return n.srcUrl || _hw.imageUrl(n.src)
        }
        return ""
    }

    function sceneShiftList(list) {
        if (!list)
            return
        function pos(v) { return Math.max(0, Math.min(1, 0.25 + (v || 0) * 0.5)) }
        function sz(v) { return (v || 0) * 0.5 }
        // While editing, a node's older spine list (n.spines) and its leader's
        // are often the same array, and ends can be shared too: shift each
        // point once, or spines land far off toward the middle (as rig_mirror
        // does with its done list).
        var done = []
        function once(obj) {
            if (!obj || done.indexOf(obj) >= 0)
                return false
            done.push(obj)
            return true
        }
        function mapEnd(e) {
            if (e && e.type === "free" && once(e)) {
                e.fx = pos(e.fx)
                e.fy = pos(e.fy)
            }
        }
        function mapSpines(arr) {
            if (!arr)
                return
            var s
            for (s = 0; s < arr.length; s++) {
                if (!once(arr[s]))
                    continue
                arr[s].fx = pos(arr[s].fx)
                arr[s].fy = pos(arr[s].fy)
            }
        }
        var i
        var k
        for (i = 0; i < list.length; i++) {
            var n = list[i]
            if (!n)
                continue
            if (n.chipFx !== undefined) n.chipFx = pos(n.chipFx)
            if (n.chipFy !== undefined) n.chipFy = pos(n.chipFy)
            if (n.fx !== undefined) n.fx = pos(n.fx)
            if (n.fy !== undefined) n.fy = pos(n.fy)
            if (n.fw !== undefined) n.fw = sz(n.fw)
            if (n.fh !== undefined) n.fh = sz(n.fh)
            // The hotspot and a callout's free pointer move with the rest.
            if (n.hotFx !== undefined) n.hotFx = pos(n.hotFx)
            if (n.hotFy !== undefined) n.hotFy = pos(n.hotFy)
            if (n.tail && n.tail.fx !== undefined && once(n.tail)) {
                n.tail.fx = pos(n.tail.fx)
                n.tail.fy = pos(n.tail.fy)
            }
            // Table cells moved off on their own (independent) too.
            var rows = n.rows || []
            for (k = 0; k < rows.length; k++) {
                var cells = (rows[k] && rows[k].cells) || []
                for (var c = 0; c < cells.length; c++) {
                    var cell = cells[c]
                    if (!cell || !once(cell))
                        continue
                    if (cell.efx !== undefined) cell.efx = pos(cell.efx)
                    if (cell.efy !== undefined) cell.efy = pos(cell.efy)
                    if (cell.efw !== undefined) cell.efw = sz(cell.efw)
                    if (cell.efh !== undefined) cell.efh = sz(cell.efh)
                }
            }
            var extras = n.extras || []
            for (k = 0; k < extras.length; k++) {
                if (!extras[k])
                    continue
                if (extras[k].efx !== undefined) extras[k].efx = pos(extras[k].efx)
                if (extras[k].efy !== undefined) extras[k].efy = pos(extras[k].efy)
                if (extras[k].efw !== undefined) extras[k].efw = sz(extras[k].efw)
                if (extras[k].efh !== undefined) extras[k].efh = sz(extras[k].efh)
            }
            var mem = n.members || []
            for (k = 0; k < mem.length; k++) {
                if (mem[k].ox !== undefined) mem[k].ox = sz(mem[k].ox)
                if (mem[k].oy !== undefined) mem[k].oy = sz(mem[k].oy)
                if (mem[k].offX !== undefined) mem[k].offX = sz(mem[k].offX)
                if (mem[k].offY !== undefined) mem[k].offY = sz(mem[k].offY)
            }
            mapSpines(n.spines)
            mapEnd(n.from)
            mapEnd(n.to)
            var leads = n.leaders || []
            for (k = 0; k < leads.length; k++) {
                mapSpines(leads[k].spines)
                mapEnd(leads[k].from)
                mapEnd(leads[k].to)
            }
        }
    }
}
