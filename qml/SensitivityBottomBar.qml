// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts

import Gremlin.Style
import Gremlin.UI

RowLayout {
    required property var win
    readonly property var _model: win._model
    id: _bottomBar
    Layout.fillWidth: true
    Layout.margins: win._margin
    spacing: Style.dp(12)

    Label {
        id: _saveNoteLabel
        objectName: "sensitivitySaveNote"
        readonly property real room: win._axisListWidth + Style.dp(24) + 1
        Layout.preferredWidth: win.deviceWide ? room : implicitWidth
        Layout.maximumWidth: win.deviceWide ? room : Style.dp(420)
        // Room for two lines always: the bar keeps its height.
        Layout.preferredHeight: 2 * Math.ceil(_noteMetrics.height)
        verticalAlignment: Text.AlignVCenter
        FontMetrics {
            id: _noteMetrics
            font: _saveNoteLabel.font
        }
        wrapMode: Text.WordWrap
        maximumLineCount: 2
        elide: Text.ElideRight
        text: win._saveNote.length ? win._saveNote : "Save saves every axis you've edited."
        color: win._saveNote.length ? Style.warn : Style.fgMuted
    }
    // Grey when the axis has no saved sensitivity or the profile runs.
    Button {
        actionId: "sensitivity.remove"
        id: _removeButton
        objectName: "sensitivityRemove"
        // The axis name is the user's: never past its room (09 S196, T26). The
        // button cuts the text with "…" and the tool tip holds the whole of it.
        Layout.maximumWidth: Style.dp(300)
        ToolTip.visible: hovered && width < implicitWidth
        ToolTip.text: text
        enabled: _model.hasSensitivity && !_model.running
        text: "Remove from " + (win._axisName.length ? win._axisName : "this axis")
        onClicked: win.act("remove")
    }
    // Greyed, the button gets no hover of its own: the reason is the tool tip, and
    // when the name is cut the whole of it follows the reason (09 S196, T26).
    DisabledReason {
        target: _removeButton
        reason: (_model.running ? "Not while the profile runs."
                                : "This axis has no saved sensitivity to remove.")
                + (_removeButton.width < _removeButton.implicitWidth
                   ? "\n" + _removeButton.text : "")
    }
    Item { Layout.fillWidth: true }
    // With unsaved edits it asks first (onClosing).
    Button {
        actionId: "sensitivity.cancel"
        objectName: "sensitivityCancel"
        text: "Cancel"
        leftPadding: Style.dp(24)
        rightPadding: Style.dp(24)
        onClicked: win.act("cancel")
    }
    Button {
        actionId: "sensitivity.save"
        id: _saveButton
        objectName: "sensitivitySave"
        leftPadding: Style.dp(28)
        rightPadding: Style.dp(28)
        text: "Save"
        font.bold: true
        highlighted: true
        enabled: _model.canSave && !_model.running
        onClicked: win.act("save")
    }
}
