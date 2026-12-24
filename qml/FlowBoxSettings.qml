// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// A box's settings in the Binding Flow Editor (16 S83-S85, S87, S92, S127, S128; 05 S26-S32,
// S189, S194): a floating panel inside the editor window, never modal, so the chart can be
// scrolled, zoomed and its boxes moved while it is open. It is titled "<action> · <device>
// · <control> · Mode <mode>" and stays on that mode. Above the form: the box's label and
// Activate on press / release (when the box's kind can change them); below it: Cancel and
// OK. OK applies the settings as one Undo step; Cancel changes nothing; × asks first when
// there are changes (05 S26). One dialog at a time (wave 2 question 4 a). While the profile
// is running it opens to read: greyed, OK greyed (16 S92, 13 S167). A refused OK (the box
// changed meanwhile, 16 S87) keeps it open with the sentence under the buttons.
//
// A box's form is the action's own (`BoxForm { draft }` gives its model, as ActionNode
// loaded it: setSource(qmlPath, {action})); the form gets `inLoop` and `shownMode` when it
// declares them (wave 2 question 14 a: the dialog's own mode). The control box (draft 0,
// 16 S85) loads FlowControlSettings.qml with the binding model the editor holds for it.
// Part of WindowBindingFlowEditor.qml (_boxDialog); names it uses are the window's.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Backend
import Gremlin.Menus
import Gremlin.Style

Rectangle {
    id: _dlg

    property bool isOpen: false
    property string boxId: ""
    property int draft: 0
    property string title: ""
    property string mode: ""
    property bool inLoop: false
    // "Shared with …" (05 S62): the other controls whose bindings reach this box; "" when none.
    property string sharedWith: ""
    // A refused OK's sentence (16 S87), shown under the buttons until the next try.
    property string error: ""
    property bool _placed: false

    readonly property var model: draft !== 0 ? _boxForm.action : null
    readonly property bool _stopped: !_win.editor.running
    // Activate on press / release: a button's box, and a box nothing reaches yet (behavior
    // "", stage 1 question 7 a); hidden for an axis or hat (16 S83, ActionNode's rule).
    readonly property bool _activation: !!model && !!model.canChangeActivation
                                        && (model.actionBehavior === "button" || model.actionBehavior === "")

    visible: isOpen
    width: Math.min(Style.dp(500), parent ? parent.width - Style.dp(40) : Style.dp(500))
    height: Math.min(_column.implicitHeight + 2 * Style.dp(10), parent ? parent.height - Style.dp(40) : Style.dp(600))
    radius: Style.dp(6)
    color: Style.bgCard
    border.color: _flash.running ? Style.accent : Style.lineStrong
    border.width: _flash.running ? 2 : 1

    BoxForm { id: _boxForm }

    // Opens for edit_box's answer {form, title, box, mode, in_loop, draft}. The dialog that is
    // open already comes to the front with its edits kept (one at a time); told again after
    // its mode was renamed, it takes the new title and mode (05 S29).
    function openWith(j) {
        if (isOpen && String(j.box) === boxId && Number(j.draft) === draft) {
            title = String(j.title || "")
            mode = String(j.mode || "")
            sharedWith = String(j.shared_with || "")
            if (_form.item && _form.item.shownMode !== undefined)
                _form.item.shownMode = mode
            _flash.restart()
            return
        }
        if (isOpen)
            _release()
        boxId = String(j.box)
        draft = Number(j.draft) || 0
        title = String(j.title || "")
        mode = String(j.mode || "")
        inLoop = !!j.in_loop
        sharedWith = String(j.shared_with || "")
        error = ""
        isOpen = true
        if (!_placed && parent) {
            x = Math.round((parent.width - width) / 2)
            y = Math.round(Math.max(Style.dp(40), (parent.height - height) / 3))
            _placed = true
        }
        if (draft !== 0) {
            _boxForm.draft = draft
            var m = _boxForm.action
            if (m)
                _form.setSource(Qt.resolvedUrl(m.qmlPath), { action: m })
        } else {
            _form.setSource(Qt.resolvedUrl("FlowControlSettings.qml"),
                            { inputBinding: _win.editor.controlBoxModel() })
        }
    }

    // OK (flowEditor.box.ok): "" when applied (the dialog closes), else Commands.refused.
    function ok() {
        if (!isOpen)
            return ""
        var r = String(_win.editor.boxOk(draft) || "")
        if (r.length) {
            error = r
            return Commands.refused(r)
        }
        _release()
        return ""
    }

    // Cancel (flowEditor.box.cancel): nothing changes.
    function cancel() {
        if (!isOpen)
            return
        var d = draft
        _form.source = ""
        _win.editor.boxCancel(d)
        _release()
    }

    // The editor closed it (a deleted mode, another profile: 05 S29, S30).
    function closeNow() {
        if (isOpen)
            _release()
    }

    function _release() {
        _form.source = ""
        _boxForm.draft = 0
        isOpen = false
        sharedWith = ""
        boxId = ""
        draft = 0
        error = ""
    }

    function _checkBox(box) {
        if (box !== boxId)
            throw Commands.fail("bad_args", "The settings open are for " + boxId + ", not " + box + ".")
        if (!model)
            throw Commands.fail("bad_args", "The control's box has no label or activation.")
    }

    // flowEditor.box.set.label {box, label}.
    function setLabel(box, label) {
        _checkBox(box)
        model.actionLabel = label
        return undefined
    }

    // flowEditor.box.set.activateOnPress / activateOnRelease {box, on}.
    function setActivation(box, which, on) {
        _checkBox(box)
        if (!_activation)
            throw Commands.fail("bad_args", "This box's activation can't be changed.")
        if (which === "press")
            model.activateOnPress = on
        else
            model.activateOnRelease = on
        return undefined
    }

    // The open dialog asked for again: its border lights for a moment.
    Timer {
        id: _flash
        interval: 700
    }

    // Presses on the panel stay on it (not on the chart below).
    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        onWheel: (w) => w.accepted = true
    }

    ColumnLayout {
        id: _column
        anchors.fill: parent
        anchors.margins: Style.dp(10)
        spacing: Style.dp(8)

        // The title bar: drag it to move the panel.
        RowLayout {
            Layout.fillWidth: true
            spacing: Style.dp(8)
            Label {
                objectName: "flowBoxTitle"
                Layout.fillWidth: true
                text: _dlg.title
                elide: Text.ElideRight
                font.pixelSize: Style.dp(13)
                font.bold: true
                color: Style.fg
                // A cut title (a long device name) shows in full on hover (09 S196).
                HoverHandler { id: _titleHover }
                ToolTip.visible: _titleHover.hovered && truncated
                ToolTip.text: text
                DragHandler {
                    target: _dlg
                    xAxis.minimum: 0
                    xAxis.maximum: _dlg.parent ? _dlg.parent.width - _dlg.width : 0
                    yAxis.minimum: 0
                    yAxis.maximum: _dlg.parent ? _dlg.parent.height - Style.dp(40) : 0
                }
            }
            Label {
                objectName: "flowBoxClose"
                font.family: Style.iconFont
                font.pixelSize: Style.dp(12)
                text: "\uF62A"
                color: _closeArea.containsMouse ? Style.fg : Style.fgMuted
                MouseArea {
                    id: _closeArea
                    // × is Cancel, after the question when there are changes (05 S26).
                    property string actionId: "flowEditor.box.cancel"
                    anchors.fill: parent
                    anchors.margins: -Style.dp(4)
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: _win.guardSettings(function() { _win.act("box.cancel") })
                }
                ToolTip.visible: _closeArea.containsMouse
                ToolTip.text: "Close"
            }
        }

        Label {
            objectName: "flowBoxShared"
            Layout.fillWidth: true
            visible: _dlg.sharedWith.length > 0
            text: _dlg.sharedWith
            wrapMode: Text.WordWrap
            color: Style.fgMuted
        }

        // The box's label and its activation (16 S83, question 3).
        GridLayout {
            Layout.fillWidth: true
            visible: _dlg.model !== null
            enabled: _dlg._stopped
            columns: 2
            columnSpacing: Style.dp(8)
            rowSpacing: Style.dp(4)
            Label {
                text: "Label"
                color: Style.fg
            }
            TextField {
                id: _label
                objectName: "flowBoxLabel"
                property string actionId: "flowEditor.box.set.label"
                Layout.fillWidth: true
                selectByMouse: true
                text: _dlg.model ? String(_dlg.model.actionLabel || "") : ""
                onEditingFinished: {
                    if (_dlg.model && text !== String(_dlg.model.actionLabel || ""))
                        _win.act("box.set.label", { box: _dlg.boxId, label: text })
                }
            }
            Item { visible: _dlg._activation; implicitWidth: 1 }
            RowLayout {
                visible: _dlg._activation
                spacing: Style.dp(12)
                CheckBox {
                    property string actionId: "flowEditor.box.set.activateOnPress"
                    text: "Activate on press"
                    checked: !!(_dlg.model && _dlg.model.activateOnPress)
                    onToggled: _win.act("box.set.activateOnPress", { box: _dlg.boxId, on: checked })
                }
                CheckBox {
                    property string actionId: "flowEditor.box.set.activateOnRelease"
                    text: "Activate on release"
                    checked: !!(_dlg.model && _dlg.model.activateOnRelease)
                    onToggled: _win.act("box.set.activateOnRelease", { box: _dlg.boxId, on: checked })
                }
            }
        }

        // The action's own form (16 S127, S129). While the profile runs the form is greyed but
        // still scrolls, so a long one can be read to the end (16 S92, 05 S32).
        ScrollView {
            id: _scroll
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.preferredHeight: Math.min(_form.implicitHeight, Style.dp(520))
            contentWidth: availableWidth
            clip: true
            Loader {
                id: _form
                width: _scroll.availableWidth
                enabled: _dlg._stopped
                onLoaded: {
                    if (item.inLoop !== undefined)
                        item.inLoop = _dlg.inLoop
                    if (item.shownMode !== undefined)
                        item.shownMode = _dlg.mode
                }
            }
        }

        Label {
            objectName: "flowBoxError"
            Layout.fillWidth: true
            visible: _dlg.error.length > 0
            text: _dlg.error
            wrapMode: Text.WordWrap
            color: Style.dangerText
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: Style.dp(8)
            Item { Layout.fillWidth: true }
            Button {
                objectName: "flowBoxCancel"
                property string actionId: "flowEditor.box.cancel"
                text: "Cancel"
                onClicked: _win.act("box.cancel")
            }
            Button {
                objectName: "flowBoxOk"
                property string actionId: "flowEditor.box.ok"
                text: "OK"
                highlighted: true
                enabled: _dlg._stopped
                onClicked: _win.act("box.ok")
            }
        }
    }
}
