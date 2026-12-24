// SPDX-License-Identifier: GPL-3.0-only

// The Action Library window's Rust element ActionLibrary (ui/action_library_model.rs), as far as
// the docked panel's tests need it: the answers are set by the test (strings, as the element
// gives them), the calls are recorded. menuJson answers the rows the program gives the panel.
import QtQml

QtObject {
    property bool remember: true
    property var calls: []
    property string duplicateAnswer: "{\"row\":\"My curve (copy)\",\"key\":\"file:My curve (copy).gflow\"}"
    property string renameAnswer: ""
    property string describeAnswer: ""
    property string deleteAnswer: ""
    property string showAnswer: ""
    property string questionAnswer: "{\"title\":\"Delete My curve?\",\"text\":\"My curve will be deleted from Mine.\",\"warning\":\"This can't be undone.\",\"yes\":\"Delete\",\"no\":\"Cancel\"}"
    // The panel's item menu of a flow of Mine: [text, actionId, enabled, reason].
    property var menuRows: [
        ["Use in Flow Editor", "flowEditor.flow.insert", true, ""],
        ["Duplicate to Mine", "flowEditor.library.duplicateToMine", true, ""],
        ["Rename...", "flowEditor.library.rename", true, ""],
        ["Edit Description...", "flowEditor.library.describe", true, ""],
        ["Export Flow...", "flowEditor.flow.export", true, ""],
        ["Show in Folder", "flowEditor.library.showInFolder", true, ""],
        ["Delete...", "flowEditor.library.delete", false, "The profile is running."]
    ]

    signal changed()

    function menuJson(row, place) {
        calls.push("menuJson " + row + " " + place)
        return JSON.stringify({ row: row, rows: menuRows.map(function(r) {
            return { text: r[0], actionId: r[1], enabled: r[2], reason: r[3] }
        }) })
    }
    function duplicate(row) { calls.push("duplicate " + row); return duplicateAnswer }
    function rename(row, name) {
        calls.push("rename " + row + " | " + name)
        // The rule of a rename with no name: a flow of Mine may be renamed (bad_args, no name);
        // a built-in or a Plain action is refused with a sentence.
        if (name === "" && row.indexOf("builtIn:") === 0)
            return "Built-in items are read-only."
        if (name === "" && row.indexOf("plain:") === 0)
            return "A Plain action is part of the program, so it can't be changed."
        if (name === "")
            return "{\"error\":\"A flow needs a name.\",\"code\":\"bad_args\"}"
        return renameAnswer
    }
    function describe(row, text) { calls.push("describe " + row + " | " + text); return describeAnswer }
    function deleteQuestion(row) { calls.push("deleteQuestion " + row); return questionAnswer }
    function deleteRow(row) { calls.push("deleteRow " + row); return deleteAnswer }
    function showInFolder(row) { calls.push("showInFolder " + row); return showAnswer }
}
