// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts

import Gremlin.Style
import Gremlin.UI

// The Response Curve action's own editor (one owner for curves:
// action_plugins/response_curve) on the edited Advanced curve, made
// with its action set (the editor reads action.deadzone as it is made).
// parts is which part of the editor this one shows (its partsShown):
// "type" the curve-type row, "grid" the grid alone on the chart square,
// "values" the Chosen Point and Deadzone rows; set as it is made, so it
// never lays out as the whole editor. Every instance has the chart's
// size, since each sets the model's widget size. Its height is
// item.implicitHeight, never the Loader's: a cleared Loader keeps the
// last item's implicit size.
Loader {
    required property var win
    id: _editorLoader
    property var editor: null
    property string parts: "all"
    onEditorChanged: _load()
    Component.onCompleted: _load()
    function _load() {
        if (!editor || !editor.qmlPath) {
            setSource("")
            return
        }
        setSource(Qt.resolvedUrl(editor.qmlPath),
                  { action: editor, partsShown: parts })
    }
    // RestoreNone: the editor is replaced as a whole, so there is
    // nothing to restore.
    Binding {
        target: _editorLoader.item
        property: "fixedSize"
        restoreMode: Binding.RestoreNone
        value: win._chartSize
        when: !!_editorLoader.item && _editorLoader.item.fixedSize !== undefined
    }
    // A finished edit ends one Undo step.
    Connections {
        target: _editorLoader.item
        ignoreUnknownSignals: true
        function onEditFinished() { win._commit() }
    }
}
