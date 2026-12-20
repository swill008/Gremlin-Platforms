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
    // Runs one of the vJoy Viewer window's declared actions: (id, args) => ... (set by
    // DialogInputViewer, which owns the declarations, 13 S119).
    property var runAction: function(id, args) {}
    // "Axes over time" for the window's viewer.axesOverTime action.
    readonly property bool temporalOn: _temporal.checked
    function setTemporal(on) { _temporal.checked = on }
    property bool destEmpty: false
    // The Rust models (Gremlin.Backend); they live as long as this card.
    // Above the stamps that read them.
    readonly property ModulePairAxisModel _axes: ModulePairAxisModel {}
    readonly property ModulePairButtonModel _buttons: ModulePairButtonModel {}
    readonly property PairLiveThrottle _live: PairLiveThrottle {}
    // The one mode object every window shares (04 S102): the header's badge and the rows
    // follow its mode (03 S154).
    readonly property ModeNotice _notice: ModeNotice {}

    property int axisStamp: _live && _live.axisStamp !== undefined ? _live.axisStamp : (_live ? _live.stamp : 0)
    property int buttonStamp: _live && _live.buttonStamp !== undefined ? _live.buttonStamp : (_live ? _live.stamp : 0)
    property int hatStamp: _live && _live.hatStamp !== undefined ? _live.hatStamp : (_live ? _live.stamp : 0)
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

    // A hat's direction as a 3 x 3 grid of dots (03 S156). `code` is the backend's
    // direction code (0 centre; 5 "off centre, direction not known"); a quick tap still shows
    // for `holdMs`.
    component HatDots: Grid {
        id: _dots
        property real code: 0
        property color onColor: Style.ok
        property int holdMs: 100
        property real _last: 0
        onCodeChanged: if (code !== 0) _last = code
        HeldLight { id: _hatHold; on: _dots.code !== 0; minimumMs: _dots.holdMs }
        readonly property real shownCode: code !== 0 ? code : (_hatHold.shown ? _last : 0)
        columns: 3
        spacing: Style.dp(4)
        Repeater {
            model: 9
            delegate: Rectangle {
                required property int index
                // The top row is up (y = 1).
                readonly property int cell: 1 + (2 - Math.floor(index / 3)) * 3 + (index % 3)
                width: Style.dp(7)
                height: Style.dp(7)
                radius: Style.dp(3.5)
                color: _dots.shownCode === cell ? _dots.onColor : Style.medColor
            }
        }
    }

    // The axis model holds the Mapped axes rows and the Mapped hats rows (section "axis" /
    // "hat", 03 S156); how many of each there are.
    function _sectionCount(rows, section) {
        var count = 0
        var seen = _namesTick
        for (var i = 0; i < rows.count; ++i) {
            var row = rows.itemAt(i)
            if (row && row.section === section)
                count++
        }
        return count
    }
    readonly property int axisRowCount: _sectionCount(_axisRows, "axis")
    readonly property int hatRowCount: _sectionCount(_hatRows, "hat")

    // The rows follow the active mode (03 S154): read them again when it changes.
    Connections {
        target: _root._notice
        function onModeNameChanged() { _root._reloadRows() }
        function onRunningChanged() { _root._reloadRows() }
    }
    function _reloadRows() {
        _axes._reload()
        _buttons._reload()
    }

    Binding { target: _axes; property: "guid"; value: _root.deviceGuid }
    Binding { target: _axes; property: "deviceName"; value: _root.deviceName }
    Binding { target: _buttons; property: "guid"; value: _root.deviceGuid }
    Binding { target: _buttons; property: "deviceName"; value: _root.deviceName }
    Binding { target: _live; property: "guid"; value: _root.deviceGuid }

    // A chip's right-click menu: Find uses… (D-01-SEARCH-INDEX), Search on
    // what sends to its vJoy button: 'vjoy:"<device> button <n>"'.
    property string _menuQuery: ""
    property int _menuVjoy: 0
    property int _menuInput: 0
    property string _menuTitle: ""

    function chipQuery(vjoyId, vjoyInput) {
        return "vjoy:" + ControlMenu.quoted(vjoyId + " button " + vjoyInput)
    }

    function openChipMenu(chip, vjoyId, vjoyInput, vjoyLabel, x, y) {
        _menuQuery = chipQuery(vjoyId, vjoyInput)
        _menuVjoy = Number(vjoyId)
        _menuInput = Number(vjoyInput)
        _menuTitle = vjoyLabel
        _chipMenu.openAt(chip, x, y)
    }

    ContextMenu {
        id: _chipMenu
        build: function() {
            return ControlMenu.findUsesMenu("vjoy-viewer-chip", _root._menuTitle, _root._menuQuery,
                                            { owner: "", id: "viewer.findUses", run: _root.runAction,
                                              args: { vjoy: _root._menuVjoy, button: _root._menuInput } })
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
    // A hat's direction as the backend codes it: 0 centre, else 1 + (y + 1) * 3 + (x + 1).
    function hwHat(id) {
        if (!_live)
            return 0
        return hatStamp >= 0 ? _live.hatDirection(id) : 0
    }
    function vjHat(g, id) {
        if (!_live)
            return 0
        return hatStamp >= 0 ? _live.vjoyHatDirection(g, id) : 0
    }
    // The live value a row's left half reads, by the input's own kind (03 S157): an axis
    // row that a button makes is full while the button is pressed.
    function inputLevel(inType, id) {
        if (inType === 2)
            return (hwAxis(id) + 1.0) * 0.5
        if (inType === 4)
            return hwHat(id) !== 0 ? 1.0 : 0.0
        return hwButton(id) > 0.5 ? 1.0 : 0.0
    }
    // Whether a row's vJoy output is on, by the output's kind (03 S157): a button sent to an
    // axis reads that axis, an axis sent to a button reads that button; a Change Mode is on
    // while its button is pressed (S155).
    function outputOn(outKind, g, outInput, inType, id) {
        if (outKind === "button")
            return vjButton(g, outInput) > 0.5
        if (outKind === "axis")
            return vjAxis(g, outInput) > 0.5
        if (outKind === "hat")
            return vjHat(g, outInput) !== 0
        if (outKind === "mode")
            return inputLevel(inType, id) > 0.5
        return false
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

                ModeBadge {
                    objectName: "vjoyViewerModeBadge"
                    notice: _root._notice
                    fontSize: Style.dp(13)
                    Layout.leftMargin: Style.dp(16)
                }

                Item { Layout.fillWidth: true }

                JGText {
                    visible: pairLabel.length > 0
                    text: "\u2192  " + pairLabel
                    color: pairActive ? Style.okText : Style.accent
                }

                Switch {
                    id: _temporal
                    actionId: "viewer.axesOverTime"
                    text: "Axes over time"
                    onToggled: _root.runAction("viewer.axesOverTime", {row: title, checked: checked})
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
                visible: _root.axisRowCount === 0
                text: destEmpty ? "This output claims no axes." : "No axes send to this output."
                opacity: 0.45
                font.pixelSize: Style.dp(13)
            }

            // Every vJoy axis an input sends to has a full row (03 S157): the stick's axes,
            // then a button or hat sent to an axis ("B7 → vJoy 3 S2"). A row that sends
            // nothing in the active mode stays, dimmed "— in <mode>" (S154).
            Repeater {
                id: _axisRows
                model: _axes
                onItemAdded: _root._namesTick++
                onItemRemoved: _root._namesTick++

                delegate: RowLayout {
                    readonly property real inputNameImplicit: visible ? _inputName.implicitWidth : 0
                    readonly property real outputNameImplicit: visible ? _outputName.implicitWidth : 0
                    required property int identifier
                    required property string label
                    required property string vjoyLabel
                    required property string vjoyGuid
                    required property int vjoyInput
                    required property bool destClaimed
                    required property string section
                    required property int inType
                    required property string outKind
                    required property bool dimmed
                    objectName: "vjoyViewerAxisRow"
                    visible: section === "axis"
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
                            width: parent.width * Math.min(1.0, Math.max(0.0, inputLevel(inType, identifier)))
                            color: Style.ok
                        }
                    }

                    Label {
                        id: _outputName
                        objectName: "vjoyViewerAxisOutput"
                        text: vjoyLabel.length ? vjoyLabel : "\u2014"
                        color: dimmed ? Style.fgDisabled : (destClaimed ? Style.accent : Style.fgDisabled)
                        Layout.preferredWidth: _root.outputNameWidth
                        font.pixelSize: Style.dp(12)
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: Style.dp(4)
                        radius: Style.dp(2)
                        color: Style.lowColor

                        // An axis output: its bar. A row whose output is a button reads
                        // that button (S157): the whole bar lights while it is on.
                        Rectangle {
                            visible: destClaimed && !dimmed
                            height: parent.height
                            radius: Style.dp(2)
                            width: parent.width * (outKind === "axis"
                                ? Math.min(1.0, Math.max(0.0, (vjAxis(vjoyGuid, vjoyInput) + 1.0) * 0.5))
                                : (outputOn(outKind, vjoyGuid, vjoyInput, inType, identifier) ? 1.0 : 0.0))
                            color: Style.live
                        }
                    }
                }
            }

            JGText {
                visible: _root.hatRowCount > 0
                text: "Mapped hats"
                opacity: 0.7
                font.pixelSize: Style.dp(13)
            }

            // The hats row (03 S156): each hat's own direction and its vJoy hat's, as a
            // 3 x 3 grid of dots; it follows the active mode like the other rows.
            Repeater {
                id: _hatRows
                model: _axes
                onItemAdded: _root._namesTick++
                onItemRemoved: _root._namesTick++

                delegate: RowLayout {
                    required property int identifier
                    required property string label
                    required property string vjoyLabel
                    required property string vjoyGuid
                    required property int vjoyInput
                    required property bool destClaimed
                    required property string section
                    required property int inType
                    required property string outKind
                    required property bool dimmed
                    objectName: "vjoyViewerHatRow"
                    visible: section === "hat"
                    Layout.fillWidth: true
                    spacing: Style.dp(8)

                    Label {
                        text: label
                        color: Style.foreground
                        Layout.preferredWidth: _root.inputNameWidth
                        font.pixelSize: Style.dp(13)
                    }

                    HatDots {
                        objectName: "vjoyViewerHatInput"
                        code: hwHat(identifier)
                        onColor: Style.ok
                        holdMs: _root.minimumVisibleMs
                    }

                    Item { Layout.fillWidth: true }

                    Label {
                        objectName: "vjoyViewerHatOutput"
                        text: vjoyLabel.length ? vjoyLabel : "\u2014"
                        color: dimmed ? Style.fgDisabled : (destClaimed ? Style.accent : Style.fgDisabled)
                        Layout.preferredWidth: _root.outputNameWidth
                        font.pixelSize: Style.dp(12)
                    }

                    HatDots {
                        // A hat output shows its direction; another kind lights the
                        // middle dot while it is on.
                        code: dimmed || !destClaimed ? 0
                              : (outKind === "hat" ? vjHat(vjoyGuid, vjoyInput)
                                 : (outputOn(outKind, vjoyGuid, vjoyInput, inType, identifier) ? 5 : 0))
                        onColor: Style.live
                        holdMs: _root.minimumVisibleMs
                    }

                    Item { Layout.fillWidth: true }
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
                            required property int inType
                            required property string outKind
                            required property string partner
                            required property bool otherVjoy
                            required property bool dimmed

                            property bool hwOn: hwButton(identifier) > 0.5
                            // The output by its own kind (03 S157); a Change Mode is lit while
                            // its button is pressed (S155); a dimmed chip never is (S154).
                            property bool vjOn: !dimmed && (outKind === "mode" || destClaimed)
                                                && outputOn(outKind, vjoyGuid, vjoyInput, inType, identifier)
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
                                // Opens the chip's Find uses menu (ControlMenu's rows); no action of its own.
                                property string noAction: "Opens the chip's right-click menu, whose rows ControlMenu declares."
                                objectName: "vjoyViewerChipMenu"
                                z: 2
                                anchors.fill: parent
                                acceptedButtons: Qt.RightButton
                                // Find uses… searches what sends to a vJoy button.
                                enabled: outKind === "button"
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
                                        // "30", "S2", "v2 30" (another vJoy, S157), "Extra" or
                                        // "Previous" (a Change Mode, S155); "—" when dimmed.
                                        text: dimmed ? "\u2014"
                                              : (outKind === "mode" || destClaimed ? partner : "\u2014")
                                        color: vjShown ? Style.onLive
                                               : (!dimmed && (outKind === "mode" || destClaimed)
                                                  ? Style.foreground : Style.fgDisabled)
                                        font.pixelSize: otherVjoy ? Style.dp(10) : Style.dp(11)
                                    }

                                    HoverHandler { id: _vjHover }
                                    PointerTip {
                                        text: dimmed ? vjoyLabel
                                              : (outKind === "mode" ? "Change Mode: " + partner
                                                 : (destClaimed ? vjoyLabel : "Output not claimed"))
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
