// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's Keyboard Shortcuts window with the keys and mouse moves no menu shows.
// Part of DialogDeviceMappingEditor.qml (_shortcutsWin); names it uses are the editor's.

import QtQuick

ShortcutsWindow {
    // Its pin is kept with the panels (07 S100).
    Component.onCompleted: pinned = !!_opts.sidePanelState("shortcuts").pinned
    onPinnedChanged: _opts.setSidePanelState("shortcuts", { pinned: pinned })
    // The keys no menu shows (S134).
    keyRows: [
        { group: "Keys", text: "Nudge", keys: "Arrows" },
        { group: "Keys", text: "Nudge 10 px", keys: "Shift+Arrows" },
        { group: "Keys", text: "Finish a path", keys: "Enter" },
        { group: "Keys", text: "Undo a path point", keys: "Backspace" },
        { group: "Keys", text: "Finish a crop", keys: "Enter" },
        { group: "Keys", text: "Cancel / leave (during a drag: put it back)", keys: "Esc" }
    ]
    mouseRows: [
        { group: "Mouse", text: "Set print area", keys: "Alt+drag on empty space" },
        { group: "Mouse", text: "Copy", keys: "Alt+drag an item" },
        { group: "Mouse", text: "Keep a move on a line", keys: "Shift while dragging" },
        { group: "Mouse", text: "Skip snapping", keys: "Ctrl while dragging" },
        { group: "Mouse", text: "Free proportions", keys: "Shift+drag a corner" },
        { group: "Mouse", text: "Resize from the center", keys: "Alt+drag a handle" },
        { group: "Mouse", text: "Skew", keys: "Ctrl+Shift+drag a side handle" },
        { group: "Mouse", text: "Turn in steps", keys: "Shift+drag the round handle" },
        { group: "Mouse", text: "Lines at 45° steps", keys: "Shift while drawing" },
        { group: "Mouse", text: "Draw from the center", keys: "Alt while drawing" },
        { group: "Mouse", text: "Pan", keys: "Space+drag" },
        { group: "Mouse", text: "Pan", keys: "Middle-drag" },
        { group: "Mouse", text: "Zoom", keys: "Wheel" },
        { group: "Mouse", text: "Edit Background", keys: "Double-click the Background row" }
    ]
}
