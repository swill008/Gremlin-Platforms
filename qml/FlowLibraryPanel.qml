// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Binding Flow Editor's right panel, Action Library, in its stage 1 form (16 S64, S157,
// S159, S160, S161 stage 1 part, S189, S94): the Find box, the line "Fits: <control> (a
// button)" that switches the filter off and on with one click, and the group "Plain actions
// (n)" with a row for every kind in the Add Action Menu's order, all from the editor's
// library_json. A click selects a row (flowEditor.library.select; the selection is this
// panel's, nothing saved changes), hovering shows the first sentence of what it does, Enter
// inserts it (flowEditor.flow.insert), and a row dragged onto the chart is placed there by the
// chart's drop (the drag key of section 3). While the profile is running the rows are greyed
// and can't be dragged (S94). No (i) button and no Open Library before stage 2 (S161).
// Part of WindowBindingFlowEditor.qml (_libraryPanel); names it uses are the window's.

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Menus
import Gremlin.Style

Item {
    id: _library

    // The drag key the chart's drop area takes (addendum section 3).
    readonly property string dragKey: "application/x-gremlin-flow-item"

    readonly property var data_: {
        try {
            return JSON.parse(String(_win.editor.libraryJson || "{}")) || {}
        } catch (e) {
            return {}
        }
    }
    readonly property var fits: data_.fits || ({ text: "", on: false })
    // The selected row's shown name, and the groups folded or opened by the user (by title,
    // first as the editor gives them: Plain actions closed at first, 16 S154).
    property string selectedRow: ""
    property var _open: ({})

    function _groupKey(title) {
        return String(title).replace(/\s*\(\d+\)\s*$/, "")
    }

    function _isOpen(group) {
        var key = _groupKey(group.title)
        return _open[key] !== undefined ? _open[key] : !!group.open
    }

    readonly property var rows: {
        var out = []
        var groups = data_.groups || []
        for (var g = 0; g < groups.length; g++) {
            var open = _isOpen(groups[g])
            out.push({ kind: "group", text: String(groups[g].title), key: _groupKey(groups[g].title), open: open,
                       name: "", what: "", enabled: true })
            if (!open)
                continue
            var rows = groups[g].rows || []
            var lastHeading = ""
            for (var r = 0; r < rows.length; r++) {
                // A kind heading (Map to, Axis and Hat, ...) before the first row under it (16 S156).
                var heading = String(rows[r].heading || "")
                if (heading.length > 0 && heading !== lastHeading)
                    out.push({ kind: "heading", text: heading, name: "", key: "", open: false, what: "", enabled: true })
                lastHeading = heading
                out.push({ kind: "row", text: String(rows[r].name), name: String(rows[r].name), key: "",
                           open: false, what: String(rows[r].what_it_does || ""), enabled: rows[r].enabled !== false })
            }
        }
        return out
    }

    // flowEditor.library.select: the row by its shown name (13 S176, S124).
    function selectRow(name) {
        var all = []
        var groups = data_.groups || []
        for (var g = 0; g < groups.length; g++)
            all = all.concat(groups[g].rows || [])
        var row = Commands.matchRow(all, name, function(r) { return String(r.name) })
        selectedRow = String(row.name)
        var f = Object.assign({}, _open)
        for (var k = 0; k < groups.length; k++) {
            if ((groups[k].rows || []).indexOf(row) >= 0)
                f[_groupKey(groups[k].title)] = true
        }
        _open = f
        _list.forceActiveFocus()
    }

    function _firstSentence(text) {
        var m = /^[^.!?]*[.!?]/.exec(String(text || ""))
        return m ? m[0] : String(text || "")
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Style.dp(8)
        spacing: Style.dp(6)

        TextField {
            id: _find
            objectName: "flowLibraryFind"
            property string actionId: "flowEditor.library.filter"
            Layout.fillWidth: true
            placeholderText: "Find an action or a flow…"
            selectByMouse: true
            onTextEdited: _findTimer.restart()
            Timer {
                id: _findTimer
                interval: 150
                onTriggered: _win.act("library.filter", { find: _find.text })
            }
        }

        // Fits (16 S159, S160): a click switches it off ("Fits: any control"), a second click
        // follows the picked control again.
        Rectangle {
            Layout.fillWidth: true
            implicitHeight: _fitsText.implicitHeight + Style.dp(8)
            radius: Style.dp(3)
            color: _fitsArea.containsMouse ? Style.bgHover : Style.bgRaised
            border.color: Style.line
            border.width: 1
            visible: String(_library.fits.text || "").length > 0
            Label {
                id: _fitsText
                objectName: "flowLibraryFits"
                anchors.verticalCenter: parent.verticalCenter
                x: Style.dp(6)
                width: parent.width - Style.dp(12)
                text: String(_library.fits.text || "")
                elide: Text.ElideRight
                font.pixelSize: Style.dp(11)
                color: _library.fits.on ? Style.fg : Style.fgMuted
            }
            MouseArea {
                id: _fitsArea
                property string actionId: "flowEditor.library.filter"
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: _win.act("library.filter", { fits: _library.fits.on ? "any" : "control" })
                ToolTip.visible: containsMouse
                ToolTip.text: _library.fits.on ? "Show every action"
                                               : "Show only what fits the picked control"
            }
        }

        ListView {
            id: _list
            objectName: "flowLibraryList"
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            model: _library.rows
            ScrollBar.vertical: ScrollBar {}
            activeFocusOnTab: true
            // Enter on the selected row inserts it at the shown control (16 S189).
            Keys.onReturnPressed: _insertSelected()
            Keys.onEnterPressed: _insertSelected()
            function _insertSelected() {
                if (_library.selectedRow.length)
                    _win.act("flow.insert", { item: _library.selectedRow }, "shortcut")
            }

            delegate: Item {
                id: _row
                required property var modelData
                width: ListView.view.width
                height: Style.dp(26)
                readonly property bool isGroup: modelData.kind === "group"
                readonly property bool isHeading: modelData.kind === "heading"
                readonly property bool picked: !isGroup && !isHeading && modelData.name === _library.selectedRow

                Rectangle {
                    anchors.fill: parent
                    radius: Style.dp(3)
                    color: _row.picked ? Style.bgSelected
                           : (_rowArea.containsMouse || _groupArea.containsMouse ? Style.bgHover : Style.clear)
                }
                Label {
                    objectName: "flowLibraryRow"
                    x: _row.isGroup ? Style.dp(4) : (_row.isHeading ? Style.dp(12) : Style.dp(24))
                    width: parent.width - x - Style.dp(6)
                    anchors.verticalCenter: parent.verticalCenter
                    text: (_row.isGroup ? (_row.modelData.open ? "\u25BE " : "\u25B8 ") : "") + _row.modelData.text
                    elide: Text.ElideRight
                    font.pixelSize: Style.dp(12)
                    font.bold: _row.isGroup || _row.isHeading
                    color: _row.isHeading ? Style.fgMuted : (_row.modelData.enabled ? Style.fg : Style.fgDisabled)
                }
                // The dragged copy (Drag.Internal, no system drag): the chart's DropArea takes the
                // drag key and reads the row's shown name from the dragged item's `flowItem`
                // (EDCANVAS's dragName). While it is dragged it is drawn over the whole window,
                // not clipped to this list; the release drops it.
                Item {
                    id: _ghost
                    property string flowItem: _row.modelData.name
                    z: 1000
                    width: _row.width
                    height: _row.height
                    Drag.active: _rowArea.drag.active
                    Drag.dragType: Drag.Internal
                    Drag.keys: [_library.dragKey]
                    // The drop lands where the pointer is: the hot spot is the press point
                    // (set by _rowArea), and the ghost is kept with it under the pointer.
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
                    id: _groupArea
                    property string noAction: "Only folds or unfolds the group."
                    anchors.fill: parent
                    visible: _row.isGroup
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    onClicked: {
                        var f = Object.assign({}, _library._open)
                        f[_row.modelData.key] = !_row.modelData.open
                        _library._open = f
                    }
                }
                MouseArea {
                    id: _rowArea
                    property string actionId: "flowEditor.library.select"
                    anchors.fill: parent
                    visible: !_row.isGroup && !_row.isHeading
                    hoverEnabled: true
                    cursorShape: Qt.PointingHandCursor
                    // A greyed row still shows its card and can be picked to read (16 S92);
                    // only its drag stops (S94).
                    drag.target: _win.editor.running || !_row.modelData.enabled ? null : _ghost
                    drag.threshold: Style.dp(6)
                    onClicked: _win.act("library.select", { row: _row.modelData.name })
                    onPressed: (m) => {
                        _ghost.Drag.hotSpot.x = m.x
                        _ghost.Drag.hotSpot.y = m.y
                    }
                    // Qt moves drag.target from where the threshold was crossed, which leaves the
                    // ghost behind the pointer: put its hot spot back under the pointer.
                    onPositionChanged: (m) => {
                        if (!drag.active)
                            return
                        var p = mapToItem(_ghost.parent, m.x, m.y)
                        _ghost.x = p.x - _ghost.Drag.hotSpot.x
                        _ghost.y = p.y - _ghost.Drag.hotSpot.y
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
                    ToolTip.visible: containsMouse && !drag.active && _row.modelData.what.length > 0
                    ToolTip.text: _library._firstSentence(_row.modelData.what)
                }
            }
        }

        // The foot line (16 S157; its "(i)" half comes with stage 2).
        Label {
            Layout.fillWidth: true
            text: "Drag a row onto the chart or onto a control's box."
            wrapMode: Text.WordWrap
            font.pixelSize: Style.dp(11)
            color: Style.fgMuted
        }
    }
}
