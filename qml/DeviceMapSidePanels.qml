// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's side panels (Chips and Layers): putting them back as kept,
// keeping a change, folding them for room, Reset Panels, and the print-area frame's switch.
// Part of DialogDeviceMappingEditor.qml (_dmSides); names it uses are the editor's.

import QtQuick

import Gremlin.Style

QtObject {
    function restoreSides() {
        sidesRestored = true
        chipsSqueezed = false
        layersSqueezed = false
        var sides = [[_chipsSide, "chips"], [_layersSide, "layers"]]
        for (var i = 0; i < sides.length; i++) {
            var st = _opts.sidePanelState(sides[i][1]) || {}
            // Kept in logical px at 100 % UI scale.
            // A width that isn't a positive number leaves the panel's own width
            // (a NaN width is ignored by Qt and left the drawer drawn ajar).
            var kept = Number(st.width)
            if (kept > 0)
                sides[i][0].panelWidth = kept * Style.uiScale / 100
            sides[i][0].pinned = !!st.pinned
            sides[i][0].open = !!st.open
        }
        readPanelStore()
        Qt.callLater(fitSides)
    }

    // A strip, pin, fold arrow, resize, the View menu or a map click
    // changed a side panel: kept, and the user's choice from now on.
    // While a narrow window has unpinned it (S131), the pin it shows is the
    // window's, not the user's: opening or folding the drawer keeps only
    // open and width, and the kept pin stays for the next window. A click
    // on the pin itself keeps the pin.
    function sideChangedByUser(panel, id) {
        var squeezed = id === "chips" ? chipsSqueezed : layersSqueezed
        var state = { width: panel.panelWidth * 100 / Style.uiScale, open: panel.open }
        if (!squeezed || panel.pinned)
            state.pinned = panel.pinned
        if (id === "chips") {
            chipsSqueezed = false
        } else {
            layersSqueezed = false
        }
        _opts.setSidePanelState(id, state)
    }

    function readPanelStore() {
        propsSplit = Number(_opts.propsSplit()) || 0.6
        printAreaOn = !!_opts.printAreaShown()
        propsOn = !!_opts.propsShown()
    }

    // View > Show Print Area: the print area's frame on the map.
    function setPrintAreaShown(on) {
        printAreaOn = !!on
        _opts.setPrintAreaShown(!!on)
    }

    // View > Reset Panels (07 S99): the side panels and the divider as
    // they first were.
    function resetPanels() {
        _opts.resetPanels()
        propsOn = true
        restoreSides()
    }

    // The window's width, a panel's pin or width changed: with too little
    // room for the map, Chips then Layers unpin and fold; with room again
    // they come back, Layers first (S131).
    function fitSides() {
        if (!editing)
            return
        var room = _mapRow.width - 2 * Style.dp(10)
        var strip = _chipsSide.stripWidth
        function tooNarrow() {
            return room - _chipsSide.takenWidth - _layersSide.takenWidth < mapMinWidth
        }
        if (tooNarrow() && !chipsSqueezed && _chipsSide.pinned && _chipsSide.open) {
            chipsSqueezed = true
            _chipsSide.pinned = false
            _chipsSide.open = false
        }
        if (tooNarrow() && !layersSqueezed && _layersSide.pinned && _layersSide.open) {
            layersSqueezed = true
            _layersSide.pinned = false
            _layersSide.open = false
        }
        if (layersSqueezed && !_layersSide.open
                && room - _chipsSide.takenWidth - _layersSide.shownWidth >= mapMinWidth) {
            layersSqueezed = false
            _layersSide.pinned = true
            _layersSide.open = true
        }
        if (chipsSqueezed && !layersSqueezed && !_chipsSide.open
                && room - _chipsSide.shownWidth - _layersSide.takenWidth >= mapMinWidth) {
            chipsSqueezed = false
            _chipsSide.pinned = true
            _chipsSide.open = true
        }
    }
}
