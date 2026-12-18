// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts

import Gremlin.Backend
import Gremlin.Device
import Gremlin.Menus
import Gremlin.Style
import Gremlin.UI

import "control_menu.js" as ControlMenu

ColumnLayout {
    id: _root

    property string deviceGuid: ""
    property string deviceName: ""
    property string title: ""
    property string pairLabel: ""
    property bool destEmpty: false
    // The Rust models (Gremlin.Backend); they live as long as this card.
    // Above the stamps that read them.
    readonly property ModulePairAxisModel _axes: ModulePairAxisModel {}
    readonly property ModulePairButtonModel _buttons: ModulePairButtonModel {}
    readonly property PairLiveThrottle _live: PairLiveThrottle {}

    property int axisStamp: _live && _live.axisStamp !== undefined ? _live.axisStamp : (_live ? _live.stamp : 0)
    property int buttonStamp: _live && _live.buttonStamp !== undefined ? _live.buttonStamp : (_live ? _live.stamp : 0)
    property bool pairActive: backend && backend.gremlinActive
    // A press shorter than a redraw still lights its chip this long (ms).
    readonly property int minimumVisibleMs: 100

    spacing: Style.dp(4)

    // 66: the two name columns of the axis rows fit the longest name on this card (never
    // narrower than before), so the bars start after the names, in line on every row.
    property int _namesTick: 0
    function _columnWidth(least, field) {
        var width = least
        var seen = _namesTick
        for (var i = 0; i < _axisRows.count; ++i) {
            var row = _axisRows.itemAt(i)
            if (row)
                width = Math.max(width, row[field])
        }
        return width
    }
    readonly property real inputNameWidth: _columnWidth(Style.dp(28), "inputNameImplicit")
    readonly property real outputNameWidth: _columnWidth(Style.dp(88), "outputNameImplicit")

    Binding { target: _axes; property: "guid"; value: _root.deviceGuid }
    Binding { target: _axes; property: "deviceName"; value: _root.deviceName }
    Binding { target: _buttons; property: "guid"; value: _root.deviceGuid }
    Binding { target: _buttons; property: "deviceName"; value: _root.deviceName }
    Binding { target: _live; property: "guid"; value: _root.deviceGuid }

    // A chip's right-click menu: Find uses… (D-01-SEARCH-INDEX), Search on
    // what sends to its vJoy button: 'vjoy:"<device> button <n>"'.
    property string _menuQuery: ""
    property string _menuTitle: ""

    function chipQuery(vjoyId, vjoyInput) {
        return "vjoy:" + ControlMenu.quoted(vjoyId + " button " + vjoyInput)
    }

    function openChipMenu(chip, vjoyId, vjoyInput, vjoyLabel, x, y) {
        _menuQuery = chipQuery(vjoyId, vjoyInput)
        _menuTitle = vjoyLabel
        _chipMenu.openAt(chip, x, y)
    }

    ContextMenu {
        id: _chipMenu
        build: function() {
            return ControlMenu.findUsesMenu("vjoy-viewer-chip", _root._menuTitle, _root._menuQuery)
        }
    }

    function hwAxis(id) {
        if (!_live)
            return 0
        return axisStamp >= 0 ? _live.axisValue(id) : 0
    }
    function vjAxis(g, id) {
        if (!_live)
            return 0
        return axisStamp >= 0 ? _live.vjoyAxisValue(g, id) : 0
    }
    function hwButton(id) {
        if (!_live)
            return 0
        return buttonStamp >= 0 ? _live.buttonValue(id) : 0
    }
    function vjButton(g, id) {
        if (!_live)
            return 0
        return buttonStamp >= 0 ? _live.vjoyButtonValue(g, id) : 0
    }

    Rectangle {
        Layout.fillWidth: true
        implicitHeight: _inner.implicitHeight + Style.dp(16)
        color: pairActive ? Style.okFillDeep : Style.background
        border.color: pairActive ? Style.ok : Style.accent
        border.width: pairActive ? Style.dp(2) : Style.dp(1)
        radius: Style.dp(6)
        clip: true

        ColumnLayout {
            id: _inner
            width: parent.width - Style.dp(16)
            x: Style.dp(8)
            y: Style.dp(8)
            spacing: Style.dp(6)

            RowLayout {
                Layout.fillWidth: true

                JGText {
                    text: title
                    font.pixelSize: Style.dp(16)
                }

                Rectangle {
                    visible: pairActive
                    width: Style.dp(8)
                    height: Style.dp(8)
                    radius: Style.dp(4)
                    color: Style.ok
                }

                JGText {
                    visible: pairActive
                    text: "Running"
                    color: Style.ok
                    font.pixelSize: Style.dp(13)
                }

                Item { Layout.fillWidth: true }

                JGText {
                    visible: pairLabel.length > 0
                    text: "\u2192  " + pairLabel
                    color: pairActive ? Style.okText : Style.accent
                }

                Switch {
                    id: _temporal
                    text: "Axes over time"
                }
            }

            JGText {
                visible: destEmpty
                text: "This output module has no claimed controls. Open Output Module Setup to fill in the right half."
                color: Style.fgMuted
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
                font.pixelSize: Style.dp(13)
            }

            Item {
                Layout.fillWidth: true
                Layout.preferredHeight: _temporal.checked ? Style.dp(200) : 0
                visible: _temporal.checked
                clip: true

                Loader {
                    anchors.fill: parent
                    active: _temporal.checked
                    source: Qt.resolvedUrl("AxesStateSeries.qml")
                    onLoaded: {
                        if (item) {
                            item.deviceGuid = _root.deviceGuid
                            item.title = ""
                        }
                    }
                }
            }

            JGText {
                text: "Mapped axes"
                opacity: 0.7
                font.pixelSize: Style.dp(13)
            }

            JGText {
                visible: _axes.count === 0
                text: destEmpty ? "This output claims no axes." : "No axes send to this output."
                opacity: 0.45
                font.pixelSize: Style.dp(13)
            }

            Repeater {
                id: _axisRows
                model: _axes
                onItemAdded: _root._namesTick++
                onItemRemoved: _root._namesTick++

                delegate: RowLayout {
                    readonly property real inputNameImplicit: _inputName.implicitWidth
                    readonly property real outputNameImplicit: _outputName.implicitWidth
                    required property int identifier
                    required property string label
                    required property string vjoyLabel
                    required property string vjoyGuid
                    required property int vjoyInput
                    required property bool destClaimed
                    Layout.fillWidth: true
                    spacing: Style.dp(8)

                    Label {
                        id: _inputName
                        text: label
                        color: Style.foreground
                        Layout.preferredWidth: _root.inputNameWidth
                        font.pixelSize: Style.dp(13)
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: Style.dp(4)
                        radius: Style.dp(2)
                        color: Style.lowColor

                        Rectangle {
                            height: parent.height
                            radius: Style.dp(2)
                            width: parent.width * Math.min(1.0, Math.max(0.0, (hwAxis(identifier) + 1.0) * 0.5))
                            color: Style.ok
                        }
                    }

                    Label {
                        id: _outputName
                        text: vjoyLabel.length ? vjoyLabel : "—"
                        color: destClaimed ? Style.accent : Style.fgDisabled
                        Layout.preferredWidth: _root.outputNameWidth
                        font.pixelSize: Style.dp(12)
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: Style.dp(4)
                        radius: Style.dp(2)
                        color: Style.lowColor

                        Rectangle {
                            visible: destClaimed
                            height: parent.height
                            radius: Style.dp(2)
                            width: parent.width * Math.min(1.0, Math.max(0.0, (vjAxis(vjoyGuid, vjoyInput) + 1.0) * 0.5))
                            color: Style.live
                        }
                    }
                }
            }

            JGText {
                text: "Mapped buttons"
                opacity: 0.7
                font.pixelSize: Style.dp(13)
            }

            JGText {
                visible: _buttons.count === 0
                text: destEmpty ? "This output claims no buttons." : "No buttons send to this output."
                opacity: 0.45
                font.pixelSize: Style.dp(13)
            }

            Rectangle {
                Layout.fillWidth: true
                visible: _buttons.count > 0
                implicitHeight: _btnFlow.implicitHeight + Style.dp(16)
                color: "transparent"
                border.color: Style.medColor
                border.width: Style.dp(1)
                radius: Style.dp(6)

                Flow {
                    id: _btnFlow
                    width: parent.width - Style.dp(16)
                    x: Style.dp(8)
                    y: Style.dp(8)
                    spacing: Style.dp(10)

                    Repeater {
                        model: _buttons

                        delegate: Rectangle {
                            required property int identifier
                            required property string label
                            required property string vjoyLabel
                            required property string vjoyGuid
                            required property int vjoyId
                            required property int vjoyInput
                            required property bool destClaimed

                            property bool hwOn: hwButton(identifier) > 0.5
                            property bool vjOn: destClaimed && vjButton(vjoyGuid, vjoyInput) > 0.5
                            // On, or pressed within the last minimumVisibleMs.
                            readonly property bool hwShown: _hwHold.shown
                            readonly property bool vjShown: _vjHold.shown

                            HeldLight { id: _hwHold; on: hwOn; minimumMs: _root.minimumVisibleMs }
                            HeldLight { id: _vjHold; on: vjOn; minimumMs: _root.minimumVisibleMs }
                            // Each half fits its text (a short "1 | 30" chip
                            // keeps its size); a long name is cut with "…".
                            readonly property real hwHalf: Math.max(Style.dp(20),
                                Math.min(Style.dp(120), _hwText.implicitWidth + Style.dp(6)))
                            readonly property real vjHalf: Math.max(Style.dp(19),
                                Math.min(Style.dp(120), _vjText.implicitWidth + Style.dp(6)))

                            objectName: "vjoyViewerChip"
                            width: hwHalf + Style.dp(1) + vjHalf
                            height: Style.dp(18)
                            radius: Style.dp(3)
                            color: Style.background
                            border.color: (hwShown || vjShown) ? Style.ok : Style.medColor
                            border.width: Style.dp(1)
                            clip: true

                            MouseArea {
                                id: _chipArea
                                objectName: "vjoyViewerChipMenu"
                                z: 2
                                anchors.fill: parent
                                acceptedButtons: Qt.RightButton
                                onClicked: (mouse) => _root.openChipMenu(_chipArea, vjoyId, vjoyInput,
                                                                         vjoyLabel, mouse.x, mouse.y)
                            }

                            Row {
                                anchors.fill: parent

                                Rectangle {
                                    width: hwHalf
                                    height: parent.height
                                    color: hwShown ? Style.ok : "transparent"

                                    Label {
                                        id: _hwText
                                        objectName: "chipLeftText"
                                        anchors.centerIn: parent
                                        width: Math.min(implicitWidth, parent.width - Style.dp(4))
                                        elide: Text.ElideRight
                                        text: label
                                        color: hwShown ? Style.okFillDeep : Style.foreground
                                        font.pixelSize: Style.dp(11)
                                    }

                                    HoverHandler { id: _hwHover }
                                    PointerTip {
                                        text: "Input " + label
                                        show: true
                                    }
                                }

                                Rectangle {
                                    width: Style.dp(1)
                                    height: parent.height
                                    color: Style.medColor
                                }

                                Rectangle {
                                    width: vjHalf
                                    height: parent.height
                                    color: vjShown ? Style.live : "transparent"

                                    Label {
                                        id: _vjText
                                        objectName: "chipRightText"
                                        anchors.centerIn: parent
                                        width: Math.min(implicitWidth, parent.width - Style.dp(4))
                                        elide: Text.ElideRight
                                        text: destClaimed ? String(vjoyInput) : "—"
                                        color: vjShown ? Style.onLive : (destClaimed ? Style.foreground : Style.fgDisabled)
                                        font.pixelSize: Style.dp(11)
                                    }

                                    HoverHandler { id: _vjHover }
                                    PointerTip {
                                        text: destClaimed ? vjoyLabel : "Output not claimed"
                                        show: true
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
