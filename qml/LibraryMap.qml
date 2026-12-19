// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Device Map in the Library's details (10 S79): the map as it is stored, each label saying what
// its control does in the chosen mode, or its name. To look only, with no live stick.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Backend
import Gremlin.Style

ColumnLayout {
    id: _view

    required property var lib
    property string key: ""
    property var contents: null
    property bool narrow: false
    // The map has the whole window (Open Larger).
    property bool large: false

    signal sizeClicked()

    readonly property bool _hasMap: contents !== null && contents.hasMap === true
    readonly property var _modeNames: contents ? (contents.bindings || []).map(m => m.mode) : []
    property string _mode: ""
    readonly property string _modeShown: _modeNames.indexOf(_mode) >= 0 ? _mode : (_modeNames[0] || "")
    // "does" (what each control does) or "names".
    property string _show: "does"
    property int _ticket: 0
    property string _problem: ""
    property var _nodes: []
    property string _photo: ""

    spacing: Style.dp(8)

    // A changed picture's look copy (07 S43), as the Device Mapping Editor makes it.
    readonly property HardwareProfile _hw: HardwareProfile {}

    function _url(text) {
        var s = String(text || "")
        return !s.length || s.indexOf("file:") === 0 ? s : lib.fileUrl(s)
    }

    function reload() {
        if (!contents)
            return
        if (_hasMap)
            _ticket = lib.mapDoc(key, _modeShown, _show)
        else
            _nodes = []
    }
    onContentsChanged: Qt.callLater(reload)
    Component.onCompleted: Qt.callLater(reload)

    function _take(res) {
        _problem = res.ok ? "" : (res.error || "")
        // The editor writes into its nodes: a copy of its own.
        var list = res.ok ? JSON.parse(JSON.stringify(res.nodes || [])) : []
        for (var n of list) {
            if (!n || n.shape !== "image" || !n.src)
                continue
            n.srcUrl = _url(n.src)
            var look = n.look || {}
            if (look.bright || look.contrast || look.grey)
                n.lookUrl = String(_hw.adjustedPhotoUrl(n.srcUrl, {
                    bright: look.bright || 0, contrast: look.contrast || 0, grey: look.grey || 0
                }) || "")
        }
        _photo = _url(res.photo)
        _nodes = list
        Qt.callLater(_fit)
    }

    // Everything on the map in view.
    function _fit() {
        var ed = _card.editorItem
        if (!ed || !ed.face || _card.width < 8 || _card.height < 8)
            return
        var x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity
        for (var n of _nodes) {
            var b = ed.nodeBox(n)
            if (!b || !(b.w > 0) || !(b.h > 0))
                continue
            x0 = Math.min(x0, b.x)
            y0 = Math.min(y0, b.y)
            x1 = Math.max(x1, b.x + b.w)
            y1 = Math.max(y1, b.y + b.h)
        }
        if (x1 > x0 && y1 > y0)
            ed.face.fitEditorRect(x0, y0, x1 - x0, y1 - y0)
    }

    Connections {
        target: _view.lib
        function onResult(res) {
            if (res.op === "mapDoc" && res.ticket === _view._ticket)
                _view._take(res)
        }
    }

    GridLayout {
        Layout.fillWidth: true
        visible: _view._hasMap
        columns: _view.narrow ? 2 : 6
        columnSpacing: Style.dp(10)
        rowSpacing: Style.dp(6)
        Label { text: "Mode"; font.bold: true; color: Style.fg }
        ComboBox {
            objectName: "libraryMapMode"
            Layout.fillWidth: true
            Layout.maximumWidth: _view.narrow ? Number.POSITIVE_INFINITY : Style.dp(230)
            enabled: _view._modeNames.length > 0 && _view._show === "does"
            model: _view._modeNames
            currentIndex: _view._modeNames.indexOf(_view._modeShown)
            onActivated: (index) => { _view._mode = _view._modeNames[index]; _view.reload() }
        }
        Label { text: "Show"; font.bold: true; color: Style.fg }
        ComboBox {
            objectName: "libraryMapShow"
            Layout.fillWidth: true
            Layout.maximumWidth: _view.narrow ? Number.POSITIVE_INFINITY : Style.dp(290)
            model: ["What each control does", "The name of each control"]
            currentIndex: _view._show === "names" ? 1 : 0
            onActivated: (index) => { _view._show = index === 1 ? "names" : "does"; _view.reload() }
        }
        Item { visible: !_view.narrow; Layout.fillWidth: true }
        Button {
            objectName: "libraryMapLarger"
            Layout.columnSpan: _view.narrow ? 2 : 1
            Layout.alignment: Qt.AlignRight
            text: _view.large ? "Make Smaller" : "Open Larger"
            onClicked: _view.sizeClicked()
        }
    }

    Rectangle {
        Layout.fillWidth: true
        Layout.fillHeight: true
        color: Style.bgWell
        border.color: Style.line
        clip: true

        DeviceMapCard {
            id: _card
            objectName: "libraryMapCard"
            anchors.fill: parent
            anchors.margins: 1
            visible: _view._nodes.length > 0
            editing: false
            deviceGuid: ""
            editorNodes: _view._nodes
            photoOverride: _view._photo
            onEditorItemChanged: Qt.callLater(_view._fit)
            onWidthChanged: Qt.callLater(_view._fit)
            onHeightChanged: Qt.callLater(_view._fit)
        }

        EmptyState {
            anchors.fill: parent
            anchors.margins: Style.dp(12)
            visible: text.length > 0
            text: !_view.contents ? ""
                : _view.contents.ok === false ? (_view.contents.error || "")
                : !_view._hasMap ? "There's no Device Map to show."
                : _view._problem
        }
    }
}
