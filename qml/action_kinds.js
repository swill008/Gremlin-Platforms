// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library

.import Gremlin.Menus 1.0 as Menus

// What kind of action each is. The action's right-click menu adds actions
// under these headings, and Options → Actions → Add Action Menu lists them
// the same way, so the two always agree. An action not listed here (a new
// one) is "other".
var kinds = {
    "Map to vJoy": "map", "Map to Xbox": "map", "Map to Keyboard": "map",
    "Map to Mouse": "map", "Map to Logical Device": "map",
    "Response Curve": "axis", "Axis Sensitivity": "axis", "Axis Delta": "axis",
    "Dual Axis Deadzone": "axis", "Merge Axis": "axis", "Split Axis": "axis",
    "Hat as Buttons": "axis",
    "Condition": "logic", "Chain": "logic", "Double Tap": "logic", "Tempo": "logic",
    "Smart Toggle": "logic", "Macro": "logic", "Change Mode": "logic", "Reference": "logic"
}

// The headings, in order.
var order = ["map", "axis", "logic", "other"]
var titles = { "map": "Map to", "axis": "Axis and Hat", "logic": "Logic and Timing", "other": "Other" }

// Not an action anyone adds (the top of every binding).
var internal = { "Root": true }

function kindOf(name) {
    return kinds[name] || "other"
}

// ---- The action editor's declared actions (13 S119-S127, to-do 214) ----
//
// An editor (an action's own editor in action_plugins/, the action header,
// the pane, the selectors) declares its actions here once per kind and takes
// them away when its last copy goes. Several copies of one kind can be on a
// page (two Map to vJoy actions): the actions are declared once, every action
// has an optional `action` argument naming the editor (its label or name,
// matched without case), and a click passes its own editor.
//
// A spec written by an editor:
//   { id, text, args: [..], enabled(node, args), reason(node, args),
//     checked(node), destructive, undoable, run(node, args) }
// `node` is the editor's own item. Ids are "editor.<kind>.<verb>[.<object>]".

var _types = {}

function _typeOf(id) {
    return String(id).split(".")[1]
}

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

function _resolve(type, args) {
    var t = _types[type]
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

function _wrap(type, s) {
    var nodeArg = { name: "action", type: "choice", required: false,
        about: "Which editor, when several are open: its label or name.",
        choices: function() {
            var t = _types[type]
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
                    try { return f(_resolve(type, {})) } catch (e) { return [] }
                }
            })(a.choices)
        }
        args.push(copy)
    }
    var w = { id: s.id, text: s.text, args: args,
        destructive: !!s.destructive, undoable: !!s.undoable,
        run: function(a) { a = a || {}; return s.run(_resolve(type, a), a) } }
    w.enabled = function(a) {
        try {
            a = a || {}
            var n = _resolve(type, a)
            return s.enabled ? !!s.enabled(n, a) : true
        } catch (e) {
            return false
        }
    }
    w.reason = function(a) {
        try {
            a = a || {}
            var n = _resolve(type, a)
            if (s.enabled && !s.enabled(n, a))
                return s.reason ? s.reason(n, a) : "Not available now."
            return ""
        } catch (e) {
            return String(e.message || e)
        }
    }
    if (s.checked) {
        w.checked = function() {
            try { return !!s.checked(_resolve(type, {})) } catch (e) { return false }
        }
    }
    return w
}

// An editor calls this when it loads. `key` is the window it sits in ("main"
// for the binding pages' editors, "scripts" for the Script Manager).
function attach(item, type, specs, key) {
    var t = _types[type]
    if (!t) {
        t = _types[type] = { nodes: [], specs: {}, owner: "", token: "" }
        for (var i = 0; i < specs.length; i++)
            t.specs[specs[i].id] = specs[i]
        var cmds = Menus.Commands
        if (typeof cmds.windowKeys === "function" && typeof cmds.defineActions === "function") {
            var open = cmds.windowKeys() || []
            for (var k = 0; k < open.length; k++) {
                if (open[k].key === (key || "main")) {
                    t.token = open[k].token
                    break
                }
            }
            if (t.token) {
                t.owner = t.token + "/editor:" + type
                try {
                    cmds.defineActions(t.owner, specs.map(function(s) { return _wrap(type, s) }))
                } catch (e) {
                    console.log("Action editor " + type + ": " + e)
                    t.owner = ""
                }
            }
        }
    }
    t.nodes.push(item)
}

// An editor calls this as it goes; the last one of a kind takes the actions away.
function detach(item, type) {
    var t = _types[type]
    if (!t)
        return
    var at = t.nodes.indexOf(item)
    if (at >= 0)
        t.nodes.splice(at, 1)
    if (t.nodes.length === 0) {
        if (t.owner)
            Menus.Commands.removeOwner(t.owner)
        delete _types[type]
    }
}

// What a control's click calls: the declared action, for this editor. With no
// registry (no window token yet) the spec's own code runs directly.
function run(item, id, args) {
    var type = _typeOf(id)
    var t = _types[type]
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
