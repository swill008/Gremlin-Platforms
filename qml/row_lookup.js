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

// Whether an `enabled` test lets a row argument through: false when no row is called
// that, true when several are (the run then refuses with bad_args, which says why; a
// false "disabled" would give a wrong reason), else what test(row) says.
function ask(rows, wanted, keyOf, nameOf, test) {
    var r = lookup(rows, wanted, keyOf, nameOf)
    if (r.code === "bad_args")
        return true
    return r.row !== undefined && (test ? !!test(r.row) : true)
}

// One key for each line of a list of result lines and headings (Search, Health), as the
// array of their role maps: a heading is "heading:<groupKey>", a result line is
// "line:<groupKey>|<mode>|<input type>|<input id>|<binding>|<role>|<path>", and a line that
// repeats an earlier line's key (the same binding found twice) gets "#2", "#3". Every
// line under one device heading shares its groupKey, so the key of a line cannot be the
// groupKey alone, and a click passes this key, never a shown name.
function lineKeys(rows) {
    var out = []
    var seen = {}
    var list = rows || []
    for (var i = 0; i < list.length; i++) {
        var r = list[i] || {}
        var group = String(r.groupKey === undefined || r.groupKey === null ? "" : r.groupKey)
        var key
        if (r.rowKind !== undefined && r.rowKind !== "result") {
            key = "heading:" + group
        } else {
            var id = r.inputId === undefined ? "" : JSON.stringify(r.inputId)
            var path = r.path === undefined || r.path === null ? [] : Array.prototype.slice.call(r.path)
            key = "line:" + [group, r.mode, r.inputType, id, r.bindingIndex, r.role,
                             path.join("/")].map(function(x) {
                return x === undefined || x === null ? "" : String(x)
            }).join("|")
        }
        seen[key] = (seen[key] || 0) + 1
        out.push(seen[key] > 1 ? key + "#" + seen[key] : key)
    }
    return out
}

// The `choices` of a row argument: each row's first shown name, or its key where that name
// is empty or is also another row's (a name that fits several rows would be refused).
function choices(rows, keyOf, nameOf) {
    var list = rows || []
    var dup = duplicates(list, function(r) { return _names(r, nameOf).slice(0, 1) })
    return list.map(function(r) {
        var n = String(_names(r, nameOf)[0] === undefined ? "" : _names(r, nameOf)[0])
        var key = keyOf ? String(keyOf(r)) : ""
        return (!n.length || dup.indexOf(_fold(n)) >= 0) && key.length ? key : n
    })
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
