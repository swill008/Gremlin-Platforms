    // LG19: a renamed control's system name comes first on the line: "Button 3 · Stick".
    var system = c.renamed && c.system_label ? c.system_label : ""
    return [system, c.device_name || "", tag]// -*- coding: utf-8; -*-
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
var WRAP_ROWS = 2       // the most rows one line takes: a longer one ends in "…" (16 S371, L24 a)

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

// A control box's own words after its device (L22): `word` ("%1's own", translated) with its
// mode's name in a mode that inherits from another (chart_json's `modes`), "" in a top-level mode.
function ownWords(node, modes, word) {
    var m = node && node.kind !== "box" && modes ? modes[node.mode] : null
    return m && m.parent ? String(word).replace("%1", m.mode) : ""
}

// A control box's own line (L21): its device, then its "as" tag, else `own` (ownWords). A renamed control
// (LG19) has its system name before its device.
function controlLine(node, own) {
    var c = node && node.kind !== "box" && node.binding ? node.binding.control : null
    if (!c)
        return ""
    var tag = c.treat_as ? c.treat_as : (own || "")
    var system = c.renamed && c.system_label ? c.system_label : ""
    return [system, c.device_name || "", tag].filter(function(t) { return t !== "" }).join(" · ")
}

// The drawn size chart_json gives an item (contract 2.5 `size` {w, h, saved}): a box's, a control
// box's (its binding's), a gate's or a central box's own; null when it gives none.
function sizeOf(node) {
    if (!node)
        return null
    // A gate (flow_cull.js gateNode()) and a central box carry their own (null: none given).
    if (node.size !== undefined)
        return node.size
    if (node.kind === "box")
        return (node.box && node.box.size) || null
    return (node.binding && node.binding.size) || null
}

// Whether the person gave the item a size (16 S96; Reset Size is offered).
function isSized(node) {
    var s = sizeOf(node)
    return !!s && !!s.saved
}

// The item's drawn width, chart units: below the chip zoom its chip's (the layout's `chip`,
// withChips(): LG6, the lines end at the chip's edges), else chart_json's `size.w`, else the
// layout's box width.
function widthOf(node, layout) {
    var c = layout.chip ? layout.chip(node) : null
    if (c)
        return c.w
    var s = sizeOf(node)
    return s && s.w > 0 ? s.w : layout.box.w
}

// The item's drawn left edge, chart units: a chip's (a folded gates chip starts at its first
// gate, withChips()), else its place.
function leftOf(node, layout) {
    var c = layout && layout.chip ? layout.chip(node) : null
    return c ? c.x : node.x
}

// The padding each side of a chip's words, px on screen (16 S102).
var CHIP_PAD = 8

// A chip's drawn width below the chip zoom (16 S102, 47 a), chart units: its words, laid out
// once at 10 px on screen (`textW` px, so 1/zoom of it in chart units), and CHIP_PAD px each
// side, or `minPad` chart units when more (a box's rounded ends). The one sum FlowBox, FlowGate
// and the canvas's lines use (LG6).
function chipWidth(textW, zoom, minPad) {
    var z = Math.max(0.01, zoom)
    return textW / z + 2 * Math.max(CHIP_PAD / z, minPad || 0)
}

// The words a box's or control box's chip shows (47 a): chart_json's `chip`, else its title.
function chipWords(node) {
    if (!node)
        return ""
    if (node.kind === "box")
        return node.box.chip || node.box.name || ""
    var c = node.binding ? node.binding.control : null
    return (node.binding && node.binding.chip) || (c ? (c.label || c.control || "") : "")
}

// The words a gate's chip shows (16 S102, 39 a): the folded chip names the path's gates in their
// order ("Mode · Claim"), a gate's own chip its title ("Mode: <mode>", "Claim", "Pause"). `g` a
// flow_cull.js gatesOf() entry.
function gateChipWords(g) {
    if (!g)
        return ""
    if (g.gate === "folded")
        return (g.names || []).map(function(n) {
            return n === "claim" ? qsTr("Claim") : n === "pause" ? qsTr("Pause") : qsTr("Mode")
        }).join(" · ")
    return g.gate === "mode" ? qsTr("Mode: %1").arg(g.mode || "") : g.gate === "pause" ? qsTr("Pause") : qsTr("Claim")
}

// The layout the lines are drawn with below the chip zoom (LG6): `layout` with `chip(node)`, the
// chip's drawn {x, w} or null, so widthOf() and leftOf() give a chip's edges and the lines and
// the snap targets end there. `layout` itself above the chip zoom (`chipOf` null).
function withChips(layout, chipOf) {
    if (!layout || !chipOf)
        return layout
    var out = {}
    for (var k in layout)
        out[k] = layout[k]
    out.chip = chipOf
    return out
}

// The height a sized item's points spread along (16 S68, 2.8): its drawn height when the person
// sized it, else the layout's box height, so an item never sized keeps today's spots.
function pointsHeight(node, layout) {
    var s = sizeOf(node)
    return s && s.saved && s.h > 0 ? s.h : layout.box.h
}

// The layout with the item's drawn width as the box width: what its text wraps to (16 S324,
// S371). The layout itself when the item is drawn at the box width (no copy, no new binding).
function layoutFor(node, layout) {
    if (!layout || !node)
        return layout
    var w = widthOf(node, layout)
    if (w === layout.box.w)
        return layout
    var out = {}
    for (var k in layout)
        out[k] = layout[k]
    out.box = { w: w, h: layout.box.h }
    return out
}

// The smallest size a handle drag gives an item (16 S-resize, 2.8): its title on one line (its
// width and the padding each side) and one title row; a central box keeps 8 units per point too.
// `title` the item's title, `measure` the drawing's text width at FONT.
function minSize(title, layout, measure, points) {
    // The title is bold: a tenth wider than `measure`'s regular text.
    var w = Math.ceil(measure(String(title || "")) * 1.1 * Sizes.size(layout, "title") / FONT + 2 * leftX(layout))
    var h = Math.ceil(Sizes.titleH(layout) + Sizes.PAD)
    return { w: Math.max(40, w), h: Math.max(24, h + 8 * (points || 0)) }
}

// The rows a gate's or a central box's line takes at its drawn width (L24, 16 S371): two when it
// passes the room between the frame's insets (10 each side), else one; none for no line. The
// line is drawn at the Small Notes size (FlowGate.qml, FlowCentralGate.qml).
function lineRows(text, w, layout, measure) {
    var t = String(text || "")
    if (t === "")
        return 0
    return Math.ceil(measure(t) * Sizes.px(layout, "note", 11) / FONT) > w - 20 ? WRAP_ROWS : 1
}

// A text's width at the Box Details size, in chart units, as a part is drawn.
function _width(text, layout, measure) {
    return Math.ceil(measure(text) * Sizes.size(layout, "detail") / FONT)
}

// The room for a row's text: from the left edge to as far from the right one.
function rowWidth(layout) {
    return layout.box.w - 2 * leftX(layout)
}

// The rows a plain line takes (the own line, a settings line): two when it passes the box's
// edge (16 S371, L24 a), drawn wrapped by its Text.
function textRows(text, layout, measure) {
    return _width(String(text || ""), layout, measure) > rowWidth(layout) ? WRAP_ROWS : 1
}

// The longest head of `text` that ends at a space and fits `room`: its length, or 0.
function _headFitting(text, room, layout, measure) {
    for (var k = text.length - 1; k > 0; k--) {
        if (text.charAt(k) === " " && _width(text.slice(0, k), layout, measure) <= room)
            return k + 1
    }
    return 0
}

// A value line's parts on rows (16 S371, L24 a): one row when it fits; else what fits stays on
// the first row, broken at a space or a part's end, and the rest goes on the second, cut at the
// box's edge when it needs more ("…", the box's tool tip holds the part whole). Each row is a
// list of pieces {index (the part's), text, whole (the part's own text)}.
function wrapLine(parts, layout, measure) {
    var room = rowWidth(layout)
    var rows = [[]]
    var x = 0
    for (var j = 0; j < parts.length; j++) {
        var p = parts[j]
        var whole = String(p.text === undefined || p.text === null ? "" : p.text)
        var w = _width(whole, layout, measure)
        if (rows.length === WRAP_ROWS || x + w <= room) {
            rows[rows.length - 1].push({ index: j, text: whole, whole: whole })
            x += w
            continue
        }
        var rest = whole
        var k = _headFitting(whole, room - x, layout, measure)
        if (k > 0) {
            rows[0].push({ index: j, text: whole.slice(0, k).replace(/\s+$/, ""), whole: whole })
        } else if (x === 0) {
            // Its first word alone is wider than the box: it stays, cut at the edge.
            rows[0].push({ index: j, text: whole, whole: whole })
            x += w
            continue
        }
        if (k > 0)
            rest = whole.slice(k)
        // A joining word (" · ") at the break goes: the new row is the join.
        rest = p.key ? rest.replace(/^\s+/, "") : rest.replace(/^[\s·]+/, "")
        var first = rows[0]
        if (first.length && !parts[first[first.length - 1].index].key
                && first[first.length - 1].text.replace(/[\s·]/g, "") === "")
            first.pop()
        rows.push([])
        x = 0
        if (rest !== "") {
            rows[1].push({ index: j, text: rest, whole: whole })
            x = _width(rest, layout, measure)
        }
    }
    return rows.filter(function(r, i) { return i === 0 || r.length > 0 })
}

// The row the first value line takes: an action box's first line is its settings line; a control
// box keeps today's own line first (3.11), so its value lines follow it (question 5 a, contract
// section 9: one line per value after today's line; a button with no Note is drawn as today);
// that line takes two rows when it wraps (16 S371).
function firstRow(node, layout, measure, own) {
    if (!node || node.kind === "box")
        return 0
    return layout && measure ? textRows(controlLine(node, own), layoutFor(node, layout), measure) : 1
}

// The rows of a box with one row per line, as Rust counts them before the screen measures
// (`box_lines.rs`): an action box's lines (one for none), a control box's own line and its value
// lines.
function ownRows(node) {
    var n = Math.min(boxLines(node).length, MOST_LINES)
    return node && node.kind === "box" ? Math.max(n, 1) : 1 + n
}

// The rows Rust gave the box once its lines wrapped (chart_json's `rows`), or 0.
function givenRows(node) {
    if (!node)
        return 0
    if (node.kind === "box")
        return (node.box && node.box.rows) || 0
    return (node.binding && node.binding.control && node.binding.control.rows) || 0
}

// The rows a box's lines take under its title once wrapped at the chosen sizes (16 S371, L24 a):
// what the canvas tells the editor (`flowEditor.measuredRows`), so the layout gives the box
// their height and the rows below keep clear of it.
function neededRows(node, layout, measure, own) {
    layout = layoutFor(node, layout)
    var lines = boxLines(node)
    if (node && node.kind === "box" && !lines.length)
        return node.box && node.box.line ? textRows(node.box.line, layout, measure) : 0
    var n = firstRow(node, layout, measure, own)
    for (var i = 0; i < Math.min(lines.length, MOST_LINES); i++)
        n += wrapLine(lines[i] || [], layout, measure).length
    return n
}

// The rows the box's text takes under its title: an action box's value lines, or its one
// settings line (none when it has neither); a control box's own line and its value lines; more
// once Rust has the rows its wrapped lines need (givenRows), and with `measure` (and a control
// box's `own` words) never fewer than they take wrapped (neededRows), so a line is never drawn
// past the box's bottom edge before Rust has the rows.
function shownRows(node, layout, measure, own) {
    var n = Math.min(boxLines(node).length, MOST_LINES)
    var rows = node && node.kind === "box" ? (n > 0 ? n : (node.box && node.box.line ? 1 : 0)) : 1 + n
    rows = Math.max(rows, givenRows(node))
    if (node && layout && measure)
        rows = Math.max(rows, neededRows(node, layout, measure, own))
    return rows
}

// The height the box's rows need (G6, G10): its title and rows at the chosen sizes with the
// space round them (flow_text.js boxHeight). Rust's `box_lines.rs` gives the same figure as the
// box's `h`; this is the floor under it, so a line can never be drawn past the box's bottom edge.
function rowsHeight(node, layout, measure, own) {
    return Sizes.boxHeight(layout, shownRows(node, layout, measure, own))
}

// A box's own height: chart_json's `h` (a box with value lines is taller, 16 S67), else the
// layout's, and never less than its rows need (rowsHeight).
function drawnHeight(node, layout, measure, own) {
    // A height the person gave (16 S96): kept even when the lines need more; the last shown
    // line is cut ("…", partRects()).
    var s = sizeOf(node)
    if (s && s.saved && s.h > 0)
        return s.h
    var given = layout.box.h
    if (node && node.h)
        given = node.h
    else if (node && node.kind === "box" && node.box && node.box.h)
        given = node.box.h
    else if (node && node.binding && node.binding.control && node.binding.control.h)
        given = node.binding.control.h
    return Math.max(given, node ? rowsHeight(node, layout, measure, own) : 0)
}

// The title's top: the text block in the middle of the box (question 70 a).
function titleY(node, layout, measure, own) {
    var rows = shownRows(node, layout, measure, own)
    // A height the person gave: the block in its middle, its title never above the top padding.
    if (isSized(node) && sizeOf(node).h > 0)
        return Math.max(Sizes.PAD / 2 - 2, Sizes.blockTop(layout, rows, sizeOf(node).h))
    return Sizes.blockTop(layout, rows, Math.max(drawnHeight(node, layout), Sizes.boxHeight(layout, rows)))
}

// The top of row `row` under the title (0: the first; a control box's own line is row 0).
function rowY(node, layout, row, measure, own) {
    return titleY(node, layout, measure, own) + Sizes.titleH(layout) + 2 + row * Sizes.step(layout)
}

// Every part of every line as a rectangle in the box's own units:
// {line, index, key, text, whole, x, y, w, h, editable, cantSend, shared, card}, each line on
// its rows (wrapLine): a part broken at the row's end is two rectangles of the same key. A part
// that would pass the right edge is cut to it; one that begins past it is left out. `own` is a
// control box's own words (ownWords).
function partRects(node, layout, measure, own) {
    var lines = boxLines(node)
    var out = []
    if (!layout)
        return out
    var bottom = drawnHeight(node, layout, measure, own)
    layout = layoutFor(node, layout)
    var edge = layout.box.w - leftX(layout)
    var row = firstRow(node, layout, measure, own)
    var rowH = Sizes.rowH(layout)
    var top = rowY(node, layout, 0, measure, own)
    for (var i = 0; i < lines.length; i++) {
        var parts = lines[i] || []
        var rows = wrapLine(parts, layout, measure)
        for (var r = 0; r < rows.length; r++) {
            var x = leftX(layout)
            var y = top + row * Sizes.step(layout)
            // A height the person gave that is less than the lines need: the rows past the
            // bottom are left out (the box's tool tip holds them whole).
            if (y + rowH > bottom)
                return out
            for (var j = 0; j < rows[r].length; j++) {
                var piece = rows[r][j]
                var p = parts[piece.index]
                var w = Math.min(_width(piece.text, layout, measure), edge - x)
                if (w <= 0)
                    break
                out.push({ line: i, index: piece.index, key: p.key || "", text: piece.text, whole: piece.whole,
                           x: x, y: y, w: w, h: rowH, editable: !!p.key, cantSend: !!p.cant_send,
                           shared: p.shared || null, card: !!p.card })
                x += w
            }
            row++
        }
    }
    return out
}

// The value part under (px, py) in chart units, or null: {box: id, key, rect}. A joining word
// is not a value. The hit box is two units taller than the text, each way.
function valueAt(node, px, py, layout, measure, own) {
    if (!node || !layout)
        return null
    var rects = partRects(node, layout, measure, own)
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
