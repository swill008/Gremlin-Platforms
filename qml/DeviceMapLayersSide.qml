// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's right side (07 S128-S131): the Layers side panel with
// Layers and Properties. Part of DialogDeviceMappingEditor.qml (_rightSlot); names it
// uses are the editor's.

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
    id: _rightSlot
    // For the editor: its own code reaches these by these names.
    property alias layersSide: _layersSide
    property alias layersPanel: _layersPanel
    property alias propsPanel: _propsPanel
    Layout.fillHeight: true
    Layout.preferredWidth: _layersSide.takenWidth
    z: 60
    SidePanel {
        id: _layersSide
        objectName: "layersSide"
        side: "right"
        title: "Layers"
        anchors.right: parent.right
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        available: _editorWin.editing
        minWidth: Style.dp(220)
        maxWidth: Style.dp(560)
        onChanged: _editorWin.sideChangedByUser(_layersSide, "layers")
        onStripClicked: _chipsSide.foldIfUnpinned()
        onTakenWidthChanged: Qt.callLater(_editorWin.fitSides)

        // Layers on top; Properties under it while something is
        // selected (07 S135), with a divider dragged to share the
        // height. The share is kept when a drag ends (S99).
        Item {
            id: _rightBody
            objectName: "rightPanelBody"
            anchors.fill: parent
            readonly property real grip: Style.dp(6)
            // Mid-drag: the share so far (kept on release); -1 otherwise.
            property real liveShare: -1
            readonly property real share: Math.max(0.2, Math.min(0.8,
                liveShare >= 0 ? liveShare : _editorWin.propsSplit))

            RigLayersPanel {
                id: _layersPanel
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                height: _editorWin.propsShown
                        ? Math.round((parent.height - _rightBody.grip) * _rightBody.share)
                        : parent.height
                ed: _editorWin._ed()
                host: _editorWin
                showTitle: false
                onCloseRequested: _layersSide.fold()
            }

            // The Layers / Properties divider.
            Item {
                id: _propsDivider
                objectName: "propsDivider"
                visible: _editorWin.propsShown
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: _layersPanel.bottom
                height: _rightBody.grip
                Rectangle {
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    height: 1
                    color: _dividerArea.containsMouse || _dividerArea.pressed ? Style.accent : Style.lineStrong
                }
                MouseArea {
                    property string actionId: "deviceMap.panels.split"
                    id: _dividerArea
                    anchors.fill: parent
                    anchors.topMargin: -Style.dp(2)
                    anchors.bottomMargin: -Style.dp(2)
                    hoverEnabled: true
                    preventStealing: true
                    cursorShape: Qt.SizeVerCursor
                    property real startY: 0
                    property real startShare: 0
                    onPressed: (m) => {
                        startY = mapToItem(_rightBody, m.x, m.y).y
                        startShare = _rightBody.share
                        _rightBody.liveShare = startShare
                    }
                    onPositionChanged: (m) => {
                        if (!pressed)
                            return
                        var room = Math.max(1, _rightBody.height - _rightBody.grip)
                        var y = mapToItem(_rightBody, m.x, m.y).y
                        _rightBody.liveShare = Math.max(0.2, Math.min(0.8, startShare + (y - startY) / room))
                    }
                    onReleased: {
                        var kept = _rightBody.liveShare
                        _editorWin.propsSplit = kept
                        _rightBody.liveShare = -1
                        _opts.setPropsSplit(kept)
                    }
                    onCanceled: _rightBody.liveShare = -1
                }
            }

            // Properties: the selected item's place, size, angle
            // and style.
            RigPropsPanel {
                id: _propsPanel
                objectName: "propsPanel"
                visible: _editorWin.propsShown
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: _propsDivider.bottom
                anchors.bottom: parent.bottom
                ed: _editorWin._ed()
                host: _editorWin
                onCloseRequested: _editorWin.propsOn = false
            }
        }
    }
}
