// SPDX-License-Identifier: GPL-3.0-only

// The Action Library window's Rust ActionLibrary (native/crates/ui action_library_model.rs), as
// far as the tests need it: its properties are set by the test, its calls are recorded, and each
// call answers what the test put in `answers` (by the call's name), else "". It holds no rule.
import QtQml

QtObject {
    property string listJson: "{}"
    property string detailsJson: "{}"
    property string refusal: ""
    property string selected: ""
    property string folder: ""
    property bool running: false
    property bool remember: false
    property var calls: []
    property var answers: ({})

    signal changed()
    signal libraryChanged()

    function _call(name, args) {
        calls.push([name].concat(args || []).join(" "))
        var a = answers[name]
        return a === undefined ? "" : (typeof a === "function" ? a.apply(null, args || []) : a)
    }

    function startFits(controlInput) { _call("startFits", [controlInput]) }
    function select(row) { return _call("select", [row]) }
    function setFind(find) { return _call("setFind", [find]) }
    function filter(show, level, fits) { return _call("filter", [show, level, fits]) }
    function toggleGroup(group) { _call("toggleGroup", [group]) }
    function menuJson(row, place) { return _call("menuJson", [row, place]) }
    function reload() { _call("reload", []); return false }
    function duplicate(row) { return _call("duplicate", [row]) }
    function rename(row, name) { return _call("rename", [row, name]) }
    function describe(row, description) { return _call("describe", [row, description]) }
    function deleteQuestion(row) { return _call("deleteQuestion", [row]) }
    function deleteRow(row) { return _call("deleteRow", [row]) }
    function showInFolder(row) { return _call("showInFolder", [row]) }
    function importFlows(pathsJson) { return _call("importFlows", [pathsJson]) }
    function exportFlow(key, path) { return _call("exportFlow", [key, path]) }
    function exportName(key) { return _call("exportName", [key]) }
}
