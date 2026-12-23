// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's two planes (map and background): which one is edited,
// moving a selection between them and each plane's view.
// Part of DialogDeviceMappingEditor.qml (_dmPlanes); names it uses are the editor's.

import QtQuick
import "rig_commands.js" as RigCommands

QtObject {
    // Enters or leaves Background mode (the menus, Ctrl+B, Done, Esc). Layers' Background row sets the editor's editPlane itself; the
    // window follows that too (planeChanged).
    function setEditPlane(plane) {
        var e = _ed()
        if (!e)
            return
        var next = (plane === "background" && editing) ? "background" : "foreground"
        if (e.editPlane !== next)
            e.editPlane = next
    }

    // Ctrl+Shift+B (07 S121): the selection to the other plane; the
    // editor says "Moved to …" with Undo (planeMoved).
    function moveSelectionToOtherPlane() {
        var e = _ed()
        if (!editing || !e)
            return
        var ids = (e.selectedIds && e.selectedIds.length) ? e.selectedIds.slice()
                  : (e.selectedId ? [e.selectedId] : [])
        if (!ids.length)
            return
        var first = e.nodeAt(ids[0])
        var inBg = first ? first.plane === "background" : bgMode
        // Through rig_commands.js when it applies (07 S137: Repeat sees it).
        var cmd = inBg ? "moveToForeground" : "moveToBackground"
        if (RigCommands.enabled(e, cmd))
            RigCommands.run(e, cmd)
        else
            e.moveToPlane(ids, inBg ? "foreground" : "background")
    }

    function toggleEditPlane() {
        setEditPlane(bgMode ? "foreground" : "background")
    }

    // The editor's plane changed, from here or from Layers.
    function planeChanged() {
        var e = _ed()
        if (!e)
            return
        if (e.editPlane !== "background") {
            bgHintNow = false
            return
        }
        if (!editing) {
            e.editPlane = "foreground"
            return
        }
        // Once for the whole program, never per device (07 S114).
        if (_opts.values["bm-bg-hint-seen"] !== true) {
            bgHintNow = true
            _opts.set("bm-bg-hint-seen", true)
        }
    }

    // The plane view settings (07 S115, S120): program settings, the same
    // for every map, never in the map file.
    function applyPlaneViewToEditor() {
        var e = _ed()
        if (!e)
            return
        var o = _opts.values
        e.showFgFaint = o["bm-fg-faint"] !== false
        e.bgViewHidden = o["bm-bg-hidden"] === true
        // A slider value not kept yet wins over the stored one.
        if (_planeViewTimer.running)
            return
        var op = Number(o["bm-bg-opacity"])
        e.bgViewOpacity = (op === op && op >= 0 && op <= 1) ? op : 1
    }

    // The editor's view settings changed (the Background row's eye and
    // Opacity slider, the banner's checkbox): kept as program settings. The
    // slider is kept once it rests.
    function keepPlaneView(key) {
        var e = _ed()
        if (!e)
            return
        if (key === "bm-bg-opacity") {
            _planeViewTimer.restart()
            return
        }
        var v = key === "bm-fg-faint" ? e.showFgFaint : e.bgViewHidden
        if (_opts.values[key] !== v)
            _opts.set(key, v)
    }

    function escLeavesBackground() {
        resTick
        var e = _ed()
        if (!e)
            return false
        return !(e.drawTool && e.drawTool.length) && !e.printAreaArm && !e.renameId
               && !e.selectedId && !(e.selectedIds && e.selectedIds.length)
    }

    // Move to Background / Foreground (07 S121): the message line says so,
    // with Undo.
    function notePlaneMoved(plane, count) {
        if (!(count > 0))
            return
        showStatus("Moved to " + (plane === "background" ? "Background" : "Foreground"),
                   false, "Undo", function() { var e = _ed(); if (e) e.undo() })
    }
}
