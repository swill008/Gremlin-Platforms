// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style

import "flow_values.js" as Values

// The window for several selected boxes in the Binding Flow Editor (16 S83, S324; contract 3.9,
// picture C-8; the user's open question 3 a: "Edit Settings of 3 Boxes..." is a window made for
// several boxes, not each kind's whole form). It holds the values the boxes show (the ones edited
// on the box, without the summary-only ones and the shared items), plus Label and Activate on
// press / release, with "(mixed)" in each field where the boxes differ; boxes of different kinds
// get Label and Activate only. A change is held here until OK, which is one Undo step for all the
// boxes ("Edit 3 boxes"); a "(mixed)" field nobody touched writes nothing, each box keeps its
// own value; Cancel changes nothing. It floats like FlowBoxSettings.qml, never modal, and is
// the one settings dialog (OK and Cancel are the window's box.ok and box.cancel).
// Depends on question 3 a (contract section 9): a window made for several boxes, not each kind's form.
//
// `editor` is the FlowEditor: boxesSet(key, to) changes this window's copy; boxOk(draft) answers
// "" when applied, else the sentence (a box changed meanwhile, 16 S87: the window stays open with
// it); boxCancel(draft). `openWith` takes boxes_edit's answer {form, title, boxes, fields:
// [{key, label, editor, value | mixed: true, choices?}], label: {value | mixed}, activation:
// {press, release | mixed} | null, draft?}.
Rectangle {
    id: _dlg

    property var editor: null
    property bool isOpen: false
    property string title: ""
    property var boxes: []
    property int draft: 0
    property var fields: []
    property var labelState: ({ "value": "", "mixed": false })
    property var activation: null
    property string error: ""
    property bool _placed: false

    readonly property bool _stopped: !editor || !editor.running
    readonly property alias errorText: _error

    visible: isOpen
    width: Math.min(Style.dp(460), parent ? parent.width - Style.dp(40) : Style.dp(460))
    height: Math.min(_column.implicitHeight + 2 * Style.dp(10), parent ? parent.height - Style.dp(40) : Style.dp(600))
    radius: Style.dp(6)
    color: Style.bgCard
    border.color: Style.lineStrong

    function openWith(j) {
        if (isOpen && JSON.stringify(boxes) === JSON.stringify(j.boxes || [])) {
            return
        }
        title = String(j.title || "")
        boxes = j.boxes || []
        draft = Number(j.draft) || 0
        fields = j.fields || []
        labelState = j.label || { "value": "", "mixed": false }
        activation = j.activation || null
        error = ""
        isOpen = true
        if (!_placed && parent) {
            x = Math.round((parent.width - width) / 2)
            y = Math.round(Math.max(Style.dp(40), (parent.height - height) / 3))
            _placed = true
        }
    }

    // A field's value as the window shows it: "" and a "(mixed)" mark when the boxes differ.
    function fieldText(f) {
        return f.mixed ? "" : String(f.value === undefined || f.value === null ? "" : f.value)
    }

    // Changes a field (a key of `fields`, or "label") in this window's copy: the editor's
    // boxesSet keeps it until OK, and the field is no longer mixed.
    function setField(key, to) {
        if (!isOpen)
            return ""
        var r = Values.refusalOf(editor ? editor.boxesSet(key, JSON.stringify(to)) : "")
        if (r !== "") {
            error = r
            return r
        }
        error = ""
        if (key === "label") {
            labelState = { "value": String(to), "mixed": false }
            return ""
        }
        var next = []
        for (var i = 0; i < fields.length; i++) {
            var f = fields[i]
            next.push(f.key === key ? Object.assign({}, f, { "value": to, "mixed": false }) : f)
        }
        fields = next
        return ""
    }

    // Activate on press / release: a flag changed in this window's copy.
    function setActivation(which, on) {
        var key = which === "press" ? "activateOnPress" : "activateOnRelease"
        var r = Values.refusalOf(editor ? editor.boxesSet(key, JSON.stringify(on)) : "")
        if (r !== "") {
            error = r
            return r
        }
        var a = Object.assign({}, activation || {})
        a[which] = { "value": on }
        activation = a
        return ""
    }

    function _flag(which) {
        if (!activation)
            return Qt.Unchecked
        // {"press": {"value": bool} | {"mixed": true}, "release": same} (S6).
        var f = activation[which]
        if (!f || f.mixed === true)
            return f ? Qt.PartiallyChecked : Qt.Unchecked
        return f.value ? Qt.Checked : Qt.Unchecked
    }

    // OK (flowEditor.box.ok): "" when applied (the window closes), else the sentence (the action
    // answers it as a refusal); the window stays open under it.
    function ok() {
        if (!isOpen)
            return ""
        var r = Values.refusalOf(editor ? editor.boxOk(draft) : "")
        if (r !== "") {
            error = r
            return r
        }
        _release()
        return ""
    }

    // Cancel (flowEditor.box.cancel): every draft is let go and nothing changes.
    function cancel() {
        if (!isOpen)
            return
        if (editor)
            editor.boxCancel(draft)
        _release()
    }

    // The editor closed it (another profile opened, a box went).
    function closeNow() {
        if (isOpen)
            _release()
    }

    function _release() {
        isOpen = false
        boxes = []
        fields = []
        draft = 0
        error = ""
    }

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

        RowLayout {
            Layout.fillWidth: true
            Label {
                objectName: "flowBoxesTitle"
                Layout.fillWidth: true
                text: _dlg.title
                elide: Text.ElideRight
                font.pixelSize: Style.dp(13)
                font.bold: true
                color: Style.fg
                DragHandler {
                    target: _dlg
                    xAxis.minimum: 0
                    xAxis.maximum: _dlg.parent ? _dlg.parent.width - _dlg.width : 0
                    yAxis.minimum: 0
                    yAxis.maximum: _dlg.parent ? _dlg.parent.height - Style.dp(40) : 0
                }
            }
        }

        GridLayout {
            Layout.fillWidth: true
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
                objectName: "flowBoxesLabel"
                Layout.fillWidth: true
                selectByMouse: true
                text: _dlg.labelState.mixed ? "" : String(_dlg.labelState.value || "")
                placeholderText: _dlg.labelState.mixed ? "(mixed)" : ""
                onEditingFinished: {
                    var was = _dlg.labelState.mixed ? "" : String(_dlg.labelState.value || "")
                    if (text !== was)
                        _dlg.setField("label", text)
                }
            }

            Repeater {
                model: _dlg.fields
                delegate: Item {
                    id: _fieldRow
                    required property var modelData
                    required property int index
                    Layout.columnSpan: 2
                    Layout.fillWidth: true
                    implicitHeight: _fieldGrid.implicitHeight
                    GridLayout {
                        id: _fieldGrid
                        width: parent.width
                        columns: 2
                        columnSpacing: Style.dp(8)
                        Label {
                            Layout.preferredWidth: _label.x > 0 ? _label.x - Style.dp(8) : implicitWidth
                            Layout.maximumWidth: _label.x > 0 ? _label.x - Style.dp(8) : implicitWidth
                            elide: Text.ElideRight
                            text: _fieldRow.modelData.label
                            color: Style.fg
                        }
                        // A list: the field's choices, "(mixed)" while the boxes differ.
                        ComboBox {
                            objectName: "flowBoxesList:" + _fieldRow.modelData.key
                            visible: _fieldRow.modelData.editor === "list"
                            Layout.fillWidth: true
                            Layout.maximumWidth: _fieldGrid.width
                            model: _fieldRow.modelData.choices || []
                            textRole: "text"
                            currentIndex: {
                                if (_fieldRow.modelData.mixed)
                                    return -1
                                var c = _fieldRow.modelData.choices || []
                                for (var i = 0; i < c.length; i++) {
                                    if (c[i].value === _fieldRow.modelData.value)
                                        return i
                                }
                                return -1
                            }
                            displayText: _fieldRow.modelData.mixed ? "(mixed)" : currentText
                            onActivated: (i) => _dlg.setField(_fieldRow.modelData.key,
                                                              (_fieldRow.modelData.choices || [])[i].value)
                        }
                        // A number or a text: "(mixed)" is the placeholder while the boxes differ; a
                        // field nobody touched writes nothing.
                        TextField {
                            objectName: "flowBoxesField:" + _fieldRow.modelData.key
                            visible: _fieldRow.modelData.editor !== "list"
                            Layout.fillWidth: true
                            selectByMouse: true
                            text: _dlg.fieldText(_fieldRow.modelData)
                            placeholderText: _fieldRow.modelData.mixed ? "(mixed)" : ""
                            onEditingFinished: {
                                if (text !== _dlg.fieldText(_fieldRow.modelData))
                                    _dlg.setField(_fieldRow.modelData.key, text)
                            }
                        }
                    }
                }
            }

            Item { visible: _dlg.activation !== null; implicitWidth: 1 }
            RowLayout {
                visible: _dlg.activation !== null
                spacing: Style.dp(12)
                CheckBox {
                    objectName: "flowBoxesPress"
                    property string actionId: "flowEditor.boxes.set"
                    tristate: true
                    text: "Activate on press"
                    checkState: _dlg._flag("press")
                    onToggled: _dlg.setActivation("press", checkState === Qt.Checked)
                }
                CheckBox {
                    objectName: "flowBoxesRelease"
                    property string actionId: "flowEditor.boxes.set"
                    tristate: true
                    text: "Activate on release"
                    checkState: _dlg._flag("release")
                    onToggled: _dlg.setActivation("release", checkState === Qt.Checked)
                }
            }
        }

        Label {
            id: _error
            objectName: "flowBoxesError"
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
                objectName: "flowBoxesCancel"
                property string actionId: "flowEditor.box.cancel"
                text: "Cancel"
                onClicked: _dlg.cancel()
            }
            Button {
                objectName: "flowBoxesOk"
                property string actionId: "flowEditor.box.ok"
                text: "OK"
                highlighted: true
                enabled: _dlg._stopped
                onClicked: _dlg.ok()
            }
        }
    }
}
