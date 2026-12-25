// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick

// Rename… of a control on the Binding Flow Editor's map and Setup tree (LG19, the user 2026-12-25:
// "it should show the the system name unless its been renamed, then the custom name."): the
// program's one rename editor, the box Device Bindings' Rename opens (TextInputDialog, "Your
// name"). Its OK runs the declared flowEditor.control.rename through the window's `act`, so the
// name is held by the one owner and is one step on the profile's Undo list. A menu makes it when
// the row is used (`FlowRenameDialog.open`), so a menu that is only drawn builds no dialog.
TextInputDialog {
    id: _dlg

    // The caller's `act(id, args)`.
    property var act: null
    // The control being named: its device (uuid) and its text ("button 3").
    property string device: ""
    property string control: ""

    visible: false
    clearOnClick: false
    heading: "Your name"

    // Asks for the control's name, starting from `current` ("" when it has none).
    function ask(runAct, deviceId, controlText, current) {
        act = runAct
        device = String(deviceId)
        control = String(controlText)
        lastAccepted = String(current || "")
        text = String(current || "")
        visible = true
    }

    onAccepted: (value) => {
        visible = false
        if (act)
            act("control.rename", { device: device, control: control, text: value })
    }
    onClosed: destroy()
}
