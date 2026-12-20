// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The control API's action list (13 S118-S123): the two functions Main.qml hands
// to backend.setActionBridge. The Backend calls each with one argument, the
// request as JSON text, and reads back JSON text:
//
//   apiActionList('{"window": "Device Library", "page": ""}')
//       -> {window, key, actions: [record, ...]} or {error, code}
//   apiActionRun('{"window": ..., "action": "library.delete", "args": {...}, "confirm": false}')
//       -> {ran: true, result?, asked?, answered?}, {ran: false, reason} or {error, code}
//
// The rules are Commands.listActions / runAction (theme/Gremlin/Menus/commands.js);
// questions are confirm.js's, handed to Commands here.
.pragma library

.import Gremlin.Menus 1.0 as Menus
.import "confirm.js" as Confirm

function _request(text) {
    try {
        var value = JSON.parse(String(text || "{}"))
        return value && typeof value === "object" ? value : {}
    } catch (e) {
        return {}
    }
}

function _answer(value) {
    try {
        return JSON.stringify(value === undefined ? null : value)
    } catch (e) {
        return JSON.stringify({ error: "The answer couldn't be read: " + e.message + ".",
                                code: "failed" })
    }
}

function apiActionList(text) {
    var r = _request(text)
    Menus.Commands.setQuestions(Confirm)
    return _answer(Menus.Commands.listActions(String(r.window || ""), String(r.page || "")))
}

function apiActionRun(text) {
    var r = _request(text)
    Menus.Commands.setQuestions(Confirm)
    var args = r.args && typeof r.args === "object" && !Array.isArray(r.args) ? r.args : {}
    return _answer(Menus.Commands.runAction(String(r.window || ""), String(r.action || ""),
                                            args, r.confirm === true))
}
