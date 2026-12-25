// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Binding Flow Editor's keys (16 S58-S60, S101; they follow the Device Mapping Editor's,
// 07 S133): each runs the same declared action as its menu row, only while this window has
// the keyboard (not while its Keyboard Shortcuts window does) and nothing is being typed.
// Esc and Enter on the chart, and the wheel, are the chart's own (EDCANVAS).
// Part of WindowBindingFlowEditor.qml (_keys); names it uses are the window's.

import QtQuick

Item {
    id: _keys

    // False while the Keyboard Shortcuts window holds the keyboard: Qt reports one `active`
    // for this window and its transient children, so the child's own focus decides (as the
    // Device Mapping Editor's keysHere). A plain property, kept by refresh().
    property bool here: true

    function refresh() {
        var w = _win.shortcutsWindow
        var now = !(w.visible && w.contentItem.activeFocus)
        if (here !== now)
            here = now
    }

    // Only while the window has the keyboard and nothing is being typed.
    function ok() {
        if (!here)
            return false
        var f = _win.activeFocusItem
        return !(f && f.cursorPosition !== undefined && f.readOnly !== true)
    }

    Connections {
        target: _win.shortcutsWindow
        function onVisibleChanged() { _keys.refresh() }
    }
    Connections {
        target: _win.shortcutsWindow.contentItem
        function onActiveFocusChanged() { _keys.refresh() }
    }
    // Back in the editor: an unpinned Keyboard Shortcuts window closes (07 S100).
    onHereChanged: {
        var w = _win.shortcutsWindow
        if (here && w.visible && !w.pinned)
            w.close()
    }

    Shortcut {
        property string actionId: "flowEditor.profile.save"
        sequence: "Ctrl+S"
        enabled: _keys.here
        onActivated: _win.act("profile.save", {}, "shortcut")
    }
    Shortcut {
        property string actionId: "flowEditor.window.close"
        sequence: "Ctrl+W"
        enabled: _keys.here
        onActivated: _win.act("window.close", {}, "shortcut")
    }
    Shortcut {
        property string actionId: "flowEditor.undo"
        sequence: "Ctrl+Z"
        enabled: _keys.here
        onActivated: if (_keys.ok()) _win.act("undo", {}, "shortcut")
    }
    Shortcut {
        property string actionId: "flowEditor.redo"
        sequences: ["Ctrl+Y", "Ctrl+Shift+Z"]
        enabled: _keys.here
        onActivated: if (_keys.ok()) _win.act("redo", {}, "shortcut")
    }
    Shortcut {
        property string actionId: "flowEditor.select.all"
        sequence: "Ctrl+A"
        enabled: _keys.here
        onActivated: if (_keys.ok()) _win.act("select.all", {}, "shortcut")
    }
    Shortcut {
        property string actionId: "flowEditor.box.duplicate"
        sequence: "Ctrl+D"
        enabled: _keys.here
        onActivated: if (_keys.ok() && _win.oneSelectedBox().length) _win.act("box.duplicate", {}, "shortcut")
    }
    Shortcut {
        property string actionId: "flowEditor.delete"
        sequences: ["Delete", "Backspace"]
        enabled: _keys.here
        onActivated: if (_keys.ok()) _win.act("delete", {}, "shortcut")
    }
    Shortcut {
        property string actionId: "flowEditor.zoom"
        // Keys that need Shift for their sign also come as the shifted sign (07 S133).
        sequences: ["Ctrl+=", "Ctrl++"]
        enabled: _keys.here
        onActivated: _win.canvas.zoomStep(1)
        onActivatedAmbiguously: _win.canvas.zoomStep(1)
    }
    Shortcut {
        property string actionId: "flowEditor.zoom"
        sequence: "Ctrl+-"
        enabled: _keys.here
        onActivated: _win.canvas.zoomStep(-1)
    }
    Shortcut {
        property string actionId: "flowEditor.zoom"
        sequence: "Ctrl+0"
        enabled: _keys.here
        onActivated: _win.act("zoom", { percent: 100 }, "shortcut")
    }
    Shortcut {
        property string actionId: "flowEditor.zoomFit"
        sequence: "Ctrl+1"
        enabled: _keys.here
        onActivated: _win.act("zoomFit", {}, "shortcut")
    }
    Shortcut {
        property string actionId: "flowEditor.zoomToSelection"
        sequence: "Ctrl+2"
        enabled: _keys.here
        onActivated: _win.act("zoomToSelection", {}, "shortcut")
    }
    // View › Show Guides (the user, grid question 22 a; 07 S133).
    Shortcut {
        property string actionId: "flowEditor.guides.show"
        sequence: "Ctrl+;"
        enabled: _keys.here
        onActivated: if (_keys.ok()) _win.act("guides.show", {}, "shortcut")
    }
    // View › Grid › Show Grid, Snap to Grid, Snap to Entities (16 S59, D-16-NO-BANDS; 07 S133).
    Shortcut {
        property string actionId: "flowEditor.grid.show"
        sequence: "Ctrl+'"
        enabled: _keys.here
        onActivated: if (_keys.ok()) _win.act("grid.show", {}, "shortcut")
    }
    Shortcut {
        property string actionId: "flowEditor.snap.grid"
        // The shifted key also comes as its sign (Ctrl+"), as in the Device Mapping Editor.
        sequences: ["Ctrl+Shift+'", "Ctrl+\""]
        enabled: _keys.here
        onActivated: if (_keys.ok()) _win.act("snap.grid", {}, "shortcut")
        onActivatedAmbiguously: if (_keys.ok()) _win.act("snap.grid", {}, "shortcut")
    }
    Shortcut {
        property string actionId: "flowEditor.snap.entities"
        sequences: ["Ctrl+Shift+;", "Ctrl+:"]
        enabled: _keys.here
        onActivated: if (_keys.ok()) _win.act("snap.entities", {}, "shortcut")
        onActivatedAmbiguously: if (_keys.ok()) _win.act("snap.entities", {}, "shortcut")
    }
    Shortcut {
        property string actionId: "flowEditor.panel.fold"
        sequence: "F6"
        enabled: _keys.here
        onActivated: _win.act("panel.fold", { panel: "setup" }, "shortcut")
    }
    Shortcut {
        property string actionId: "flowEditor.panel.fold"
        sequence: "F7"
        enabled: _keys.here
        onActivated: _win.act("panel.fold", { panel: "library" }, "shortcut")
    }
    // Leader › Copy Format and Paste Format (L13; the Device Mapping Editor's keys, 07 S134).
    Shortcut {
        property string actionId: "flowEditor.leader.copyFormat"
        sequence: "Ctrl+Alt+C"
        enabled: _keys.here
        onActivated: if (_keys.ok()) _win.act("leader.copyFormat", {}, "shortcut")
    }
    Shortcut {
        property string actionId: "flowEditor.leader.pasteFormat"
        sequence: "Ctrl+Alt+V"
        enabled: _keys.here
        onActivated: if (_keys.ok()) _win.act("leader.pasteFormat", {}, "shortcut")
    }
    Shortcut {
        property string actionId: "flowEditor.help"
        sequence: "F1"
        enabled: _keys.here
        onActivated: _win.act("help", {}, "shortcut")
    }
    Shortcut {
        property string actionId: "flowEditor.shortcuts.open"
        sequence: "Ctrl+K"
        enabled: _keys.here
        onActivated: _win.act("shortcuts.open", {}, "shortcut")
    }
}
