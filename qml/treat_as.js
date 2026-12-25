// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library

// The question Treat as asks when the change would remove connections (05 S46): one owner of its
// words, for the control box's settings window (InputBehavior.qml) and for the box's own Treat as
// value edited in place (16 S85). The fields are Confirm.ask's; the caller adds onAccept.
//
// `inPlace`: the window holds the change until OK ("It is applied when you press OK, and Undo
// takes it back."); in place there is no OK, so the note is "Undo takes it back." (contract 3.11).

function _connections(n) {
    return n === 1 ? "connection it has now." : n + " connections it has now."
}

function question(kind, n, inPlace) {
    return {
        title: "Treat as " + kind[0].toUpperCase() + kind.slice(1) + "?",
        text: "Changing how this input is treated removes the " + _connections(n),
        undoable: true,
        note: inPlace ? "Undo takes it back." : "It is applied when you press OK, and Undo takes it back.",
        action: "Change and Remove"
    }
}

// How many connections a refusal's sentence names ("removes the 2 connections it has now."): the
// editor's refusal of a Treat as change that needs the yes (3.11), so the click asks with the
// same count. 1 for "the connection it has now.".
function countIn(sentence) {
    var m = /removes the (\d+) connections/.exec(String(sentence || ""))
    return m ? Number(m[1]) : 1
}

// Whether a refusal is that question's (a Treat as change that removes connections).
function isQuestion(sentence) {
    return /^Changing how this input is treated removes the /.test(String(sentence || ""))
}
