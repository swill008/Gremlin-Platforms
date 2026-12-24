// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

.pragma library
.import "helpers.js" as Helpers

// The one opener of the Binding Flow Editor for an Action Library item (contract D 3.7; 16 S145,
// S189, S207): the page row's drop, <page>.row.insertItem with a library item, and B's
// actionLibrary.useInFlowEditor all call it. The editor's window is the one the main window opens
// or raises (MainWindows.openBindingFlowEditor); the insert is the window's own insertLibraryItem,
// which runs the declared flowEditor.flow.insert, so the gesture and the API take one path
// (13 S119, S180).

// Opens (or raises) the editor at `control` of `device` in `mode` (no control: the editor as it
// was left), then inserts `item` as the editor's Insert does. Answers what that run answers
// (`{ran: true, asked: ...}` when the box Before you insert opens); a refusal as the object
// `{error, code}`, as the main window's open does.
function useInFlowEditor(item, device, control, mode) {
    var main = Helpers.mainWindow()
    if (!main || typeof main.openBindingFlowEditor !== "function")
        return { error: "The main window is not available.", code: "not_ready" }
    var back = main.openBindingFlowEditor(String(device || ""), String(control || ""), String(mode || ""))
    if (back && typeof back === "object" && back.error)
        return back
    var win = Helpers.windowOf("WindowBindingFlowEditor.qml")
    if (!win || typeof win.insertLibraryItem !== "function")
        return { error: "The Binding Flow Editor could not be opened.", code: "not_ready" }
    return win.insertLibraryItem(String(item))
}
