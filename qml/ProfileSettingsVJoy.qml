// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

import Gremlin.Backend
import Gremlin.Base
import Gremlin.Profile
import Gremlin.Style
import Gremlin.UI
import QtQuick.Window
import Gremlin.Menus

// Options › vJoy (04 S62, S96-S98): each vJoy as output or input, and the
// initial axis values used when the profile runs. Options scrolls it.
ColumnLayout {
    id: _root


    // Declared actions (13 S119-S125), added under the hosting window's owner
    // (a window that shows this page gives its owner token as actionOwner).
    readonly property string _own: Window.window && Window.window.actionOwner
        ? Window.window.actionOwner + "/profileSettingsVJoy" : ""
    readonly property var _runs: ({
        "profileSettings.vjoy.input": function(a) {
            for (var i = 0; i < _modeRepeater.count; i++) {
                var row = _modeRepeater.itemAt(i)
                if (row && String(row.vidText) === String(a.row)) {
                    row.setInput(!!a.on)
                    return
                }
            }
        }
    })
    // A click runs its declared action; with no hosting owner, its own code.
    function _act(id, args) {
        if (_own !== "")
            Commands.runOwn(_own, id, args || {})
        else
            _runs[id](args || {})
    }
    Component.onCompleted: {
        if (_own !== "")
            Commands.defineActions(_own, [
                { id: "profileSettings.vjoy.input", text: "Use a vJoy as input",
                  args: [{ name: "row", type: "string", required: true,
                           about: "The vJoy's number, e.g. 1.", choices: function() { return _root._vjoyNames() } },
                         { name: "on", type: "bool", required: true,
                           about: "True to read the vJoy as an input device; false for an output." }],
                  enabled: function() { return !_root._locked },
                  reason: function() { return Style.stopToEdit },
                  run: _runs["profileSettings.vjoy.input"] }
            ])
    }
    Component.onDestruction: {
        if (_own !== "")
            Commands.removeOwner(_own)
    }

    function _vjoyNames() {
        var out = []
        for (var i = 0; i < _modeRepeater.count; i++) {
            var row = _modeRepeater.itemAt(i)
            if (row)
                out.push(String(row.vidText))
        }
        return out
    }

    // Saved in the profile, so not edited while it runs (04 S49).
    readonly property bool _locked: !!(backend && backend.gremlinActive)

    // Options' search: only the rows it matches show.
    property string filterText: ""
    readonly property bool searching: filterText.trim() !== ""
    readonly property int searchFound: _modesFound + _valuesFound

    // The matching rows; counted again when rows come or go.
    readonly property int _modesFound: {
        _modeRepeater.revision
        var n = 0
        for (var i = 0; i < _modeRepeater.count; i++) {
            var row = _modeRepeater.itemAt(i)
            if (row && row.found)
                n++
        }
        return n
    }
    readonly property int _valuesFound: {
        _initialRepeater.revision
        var n = 0
        for (var i = 0; i < _initialRepeater.count; i++) {
            var card = _initialRepeater.itemAt(i)
            if (card)
                n += card.axesFound
        }
        return n
    }

    readonly property SearchRule _rule: SearchRule {}
    function matches(text) {
        return _rule.finds(filterText, String(text))
    }

    spacing: 0

    ColumnLayout {
        Layout.fillWidth: true
        spacing: Style.dp(4)

        GroupLabel {
            text: "vJoy Behavior"
            visible: !_root.searching || _root._modesFound > 0
        }
        Card {
            visible: !_root.searching || _root._modesFound > 0
            Repeater {
                id: _modeRepeater
                readonly property VJoyInputOrOutputModel _vjoyModes:
                    ModelFactory.create("VJoyInputOrOutputModel", _modeRepeater)
                model: _vjoyModes

                // Goes up as rows come or go.
                property int revision: 0
                onItemAdded: revision++
                onItemRemoved: revision++

                // The first row that shows (no divider above it).
                readonly property int firstFound: {
                    revision
                    for (var i = 0; i < count; i++) {
                        var row = itemAt(i)
                        if (row && row.found)
                            return i
                    }
                    return -1
                }

                delegate: OptionEntryCard {
                    readonly property bool found: _root.matches(
                        "vJoy Behavior " + title + " Output Input " + _modesNote.text)
                    visible: found
                    Layout.fillWidth: true
                    divider: index > _modeRepeater.firstFound
                    title: `vJoy ${vid}`
                    readonly property string vidText: String(vid)
                    function setInput(on) { isInput = on }

                    RowLayout {
                        spacing: Style.dp(8)

                        Label {
                            text: "Output"
                            color: Style.fgSoft
                            font.pixelSize: Style.dp(14)
                        }
                        Switch {
                            id: _inputSwitch
                            objectName: `vjoyIsInput:${vid}`
                            actionId: "profileSettings.vjoy.input"
                            enabled: !_root._locked
                            text: "Input"

                            checked: isInput
                            onToggled: () => _root._act("profileSettings.vjoy.input", { row: String(vid), on: checked })
                        }
                        DisabledReason { target: _inputSwitch; reason: Style.stopToEdit }
                    }
                }
            }
        }
        Label {
            id: _modesNote
            visible: !_root.searching || _root._modesFound > 0
            Layout.fillWidth: true
            Layout.topMargin: Style.dp(2)
            text: "Output: used by 'Map to vJoy'. Input: read like any other "
                + "joystick, useful when several vJoy devices are used by "
                + "different programs."
            color: Style.fgMuted
            font.pixelSize: Style.dp(12)
            wrapMode: Text.WordWrap
        }

        GroupLabel {
            id: _valuesLabel
            text: "vJoy Initial Values (used when the profile runs)"
            visible: !_root.searching || _root._valuesFound > 0
        }
        Repeater {
            id: _initialRepeater
            readonly property OutputVJoyListModel _outputVJoys:
                ModelFactory.create("OutputVJoyListModel", _initialRepeater)
            model: _outputVJoys

            property int revision: 0
            onItemAdded: revision++
            onItemRemoved: revision++

            delegate: Card {
                id: _card
                readonly property int axesFound: {
                    _axes.revision
                    var n = 0
                    for (var i = 0; i < _axes.count; i++) {
                        var axis = _axes.itemAt(i)
                        if (axis && axis.found)
                            n++
                    }
                    return n
                }
                visible: !_root.searching || axesFound > 0
                required property int vjoyId
                required property var initialValuesModel
                Layout.bottomMargin: Style.dp(12)

                Label {
                    Layout.fillWidth: true
                    Layout.leftMargin: Style.dp(14)
                    Layout.topMargin: Style.dp(10)
                    Layout.bottomMargin: Style.dp(10)
                    text: `vJoy ${_card.vjoyId}`
                    color: Style.fgStrong
                    font.pixelSize: Style.dp(14)
                }
                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: Style.dp(1)
                    color: Style.line
                }

                // The axes, in two columns.
                GridLayout {
                    Layout.fillWidth: true
                    Layout.margins: Style.dp(14)
                    columns: 2
                    columnSpacing: Style.dp(24)
                    rowSpacing: Style.dp(8)

                    Repeater {
                        id: _axes
                        model: _card.initialValuesModel

                        property int revision: 0
                        onItemAdded: revision++
                        onItemRemoved: revision++

                        delegate: RowLayout {
                            readonly property bool found: _root.matches(
                                _valuesLabel.text + ` vJoy ${_card.vjoyId} ` + label)
                            visible: found
                            Layout.fillWidth: true
                            Layout.preferredWidth: 1
                            spacing: Style.dp(12)

                            Label {
                                text: label
                                color: Style.fgStrong
                                font.pixelSize: Style.dp(14)
                                Layout.preferredWidth: Style.dp(110)
                                elide: Text.ElideRight
                            }

                            // Named for the control API (13 D-13-INITIAL-VALUES).
                            FloatSpinBox {
                                id: _initialBox
                                objectName: `vjoyInitialValue:${_card.vjoyId}:${label}`
                                enabled: !_root._locked
                                minValue: -1.0
                                maxValue: 1.0
                                stepSize: 0.05

                                value: model.value
                                onValueModified: (newValue) => { model.value = newValue }
                            }
                            DisabledReason { target: _initialBox; reason: Style.stopToEdit }

                            Item { Layout.fillWidth: true }
                        }
                    }
                }
            }
        }
    }

    // A small heading over a card, as ConfigGroup's.
    component GroupLabel : Label {
        Layout.topMargin: Style.dp(14)
        color: Style.fgMuted
        font.pixelSize: Style.dp(12)
    }

    // The card rows sit in, as ConfigGroup's.
    component Card : Rectangle {
        default property alias rows: _rows.data
        Layout.fillWidth: true
        implicitHeight: _rows.implicitHeight
        radius: Style.dp(6)
        color: Style.bgCard
        border.color: Style.line
        border.width: Style.dp(1)

        ColumnLayout {
            id: _rows
            width: parent.width
            spacing: 0
        }
    }
}
