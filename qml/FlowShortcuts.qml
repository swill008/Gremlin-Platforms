// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Binding Flow Editor's Keyboard Shortcuts window (Help › Keyboard Shortcuts…, Ctrl+K;
// 16 S58, wave 2 question 13 a): the shared window, with its own size and place, its own key
// `flowShortcuts` in the action list (13 S6, S161), its pin kept as the editor's `shortcuts`
// panel state (`flow-shortcuts`), and the keys and mouse moves of the chart that no menu
// shows (16 S78, S81-S83, S96, S102, S105). Its title stays the glossary's "Keyboard
// Shortcuts" (U4), the same as the Device Mapping Editor's, so the control API names it by
// its key: action.list and action.run take {window: "flowShortcuts"} (commands.js matches a
// window's key as well as its title).
// Part of WindowBindingFlowEditor.qml (_shortcutsWin); names it uses are the window's.

import QtQuick

ShortcutsWindow {
    memoryName: "binding-flow-editor-shortcuts"
    windowKey: "flowShortcuts"
    // The kept pin is read once; only a later change is written back.
    property bool _restored: false
    Component.onCompleted: {
        try {
            pinned = !!(JSON.parse(String(_win.editor.panelState("shortcuts") || "{}")) || {}).pinned
        } catch (e) {
            pinned = false
        }
        _restored = true
    }
    onPinnedChanged: {
        if (_restored)
            _win.editor.setPanelState("shortcuts", JSON.stringify({ pinned: pinned }))
    }
    keyRows: [
        { group: "Keys", text: "Open the selected box's settings", keys: "Enter" },
        { group: "Keys", text: "Cancel a drag, else Select None", keys: "Esc" },
        { group: "Keys", text: "In the Action Library: insert the selected row", keys: "Enter" },
        { group: "Keys", text: "Delete", keys: "Backspace" },
        { group: "Keys", text: "Redo", keys: "Ctrl+Shift+Z" },
        { group: "Keys", text: "Copy a leader's format", keys: "Ctrl+Alt+C" },
        { group: "Keys", text: "Paste the format on the selected leaders", keys: "Ctrl+Alt+V" }
    ]
    mouseRows: [
        { group: "Mouse", text: "Draw a leader", keys: "Drag from a point to a box's input; let go on empty chart for a free end" },
        { group: "Mouse", text: "Select a box or a leader", keys: "Click" },
        { group: "Mouse", text: "Add to the selection", keys: "Ctrl+click" },
        { group: "Mouse", text: "Move a leader's end or spine", keys: "Drag its handle; Esc cancels" },
        { group: "Mouse", text: "Insert, Move Earlier, Move Later, Delete", keys: "Right-click" },
        { group: "Mouse", text: "Select the boxes in an area", keys: "Drag on empty chart" },
        { group: "Mouse", text: "Move boxes", keys: "Drag a box" },
        { group: "Mouse", text: "Skip snapping", keys: "Ctrl while dragging" },
        { group: "Mouse", text: "Open a box's settings", keys: "Double-click a box" },
        { group: "Mouse", text: "Open Module Setup", keys: "Double-click a Claim gate" },
        { group: "Mouse", text: "Place a Plain action", keys: "Drag a row onto the chart" },
        { group: "Mouse", text: "Zoom at the pointer", keys: "Wheel" },
        { group: "Mouse", text: "Scroll up and down", keys: "Ctrl+wheel" },
        { group: "Mouse", text: "Scroll across", keys: "Shift+wheel" },
        { group: "Mouse", text: "Pan the chart", keys: "Middle-drag, or Space + left-drag" }
    ]
}
