// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library
.import "commands.js" as Commands

// Builds what a ContextMenu shows. A menu is
//   { kind, title, header, quick, sections }
// kind      the kind of thing clicked; the menu reopens the section last used
//           for it
// title     the bold first line (what was clicked); empty for none
// header    small buttons beside the title, e.g. Undo and Redo:
//           [{ label, enabled, run, actionId }]
// quick     the most used rows, always shown
// sections  collapsible groups of rows, one open at a time
//
// Rows (each builder returns null when the row has nothing to do here, and
// null rows and empty sections are dropped):
//   action  a command to run; closes the menu
//   toggle  on or off; the menu stays open
//   choice  a row of values as small buttons; the menu stays open
//   number  a value to type (optionally with ‹ › steps and a button)
//   entry   text to type, Enter applies it
//   submenu a row that opens more rows in place: its own quick rows and
//           collapsible sections, built like a menu's (submenu()); only a
//           quick row of a menu can be one, and it runs nothing itself
//   separator  a thin divider line between groups of rows (separator()); not a row: it
//           can't be selected or run, has no action, and is dropped at the start, the
//           end and where two meet
//
// Every row takes opts.actionId (13 S119, S127): the declared action its click runs (the
// window's or page's action list, or a main-menu command id); the menu's row gives it to
// window.read as "action".

function _clean(items) {
    return (items || []).filter(function(it) { return !!it })
}

function menu(kind, title, quick, sections, header) {
    return {
        kind: kind || "",
        title: title || "",
        header: _clean(header),
        quick: _clean(quick),
        sections: _clean(sections)
    }
}

// A collapsible group; null when none of its rows apply.
function section(key, title, items) {
    var rows = _clean(items)
    return rows.length ? { key: key, title: title, items: rows } : null
}

function _on(enabled) {
    return enabled === undefined ? true : !!enabled
}

// opts: danger (red text, for deletes), hint (shown on the right, e.g. a
// shortcut), keepOpen (the menu stays open after it runs), tip (a hover
// tooltip saying what it does), shownOff (shown greyed out even where
// unavailable items are hidden, so its tip can say why), actionId.
function action(text, run, enabled, opts) {
    var o = opts || {}
    return {
        kind: "action", text: text, run: run, enabled: _on(enabled),
        danger: !!o.danger, hint: o.hint || "", keepOpen: !!o.keepOpen,
        tip: o.tip || "", shownOff: !!o.shownOff, actionId: o.actionId || ""
    }
}

// opts: actionId.
function toggle(text, checked, run, enabled, opts) {
    var o = opts || {}
    return { kind: "toggle", text: text, checked: !!checked, run: run, enabled: _on(enabled),
             actionId: o.actionId || "" }
}

// values and labels: the choices (labels default to the values). current: the
// chosen value, or a function(value) -> bool. set: function(value). opts: actionId.
function pick(text, values, labels, current, set, enabled, opts) {
    var o = opts || {}
    var choices = []
    for (var i = 0; i < values.length; i++) {
        var v = values[i]
        var on = typeof current === "function" ? !!current(v) : v === current
        choices.push({ value: v, text: labels ? labels[i] : String(v), checked: on })
    }
    return { kind: "choice", text: text, options: choices, run: set, enabled: _on(enabled),
             actionId: o.actionId || "" }
}

// opts: step (shows ‹ › buttons), go (a button that runs with the value, e.g.
// "Add"; without it Enter applies the typed value), integer, closeOnGo, actionId.
function number(text, value, min, max, suffix, set, enabled, opts) {
    var o = opts || {}
    return {
        kind: "number", text: text, value: value, min: min, max: max,
        suffix: suffix || "", run: set, enabled: _on(enabled),
        step: o.step || 0, go: o.go || "", integer: !!o.integer, closeOnGo: !!o.closeOnGo,
        actionId: o.actionId || ""
    }
}

// Text to type; Enter runs it. opts: placeholder, keepOpen, tip (a hover tooltip, a greyed
// row's reason), shownOff (shown greyed out where unavailable items are hidden), actionId.
function entry(text, run, enabled, opts) {
    var o = opts || {}
    return {
        kind: "entry", text: text, run: run, enabled: _on(enabled),
        placeholder: o.placeholder || "", keepOpen: !!o.keepOpen,
        tip: o.tip || "", shownOff: !!o.shownOff, actionId: o.actionId || ""
    }
}

// A row that opens more rows below it (16 S134, the row menu's Insert): `quick`
// rows and `sections` as menu() takes them. opts: enabled (default on; off when
// it holds no rows), actionId, noAction (why the row itself runs nothing: its
// own rows carry the actions).
function submenu(text, quick, sections, opts) {
    var o = opts || {}
    var rows = _clean(quick)
    var groups = _clean(sections)
    return {
        kind: "submenu", text: text, quick: rows, sections: groups,
        enabled: _on(o.enabled) && (rows.length > 0 || groups.length > 0),
        actionId: o.actionId || "",
        noAction: o.noAction || "Only opens its submenu; each row has its own action."
    }
}

// A divider line between groups of rows (15 S51). Not a row: no action, never selected.
function separator() {
    return { kind: "separator" }
}

// A program-wide command as a row, with its shortcut on the right; null when
// it is hidden now. text: a different name for this menu.
function command(id, text) {
    var c = Commands.get(id)
    if (!c || !Commands.isVisible(id))
        return null
    if (Commands.isCheckable(id))
        return toggle(text || c.text, Commands.isChecked(id), function() { Commands.trigger(id, "menu-item") },
                      Commands.isEnabled(id), { actionId: id })
    return action(text || c.text, function() { Commands.trigger(id, "menu-item") }, Commands.isEnabled(id),
                  { hint: c.shortcut || "", actionId: id })
}

// The section last opened for each kind of thing, for this session, shared
// by every context menu.
var _last = {}

function lastSection(kind) {
    return _last[kind] || ""
}

function rememberSection(kind, key) {
    _last[kind] = key
}
