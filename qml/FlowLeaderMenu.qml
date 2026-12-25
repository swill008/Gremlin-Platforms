// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Binding Flow Editor's Leader menu (16 S57, S61; to-do 272, L5, L10, L11): between
// Arrange and Options, the same rows as the canvas's right-click menu on a leader, with the
// Device Mapping Editor's names (07 S134: one menu to learn). The rows come from
// flow_leader_menu.js rows(), the one builder both menus read; this file only draws them as a
// menu's items each time it opens, so what is greyed (no leader selected, no spine to delete,
// the profile running for an end's detach) is always current. Each row runs a declared
// flowEditor.leader.* action through the window's act(id, args).
// Part of FlowMenuBar.qml; names it uses are the window's.

import QtQuick
import QtQuick.Dialogs

import Gremlin.Menus

import "flow_leader_menu.js" as LeaderMenu

ThemedMenu {
    id: _leaderMenu
    objectName: "flowMenuLeader"
    title: "Leader"
    compact: false

    beforeShow: function() { _leaderMenu.rebuild() }

    // Leader Color…: the ids it is for are kept while the dialog is open.
    property string _colorIds: ""
    ColorDialog {
        id: _colorDlg
        title: "Choose Color"
        onAccepted: _win.act("leader.style", { ids: _leaderMenu._colorIds, color: selectedColor.toString() }, "menu-item")
    }

    // A row of the model: its action id comes from the builder.
    readonly property Component _itemComp: Component {
        ThemedMenuItem {
            id: _row
            property var row: null
            property var pick: null
            actionId: row && row.actionId ? String(row.actionId) : ""
            enabled: row ? row.enabled !== false : false
            hint: row && row.hint ? String(row.hint) : ""
            danger: !!(row && row.danger)
            onTriggered: {
                if (pick)
                    pick()
                else if (row && row.run)
                    row.run()
            }
        }
    }
    readonly property Component _subComp: Component {
        ThemedMenu {
            compact: false
        }
    }
    readonly property Component _sepComp: Component { ThemedMenuSeparator {} }

    function _clear(host) {
        while (host.count > 0) {
            var it = host.itemAt(0)
            if (it.subMenu) {
                var sm = it.subMenu
                host.removeMenu(sm)
                sm.destroy()
            } else {
                host.removeItem(it)
                it.destroy()
            }
        }
    }

    // Adds `list` (a model's rows) to `host`.
    function _fill(host, list) {
        for (var i = 0; i < list.length; i++) {
            var r = list[i]
            if (r.kind === "separator") {
                host.addItem(_sepComp.createObject(host.contentItem))
            } else if (r.kind === "choice" || r.kind === "submenu") {
                var sub = _subComp.createObject(host, { title: r.text, enabled: r.enabled !== false })
                if (r.kind === "submenu") {
                    _fill(sub, r.quick || [])
                } else {
                    for (var j = 0; j < r.options.length; j++) {
                        var o = r.options[j]
                        sub.addItem(_itemComp.createObject(sub.contentItem, {
                            row: { actionId: r.actionId, enabled: r.enabled },
                            text: o.text, checkable: true, checked: !!o.checked,
                            pick: (function(run, v) { return function() { run(v) } })(r.run, o.value) }))
                    }
                }
                host.addMenu(sub)
            } else {
                host.addItem(_itemComp.createObject(host.contentItem, {
                    row: r, text: r.text, checkable: r.kind === "toggle", checked: !!r.checked }))
            }
        }
    }

    function rebuild() {
        _clear(_leaderMenu)
        var m = LeaderMenu.rows(_win, {
            ctx: null,
            run: function(id, args) { _win.act(id, args, "menu-item") },
            pickColor: function(ids, current) {
                _leaderMenu._colorIds = ids
                if (current.length)
                    _colorDlg.selectedColor = current
                _colorDlg.open()
            }
        })
        var first = true
        for (var i = 0; i < m.sections.length; i++) {
            var s = m.sections[i]
            if (!s || !s.items.length)
                continue
            if (!first)
                _leaderMenu.addItem(_sepComp.createObject(_leaderMenu.contentItem))
            first = false
            // The last group carries no heading (the approved picture).
            if (s.key !== "line")
                _leaderMenu.addItem(_itemComp.createObject(_leaderMenu.contentItem, {
                    row: { enabled: false }, text: s.title, noAction: "A heading; it runs nothing." }))
            _fill(_leaderMenu, s.items)
        }
    }
}
