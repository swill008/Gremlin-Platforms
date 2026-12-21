// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Style
import Gremlin.UI

// One pane of the Home page: a scrolling flow of device cards (piles), with the
// empty-space selection box. Its owner is StatusPage, which passes itself as `page`.
Item {
    required property var page
    id: _pane
    property string title: ""
    property string direction: ""
    property int dragLocks: 0
    property bool paneActive: {
        var mode = page.model ? page.model.splitMode : "none"
        if (!_pane.direction.length)
            return mode === "none"
        return mode !== "none"
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: Style.dp(6)

        Label {
            visible: _pane.title.length
            text: _pane.title
            color: Style.fg
            font.pixelSize: Style.dp(20)
            font.bold: true
            font.capitalization: Font.AllUppercase
        }

        Flickable {
            id: _flick
            objectName: _pane.objectName + "Scroll"
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            contentWidth: width
            contentHeight: _flow.implicitHeight
            boundsBehavior: Flickable.StopAtBounds
            interactive: _pane.dragLocks === 0
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

            // Empty space: a left-drag draws the selection box
            // (D-03-HOME-BAND) and never scrolls the page (the wheel and
            // the scroll bar still do); a click clears the selection.
            MouseArea {
                id: _empty
                objectName: "homeEmptyArea"
                property string noAction: "Draws a selection box by dragging; a click only clears the selection."
                z: -1
                width: _flick.width
                height: Math.max(_flick.height, _flow.implicitHeight)
                acceptedButtons: Qt.LeftButton | Qt.RightButton
                // Keeps the drag from the Flickable.
                preventStealing: true
                property real x0: 0
                property real y0: 0
                property real x1: 0
                property real y1: 0
                // The pointer in the visible area, for the edge scroll.
                property real viewY: 0
                property bool shift: false
                readonly property bool banding: page.bandSlug === _pane.objectName
                onPressed: function(mouse) {
                    if (page.dragSlug.length) {
                        mouse.accepted = false
                        return
                    }
                    var p = mapToItem(page, mouse.x, mouse.y)
                    if (page.cardUnder(p.x, p.y)) {
                        mouse.accepted = false
                        return
                    }
                    if (mouse.button === Qt.RightButton) {
                        page.popupEmptyMenu(p.x, p.y)
                        return
                    }
                    shift = !!(mouse.modifiers & Qt.ShiftModifier)
                    if (!shift)
                        page.deselectAll()
                    else
                        page.forceActiveFocus()
                    x0 = x1 = mouse.x
                    y0 = y1 = mouse.y
                    viewY = mouse.y - _flick.contentY
                }
                onPositionChanged: function(mouse) {
                    if (!pressed || !(pressedButtons & Qt.LeftButton))
                        return
                    x1 = mouse.x
                    y1 = mouse.y
                    viewY = mouse.y - _flick.contentY
                    if (!banding && Math.hypot(x1 - x0, y1 - y0) < Style.dp(4))
                        return
                    if (!banding) {
                        page.bandBase = shift ? page.selectedSlugs.slice() : []
                        page.bandSlug = _pane.objectName
                    }
                    page.bandSelect(page.cardsInBox(_empty, x0, y0, x1, y1))
                }
                onReleased: endBand()
                onCanceled: endBand()
                function endBand() {
                    if (banding)
                        page.bandSlug = ""
                    page.bandBase = []
                }

                // The page scrolls while the box is held at the top or
                // bottom edge.
                Timer {
                    objectName: "homeBandScroll"
                    interval: 30
                    repeat: true
                    running: _empty.banding
                    onTriggered: {
                        var edge = Style.dp(24)
                        var step = 0
                        if (_empty.viewY < edge)
                            step = -Style.dp(12)
                        else if (_empty.viewY > _flick.height - edge)
                            step = Style.dp(12)
                        if (!step)
                            return
                        var maxY = Math.max(0, _flick.contentHeight - _flick.height)
                        var to = Math.max(0, Math.min(maxY, _flick.contentY + step))
                        if (to === _flick.contentY)
                            return
                        _empty.y1 += to - _flick.contentY
                        _flick.contentY = to
                        page.bandSelect(page.cardsInBox(_empty, _empty.x0, _empty.y0,
                                                          _empty.x1, _empty.y1))
                    }
                }
            }

            // The selection box, as the Device Mapping Editor's.
            Rectangle {
                objectName: _pane.objectName + "Band"
                visible: _empty.banding
                z: 1000
                x: Math.min(_empty.x0, _empty.x1)
                y: Math.min(_empty.y0, _empty.y1)
                width: Math.abs(_empty.x1 - _empty.x0)
                height: Math.abs(_empty.y1 - _empty.y0)
                color: Qt.rgba(Style.warn.r, Style.warn.g, Style.warn.b, 0.2)
                border.color: Style.warn
                border.width: Style.dp(1)
            }

            Flow {
                id: _flow
                width: _flick.width
                spacing: (page.model && page.model.compactView) ? Style.dp(8) : Style.dp(16)

                Repeater {
                    id: _piles
                    model: {
                        page.pileRev
                        if (!_pane.paneActive)
                            return []
                        return page.model ? page.model.pileLeaders(_pane.direction) : []
                    }

                    delegate: Item {
                        id: _pile
                        property var members: page.model ? page.model.pileMembers(modelData) : [modelData]
                        property int extra: Math.max(0, members.length - 1) * Style.dp(14)
                        property bool dragging: false
                        // The free width for this pile's front card: a card is
                        // never wider than the window shows (03 S83).
                        property real fitW: _flow.width - extra
                        property int cardW: {
                            page.pileRev
                            var compact = page.model && page.model.compactView
                            var want = Style.dp(compact ? 240 : 280)
                            if (!compact) {
                                var saved = page.model ? page.model.cardWidth(modelData) : 0
                                if (saved >= 220)
                                    want = Style.dp(saved)
                            }
                            if (fitW < Style.dp(40))
                                return want
                            return Math.min(want, Math.max(Style.dp(220), fitW))
                        }
                        property int cardH: {
                            page.pileRev
                            if (page.model && page.model.compactView)
                                return 0
                            var saved = page.model ? page.model.cardHeight(modelData) : 0
                            return saved >= 140 ? Style.dp(saved) : 0
                        }
                        // The front card's own height, kept up to date by the card
                        // (its photo loads after the slot is made). Reading the card
                        // through itemAt() would not update the slot when it grows,
                        // and the next row would overlap it.
                        property real leadH: 0

                        width: cardW + extra
                        height: {
                            var compact = page.model && page.model.compactView
                            var need = leadH > 0 ? Math.round(leadH) : Style.dp(compact ? 120 : 260)
                            return Math.max(cardH >= Style.dp(140) ? cardH : 0, need) + extra
                        }
                        z: dragging ? 10000 : 0
                        clip: false

                        function freezeSlot() {
                            dragging = true
                            _pane.dragLocks += 1
                        }

                        function thawSlot() {
                            if (!dragging)
                                return
                            dragging = false
                            _pane.dragLocks = Math.max(0, _pane.dragLocks - 1)
                        }

                        Repeater {
                            id: _memberCards
                            model: _pile.members
                            delegate: StatusCard {
                                id: _card
                                x: index * 14
                                y: index * 14
                                stackIndex: index
                                stacked: _pile.members.length > 1
                                compactView: !!(page.model && page.model.compactView)
                                canUndo: !!(page.model && page.model.canUndo)
                                canRedo: !!(page.model && page.model.canRedo)
                                width: _card.resizing ? _card.liveW : _pile.cardW
                                height: _card.resizing ? _card.liveH : Math.max(_pile.cardH > 0 ? _pile.cardH : 0, implicitHeight)
                                stretchPhoto: _pile.cardH >= Style.dp(140)
                                fitWidth: _pile.fitW
                                dropStacking: false
                                // Dimmed in its place while its picture is dragged.
                                opacity: (page.dragSlug === slug && page.dragGhost.length) ? 0.4 : 1
                                onLiftingChanged: {
                                    if (lifting)
                                        _pile.freezeSlot()
                                    else
                                        _pile.thawSlot()
                                }
                                // Resizing holds the page still, like a move does.
                                onResizingChanged: {
                                    if (resizing)
                                        _pile.freezeSlot()
                                    else
                                        _pile.thawSlot()
                                }
                                onImplicitHeightChanged: {
                                    if (index === 0)
                                        _pile.leadH = implicitHeight
                                }
                                Component.onCompleted: {
                                    page.fillCard(_card, modelData)
                                    page.bindCard(_card)
                                    if (index === 0)
                                        _pile.leadH = implicitHeight
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
