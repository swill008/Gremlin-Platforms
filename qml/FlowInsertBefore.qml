// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The box **Before you insert "<name>"** in the Binding Flow Editor (16 S194-S197; 10 S69;
// picture 09; contract D 3.6): it opens only when inserting a flow needs a choice, modal on the
// editor's chart. It is LibraryBefore in its insert form (the outputs to send elsewhere, the
// modes to create, the Logical Device and OSC items to create, what the boxes do, Link...),
// then the closing line, a refused Insert's sentence, and **Cancel** and **Insert**. Every
// choice runs a declared id (13 S177, D-Q8 a): Send them to `flowEditor.insert.sendTo`, a
// Create checkbox `flowEditor.insert.create`, the buttons `flowEditor.insert.cancel` and
// `flowEditor.insert.ok`. Rust makes every word and the plan; this file lays them out.
// Part of WindowBindingFlowEditor.qml (_insertBefore); `_win` is the window.
//
//   Connections { target: _editor; function onOpenInsertBefore(json) { _insertBefore.show(json) }
//                 function onCloseInsertBefore() { _insertBefore.hide() } }

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style

Popup {
    id: _box

    objectName: "flowInsertBefore"

    // before_json's answer (null: not open).
    property var plan: null
    // The Rust side holds the box open: a close by Esc is its Cancel.
    property bool _held: false

    function _parse(text) {
        try {
            return JSON.parse(String(text || ""))
        } catch (e) {
            return null
        }
    }

    // Opens with (or shows) the box's model.
    function show(json) {
        var p = _parse(json)
        if (!p)
            return
        plan = p
        _before.take(p)
        _held = true
        if (!opened)
            open()
    }

    // Rust closed it (Insert done, Cancel, a Run started): no Cancel of our own.
    function hide() {
        _held = false
        plan = null
        close()
    }

    modal: true
    focus: true
    closePolicy: Popup.CloseOnEscape
    anchors.centerIn: parent
    width: Math.min(Style.dp(560), parent ? parent.width - Style.dp(40) : Style.dp(560))
    height: Math.min(_column.implicitHeight + 2 * padding, parent ? parent.height - Style.dp(40) : Style.dp(640))
    padding: Style.dp(14)

    onClosed: {
        if (_held)
            _win.act("insert.cancel", {})
        _held = false
    }

    background: Rectangle {
        radius: Style.dp(6)
        color: Style.bgCard
        border.color: Style.lineStrong
    }

    ScrollView {
        anchors.fill: parent
        clip: true

        ColumnLayout {
            id: _column
            width: _box.availableWidth
            spacing: Style.dp(10)

            LibraryBefore {
                id: _before
                Layout.fillWidth: true
                title: _box.plan ? String(_box.plan.title || "") : ""
                whose: "profile"
                onCreateToggled: (what, on) => _win.act("insert.create", { what: what, on: on })
                onOutputPicked: (name, to) => _win.act("insert.sendTo", { output: name, to: to })
            }

            Label {
                objectName: "flowInsertBeforeClosing"
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                textFormat: Text.PlainText
                text: _box.plan ? String(_box.plan.closing || "") : ""
                color: Style.fg
            }

            Label {
                objectName: "flowInsertBeforeRefused"
                Layout.fillWidth: true
                visible: text.length > 0
                wrapMode: Text.Wrap
                textFormat: Text.PlainText
                text: _box.plan ? String(_box.plan.refused || "") : ""
                color: Style.dangerText
            }

            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: Style.dp(8)
                Button {
                    actionId: "flowEditor.insert.cancel"
                    objectName: "flowInsertBeforeCancel"
                    text: "Cancel"
                    onClicked: _win.act("insert.cancel", {})
                }
                Button {
                    actionId: "flowEditor.insert.ok"
                    objectName: "flowInsertBeforeInsert"
                    text: "Insert"
                    highlighted: true
                    onClicked: _win.act("insert.ok", {})
                }
            }
        }
    }
}
