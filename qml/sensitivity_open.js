// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Opens the Sensitivity window (05 S155): one window, re-used, as History.
//
//   import "sensitivity_open.js" as SensitivityOpen
//   SensitivityOpen.forDevice(guid, name)   // the input module card's Sensitivity…
//   SensitivityOpen.forAxis(props)          // an axis row's Sensitivity… (S126)
//
// forDevice opens the window for every axis of the device (the axis list on
// the left). Its page model is the Device Bindings page's when that page shows
// the device, so each Save is a step of the page's Undo (S127); otherwise the
// window makes its own and the page's Undo can't undo it (D-NF2-UNDO).
.pragma library
.import "helpers.js" as Helpers

// A guid as text, without braces or case, for comparing.
function _plain(guid) {
    return String(guid || "").replace(/[{}]/g, "").toLowerCase()
}

// The Device Bindings page's model when the page shows this device, else null.
function _pageLayout(deviceGuid) {
    var main = Helpers.mainWindow()
    if (!main || typeof main.deviceBindingsPane !== "function")
        return null
    var page = main.deviceBindingsPane()
    if (!page || !page.layout || !_plain(page.guid).length)
        return null
    return _plain(page.guid) === _plain(deviceGuid) ? page.layout : null
}

// The window with these props: an open one is raised and asks before
// dropping unsaved changes (answer 9a); a new one is made and loaded.
function _open(props) {
    var open = Helpers.windowOf("SensitivityWindow.qml")
    if (open && typeof open.reopen === "function") {
        open.show()
        open.raise()
        open.requestActivate()
        open.reopen(props)
        return open
    }
    var win = Helpers.createComponent("SensitivityWindow.qml", props)
    if (win && typeof win.load === "function")
        win.load()
    return win
}

// One axis (props: deviceGuid, deviceName, inputTitle, mode, layoutModel,
// inputKey); the window as before, no axis list.
function forAxis(props) {
    if (!props || String(props.inputKey).indexOf(":axis:") < 0)
        return null
    props.deviceWide = false
    return _open(props)
}

// Every axis of the device, the first one shown.
function forDevice(deviceGuid, deviceName) {
    var layout = _pageLayout(deviceGuid)
    return _open({
        deviceGuid: String(deviceGuid || ""),
        deviceName: String(deviceName || ""),
        inputTitle: "",
        // "": the window takes the program's current mode for its own model.
        mode: layout ? String(Helpers.mainWindow().deviceBindingsPane().mode || "") : "",
        layoutModel: layout,
        inputKey: "",
        deviceWide: true
    })
}
