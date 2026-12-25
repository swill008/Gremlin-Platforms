// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library
.import "flow_text.js" as Sizes

// Where each value part sits on a box of the Binding Flow Editor's chart, and the small rules
// the in-place editors share (16 S83-S92, S324-S328; contract 3.5, 3.10). Pure: a node is one
// drawn box of flow_cull.js `nodes()`; `layout` is chart_json's `layout` (box size); `measure`
// is a function(text) -> width in chart units (FlowBox gives its own font's, so the drawing and
// the click use the same rectangles; flow_hit.js `valueAt` takes it too).
//
// A box's lines come from chart_json (`box.lines`, a control box's `binding.control.lines`): each line
// is a list of parts {text, key?, card?, shared?, cant_send?}; a part with a `key` is a value
// (a click edits it), one without is a joining word (" · ", "Switch to").
//
// The title and the rows under it are one block in the middle of the box, as much space above
// as below (question 70 a), each row at Options › Text Size's Box Details size (G10,
// flow_text.js). `measure` measures at FONT; a part's width is that, scaled to the size.

var FONT = 11           // the size `measure` measures at: today's Box Details
var MOST_LINES = 3      // the most value lines a box shows (16 S324)

// The left edge of the text: today's title x (the pill's radius * 0.6).
function leftX(layout) {
    return layout.box.h * 0.3
}

function boxLines(node) {
    if (!node)
        return []
    if (node.kind === "box")
        return (node.box && node.box.lines) || []
    return (node.binding && node.binding.control && node.binding.control.lines) || []
}

// The declared values of a box (3.1): {key, label, editor, step?, min?, max?, decimals?}.
function boxValues(node) {
    if (!node)
        return []
    if (node.kind === "box")
        return (node.box && node.box.values) || []
    return (node.binding && node.binding.control && node.binding.control.values) || []
}

// The row the first value line takes: an action box's first line is its settings line; a control
// box keeps today's own line first (3.11), so its value lines follow it (question 5 a, contract
// section 9: one line per value after today's line; a button with no Note is drawn as today).
function firstRow(node) {
    return node && node.kind === "box" ? 0 : 1
}

// The rows the box's text takes under its title: an action box's value lines, or its one
// settings line (none when it has neither); a control box's own line and its value lines.
function shownRows(node) {
    var n = Math.min(boxLines(node).length, MOST_LINES)
    if (node && node.kind === "box")
        return n > 0 ? n : (node.box && node.box.line ? 1 : 0)
    return 1 + n
}

// The height the box's rows need (G6, G10): its title and rows at the chosen sizes with the
// space round them (flow_text.js boxHeight; a control box's value rows follow its own line).
// Rust's `box_lines.rs` gives the same figure as the box's `h`; this is the floor under it, so a
// line can never be drawn past the box's bottom edge.
function rowsHeight(node, layout) {
    return Sizes.boxHeight(layout, Math.min(boxLines(node).length, MOST_LINES) + firstRow(node))
}

// A box's own height: chart_json's `h` (a box with value lines is taller, 16 S67), else the
// layout's, and never less than its rows need (rowsHeight).
function drawnHeight(node, layout) {
    var given = layout.box.h
    if (node && node.h)
        given = node.h
    else if (node && node.kind === "box" && node.box && node.box.h)
        given = node.box.h
    else if (node && node.binding && node.binding.control && node.binding.control.h)
        given = node.binding.control.h
    return Math.max(given, node ? rowsHeight(node, layout) : 0)
}

// The title's top: the text block in the middle of the box (question 70 a).
function titleY(node, layout) {
    return Sizes.blockTop(layout, shownRows(node), drawnHeight(node, layout))
}

// The top of row `row` under the title (0: the first; a control box's own line is row 0).
function rowY(node, layout, row) {
    return titleY(node, layout) + Sizes.titleH(layout) + 2 + row * Sizes.step(layout)
}

// Every part of every line as a rectangle in the box's own units:
// {line, index, key, text, x, y, w, h, editable, cantSend, shared, card}. A part that would
// pass the right edge is cut to it; one that begins past it is left out.
function partRects(node, layout, measure) {
    var lines = boxLines(node)
    var out = []
    if (!layout)
        return out
    var edge = layout.box.w - leftX(layout)
    var row0 = firstRow(node)
    var scale = Sizes.size(layout, "detail") / FONT
    var rowH = Sizes.rowH(layout)
    for (var i = 0; i < lines.length; i++) {
        var x = leftX(layout)
        var y = rowY(node, layout, i + row0)
        var parts = lines[i] || []
        for (var j = 0; j < parts.length; j++) {
            var p = parts[j]
            var text = String(p.text === undefined || p.text === null ? "" : p.text)
            var w = Math.min(Math.ceil(measure(text) * scale), edge - x)
            if (w <= 0)
                break
            out.push({ line: i, index: j, key: p.key || "", text: text, x: x, y: y, w: w, h: rowH,
                       editable: !!p.key, cantSend: !!p.cant_send, shared: p.shared || null,
                       card: !!p.card })
            x += w
        }
    }
    return out
}

// The value part under (px, py) in chart units, or null: {box: id, key, rect}. A joining word
// is not a value. The hit box is two units taller than the text, each way.
function valueAt(node, px, py, layout, measure) {
    if (!node || !layout)
        return null
    var rects = partRects(node, layout, measure)
    var lx = px - node.x
    var ly = py - node.y
    for (var i = 0; i < rects.length; i++) {
        var r = rects[i]
        if (r.editable && lx >= r.x && lx <= r.x + r.w && ly >= r.y - 2 && ly <= r.y + r.h + 2)
            return { box: node.id, key: r.key, rect: r }
    }
    return null
}

// The value's declared facts (editor, step, range, decimals), or null.
function valueMeta(node, key) {
    var list = boxValues(node)
    for (var i = 0; i < list.length; i++) {
        if (list[i].key === key)
            return list[i]
    }
    return null
}

// The keys the box shows, in the order they are drawn (Tab goes along them).
function shownKeys(node) {
    var lines = boxLines(node)
    var out = []
    for (var i = 0; i < lines.length; i++) {
        for (var j = 0; j < lines[i].length; j++) {
            var k = lines[i][j].key
            if (k && out.indexOf(k) < 0)
                out.push(k)
        }
    }
    return out
}

// The key Tab (dir 1) or Shift+Tab (dir -1) goes to from `key`, or "" at the end (3.10 d: Tab on
// the last value keeps it and closes).
function nextKey(node, key, dir) {
    var keys = shownKeys(node)
    var at = keys.indexOf(key)
    if (at < 0)
        return ""
    var to = at + (dir < 0 ? -1 : 1)
    return to >= 0 && to < keys.length ? keys[to] : ""
}

// ---- Numbers (3.10 c) -------------------------------------------------------------------------

function _num(text) {
    var n = parseFloat(String(text).replace(",", "."))
    return isNaN(n) ? 0 : n
}

// A number shown with the value's own decimals.
function formatNumber(v, decimals) {
    return Number(v).toFixed(Math.max(0, decimals === undefined ? 2 : decimals))
}

// Up and Down change by the step, Page Up and Page Down by ten steps; clamped to the range
// (3.10 c). `dir` is 1 or -1, `pages` true for Page keys. Gives the new text.
function nudge(text, meta, dir, pages) {
    // Everything is in SHOWN units: the declared step and range are stored units, times scale.
    var scale = meta && meta.scale ? Number(meta.scale) : 1
    var step = (meta && meta.step ? Number(meta.step) : 1) * scale
    var v = _num(text) + dir * step * (pages ? 10 : 1)
    if (meta && meta.min !== undefined && meta.min !== null)
        v = Math.max(Number(meta.min) * scale, v)
    if (meta && meta.max !== undefined && meta.max !== null)
        v = Math.min(Number(meta.max) * scale, v)
    // The unit stays: the text's own tail, else the declared unit.
    var tail = String(text).replace(/^\s*[-+]?[0-9]*[.,]?[0-9]*/, "")
    var unit = tail.trim() !== "" ? tail : (meta && meta.unit ? " " + meta.unit : "")
    return formatNumber(v, meta ? meta.decimals : 2) + unit
}

// The note under a number: "↑ ↓ to change by 0.1" (C-6).
function stepNote(meta) {
    var step = (meta && meta.step ? Number(meta.step) : 1) * (meta && meta.scale ? Number(meta.scale) : 1)
    return "↑ ↓ to change by " + String(parseFloat(step.toFixed(6)))
}

// ---- Words -------------------------------------------------------------------------------------

// The note a shared value gets (C-2, picture A-2): `shared` is {item, name, usedBy}.
function sharedNote(shared) {
    if (!shared)
        return ""
    var n = Number(shared.usedBy) || 1
    if (n === 1)
        return shared.name + " is used by 1 box (this one)."
    return shared.name + " is used by " + n + " boxes. Enter changes all " + n + "; Esc cancels."
}

// An invokable's answer as a refusal: "" is done; a JSON object with `refused` its sentence; any
// other JSON object is a result, not a refusal; any other text is the sentence (R3).
function refusalOf(text) {
    var t = String(text === undefined || text === null ? "" : text)
    if (!t.length)
        return ""
    try {
        var j = JSON.parse(t)
        if (j !== null && typeof j === "object")
            return typeof j.refused === "string" ? j.refused : ""
    } catch (e) {
        // not JSON: the sentence itself
    }
    return t
}

// The status bar's words while a value is open (C-5; EDIT-RULES gives the same through
// status_json; this is only the window's own fallback).
function editingWords(boxName, label) {
    return "Editing: " + boxName + " · " + label + " (Enter keeps it, Esc cancels; one Undo step)"
}

// Rows of a list that match a typed find text (3.10 b: a list of more than 12 rows has a find
// line). Case ignored; an empty text keeps every row.
var FIND_FROM = 13
function matching(choices, text) {
    var f = String(text || "").toLowerCase()
    if (!f.length)
        return choices
    var out = []
    for (var i = 0; i < choices.length; i++) {
        if (String(choices[i].text).toLowerCase().indexOf(f) >= 0)
            out.push(choices[i])
    }
    return out
}

// A row a click can pick: a not-claimed output can't be (3.6).
function pickable(choice) {
    return !!choice && choice.state !== "notClaimed"
}

// The row an arrow key goes to from `from` (-1: none yet) in `dir`, skipping rows that can't be
// picked; stays where it is at the ends.
function moveRow(choices, from, dir) {
    var i = from
    for (var n = 0; n < choices.length; n++) {
        i += dir
        if (i < 0 || i >= choices.length)
            return from
        if (pickable(choices[i]))
            return i
    }
    return from
}
