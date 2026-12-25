// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import Gremlin.Style
import "flow_cull.js" as Cull
import "flow_hit.js" as Hit
import "flow_text.js" as Sizes
import "flow_values.js" as Values

// One box on the Binding Flow Editor's chart (16 S67, S68): a control's box (a
// start, or a picked control with no binding yet, 16 S63) or an action box.
// Drawn like the Device Mapping Editor's chips: dark, fully rounded, a light
// outline, the name on top and the settings line under it; below 60% zoom a
// chip with chart_json's `chip` words (a control's full name, a box's kind and
// key detail, 47 a) on one line, never cut, readable on screen (16 S102): the
// chip keeps the box's left edge and middle and is just wide enough for them.
// A box is drawn at chart_json's `size` (the width the person gave it, 16 S96). Green, red and blue only for state: lit, stopped,
// selected (16 S68, S107, S109); a lit control's box and a lit output box are
// solid bright green with dark text, so the two ends of the path stand out,
// and a lit box between them is green (D-16-LIGHTS-PER-CONTROL). The words
// come from chart_json and lights_json, but a control's own words, which
// FlowItems.qml gives ("Combat's own" in a child mode, L22; picture 03); the place
// is set by FlowItems.qml, which also draws the found outline round the path
// (16 S105). A control's box (a binding's, a free one or a picked control's)
// carries its mode's tag above its top left when chart_json gives one: only
// when the profile has two or more modes (FlowModeTag.qml, D-16-NO-BANDS).
//
// Edit on the chart (16 S67, S83-S92, S324-S328): an action box shows its main values as
// text lines (`node.box.lines`, the box as tall as `node.box.h` says); a control box keeps its
// own line and shows its values under it (`node.binding.control.lines`). A part that has a key is a
// value: it gets a dotted underline while the pointer is over the box and the profile is
// stopped (`editable`), and a click on it edits it in place (the canvas asks `valueAt`).
//
// The title and the lines under it sit as one block in the middle of the box, as much space
// above as below, left-aligned (question 70 a); each kind of text is drawn at its Options › Text
// Size size from the chart's `layout.text` (G10, flow_text.js), and the box is as tall as they need.
// A control box's title is the control's name, its device on the smaller line under it (L21);
// a line too long for the box wraps onto a second row and the box is as tall as its rows (16
// S371, L24 a: the canvas tells the editor the rows, the layout gives the height); only text
// needing more ends in "…", and the box's tool tip holds it whole.
// Zoom (L20): every text is laid out once at its size in chart units and the world's scale draws
// it larger or smaller (Text.QtRendering scales its glyphs), so a zoom step re-shapes nothing; a
// chip's title keeps its 10 px and is scaled to the screen instead.
Item {
    id: _box
    objectName: "flowBox:" + (node ? node.id : "")

    property var node: null
    property var layout: null
    // flow_cull.js's made connections: a point's name keeps off the line leaving it (G6).
    property var connections: []
    property bool chip: false
    // The profile is paused: a box that keeps running then carries its mark (16 S75).
    property bool paused: false
    property bool selected: false
    // "", "lit", "output" or "stop" (flow_lights.js boxState).
    property string light: ""
    property string note: ""
    property bool found: false
    // "", "ok" or "refused": a drag over this box (16 S79, S200).
    property string target: ""
    // The canvas zoom: a chip's title keeps a readable size on screen (16 S102).
    property real zoom: 1
    // A control's own words after its device: "Combat's own" in a child mode (16 S67, L22).
    property string ownLine: ""
    // The profile is stopped, so a value can be edited (FlowItems.qml gives !editor.running).
    property bool editable: false
    // The value open in place now, "<box id>:<key>" (FlowItems.qml gives the canvas's), or "".
    property string valueOpen: ""
    // The pointer is over this control's path (a central gate's point or piece, 16 S102): its
    // out point is drawn in the selection colour.
    property bool pathHover: false

    readonly property bool isBox: !!node && node.kind === "box"
    readonly property var control: node && !isBox ? node.binding.control : null
    // L21: a control box's title is the control's name ("Button 12").
    readonly property string title: isBox ? node.box.name : (control ? (control.label || control.control || "") : "")
    // L21: its device on the smaller line under it, then its "as" tag or its own words.
    readonly property string controlLine: control ? Values.controlLine(node, ownLine) : ""
    // TEMP (TMP-1254): removed at merge step 3 (How it flows to box_lines): the Library's boxes
    // still give one `line` each; the editor's boxes give `lines`.
    readonly property string line: isBox ? (node.box.line || "") : controlLine
    readonly property bool hasLines: !!node && Values.boxLines(node).length > 0
    // Each value part's rectangle in the box (the drawing and the click use these).
    readonly property var parts: layout && node ? Values.partRects(node, layout, _measure, ownLine) : []
    // As tall as its rows, its wrapped lines' included (16 S371), before Rust has them too.
    readonly property real bodyHeight: layout ? Values.drawnHeight(node, layout, _measure, ownLine) : 0
    // The title's top: the text block in the middle of the box (question 70 a).
    readonly property real titleTop: layout && node ? Values.titleY(node, layout, _measure, ownLine) : 0
    readonly property string tag: control && control.treat_as ? control.treat_as : ""
    // chart_json's `tag` of a control's box: its mode's name, or "" (one mode).
    readonly property string modeTag: node && !isBox ? (node.binding.tag || "") : ""
    readonly property bool _lit: light === "lit" || light === "output"
    // An end of a lit path: the control's own box or an output box (D-16-LIGHTS-PER-CONTROL).
    readonly property bool bright: light === "output" || (light === "lit" && !isBox)
    // The note says where a press stopped (16 S109): drawn in its red frame.
    readonly property bool _stopNote: note !== "" && light === "stop"
    // How wide the live words are drawn (0: none), chart units from the box's
    // left edge: flow_cull.js keeps a found frame and a loop clear of them.
    readonly property real wordsWidth: note === "" ? 0 : _stopNote ? _noteFrame.width : _note.contentWidth
    readonly property var points: {
        var pts = Hit.outPoints(node, layout)
        for (var i = 0; i < pts.length; i++) {
            pts[i].x -= node.x
            pts[i].y -= node.y
        }
        return pts
    }

    // The words a chip shows (47 a): chart_json's `chip`, else the title.
    readonly property string chipText: Values.chipWords(node)
    // A chip's drawn width, chart units: the canvas's (FlowCanvas chipWidthOf(), the one owner, so
    // the lines end at its edge, LG6); 0 sizes it to its words here (flow_values.js chipWidth()).
    property real chipWidth: 0

    width: layout && node ? Values.widthOf(node, layout) : 0
    height: bodyHeight

    FontMetrics {
        id: _fm
        font.pixelSize: Values.FONT
    }
    function _measure(text) {
        return Math.ceil(_fm.advanceWidth(text)) + 1
    }

    // The value part under a point in chart units, or null: {box, key, rect} (the canvas's click).
    function valueAt(px, py) {
        return node && layout && !chip ? Values.valueAt(node, px, py, layout, _measure, ownLine) : null
    }

    HoverHandler {
        id: _hover
    }

    // L21: the whole words of every text cut at the box's edge, for the tool tip ("" when none is).
    readonly property string cutWords: {
        var cut = []
        if (_title.truncated)
            cut.push(_title.text)
        if (_line.visible && _line.truncated)
            cut.push(_line.text)
        for (var i = 0; i < _parts.count; i++) {
            var row = _parts.itemAt(i)
            if (row && row.cut)
                cut.push(row.whole)
        }
        return cut.join("\n")
    }
    ToolTip.visible: !chip && _hover.hovered && cutWords !== ""
    ToolTip.text: cutWords

    Rectangle {
        id: _body
        objectName: "flowBoxBody"
        x: 0
        // A chip is just wide enough for its words (laid out once, drawn at 1/zoom: a zoom step
        // changes this figure only); it may be wider or narrower than the box (47 a).
        readonly property real chipPad: Math.max(8 / Math.max(0.01, _box.zoom), radius * 0.6)
        width: !_box.chip ? parent.width
             : _box.chipWidth > 0 ? _box.chipWidth
             : Values.chipWidth(_chipTitle.implicitWidth, _box.zoom, radius * 0.6)
        height: parent.height
        y: 0
        radius: Math.min(height, layout ? layout.box.h : height) / 2
        antialiasing: true
        color: _box.light === "stop" ? Style.dangerFill
             : _box.bright ? Style.okBright
             : _box._lit ? Style.okFill
             : _box.isBox ? Style.bgCard : Style.bgRaised
        border.width: _box.selected || _box.found || _box.target !== "" ? 2 : 1
        border.color: _box.target === "refused" ? Style.danger
                    : _box.target === "ok" ? Style.accent
                    : _box.selected ? Style.accent
                    : _box.found ? Style.okBright
                    : _box.light === "stop" ? Style.danger
                    : _box._lit ? Style.okBright
                    : Style.lineStrong
    }

    FlowModeTag {
        x: _title.x
        text: _box.modeTag
    }

    Text {
        renderType: Text.QtRendering
        id: _title
        objectName: "flowBoxTitle"
        visible: !_box.chip
        x: _body.radius * 0.6
        width: parent.width - 2 * x
        y: _box.titleTop
        height: Sizes.titleH(_box.layout)
        text: _box.title
        color: _box.bright ? Style.okBrightText : Style.fgStrong
        font.bold: true
        font.pixelSize: Sizes.size(_box.layout, "title")
        elide: Text.ElideRight
    }

    // A chip's words (16 S102, 47 a): chart_json's `chip`, one line at 10 px on screen at any
    // zoom, never cut. Its font size and width never change (L20): its own scale undoes the zoom,
    // from the box's left edge (the chip's padding), in the middle of the box.
    Text {
        id: _chipTitle
        renderType: Text.QtRendering
        objectName: "flowBoxChipTitle"
        visible: _box.chip
        readonly property real unzoom: _box.chip ? Math.max(0.01, _box.zoom) : 1
        x: _body.chipPad
        y: (parent.height - implicitHeight / unzoom) / 2
        scale: 1 / unzoom
        transformOrigin: Item.TopLeft
        text: _box.chip ? _box.chipText : ""
        color: _box.bright ? Style.okBrightText : Style.fgStrong
        font.bold: true
        font.pixelSize: 10
        wrapMode: Text.NoWrap
        maximumLineCount: 1
    }

    Text {
        renderType: Text.QtRendering
        id: _line
        objectName: "flowBoxLine"
        visible: !_box.chip && (_box.isBox ? (!_box.hasLines && _box.line !== "")
                                          : (_box.line !== "" || _box.tag !== ""))
        x: _title.x
        width: _title.width
        y: _title.y + _title.height + 2
        // Two rows when it passes the edge (16 S371, L24 a); the second ends in "…" if it needs more.
        readonly property int rows: _box.layout ? Values.textRows(_box.line, Values.layoutFor(_box.node, _box.layout), _box._measure) : 1
        height: Sizes.rowH(_box.layout) + (rows - 1) * Sizes.step(_box.layout)
        text: _box.line
        color: _box.bright ? Style.okBrightText : Style.fgSoft
        font.pixelSize: Sizes.size(_box.layout, "detail")
        wrapMode: rows > 1 ? Text.Wrap : Text.NoWrap
        maximumLineCount: rows
        elide: Text.ElideRight
    }

    // The value lines (3.5): light text for a value, the note grey for a joining word, red for a
    // part that can't send (C-4). A taller box keeps its way in and out points where they are.
    Repeater {
        id: _parts
        model: _box.chip ? [] : _box.parts
        delegate: Item {
            id: _part
            required property var modelData
            readonly property bool open: _box.valueOpen === _box.node.id + ":" + modelData.key
            // L21: cut at the box's edge, its whole words go in the box's tool tip.
            readonly property bool cut: _partText.truncated
            readonly property string whole: modelData.whole || modelData.text
            x: modelData.x
            y: modelData.y
            width: modelData.w
            height: modelData.h
            Text {
                renderType: Text.QtRendering
                id: _partText
                objectName: "flowValue:" + _part.modelData.key
                visible: _part.modelData.text !== ""
                width: parent.width
                text: _part.modelData.text
                color: _part.modelData.cantSend ? Style.danger
                     : _part.modelData.editable ? Style.fgSoft : Style.fgMuted
                font.pixelSize: Sizes.size(_box.layout, "detail")
                elide: Text.ElideRight
            }
            // The dotted underline of an editable part (16 S83; contract 3.10 k).
            Repeater {
                model: _part.modelData.editable && (_part.open || (_box.editable && _hover.hovered))
                       ? Math.floor(_part.width / 3) : 0
                delegate: Rectangle {
                    objectName: "flowValueDot"
                    required property int index
                    x: index * 3
                    y: _part.height - 1
                    width: _part.open ? 3 : 1
                    height: 1
                    color: Style.fgMuted
                }
            }
        }
    }

    // The way in: the middle of the left edge (a control's box takes none).
    Rectangle {
        visible: _box.isBox && !_box.chip
        width: 8; height: 8; radius: 4
        x: -4; y: (layout && node ? Values.pointsHeight(node, layout) : parent.height) / 2 - 4
        color: Style.fgMuted
        border.color: Style.lineStrong
    }

    Repeater {
        model: _box.points
        delegate: Item {
            id: _pt
            required property var modelData
            required property int index
            x: modelData.x
            y: modelData.y
            Rectangle {
                objectName: "flowPoint:" + _pt.modelData.name
                visible: !_box.chip
                width: 8; height: 8; radius: 4
                x: -4; y: -4
                color: _box.pathHover && !_box.isBox ? Style.accent : Style.fgMuted
                border.color: Style.lineStrong
            }
            // Named beside the point only on a box with two or more (16 S68). The word sits just
            // above the connection's first stretch, which leaves the point level (the order number
            // is on the same side, past it), or just below it when the line turns upward at the
            // middle between the boxes, so no line runs through it (16 S20, S68; G6).
            readonly property bool below: !!_box.node && Hit.nameBelow(_box.connections, _box.node.id, modelData.name)
            Text {
                renderType: Text.QtRendering
                objectName: "flowPointLabel:" + _pt.modelData.name
                visible: !_box.chip && Hit.pointLabelShown(_box.points, _pt.index)
                x: 8; y: _pt.below ? 2 : -height - 1
                text: _pt.modelData.label
                color: Style.fgMuted
                font.pixelSize: Sizes.size(_box.layout, "label")
            }
        }
    }

    // The box's mark (warning or error) and the shared mark (16 S69, Rust's
    // word "shared").
    Text {
        renderType: Text.QtRendering
        id: _mark
        objectName: "flowBoxMark"
        readonly property var mark: _box.isBox ? (_box.node.box.mark || null) : null
        visible: !_box.chip && !!mark
        anchors.right: parent.right
        anchors.rightMargin: _body.radius * 0.5
        y: _title.y - 3
        text: "⚠"
        font.family: Style.symbolFont
        font.pixelSize: Sizes.px(_box.layout, "title", 12)
        color: mark && mark.kind === "error" ? Style.danger : Style.warn
    }
    // While paused, the mark of a box that keeps running (16 S75): a sign
    // only, as the spec and glossary give it no words.
    Text {
        renderType: Text.QtRendering
        objectName: "flowBoxRunsPaused"
        visible: !_box.chip && _box.paused && _box.isBox && !!_box.node.box.keeps_running_while_paused
        anchors.right: _mark.visible ? _mark.left : parent.right
        anchors.rightMargin: _mark.visible ? 4 : _body.radius * 0.5
        y: _title.y - 3
        text: "▶"
        font.family: Style.symbolFont
        font.pixelSize: Sizes.px(_box.layout, "title", 11)
        color: _box.bright ? Style.okBrightText : Style.fgStrong
    }
    Text {
        renderType: Text.QtRendering
        objectName: "flowBoxShared"
        readonly property string shared: _box.isBox ? (_box.node.box.shared || "") : ""
        visible: !_box.chip && shared !== ""
        anchors.right: parent.right
        anchors.rightMargin: _body.radius * 0.5
        anchors.bottom: parent.bottom
        anchors.bottomMargin: parent.height * 0.12
        width: Math.min(implicitWidth, parent.width / 2)
        text: shared
        color: _box.bright ? Style.okBrightText : Style.fgMuted
        font.pixelSize: Sizes.px(_box.layout, "note", 9)
        elide: Text.ElideRight
    }

    // The live words under the box: count, where it stopped (16 S108, S109). One
    // line in the band flow_cull.js keeps for them (NOTE_TOP, NOTE_H), whatever
    // the font: the words shrink to fit it, never cut. Where a press stopped
    // they sit in a red frame as long as the words (picture 05).
    Rectangle {
        id: _noteFrame
        objectName: "flowBoxNoteFrame"
        visible: _box._stopNote
        y: parent.height + Cull.NOTE_TOP
        width: _note.contentWidth + 2 * _note.x
        height: Cull.NOTE_H
        radius: height / 2
        color: Style.dangerFill
        border.color: Style.danger
    }
    Text {
        renderType: Text.QtRendering
        id: _note
        objectName: "flowBoxNote"
        visible: _box.note !== ""
        x: _box._stopNote ? 7 : 0
        y: parent.height + Cull.NOTE_TOP + 1
        height: Cull.NOTE_H - 2
        text: _box.note
        color: _box._stopNote ? Style.fgStrong : Style.okText
        font.pixelSize: Sizes.size(_box.layout, "note")
        fontSizeMode: Text.VerticalFit
        minimumPixelSize: 6
        verticalAlignment: Text.AlignVCenter
        wrapMode: Text.NoWrap
    }
}
