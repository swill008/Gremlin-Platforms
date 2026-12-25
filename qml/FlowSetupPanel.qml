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
// The View dropdown at the top (FlowViewPicker.qml) lists the views; while the Overview is shown
// (setupJson `overview`) each device, group, control, the Logical Device, Modes and Unbound row has
// a check box from its `check` ("on", "off", "some") that runs overview.check; a double-click on a
// device or control row runs view.open (89 a-99 a).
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

    // The Overview is shown: its rows carry checks (setupJson `overview`).
    readonly property bool overview: data_.overview === true

    // A row's check state as the tree uses it: "on", "off", "some", or "" for no check box (not the
    // Overview, or a row with none).
    function _checkOf(state) {
        return overview && (state === "on" || state === "off" || state === "some") ? state : ""
    }

    // A click on a check box: on unless it is all on; the Overview's rows only (overview.check).
    function checkRow(item) {
        _win.act("overview.check", { row: item.checkId, on: item.check !== "on" })
    }

    // Double-click: that device's or control's view (view.open).
    function openView(item) {
        if (item.kind === "device")
            _win.act("view.open", { device: item.device })
        else if (item.kind === "control" && item.control)
            _win.act("view.open", { device: item.device, control: item.control })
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
                       key: String(dev.id), folded: dFolded, muted: dev.plugged === false,
                       device: String(dev.id).replace(/\/$/, ""),
                       check: _checkOf(dev.check), checkId: String(dev.id) })
            if (dFolded)
                continue
            var groups = dev.groups || []
            for (var g = 0; g < groups.length; g++) {
                var rows = groups[g].rows || []
                var gKey = String(dev.id) + "#" + String(groups[g].title)
                var gHolds = rows.some(function(r) { return r.id === selected })
                var gFolded = _isFolded(gKey, gHolds)
                out.push({ kind: "group", id: "", text: String(groups[g].title), depth: 1, key: gKey,
                           folded: gFolded, controls: rows.map(function(r) { return String(r.id) }),
                           check: _checkOf(groups[g].check), checkId: String(groups[g].id || gKey) })
                if (gFolded)
                    continue
                for (var r = 0; r < rows.length; r++)
                    out.push({ kind: "control", id: String(rows[r].id), text: String(rows[r].label), depth: 2,
                               bound: !!rows[r].bound,
                               renamed: !!rows[r].renamed,
                               nameable: !!rows[r].nameable,
                               device: rows[r].control !== undefined ? String(rows[r].device) : "",
                               control: rows[r].control !== undefined ? String(rows[r].control) : "",
                               check: _checkOf(rows[r].check), checkId: String(rows[r].id) })
            }
        }
        var lists = [["Modes", data_.modes || [], "label"], ["Outputs", data_.outputs || [], "name"]]
        for (var l = 0; l < lists.length; l++) {
            if (!lists[l][1].length)
                continue
            var hKey = "#" + lists[l][0]
            var hFolded = _isFolded(hKey, lists[l][1].some(function(m) { return m.id === selected }))
            out.push({ kind: "heading", id: "", text: lists[l][0], depth: 0, key: hKey, folded: hFolded,
                       check: lists[l][0] === "Modes" ? _checkOf(data_.modesCheck) : "",
                       checkId: lists[l][0] === "Modes" ? "modes" : "" })
            if (hFolded)
                continue
            for (var m = 0; m < lists[l][1].length; m++) {
                var item = lists[l][1][m]
                out.push({ kind: "row", id: String(item.id), text: String(item[lists[l][2]] || item.name), depth: 1,
                           check: _checkOf(item.check), checkId: String(item.id) })
            }
        }
        // The Unbound group (16 S62; 64 a, 70 a): drawn last, each mode its rows of items no
        // binding reaches.
        var unbound = data_.unbound
        if (unbound && (unbound.modes || []).length) {
            var uKey = "#Unbound"
            var uHolds = unbound.modes.some(function(m) { return (m.rows || []).some(function(r) { return r.id === selected }) })
            var uFolded = _isFolded(uKey, uHolds)
            out.push({ kind: "heading", id: "", text: String(unbound.title), depth: 0, key: uKey, folded: uFolded,
                       check: _checkOf(unbound.check), checkId: "unbound" })
            if (!uFolded) {
                for (var m = 0; m < unbound.modes.length; m++) {
                    var um = unbound.modes[m]
                    var umKey = uKey + "#" + String(um.mode)
                    var umHolds = (um.rows || []).some(function(r) { return r.id === selected })
                    var umFolded = _isFolded(umKey, umHolds)
                    out.push({ kind: "group", id: "", text: String(um.title), depth: 1, key: umKey, folded: umFolded,
                               check: _checkOf(um.check), checkId: String(um.id || "") })
                    if (umFolded)
                        continue
                    for (var u = 0; u < um.rows.length; u++)
                        out.push({ kind: "unbound", id: String(um.rows[u].id), text: String(um.rows[u].name), depth: 2,
                                   boxes: um.rows[u].boxes || [] })
                }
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

    // The row's right-click menu context, or null for a row with no menu.
    function menuContext(m) {
        if (m.kind === "unbound")
            return { kind: "unbound", id: m.id, boxes: m.boxes || [] }
        if (m.kind === "control" && m.id.length)
            return { kind: "control", controls: [m.id], renamed: !!m.renamed, nameable: !!m.nameable }
        if (m.kind === "group" && m.controls)
            return { kind: "group", controls: m.controls }
        if (m.kind === "device")
            return { kind: "device", device: m.device }
        return null
    }

    function openMenu(item, x, y) {
        var ctx = menuContext(item.modelData)
        return ctx ? _rowMenu.openFor(ctx, item, x, y) : false
    }

    FlowSetupMenu {
        id: _rowMenu
        win: _win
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

        FlowViewPicker {
            Layout.fillWidth: true
            win: _win
        }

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
                // The Overview's check box (picture V3): on, off or some of its controls.
                Rectangle {
                    id: _check
                    objectName: "flowSetupCheck:" + _row.modelData.checkId
                    readonly property string checkState: _row.modelData.check || ""
                    visible: checkState.length > 0
                    z: 2
                    x: _arrow.x + Style.dp(16)
                    anchors.verticalCenter: parent.verticalCenter
                    width: Style.dp(14)
                    height: Style.dp(14)
                    radius: Style.dp(2)
                    color: checkState === "off" ? Style.clear : Style.accent
                    border.width: Style.dp(1)
                    border.color: checkState === "off" ? Style.fgMuted : Style.accent
                    Label {
                        anchors.centerIn: parent
                        text: _check.checkState === "on" ? "\u2713" : (_check.checkState === "some" ? "\u2212" : "")
                        font.pixelSize: Style.dp(11)
                        color: Style.onColor
                    }
                    MouseArea {
                        property string actionId: "flowEditor.overview.check"
                        anchors.fill: parent
                        anchors.margins: -Style.dp(3)
                        cursorShape: Qt.PointingHandCursor
                        onClicked: _setup.checkRow(_row.modelData)
                    }
                }
                Label {
                    objectName: "flowSetupRow"
                    x: _arrow.x + Style.dp(16) + (_check.visible ? Style.dp(20) : 0)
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
                // The control's drag (16 S204, D-Q7 a): an in-window drag, the Setup tree and the chart
                // being one window. The source carries {device, control}; the chart's drop runs
                // flowEditor.connection.fromSetup with it. Only a control row drags, and not while
                // the profile is running (S147). Let go on a box's way in it connects (S204); let go on
                // empty chart it places the control's free control box (S63, D-16-FREE-CONTROL).
                Item {
                    id: _payload
                    objectName: "flowSetupDrag"
                    readonly property bool can: _row.modelData.kind === "control" && !!_row.modelData.control
                                                && !_win.editor.running
                    property var setupControl: ({ device: String(_row.modelData.device || ""),
                                                  control: String(_row.modelData.control || "") })
                    // The row id the chart's empty-chart drop reads (16 S63, D-16-FREE-CONTROL).
                    property string flowControl: _row.modelData.id
                    // Ctrl is held: the chart's drop skips snapping (07 S142, D-16-NO-BANDS; Qt's
                    // drop event has no keys, so the row's own mouse events give them).
                    property bool snapOff: false
                    width: 1
                    height: 1
                    Drag.active: _rowArea.drag.active
                    Drag.dragType: Drag.Internal
                    Drag.keys: ["application/x-gremlin-setup-control"]
                    Drag.supportedActions: Qt.CopyAction
                    Drag.proposedAction: Qt.CopyAction
                }
                // Right-click: the row's menu (FlowSetupMenu.qml), for an Unbound row, a control, a
                // group of controls and a device.
                TapHandler {
                    property string noAction: "Only opens the row's menu; each row of it has its own action."
                    acceptedButtons: Qt.RightButton
                    onTapped: (point) => _setup.openMenu(_row, point.position.x, point.position.y)
                }
                MouseArea {
                    id: _rowArea
                    property string actionId: _row.modelData.kind === "unbound" ? "flowEditor.unbound.show"
                                                                               : "flowEditor.setup.select"
                    anchors.fill: parent
                    anchors.leftMargin: _arrow.x + Style.dp(14)
                    hoverEnabled: true
                    drag.target: _payload.can ? _payload : null
                    onPressed: (mouse) => {
                        // The drag item starts under the pointer.
                        _payload.x = _rowArea.x + mouse.x
                        _payload.y = _rowArea.y + mouse.y
                        _payload.snapOff = (mouse.modifiers & Qt.ControlModifier) !== 0
                    }
                    onPositionChanged: (mouse) => {
                        if (pressed)
                            _payload.snapOff = (mouse.modifiers & Qt.ControlModifier) !== 0
                    }
                    cursorShape: _row.modelData.id.length ? Qt.PointingHandCursor : Qt.ArrowCursor
                    onDoubleClicked: _setup.openView(_row.modelData)
                    onClicked: {
                        if (_row.modelData.kind === "unbound")
                            _win.act("unbound.show", { id: _row.modelData.id })
                        else if (_row.modelData.id.length)
                            _win.act("setup.select", { row: _row.modelData.id })
                        else if (_row.foldable)
                            _setup.toggleFold(_row.modelData.key, _row.modelData.folded)
                    }
                }
            }
        }

        // The foot line (picture 09; contract D24's words, S204).
        Label {
            objectName: "flowSetupFoot"
            Layout.fillWidth: true
            text: "Drag a control onto an open end or a box's connection point."
            wrapMode: Text.WordWrap
            font.pixelSize: Style.dp(11)
            color: Style.fgMuted
        }
    }
}
