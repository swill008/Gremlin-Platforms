// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// 01 S146 (1), 13 S124 (T7): the one place that finds a row by what the user sees.
//
//   import "row_lookup.js" as RowLookup
//   var row = RowLookup.find(rows, wanted, keyOf, nameOf)
//
// A window's named action (the action list) matches a row by its key or by its
// shown name, without case. A key is exact: a row whose key is `wanted` is the
// answer even when another row has that text as a name. Otherwise the shown
// names are compared, and a name that fits several rows is refused, listing
// their keys, so a click never lands on "the first one". No window finds its
// rows its own way (test/parity_ui/test_row_lookup.py fails on one that does).
//
//   rows    an array of anything
//   keyOf   function(row) -> the row's key (a string; "" for none)
//   nameOf  function(row) -> the shown name, or an array of names (a row may
//           be called by its own name and by the name the user gave it)
//
// find() returns the one row or throws Error("not_found: No row called '<x>'.")
// or Error("bad_args: Several rows are called '<x>': <keys>."), which the action
// runner answers with that code. lookup() is the same without throwing: { row }
// or { error, code }, for a caller (an `enabled` test) that must not throw.
.pragma library

function _fold(text) {
    return String(text === undefined || text === null ? "" : text).trim().toLowerCase()
}

function _names(row, nameOf) {
    var n = nameOf ? nameOf(row) : ""
    return Array.isArray(n) ? n : [n]
}

// Every row the wanted text names: the rows with that key, else the rows with that
// shown name (the text of two names of one row counts that row once).
function all(rows, wanted, keyOf, nameOf) {
    var want = _fold(wanted)
    var list = rows || []
    var byKey = []
    var byName = []
    for (var i = 0; i < list.length; i++) {
        var key = keyOf ? String(keyOf(list[i])) : ""
        if (key.length && key.toLowerCase() === want) {
            byKey.push(list[i])
            continue
        }
        var names = _names(list[i], nameOf)
        for (var j = 0; j < names.length; j++) {
            if (String(names[j]).length && _fold(names[j]) === want) {
                byName.push(list[i])
                break
            }
        }
    }
    return byKey.length ? byKey : byName
}

function lookup(rows, wanted, keyOf, nameOf) {
    var hits = all(rows, wanted, keyOf, nameOf)
    if (hits.length === 1)
        return { row: hits[0] }
    if (hits.length === 0)
        return { error: "No row called '" + wanted + "'.", code: "not_found" }
    return { error: "Several rows are called '" + wanted + "': "
                    + hits.map(function(r) {
                          var key = keyOf ? String(keyOf(r)) : ""
                          return key.length ? key : String(_names(r, nameOf)[0])
                      }).join(", ") + ".",
             code: "bad_args" }
}

function find(rows, wanted, keyOf, nameOf) {
    var r = lookup(rows, wanted, keyOf, nameOf)
    if (r.error)
        throw new Error(r.code + ": " + r.error)
    return r.row
}

// 0, 1, ... n-1: the rows of a list model that has no row objects (a window finds
// "line 3" by index, and the index is the answer).
function indices(n) {
    var out = []
    for (var i = 0; i < n; i++)
        out.push(i)
    return out
}

// The names that more than one row has (without case): what a test of a whole tree
// asks, since a tree whose rows share a name has no row a click can name.
function duplicates(rows, nameOf) {
    var seen = {}
    var out = []
    var list = rows || []
    for (var i = 0; i < list.length; i++) {
        var names = _names(list[i], nameOf)
        var mine = {}
        for (var j = 0; j < names.length; j++) {
            var n = _fold(names[j])
            if (!n.length || mine[n])
                continue
            mine[n] = true
            seen[n] = (seen[n] || 0) + 1
            if (seen[n] === 2)
                out.push(n)
        }
    }
    return out
}
