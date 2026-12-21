// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick

// Every node of the Device Mapping Editor in list order (the last on top)
// and the leader canvases, which sit just under the lowest chip. Split out
// of VkbRigEditor.qml (to-do 224); the editor keeps `_chips`, `_lines` and
// `_liveLines` as properties that point at the three aliases below, because
// the rig_*.js files reach them by those names.
Item {
    id: _stack
    property var ed: null
    property alias chips: _chips
    property alias stillLines: _lines
    property alias liveLines: _liveLines
    anchors.fill: parent
    z: 2

    Repeater {
        id: _chips
        model: { ed.tick; return (ed.nodes || []).length }
        delegate: Item {
            id: _wrap
            required property int index
            readonly property var node: {
                ed.tick
                var list = ed.nodes || []
                return (index >= 0 && index < list.length) ? list[index] : null
            }
            readonly property bool live: !!(node && ed.liveIds && ed.liveIds[node.id])
            readonly property int rev: ed.tick + (live ? ed.liveTick : 0)
            // tick: hiding changes the node in place, not the node object.
            // planeShow: the plane's on-screen strength (S115, S120).
            readonly property real planeShow: {
                _wrap.rev
                ed.editPlane; ed.interactive; ed.exporting; ed.showFgFaint
                ed.fgFaint; ed.bgViewHidden; ed.bgViewOpacity
                return ed.planeOpacity(node)
            }
            visible: { _wrap.rev; return node !== null && !node.hidden && planeShow > 0 }
            x: {
                _wrap.rev
                if (!node)
                    return 0
                if (ed.isDraw(node))
                    return ed.drawGeom(node).x
                var x = ed.fxToX(node.chipFx)
                if (ed.isGroup(node))
                    x += ed.groupMinX(node)
                return x
            }
            y: {
                _wrap.rev
                if (!node)
                    return 0
                if (ed.isDraw(node))
                    return ed.drawGeom(node).y
                var y = ed.fyToY(node.chipFy)
                if (ed.isGroup(node))
                    y += ed.groupMinY(node)
                return y
            }
            z: index
            rotation: { _wrap.rev; return (ed.isDraw(node) && node.rot) ? node.rot : 0 }
            opacity: { _wrap.rev; return ((ed.isDraw(node) && node.opacity !== undefined && node.opacity !== null) ? node.opacity : 1) * planeShow }
            transformOrigin: Item.Center
            clip: false
            width: {
                _wrap.rev
                if (!node)
                    return 40
                if (ed.isDraw(node))
                    return ed.drawGeom(node).w
                if (ed.isGroup(node))
                    return ed.groupSpanW(node)
                return (_body.item && _body.item.implicitWidth > 1) ? _body.item.implicitWidth : ed.chipWGuess(node, null)
            }
            height: {
                _wrap.rev
                if (!node)
                    return 20
                if (ed.isDraw(node))
                    return ed.drawGeom(node).h
                if (ed.isGroup(node))
                    return ed.groupSpanH(node)
                return (_body.item && _body.item.implicitHeight > 1) ? _body.item.implicitHeight : ed.chipH(node)
            }

            Loader {
                id: _body
                clip: false
                width: {
                    _wrap.rev
                    if (_wrap.node && (ed.isGroup(_wrap.node) || ed.isDraw(_wrap.node)))
                        return _wrap.width
                    return item ? item.implicitWidth : 0
                }
                height: {
                    _wrap.rev
                    if (_wrap.node && (ed.isGroup(_wrap.node) || ed.isDraw(_wrap.node)))
                        return _wrap.height
                    return item ? item.implicitHeight : 0
                }
                sourceComponent: {
                    var n = _wrap.node
                    if (!n) return _tagComp
                    if (ed.isDraw(n)) return _drawComp
                    return ed.isGroup(n) ? _groupComp : _tagComp
                }
                onLoaded: {
                    item.node = Qt.binding(function() { return _wrap.node })
                    item.rev = Qt.binding(function() { return _wrap.rev })
                    if (_wrap.node && ed.isGroup(_wrap.node))
                        ed.ensureMemberOffsets(_wrap.node)
                    if (_wrap.node && ed.isTable(_wrap.node))
                        ed.ensureTable(_wrap.node)
                }
            }
        }
    }

    // Leader lines and hotspots fade with the foreground (P7a).
    readonly property real fgShow: { ed.editPlane; ed.interactive; ed.exporting; ed.showFgFaint; ed.fgFaint; return ed.foregroundOpacity() }
    RigLeaderLayer { id: _lines; ed: _stack.ed; part: "still"; z: _stack.ed.leaderLayerZ(); opacity: _stack.fgShow; visible: _stack.fgShow > 0 }
    RigLeaderLayer { id: _liveLines; ed: _stack.ed; part: "live"; z: _stack.ed.leaderLayerZ(); opacity: _stack.fgShow; visible: _stack.fgShow > 0 }

    Component {
        id: _groupComp
        RigGroupItem { ed: _stack.ed }
    }

    Component {
        id: _drawComp
        RigDrawItem { ed: _stack.ed }
    }

    Component {
        id: _tagComp
        RigChipItem { ed: _stack.ed }
    }
}
