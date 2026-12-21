// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Going to a Search result on the main window (D-01-SEARCH): the pieces
// Main.qml's goToSearchRow, goToBinding and its row timer use (those stay
// in Main.qml, which other windows call).
// Part of Main.qml (_mainSearch); names it uses are the window's, found through the window's context.

import QtQuick

QtObject {
    function samePath(a, b) {
        var norm = function(p) {
            return String(p || "").replace(/^file:\/\/\/?/, "").replace(/\\/g, "/").toLowerCase()
        }
        return norm(a).length > 0 && norm(a) === norm(b)
    }

    // The row key the pages use ("parent:button:5"); a key's [scan code,
    // extended] becomes its key id (native/crates/core/src/modules/claims.rs, key_id).
    function rowKeyOf(inputType, inputId) {
        var type = Number(inputType)
        var word = type === 2 ? "axis" : (type === 4 ? "hat" : "button")
        var id = inputId
        if (type === 1 && id !== null && typeof id === "object" && id.length >= 2)
            id = (Number(id[0]) & 0xFFFF) | ((id[1] ? 1 : 0) << 16)
        return "parent:" + word + ":" + Math.floor(Number(id))
    }

    // The page's row list (its ControlTree).
    function treeIn(item) {
        var stack = item ? [item] : []
        while (stack.length) {
            var it = stack.pop()
            if (it && typeof it.showKey === "function" && it.highlightKey !== undefined)
                return it
            var kids = (it && it.children) || []
            for (var i = 0; i < kids.length; i++)
                stack.push(kids[i])
        }
        return null
    }
}
