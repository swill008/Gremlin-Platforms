// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import Gremlin.Menus

// The item menu of the Action Library (16 S171), on the program's shared ContextMenu, for the
// Action Library window and the Binding Flow Editor's docked panel alike. Its rows are the
// ActionLibrary element's menuJson(row, "window" | "panel"): {row, rows: [{text, actionId,
// enabled, reason}]}, every word made in Rust. Each row runs its declared action with
// {row: <key>} through the owner's `run(actionId, args)` (R2); a greyed row stays in the menu
// with its reason as its tip (13 S121). Delete… is drawn red.
ContextMenu {
    id: _menu

    // function(actionId, args): runs one of the owner's declared actions by its full id.
    property var run: null
    // The menu shown now: menuJson's answer, parsed.
    property var shownMenu: null
    property string titleText: ""

    hideUnavailable: false
    build: function() { return _menu.modelFor(_menu.shownMenu, _menu.titleText) }

    // Opens the menu of `menuJson` (the element's answer text) at (x, y) of `item`, titled
    // `title` (the row's shown name). False when the answer names no row or has no rows.
    function openFor(menuJson, title, item, x, y) {
        var j = null
        try {
            j = JSON.parse(String(menuJson || ""))
        } catch (e) {
            j = null
        }
        if (!j || !j.rows || !j.rows.length)
            return false
        shownMenu = j
        titleText = String(title || "")
        openAt(item, x, y)
        return true
    }

    function _runner(actionId, key) {
        return function() {
            if (typeof _menu.run === "function")
                _menu.run(actionId, { row: key })
        }
    }

    function modelFor(j, title) {
        if (!j || !j.rows)
            return null
        var rows = []
        for (var i = 0; i < j.rows.length; i++) {
            var r = j.rows[i]
            var id = String(r.actionId)
            rows.push(MenuModel.action(String(r.text), _runner(id, String(j.row)), r.enabled !== false,
                                       { actionId: id, danger: /\.delete$/.test(id),
                                         shownOff: r.enabled === false, tip: String(r.reason || "") }))
        }
        return MenuModel.menu("action-library-item", title, rows, [])
    }
}
