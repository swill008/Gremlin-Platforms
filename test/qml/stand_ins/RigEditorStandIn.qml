// SPDX-License-Identifier: GPL-3.0-only
//
// Stand-in for the part of qml/VkbRigEditor.qml that qml/rig_selection.js
// (imported without .pragma library) reads: the selection properties, the node
// list and the forwarders of the same names to the program's own rig_chips.js
// and rig_leaders.js. Used by tst_rig_delete_spine.qml.
import QtQuick
import "../../../qml/rig_selection.js" as RigSelection
import "../../../qml/rig_chips.js" as RigChips
import "../../../qml/rig_leaders.js" as RigLeaders

Item {
    property var nodes: []
    property string selectedId: ""
    property int selectedLeader: 0
    property int selectedSpine: -1
    property int bumps: 0
    function nodeAt(id) { return RigChips.nodeAt(id) }
    function ensureLeaders(n) { return RigLeaders.ensureLeaders(n) }
    function currentLeader(n) { return RigLeaders.currentLeader(n) }
    // The right-click context ({nodeId, leader, kind, seg}) or null.
    property var _ctx: null
    function ctxTarget() { return RigChips.nodeAt((_ctx && _ctx.nodeId) || selectedId) }
    function ctxSpineIndex() {
        if (_ctx && _ctx.kind === "spine" && _ctx.seg >= 0)
            return _ctx.seg
        return selectedSpine
    }
    function bump() { bumps++ }
    function deleteSelection() { return RigSelection.deleteSelection() }
    function deleteSelectedSpine() { return RigSelection.deleteSelectedSpine() }
}
