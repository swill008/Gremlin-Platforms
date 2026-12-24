// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Binding Flow Editor's left panel, Setup (16 S62, S63, S105): the box "Find a
// control…", the filters All / Bound / No actions, and a foldable tree of every device with
// its controls, the Logical Device, the modes and the outputs, from the editor's setup_json.
// Picking a control shows only its paths (flowEditor.setup.select); typing and the filters
// narrow the tree (flowEditor.setup.filter). What is folded is this panel's own state; the
// picked row is the editor's (`selected`), so a press found (S105) shows here too: the parts
// holding its row open and the tree scrolls to it, with a green edge. A lit control's row lights
// green with its path (16 S107, S112, D-16-LIGHTS-PER-CONTROL; when it goes out is the canvas's
// FlowLive's, `litControls`).
// Part of WindowBindingFlowEditor.qml (_setupPanel); names it uses are the window's.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style

Item {
    id: _setup

    readonly property var data_: {
        try {
            return JSON.parse(String(_win.editor.setupJson || "{}")) || {}
        } catch (e) {
            return {}
        }
    }
    readonly property string filter: String(data_.filter || "all")
    readonly property string selected: String(data_.selected || "")
    // Folded parts: {key: true}; a part holding the picked row opens.
    property var _folded: ({})
    // The controls lit now ({"<device>/<control>": true}), as the chart's paths.
    readonly property var lit: (_win.canvas && _win.canvas.litControls) || ({})
    // The row a press found last (16 S105): it carries the found edge while it is the picked row.
    property string foundRow: ""

    // The picked control, for View › Show Only the Picked Control: {device, control} or null.
    function pickedControl() {
        var devices = (data_.devices || []).concat(data_.logical ? [data_.logical] : [])
        for (var d = 0; d < devices.length; d++) {
            var groups = devices[d].groups || []
            for (var g = 0; g < groups.length; g++) {
                var rows = groups[g].rows || []
                for (var r = 0; r < rows.length; r++) {
                    if (rows[r].id === selected && rows[r].control !== undefined)
                        return { device: String(rows[r].device), control: String(rows[r].control) }
                }
            }
        }
        return null
    }

    function _isFolded(key, holdsPicked) {
        if (String(data_.find || "").length || filter === "notBound")
            return false
        if (_folded[key] !== undefined)
            return _folded[key]
        return !holdsPicked
    }

    function toggleFold(key, folded) {
        var f = Object.assign({}, _folded)
        f[key] = !folded
        _folded = f
    }

    // The tree as rows: {kind: device | group | heading | control | row, id, text, depth,
    // key (a foldable row's), folded, bound, muted}.
    readonly property var rows: {
        var out = []
        var devices = (data_.devices || []).concat(data_.logical ? [data_.logical] : [])
        for (var d = 0; d < devices.length; d++) {
            var dev = devices[d]
            var dHolds = selected.indexOf(String(dev.id)) === 0
            var dFolded = _isFolded(String(dev.id), dHolds)
            out.push({ kind: "device", id: String(dev.id), text: String(dev.name), depth: 0,
                       key: String(dev.id), folded: dFolded, muted: dev.plugged === false })
            if (dFolded)
                continue
            var groups = dev.groups || []
            for (var g = 0; g < groups.length; g++) {
                var rows = groups[g].rows || []
                var gKey = String(dev.id) + "#" + String(groups[g].title)
                var gHolds = rows.some(function(r) { return r.id === selected })
                var gFolded = _isFolded(gKey, gHolds)
                out.push({ kind: "group", id: "", text: String(groups[g].title), depth: 1, key: gKey,
                           folded: gFolded })
                if (gFolded)
                    continue
                for (var r = 0; r < rows.length; r++)
                    out.push({ kind: "control", id: String(rows[r].id), text: String(rows[r].label), depth: 2,
                               bound: !!rows[r].bound })
            }
        }
        var lists = [["Modes", data_.modes || [], "label"], ["Outputs", data_.outputs || [], "name"]]
        for (var l = 0; l < lists.length; l++) {
            if (!lists[l][1].length)
                continue
            var hKey = "#" + lists[l][0]
            var hFolded = _isFolded(hKey, lists[l][1].some(function(m) { return m.id === selected }))
            out.push({ kind: "heading", id: "", text: lists[l][0], depth: 0, key: hKey, folded: hFolded })
            if (hFolded)
                continue
            for (var m = 0; m < lists[l][1].length; m++) {
                var item = lists[l][1][m]
                out.push({ kind: "row", id: String(item.id), text: String(item[lists[l][2]] || item.name), depth: 1 })
            }
        }
        return out
    }

    // A press found (16 S105) or a pick: its row comes into view.
    onSelectedChanged: Qt.callLater(_setup.showRow, _setup.selected)

    function showRow(id) {
        for (var i = 0; i < rows.length; i++) {
            if (rows[i].id === id) {
                _list.positionViewAtIndex(i, ListView.Contain)
                return
            }
        }
    }

    // A press found a control (16 S105: a button, an axis or a hat): the device and the
    // group that hold its row open, even when folded by hand, and the tree scrolls to the
    // row, also when it was the picked row already. Called before the editor's `changed`
    // gives the tree its new pick, so the scroll waits for it (Qt.callLater).
    function showFound() {
        var f = null
        try {
            f = JSON.parse(String(_win.editor.foundJson || "{}"))
        } catch (e) {
            return
        }
        if (!f || !f.device)
            return
        var id = String(f.device) + "/" + String(f.control)
        var open = Object.assign({}, _folded)
        var devices = data_.devices || []
        for (var d = 0; d < devices.length; d++) {
            var groups = devices[d].groups || []
            for (var g = 0; g < groups.length; g++) {
                if ((groups[g].rows || []).some(function(r) { return r.id === id })) {
                    delete open[String(devices[d].id)]
                    delete open[String(devices[d].id) + "#" + String(groups[g].title)]
                }
            }
        }
        _folded = open
        foundRow = id
        Qt.callLater(_setup.showRow, id)
    }

    Connections {
        target: _win.editor
        ignoreUnknownSignals: true
        function onFound() { _setup.showFound() }
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Style.dp(8)
        spacing: Style.dp(6)

        TextField {
            id: _find
            objectName: "flowSetupFind"
            property string actionId: "flowEditor.setup.filter"
            Layout.fillWidth: true
            placeholderText: "Find a control…"
            selectByMouse: true
            onTextEdited: _findTimer.restart()
            Timer {
                id: _findTimer
                interval: 150
                onTriggered: _win.act("setup.filter", { find: _find.text })
            }
        }

        RowLayout {
            Layout.fillWidth: true
            spacing: Style.dp(4)
            Repeater {
                model: [["All", "all"], ["Bound", "bound"], ["No actions", "notBound"]]
                Button {
                    required property var modelData
                    property string actionId: "flowEditor.setup.filter"
                    objectName: "flowSetupFilter_" + modelData[1]
                    text: modelData[0]
                    flat: _setup.filter !== modelData[1]
                    highlighted: _setup.filter === modelData[1]
                    font.pixelSize: Style.dp(11)
                    Layout.maximumWidth: Style.dp(110)
                    onClicked: _win.act("setup.filter", { filter: modelData[1] })
                }
            }
            Item { Layout.fillWidth: true }
        }

        ListView {
            id: _list
            objectName: "flowSetupTree"
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            model: _setup.rows
            ScrollBar.vertical: ScrollBar {}

            delegate: Rectangle {
                id: _row
                required property var modelData
                readonly property bool foldable: modelData.key !== undefined
                readonly property bool picked: modelData.id.length > 0 && modelData.id === _setup.selected
                // Lit with its control's path (D-16-LIGHTS-PER-CONTROL).
                readonly property bool lit: modelData.kind === "control" && !!_setup.lit[modelData.id]
                readonly property bool found: picked && modelData.id === _setup.foundRow
                objectName: "flowSetupItem:" + modelData.id
                width: ListView.view.width
                height: Style.dp(24)
                color: lit ? Style.okFill
                     : picked ? Style.bgSelected : (_rowArea.containsMouse ? Style.bgHover : Style.clear)
                border.width: found ? Style.dp(1) : 0
                border.color: Style.okBright
                radius: Style.dp(3)

                Label {
                    id: _arrow
                    x: Style.dp(4) + _row.modelData.depth * Style.dp(14)
                    anchors.verticalCenter: parent.verticalCenter
                    visible: _row.foldable
                    font.family: Style.iconFont
                    font.pixelSize: Style.dp(10)
                    color: Style.fgMuted
                    // chevron-right folded, chevron-down open
                    text: _row.modelData.folded ? "\uF285" : "\uF282"
                    MouseArea {
                        property string noAction: "Only folds or unfolds this part of the tree."
                        anchors.fill: parent
                        anchors.margins: -Style.dp(4)
                        cursorShape: Qt.PointingHandCursor
                        onClicked: _setup.toggleFold(_row.modelData.key, _row.modelData.folded)
                    }
                }
                Label {
                    objectName: "flowSetupRow"
                    x: _arrow.x + Style.dp(16)
                    width: parent.width - x - Style.dp(6)
                    anchors.verticalCenter: parent.verticalCenter
                    text: _row.modelData.text
                    elide: Text.ElideRight
                    // A cut device or control name shows in full on hover (09 S196).
                    ToolTip.visible: _rowArea.containsMouse && truncated
                    ToolTip.text: text
                    font.pixelSize: Style.dp(12)
                    font.bold: _row.modelData.kind === "device" || _row.modelData.kind === "heading"
                    color: _row.modelData.muted ? Style.fgMuted
                           : (_row.modelData.kind === "group" ? Style.fgSoft : Style.fg)
                }
                // A control row dragged onto empty chart places its free control box there
                // (16 S63, D-16-FREE-CONTROL): the dragged copy (Drag.Internal, no system drag)
                // carries the row id in `flowControl`, read by the chart's DropArea; while it is
                // dragged it is drawn over the whole window, and the release drops it.
                Item {
                    id: _ghost
                    property string flowControl: _row.modelData.id
                    z: 1000
                    width: _row.width
                    height: _row.height
                    Drag.active: _rowArea.drag.active
                    Drag.dragType: Drag.Internal
                    Drag.keys: ["application/x-gremlin-flow-control"]
                    Drag.hotSpot.x: Style.dp(12)
                    Drag.hotSpot.y: height / 2
                    Rectangle {
                        anchors.fill: parent
                        visible: _rowArea.drag.active
                        radius: Style.dp(3)
                        color: Style.bgRaised
                        border.color: Style.accent
                        opacity: 0.85
                        Label {
                            x: Style.dp(8)
                            width: parent.width - Style.dp(16)
                            anchors.verticalCenter: parent.verticalCenter
                            text: _row.modelData.text
                            elide: Text.ElideRight
                            font.pixelSize: Style.dp(12)
                            color: Style.fg
                        }
                    }
                }
                MouseArea {
                    id: _rowArea
                    property string actionId: "flowEditor.setup.select"
                    anchors.fill: parent
                    anchors.leftMargin: _arrow.x + Style.dp(14)
                    hoverEnabled: true
                    cursorShape: _row.modelData.id.length ? Qt.PointingHandCursor : Qt.ArrowCursor
                    drag.target: _row.modelData.kind === "control" && !_win.editor.running ? _ghost : null
                    drag.threshold: Style.dp(6)
                    onClicked: {
                        if (_row.modelData.id.length)
                            _win.act("setup.select", { row: _row.modelData.id })
                        else if (_row.foldable)
                            _setup.toggleFold(_row.modelData.key, _row.modelData.folded)
                    }
                    drag.onActiveChanged: {
                        if (!drag.active)
                            return
                        var p = _ghost.mapToItem(_win.contentItem, 0, 0)
                        _ghost.parent = _win.contentItem
                        _ghost.x = p.x
                        _ghost.y = p.y
                    }
                    onReleased: {
                        if (_ghost.Drag.active)
                            _ghost.Drag.drop()
                        _putGhostBack()
                    }
                    onCanceled: _putGhostBack()
                    function _putGhostBack() {
                        _ghost.parent = _row
                        _ghost.x = 0
                        _ghost.y = 0
                    }
                }
            }
        }
    }
}
