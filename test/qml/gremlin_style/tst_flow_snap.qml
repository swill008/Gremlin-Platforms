// SPDX-License-Identifier: GPL-3.0-only
//
// qml/flow_snap.js, the Binding Flow Editor's own copy of the Device Mapping Editor's grid, snap
// and guides (16 S59, S339, S340; D-16-NO-BANDS): pure, so each case gives places and reads
// places. Every case fails on the old code: flow_snap.js did not exist (the file fails to load).
import QtQuick
import QtTest
import "../../../qml/flow_snap.js" as Snap

TestCase {
    name: "FlowSnap"

    // One other box, 160 x 56 at (400, 200): its edges x 400 / 560, middle 480; y 200 / 256, 228.
    readonly property var other: [{ x: 400, y: 200, w: 160, h: 56 }]
    readonly property var none: ({ xs: [], ys: [] })

    function test_the_grid_rounds_to_its_size_and_only_when_on() {
        compare(Snap.snapWorld(13, 8, true), 16)
        compare(Snap.snapWorld(11, 8, true), 8)
        compare(Snap.snapWorld(-4, 8, true), 0)
        compare(Snap.snapWorld(13, 8, false), 13)
        compare(Snap.snapWorld(13, 0, true), 13)
        compare(Snap.SIZES, [1, 2, 4, 8, 12, 16, 24, 32, 48, 64, 200, 400])
        compare(Snap.DEFAULT_SIZE, 8)
    }

    function test_a_place_snaps_to_an_items_edge_within_reach_and_the_grid_otherwise() {
        // 5 from the other box's left edge, but 3 from the grid point 408: as there, a grid point
        // as near or nearer wins.
        compare(Snap.snapPlace({ x: 405, y: 90 }, other, 8, true, true, false, 8, none), { x: 408, y: 88 })
        // 6 left of its right edge (554 -> 560), beyond reach of any grid point nearer.
        compare(Snap.snapPlace({ x: 554, y: 90 }, other, 400, true, true, false, 8, none), { x: 560, y: 90 })
        // Out of reach of every edge: the grid.
        compare(Snap.snapPlace({ x: 700, y: 90 }, other, 400, true, true, false, 8, none), { x: 700, y: 90 })
        compare(Snap.snapPlace({ x: 701, y: 90 }, other, 8, true, true, false, 8, none), { x: 704, y: 88 })
        // Snap to Entities off: the grid only, so the edge is not taken.
        compare(Snap.snapPlace({ x: 554, y: 90 }, other, 400, true, false, false, 8, none), { x: 400, y: 0 })
        // Both off: where it is.
        compare(Snap.snapPlace({ x: 554, y: 93 }, other, 8, false, false, false, 8, none), { x: 554, y: 93 })
    }

    function test_ctrl_held_skips_the_grid_the_items_and_the_guides() {
        var lines = { xs: [101], ys: [] }
        compare(Snap.snapPlace({ x: 405, y: 93 }, other, 8, true, true, true, 8, lines), { x: 405, y: 93 })
        var g = Snap.guides({ x: 405, y: 200, w: 160, h: 56 }, other, true, true, 10, lines)
        compare(g.x, null)
        compare(g.y, null)
    }

    function test_a_ruler_guide_snaps_even_with_snap_to_entities_off() {
        var lines = { xs: [103], ys: [52] }
        compare(Snap.snapPlace({ x: 99, y: 49 }, [], 8, true, false, false, 8, lines), { x: 103, y: 52 })
        compare(Snap.snapPlace({ x: 99, y: 49 }, [], 8, false, false, false, 8, lines), { x: 103, y: 52 })
    }

    function test_the_middle_ranks_before_an_edge_and_a_ruler_guide_before_both() {
        // The moved box's middle x is 482, 2 from the other's middle 480; its left 402 is 2 from
        // the other's left edge 400 too: the middle (rank 1) wins over the edge (rank 3).
        var g = Snap.guides({ x: 402, y: 500, w: 160, h: 56 }, other, true, false, 10, none)
        compare(g.x, 480)
        compare(g.xKind, "center")
        compare(g.y, null)
        // A ruler guide 6 from the left edge wins over the nearer middle (rank 0).
        g = Snap.guides({ x: 402, y: 500, w: 160, h: 56 }, other, true, false, 10, { xs: [396], ys: [] })
        compare(g.x, 396)
        compare(g.xKind, "left")
        // Snap to Entities off: only the ruler guides show.
        g = Snap.guides({ x: 402, y: 203, w: 160, h: 56 }, other, false, false, 10, none)
        compare(g.x, null)
        compare(g.y, null)
        // Edges line up with edges: the top with the other's top.
        g = Snap.guides({ x: 900, y: 203, w: 160, h: 120 }, other, true, false, 10, none)
        compare([g.y, g.yKind], [200, "top"])
    }

    function test_guided_puts_the_box_on_the_line_it_showed() {
        var box = { x: 402, y: 203, w: 160, h: 56 }
        compare(Snap.guided(box, { x: 480, xKind: "center", y: 200, yKind: "top" }), { x: 400, y: 200 })
        compare(Snap.guided(box, { x: 560, xKind: "right", y: 256, yKind: "bottom" }), { x: 400, y: 200 })
        compare(Snap.guided(box, { x: null, xKind: "", y: null, yKind: "" }), { x: 402, y: 203 })
    }

    function test_a_ruler_guide_is_found_held_and_dropped_on_its_ruler() {
        var lines = { xs: [120], ys: [300, 40] }
        compare(Snap.guideAt(lines, 123, 900, 4), { axis: "x", index: 0 })
        compare(Snap.guideAt(lines, 900, 38, 4), { axis: "y", index: 1 })
        compare(Snap.guideAt(lines, 900, 900, 4), null)
        compare(Snap.withHeld(lines, { axis: "y", index: 0, at: 320 }), { xs: [120], ys: [320, 40] })
        compare(Snap.withHeld(lines, { axis: "x", index: -1, at: 8 }), { xs: [120, 8], ys: [300, 40] })
        compare(lines.xs, [120], "the saved guides are not changed")
        verify(Snap.droppedOnRuler("x", -3, 200))
        verify(!Snap.droppedOnRuler("x", 3, -200))
        verify(Snap.droppedOnRuler("y", 300, -1))
        verify(!Snap.droppedOnRuler("y", -300, 1))
    }

    function test_the_drawn_grid_step_stays_on_the_size_and_under_80_lines() {
        compare(Snap.gridStep(8, 600, 80), 8)
        compare(Snap.gridStep(8, 1000, 80), 16)
        compare(Snap.gridStep(1, 10000, 80), 128)
        compare(Snap.gridStep(12, 10000, 80) % 12, 0)
    }
}
