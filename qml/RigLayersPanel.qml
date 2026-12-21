// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQml
import QtQuick.Controls
import QtQuick.Layouts
import Gremlin.Style
import Gremlin.Menus

// The Device Mapping Editor's Layers panel: the items of the plane being
// edited (07 S119), top of the stack first, with an eye (show or hide) and a
// lock on each. Chips and groups open to their hotspot and leaders, which
// have their own eye and lock. In Foreground mode the last row is the folded
// Background row (07 S120): its eye hides the background on screen only, its
// lock locks every background layer, its Opacity slider sets how strongly
// the background shows, and a double-click edits the background. Click a row
// to select it (Ctrl or Shift adds), drag a row to restack it within its
// plane, double-click to rename a drawing. The
// trash icon, or Delete in a row's right-click menu, deletes it
// (ed.deleteLayer: chips back to the pool, leaders and pictures removed,
// hotspots hidden).
Rectangle {
    id: _panel

    property var ed: null
    // The window that declares the actions (DialogDeviceMappingEditor.act).
    property var host: null
    // A row's menu is open (for tests).
    readonly property bool rowMenuOpen: _rowMenu.opened
    // Older tests' single kind ("all", "chips", "drawings", "pictures",
    // "text"); used only while no kind toggle is on and the search is empty.
    property string filter: "all"
    // The kind toggles that are on (none = every kind) and the search text.
    // Kept on the panel, which the window keeps while it is open: another
    // device's map (a new ed) keeps them (07 S102).
    // Kinds the other plane has stay in kinds but count only there: the
    // toggles shown are the plane's own (07 S102).
    property var kinds: []
    property string searchText: ""
    // Background mode: the editor is editing the background plane (07 S113).
    readonly property bool bgMode: !!ed && ed.editPlane === "background"
    readonly property var shownKinds: {
        var keys = kindToggles.map(function(t) { return t.key })
        return kinds.filter(function(k) { return keys.indexOf(k) >= 0 })
    }
    readonly property var filterState: ({ kinds: shownKinds.slice(), query: searchText.trim() })
    readonly property bool filtering: shownKinds.length > 0 || searchText.trim() !== ""
    readonly property var counts: (filtering && ed && ed.layerCounts) ? (ed.tick, ed.layerCounts(filterState)) : null
    // "12 of 148" or "No layers match" while a filter is on.
    readonly property string countText: !counts ? ""
        : (counts.matches > 0 ? counts.matches + " of " + counts.total : "No layers match")
    // The background holds only shapes, lines, pictures and text (07 S102).
    readonly property var kindToggles: bgMode ? [
        { key: "all", label: "All" }, { key: "shape", label: "Shapes" },
        { key: "line", label: "Lines" }, { key: "picture", label: "Images" },
        { key: "text", label: "Text" }
    ] : [
        { key: "all", label: "All" }, { key: "chip", label: "Chips" },
        { key: "group", label: "Groups" }, { key: "hotspot", label: "Hotspots" },
        { key: "leader", label: "Leaders" }, { key: "shape", label: "Shapes" },
        { key: "line", label: "Lines" }, { key: "picture", label: "Images" },
        { key: "text", label: "Text" }, { key: "table", label: "Tables" }
    ]
    // Chip ids whose hotspot and leader rows are open; null = none. No {}
    // here: a literal is a binding, and toggleOpen() assigns it
    // (qt.qml.binding.removal); layerRows() takes null.
    property var expanded: null
    property string renameId: ""
    // Row being dragged to a new place, and where the line shows.
    property int dragRow: -1
    property int dropRow: -1
    readonly property real rowH: Style.dp(26)
    readonly property int textPx: Style.dp(13)
    readonly property var rows: (ed && ed.layerRows)
        ? (ed.tick, ed.layerRows(filtering ? filterState : filter, expanded)) : []

    signal closeRequested()
    // False inside a side panel (07 S128), whose own header already has the
    // title and the Fold button: the panel then shows only Show all and
    // Unlock all here.
    property bool showTitle: true

    // The row the right-click menu was opened on.
    property var menuRow: null

    // Move to Background / Move to Foreground for an item's row (07 S121):
    // the whole selection when the row is in it, else the row's item. Not
    // on hotspot, leader or member rows, nor the Background row.
    function planeItems(row) {
        if (!row || !row.id || row.part !== "" || !ed || !ed.planeMoveItems)
            return []
        var sel = ed.selectedIds || []
        return ed.planeMoveItems(sel.indexOf(row.id) >= 0 ? sel.slice() : [row.id])
    }

    // A row's key: what a row action names it by when its shown name is not
    // the only one (several chips have a "Hotspot" row; 13 S124).
    function rowKey(row) {
        return row.id + (row.part ? ":" + row.part : "")
    }

    // The row the user sees under this name or key, matched without case;
    // { row } or { error } (none, or several: they are listed).
    function rowNamed(name) {
        var want = String(name).toLowerCase()
        var list = rows || []
        var hits = []
        for (var i = 0; i < list.length; i++) {
            if (rowKey(list[i]).toLowerCase() === want)
                return { row: list[i] }
            if (String(list[i].name).toLowerCase() === want)
                hits.push(list[i])
        }
        if (hits.length === 1)
            return { row: hits[0] }
        if (hits.length)
            return { error: "More than one row is called '" + name + "': " + hits.map(rowKey).join(", ") + ".",
                     code: "bad_args" }
        return { error: "No row called '" + name + "'.", code: "not_found" }
    }

    // Moves the row so it sits just above another (a row key or shown name;
    // "" for the bottom of its plane), what dragging a row does.
    function moveRowBefore(name, beforeName) {
        var a = rowNamed(name)
        if (a.error)
            return a
        var to = (rows || []).length
        if (String(beforeName).length) {
            var b = rowNamed(beforeName)
            if (b.error)
                return b
            to = rows.indexOf(b.row)
        }
        drop(rows.indexOf(a.row), to)
        return { ok: true }
    }

    function deleteRow(row) {
        if (row && ed && ed.canDeleteLayer(row.id, row.part))
            ed.deleteLayer(row.id, row.part)
    }

    ContextMenu {
        id: _rowMenu
        build: function() {
            var row = _panel.menuRow
            if (!row)
                return MenuModel.menu("layer", "", [], [], [])
            var dot = (row.part === "hot") ? "Hide Hotspot" : "Delete"
            return MenuModel.menu("layer", row.name, _panel.planeItems(row).concat([
                MenuModel.action(dot, function() { _panel.deleteRow(row) },
                                 !!(_panel.ed && _panel.ed.canDeleteLayer(row.id, row.part)),
                                 { danger: row.part !== "hot", actionId: "deviceMap.layers.delete" })
            ]), [])
        }
    }

    color: Style.bgCard
    border.color: Style.lineStrong
    border.width: 1
    radius: Style.dp(8)

    // Keeps clicks and the wheel off the map underneath.
    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.AllButtons
        onWheel: (w) => { w.accepted = true }
    }

    // A kind toggle: All turns this plane's toggles off; any other turns
    // itself on or off.
    function toggleKind(key) {
        if (key === "all") {
            var shown = shownKinds
            kinds = kinds.filter(function(k) { return shown.indexOf(k) < 0 })
            return
        }
        var k = kinds.slice()
        var at = k.indexOf(key)
        if (at >= 0)
            k.splice(at, 1)
        else
            k.push(key)
        kinds = k
    }

    function kindOn(key) {
        return key === "all" ? shownKinds.length === 0 : shownKinds.indexOf(key) >= 0
    }

    // Right-click > Show in Layers (07 S136): the item's row scrolled into
    // view and lit for a moment. A search or kind filter that hides the
    // row is cleared first. False when the row is not in this plane's list.
    property string revealedId: ""
    function revealRowIndex(id) {
        var list = rows || []
        for (var i = 0; i < list.length; i++) {
            if (list[i].id === id && list[i].part === "")
                return i
        }
        return -1
    }
    function revealNode(id) {
        if (!ed || !id)
            return false
        var i = revealRowIndex(id)
        if (i < 0 && filtering) {
            searchText = ""
            kinds = []
            i = revealRowIndex(id)
        }
        if (i < 0)
            return false
        revealedId = id
        _revealTimer.restart()
        _rowsColumn.forceLayout()
        var it = _repeater.itemAt(i)
        if (it) {
            var maxY = Math.max(0, _flick.contentHeight - _flick.height)
            var want = it.y + it.height / 2 - _flick.height / 2
            _flick.contentY = Math.max(0, Math.min(maxY, want))
        }
        return true
    }
    Timer {
        id: _revealTimer
        interval: 1500
        onTriggered: _panel.revealedId = ""
    }
    // For tests: the lit row's index and whether it lies inside the view.
    function revealedRow() {
        if (revealedId === "")
            return { index: -1, inView: false }
        var i = revealRowIndex(revealedId)
        var it = i >= 0 ? _repeater.itemAt(i) : null
        var inView = !!it && it.y >= _flick.contentY - 0.5
            && it.y + it.height <= _flick.contentY + _flick.height + 0.5
        return { index: i, inView: inView }
    }

    // Ctrl+F: to the search box, its text selected.
    function focusSearch() {
        _search.focusField()
    }

    // Enter in the box: every match selected on the map.
    function selectMatches() {
        if (filtering && ed && ed.selectLayerMatches)
            ed.selectLayerMatches(filterState)
    }

    function toggleOpen(id) {
        var e = expanded || {}
        if (e[id])
            delete e[id]
        else
            e[id] = true
        expanded = Object.assign({}, e)
    }

    function isBgRow(row) {
        return !!row && row.part === "background"
    }

    // The Background row's double-click: Background mode.
    function editBackground() {
        if (ed)
            ed.editPlane = "background"
    }

    function select(row, mods) {
        if (!row || isBgRow(row) || !row.id)
            return
        if (mods & (Qt.ShiftModifier | Qt.ControlModifier))
            ed.toggleSelected(row.id)
        else
            ed.setSelection([row.id])
        ed.bump()
        // Arrow keys nudge what was picked here (not while a row is being
        // renamed: a double-click's second release would end the rename).
        if (renameId === "")
            ed.focusMap()
    }

    // Group members have no eye or lock of their own (yet).
    function hasFlags(row) {
        return !!row && row.type !== "member"
    }

    function flag(row, which) {
        if (!hasFlags(row))
            return
        // The Background row: the eye is a view setting, the lock locks
        // every background layer (one Undo step, in the editor).
        if (isBgRow(row)) {
            if (which === "hidden")
                ed.bgViewHidden = !ed.bgViewHidden
            else
                ed.setPlaneLocked("background", !row.locked)
        } else
            ed.toggleLayerFlag(row.id, row.part, which)
    }

    // Moves the dragged item so it sits just above the item of the row the
    // line is over (or to the bottom of its plane when the line is under the
    // last item).
    function drop(fromRow, beforeRow) {
        var moving = rows[fromRow]
        if (!moving || moving.depth !== 0 || isBgRow(moving))
            return
        var target = null
        for (var k = beforeRow; k < rows.length; k++) {
            if (rows[k].depth === 0 && !isBgRow(rows[k])) {
                target = rows[k]
                break
            }
        }
        if (target && target.id === moving.id)
            return
        var from = moving.index
        if (!target) {
            var range = ed.planeRange ? ed.planeRange(ed.editPlane || "foreground") : null
            ed.moveNodeTo(moving.id, range ? Math.max(0, range.first) : 0)
            return
        }
        var t = target.index
        ed.moveNodeTo(moving.id, from < t ? t : t + 1)
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Style.dp(6)
        spacing: Style.dp(4)

        RowLayout {
            id: _header
            Layout.fillWidth: true
            spacing: Style.dp(4)
            Item {
                visible: !_panel.showTitle
                Layout.fillWidth: true
            }
            Label {
                id: _title
                visible: _panel.showTitle
                text: "Layers"
                font.pixelSize: _panel.textPx
                font.bold: true
                color: Style.fgStrong
                Layout.fillWidth: true
            }
            Repeater {
                id: _hdrRepeater
                model: [
                    { label: "Show All", run: function() { _panel.ed.showAll() } },
                    { label: "Unlock All", run: function() { _panel.ed.unlockAll() } }
                ]
                delegate: Rectangle {
                    required property var modelData
                    implicitWidth: _hdrText.implicitWidth + Style.dp(10)
                    implicitHeight: Style.dp(22)
                    radius: Style.dp(4)
                    color: _hdrArea.containsMouse ? Style.bgSelected : Style.clear
                    border.color: Style.line
                    Label {
                        id: _hdrText
                        anchors.centerIn: parent
                        text: modelData.label
                        font.pixelSize: _panel.textPx - Style.dp(1)
                        color: Style.fg
                    }
                    MouseArea {
                        property string actionId: "deviceMap.layers." + (modelData.label === "Show All" ? "showAll" : "unlockAll")
                        id: _hdrArea
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: _panel.host.act(modelData.label === "Show All" ? "layers.showAll" : "layers.unlockAll")
                    }
                }
            }
            Label {
                id: _closeLabel
                visible: _panel.showTitle
                text: "×"
                font.pixelSize: Style.dp(16)
                color: _closeArea.containsMouse ? Style.fgStrong : Style.fgMuted
                MouseArea {
                    property string actionId: "deviceMap.layers.close"
                    id: _closeArea
                    anchors.fill: parent
                    anchors.margins: -Style.dp(4)
                    hoverEnabled: true
                    onClicked: _panel.host.act("layers.close")
                }
            }
        }

        // Search layers: the shared search box (01 S141). Filters the rows
        // as you type; Esc or × clears it, Enter selects every match on the
        // map. The window's own Ctrl+F opens Layers first (07 S102), so the
        // box's shortcut is off; the count line below covers the kinds too.
        SearchBox {
            id: _search
            objectName: "layersSearch"
            fieldName: "layersSearchField"
            Layout.fillWidth: true
            placeholder: "Search layers…"
            findShortcut: false
            Component.onCompleted: {
                field.font.pixelSize = Qt.binding(() => _panel.textPx)
                text = _panel.searchText
            }
            onTextChanged: if (_panel.searchText !== text) _panel.searchText = text
            onAccepted: _panel.selectMatches()
            onCleared: _panel.searchText = ""
            Connections {
                target: _panel
                function onSearchTextChanged() {
                    if (_search.text !== _panel.searchText)
                        _search.text = _panel.searchText
                }
            }
        }

        // Show: one toggle per kind; any number on, none lights All.
        Flow {
            id: _kindFlow
            Layout.fillWidth: true
            spacing: Style.dp(3)
            Label {
                id: _showLabel
                height: Style.dp(20)
                verticalAlignment: Text.AlignVCenter
                text: "Show:"
                font.pixelSize: _panel.textPx - Style.dp(2)
                color: Style.fgMuted
            }
            Repeater {
                id: _kindRepeater
                model: _panel.kindToggles
                delegate: Rectangle {
                    required property var modelData
                    readonly property string key: modelData.key
                    readonly property bool on: _panel.kindOn(modelData.key)
                    implicitWidth: _fText.implicitWidth + Style.dp(10)
                    implicitHeight: Style.dp(20)
                    width: implicitWidth
                    height: implicitHeight
                    radius: Style.dp(4)
                    color: on ? Style.accent : (_fArea.containsMouse ? Style.bgSelected : Style.clear)
                    border.color: on ? Style.accent : Style.line
                    Label {
                        id: _fText
                        anchors.centerIn: parent
                        text: modelData.label
                        font.pixelSize: _panel.textPx - Style.dp(2)
                        color: parent.on ? Style.onColor : Style.fg
                    }
                    MouseArea {
                        property string actionId: "deviceMap.layers.filter"
                        id: _fArea
                        anchors.fill: parent
                        hoverEnabled: true
                        onClicked: _panel.host.act("layers.filter", {kind: modelData.key})
                    }
                }
            }
        }

        // How many rows match, while a filter is on.
        Label {
            id: _countLine
            Layout.fillWidth: true
            visible: _panel.countText !== ""
            text: _panel.countText
            font.pixelSize: _panel.textPx - Style.dp(2)
            color: Style.fgMuted
            elide: Text.ElideRight
        }

        Flickable {
            id: _flick
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            contentWidth: width
            contentHeight: _rowsColumn.implicitHeight
            boundsBehavior: Flickable.StopAtBounds
            // Scrolls only when the rows do not fit, and never during a row drag.
            interactive: _panel.dragRow < 0 && contentHeight > height + 1
            ScrollBar.vertical: ScrollBar { policy: _flick.contentHeight > _flick.height + 1 ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff }

            Column {
                id: _rowsColumn
                width: _flick.width - Style.dp(8)

                Repeater {
                    id: _repeater
                    model: _panel.rows
                    delegate: Rectangle {
                        id: _row
                        required property var modelData
                        required property int index
                        readonly property var row: modelData
                        // The folded Background row (07 S120): taller, with
                        // its Opacity slider on a second line.
                        readonly property bool isBg: _panel.isBgRow(row)
                        readonly property bool rowHidden: isBg
                            ? !!(_panel.ed && _panel.ed.bgViewHidden) : (row.hidden || row.hiddenFrom)
                        objectName: isBg ? "dmeBgRow" : ""
                        width: _rowsColumn.width
                        height: isBg ? _panel.rowH + Style.dp(24) : _panel.rowH
                        color: row.selected ? Style.bgSelected : (_rowArea.containsMouse ? Style.bgRaised : Style.clear)
                        // A heading (shown only for a matching row under
                        // it) is dimmed.
                        readonly property bool heading: !!row.heading
                        opacity: (heading ? 0.5 : 1) * (rowHidden ? 0.55 : 1)

                        // Show in Layers: the revealed row's outline.
                        Rectangle {
                            objectName: "layersRevealed"
                            visible: _panel.revealedId !== "" && _row.row.id === _panel.revealedId && _row.row.part === ""
                            anchors.fill: parent
                            color: Style.clear
                            border.color: Style.accent
                            border.width: Style.dp(2)
                            z: 2
                        }
                        // Drop line: the dragged row lands above this one.
                        Rectangle {
                            visible: _panel.dragRow >= 0 && _panel.dropRow === _row.index
                            anchors.top: parent.top
                            width: parent.width
                            height: Style.dp(2)
                            color: Style.accent
                            z: 3
                        }
                        Rectangle {
                            visible: _panel.dragRow >= 0 && _panel.dropRow === _panel.rows.length && _row.index === _panel.rows.length - 1
                            anchors.bottom: parent.bottom
                            width: parent.width
                            height: Style.dp(2)
                            color: Style.accent
                            z: 3
                        }

                        MouseArea {
                            property string actionId: "deviceMap.layers.select"
                            id: _rowArea
                            anchors.fill: parent
                            hoverEnabled: true
                            acceptedButtons: Qt.LeftButton | Qt.RightButton
                            preventStealing: true
                            property real pressY: 0
                            onPressed: (m) => {
                                pressY = m.y
                                if (m.button === Qt.RightButton) {
                                    // The row the menu is for shows as picked,
                                    // as a left click does (a row in a Shift
                                    // selection keeps the selection: the menu
                                    // acts on all of it). Selecting rebuilds
                                    // the rows, this one included: after this
                                    // handler, with the menu placed on the panel.
                                    var panel = _panel
                                    var menu = _rowMenu
                                    var row = _row.row
                                    var at = mapToItem(panel, m.x, m.y)
                                    panel.menuRow = row
                                    Qt.callLater(function() {
                                        if (!row.selected && row.id && !panel.isBgRow(row)) {
                                            panel.ed.setSelection([row.id])
                                            panel.ed.bump()
                                        }
                                        menu.openAt(panel, at.x, at.y)
                                    })
                                }
                            }
                            onPositionChanged: (m) => {
                                if (!pressed || _row.row.depth !== 0 || _row.isBg)
                                    return
                                if (_panel.dragRow < 0 && Math.abs(m.y - pressY) > Style.dp(6))
                                    _panel.dragRow = _row.index
                                if (_panel.dragRow >= 0) {
                                    var p = mapToItem(_rowsColumn, m.x, m.y)
                                    _panel.dropRow = Math.max(0, Math.min(_panel.rows.length, Math.round(p.y / _panel.rowH)))
                                }
                            }
                            // Dropping or selecting rebuilds the rows, this one
                            // included: reset the drag first, act last.
                            onReleased: (m) => {
                                if (m.button === Qt.RightButton)
                                    return
                                var panel = _panel
                                var from = panel.dragRow
                                var to = panel.dropRow
                                panel.dragRow = -1
                                panel.dropRow = -1
                                if (from >= 0)
                                    panel.drop(from, to)
                                else
                                    panel.select(_row.row, m.modifiers)
                            }
                            onDoubleClicked: {
                                if (_row.isBg)
                                    _panel.editBackground()
                                else if (_row.row.renamable)
                                    _panel.renameId = _row.row.id
                                else if (_row.row.depth === 0 && (_row.row.type === "chip"))
                                    _panel.ed.beginRename(_row.row.id, -1)
                            }
                        }

                        RowLayout {
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            height: _panel.rowH
                            anchors.leftMargin: Style.dp(4) + _row.row.depth * Style.dp(16)
                            anchors.rightMargin: Style.dp(2)
                            spacing: Style.dp(2)

                            // Open or close a chip's hotspot and leader rows.
                            Label {
                                Layout.preferredWidth: Style.dp(14)
                                text: _row.row.canOpen ? (_row.row.open ? "" : "") : ""
                                font.family: Style.iconFont
                                font.pixelSize: Style.dp(10)
                                color: Style.fgMuted
                                MouseArea {
                                    property string actionId: "deviceMap.layers.open"
                                    anchors.fill: parent
                                    enabled: _row.row.canOpen
                                    onClicked: _panel.host.act("layers.open", {row: _panel.rowKey(_row.row)})
                                }
                            }
                            Label {
                                Layout.preferredWidth: Style.dp(18)
                                text: {
                                    var t = _row.row.type
                                    var icons = {
                                        chip: "", group: "", shape: "", line: "",
                                        picture: "", text: "", table: "", hotspot: "",
                                        member: "", leader: "", background: ""
                                    }
                                    return icons[t] || ""
                                }
                                font.family: Style.iconFont
                                font.pixelSize: Style.dp(12)
                                color: Style.fgSoft
                            }
                            Item {
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                Label {
                                    objectName: "rowName"
                                    visible: _panel.renameId !== _row.row.id || _row.row.part !== ""
                                    anchors.fill: parent
                                    verticalAlignment: Text.AlignVCenter
                                    text: _row.row.name
                                    font.pixelSize: _panel.textPx
                                    color: _row.heading ? Style.fgMuted : Style.fg
                                    elide: Text.ElideRight
                                }
                                TextField {
                                    id: _nameField
                                    objectName: "layersRename"
                                    visible: _panel.renameId === _row.row.id && _row.row.part === ""
                                    anchors.fill: parent
                                    font.pixelSize: _panel.textPx
                                    text: _row.row.name
                                    selectByMouse: true
                                    onVisibleChanged: if (visible) { forceActiveFocus(); selectAll() }
                                    // Enter, or leaving the box (a click outside, 01 S134),
                                    // saves; Esc cancels first, so the focus loss after it
                                    // finds no rename running and saves nothing.
                                    function commit() {
                                        if (_panel.renameId !== _row.row.id)
                                            return
                                        // Renaming rebuilds the rows, this one included: finish first.
                                        var panel = _panel
                                        var id = _row.row.id
                                        var name = text
                                        var changed = name !== _row.row.name
                                        panel.renameId = ""
                                        if (changed)
                                            panel.ed.renameLayer(id, name)
                                    }
                                    onAccepted: commit()
                                    Keys.onEscapePressed: _panel.renameId = ""
                                    onActiveFocusChanged: if (!activeFocus) commit()
                                }
                            }
                            // Delete (trash), left of the eye so the eye and lock keep
                            // their places: not on the Background row (an empty
                            // place keeps them lined up); greyed when locked or (a
                            // hotspot) already hidden.
                            Label {
                                readonly property bool can: !_row.isBg && !!(_panel.ed && _panel.ed.canDeleteLayer(_row.row.id, _row.row.part))
                                Layout.preferredWidth: Style.dp(22)
                                horizontalAlignment: Text.AlignHCenter
                                opacity: _row.isBg ? 0 : 1
                                text: ""
                                font.family: Style.iconFont
                                font.pixelSize: Style.dp(13)
                                color: !can ? Style.fgDisabled : (_trashArea.containsMouse ? Style.dangerText : Style.fgMuted)
                                MouseArea {
                                    property string actionId: "deviceMap.layers.delete"
                                    id: _trashArea
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    enabled: parent.can
                                    onClicked: _panel.host.act("layers.delete", {row: _panel.rowKey(_row.row)})
                                }
                                ToolTip.visible: _trashArea.containsMouse
                                ToolTip.text: _row.row.part === "hot" ? "Hide hotspot"
                                    : (_row.row.type === "chip" || _row.row.type === "group") ? "Delete (back to the pool)"
                                    : "Delete"
                            }
                            // Eye and lock. Dimmed when the chip they belong to
                            // already hides or locks them.
                            Repeater {
                                model: ["hidden", "locked"]
                                delegate: Label {
                                    required property string modelData
                                    objectName: _row.isBg ? (modelData === "hidden" ? "dmeBgRowEye" : "dmeBgRowLock")
                                                          : "flag_" + modelData
                                    readonly property bool on: modelData === "hidden"
                                        ? (_row.isBg ? _row.rowHidden : _row.row.hidden) : _row.row.locked
                                    readonly property bool from: modelData === "hidden" ? _row.row.hiddenFrom : _row.row.lockedFrom
                                    Layout.preferredWidth: Style.dp(22)
                                    horizontalAlignment: Text.AlignHCenter
                                    text: modelData === "hidden" ? ((on || from) ? "" : "")
                                                                 : ((on || from) ? "" : "")
                                    font.family: Style.iconFont
                                    font.pixelSize: Style.dp(13)
                                    readonly property bool can: _panel.hasFlags(_row.row)
                                    color: !can ? Style.fgDisabled
                                         : (on ? Style.accent : (from ? Style.fgDisabled
                                         : (_flagArea.containsMouse ? Style.fg : Style.fgMuted)))
                                    MouseArea {
                                        property string actionId: "deviceMap.layers.flag"
                                        id: _flagArea
                                        anchors.fill: parent
                                        enabled: parent.can
                                        hoverEnabled: true
                                        onClicked: _panel.host.act("layers.flag", {row: _panel.rowKey(_row.row), flag: parent.modelData})
                                    }
                                    ToolTip.visible: _row.isBg && _flagArea.containsMouse
                                    ToolTip.text: modelData === "hidden" ? "Hide the background on screen"
                                                                         : "Lock every background layer"
                                }
                            }
                        }

                        // The Background row's Opacity: on screen only, a
                        // program setting (07 S120, P4a), not an Undo step.
                        RowLayout {
                            visible: _row.isBg
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.bottom: parent.bottom
                            anchors.leftMargin: Style.dp(36)
                            anchors.rightMargin: Style.dp(6)
                            height: Style.dp(24)
                            spacing: Style.dp(4)
                            Label {
                                text: "Opacity"
                                font.pixelSize: _panel.textPx - Style.dp(2)
                                color: Style.fgMuted
                            }
                            Slider {
                                id: _bgOpacity
                                objectName: _row.isBg ? "dmeBgRowOpacity" : ""
                                Layout.fillWidth: true
                                from: 0
                                to: 1
                                stepSize: 0.01
                                // A plain binding: the Slider's own drag
                                // keeps it (a Binding element warned at
                                // every step), and the editor moves it.
                                value: (_panel.ed && _panel.ed.bgViewOpacity !== undefined)
                                    ? _panel.ed.bgViewOpacity : 1
                                onMoved: if (_panel.ed) _panel.ed.bgViewOpacity = value
                            }
                            Label {
                                Layout.preferredWidth: Style.dp(34)
                                horizontalAlignment: Text.AlignRight
                                text: Math.round(_bgOpacity.value * 100) + " %"
                                font.pixelSize: _panel.textPx - Style.dp(2)
                                color: Style.fgMuted
                            }
                        }
                    }
                }
            }
        }
    }

    // Text lines of the rows, for tests.
    function describe() {
        var out = []
        for (var i = 0; i < rows.length; i++) {
            var r = rows[i]
            var t = "  ".repeat(r.depth) + (r.canOpen ? (r.open ? "v " : "> ") : "") + r.name
            if (isBgRow(r) ? !!(ed && ed.bgViewHidden) : r.hidden) t += " [hidden]"
            if (r.locked) t += " [locked]"
            if (r.hiddenFrom) t += " (hidden by chip)"
            if (r.lockedFrom) t += " (locked by chip)"
            if (r.selected) t += " *"
            out.push(t)
        }
        return out
    }

    // For tests: lays out the panel now.
    function forceLayout() {
        _rowsColumn.forceLayout()
    }

    function _find(item, name) {
        if (!item)
            return null
        if (item.objectName === name)
            return item
        var kids = item.children || []
        for (var i = 0; i < kids.length; i++) {
            var hit = _find(kids[i], name)
            if (hit)
                return hit
        }
        return null
    }

    // For tests: a kind toggle, the box's ×, a row's eye or lock.
    function kindButton(key) {
        for (var i = 0; i < _kindRepeater.count; i++)
            if (_kindRepeater.itemAt(i).key === key)
                return _kindRepeater.itemAt(i)
        return null
    }
    function clearButton() { return _find(_search, "searchClear") }
    // For tests: the row menu's lines and a line's rectangle.
    function rowMenuLines() { return _rowMenu.describe() }
    function rowMenuRect(text) { return _rowMenu.rowRect(_rowMenu.rowIndexOf(text)) }
    // For tests: a part of the Background row (dmeBgRow, dmeBgRowEye,
    // dmeBgRowLock, dmeBgRowOpacity), or null when there is none.
    function bgRowPart(name) {
        _rowsColumn.forceLayout()
        for (var i = 0; i < _repeater.count; i++) {
            var it = _repeater.itemAt(i)
            if (it && it.isBg)
                return it.objectName === name ? it : _find(it, name)
        }
        return null
    }
    function flagButton(i, which) {
        _rowsColumn.forceLayout()
        return _find(_repeater.itemAt(i), "flag_" + which)
    }
    function litKinds() {
        var out = []
        for (var i = 0; i < kindToggles.length; i++)
            if (kindOn(kindToggles[i].key))
                out.push(kindToggles[i].key)
        return out
    }
    function searchFieldText() { return _search.text }
    function searchHasFocus() { return _search.field.activeFocus }
    function searchSelected() { return _search.field.selectedText }
    function rowLook(i) {
        _rowsColumn.forceLayout()
        var it = _repeater.itemAt(i)
        var name = _find(it, "rowName")
        return { heading: it.heading, opacity: it.opacity, color: String(name.color),
                 bold: name.font.bold }
    }
    // For tests: the header, box, toggles and count line parts that do not
    // fit inside the panel (or are squeezed below their text's width).
    function clippedParts() {
        var out = []
        var left = Style.dp(6) - 0.5
        var right = width - Style.dp(6) + 0.5
        function check(name, it, needW) {
            if (!it || !it.visible)
                return
            var p = it.mapToItem(_panel, 0, 0)
            if (p.x < left || p.x + it.width > right || it.width + 0.5 < needW)
                out.push(name + " x=" + Math.round(p.x) + " w=" + Math.round(it.width)
                         + " need=" + Math.round(needW) + " panel=" + Math.round(width))
        }
        check("title", _title, _title.implicitWidth)
        for (var h = 0; h < _hdrRepeater.count; h++)
            check("header " + h, _hdrRepeater.itemAt(h), _hdrRepeater.itemAt(h).implicitWidth)
        check("close", _closeLabel, _closeLabel.implicitWidth)
        check("search", _search, Style.dp(60))
        check("show", _showLabel, _showLabel.implicitWidth)
        for (var k = 0; k < _kindRepeater.count; k++)
            check("kind " + _kindRepeater.itemAt(k).key, _kindRepeater.itemAt(k),
                  _kindRepeater.itemAt(k).implicitWidth)
        check("count", _countLine, _countLine.implicitWidth)
        return out
    }

    // A row's rectangle in window coordinates (laid out first, as rows may
    // just have changed).
    function rowRect(i) {
        _rowsColumn.forceLayout()
        var it = _repeater.itemAt(i)
        if (!it)
            return null
        var p = it.mapToItem(null, 0, 0)
        return { x: p.x, y: p.y, w: it.width, h: it.height }
    }
}
