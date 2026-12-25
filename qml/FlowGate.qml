// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Shapes
import Gremlin.Style
import "flow_cull.js" as Cull
import "flow_text.js" as Sizes
import "flow_values.js" as Values

// One gate on a path (16 S70-S72, S75, S102): read-only and drawn dashed, the
// Mode gate, then the Claim gate, then (while the profile is paused) the Pause
// gate after the control's box. No leg: the gate leaders join a control to its
// gates (flow_leaders.js, contract 2.8). Below 60% zoom each gate is a chip with
// its title, or the path's gates fold into one chip, "Mode · Claim · Pause",
// while chart_json's `gates_fold` says so (39 a). A chip's words are one line at
// 10 px on screen, never cut, laid out once (L20); the chip keeps the gate's left
// edge and is just wide enough for them (47 a). Each gate is titled like a box:
// "Mode: <name>" (the path's mode), "Claim" or "Pause" on top, and its line
// under it, chart_json's (`gates`: "active", "claimed: T.16000M", "paused";
// contract 3.14), wrapped to the gate's drawn width on up to two rows (L24, 16
// S371). The note is lights_json's ("not run: …", 16 S109), under the gate that
// held the path: one line in the band under the row that flow_cull.js keeps for
// live words (NOTE_TOP, NOTE_H), as long as its words (never cut). A gate that
// several paths pass is drawn once by FlowCentralGate.qml instead; this one is a
// path's own.
Item {
    id: _gate
    objectName: "flowGate:" + (gate ? gate.start + "/" + gate.gate : "")

    // flow_cull.js gatesOf(): {start, gate, mode, text, state, names?, x, y, w, h,
    // chip}.
    property var gate: null
    property var layout: null
    property bool lit: false
    // Selected (D-16-MOVE-ANY): a gate is selected and moved like a box, never edited.
    property bool selected: false
    property string note: ""
    // The canvas zoom: a chip's words keep a readable size on screen (16 S102).
    property real zoom: 1
    // The part of the world in view, in chart places (null: none). A dashed
    // frame wholly outside it is not shown (flow_cull.js meets()).
    property var window: undefined

    readonly property bool folded: !!gate && gate.gate === "folded"
    // Drawn as a chip (below 60%): the folded chip, or one gate's own.
    readonly property bool asChip: !!gate && (folded || !!gate.chip)
    readonly property string title: !gate || folded ? "" : Values.gateChipWords(gate)
    // The folded chip names the gates the path has, in their order; a gate's own chip its title
    // (flow_values.js gateChipWords(), the words the canvas sizes the chip by).
    readonly property string shownText: asChip ? Values.gateChipWords(gate) : (gate ? gate.text : "")
    // A chip's drawn width, chart units: the canvas's (FlowCanvas gateChipWidthOf(), so the lines
    // end at its edges, LG6); 0 sizes it to its words here.
    property real chipWidth: 0
    readonly property bool _muted: !!gate && gate.state === "not active"
    // How far below the row's top FlowItems.qml draws this gate: a chip sits in the
    // middle of the row.
    readonly property real rowOffset: asChip && layout ? layout.box.h * 0.2 : 0
    // A chip's padding each side, chart units: 8 px on screen.
    readonly property real _chipPad: 8 / Math.max(0.01, zoom)
    // The row's band under the boxes, in this gate's places.
    readonly property real _bandTop: layout ? layout.box.h - rowOffset : 0
    // How wide the live words are drawn (0: none), chart units from the gate's
    // left edge: flow_cull.js keeps a found frame and a loop clear of them.
    readonly property real wordsWidth: note !== "" ? _noteText.x + _noteText.contentWidth : 0

    // A chip is just wide enough for its words (laid out once at 10 px, drawn at 1/zoom: a zoom
    // step changes this figure only); a gate its drawn width.
    width: !gate ? 0 : !asChip ? gate.w : chipWidth > 0 ? chipWidth : Values.chipWidth(_text.implicitWidth, zoom, 0)
    // Placed by FlowItems.qml; a chip sits in the middle of the row; a gate is its drawn height.
    height: !layout ? 0 : asChip ? layout.box.h * 0.6 : (gate && gate.h ? gate.h : layout.box.h)

    function _inView(dy, h) {
        return window === undefined || Cull.meets(window, { x: x, y: y + dy, w: width, h: h })
    }

    Shape {
        objectName: "flowGateFrame"
        anchors.fill: parent
        visible: _gate._inView(0, _gate.height)
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeWidth: _gate.selected ? 2 : 1
            strokeColor: _gate.note !== "" ? Style.danger : _gate.selected ? Style.accent
                         : _gate.lit ? Style.okBright : Style.lineStrong
            strokeStyle: ShapePath.DashLine
            dashPattern: [4, 3]
            fillColor: _gate.lit ? Style.okFill : Style.bgWell
            PathRectangle {
                x: 0.5; y: 0.5
                width: _gate.width - 1
                height: _gate.height - 1
                radius: _gate.height / 4
            }
        }
    }

    // The title on top, as a box's name (16 S67, S70, S71): one line.
    Text {
        renderType: Text.QtRendering
        id: _title
        objectName: "flowGateTitle"
        visible: !_gate.asChip
        x: 10
        // No room while a chip: a chip's width follows the zoom, the hidden title is not laid
        // out again for it (L20).
        width: _gate.asChip ? 0 : parent.width - 20
        // Where it always was on a gate of the box's height; a taller gate keeps it there.
        y: (_gate.layout ? _gate.layout.box.h : parent.height) * 0.18
        text: _gate.title
        color: _gate._muted ? Style.fgSoft : Style.fgStrong
        font.bold: true
        font.pixelSize: Sizes.size(_gate.layout, "title")
        elide: Text.ElideRight
    }

    // The gate's line under the title at the Small Notes size, wrapped to the gate's drawn
    // width on up to two rows (L24, 16 S371; a longer one ends in "…"); a chip's words alone,
    // one line at 10 px laid out once, drawn at 1/zoom (L20), never cut (47 a).
    Text {
        id: _text
        renderType: Text.QtRendering
        objectName: "flowGateText"
        readonly property real unzoom: _gate.asChip ? Math.max(0.01, _gate.zoom) : 1
        x: _gate.asChip ? _gate._chipPad : _title.x
        width: _gate.asChip ? implicitWidth : parent.width - 2 * x
        y: _gate.asChip ? (parent.height - implicitHeight / unzoom) / 2 : _title.y + _title.height + 2
        // One row keeps today's row height, its words in the middle of it.
        height: _gate.asChip ? implicitHeight : Math.max(implicitHeight, Math.ceil(Sizes.px(_gate.layout, "note", 16)))
        scale: 1 / unzoom
        transformOrigin: Item.TopLeft
        text: _gate.shownText
        color: _gate._muted ? Style.fgMuted : _gate.asChip ? Style.fg : Style.fgSoft
        // A small note ("claimed: ..."): the Small Notes size (G10; 11 at the default).
        font.pixelSize: _gate.asChip ? 10 : Sizes.px(_gate.layout, "note", 11)
        wrapMode: _gate.asChip ? Text.NoWrap : Text.Wrap
        maximumLineCount: _gate.asChip ? 1 : 2
        verticalAlignment: _gate.asChip ? Text.AlignTop : Text.AlignVCenter
        elide: _gate.asChip ? Text.ElideNone : Text.ElideRight
    }

    // Why the binding didn't run (16 S109): one line in the row's band.
    Text {
        renderType: Text.QtRendering
        id: _noteText
        objectName: "flowGateNote"
        visible: _gate.note !== ""
        x: 0
        y: _gate._bandTop + Cull.NOTE_TOP + 1
        height: Cull.NOTE_H - 2
        text: _gate.note
        color: Style.dangerText
        font.pixelSize: Sizes.size(_gate.layout, "note")
        fontSizeMode: Text.VerticalFit
        minimumPixelSize: 6
        verticalAlignment: Text.AlignVCenter
        wrapMode: Text.NoWrap
    }
}
