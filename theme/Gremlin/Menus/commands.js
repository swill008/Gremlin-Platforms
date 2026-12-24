// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library
.import "../../../qml/confirm.js" as ConfirmLib
.import "../../../qml/row_lookup.js" as RowLookup

// Every program-wide command, defined once: its name, shortcut, where it sits
// in the menus and when it can be used. The menu bar, the shortcuts and the
// command palette are all built from this list, so a command is available in
// all of them or in none.
//
// A command:
//   id        unique, e.g. "file.save"
//   text      what menus and the palette show
//   group     the palette's grouping, e.g. "File" (usually the menu's name)
//   shortcut  optional key sequence, e.g. "Ctrl+S"; shown in menus
//   keywords  optional extra words the palette matches
//   run       function(args): args is undefined when the caller passes none
//   optional  optional [names] of the arguments run reads when a caller gives them
//   enabled   optional function() -> bool (default: always)
//   visible   optional function() -> bool (default: always)
//   checked   optional function() -> bool, for on/off commands
//   palette   false keeps it out of the palette (default: listed)
//   owner     who defined it, so a closing page can take its commands away

var _order = []
var _byId = {}

function define(spec) {
    if (!spec || !spec.id)
        return
    if (!_byId[spec.id])
        _order.push(spec.id)
    _byId[spec.id] = spec
}

// Defines a list of commands for one owner (a window or a page).
function defineAll(specs, owner) {
    for (var i = 0; i < specs.length; i++) {
        var s = specs[i]
        if (owner !== undefined)
            s.owner = owner
        define(s)
    }
}

// Takes away every command and action an owner defined.
function removeOwner(owner) {
    _removeOwnerActions(owner)
    var keep = []
    for (var i = 0; i < _order.length; i++) {
        var c = _byId[_order[i]]
        if (c && c.owner === owner)
            delete _byId[_order[i]]
        else
            keep.push(_order[i])
    }
    _order = keep
}

function clear() {
    _order = []
    _byId = {}
    _windows = []
    _actions = {}
}

function get(id) {
    return _byId[id] || null
}

function all() {
    var out = []
    for (var i = 0; i < _order.length; i++)
        out.push(_byId[_order[i]])
    return out
}

function _call(fn, fallback) {
    if (typeof fn !== "function")
        return fallback
    try {
        return !!fn()
    } catch (e) {
        return false
    }
}

function isVisible(id) {
    var c = get(id)
    return !!c && _call(c.visible, true)
}

function isEnabled(id) {
    var c = get(id)
    return !!c && _call(c.enabled, true)
}

// Shown and usable now: what menus show and the palette lists.
function isAvailable(id) {
    return isVisible(id) && isEnabled(id)
}

function isChecked(id) {
    var c = get(id)
    return !!c && _call(c.checked, false)
}

function isCheckable(id) {
    var c = get(id)
    return !!c && typeof c.checked === "function"
}

function textOf(id) {
    var c = get(id)
    return c ? c.text : ""
}

function shortcutOf(id) {
    var c = get(id)
    return c && c.shortcut ? c.shortcut : ""
}

// Runs a command if it can be used now. Returns whether it ran. kind says what the user
// used, for the User actions row of Trace (01 S227): "button" (the default), "menu-item" or
// "shortcut"; a checkable command is a "select". args go to the command's run (undefined
// from the menus, shortcuts and palette; {} from runAction when the caller passes none). Returns false when
// the command can't be used now, the run's answer when it is an object with a string error
// and a string code, else true (a run that answers "" reads as ran).
function trigger(id, kind, args) {
    var c = get(id)
    if (!c || !isAvailable(id))
        return false
    if (_userTrace !== null && _userTrace.active()) {
        var owner = String(c.owner || "main")
        var w = _windowOf(_tokenOfOwner(owner))
        _used(w ? _titleOf(w.win) : owner, isCheckable(id) ? "select" : (kind || "button"), id, textOf(id))
    }
    var r = c.run(args)
    if (r && typeof r === "object" && typeof r.error === "string" && typeof r.code === "string")
        return r
    return true
}

// Commands that have a shortcut, for the window to bind.
function withShortcuts() {
    return all().filter(function(c) { return !!c.shortcut })
}

// How well a command matches what was typed: every word must appear in its
// name, group or keywords; a match at the start of the name ranks first.
function _score(c, words) {
    var name = String(c.text).toLowerCase()
    var hay = (name + " " + String(c.group || "") + " " + String(c.keywords || "")).toLowerCase()
    var score = 0
    for (var i = 0; i < words.length; i++) {
        var at = hay.indexOf(words[i])
        if (at < 0)
            return -1
        if (name.indexOf(words[i]) === 0)
            score += 3
        else if (name.indexOf(" " + words[i]) >= 0 || name.indexOf(words[i]) >= 0)
            score += 2
        else
            score += 1
    }
    return score
}

// The palette's list: available commands matching the text, best first;
// everything (in menu order) when the text is empty. owners: only the
// commands of these owners (a window's own), or all when empty.
function search(text, owners) {
    var words = String(text || "").toLowerCase().split(/\s+/).filter(Boolean)
    var out = []
    var list = all()
    for (var i = 0; i < list.length; i++) {
        var c = list[i]
        if (c.palette === false || !isAvailable(c.id))
            continue
        if (owners && owners.length && owners.indexOf(c.owner) < 0)
            continue
        var s = words.length ? _score(c, words) : 0
        if (s >= 0)
            out.push({ cmd: c, score: s, at: i })
    }
    out.sort(function(a, b) { return b.score - a.score || a.at - b.at })
    return out.map(function(r) { return r.cmd })
}

// Commands for every row of a menu (and its submenus) that is not already a
// command: a window with its own menus lists them in the palette this way.
// The commands hold the rows, so the window takes them away again
// (removeOwner) when the palette closes and when it closes itself.
function defineFromMenu(menu, owner, path) {
    if (!menu)
        return
    if (typeof menu.beforeShow === "function")
        menu.beforeShow()
    for (var i = 0; i < menu.count; i++) {
        var item = menu.itemAt(i)
        // Separators have no text.
        if (!item || item.text === undefined || !String(item.text).length)
            continue
        if (item.subMenu) {
            defineFromMenu(item.subMenu, owner, path.concat([item.text]))
            continue
        }
        if ((item.command && item.command.length) || item.inPalette === false)
            continue
        _defineRow(item, owner, path, i)
    }
}

function _defineRow(item, owner, path, at) {
    var group = path.join(" › ")
    define({
        id: owner + ":" + group + "/" + at + "/" + item.text,
        text: String(item.text),
        group: group,
        shortcut: item.hint || "",
        owner: owner,
        enabled: function() { return item.enabled },
        visible: function() { return item.shown !== false },
        checked: item.checkable ? function() { return item.checked } : undefined,
        run: function() {
            // As a click does: a check row flips before it reports.
            if (item.checkable)
                item.toggle()
            item.triggered()
        }
    })
}

// ---- the one action list (13 S118-S127) ---------------------------------------------
//
// Every window, page, action editor and plugin window declares the actions of its
// buttons, menu items and links here when it loads, and takes them away when it closes
// (its owner). An action's run is the same function its control's click calls, so a
// click and the control API's action.run can't drift. The main window's menu commands
// above are its entries in the same list.
//
//   _actions = Commands.openWindow(win, "library")        // Component.onCompleted
//   Commands.defineActions(_actions, [ { id: "library.delete", text: "Delete", ... } ])
//   onClicked: Commands.runOwn(_actions, "library.delete", { row: model.name })
//   Commands.closeWindow(_actions)                         // onClosing / onDestruction
//
// An action (what a window writes):
//   id          "<window>.<verb>[.<object>]" (S120), unique in its window
//   text        what the control shows
//   page        optional: the main window page it belongs to
//   args        optional [{ name, type: string|int|number|bool|choice|object|value,
//               required, about, choices: array or function() -> array }]
//               (value: text, a number, true or false, or an object; 13 S121)
//   enabled     optional function(args) -> bool (default: always)
//   reason      optional function(args) -> sentence, when not enabled
//   destructive true when its click asks a question (S123); undoable as the question says
//   checked     optional function() -> bool, for on/off actions only
//   shortcut    optional key sequence a Shortcut element reuses (S125)
//   visible     optional function() -> bool: whether its control shows now (a window's own
//               Undo hidden while empty); listed as visible when declared
//   run         function(args) -> result (the click's own function)
//
// A run that finds a bad row or value throws Commands.fail(code, sentence), or returns
// {error: sentence, code}: the control API answers that code (not_found, bad_args,
// not_ready, refused) with the sentence.
//
// A window's own menu item for one of its actions sets actionId (and its own shown /
// enabled bindings) and calls runOwn on triggered; `command:` is for the main menu's
// commands only (ThemedMenuItem.refresh reads those).
//
// A window's own question box (not Confirm.ask) joins confirm: true this way: before
// opening it, `var a = Confirm.takeAutoYes(title)`; "yes" (or "discard") means answer it
// now without opening; otherwise open it and call Confirm.noteOpen(box, host, title),
// and Confirm.noteClosed(box) when it closes.

var _windows = []       // [{ token, key, win }] in the order they opened
var _actions = {}       // token -> [action] (each with its owner)
var _nextToken = 1
var _opener = null      // function(name) -> bool or {error, code}: opens a closed window (window_registry)
var _questions = null   // confirm.js, handed over by the bridge (S123)

// A window opened: its owner token. win is the QML Window (its title is read live);
// key is its stable key (S120). Two open copies of one window get separate tokens.
function openWindow(win, key) {
    var token = "w" + (_nextToken++)
    _windows.push({ token: token, key: String(key || ""), win: win })
    _actions[token] = []
    return token
}

// The window closed: it and every action of it and of its pages go. Twice does nothing.
function closeWindow(token) {
    for (var i = 0; i < _windows.length; i++) {
        if (_windows[i].token === token) {
            _windows.splice(i, 1)
            break
        }
    }
    delete _actions[token]
}

// The token of an open window object ("" when it declared none): a message box finds
// the window it shows in this way.
function tokenOf(win) {
    for (var i = 0; i < _windows.length; i++) {
        if (_windows[i].win === win)
            return _windows[i].token
    }
    return ""
}

// The token of the window an item sits in: the first ancestor (or the item) that is a
// registered window or its contentItem; "" when none. It walks `parent` only (an item made
// by a Loader or createObject has its parent before it completes) and never reads
// Window.window, so an item with no window yet answers "". A form inside the Binding Flow
// Editor's box dialog finds the editor window in this way (13 S167).
function tokenOfItem(item) {
    for (var p = item; p; p = p.parent) {
        for (var i = 0; i < _windows.length; i++) {
            var w = _windows[i].win
            if (!w)
                continue
            if (w === p || w.contentItem === p)
                return _windows[i].token
        }
    }
    return ""
}

// What an action's run answers to say "not now": {actionRefused: true, reason}. runAction
// shows it as {ran: false, reason}; runOwn returns it as it is (the editor's own runs).
function refused(sentence) {
    return { actionRefused: true, reason: String(sentence) }
}

function _tokenOfOwner(owner) {
    return String(owner || "").split("/")[0]
}

function _windowOf(token) {
    for (var i = 0; i < _windows.length; i++) {
        if (_windows[i].token === token)
            return _windows[i]
    }
    return null
}

// Adds a window's (owner: its token) or a page's (owner: token + "/" + page) actions.
function defineActions(owner, specs) {
    var token = _tokenOfOwner(owner)
    var list = _actions[token]
    var w = _windowOf(token)
    if (!list || !w)
        throw new Error("defineActions: no open window '" + owner + "'")
    for (var i = 0; i < specs.length; i++) {
        var s = specs[i]
        if (!s || !s.id)
            throw new Error("defineActions: an action has no id in '" + w.key + "'")
        if (_findAction(token, s.id) || (_menuCommand(w, s.id) !== null))
            throw new Error("defineActions: two actions called '" + s.id + "' in '" + w.key + "'")
        var a = {}
        for (var k in s)
            a[k] = s[k]
        a.owner = String(owner)
        list.push(a)
    }
}

function _removeOwnerActions(owner) {
    var token = _tokenOfOwner(owner)
    var list = _actions[token]
    if (!list)
        return
    _actions[token] = list.filter(function(a) { return a.owner !== owner })
}

function _findAction(token, id) {
    // A page passes its owner ("w3/logical"); a window its token ("w3").
    var list = _actions[_tokenOfOwner(token)] || []
    for (var i = 0; i < list.length; i++) {
        if (list[i].id === id)
            return list[i]
    }
    return null
}

// The menu commands are the main window's entries (owner "main"; the plugin commands of
// its Plugins menu, owner "plugins", too, as Main.qml's command list has them).
function _isMenuOwnerOf(w, owner) {
    return owner === w.key || (w.key === "main" && owner === "plugins")
}

function _menuCommand(w, id) {
    var c = _byId[id]
    return c && _isMenuOwnerOf(w, c.owner) ? c : null
}

function _menuCommands(w) {
    return all().filter(function(c) {
        return _isMenuOwnerOf(w, c.owner) && _call(c.visible, true)
    })
}

// A run's way to answer a bad row or value (S122, S124).
function fail(code, sentence) {
    return { actionError: true, code: String(code), message: String(sentence) }
}

// S124: the row called wanted (its shown name, any case; or its key) among items.
// nameOf(item) -> shown name; keyOf optional. Throws fail() when none or several match.
// This is row_lookup.js (13 S124, T7), the one lookup: a key is exact and beats a name that
// spells the same, and a name that fits several rows is refused with their keys listed.
function matchRow(items, wanted, nameOf, keyOf) {
    var r = RowLookup.lookup(items, wanted, keyOf || null, nameOf)
    if (r.error)
        throw fail(r.code, r.error)
    return r.row
}

// For the bridge: the function that opens a closed window by its title (or key) and
// whether it did (the window registry hands it over).
function setWindowOpener(fn) {
    _opener = typeof fn === "function" ? fn : null
}

// For the bridge: confirm.js (autoYes, takeAnswered, clearAutoYes, seq,
// openSince).
function setQuestions(q) {
    _questions = q || null
}

// A plugin window's question (01 S140, 13 S123): the program's one confirm box, so a click
// opens it and action.run's confirm: true answers it. Same options as Confirm.ask; returns
// the open box, or null when it was answered at once.
function ask(host, options) {
    return ConfirmLib.ask(host, options)
}

function _fold(text) {
    return String(text || "").trim().toLowerCase()
}

// A window answers to its shown title (also without the unsaved mark) and to its key
// (S120), so action.list can name a window it has just opened by its key.
function _names(w) {
    var title = _fold(w.win ? w.win.title : "")
    var out = []
    if (title.length)
        out.push(title)
    if (title.indexOf("* ") === 0)
        out.push(title.substring(2).trim())
    if (w.key)
        out.push(_fold(w.key))
    return out
}

// The open window called wanted, as the window calls match titles (S6): exact (also
// without the unsaved mark), else the one title starting with it; a shown one first.
function _findWindowObj(wanted) {
    var want = _fold(wanted)
    if (!want.length)
        return { error: "Name the window.", code: "bad_args" }
    var exact = _windows.filter(function(w) { return _names(w).indexOf(want) >= 0 })
    if (!exact.length) {
        exact = _windows.filter(function(w) {
            return _names(w).some(function(n) { return n.indexOf(want) === 0 })
        })
    }
    var shown = exact.filter(function(w) { return !w.win || w.win.visible !== false })
    var found = shown.length ? shown : exact
    if (found.length === 1)
        return { w: found[0] }
    if (!found.length)
        return null
    return { error: found.length + " windows match '" + wanted + "': "
        + found.map(function(w) { return "'" + w.win.title + "'" }).join(", ") + ".",
        code: "not_found" }
}

// The window, opened first when it is closed (S119).
function _findOrOpen(wanted) {
    var found = _findWindowObj(wanted)
    if (found)
        return found
    if (_opener) {
        var opened = false
        try {
            opened = _opener(String(wanted))
        } catch (e) {
            opened = false
        }
        // An opener that cannot open the window now answers {error, code} (13 S161).
        if (opened && typeof opened === "object" && typeof opened.error === "string")
            return { error: opened.error, code: String(opened.code || "not_ready") }
        if (opened) {
            found = _findWindowObj(wanted)
            if (found)
                return found
            return { error: "The window '" + wanted + "' is opening; ask again in a moment.",
                     code: "not_ready" }
        }
    }
    return { error: "No window called '" + wanted + "'.", code: "not_found" }
}

function _ask(fn, args, fallback) {
    if (typeof fn !== "function")
        return fallback
    try {
        return fn(args || {})
    } catch (e) {
        return fallback
    }
}

function _choicesOf(arg) {
    var c = typeof arg.choices === "function" ? _ask(arg.choices, {}, []) : arg.choices
    return Array.isArray(c) ? c.map(function(v) { return String(v) }) : null
}

function _argsOf(a) {
    var out = []
    var list = a.args || []
    for (var i = 0; i < list.length; i++) {
        var arg = list[i]
        var row = { name: String(arg.name), type: String(arg.type || "string"),
                    required: !!arg.required, about: String(arg.about || "") }
        var choices = _choicesOf(arg)
        if (choices)
            row.choices = choices
        out.push(row)
    }
    return out
}

function _pageOf(a) {
    if (a.page)
        return String(a.page)
    var parts = String(a.owner || "").split("/")
    return parts.length > 1 && parts[1] !== "message" ? parts[1] : ""
}

function _record(w, a) {
    var r = { id: a.id, text: String(a.text || ""), window: w.key, args: _argsOf(a) }
    var page = _pageOf(a)
    if (page.length)
        r.page = page
    r.enabled = !!_ask(a.enabled, {}, true)
    if (!r.enabled) {
        var why = _ask(a.reason, {}, "")
        r.reason = why ? String(why) : "It can't be used now."
    }
    r.destructive = !!a.destructive
    r.undoable = !!a.undoable
    if (typeof a.checked === "function")
        r.checked = !!_ask(a.checked, {}, false)
    if (a.shortcut)
        r.shortcut = String(a.shortcut)
    if (a.visible !== undefined)
        r.visible = !!_ask(a.visible, {}, true)
    return r
}

// A menu command's optional arguments, listed as optional text arguments (13 S121).
function _optionalArgs(c) {
    return (c.optional || []).map(function(n) {
        return { name: String(n), type: "string", required: false }
    })
}

function _commandRecord(w, c) {
    var r = { id: c.id, text: String(c.text || ""), window: w.key, args: _optionalArgs(c),
              enabled: isEnabled(c.id) }
    if (!r.enabled)
        r.reason = c.reason ? String(_ask(c.reason, {}, "")) || "It can't be used now."
                            : "It can't be used now."
    r.destructive = !!c.destructive
    r.undoable = !!c.undoable
    if (typeof c.checked === "function")
        r.checked = isChecked(c.id)
    if (c.shortcut)
        r.shortcut = String(c.shortcut)
    return r
}

// For the bridge (action.list): {window, key, actions} or {error, code}. page: show that
// page of the window first (the main window's showPage), then list the window's own
// actions and that page's.
function listActions(title, page) {
    var found = _findOrOpen(title)
    if (found.error)
        return { error: found.error, code: found.code }
    var w = found.w
    var want = String(page || "")
    if (want.length) {
        if (!w.win || typeof w.win.showPage !== "function")
            return { error: "'" + w.win.title + "' has no pages.", code: "bad_args" }
        var shown = false
        try {
            shown = w.win.showPage(want) !== false
        } catch (e) {
            shown = false
        }
        if (!shown)
            return { error: "No page called '" + want + "' in '" + w.win.title + "'.",
                     code: "not_found" }
    }
    var out = _menuCommands(w).map(function(c) { return _commandRecord(w, c) })
    var list = _actions[w.token] || []
    for (var i = 0; i < list.length; i++) {
        var r = _record(w, list[i])
        if (want.length && r.page && r.page !== want)
            continue
        out.push(r)
    }
    return { window: w.win.title, key: w.key, actions: out }
}

function _typeOk(type, value, choices) {
    switch (type) {
    case "int": return typeof value === "number" && Math.floor(value) === value && isFinite(value)
    case "number": return typeof value === "number" && isFinite(value)
    case "bool": return typeof value === "boolean"
    case "object": return value !== null && typeof value === "object" && !Array.isArray(value)
    case "value": return typeof value === "string" || typeof value === "boolean"
                         || (typeof value === "number" && isFinite(value))
                         || (value !== null && typeof value === "object" && !Array.isArray(value))
    case "choice": return choices !== null && choices.indexOf(String(value)) >= 0
    default: return typeof value === "string"
    }
}

// S122: a missing required, unknown or wrong-type argument, or a value not in choices:
// the sentence naming it, or "" when the args are right.
function _checkArgs(a, args) {
    var declared = a.args || []
    var names = declared.map(function(d) { return String(d.name) })
    var takes = names.length ? " It takes: " + names.join(", ") + "." : " It takes none."
    for (var k in args) {
        if (names.indexOf(k) < 0)
            return "'" + a.id + "' has no argument '" + k + "'." + takes
    }
    // Every missing required argument is named at once, not only the first.
    var missing = []
    for (var m = 0; m < declared.length; m++) {
        if (declared[m].required && (args[declared[m].name] === undefined || args[declared[m].name] === null))
            missing.push("'" + declared[m].name + "'")
    }
    if (missing.length) {
        var list = missing.length === 1 ? missing[0]
            : missing.slice(0, -1).join(", ") + " and " + missing[missing.length - 1]
        return "'" + a.id + "' needs " + list + "." + takes
    }
    for (var i = 0; i < declared.length; i++) {
        var d = declared[i]
        var has = args[d.name] !== undefined && args[d.name] !== null
        if (!has)
            continue
        var type = String(d.type || "string")
        var choices = _choicesOf(d)
        if (!_typeOk(type, args[d.name], choices)) {
            if (type === "choice")
                return "'" + d.name + "' must be one of: " + (choices || []).join(", ") + "."
            return "'" + d.name + "' must be " + (type === "int" ? "a whole number"
                : type === "number" ? "a number" : type === "bool" ? "true or false"
                : type === "object" ? "an object"
                : type === "value" ? "text, a number, true or false, or an object" : "text") + "."
        }
    }
    return ""
}

// Whether a thrown value is a refusal: fail(), or the lookup's "not_found: ..." / "bad_args: ...".
function _isRefusal(e) {
    if (e && e.actionError)
        return e.code === "not_found" || e.code === "bad_args"
    var text = String(e && e.message !== undefined ? e.message : e)
    return /^(not_found|bad_args):/.test(text.trim())
}

function _failure(id, e) {
    if (e && e.actionError)
        return { error: e.message, code: e.code }
    var text = String(e && e.message !== undefined ? e.message : e).trim()
    // A run may also throw Error("<code>: <sentence>") with one of the call error codes.
    var coded = /^(not_found|bad_args|not_ready|failed):\s*(.*)$/.exec(text)
    if (coded)
        return { error: coded[2], code: coded[1] }
    text = text.replace(/\.$/, "")
    return { error: "The action '" + id + "' failed: " + text + ".", code: "failed" }
}

// For the bridge (action.run): {ran: true, result?, asked?, answered?}, {ran: false,
// reason} or {error, code}. confirm: answer the question the action asks Yes in the same
// step (S123); a Save / Discard question is answered Save (args.answer "discard" picks
// Discard when the action declares that argument).
function runAction(title, id, args, confirm) {
    var found = _findOrOpen(title)
    if (found.error)
        return { error: found.error, code: found.code }
    var w = found.w
    var given = args || {}
    var command = _menuCommand(w, id)
    var a = command ? null : _findAction(w.token, id)
    if (!command && !a)
        return { error: "No action called '" + id + "' in " + w.win.title + ".", code: "not_found" }
    if (command) {
        var badCommand = _checkArgs({ id: id, args: _optionalArgs(command) }, given)
        if (badCommand.length)
            return { error: badCommand, code: "bad_args" }
        if (confirm && !command.destructive)
            return { error: "'" + id + "' asks no question, so confirm can't be used.",
                     code: "bad_args" }
        a = { id: id, destructive: command.destructive,
              enabled: function() { return isEnabled(id) },
              reason: command.reason,
              run: function(g) {
                  var r = trigger(id, undefined, g)
                  return r === true ? undefined : (r === false ? null : r)
              } }
    } else {
        var bad = _checkArgs(a, given)
        if (bad.length)
            return { error: bad, code: "bad_args" }
        if (confirm && !a.destructive)
            return { error: "'" + id + "' asks no question, so confirm can't be used.",
                     code: "bad_args" }
    }
    if (!_ask(a.enabled, given, true)) {
        var why = _ask(a.reason, given, "")
        return { ran: false, reason: why ? String(why) : "It can't be used now." }
    }
    var q = _questions
    var seq = q ? q.seq() : 0
    if (confirm && q)
        q.autoYes(w.win, given.answer === "discard" ? "discard" : "yes")
    var result
    var answered = ""
    try {
        result = a.run(given)
    } catch (e) {
        return _failure(id, e)
    } finally {
        if (confirm && q) {
            answered = q.takeAnswered()
            q.clearAutoYes()
        }
    }
    if (result === null && command)
        return { ran: false, reason: "It can't be used now." }
    // A run may refuse as Commands.refused(sentence): it could not run now.
    if (result && typeof result === "object" && result.actionRefused === true)
        return { ran: false, reason: String(result.reason || "It can't be used now.") }
    // A run may also answer a bad row or value as {error, code} (as fail() throws it).
    if (result && typeof result === "object" && typeof result.error === "string"
            && typeof result.code === "string")
        return { error: result.error, code: result.code }
    var out = { ran: true }
    if (result !== undefined && result !== null)
        out.result = result
    if (confirm) {
        if (answered.length)
            out.answered = answered
    } else if (q) {
        var asked = q.openSince(seq)
        if (asked.length)
            out.asked = asked
    }
    return out
}

// A click runs its window's own action (no title lookup, no confirm): the same rules as
// action.run, so a disabled action does nothing. Returns what the action returned.
function runOwn(token, id, args, kind) {
    var a = _findAction(token, id)
    if (!a) {
        console.warn("Commands.runOwn: no action '" + id + "' in window " + token)
        return undefined
    }
    var given = args || {}
    if (!_ask(a.enabled, given, true))
        return undefined
    if (_userTrace !== null && _userTrace.active()) {
        var w = _windowOf(_tokenOfOwner(token))
        _used(w ? _titleOf(w.win) : "", typeof a.checked === "function" ? "select" : (kind || "button"),
              id, String(a.text || ""))
    }
    // A refusal of the window's own action (a row that is not there, or that several
    // are called) answers {error, code} and logs; it never throws out of the click handler.
    // Any other exception is a bug in the action and is thrown on, so it is seen.
    try {
        return a.run(given)
    } catch (e) {
        if (!_isRefusal(e))
            throw e
        var failed = _failure(id, e)
        console.warn("Commands.runOwn: '" + id + "' refused: " + failed.error + " (" + failed.code + ")")
        return failed
    }
}

// ---- User actions row of Trace (01 S227) -------------------------------------------
//
// Main.qml hands over the UserTrace object (setUserTrace); until then, and in a program
// that has none (the Input Tester), nothing is reported. A click and a shortcut report from
// here (runOwn and trigger above), so a new action is covered with no new code; the style's
// value controls and tab buttons report through valueUsed and tabUsed. The control API's own
// runs are not the user: the Backend wraps them (gremlin_core::trace_user::api_scope).

var _userTrace = null

function setUserTrace(trace) {
    _userTrace = trace || null
}

function _titleOf(win) {
    try {
        return win ? String(win.title || "") : ""
    } catch (e) {
        return ""
    }
}

function _used(window, kind, id, text) {
    if (_userTrace === null || !_userTrace.active())
        return
    try {
        _userTrace.used(String(window), kind, String(id), String(text))
    } catch (e) {
        console.warn("UserTrace.used failed: " + e)
    }
}

// The name a value control goes by: its own objectName, else the nearest parent's with the
// control's type after it.
function _controlId(item) {
    var kind = String(item).split("(")[0].split("_QMLTYPE")[0].split("_QML")[0]
    var at = item
    for (var depth = 0; at && depth < 8; depth++, at = at.parent) {
        if (at.objectName)
            return depth === 0 ? String(at.objectName) : String(at.objectName) + "/" + kind
    }
    return kind
}

// A text field, drop-down list, number box or slider changed by the user: writes "<id>
// changed" and never the value (01 S227, setting 3). win is the control's Window.window.
// Typing or dragging reports once, not per key or per step: the same control within a second
// of its last report is not written again.
var _lastValue = ""
var _lastValueAt = 0

function valueUsed(item, win) {
    if (_userTrace === null || !_userTrace.active())
        return
    var id = _controlId(item)
    var now = Date.now()
    if (id === _lastValue && now - _lastValueAt < 1000) {
        _lastValueAt = now
        return
    }
    _lastValue = id
    _lastValueAt = now
    _used(_titleOf(win), "value", id, "")
}

// A tab button clicked that runs no action of its own (a tab with an actionId reports
// through runOwn).
function tabUsed(item, win) {
    if (_userTrace === null || item.actionId || !_userTrace.active())
        return
    _used(_titleOf(win), "tab", _controlId(item), String(item.text || ""))
}

// A window's own menu item for one of its actions (ThemedMenuItem with actionId and
// owner) reads its state here as the menu opens: {text, enabled, checkable, checked,
// visible (undefined when the action declares none), shortcut}, or null when the window
// has no such action.
function actionState(token, id) {
    var a = _findAction(token, id)
    if (!a)
        return null
    return {
        text: String(a.text || ""),
        enabled: !!_ask(a.enabled, {}, true),
        checkable: typeof a.checked === "function",
        checked: typeof a.checked === "function" ? !!_ask(a.checked, {}, false) : false,
        visible: a.visible === undefined ? undefined
            : (typeof a.visible === "function" ? !!_ask(a.visible, {}, true) : !!a.visible),
        shortcut: a.shortcut ? String(a.shortcut) : ""
    }
}

// A message box (S117, S123) declares its buttons' actions (message.yes, message.ok, ...)
// on the window it shows in while it is open: the owner to remove when it closes, or ""
// when that window declared no actions.
function defineMessage(win, specs) {
    var token = tokenOf(win)
    if (!token.length)
        return ""
    var owner = token + "/message"
    removeOwner(owner)
    defineActions(owner, specs)
    return owner
}

// A plugin window's key (13 S126): "plugin." and the plugin id with each hyphen dropped
// and the next letter upper case ("elite-dangerous" is "plugin.eliteDangerous").
function pluginKey(pluginId) {
    return "plugin." + String(pluginId || "").replace(/-+([A-Za-z0-9])/g, function(m, c) {
        return c.toUpperCase()
    })
}

// The open windows that declared actions: [{key, title, token}].
function windowKeys() {
    return _windows.map(function(w) {
        return { key: w.key, title: w.win ? String(w.win.title) : "", token: w.token }
    })
}
