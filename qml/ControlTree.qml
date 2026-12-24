// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style
import "row_lookup.js" as RowLookup

// The control list shared by the control pages (Device Bindings, Keyboard,
// Logical Device, OSC): group and input rows from the page's layout model
// (with OSC's feedback rows and the Xbox Output View's writer rows under an
// input), each input's small paths, multi-select, drag order. A click only
// selects; a double-click or Enter opens the Binding Flow Editor (16 S124,
// S125, S136) and hovering shows the binding's picture (S121). No row has a
// tree of actions under it (S124). Menus stay with the page: the rows only
// say where the right-click was. Live lights and bars are an optional
// decoration, on for the Device Bindings page only (05 S131).
Item {
    id: _tree

    property var layout: null
    property bool locked: false
    // Why the layout can't change now (05, 01 S206): while set, grips and drop areas are off.
    readonly property string layoutOffReason: layout && layout.layoutOffReason ? String(layout.layoutOffReason) : ""
    readonly property bool layoutOn: layoutOffReason.length === 0
    property string namePrefix: "control"
    // The page's action key ("bindings", "logical", "keyboard", "osc"): the
    // rows' clicks are that page's actions (<key>.select, <key>.row.toggle,
    // <key>.group.toggle, <key>.row.move, <key>.row.editInFlow ...; 13 S119).
    property string actionPrefix: ""
    property string emptyText: ""
    property bool filtering: false
    property string dragMime: "application/x-gremlin-control"
    // The drag ghost is drawn here so the list never clips it.
    property Item dragLayer: _tree
    // Page-only widgets at the right end of a row. The loaded item's parent
    // has rowModel (the row's model data) and locked; the item says whether
    // it takes room with "property bool wanted".
    property Component rowExtras: null
    // View only: no grips, no drag or drop, no hover picture, no right-click
    // menus and no signals that open the editor; a click only selects, carets
    // still fold.
    property bool readOnly: false
    // False: group rows are not drawn and rows are not indented under them.
    property bool showGroups: true
    // False: the list doesn't scroll itself (no flick, no scrollbar); an
    // outer ScrollView sizes it from listHeight and scrolls it.
    property bool ownScroll: true
    // The rows' full height with the list padding, for that outer view.
    readonly property real listHeight: _list.contentHeight
        + padPx(listPadShape, listPad, listPadTop)
        + padPx(listPadShape, listPad, listPadBottom)

    // Appearance; the defaults are the Logical Device page's.
    property int parentHeight: 44
    // The feedback and writer rows' height (the rows under an input).
    property int childHeight: 32
    property int rowSpacing: 4
    property int groupInside: 0
    // Row placement (AP3): input (parent) rows and the rows under them (every
    // other non-group row) take widthPct of the room right of their indent, placed
    // left, center or right; groupSpacing is extra room above each group
    // after the first. Defaults: today's full-width, left-placed rows.
    property string parentAlign: "left"
    property int parentWidthPct: 100
    property string childAlign: "left"
    property int childWidthPct: 100
    property int groupSpacing: 0
    property string listPadShape: "sides"
    property int listPad: 0
    property int listPadTop: 0
    property int listPadRight: 0
    property int listPadBottom: 0
    property int listPadLeft: 0
    property string groupPadShape: "sides"
    property int groupPad: 0
    property int groupPadTop: 0
    property int groupPadRight: 8
    property int groupPadBottom: 0
    property int groupPadLeft: 8
    property int groupRadius: 3
    property color colorGroup: Style.bgRaised
    property string parentPadShape: "sides"
    property int parentPad: 0
    property int parentPadTop: 0
    property int parentPadRight: 8
    property int parentPadBottom: 0
    property int parentPadLeft: 24
    property int parentRadius: 3
    property color colorParent: Style.bgCard
    property int parentIndent: 16
    property int childIndent: 32
    property string childPadShape: "sides"
    property int childPad: 0
    property int childPadTop: 0
    property int childPadRight: 8
    property int childPadBottom: 0
    property int childPadLeft: 0
    property int childRadius: 3
    property color colorChild: Style.bgCard
    property bool showChildren: true
    property bool showSummary: true
    // A parent row's bindings after its name (05 S142, 16 S116-S119):
    // "Bindings", "[n]", then one small path per binding (the chip when the
    // binding is one plain output), from the bindingCount and paths roles (a
    // list without them, the Xbox Output View's, shows nothing). The pages set
    // these from Appearance › Bindings.
    property bool showBindings: true
    property int bindingsWordSize: 12
    property color bindingsWordColor: Style.fgMuted
    property int bindingsNumberSize: 12
    property bool bindingsNumberMono: true
    property color bindingsNumberColor: Style.bindingText
    property bool bindingsBrackets: true
    property int bindingTargetSize: 12
    property bool bindingTargetMono: true
    property color bindingTargetTextColor: Style.bindingText
    property color bindingTargetBgColor: Style.bindingBg
    property color bindingTargetBorderColor: Style.bindingBorder
    property int bindingTargetBorderWidth: 1
    property bool bindingTargetRounded: true
    property int bindingTargetRadius: 5
    property int bindingTargetSpacing: 6
    // Group details: the line under a group's name, in this order, from the
    // group roles (groupCounts, groupNoBindings, ...); Row details: after a
    // bindable row's bindings. Bindings number style; Binding output not found in
    // the warning colour (05, batch L).
    property bool groupControlsByType: true
    property bool groupBindingsByType: true
    property bool groupNoBindings: false
    property bool groupOutputNotFound: false
    property bool groupOutputDevices: false
    property bool groupActionTypes: false
    property bool groupCustomNames: false
    property bool groupOtherModes: false
    property bool groupWrapDetails: false
    property bool groupHideEmpty: false
    property bool rowActionTypes: false
    property bool rowOutputNotFound: false
    property bool rowOtherModes: false
    property bool rowSystemName: false
    property bool rowHasCondition: false
    property bool rowNoBindings: false
    property bool rowWrapDetails: false
    property int summaryFont: 11
    property int parentFont: 13
    property int groupFont: 15
    property int childFont: 13
    property bool parentBold: true
    property color colorText: Style.fg
    property color colorMuted: Style.fgMuted
    property color colorSelected: Style.infoFill
    property color colorSelectBorder: Style.line
    property color colorBorder: Style.line
    property int caretSize: 18
    property color colorCaret: Style.fg
    property int gripWidth: 8
    property int gripHeight: 18
    property int gripRadius: 2
    property color colorGrip: Style.lineStrong

    // Live decoration (05 S131): a pressed button or hat tints its parent
    // row, an axis gets a bar along the row's bottom. The values come from
    // liveState (a DeviceLiveState: stamp, kindAt(i), valueAt(i)) at the
    // row's "liveIndex" role (-1 or missing: no live value).
    property bool liveDecoration: false
    property var liveState: null
    property bool liveBars: true
    property bool liveLeds: true
    property color colorLive: Style.ok

    // The row last shown by showKey(); _flashKey outlines it for a moment.
    property string highlightKey: ""
    property string _flashKey: ""
    // False once the tree is being torn down. An unloading Loader ends the
    // page's context (and so the tree's) before it deletes the page; the
    // tree's functions can't run after that, so a call queued before it
    // (showKey()'s second look) checks this first.
    property bool _alive: true
    Component.onDestruction: _alive = false

    // Selected parent keys; open parents; folded groups. No [] / {} here:
    // a literal is a binding, and select() / toggleOpen() / toggleGroup()
    // assign them (qt.qml.binding.removal). Set in Component.onCompleted;
    // rows built before that read them guarded.
    property var picked: null
    property var opened: null
    property var collapsed: null
    property string _dragFrom: ""

    signal parentMenu(string key, string title, string userName, string groupName, var item, real x, real y)
    signal groupMenu(string groupName, var item, real x, real y)
    signal pageMenu(var item, real x, real y)
    // A double-click, Enter or the hover picture's button on an input row: the
    // page opens the Binding Flow Editor on it (16 S136, S149).
    signal openRequested(string key)
    // An Action Library item (its key) dropped on an input row it fits (16 S145, S207;
    // RowLibraryDrop.qml): the page runs its declared <key>.row.insertItem {row, item}.
    signal libraryItemDropped(string key, string item)
    // Rows of kind "feedback" (OSC, 09 S153): offered while locked too,
    // since feedback stays editable while a profile runs (S155).
    signal feedbackMenu(string key, string title, bool enabled, var item, real x, real y)
    // A double-click or Enter on a feedback row: the page opens its editor.
    signal feedbackClicked(string key, string title)
    signal clearFilters()

    function toggleOpen(key) {
        var next = Object.assign({}, opened)
        next[key] = !next[key]
        opened = next
    }

    function toggleGroup(key) {
        var next = Object.assign({}, collapsed)
        next[key] = !next[key]
        collapsed = next
    }

    function select(key, shift) {
        _feedbackKey = ""
        var next = (picked || []).slice()
        if (!shift) {
            next = [key]
        } else {
            var at = next.indexOf(key)
            if (at < 0)
                next.push(key)
            else
                next.splice(at, 1)
        }
        picked = next
        layout.setSelection(next)
    }

    // The feedback row last clicked (OSC): it takes Enter, as the input rows
    // do (09 S198). Selecting an input clears it.
    property string _feedbackKey: ""
    property string _feedbackTitle: ""
    function pickFeedback(key, title) {
        picked = []
        layout.setSelection([])
        _feedbackKey = key
        _feedbackTitle = title
    }

    // Enter opens the first picked input in the Binding Flow Editor (16 S136,
    // S137), or the picked feedback row's editor. A rename box or the Find bar
    // that has the focus takes Enter itself.
    Keys.onPressed: (e) => {
        if (readOnly || (e.key !== Qt.Key_Return && e.key !== Qt.Key_Enter))
            return
        if (firstPickedKey.length > 0)
            openRequested(firstPickedKey)
        else if (_feedbackKey.length > 0)
            feedbackClicked(_feedbackKey, _feedbackTitle)
        else
            return
        e.accepted = true
    }

    // The hover picture (16 S121): one for the list, shown under the input row
    // the pointer rests on, kept while the pointer is over it.
    property string _hoverKey: ""
    function rowHovered(key, on) {
        if (on) {
            _hoverKey = key
            _hoverClose.stop()
            _hoverOpen.restart()
        } else if (key === _hoverKey) {
            _hoverOpen.stop()
            _hoverClose.restart()
        }
    }
    function closeHover() {
        _hoverOpen.stop()
        _hoverClose.stop()
        _pic.close()
    }
    function _showHover() {
        var at = _rowOf(_hoverKey)
        var row = at < 0 ? null : _list.itemAtIndex(at)
        if (!row || !_pic.parent)
            return
        _pic.hover = row.model.hover
        _pic.paths = row.model.paths
        var p = row.mapToItem(_pic.parent, 0, row.height)
        var room = _pic.parent.height - p.y
        _pic.x = Math.max(Style.dp(8), Math.min(p.x + Style.dp(40), _pic.parent.width - _pic.implicitWidth - Style.dp(8)))
        _pic.y = room >= _pic.implicitHeight + Style.dp(8) ? p.y : Math.max(Style.dp(8), p.y - row.height - _pic.implicitHeight)
        _pic.open()
    }
    Timer {
        id: _hoverOpen
        interval: 600
        onTriggered: _tree._showHover()
    }
    Timer {
        id: _hoverClose
        interval: 300
        onTriggered: { if (!_pic.hovered) _pic.close() }
    }
    BindingHoverPicture {
        id: _pic
        editActionId: _tree.actionPrefix + ".row.editInFlow"
        onHoveredChanged: { if (hovered) _hoverClose.stop(); else _hoverClose.restart() }
        onEditRequested: {
            var key = _tree._hoverKey
            _tree.closeHover()
            _tree.openRequested(key)
        }
    }

    // Bumped when rows move or the list is rebuilt, so firstPickedKey follows.
    property int _rowsRev: 0
    Connections {
        target: _tree.layout
        ignoreUnknownSignals: true
        function onRowsMoved() { _tree._rowsRev++ }
        function onRowsInserted() { _tree._rowsRev++ }
        function onRowsRemoved() { _tree._rowsRev++ }
        function onModelReset() { _tree._rowsRev++ }
        function onLayoutChanged() { _tree._rowsRev++ }
    }

    // The picked input that comes first in the list (16 S137: Enter and
    // Ctrl+E open the first of several); "" when none is picked or listed.
    readonly property string firstPickedKey: _firstPicked(picked, _rowsRev)
    function _firstPicked(keys, rev) {
        var best = -1
        var found = ""
        var list = keys || []
        for (var i = 0; i < list.length; i++) {
            var at = _rowOf(list[i])
            if (at >= 0 && (best < 0 || at < best)) {
                best = at
                found = list[i]
            }
        }
        return found
    }

    // Rows by what the user sees (13 S124, the action list): the rows whose
    // shown name, your name, system name or key is `name` (without case),
    // read from the model's roles (UserRole + 1 + the ControlLayout ROLES
    // order: rowKind 0, key 1, title 2, parentKey 4, groupKey 5, groupName 6,
    // systemName 7, userName 8). kinds: the row kinds wanted ("parent",
    // "group", "feedback", ...), or empty for all. A row is { key, title,
    // userName, systemName, groupKey, groupName, rowKind, parentKey }.
    function _roleOf(i, role) {
        return layout.data(layout.index(i, 0), 257 + role)
    }

    function _rowsOfKinds(kinds) {
        var out = []
        if (!layout)
            return out
        for (var i = 0; i < _list.count; ++i) {
            var kind = String(_roleOf(i, 0))
            if (kinds && kinds.length && kinds.indexOf(kind) < 0)
                continue
            out.push({
                key: String(_roleOf(i, 1)), title: String(_roleOf(i, 2)),
                parentKey: String(_roleOf(i, 4)), groupKey: String(_roleOf(i, 5)),
                groupName: String(_roleOf(i, 6)),
                systemName: String(_roleOf(i, 7)), userName: String(_roleOf(i, 8)),
                rowKind: kind
            })
        }
        return out
    }
    function _rowKey(r) { return r.key }
    function _rowNames(r) { return [r.title, r.userName, r.systemName] }

    function rowsNamed(name, kinds) {
        return RowLookup.all(_rowsOfKinds(kinds), name, _rowKey, _rowNames)
    }

    // The one row called `name` (13 S124, the shared lookup in row_lookup.js);
    // throws "not_found: ..." or "bad_args: ..." (no such row; several rows, listed).
    function rowNamed(name, kinds) {
        return RowLookup.find(_rowsOfKinds(kinds), name, _rowKey, _rowNames)
    }

    // The shown names of the rows of these kinds (an action's `choices`).
    function rowTitles(kinds) {
        var out = []
        if (!layout)
            return out
        for (var i = 0; i < _list.count; ++i) {
            if (!kinds || !kinds.length || kinds.indexOf(String(_roleOf(i, 0))) >= 0)
                out.push(String(_roleOf(i, 2)))
        }
        return out
    }

    // The bindings column (05 S142): a parent row's name is as wide as the
    // widest parent name listed, less the caret it shows, so every row's
    // "Bindings" starts at the same x. The probes measure in the rows' own
    // fonts.
    Label { id: _nameProbe; visible: false; font.bold: _tree.parentBold; font.pixelSize: Style.dp(_tree.parentFont) }
    FontMetrics { id: _nameMetrics; font: _nameProbe.font }
    Label { id: _caretOpen; visible: false; text: "▾"; font.pixelSize: Style.dp(_tree.caretSize) }
    Label { id: _caretShut; visible: false; text: "▸"; font.pixelSize: Style.dp(_tree.caretSize) }
    readonly property real _caretW: Math.ceil(Math.max(_caretOpen.implicitWidth, _caretShut.implicitWidth))
    readonly property real _nameColumn: {
        var titles = (layout && layout.parentTitles) ? layout.parentTitles : []
        var widest = 0
        for (var i = 0; i < titles.length; i++)
            widest = Math.max(widest, Math.ceil(_nameMetrics.advanceWidth(titles[i])))
        // + the caret's space (the row line's spacing after it).
        return widest + Style.dp(2) + _caretW + Style.dp(6)
    }
    function _bindingFont(mono) {
        return mono ? Style.monoFont : _nameProbe.font.family
    }

    // A row's small paths (the paths role: RowPaths, as JSON text or an
    // object); none for a list without the role.
    function routesOf(m) {
        var p = m.paths
        if (p === undefined || p === null || p === "")
            return { paths: [], more: 0, all: [] }
        return typeof p === "string" ? JSON.parse(p) : p
    }

    function _br(text) {
        return bindingsBrackets ? "[" + text + "]" : text
    }
    function _count(n, one, many) {
        return n + " " + (n === 1 ? one : many)
    }
    function _piece(text, warn) {
        return { text: text, warn: !!warn }
    }
    function _modes(modes) {
        return (modes.length === 1 ? "also in mode " : "also in modes ") + modes.join(", ")
    }
    readonly property var _typeWords: ({
        button: ["button", "buttons"], axis: ["axis", "axes"], hat: ["hat", "hats"],
        key: ["key", "keys"]
    })

    // The group line's details (contract order). Lists with nothing in them
    // show nothing; Hide empty leaves out the 0 counts, never the type.
    function groupPieces(m) {
        var out = []
        var hide = groupHideEmpty
        var counts = m.groupCounts || []
        for (var i = 0; i < counts.length; i++) {
            var c = counts[i]
            var words = _typeWords[c.type] || [c.type, c.type]
            var bits = []
            if (groupControlsByType)
                bits.push(_count(c.controls, words[0], words[1]))
            if (groupBindingsByType && !(hide && c.bindings === 0))
                bits.push(_br(_count(c.bindings, "binding", "bindings")))
            if (bits.length > 0)
                out.push(_piece(bits.join(" ")))
        }
        var none = m.groupNoBindings || 0
        if (groupNoBindings && !(hide && none === 0))
            out.push(_piece(_br(none + " with no bindings")))
        var lost = m.groupOutputNotFound || 0
        if (groupOutputNotFound && !(hide && lost === 0))
            out.push(_piece(_br(_count(lost, "binding output not found", "binding outputs not found")), lost > 0))
        var outputs = m.groupOutputDevices || []
        if (groupOutputDevices && outputs.length > 0)
            out.push(_piece(_br("outputs: " + outputs.join(", "))))
        var acts = m.groupActionTypes || []
        if (groupActionTypes && acts.length > 0)
            out.push(_piece(_br(acts.map(function(a) { return a.count + " " + a.name }).join(", "))))
        var named = m.groupCustomNames || 0
        if (groupCustomNames && !(hide && named === 0))
            out.push(_piece(_br(_count(named, "custom name", "custom names"))))
        var modes = m.groupOtherModes || []
        if (groupOtherModes && modes.length > 0)
            out.push(_piece(_br(_modes(modes))))
        return out
    }

    // A bindable row's details (contract order).
    function rowPieces(m, userName, systemName) {
        var out = []
        var acts = m.actionTypes || []
        if (rowActionTypes && acts.length > 0)
            out.push(_piece(_br(acts.join(", "))))
        if (rowOutputNotFound && m.outputNotFound)
            out.push(_piece(_br("binding output not found"), true))
        var modes = m.otherModes || []
        if (rowOtherModes && modes.length > 0)
            out.push(_piece(_br(_modes(modes))))
        if (rowSystemName && (!!m.customName || userName.length > 0) && systemName.length > 0)
            out.push(_piece(_br("system name: " + systemName)))
        if (rowHasCondition && m.hasCondition)
            out.push(_piece(_br("has a condition")))
        if (rowNoBindings && (m.bindingCount || 0) === 0)
            out.push(_piece(_br("no bindings")))
        return out
    }

    // A details line: pieces with " · " between, wrapped onto more lines or
    // kept to one cut with "…" and every piece on hover.
    component DetailLine: Item {
        id: _dl
        property var pieces: []
        property bool wrap: false
        property string pieceName: ""
        property string fontFamily: ""
        property int fontSize: 12
        property color textColor: Style.fg
        readonly property bool overflow: !wrap && _flow.implicitWidth > width + 1
        clip: true
        implicitWidth: Math.ceil(_metrics.advanceWidth) + Style.dp(2) * pieces.length
        implicitHeight: _flow.implicitHeight
        TextMetrics {
            id: _metrics
            font.family: _dl.fontFamily
            font.pixelSize: _dl.fontSize
            text: _dl.pieces.map(function(p) { return p.text }).join(" · ")
        }
        Item {
            clip: true
            width: _dl.overflow ? Math.max(0, _dl.width - _dots.implicitWidth - Style.dp(4)) : _dl.width
            height: _dl.height
            Flow {
                id: _flow
                width: _dl.wrap ? _dl.width : 100000
                Repeater {
                    model: _dl.pieces
                    delegate: Row {
                        id: _bit
                        required property var modelData
                        required property int index
                        Text {
                            visible: _bit.index > 0
                            text: " · "
                            color: _dl.textColor
                            font.family: _dl.fontFamily
                            font.pixelSize: _dl.fontSize
                        }
                        Text {
                            objectName: _dl.pieceName
                            text: _bit.modelData.text
                            color: _bit.modelData.warn ? Style.warn : _dl.textColor
                            font.family: _dl.fontFamily
                            font.pixelSize: _dl.fontSize
                        }
                    }
                }
            }
        }
        Text {
            id: _dots
            objectName: _dl.objectName + "More"
            visible: _dl.overflow
            text: "…"
            color: _dl.textColor
            font.family: _dl.fontFamily
            font.pixelSize: _dl.fontSize
            anchors.right: parent.right
            anchors.top: parent.top
        }
        PointerTip {
            objectName: _dl.objectName + "Tip"
            text: _dl.pieces.map(function(p) { return p.text }).join("\n")
            show: _dl.overflow
        }
    }

    function _hasList(kind, childCount, extraWriters) {
        if (kind === "group")
            return childCount > 0
        if (kind !== "parent" || !showChildren)
            return false
        if (childCount > 0)
            return true
        return showSummary && extraWriters > 0
    }

    function _rowVisible(kind, groupKey, parentKey) {
        if (kind === "group" && !showGroups)
            return false
        if (kind !== "group" && showGroups && (collapsed || {})[groupKey])
            return false
        if (kind === "writer" && !showSummary)
            return false
        if (kind === "writer")
            return showChildren && !!(opened || {})[parentKey]
        // Feedback rows sit under an input (opened with it) or in a group
        // of their own (shown while the group is unfolded).
        if (kind === "feedback")
            return parentKey === groupKey || (showChildren && !!(opened || {})[parentKey])
        return true
    }

    function _rowOf(key) {
        if (!layout || !key)
            return -1
        for (var i = 0; i < _list.count; ++i) {
            if (layout.keyAt(i) === key)
                return i
        }
        return -1
    }

    // Jump to an input (the pressed one): unfold its group and its parent,
    // scroll it into view and flash it. False when the key isn't listed.
    // Selecting it is the page's choice (select()).
    function showKey(key) {
        var row = _rowOf(key)
        if (row < 0)
            return false
        _list.positionViewAtIndex(row, ListView.Contain)
        var item = _list.itemAtIndex(row)
        if (item && collapsed[item.groupKey])
            toggleGroup(item.groupKey)
        if (item && item.rowKind !== "group" && item.rowKind !== "parent" && item.parentKey && !opened[item.parentKey])
            toggleOpen(item.parentKey)
        highlightKey = key
        _flashKey = key
        _flashTimer.restart()
        // Once more on the next pass, after the folds open. The page may be
        // rebuilt before then (a Loader unloads it): the queued call belongs
        // to this tree and does nothing once the tree is gone.
        var tree = _tree
        Qt.callLater(function() {
            if (!tree || !tree._alive)
                return
            var again = tree._rowOf(key)
            if (again >= 0)
                _list.positionViewAtIndex(again, ListView.Contain)
        })
        return true
    }

    Timer {
        id: _flashTimer
        interval: 600
        onTriggered: _tree._flashKey = ""
    }

    // Moves run after the mouse and drop handlers finish: the move rebuilds the
    // rows, and a handler still running in a destroyed row loses its names.
    function moveLater(kind, from, to, where) {
        if (!from || !to)
            return
        var model = layout
        Qt.callLater(function() {
            if (kind === "row")
                model.moveRow(from, to)
            else
                model.moveParent(from, to, where)
        })
    }

    function padEdge(shape, size, side) {
        return shape === "box" ? size : side
    }

    function padPx(shape, size, side) {
        return Style.dp(padEdge(shape, size, side))
    }

    // How far a row's box starts from the list's left edge.
    function rowIndent(kind) {
        if (kind === "group")
            return 0
        var under = showGroups ? parentIndent : 0
        if (kind === "parent")
            return Style.dp(under)
        return Style.dp(under + childIndent)
    }

    // The row box's left edge and width in a row "total" wide.
    function boxWidth(kind, total) {
        var room = Math.max(0, total - rowIndent(kind))
        if (kind === "group")
            return room
        var pct = kind === "parent" ? parentWidthPct : childWidthPct
        return Math.round(room * Math.max(1, Math.min(100, pct)) / 100)
    }

    function boxX(kind, total) {
        var room = Math.max(0, total - rowIndent(kind))
        var align = kind === "group" ? "left" : (kind === "parent" ? parentAlign : childAlign)
        var spare = room - boxWidth(kind, total)
        if (align === "center")
            return rowIndent(kind) + Math.round(spare / 2)
        if (align === "right")
            return rowIndent(kind) + spare
        return rowIndent(kind)
    }

    // Text inset inside the row's box. Action text lines up with its parent's text.
    function rowLeft(kind) {
        if (kind === "group")
            return padPx(groupPadShape, groupPad, groupPadLeft)
        var parentLeft = padPx(parentPadShape, parentPad, parentPadLeft)
        if (kind === "parent")
            return parentLeft
        return parentLeft + padPx(childPadShape, childPad, childPadLeft)
    }

    function rowRight(kind) {
        if (kind === "group")
            return padPx(groupPadShape, groupPad, groupPadRight)
        if (kind === "parent")
            return padPx(parentPadShape, parentPad, parentPadRight)
        return padPx(childPadShape, childPad, childPadRight)
    }

    function rowTop(kind) {
        if (kind === "group")
            return padPx(groupPadShape, groupPad, groupPadTop)
        if (kind === "parent")
            return padPx(parentPadShape, parentPad, parentPadTop)
        return padPx(childPadShape, childPad, childPadTop)
    }

    function rowBottom(kind) {
        if (kind === "group")
            return padPx(groupPadShape, groupPad, groupPadBottom)
        if (kind === "parent")
            return padPx(parentPadShape, parentPad, parentPadBottom)
        return padPx(childPadShape, childPad, childPadBottom)
    }

    ListView {
        id: _list
        anchors.fill: parent
        anchors.leftMargin: _tree.padPx(_tree.listPadShape, _tree.listPad, _tree.listPadLeft)
        anchors.rightMargin: _tree.padPx(_tree.listPadShape, _tree.listPad, _tree.listPadRight)
        anchors.topMargin: _tree.padPx(_tree.listPadShape, _tree.listPad, _tree.listPadTop)
        anchors.bottomMargin: _tree.padPx(_tree.listPadShape, _tree.listPad, _tree.listPadBottom)
        clip: true
        spacing: 0
        model: _tree.layout
        boundsBehavior: Flickable.StopAtBounds
        interactive: _tree.ownScroll
        ScrollBar.vertical: ScrollBar {
            objectName: _tree.namePrefix + "ScrollBar"
            visible: _tree.ownScroll
            policy: _tree.ownScroll ? ScrollBar.AlwaysOn : ScrollBar.AlwaysOff
        }

        MouseArea {
            property string noAction: "Right-click only opens the page menu, whose rows are actions."
            z: -1
            anchors.fill: parent
            acceptedButtons: Qt.RightButton
            enabled: !_tree.readOnly
            onClicked: (mouse) => _tree.pageMenu(_list, mouse.x, mouse.y)
        }

        // Nothing listed: say why, and how to start (01 S143).
        EmptyState {
            objectName: _tree.namePrefix + "Empty"
            anchors.centerIn: parent
            width: Math.min(parent.width - Style.dp(32), Style.dp(360))
            visible: _list.count === 0
            text: _tree.filtering ? "No inputs match your Find filters." : _tree.emptyText
            actionText: _tree.filtering ? "Clear Filters" : ""
            onAction: _tree.clearFilters()
        }

        delegate: Rectangle {
            id: _row
            required property var model
            required property int index
            required property string rowKind
            required property string key
            required property string title
            required property string subtitle
            required property string parentKey
            required property string groupKey
            required property string groupName
            required property string systemName
            required property string userName
            required property int childCount
            readonly property int extraWriters: model.extraWriters || 0
            // A group the page keeps in place: no drag, nothing dropped into it.
            readonly property bool fixedGroup: !!model.fixedGroup
            // Group details come from the group roles; a model without them
            // (other pages) keeps its plain subtitle line.
            readonly property bool groupDetailed: rowKind === "group" && (model.groupCounts || []).length > 0
            readonly property var groupPieces: groupDetailed ? _tree.groupPieces(model) : []
            readonly property var rowPieces: rowKind === "parent" ? _tree.rowPieces(model, userName, systemName) : []
            // Live value of a parent row (only with liveDecoration).
            readonly property bool liveOn: _tree.liveDecoration && _tree.liveState !== null
                                           && rowKind === "parent" && (model.liveIndex === undefined ? -1 : model.liveIndex) >= 0
            readonly property int liveStamp: liveOn ? _tree.liveState.stamp : -1
            readonly property string liveKind: (liveOn && liveStamp >= 0) ? _tree.liveState.kindAt(model.liveIndex) : ""
            readonly property real liveValue: (liveOn && liveStamp >= 0) ? _tree.liveState.valueAt(model.liveIndex) : 0
            readonly property bool ledOn: _tree.liveLeds && (liveKind === "button" || liveKind === "hat") && liveValue > 0.5

            readonly property bool shown: _tree._rowVisible(rowKind, groupKey, parentKey)
            width: _list.width - Style.dp(16)
            readonly property int rowGap: rowKind === "group" ? 0 : Style.dp(_tree.groupInside)
            // Space between groups sits above each group row after the first.
            readonly property int groupTop: (rowKind === "group" && index > 0) ? Style.dp(_tree.groupSpacing) : 0
            readonly property int boxX: _tree.boxX(rowKind, width)
            readonly property int boxW: _tree.boxWidth(rowKind, width)
            readonly property int rowMin: Style.dp(rowKind === "group" ? 40 : (rowKind === "parent" ? _tree.parentHeight : _tree.childHeight))
            readonly property int rowPadY: _tree.rowTop(rowKind) + _tree.rowBottom(rowKind)
            readonly property int rowNeed: _line.implicitHeight + rowPadY
            readonly property int rowBody: Math.max(rowMin, rowNeed)
            height: shown ? implicitHeight : 0
            visible: shown
            clip: true
            implicitHeight: shown ? (groupTop + rowBody + rowGap + Style.dp(_tree.rowSpacing)) : 0
            color: "transparent"
            border.width: 0

            Rectangle {
                x: _row.boxX
                y: _row.groupTop
                width: _row.boxW
                height: _row.rowBody
                color: {
                    var chosen = (_tree.picked || []).indexOf(key) >= 0 || _tree._feedbackKey === key
                    if (_row.ledOn)
                        return Qt.rgba(_tree.colorLive.r, _tree.colorLive.g, _tree.colorLive.b, chosen ? 0.55 : 0.28)
                    return chosen ? _tree.colorSelected : (rowKind === "group" ? _tree.colorGroup : (rowKind === "parent" ? _tree.colorParent : _tree.colorChild))
                }
                border.color: _tree._flashKey === key ? _tree.colorLive : (((_tree.picked || []).indexOf(key) >= 0 || _tree._feedbackKey === key) ? _tree.colorSelectBorder : _tree.colorBorder)
                border.width: Style.dp(_tree._flashKey === key ? 2 : 1)
                radius: Style.dp(rowKind === "group" ? _tree.groupRadius : (rowKind === "parent" ? _tree.parentRadius : _tree.childRadius))

                // An axis's live bar along the bottom of its row.
                Rectangle {
                    visible: _tree.liveBars && _row.liveKind === "axis"
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    anchors.bottomMargin: Style.dp(1)
                    height: Style.dp(5)
                    color: _tree.colorBorder
                    Rectangle {
                        width: Math.max(0, Math.min(parent.width, parent.width * ((_row.liveValue + 1.0) * 0.5)))
                        height: parent.height
                        color: _tree.colorLive
                    }
                }
            }

            RowLayout {
                id: _line
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.leftMargin: _row.boxX + _tree.rowLeft(rowKind)
                anchors.rightMargin: _row.width - _row.boxX - _row.boxW + _tree.rowRight(rowKind)
                anchors.topMargin: _row.groupTop + _tree.rowTop(rowKind)
                height: Math.max(implicitHeight, _row.rowMin - _row.rowPadY)
                spacing: Style.dp(6)

                Label {
                    id: _caret
                    objectName: "rowCaret"
                    visible: _tree._hasList(rowKind, childCount, _row.extraWriters)
                    text: (rowKind === "group" ? (_tree.collapsed || {})[groupKey] : !(_tree.opened || {})[key]) ? "▸" : "▾"
                    color: _tree.colorCaret
                    font.pixelSize: Style.dp(_tree.caretSize)
                    Layout.alignment: Qt.AlignVCenter
                    // Parent rows: one width for both carets (the bindings column).
                    Layout.preferredWidth: visible ? (rowKind === "parent" ? _tree._caretW : implicitWidth) : 0
                    MouseArea {
                        property string actionId: _tree.actionPrefix + (rowKind === "group" ? ".group.toggle" : ".row.toggle")
                        anchors.fill: parent
                        onClicked: {
                            if (rowKind === "group")
                                _tree.toggleGroup(groupKey)
                            else
                                _tree.toggleOpen(key)
                        }
                    }
                }
                Rectangle {
                    objectName: "rowGrip"
                    visible: (rowKind === "parent" || rowKind === "group") && !_row.fixedGroup && !_tree.readOnly
                    implicitWidth: visible ? Style.dp(_tree.gripWidth) : 0
                    implicitHeight: visible ? Style.dp(_tree.gripHeight) : 0
                    Layout.preferredWidth: visible ? Style.dp(_tree.gripWidth) : 0
                    Layout.preferredHeight: visible ? Style.dp(_tree.gripHeight) : 0
                    Layout.alignment: Qt.AlignVCenter
                    radius: Style.dp(_tree.gripRadius)
                    color: _tree.colorGrip
                    opacity: _tree.layoutOn ? 1 : 0.4
                    MouseArea {
                        id: _grip
                        property string actionId: _tree.actionPrefix + (rowKind === "parent" ? ".row.move" : ".group.move")
                        anchors.fill: parent
                        anchors.margins: -Style.dp(6)
                        enabled: !_tree.locked && !_tree.readOnly && _tree.layoutOn
                        cursorShape: rowKind === "parent" ? Qt.OpenHandCursor : Qt.SizeAllCursor
                        preventStealing: true
                        onPressed: (mouse) => {
                            if (rowKind !== "parent") {
                                _tree._dragFrom = key
                                return
                            }
                            // The ghost is held where the row was pressed.
                            var inRow = mapToItem(_row, mouse.x, mouse.y)
                            _payload.Drag.hotSpot.x = inRow.x
                            _payload.Drag.hotSpot.y = inRow.y
                            _payload.pressAt = mapToItem(_tree.dragLayer, mouse.x, mouse.y)
                            _row.grabToImage(function(result) {
                                _payload.ghost = result.url
                            }, Qt.size(_row.width, _row.height))
                        }
                        // In-app drag: it starts while the button is held, never
                        // after release, so it cannot swallow the next click.
                        onPositionChanged: (mouse) => {
                            if (rowKind !== "parent")
                                return
                            var pos = mapToItem(_tree.dragLayer, mouse.x, mouse.y)
                            if (!_payload.Drag.active
                                    && Math.abs(pos.x - _payload.pressAt.x) + Math.abs(pos.y - _payload.pressAt.y) < Style.dp(4))
                                return
                            _payload.x = pos.x - _payload.Drag.hotSpot.x
                            _payload.y = pos.y - _payload.Drag.hotSpot.y
                            _payload.Drag.active = true
                        }
                        onReleased: (mouse) => {
                            if (rowKind === "parent") {
                                if (_payload.Drag.active)
                                    _payload.Drag.drop()
                                return
                            }
                            var pos = mapToItem(_list.contentItem, mouse.x, mouse.y)
                            var hit = _list.indexAt(pos.x, pos.y)
                            var from = _tree._dragFrom
                            _tree._dragFrom = ""
                            if (hit >= 0)
                                _tree.moveLater("row", from, _tree.layout.keyAt(hit), "")
                        }
                        onCanceled: {
                            if (_payload.Drag.active)
                                _payload.Drag.cancel()
                            _tree._dragFrom = ""
                        }
                    }
                    DisabledReason { objectName: "rowGripReason"; target: _grip
                                     reason: _tree.locked || _tree.readOnly ? "" : _tree.layoutOffReason }
                }
                Item {
                    visible: rowKind === "parent"
                    Layout.preferredWidth: visible ? Style.dp(16) : 0
                    Layout.preferredHeight: Style.dp(16)
                    Layout.alignment: Qt.AlignVCenter

                    Rectangle {
                        visible: key.indexOf(":button:") >= 0
                        anchors.centerIn: parent
                        width: Style.dp(14)
                        height: Style.dp(14)
                        radius: Style.dp(7)
                        color: "transparent"
                        border.color: _tree.colorText
                        border.width: Style.dp(2)
                        Rectangle {
                            anchors.centerIn: parent
                            width: Style.dp(6)
                            height: Style.dp(6)
                            radius: Style.dp(3)
                            color: _tree.colorText
                        }
                    }
                    Item {
                        visible: key.indexOf(":axis:") >= 0
                        anchors.fill: parent
                        Rectangle {
                            anchors.centerIn: parent
                            width: Style.dp(2)
                            height: Style.dp(14)
                            color: _tree.colorText
                        }
                        Rectangle {
                            anchors.centerIn: parent
                            width: Style.dp(8)
                            height: Style.dp(6)
                            radius: Style.dp(2)
                            color: _tree.colorText
                        }
                    }
                    Item {
                        visible: key.indexOf(":hat:") >= 0
                        anchors.fill: parent
                        Rectangle { width: Style.dp(4); height: Style.dp(4); radius: Style.dp(1); color: _tree.colorText; anchors.horizontalCenter: parent.horizontalCenter; anchors.top: parent.top }
                        Rectangle { width: Style.dp(4); height: Style.dp(4); radius: Style.dp(1); color: _tree.colorText; anchors.horizontalCenter: parent.horizontalCenter; anchors.bottom: parent.bottom }
                        Rectangle { width: Style.dp(4); height: Style.dp(4); radius: Style.dp(1); color: _tree.colorText; anchors.verticalCenter: parent.verticalCenter; anchors.left: parent.left }
                        Rectangle { width: Style.dp(4); height: Style.dp(4); radius: Style.dp(1); color: _tree.colorText; anchors.verticalCenter: parent.verticalCenter; anchors.right: parent.right }
                    }
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.alignment: Qt.AlignVCenter
                    spacing: Style.dp(2)
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Style.dp(8)
                        Label {
                            objectName: "rowName"
                            text: title
                            color: _tree.colorText
                            font.bold: rowKind === "feedback" ? false : _tree.parentBold
                            font.pixelSize: Style.dp(rowKind === "group" ? _tree.groupFont : (rowKind === "parent" ? _tree.parentFont : _tree.childFont))
                            elide: Text.ElideRight
                            // With bindings: the name column, less the caret
                            // this row shows (05 S142).
                            Layout.fillWidth: !_bindings.visible && !_rowDetails.visible
                            Layout.preferredWidth: (_bindings.visible || _rowDetails.visible)
                                ? Math.max(0, _tree._nameColumn
                                    - (_caret.visible ? _caret.width + _line.spacing : 0))
                                : -1
                            HoverHandler { id: _nameHover }
                            ToolTip {
                                visible: _nameHover.hovered && rowKind === "parent" && userName.length > 0
                                text: systemName
                                x: _nameHover.point.position.x - width / 2
                                y: _nameHover.point.position.y - height - Style.dp(8)
                            }
                        }
                        // What is bound here in the shown mode (05 S142, 16 S116-
                        // S119): "Bindings", "[n]", then one small path per
                        // binding, each on its own line, the first three and
                        // "+N more bindings"; a binding of one plain output
                        // is its chip.
                        RowLayout {
                            id: _bindings
                            readonly property int count: _row.model.bindingCount || 0
                            readonly property var routes: _tree.routesOf(_row.model)
                            visible: _tree.showBindings && rowKind === "parent" && count > 0
                            Layout.fillWidth: true
                            Layout.alignment: Qt.AlignVCenter
                            spacing: Style.dp(6)
                            Label {
                                objectName: "bindingsWord"
                                text: "Bindings"
                                color: _tree.bindingsWordColor
                                font.pixelSize: Style.dp(_tree.bindingsWordSize)
                                Layout.alignment: Qt.AlignVCenter
                            }
                            Label {
                                objectName: "bindingsCount"
                                text: _tree.bindingsBrackets ? "[" + _bindings.count + "]" : String(_bindings.count)
                                color: _tree.bindingsNumberColor
                                font.family: _tree._bindingFont(_tree.bindingsNumberMono)
                                font.pixelSize: Style.dp(_tree.bindingsNumberSize)
                                Layout.alignment: Qt.AlignVCenter
                            }
                            ColumnLayout {
                                id: _strip
                                objectName: "bindingsStrip"
                                spacing: Style.dp(2)
                                Layout.fillWidth: true
                                Layout.alignment: Qt.AlignVCenter
                                Repeater {
                                    model: _bindings.visible ? _bindings.routes.paths : []
                                    delegate: BindingPathLine {
                                        required property var modelData
                                        objectName: "bindingPath"
                                        path: modelData
                                        mono: _tree.bindingTargetMono
                                        fontSize: _tree.bindingTargetSize
                                        textColor: _tree.bindingTargetTextColor
                                        bgColor: _tree.bindingTargetBgColor
                                        borderColor: _tree.bindingTargetBorderColor
                                        borderWidth: _tree.bindingTargetBorderWidth
                                        rounded: _tree.bindingTargetRounded
                                        radius: _tree.bindingTargetRadius
                                        gap: _tree.bindingTargetSpacing
                                        mutedColor: _tree.bindingsWordColor
                                        Layout.fillWidth: true
                                        Layout.minimumWidth: 0
                                        Layout.preferredWidth: implicitWidth
                                    }
                                }
                                Label {
                                    objectName: "bindingsMore"
                                    visible: _bindings.visible && (_bindings.routes.more || 0) > 0
                                    text: "+" + (_bindings.routes.more || 0) + " more bindings"
                                    color: _tree.bindingsWordColor
                                    font.pixelSize: Style.dp(_tree.bindingTargetSize)
                                }
                            }
                        }
                        // Row details, after the bindings (05, batch L).
                        DetailLine {
                            id: _rowDetails
                            objectName: "rowDetails"
                            pieceName: "rowDetail"
                            pieces: _row.rowPieces
                            wrap: _tree.rowWrapDetails
                            fontFamily: _tree._bindingFont(_tree.bindingsNumberMono)
                            fontSize: Style.dp(_tree.bindingsNumberSize)
                            textColor: _tree.bindingsNumberColor
                            visible: pieces.length > 0
                            Layout.fillWidth: true
                            Layout.minimumWidth: 0
                            Layout.preferredWidth: implicitWidth
                            Layout.alignment: Qt.AlignVCenter
                        }
                    }
                    // Group details: the group line (05, batch L).
                    DetailLine {
                        id: _groupDetails
                        objectName: "groupDetails"
                        pieceName: "groupDetail"
                        pieces: _row.groupPieces
                        wrap: _tree.groupWrapDetails
                        fontFamily: _tree._bindingFont(_tree.bindingsNumberMono)
                        fontSize: Style.dp(_tree.bindingsNumberSize)
                        textColor: _tree.bindingsNumberColor
                        visible: pieces.length > 0
                        Layout.fillWidth: true
                        Layout.minimumWidth: 0
                        Layout.bottomMargin: visible ? Style.dp(4) : 0
                    }
                    // The line under a name: a group's or a feedback row's subtitle.
                    Label {
                        id: _wire
                        visible: _tree.showSummary && subtitle.length > 0 && rowKind !== "writer" && !_row.groupDetailed
                        text: subtitle
                        color: _tree.colorMuted
                        font.pixelSize: Style.dp(_tree.summaryFont)
                        elide: Text.ElideRight
                        Layout.fillWidth: true
                        Layout.bottomMargin: visible ? Style.dp(4) : 0
                    }
                }
                Loader {
                    // Presses on these widgets stay with them.
                    property bool ownsPress: true
                    property var rowModel: _row.model
                    property bool locked: _tree.locked
                    active: _tree.rowExtras !== null
                    sourceComponent: _tree.rowExtras
                    visible: !!item && item.wanted === true
                    Layout.alignment: Qt.AlignVCenter
                }
            }

            DropArea {
                id: _drop
                anchors.fill: parent
                anchors.topMargin: _row.groupTop
                anchors.bottomMargin: _row.rowGap
                z: 4
                enabled: !_tree.locked && !_tree.readOnly && _tree.layoutOn && (rowKind === "parent" || rowKind === "group") && !_row.fixedGroup
                keys: [_tree.dragMime]
                property bool placeBefore: true
                onPositionChanged: (drag) => {
                    var source = drag.source && drag.source.dragKey ? drag.source.dragKey : ""
                    if (!source || source === key || source.indexOf("parent:") !== 0) {
                        _insertLine.visible = false
                        return
                    }
                    if (rowKind === "group") {
                        placeBefore = false
                        _insertLine.y = Math.max(0, height - 2)
                    } else {
                        placeBefore = drag.y < height / 2
                        _insertLine.y = placeBefore ? 0 : Math.max(0, height - 2)
                    }
                    _insertLine.visible = true
                }
                onExited: _insertLine.visible = false
                onDropped: (drop) => {
                    _insertLine.visible = false
                    var source = drop.source && drop.source.dragKey ? drop.source.dragKey : ""
                    if (!source || source === key)
                        return
                    drop.accept(Qt.MoveAction)
                    _tree.moveLater("parent", source, key,
                                    rowKind === "group" ? "into" : (placeBefore ? "before" : "after"))
                }
                Rectangle {
                    id: _insertLine
                    visible: false
                    z: 6
                    anchors.left: parent.left
                    anchors.right: parent.right
                    height: Style.dp(2)
                    color: Style.info
                }
            }

            RowLibraryDrop { row: _row; tree: _tree }

            // The hover picture (16 S121): the pointer resting on an input row.
            HoverHandler {
                enabled: rowKind === "parent" && !_tree.readOnly
                onHoveredChanged: _tree.rowHovered(key, hovered)
            }

            Item {
                id: _payload
                parent: _tree.dragLayer
                z: 100
                width: Style.dp(1)
                height: Style.dp(1)
                property string dragKey: key
                property url ghost
                property point pressAt
                Drag.dragType: Drag.Internal
                Drag.keys: [_tree.dragMime]
                Drag.supportedActions: Qt.MoveAction
                Drag.proposedAction: Qt.MoveAction
                Image {
                    visible: _payload.Drag.active
                    source: _payload.ghost
                    width: _row.width
                    height: _row.height
                    opacity: 0.85
                }
            }

            MouseArea {
                property string actionId: _tree.actionPrefix + (rowKind === "parent" ? ".select"
                    : (rowKind === "feedback" ? ".select" : ".group.toggle"))
                z: 1
                anchors.fill: parent
                anchors.topMargin: _row.groupTop
                anchors.bottomMargin: _row.rowGap
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                propagateComposedEvents: true
                onPressed: (mouse) => {
                    // A press closes the hover picture, and gives the list the keys (Enter).
                    _tree.closeHover()
                    _tree.forceActiveFocus()
                    // Leave presses on the caret, the grip and the row's own widgets to them.
                    if (mouse.button !== Qt.LeftButton)
                        return
                    if (_overOwnWidget(mouse))
                        mouse.accepted = false
                }
                // The caret, the grip or a row widget under the pointer.
                function _overOwnWidget(mouse) {
                    var at = mapToItem(_line, mouse.x, mouse.y)
                    var hit = _line.childAt(at.x, at.y)
                    return !!hit && (hit === _caret || hit === _grip.parent || hit.ownsPress)
                }
                onClicked: (mouse) => {
                    if (_tree.readOnly) {
                        // View only: a click selects the input (an output
                        // line selects its input); nothing opens. A right-click
                        // on an input asks for its menu (Find uses…).
                        if (mouse.button === Qt.RightButton) {
                            if (rowKind === "parent") {
                                _tree.select(key, false)
                                _tree.parentMenu(key, title, userName, groupName, _row, mouse.x, mouse.y)
                            }
                            return
                        }
                        if (mouse.button !== Qt.LeftButton)
                            return
                        if (rowKind === "parent")
                            _tree.select(key, mouse.modifiers & Qt.ShiftModifier)
                        else if (rowKind === "writer" && parentKey.length > 0)
                            _tree.select(parentKey, mouse.modifiers & Qt.ShiftModifier)
                        else if (rowKind === "group")
                            _tree.toggleGroup(groupKey)
                        return
                    }
                    if (mouse.button === Qt.RightButton) {
                        if (rowKind === "parent") {
                            if (_tree.picked.indexOf(key) < 0)
                                _tree.select(key, false)
                            _tree.parentMenu(key, title, userName, groupName, _row, mouse.x, mouse.y)
                        } else if (rowKind === "group" && groupName.length > 0) {
                            _tree.groupMenu(groupName, _row, mouse.x, mouse.y)
                        } else if (rowKind === "feedback") {
                            _tree.feedbackMenu(key, title, !!_row.model.enabled, _row, mouse.x, mouse.y)
                        } else {
                            _tree.pageMenu(_row, mouse.x, mouse.y)
                        }
                        return
                    }
                    // A click only selects (16 S125); a group heading folds.
                    if (rowKind === "parent")
                        _tree.select(key, mouse.modifiers & Qt.ShiftModifier)
                    else if (rowKind === "feedback")
                        _tree.pickFeedback(key, title)
                    else if (rowKind === "group")
                        _tree.toggleGroup(groupKey)
                }
                // A double-click on an input opens the Binding Flow Editor; on
                // a feedback row its editor. A group heading folds again (the
                // second click of a double-click gives no click of its own, so
                // the pair toggles twice, as today; 16 S136). Over the caret,
                // the grip or a row widget it does nothing here.
                onDoubleClicked: (mouse) => {
                    if (mouse.button !== Qt.LeftButton || _overOwnWidget(mouse))
                        return
                    if (rowKind === "group")
                        _tree.toggleGroup(groupKey)
                    else if (_tree.readOnly)
                        return
                    else if (rowKind === "parent")
                        _tree.openRequested(key)
                    else if (rowKind === "feedback")
                        _tree.feedbackClicked(key, title)
                }
            }
        }
    }

    Component.onCompleted: {
        picked = []
        opened = {}
        collapsed = {}
    }
}
