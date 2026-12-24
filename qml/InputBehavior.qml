// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Profile
import Gremlin.Style

import "confirm.js" as Confirm
import "action_kinds.js" as ActionKinds
import "treat_as.js" as TreatAs

Item {
    id: _root

    property InputItemBindingModel inputBinding
    // Why an edit is refused now ("" when none: the profile runs, 04 S49): the model's `refusal`,
    // the same name and meaning as the Binding Flow Editor's; the rows answer it as their reason.
    readonly property string refusal: inputBinding ? inputBinding.refusal : ""
    readonly property bool hasChoice: inputBinding
        && inputBinding.inputType !== "button"
        && inputBinding.inputType !== "key"

    // Switching behavior removes the connections out of the binding's start (the boxes stay),
    // so ask first (05 S46). The dialog's OK writes the change; Cancel drops it.
    function treatAs(kind) {
        var b = inputBinding
        if (!b || b.behavior == kind)
            return
        var n = b.actionCount()
        if (n === 0) {
            b.behavior = kind
            return
        }
        // 01 S140: the shared question (Enter and Esc cancel).
        // The words are treat_as.js's, the one owner (the box's in-place Treat as asks the same).
        var q = TreatAs.question(kind, n, false)
        q.onAccept = function() {
            if (_root.inputBinding === b)
                b.behavior = kind
        }
        Confirm.ask(_root, q)
    }

    Component.onCompleted: ActionKinds.attach(_root, "behavior", [
        ActionKinds.press("editor.behavior.treatAs.button", "Button",
            function(n, a) { n.treatAs("button") },
            { checked: function(n) { return n.inputBinding && n.inputBinding.behavior == "button" },
              destructive: true, undoable: true,
              enabled: function(n) { return n.hasChoice && n.refusal === "" },
              reason: function(n) { return n.refusal !== "" ? n.refusal : "This input has no choice." } }),
        ActionKinds.press("editor.behavior.treatAs.axis", "Axis",
            function(n, a) { n.treatAs("axis") },
            { checked: function(n) { return n.inputBinding && n.inputBinding.behavior == "axis" },
              destructive: true, undoable: true,
              enabled: function(n) { return n.refusal === "" && n.hasChoice && n.inputBinding.inputType == "axis" },
              reason: function(n) { return n.refusal !== "" ? n.refusal : "Only an axis can be treated as an axis." } }),
        ActionKinds.press("editor.behavior.treatAs.hat", "Hat",
            function(n, a) { n.treatAs("hat") },
            { checked: function(n) { return n.inputBinding && n.inputBinding.behavior == "hat" },
              destructive: true, undoable: true,
              enabled: function(n) { return n.refusal === "" && n.hasChoice && n.inputBinding.inputType == "hat" },
              reason: function(n) { return n.refusal !== "" ? n.refusal : "Only a hat can be treated as a hat." } }),
    ])
    Component.onDestruction: ActionKinds.detach(_root, "behavior")

    implicitWidth: hasChoice ? _content.implicitWidth : 0
    implicitHeight: hasChoice ? _content.implicitHeight : 0

    RowLayout {
        id: _content

        visible: _root.hasChoice

        Label {
            leftPadding: Style.dp(20)
            text: "Treat as"
        }

        RadioButton {
            autoExclusive: false
            checkable: false
            text: "Button"
            actionId: "editor.behavior.treatAs.button"
            property bool shown: _root.inputBinding && _root.inputBinding.behavior == "button"
            onShownChanged: if (!pressed) checked = shown
            Component.onCompleted: checked = shown
            onClicked: ActionKinds.run(_root, actionId)
        }

        RadioButton {
            autoExclusive: false
            checkable: false
            text: "Axis"
            actionId: "editor.behavior.treatAs.axis"

            visible: _root.inputBinding && _root.inputBinding.inputType == "axis"
            property bool shown: _root.inputBinding && _root.inputBinding.behavior == "axis"
            onShownChanged: if (!pressed) checked = shown
            Component.onCompleted: checked = shown
            onClicked: ActionKinds.run(_root, actionId)
        }

        RadioButton {
            autoExclusive: false
            checkable: false
            text: "Hat"
            actionId: "editor.behavior.treatAs.hat"

            visible: _root.inputBinding && _root.inputBinding.inputType == "hat"
            property bool shown: _root.inputBinding && _root.inputBinding.behavior == "hat"
            onShownChanged: if (!pressed) checked = shown
            Component.onCompleted: checked = shown
            onClicked: ActionKinds.run(_root, actionId)
        }
    }
}
