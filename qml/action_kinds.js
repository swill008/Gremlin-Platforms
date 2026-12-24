// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library

.import Gremlin.Menus 1.0 as Menus

// ---- The action editor's declared actions (13 S119-S127, to-do 214) ----
//
// An editor (an action's own editor in action_plugins/, the action header,
// the pane, the selectors) declares its actions here once per kind and takes
// them away when its last copy goes. Several copies of one kind can be on a
// page (two Map to vJoy actions): the actions are declared once, every action
// has an optional `action` argument naming the editor (its label or name,
// matched without case), and a click passes its own editor.
//
// The same kind can be open in two windows (the Response Curve form in the Binding Flow
// Editor and in the Sensitivity window), so the actions are declared once per kind and
// per window: the entry's key is `type + "@" + token`, the token of the window the editor
// sits in (Commands.tokenOfItem walks its parents; 13 S167). The registry of kinds, their
// headings and titles, is the Backend's ActionKinds type (3.10), not this file.
//
// A spec written by an editor:
//   { id, text, args: [..], enabled(node, args), reason(node, args),
//     checked(node), destructive, undoable, run(node, args) }
// `node` is the editor's own item. Ids are "editor.<kind>.<verb>[.<object>]".

var _types = {}         // type + "@" + window token -> { type, nodes, specs, owner, token }

function _nameOf(n) {
    if (!n)
        return ""
    if (typeof n.nodeName === "string" && n.nodeName.length)
        return n.nodeName
    var a = n.action
    if (a)
        return String(a.actionLabel || a.name || "")
    return ""
}

// The editors' names as the API shows them: the label or name, and " #2",
// " #3" after the first when several share it.
function _names(list) {
    var seen = {}
    var total = {}
    var i
    for (i = 0; i < list.length; i++) {
        var key = _nameOf(list[i]).toLowerCase()
        total[key] = (total[key] || 0) + 1
    }
    return list.map(function(n) {
        var base = _nameOf(n)
        var low = base.toLowerCase()
        seen[low] = (seen[low] || 0) + 1
        return total[low] > 1 ? base + " #" + seen[low] : base
    })
}

function _resolve(key, args) {
    var t = _types[key]
    var type = t ? t.type : String(key).split("@")[0]
    if (args && args._node)
        return args._node
    var list = t ? t.nodes : []
    var want = args && args.action ? String(args.action).toLowerCase() : ""
    var names = _names(list)
    var m = []
    for (var i = 0; i < list.length; i++) {
        if (!want || names[i].toLowerCase() === want)
            m.push(list[i])
    }
    if (!want) {
        var shown = m.filter(function(n) { return n.visible !== false })
        if (shown.length)
            m = shown
    }
    if (m.length === 1)
        return m[0]
    if (!m.length)
        throw new Error(want ? "No " + type + " editor called '" + args.action + "'."
            : "No " + type + " editor is open.")
    throw new Error("Several " + type + " editors match; give action: "
        + _names(m).join(", "))
}

function _wrap(key, s) {
    var type = String(key).split("@")[0]
    var nodeArg = { name: "action", type: "choice", required: false,
        about: "Which editor, when several are open: its label or name.",
        choices: function() {
            var t = _types[key]
            return t ? _names(t.nodes) : []
        } }
    var args = [nodeArg]
    var mine = s.args || []
    for (var i = 0; i < mine.length; i++) {
        var a = mine[i]
        var copy = { name: a.name, type: a.type, required: !!a.required, about: a.about }
        if (typeof a.choices === "function") {
            copy.choices = (function(f) {
                return function() {
                    try { return f(_resolve(key, {})) } catch (e) { return [] }
                }
            })(a.choices)
        }
        args.push(copy)
    }
    var w = { id: s.id, text: s.text, args: args,
        destructive: !!s.destructive, undoable: !!s.undoable,
        run: function(a) { a = a || {}; return s.run(_resolve(key, a), a) } }
    w.enabled = function(a) {
        try {
            a = a || {}
            var n = _resolve(key, a)
            return s.enabled ? !!s.enabled(n, a) : true
        } catch (e) {
            return false
        }
    }
    w.reason = function(a) {
        try {
            a = a || {}
            var n = _resolve(key, a)
            if (s.enabled && !s.enabled(n, a))
                return s.reason ? s.reason(n, a) : "Not available now."
            return ""
        } catch (e) {
            return String(e.message || e)
        }
    }
    if (s.checked) {
        w.checked = function() {
            try { return !!s.checked(_resolve(key, {})) } catch (e) { return false }
        }
    }
    return w
}

// The token of the window `key` names ("scripts" for the Script Manager's editors).
function _tokenOfKey(cmds, key) {
    var open = typeof cmds.windowKeys === "function" ? (cmds.windowKeys() || []) : []
    for (var k = 0; k < open.length; k++) {
        if (open[k].key === key)
            return open[k].token
    }
    return ""
}

// An editor calls this when it loads. The window it declares under is the one `key` names
// when given, else the window the item sits in, else the "main" window.
function attach(item, type, specs, key) {
    var cmds = Menus.Commands
    var token = ""
    if (key)
        token = _tokenOfKey(cmds, key)
    if (!token && typeof cmds.tokenOfItem === "function")
        token = cmds.tokenOfItem(item)
    if (!token)
        token = _tokenOfKey(cmds, "main")
    var id = type + "@" + token
    var t = _types[id]
    if (!t) {
        t = _types[id] = { type: type, nodes: [], specs: {}, owner: "", token: token }
        for (var i = 0; i < specs.length; i++)
            t.specs[specs[i].id] = specs[i]
        if (token && typeof cmds.defineActions === "function") {
            t.owner = token + "/editor:" + type
            try {
                cmds.defineActions(t.owner, specs.map(function(s) { return _wrap(id, s) }))
            } catch (e) {
                console.log("Action editor " + type + ": " + e)
                t.owner = ""
            }
        }
    }
    t.nodes.push(item)
}

// The entry an item was attached under (found by the item, never by the window again).
function _entryOf(item) {
    for (var id in _types) {
        if (_types[id].nodes.indexOf(item) >= 0)
            return id
    }
    return ""
}

// An editor calls this as it goes; the last one of a kind in a window takes that
// window's actions away.
function detach(item, type) {
    var id = _entryOf(item)
    var t = id ? _types[id] : null
    if (!t)
        return
    t.nodes.splice(t.nodes.indexOf(item), 1)
    if (t.nodes.length === 0) {
        if (t.owner)
            Menus.Commands.removeOwner(t.owner)
        delete _types[id]
    }
}

// What a control's click calls: the declared action, for this editor. With no
// registry (no window token yet) the spec's own code runs directly.
function run(item, id, args) {
    var entry = _entryOf(item)
    var t = entry ? _types[entry] : null
    if (!t)
        return undefined
    var a = args || {}
    a._node = item
    if (t.token && t.owner && typeof Menus.Commands.runOwn === "function")
        return Menus.Commands.runOwn(t.token, id, a)
    return t.specs[id].run(item, a)
}

// ---- spec builders for the common controls ----

// The object a builder's property lives on: the node's `action` by default,
// another property of the node by name, or the node itself for "self".
function _holder(n, h) {
    return h === "self" ? n : n[h || "action"]
}

// A radio button or choice: sets prop (on holder, default "action") to value.
function choice(id, text, prop, value, holder) {
    return { id: id, text: text,
        checked: function(n) { return _holder(n, holder)[prop] == value },
        run: function(n, a) { _holder(n, holder)[prop] = value } }
}

// A check box or switch: sets prop to `value`, or flips it when not given.
function toggle(id, text, prop, holder) {
    return { id: id, text: text,
        args: [{ name: "value", type: "bool", required: false,
                 about: "On or off; leave it out to flip the setting." }],
        checked: function(n) { return !!_holder(n, holder)[prop] },
        run: function(n, a) {
            var o = _holder(n, holder)
            o[prop] = a.value === undefined ? !o[prop] : !!a.value
        } }
}

// A button: runs fn(node, args).
function press(id, text, fn, extra) {
    var s = { id: id, text: text, run: fn }
    if (extra) {
        for (var k in extra)
            s[k] = extra[k]
    }
    return s
}
