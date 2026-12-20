// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Device Map in the Library's details (10 S79): the map as it is stored, with what each control
// does in the chosen mode in boxes beside it, a line from each to its control. In a narrow pane
// the boxes are a list under the map. To look only, with no live stick.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Backend
import Gremlin.Style

ColumnLayout {
    id: _view

    required property var lib
    // No page is over it: only then is anything read.
    property bool active: false
    property string key: ""
    property int revision: 0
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
    property string _nodesText: ""
    property string _photo: ""
    // [{input, name, output, fx, fy}], top to bottom; the places are parts of the page.
    property var _labels: []
    readonly property bool _beside: _labels.length > 0 && !narrow
    readonly property bool _below: _labels.length > 0 && narrow
    // The middle of the background picture parts the two columns.
    readonly property real _middle: {
        var photo = _nodes.find(n => n && n.shape === "image" && n.plane === "background")
        return photo && photo.fw > 0 ? photo.fx + photo.fw / 2 : 0.5
    }
    readonly property var _leftLabels: _labels.filter(l => l.fx < _middle)
    readonly property var _rightLabels: _labels.filter(l => l.fx >= _middle)

    spacing: Style.dp(8)

    // A changed picture's look copy (07 S43), as the Device Mapping Editor makes it.
    readonly property HardwareProfile _hw: HardwareProfile {}

    function _url(text) {
        var s = String(text || "")
        return !s.length || s.indexOf("file:") === 0 ? s : lib.fileUrl(s)
    }

    // What the map shows; it is asked for when any of it changes. The revision too: a moved
    // chip changes nothing in the contents.
    readonly property string _wanted: !contents ? ""
        : [key, revision, _hasMap, _modeShown, _show].join("\n")
    property string _asked: ""
    on_WantedChanged: Qt.callLater(_reload)
    onActiveChanged: Qt.callLater(_reload)
    onKeyChanged: {
        _asked = ""
        _ticket = 0
        _take({ ok: true })
    }

    function _reload() {
        if (!active || !contents || _asked === _wanted)
            return
        _asked = _wanted
        if (_hasMap)
            _ticket = lib.mapDoc(key, _modeShown, _show)
        else
            _take({ ok: true })
    }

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
        _labels = JSON.parse(JSON.stringify(res.labels || [])).sort((a, b) => a.fy - b.fy || a.fx - b.fx)
        // The same map read again (another mode) stays as it is moved and zoomed.
        var text = JSON.stringify(list)
        if (text !== _nodesText) {
            _nodesText = text
            _nodes = list
            Qt.callLater(_fit)
        }
        _lines.requestPaint()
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
        // The view leaves an eighth of it free on each side; a little less is enough here.
        var w = (x1 - x0) / 1.15
        var h = (y1 - y0) / 1.15
        if (w > 0 && h > 0)
            ed.face.fitEditorRect((x0 + x1 - w) / 2, (y0 + y1 - h) / 2, w, h)
        _lines.requestPaint()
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
        columns: _view.narrow ? 3 : 6
        columnSpacing: Style.dp(10)
        rowSpacing: Style.dp(6)
        Label { text: "Mode"; font.bold: true; color: Style.fg }
        ComboBox {
            objectName: "libraryMapMode"
            Layout.columnSpan: _view.narrow ? 2 : 1
            Layout.fillWidth: true
            Layout.maximumWidth: _view.narrow ? Number.POSITIVE_INFINITY : Style.dp(230)
            enabled: _view._modeNames.length > 0 && _view._show === "does"
            model: _view._modeNames
            currentIndex: _view._modeNames.indexOf(_view._modeShown)
            onActivated: (index) => _view._mode = _view._modeNames[index]
        }
        Label { text: "Show"; font.bold: true; color: Style.fg }
        ComboBox {
            objectName: "libraryMapShow"
            Layout.fillWidth: true
            Layout.maximumWidth: _view.narrow ? Number.POSITIVE_INFINITY : Style.dp(290)
            model: ["What each control does", "Names"]
            currentIndex: _view._show === "names" ? 1 : 0
            onActivated: (index) => _view._show = index === 1 ? "names" : "does"
        }
        Item { visible: !_view.narrow; Layout.fillWidth: true }
        Button {
            objectName: "libraryMapLarger"
            actionId: "library.map.larger"
            Layout.alignment: Qt.AlignRight
            text: _view.large ? "Make Smaller" : "Open Larger"
            onClicked: Window.window.act(actionId)
        }
    }

    // A control and what it does in the mode.
    component LabelBox: Rectangle {
        id: _box
        property var entry: ({})
        radius: Style.dp(3)
        color: Style.bgCard
        border.color: _boxHover.hovered ? Style.accent : Style.line
        HoverHandler { id: _boxHover }
        ToolTip.visible: _boxHover.hovered && ((_box.entry.name || "").length > 0 || _does.truncated || _input.truncated)
        ToolTip.text: _box.entry.input + ((_box.entry.name || "").length ? " · " + _box.entry.name : "")
                      + "\n" + _does.text
        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: Style.dp(8)
            anchors.rightMargin: Style.dp(8)
            spacing: Style.dp(8)
            Label {
                id: _input
                Layout.fillWidth: true
                Layout.minimumWidth: Math.min(implicitWidth, _box.width * 0.45)
                text: _box.entry.input || ""
                textFormat: Text.PlainText
                elide: Text.ElideRight
                font.pixelSize: Style.dp(12)
                font.bold: true
                color: Style.fgStrong
            }
            Label {
                id: _does
                Layout.maximumWidth: _box.width * 0.65
                text: _box.entry.output || "No binding"
                textFormat: Text.PlainText
                elide: Text.ElideRight
                font.pixelSize: Style.dp(12)
                color: _box.entry.output ? Style.fg : Style.fgMuted
            }
        }
    }

    // One side's boxes, evenly spaced; they get lower, then scroll, when there are many.
    component LabelColumn: ListView {
        id: _column
        property real room: 0
        readonly property real pitch: Math.max(Style.dp(23), Math.min(Style.dp(39), count ? room / count : 0))
        readonly property real boxHeight: Math.min(Style.dp(29), pitch - Style.dp(3))
        height: Math.min(contentHeight, room)
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        interactive: contentHeight > height
        spacing: pitch - boxHeight
        ScrollBar.vertical: ScrollBar { policy: _column.interactive ? ScrollBar.AlwaysOn : ScrollBar.AsNeeded }
        delegate: LabelBox {
            required property var modelData
            width: ListView.view.width
            height: _column.boxHeight
            entry: modelData
        }
        // The middle of a box in its parent's height, -1 while it is scrolled away.
        function middleOf(index) {
            var at = index * pitch + boxHeight / 2 - (contentY - originY)
            return at < 0 || at > height ? -1 : y + at
        }
    }

    Rectangle {
        id: _area
        Layout.fillWidth: true
        Layout.fillHeight: true
        color: Style.bgWell
        border.color: Style.line
        clip: true

        readonly property real columnWidth: _view._beside ? Math.min(Style.dp(180), width * 0.27) : 0

        DeviceMapCard {
            id: _card
            objectName: "libraryMapCard"
            x: _view._beside ? _area.columnWidth + Style.dp(16) : 1
            y: 1
            width: _area.width - 2 * x
            height: (_view._below ? Math.round(_area.height * 0.6) : _area.height) - 2
            visible: _view._nodes.length > 0
            editing: false
            deviceGuid: ""
            editorNodes: _view._nodes
            photoOverride: _view._photo
            onEditorItemChanged: Qt.callLater(_view._fit)
            onWidthChanged: Qt.callLater(_view._fit)
            onHeightChanged: Qt.callLater(_view._fit)
        }

        // A thin line from each box to its control's place on the map.
        Canvas {
            id: _lines
            objectName: "libraryMapLines"
            anchors.fill: parent
            visible: _view._beside && _card.visible
            onVisibleChanged: requestPaint()
            onPaint: {
                var ctx = getContext("2d")
                ctx.reset()
                var ed = _card.editorItem
                if (!visible || !ed || !ed.face)
                    return
                ctx.strokeStyle = String(Style.accent)
                ctx.lineWidth = Math.max(1, Style.dp(1))
                _side(ctx, ed, _leftColumn, _view._leftLabels, _leftColumn.x + _leftColumn.width)
                _side(ctx, ed, _rightColumn, _view._rightLabels, _rightColumn.x)
            }
            function _side(ctx, ed, column, list, from) {
                for (var i = 0; i < list.length; i++) {
                    var y = column.middleOf(i)
                    var px = ed.face.viewX(ed.fxToX(list[i].fx))
                    var py = ed.face.viewY(ed.fyToY(list[i].fy))
                    // Moved or zoomed out of sight.
                    if (y < 0 || px < 0 || py < 0 || px > _card.width || py > _card.height)
                        continue
                    ctx.beginPath()
                    ctx.moveTo(from, y)
                    ctx.lineTo(_card.x + px, _card.y + py)
                    ctx.stroke()
                    ctx.beginPath()
                    ctx.arc(_card.x + px, _card.y + py, Style.dp(3), 0, 2 * Math.PI)
                    ctx.fillStyle = String(Style.accent)
                    ctx.fill()
                }
            }
            Connections {
                target: _card
                function onZoomChanged() { _lines.requestPaint() }
                function onPanXChanged() { _lines.requestPaint() }
                function onPanYChanged() { _lines.requestPaint() }
            }
        }

        LabelColumn {
            id: _leftColumn
            objectName: "libraryMapLeft"
            visible: _view._beside
            x: Style.dp(8)
            width: _area.columnWidth
            room: _area.height - Style.dp(16)
            anchors.verticalCenter: parent.verticalCenter
            model: _view._beside ? _view._leftLabels : []
            onContentYChanged: _lines.requestPaint()
            onPitchChanged: _lines.requestPaint()
            onHeightChanged: _lines.requestPaint()
        }
        LabelColumn {
            id: _rightColumn
            objectName: "libraryMapRight"
            visible: _view._beside
            x: _area.width - width - Style.dp(8)
            width: _area.columnWidth
            room: _area.height - Style.dp(16)
            anchors.verticalCenter: parent.verticalCenter
            model: _view._beside ? _view._rightLabels : []
            onContentYChanged: _lines.requestPaint()
            onPitchChanged: _lines.requestPaint()
            onHeightChanged: _lines.requestPaint()
        }
        ListView {
            id: _labelList
            objectName: "libraryMapList"
            visible: _view._below
            anchors.top: _card.bottom
            anchors.bottom: parent.bottom
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.margins: Style.dp(6)
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            spacing: Style.dp(3)
            model: _view._below ? _view._labels : []
            ScrollBar.vertical: ScrollBar {
                policy: _labelList.contentHeight > _labelList.height ? ScrollBar.AlwaysOn : ScrollBar.AsNeeded
            }
            delegate: LabelBox {
                required property var modelData
                width: ListView.view.width - Style.dp(14)
                height: Style.dp(24)
                entry: modelData
            }
        }

        EmptyState {
            anchors.fill: parent
            anchors.margins: Style.dp(12)
            visible: text.length > 0
            text: !_view.contents ? ""
                : _view.contents.ok === false ? (_view.contents.error || "")
                : !_view._hasMap ? (_view.contents.nothing || "There's no Device Map to show.")
                : _view._problem
        }
    }
}
