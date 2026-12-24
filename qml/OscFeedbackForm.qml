// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Style
import "control_menu.js" as ControlMenu

// A feedback row's editor, as a window on the OSC page (09 S155, S198): the
// OSC page's other row forms open the same way. It hosts OscFeedbackEditor on
// the model's draft (OscLayoutModel.feedbackEditor). OK writes the draft as
// one page Undo step that passes the lock, Cancel drops it; closing the window
// either way ends the draft. Usable while a profile runs. One at a time.
Popup {
    id: _root
    objectName: "oscFeedbackForm"

    // The OSC page's layout model (beginFeedback, commitFeedback,
    // discardFeedback, endFeedback, feedbackEditor).
    property var layout: null
    // The feedback row being edited, and its shown name.
    property string key: ""
    property string title: ""

    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    focus: true
    closePolicy: Popup.CloseOnEscape
    padding: Style.dp(20)
    width: Style.dp(560)

    background: Rectangle {
        color: Style.bgCard
        border.color: Style.lineStrong
        border.width: 1
        radius: Style.dp(8)
    }

    // Opens the editor on the feedback row `rowKey`; false when the model has
    // no draft for it. Another row's editor still open is closed first (the
    // draft ends with it).
    function openFor(rowKey, rowTitle) {
        if (opened && key === rowKey)
            return true
        if (opened)
            close()
        var draft = layout ? layout.beginFeedback(rowKey) : null
        if (!draft || !draft.key)
            return false
        key = rowKey
        title = rowTitle
        open()
        return true
    }

    // OK: one page step; the window closes when the model took it.
    function accept() {
        if (layout && layout.commitFeedback())
            close()
    }

    // Cancel: the draft is dropped.
    function cancel() {
        if (layout)
            layout.discardFeedback()
        close()
    }

    // Any close (OK, Cancel, Esc, the row gone) ends the draft.
    onClosed: {
        if (layout)
            layout.endFeedback()
    }

    // The action list (13 S119): this window's actions, declared under the
    // window's token (the window sets `_actions`); gone when it unloads.
    property string _actionOwner: ""
    readonly property var _hostWindow: _root.parent ? _root.parent.Window.window : null
    function _declareActions() {
        ControlMenu.undeclare(_actionOwner)
        _actionOwner = ControlMenu.declare(_hostWindow, "osc.feedbackForm", [
            { id: "osc.feedbackEditor.ok", text: "OK", page: "osc",
              enabled: function() { return opened },
              reason: function() { return "The feedback window is not open." },
              run: function() { accept() } },
            { id: "osc.feedbackEditor.cancel", text: "Cancel", page: "osc",
              enabled: function() { return opened },
              reason: function() { return "The feedback window is not open." },
              run: function() { cancel() } }
        ])
    }
    on_HostWindowChanged: _declareActions()
    Connections {
        target: _root._hostWindow
        ignoreUnknownSignals: true
        function on_ActionsChanged() { _root._declareActions() }
    }
    Component.onCompleted: _declareActions()
    Component.onDestruction: ControlMenu.undeclare(_actionOwner)

    contentItem: ColumnLayout {
        spacing: Style.dp(12)
        Label {
            objectName: "oscFeedbackFormTitle"
            text: _root.title
            color: Style.fg
            font.bold: true
            font.pixelSize: Style.dp(15)
            elide: Text.ElideRight
            Layout.fillWidth: true
        }
        ScrollView {
            id: _scroll
            Layout.fillWidth: true
            Layout.preferredHeight: Math.min(_editorHost.implicitHeight, Style.dp(480))
            contentWidth: availableWidth
            clip: true
            // Made only while the window is open, so its declared actions
            // (osc.feedbackEditor.*) exist only with a draft to act on.
            Loader {
                id: _editorHost
                active: _root.opened
                width: _scroll.availableWidth
                sourceComponent: OscFeedbackEditor {
                    layout: _root.layout
                }
            }
        }
        RowLayout {
            Layout.alignment: Qt.AlignRight
            spacing: Style.dp(8)
            Button {
                actionId: "osc.feedbackEditor.ok"
                objectName: "oscFeedbackFormOk"
                text: "OK"
                highlighted: true
                onClicked: _root.accept()
            }
            Button {
                actionId: "osc.feedbackEditor.cancel"
                objectName: "oscFeedbackFormCancel"
                text: "Cancel"
                onClicked: _root.cancel()
            }
        }
    }
}
