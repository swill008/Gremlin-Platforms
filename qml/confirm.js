// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// 01 S140: the one question before every delete, remove or clear.
//
//   import "confirm.js" as Confirm
//   Confirm.ask(host, { title, text, undoable, note, action, cancelText, onAccept, onCancel })
//
// host is any Item in the asking window (or the Window itself). One question
// at a time per window: asking while one is open there does nothing and
// returns null. Returns the open ConfirmDialog otherwise.
//
// The control API (13 S123, the action list): action.run with confirm: true
// arms autoYes for the one action it runs; a question asked while armed is
// answered at once (Yes; a Save / Discard question Save, or Discard when
// asked for) without opening, and takeAnswered() gives its title for the
// log. Without confirm, openSince(seq) names the question the action left
// open. The program's other message boxes (DismissibleDialog) take part
// through takeAutoYes / noteOpen / noteClosed.
.pragma library

var _component = null
var _open = []  // [{ root: window's root item, dialog, title, seq }]
var _seq = 0
var _armed = ""      // "", "yes" or "discard": the next question's answer
var _answered = ""   // the title of the question answered while armed

function _rootItem(host) {
    if (!host)
        return null
    // A Window: its content item. (Since Qt 6.7 a Window declared inside
    // another object has a parent too, so test for a Window property an
    // Item doesn't have, not for a missing parent.)
    if (host.contentItem !== undefined && host.visibility !== undefined)
        return host.contentItem
    var item = host
    while (item.parent)
        item = item.parent
    return item
}

function isOpen(host) {
    var root = _rootItem(host)
    for (var i = 0; i < _open.length; ++i) {
        if (_open[i].root === root)
            return true
    }
    return false
}

// The topmost item above it: an ApplicationWindow's contentItem is not its root.
function _top(item) {
    while (item && item.parent)
        item = item.parent
    return item
}

// One-shot: the next question asked answers answer ("yes" or "discard") at
// once. Armed only for the synchronous run of one action (the bridge clears
// it after), so a question it asks belongs to it; host names the window.
function autoYes(host, answer) {
    _armed = answer === "discard" ? "discard" : "yes"
    _answered = ""
}

function clearAutoYes() {
    _armed = ""
}

// For a message box: the armed answer ("yes" / "discard"), or "" when none;
// taking it disarms and records title as answered.
function takeAutoYes(title) {
    var answer = _armed
    if (answer.length) {
        _armed = ""
        _answered = String(title || "")
    }
    return answer
}

// The title of the question answered while armed ("" when none); cleared.
function takeAnswered() {
    var t = _answered
    _answered = ""
    return t
}

// How many questions have opened so far (a mark for openSince).
function seq() {
    return _seq
}

// A message box that is not a ConfirmDialog opened or closed.
function noteOpen(dialog, host, title) {
    noteClosed(dialog)
    _seq++
    _open.push({ root: _top(_rootItem(host)), dialog: dialog, title: String(title || ""),
                 seq: _seq, other: true })
}

function noteClosed(dialog) {
    _forget(dialog)
}

// The question open now in host's window ("" when none).
function openTitle(host) {
    var top = _top(_rootItem(host))
    for (var i = _open.length - 1; i >= 0; --i) {
        if (_top(_open[i].root) === top)
            return _open[i].title
    }
    return ""
}

// The newest question still open that opened after mark ("" when none).
function openSince(mark) {
    for (var i = _open.length - 1; i >= 0; --i) {
        if (_open[i].seq > mark)
            return _open[i].title
    }
    return ""
}

function _forget(dialog) {
    for (var i = _open.length - 1; i >= 0; --i) {
        if (_open[i].dialog === dialog)
            _open.splice(i, 1)
    }
}

function ask(host, options) {
    var opts = options || {}
    var root = _rootItem(host)
    if (!root) {
        console.warn("Confirm.ask: no window to ask in")
        return null
    }
    if (isOpen(root))
        return null
    // The control API's confirm: true (S123): answered Yes, nothing opens.
    if (takeAutoYes(opts.title).length) {
        if (typeof opts.onAccept === "function")
            opts.onAccept()
        return null
    }
    if (!_component)
        _component = Qt.createComponent(Qt.resolvedUrl("ConfirmDialog.qml"))
    if (_component.status !== 1) {  // Component.Ready
        console.warn("Confirm.ask: " + _component.errorString())
        return null
    }
    var dialog = _component.createObject(root, {
        titleText: String(opts.title || ""),
        bodyText: String(opts.text || ""),
        undoable: !!opts.undoable,
        note: String(opts.note || ""),
        actionText: String(opts.action || ""),
        cancelText: String(opts.cancelText || "Cancel")
    })
    if (!dialog)
        return null
    _seq++
    _open.push({ root: root, dialog: dialog, title: String(opts.title || ""), seq: _seq })
    var finish = function(fn) {
        _forget(dialog)
        dialog.destroy()
        if (typeof fn === "function")
            fn()
    }
    dialog.confirmed.connect(function() { finish(opts.onAccept) })
    dialog.cancelled.connect(function() { finish(opts.onCancel) })
    dialog.open()
    return dialog
}
