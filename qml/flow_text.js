// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library

// The Binding Flow Editor's map text at Options › Text Size's sizes, and where a box's text
// block sits (G10, question 70 a). Pure: `layout` is chart_json's `layout`; its `text` is
// {title, detail, label, note}, each kind's size in chart units (Rust's
// `flow_editor_window/text_sizes.rs` keeps them and counts the same box heights). With no
// `layout.text` every kind is today's size.
//
// The four kinds: box titles ("Map to vJoy"), box details ("vJoy 2 · X Axis", "Treat as Axis"),
// point labels ("single", "short") and small notes ("claimed: VKBsim Gladiator EVO R", the live
// words under a box). A text drawn today at another size of its kind (a 9 px shared mark among
// the 10 px notes) keeps its share of the kind's size (`px`).

// Today's sizes: the defaults (Rust's `KINDS`).
var DEFAULTS = { title: 13, detail: 11, label: 10, note: 10 }

// Options › Switch the Map to the Control You Move (question 68 a), a program setting.
var FOLLOW_SWITCH = "flow-editor-follow-switch"

// Options › Text Size's submenus, in order: each kind's program setting and the sizes it offers,
// today's among them (Rust's `text_sizes.rs` `KINDS`; test_flow_text_sizes.py keeps them equal).
var KINDS = [
    { name: "title", key: "flow-editor-text-title", title: "Box Titles", sizes: [10, 11, 12, 13, 14, 16, 18] },
    { name: "detail", key: "flow-editor-text-detail", title: "Box Details", sizes: [9, 10, 11, 12, 13, 14, 16] },
    { name: "label", key: "flow-editor-text-label", title: "Point Labels", sizes: [8, 9, 10, 11, 12, 14] },
    { name: "note", key: "flow-editor-text-note", title: "Small Notes", sizes: [8, 9, 10, 11, 12, 14] }
]

// The kind named `name`, or null.
function kind(name) {
    for (var i = 0; i < KINDS.length; i++) {
        if (KINDS[i].name === name)
            return KINDS[i]
    }
    return null
}

// A size's row in its submenu: "13 (default)" for today's.
function sizeText(k, s) {
    return s === DEFAULTS[k.name] ? s + " (default)" : String(s)
}

// The editor's Options menu settings now (its `optionsJson`, by key), or {} when it has none.
function options(editor) {
    try {
        return JSON.parse(String(editor && editor.optionsJson || "{}")) || {}
    } catch (e) {
        return {}
    }
}

// Switch the Map to the Control You Move: on unless the editor says it is off.
function followSwitch(editor) {
    return options(editor)[FOLLOW_SWITCH] !== false
}

// The chosen size of a kind: the editor's, else today's.
function chosen(editor, k) {
    var s = Number(options(editor)[k.key])
    return s > 0 ? s : DEFAULTS[k.name]
}

// The space round a box's text block, top and bottom together (today's one-row box, 56, less
// its title, 17, and its row, 16).
var PAD = 23

// A kind's size on the chart now, by its name ("title", "detail", "label", "note").
function size(layout, name) {
    var s = layout && layout.text ? Number(layout.text[name]) : 0
    return s > 0 ? s : DEFAULTS[name]
}

// A text drawn at `today` px among `kind`'s, at the chosen size (today's px at the default).
function px(layout, name, today) {
    return today * size(layout, name) / DEFAULTS[name]
}

// The title line's height (13: 17, today's).
function titleH(layout) {
    return Math.ceil(size(layout, "title") * 17 / 13)
}

// One row of details (11: 14, today's) and the step from one row's top to the next's (16).
function rowH(layout) {
    return Math.ceil(size(layout, "detail") * 14 / 11)
}

function step(layout) {
    return rowH(layout) + 2
}

// The title and `rows` rows under it as one block.
function blockHeight(layout, rows) {
    return titleH(layout) + Math.max(rows, 0) * step(layout)
}

// A box with its title and `rows` rows (at least one): the block and the space round it, never
// less than the layout's box height (the points stay where it puts them). Rust's `box_h`.
function boxHeight(layout, rows) {
    return Math.max(layout.box.h, blockHeight(layout, Math.max(rows, 1)) + PAD)
}

// The block's top in a box `h` high: as much space above it as below (question 70 a).
function blockTop(layout, rows, h) {
    return (h - blockHeight(layout, rows)) / 2
}
