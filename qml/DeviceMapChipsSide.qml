// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's left side (07 S128-S131): the Chips side panel with the
// chip pool. Part of DialogDeviceMappingEditor.qml (_leftSlot); names it uses are the
// editor's.

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Backend
import Gremlin.Device
import Gremlin.Style
import Gremlin.Menus
import Gremlin.UI

Item {
    id: _leftSlot
    // For the editor: its own code reaches these by these names.
    property alias chipsSide: _chipsSide
    property alias poolFloat: _poolFloat
    property alias resFlick: _resFlick
    property alias resRep: _resRep
    Layout.fillHeight: true
    Layout.preferredWidth: _chipsSide.takenWidth
    z: 60
    SidePanel {
        id: _chipsSide
        objectName: "chipsSide"
        side: "left"
        title: "Chips"
        anchors.left: parent.left
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        available: _editorWin.editing
        minWidth: Style.dp(210)
        maxWidth: Style.dp(520)
        onChanged: _editorWin.sideChangedByUser(_chipsSide, "chips")
        onStripClicked: _layersSide.foldIfUnpinned()
        onTakenWidthChanged: Qt.callLater(_editorWin.fitSides)

            Item {
                id: _poolFloat
                objectName: "chipPool"
                anchors.fill: parent

                // Its background: takes the clicks (not the map's).
                MouseArea {
                    property string noAction: "Only keeps clicks on the pool from reaching the map."
                    anchors.fill: parent
                    z: 0
                    acceptedButtons: Qt.AllButtons
                    hoverEnabled: true
                    enabled: {
                        var e = _editorWin._ed()
                        return !(e && e.dragKind && e.dragKind.length)
                    }
                    onPressed: (m) => { m.accepted = true }
                    onClicked: (m) => { m.accepted = true }
                    onDoubleClicked: (m) => { m.accepted = true }
                    onWheel: (w) => { w.accepted = true }
                }

                // A chip dragged over the pool lights it: let go to take the
                // chip off the map.
                readonly property bool dropHot: {
                    var e = _editorWin._ed()
                    return !!(e && e.poolHover)
                }
                Rectangle {
                    anchors.fill: parent
                    z: 1
                    radius: Style.dp(8)
                    color: Style.bgCard
                    border.color: _poolFloat.dropHot ? Style.accent : Style.lineStrong
                    border.width: _poolFloat.dropHot ? Style.dp(3) : 1
                }
                Label {
                    z: 3
                    visible: _poolFloat.dropHot
                    anchors.centerIn: parent
                    text: "Release to take it off the map"
                    color: Style.fg
                    font.bold: true
                    background: Rectangle { color: Style.bgCard; radius: Style.dp(4) }
                    padding: Style.dp(6)
                }
                ColumnLayout {
                    z: 2
                    anchors.fill: parent
                    anchors.margins: Style.dp(8)
                    anchors.bottomMargin: Style.dp(12)
                    anchors.rightMargin: Style.dp(10)
                    spacing: Style.dp(6)
                    // The filter box has the whole top row; Reset and
                    // Chip only sit under it (07 S132).
                    // The shared search box (01 S141), no tags here; the
                    // window's Ctrl+F opens Layers (07 S102).
                    SearchBox {
                        id: _poolFind
                        Layout.fillWidth: true
                        // Never wider than the panel's inside (its margins are 8 and 10).
                        Layout.maximumWidth: Math.max(0, _poolFloat.width - Style.dp(18))
                        objectName: "poolFilter"
                        fieldName: "poolFilterField"
                        placeholder: "Filter friendly or hardware"
                        findShortcut: false
                        Component.onCompleted: text = poolFilter
                        onQueryChanged: if (poolFilter !== query) poolFilter = query
                        Connections {
                            target: _editorWin
                            function onPoolFilterChanged() {
                                if (_poolFind.text !== _editorWin.poolFilter)
                                    _poolFind.text = _editorWin.poolFilter
                            }
                        }
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Style.dp(6)
                        Button {
                            actionId: "deviceMap.pool.reset"
                            objectName: "poolReset"
                            text: "Reset"
                            implicitHeight: Style.dp(28)
                            onClicked: _editorWin.act("pool.reset")
                        }
                        // Device Map Options → Chip only, here where chips are added.
                        CheckBox {
                            noAction: "Only sets the Chip only option value."
                            objectName: "poolChipOnly"
                            // Its whole label whenever the panel has room
                            // (the spacer after it takes what is left);
                            // it shrinks only when the panel does.
                            Layout.preferredWidth: implicitWidth
                            Layout.maximumWidth: implicitWidth
                            Layout.minimumWidth: implicitIndicatorWidth + leftPadding + rightPadding
                            text: "Chip only"
                            checked: _opts.values["chip-only"] === true
                            onToggled: _opts.set("chip-only", checked)
                            ToolTip.visible: hovered
                            ToolTip.text: "Add chips with no leader and no hotspot"
                        }
                        Item { Layout.fillWidth: true }
                    }
                    Flickable {
                        id: _resFlick
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        interactive: !_editorWin.poolDrag
                        pressDelay: 0
                        contentWidth: width
                        contentHeight: _resFlow.implicitHeight
                        boundsBehavior: Flickable.StopAtBounds
                        Flow {
                            id: _resFlow
                            width: parent.width
                            spacing: Style.dp(6)
                            Repeater {
                                id: _resRep
                                model: resItems
                                delegate: Rectangle {
                                    required property var modelData
                                    property bool lit: {
                                        var t = _editorWin.resTick
                                        if (!_editorWin.faceLive || !modelData)
                                            return false
                                        // Press to find lit it (S163), for about 2 s.
                                        if (_editorWin.poolFlashKey.length && modelData.key === _editorWin.poolFlashKey)
                                            return true
                                        var e = _ed()
                                        if (!e || !e.litOf)
                                            return false
                                        return e.litOf(modelData.kind, modelData.hwId)
                                    }
                                    implicitWidth: Math.min(Style.dp(260), _chipLab.implicitWidth + Style.dp(18))
                                    implicitHeight: Style.dp(26)
                                    radius: Style.dp(13)
                                    color: lit ? "#14532D" : "#18181B"
                                    border.color: lit ? "#22C55E" : "#3F3F46"
                                    border.width: lit ? Style.dp(2) : Style.dp(1)
                                    opacity: (_editorWin.poolDrag && _editorWin.poolHw === (modelData ? modelData.hwId : -1) && _editorWin.poolKind === (modelData ? modelData.kind : "")) ? 0.35 : 1
                                    Text {
                                        id: _chipLab
                                        anchors.centerIn: parent
                                        text: modelData ? modelData.friendly : ""
                                        color: lit ? "#BBF7D0" : "#E4E4E7"
                                        font.pixelSize: Style.dp(11)
                                    }
                                    PointerTip {
                                        show: !_editorWin.poolDrag && _poolChipHover.containsMouse
                                        timeout: 4000
                                        text: {
                                            var e = _ed()
                                            if (!e || !modelData)
                                                return ""
                                            return e.hardwareLabel(modelData.kind, modelData.hwId)
                                        }
                                    }
                                    MouseArea {
                                        property string actionId: "deviceMap.chip.add"
                                        id: _poolChipHover
                                        anchors.fill: parent
                                        z: 2
                                        hoverEnabled: true
                                        preventStealing: true
                                        cursorShape: Qt.OpenHandCursor
                                        onPressed: (m) => {
                                            if (!modelData)
                                                return
                                            var p = mapToItem(_mapHost, m.x, m.y)
                                            _editorWin.poolKind = modelData.kind
                                            _editorWin.poolHw = modelData.hwId
                                            _editorWin.poolName = modelData.friendly
                                            _editorWin.poolX = p.x
                                            _editorWin.poolY = p.y
                                            _editorWin.poolDrag = true
                                        }
                                        onPositionChanged: (m) => {
                                            if (!_editorWin.poolDrag)
                                                return
                                            var p = mapToItem(_mapHost, m.x, m.y)
                                            _editorWin.poolX = p.x
                                            _editorWin.poolY = p.y
                                        }
                                        onReleased: (m) => {
                                            if (!_editorWin.poolDrag)
                                                return
                                            var p = mapToItem(_mapHost, m.x, m.y)
                                            _dmPool.dropPool(p.x, p.y)
                                        }
                                        onCanceled: _editorWin.poolDrag = false
                                    }
                                }
                            }
                        }
                    }
                }
            }
    }
}
