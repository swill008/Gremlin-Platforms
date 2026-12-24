// SPDX-License-Identifier: GPL-3.0-only

// The window's Rust ConvertFiles (native/crates/ui convert_window_model.rs), as far as the
// tests need it: its properties are set by the test, its calls are recorded.
import QtQml

QtObject {
    property string phase: "list"
    property string introText: "Bindings are now saved as connections between boxes. These "
        + "files use the old layout and have to be converted before they can be opened; "
        + "nothing changes until you choose Save Zip and Convert."
    property string zipPrompt: "Save the original files as a zip, in case you want to go back "
        + "to an older version:"
    property string filesJson: JSON.stringify([{ heading: "Profiles (1)",
                                                 files: [{ shown: "old one.xml", size: "4 KB" }] }])
    property string zipPath: "E:\\home\\Documents\\Gremlin Platforms old layout 2026-12-24.zip"
    property string zipProblem: ""
    property bool canConvert: true
    property string progressText: ""
    property string reportJson: ""
    property string cleanupJson: ""
    property bool canClose: true
    property bool closing: false
    property bool ran: false
    property bool convertedAll: false
    property var calls: []

    signal changed()

    function openFor(path) { calls.push("openFor " + path) }
    function chooseZip(path) { calls.push("chooseZip " + path) }
    function saveZipAndConvert() { calls.push("saveZipAndConvert"); return "" }
    function notNow() { calls.push("notNow"); return true }
    function showZipFile() { calls.push("showZipFile"); return true }
    function deleteQuestion() { return "" }
    function cancelDelete() {}
    function deleteOldFiles() { return "" }
    function keepThem() { calls.push("keepThem"); return true }
    function windowClosed() { calls.push("windowClosed") }
}
