// SPDX-License-Identifier: GPL-3.0-only
//
// Guard (to-do 227, checked 2026-12-21: no bug): Delete Spine in the Device
// Mapping Editor removes only the selected spine of the selected leader, and
// nothing else (other spines, chips, shapes). Drives the program's own
// qml/rig_selection.js deleteSelection(), which, like in VkbRigEditor.qml, is
// imported without .pragma library and reads the editor's ids and properties;
// stand_ins/RigEditorStandIn.qml stands in for those with the editor's own
// forwarders to qml/rig_chips.js (nodeAt) and qml/rig_leaders.js.
import QtQuick
import QtTest
import "../stand_ins"

TestCase {
    id: testCase
    name: "RigDeleteSpine"

    RigEditorStandIn { id: ed }

    function fresh() {
        var leader = {
            id: "c1_L0",
            from: { type: "chip", id: "c1", pin: "right" },
            to: { type: "hot", id: "c1" },
            spines: [{ fx: 0.1, fy: 0.1 }, { fx: 0.2, fy: 0.2 }]
        }
        ed.nodes = [
            { id: "c1", kind: "chip", leaders: [leader], spines: leader.spines },
            { id: "c2", kind: "chip", leaders: [{ id: "c2_L0", spines: [{ fx: 0.5, fy: 0.5 }] }] }
        ]
        ed.selectedId = "c1"
        ed.selectedLeader = 0
        ed.selectedSpine = -1
        ed.bumps = 0
    }

    function test_deletes_only_the_selected_spine() {
        fresh()
        ed.selectedSpine = 1
        ed.deleteSelection()
        var n = ed.nodeAt("c1")
        compare(n.leaders[0].spines.length, 1)
        compare(n.leaders[0].spines[0].fx, 0.1)
        compare(ed.selectedSpine, -1)
        compare(ed.bumps, 1)
        // Nothing else went: both chips are still there, and the other
        // chip's own spine is untouched.
        compare(ed.nodes.length, 2)
        compare(ed.nodeAt("c2").leaders[0].spines.length, 1)
    }

    function test_nothing_selected_changes_nothing() {
        fresh()
        ed.deleteSelection()
        compare(ed.nodeAt("c1").leaders[0].spines.length, 2)
        compare(ed.nodes.length, 2)
        compare(ed.bumps, 0)
        ed.selectedId = ""
        ed.selectedSpine = 0
        ed.deleteSelection()
        compare(ed.nodes.length, 2)
        compare(ed.nodeAt("c1").leaders[0].spines.length, 2)
        compare(ed.bumps, 0)
    }

    // Right-click spine 1 of c1, close the menu (context stays), select
    // another chip's spine 0: Delete Spine acts on the right-clicked spine.
    function test_menu_delete_uses_the_right_clicked_spine() {
        fresh()
        ed._ctx = { nodeId: "c1", leader: 0, kind: "spine", seg: 1 }
        ed.selectedId = "c2"
        ed.selectedLeader = 0
        ed.selectedSpine = 0
        ed.deleteSelectedSpine()
        compare(ed.nodeAt("c1").leaders[0].spines.length, 1)
        compare(ed.nodeAt("c1").leaders[0].spines[0].fx, 0.1)
        compare(ed.nodeAt("c2").leaders[0].spines.length, 1)
        ed._ctx = null
    }
}
