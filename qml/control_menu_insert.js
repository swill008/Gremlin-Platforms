// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library
.import Gremlin.Menus 1.0 as Menus

// The row menu's Insert (16 S134, S135): a submenu of the boxes that fit the
// row's control, from the layout model's insertKinds(row) (JSON OfferedKinds,
// `{quick: [{tag, name}], groups: [{title, kinds: [{tag, name}]}]}`, in the
// Add Action Menu's order with its hiding). The first three kinds are quick
// adds; each group is a section (Map to, Axis and Hat, Logic and Timing,
// Other). A kind runs the page's declared <key>.row.insertItem {row, item},
// so the menu, the API and the tests share one path.

// What insertKinds(row) says, as an object; an empty one when it says nothing.
function kindsOf(layout, rowIndex) {
    var text = rowIndex < 0 ? "" : String(layout.insertKinds(rowIndex) || "")
    if (!text.length)
        return { quick: [], groups: [] }
    var k = JSON.parse(text)
    return { quick: k.quick || [], groups: k.groups || [] }
}

// The Insert submenu for the OfferedKinds object `kinds` ({quick, groups}):
// `item(kind)` makes the menu row of one kind. The one converter the row menu
// and the Binding Flow canvas menu share; `opts` goes to MenuModel.submenu.
function submenu(kinds, item, opts) {
    var M = Menus.MenuModel
    var k = kinds || {}
    var sections = (k.groups || []).map(function(g, i) {
        return M.section("insert" + i, g.title, (g.kinds || []).map(item))
    })
    return M.submenu("Insert", (k.quick || []).map(item), sections, opts)
}

// The Insert row for the row `rowKey`: Menus.MenuModel.submenu(...).
function insertRow(page, tree, layout, key, rowKey) {
    var M = Menus.MenuModel
    var kinds = kindsOf(layout, tree._rowOf(rowKey))
    var item = function(kind) {
        // After the menu has closed: the insert rebuilds the list.
        return M.action(kind.name, function() {
            Qt.callLater(function() {
                Menus.Commands.runOwn(page._actionOwner, key + ".row.insertItem",
                                      { row: rowKey, item: kind.tag })
            })
        }, true, { actionId: key + ".row.insertItem" })
    }
    return submenu(kinds, item)
}
