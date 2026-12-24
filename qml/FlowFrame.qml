// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import Gremlin.Style
import "flow_frames.js" as Frames

// One labelled frame on the Binding Flow Editor's chart (16 S336, S337; D-16-FRAMES), drawn by
// FlowFrames.qml behind the boxes and connections: its rectangle, its label on a tab at its top
// left and, while it is selected, its eight resize handles. Only its tab, its edges and its
// handles take the mouse; inside it the chart's own gestures go on (a frame holds nothing). It
// changes nothing itself: each gesture is a signal the layer turns into a declared
// flowEditor.frame.* action. Chart units; the tab's text, the edges' grip and the handles keep
// their size on screen at every zoom.
Item {
    id: _frame
    objectName: "flowFrame"

    // The chart JSON's frame: {id, label, rect {x, y, w, h}, inside}.
    property var frame: ({ id: "", label: "", rect: { x: 0, y: 0, w: 0, h: 0 }, inside: [] })
    // Where it is drawn now: its rect, or a drag's picture of it (the layer's).
    property var shown: frame.rect
    property bool selected: false
    property bool renaming: false
    property real zoom: 1
    readonly property string frameId: frame.id
    readonly property real _px: 1 / Math.max(0.01, zoom)
    readonly property real _grip: 8 * _px
    readonly property alias tab: _tab
    readonly property alias editor: _edit

    // A press on the tab or an edge (`part` "move") or on a handle (its name), at (x, y) in the
    // layer's chart units, Ctrl held or not; then the pointer's moves and its letting go.
    signal grabbed(string part, real x, real y, bool ctrl)
    signal dragged(real x, real y)
    signal letGo()
    signal renameAsked()
    signal renamed(string label)
    signal renameCancelled()

    x: shown.x
    y: shown.y
    width: shown.w
    height: shown.h

    onRenamingChanged: if (renaming) Qt.callLater(_startTyping)
    Component.onCompleted: if (renaming) Qt.callLater(_startTyping)

    // The label, selected for typing (16 S336, S337), once the field is shown.
    function _startTyping() {
        if (!renaming)
            return
        _edit.text = frame.label
        _edit.selectAll()
        _edit.forceActiveFocus()
    }

    function _at(item, mouse) {
        var p = item.mapToItem(_frame.parent, mouse.x, mouse.y)
        return { x: p.x, y: p.y }
    }

    Rectangle {
        objectName: "flowFrameBody"
        anchors.fill: parent
        color: Qt.rgba(Style.ok.r, Style.ok.g, Style.ok.b, 0.06)
        border.color: _frame.selected ? Style.okBright : Style.ok
        border.width: (_frame.selected ? 3 : 2) * _frame._px
        radius: 6 * _frame._px
    }

    // A grip along each edge (top, right, bottom, left): a press there takes the frame (a drag
    // moves it).
    Repeater {
        model: 4
        delegate: MouseArea {
            id: _edge
            required property int index
            objectName: "flowFrameEdge"
            property string noAction: "A press on the frame's edge selects it; a drag runs flowEditor.frame.move."
            readonly property bool across: index % 2 === 0
            x: across ? 0 : (index === 1 ? _frame.width : 0) - _frame._grip / 2
            y: across ? (index === 2 ? _frame.height : 0) - _frame._grip / 2 : 0
            width: across ? _frame.width : _frame._grip
            height: across ? _frame._grip : _frame.height
            preventStealing: true
            cursorShape: Qt.SizeAllCursor
            onPressed: function(mouse) {
                var p = _frame._at(_edge, mouse)
                _frame.grabbed("move", p.x, p.y, (mouse.modifiers & Qt.ControlModifier) !== 0)
            }
            onPositionChanged: function(mouse) {
                var p = _frame._at(_edge, mouse)
                _frame.dragged(p.x, p.y)
            }
            onReleased: _frame.letGo()
        }
    }

    // The label's tab, on the top edge at the left (picture 2).
    Rectangle {
        id: _tab
        objectName: "flowFrameTab"
        readonly property real pad: 6 * _frame._px
        x: 12 * _frame._px
        y: -height / 2
        width: Math.min(Math.max(_frame.width - x, 0),
                        (_frame.renaming ? Math.max(_label.implicitWidth, 120 * _frame._px) : _label.implicitWidth) + 2 * pad)
        height: _label.implicitHeight + pad
        radius: 4 * _frame._px
        color: _frame.selected ? Style.okBright : Style.ok

        Text {
            id: _label
            objectName: "flowFrameLabel"
            renderType: Text.QtRendering
            x: _tab.pad
            anchors.verticalCenter: parent.verticalCenter
            width: _tab.width - 2 * _tab.pad
            visible: !_frame.renaming
            text: _frame.frame.label
            elide: Text.ElideRight
            color: Style.onLight
            font.bold: true
            font.pixelSize: 14 * _frame._px
        }

        MouseArea {
            id: _tabMouse
            objectName: "flowFrameTabMouse"
            property string noAction: "A press on the tab selects the frame, a drag runs flowEditor.frame.move, a double-click starts its rename."
            anchors.fill: parent
            enabled: !_frame.renaming
            preventStealing: true
            cursorShape: Qt.SizeAllCursor
            onPressed: function(mouse) {
                var p = _frame._at(_tabMouse, mouse)
                _frame.grabbed("move", p.x, p.y, (mouse.modifiers & Qt.ControlModifier) !== 0)
            }
            onPositionChanged: function(mouse) {
                var p = _frame._at(_tabMouse, mouse)
                _frame.dragged(p.x, p.y)
            }
            onReleased: _frame.letGo()
            onDoubleClicked: _frame.renameAsked()
        }

        // The label typed in place (double-click or F2; a new frame's, selected for typing).
        TextField {
            id: _edit
            objectName: "flowFrameRename"
            property string noAction: "Typing the label; Enter runs flowEditor.frame.rename, Esc keeps the old one."
            visible: _frame.renaming
            anchors.fill: parent
            renderType: Text.QtRendering
            font.pixelSize: 14 * _frame._px
            font.bold: true
            padding: 0
            leftPadding: _tab.pad
            selectByMouse: true
            onAccepted: if (_frame.renaming) _frame.renamed(text)
            onActiveFocusChanged: if (!activeFocus && _frame.renaming) _frame.renamed(text)
            Keys.onEscapePressed: function(event) {
                event.accepted = true
                _frame.renameCancelled()
            }
        }
    }

    // The eight resize handles of a selected frame (16 S337).
    Repeater {
        model: _frame.selected ? Frames.HANDLES : []
        delegate: Rectangle {
            required property var modelData
            objectName: "flowFrameHandle"
            readonly property real side: 10 * _frame._px
            x: modelData.fx * _frame.width - side / 2
            y: modelData.fy * _frame.height - side / 2
            width: side
            height: side
            color: Style.okBright
            border.color: Style.bgWell
            border.width: _frame._px

            MouseArea {
                id: _handleMouse
                objectName: "flowFrameHandleMouse"
                property string noAction: "A drag on a handle runs flowEditor.frame.resize when it is let go."
                anchors.fill: parent
                anchors.margins: -2 * _frame._px
                preventStealing: true
                cursorShape: modelData.fx === 0.5 ? Qt.SizeVerCursor
                           : modelData.fy === 0.5 ? Qt.SizeHorCursor
                           : modelData.fx === modelData.fy ? Qt.SizeFDiagCursor : Qt.SizeBDiagCursor
                onPressed: function(mouse) {
                    var p = _frame._at(_handleMouse, mouse)
                    _frame.grabbed(modelData.name, p.x, p.y, false)
                }
                onPositionChanged: function(mouse) {
                    var p = _frame._at(_handleMouse, mouse)
                    _frame.dragged(p.x, p.y)
                }
                onReleased: _frame.letGo()
            }
        }
    }
}
