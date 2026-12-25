// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Binding Flow Editor's two side panels, Setup and Action Library (16 S55, S59, S65; 01
// S261): putting them back as kept, keeping a change, folding and pinning them from the
// View menu and the control API, Reset Panels, and folding them for room in a narrow window
// (as the Device Mapping Editor's, 07 S131). The kept state is the program's, not the
// profile's: the editor's panelState / setPanelState (`flow-setup`, `flow-library`).
// Part of WindowBindingFlowEditor.qml (_panels); names it uses are the window's.

import QtQuick

import Gremlin.Style

QtObject {
    // The chart's least width: below it the pinned panels unpin and fold, Setup first, then
    // Action Library (07 S131).
    readonly property real chartMinWidth: Style.dp(420)
    // A panel this object unpinned and folded for room: it comes back when there is room,
    // unless the user changed it in between. That fold isn't kept.
    property bool setupSqueezed: false
    property bool librarySqueezed: false

    function _side(panel) {
        return panel === "library" ? _win.librarySide : _win.setupSide
    }

    function _kept(panel) {
        try {
            return JSON.parse(String(_win.editor.panelState(panel) || "{}")) || {}
        } catch (e) {
            return {}
        }
    }

    // At start and after Reset Panels.
    function restore() {
        setupSqueezed = false
        librarySqueezed = false
        var ids = ["setup", "library"]
        for (var i = 0; i < ids.length; i++) {
            var st = _kept(ids[i])
            var side = _side(ids[i])
            // Kept in logical px at 100 % UI scale; a width that isn't a positive number
            // leaves the panel's own width (a NaN width leaves the drawer drawn ajar).
            var kept = Number(st.width)
            if (kept > 0)
                side.panelWidth = kept * Style.uiScale / 100
            else if (ids[i] === "library")
                // No kept width: wide enough for Show and Level on one row (G9). Set here, not
                // bound in the window, so the kept width doesn't overwrite a binding.
                side.panelWidth = _win.libraryPanel.defaultWidth
            side.pinned = !!st.pinned
            side.open = !!st.open
        }
        Qt.callLater(fit)
    }

    // A strip, pin, fold arrow, resize or the View menu changed a panel: kept, and the
    // user's choice from now on. While a narrow window has unpinned it, the pin it shows is
    // the window's: only open and width are kept then (a click on the pin keeps the pin).
    function changedByUser(side, panel) {
        var squeezed = panel === "setup" ? setupSqueezed : librarySqueezed
        var state = { width: side.panelWidth * 100 / Style.uiScale, open: side.open }
        if (!squeezed || side.pinned)
            state.pinned = side.pinned
        if (panel === "setup")
            setupSqueezed = false
        else
            librarySqueezed = false
        _win.editor.setPanelState(panel, JSON.stringify(state))
    }

    // flowEditor.panel.fold (View › Setup F6, Action Library F7): folded left out flips it.
    function fold(panel, folded) {
        var side = _side(panel)
        var want = folded === undefined || folded === null ? side.open : !!folded
        if (want)
            side.fold()
        else
            side.unfold()
    }

    // flowEditor.panel.pin: pinned left out flips it.
    function pin(panel, pinned) {
        var side = _side(panel)
        var want = pinned === undefined || pinned === null ? !side.pinned : !!pinned
        if (side.pinned === want)
            return
        side.pinned = want
        changedByUser(side, panel)
    }

    // View › Reset Panels (16 S59): the panels' width, pin and open state as they first were.
    function reset() {
        _win.editor.resetPanels()
        restore()
    }

    // The window's width or a panel's pin or width changed: with too little room for the
    // chart, Setup then Action Library unpin and fold; with room again they come back,
    // Action Library first (16 S65, 07 S131).
    function fit() {
        var setup = _win.setupSide
        var library = _win.librarySide
        var room = _win.width - 2 * Style.dp(10)
        function tooNarrow() {
            return room - setup.takenWidth - library.takenWidth < chartMinWidth
        }
        if (tooNarrow() && !setupSqueezed && setup.pinned && setup.open) {
            setupSqueezed = true
            setup.pinned = false
            setup.open = false
        }
        if (tooNarrow() && !librarySqueezed && library.pinned && library.open) {
            librarySqueezed = true
            library.pinned = false
            library.open = false
        }
        if (librarySqueezed && !library.open
                && room - setup.takenWidth - library.shownWidth >= chartMinWidth) {
            librarySqueezed = false
            library.pinned = true
            library.open = true
        }
        if (setupSqueezed && !librarySqueezed && !setup.open
                && room - setup.shownWidth - library.takenWidth >= chartMinWidth) {
            setupSqueezed = false
            setup.pinned = true
            setup.open = true
        }
    }
}
