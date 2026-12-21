// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick

// The Path and Freehand tools' line so far. Split out of VkbRigEditor.qml
// (to-do 224).
Canvas {
    id: _pathPreview
    property var ed: null
    anchors.fill: parent
    visible: ed.interactive && ed.pathDraft.length > 0
    z: 7
    antialiasing: true
    onPaint: {
        var ctx = getContext("2d")
        ctx.reset()
        ed.paintPathDraft(ctx)
    }
    Connections {
        target: ed
        function onTickChanged() { if (_pathPreview.visible) _pathPreview.requestPaint() }
        function onPathDraftChanged() { _pathPreview.requestPaint() }
    }
}
