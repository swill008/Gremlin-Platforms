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

// Options › Startup and macros (04 S62-S64, S96, S98): Startup Mode and the
// Macro Default Delay, in Options' cards and rows. Options scrolls it.
ColumnLayout {
    id: _root


    // Declared actions (13 S119-S125), added under the hosting window's owner
    // (a window that shows this page gives its owner token as actionOwner).
    readonly property string _own: Window.window && Window.window.actionOwner
        ? Window.window.actionOwner + "/profileSettingsGeneral" : ""
    readonly property var _runs: ({
        "profileSettings.macroDelayFromOptions": function(a) {
            if (_root.settingsModel)
                _root.settingsModel.macroDelayFromOptions = !!a.on
            _fromOptionsBox.checked = !!a.on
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
                { id: "profileSettings.macroDelayFromOptions",
                  text: "Use the Options default (Options \u203a Actions \u203a Macro)",
                  args: [{ name: "on", type: "bool", required: true,
                           about: "True to use the Options default macro delay." }],
                  enabled: function() { return !_root._locked },
                  reason: function() { return Style.stopToEdit },
                  checked: function() { return _fromOptionsBox.checked },
                  run: _runs["profileSettings.macroDelayFromOptions"] }
            ])
    }
    Component.onDestruction: {
        if (_own !== "")
            Commands.removeOwner(_own)
    }

    readonly property ProfileSettingsModel settingsModel:
        ModelFactory.create("ProfileSettingsModel", _root)

    // Saved in the profile, so not edited while it runs (04 S49).
    readonly property bool _locked: !!(backend && backend.gremlinActive)

    // Options' search: only the rows it matches show.
    property string filterText: ""
    readonly property int searchFound: (_startupRow.found ? 1 : 0)
        + (_delayRow.found ? 1 : 0) + (_fromOptionsRow.found ? 1 : 0)

    readonly property SearchRule _rule: SearchRule {}
    function matches(text) {
        return _rule.finds(filterText, String(text))
    }

    spacing: 0

    ColumnLayout {
        Layout.fillWidth: true
        spacing: Style.dp(4)

        GroupLabel { text: "Startup"; visible: _startupRow.found }
        Card {
            visible: _startupRow.found
            OptionEntryCard {
                id: _startupRow
                readonly property bool found: _root.matches(
                    "Startup " + title + " " + explanation)
                Layout.fillWidth: true
                title: "Startup Mode"
                explanation: "The mode the profile opens in when it is loaded. "
                    + "Last Active opens the mode the profile last ran in, or, "
                    + "if there is none yet, the top mode in Manage Modes. "
                    + "Choosing a mode by name opens that mode. Run starts in "
                    + "the mode shown in the toolbar."

                ComboBox {
                    id: _startupBox
                    objectName: "startupModeBox"
                    // Saved in the profile, so greyed out while it runs (04 S49).
                    enabled: !_root._locked
                    Layout.preferredWidth: Style.dp(240)

                    readonly property StartupModeModel _startupModes:
                        ModelFactory.create("StartupModeModel", _startupBox)
                    model: _startupModes

                    textRole: "label"
                    valueRole: "value"
                    currentIndex: model.currentSelectionIndex

                    onActivated: () => {
                        model.currentSelectionIndex = currentIndex
                    }
                }
                // Beside the box, not in it: a greyed control gets no hover.
                DisabledReason { target: _startupBox; reason: Style.stopToEdit }
            }
        }

        GroupLabel { text: "Macros"; visible: _delayRow.found || _fromOptionsRow.found }
        Card {
            visible: _delayRow.found || _fromOptionsRow.found
            OptionEntryCard {
                id: _delayRow
                readonly property bool found: _root.matches(
                    "Macros " + title + " " + explanation)
                visible: found
                Layout.fillWidth: true
                title: "Macro Default Delay"
                explanation: "Delay between macro actions that have no Pause."

                RowLayout {
                    spacing: Style.dp(6)

                    FloatSpinBox {
                        id: _delayBox
                        objectName: "macroDefaultDelayBox"
                        // Following Options: shows that value, greyed out.
                        enabled: _root.settingsModel ? (!_root.settingsModel.macroDelayFromOptions && !_root._locked) : false
                        minValue: 0.0
                        maxValue: 10.0
                        stepSize: 0.1
                        decimals: 3

                        value: _root.settingsModel ? _root.settingsModel.macroDefaultDelay : 0
                        onValueModified: (newValue) => {
                            if (_root.settingsModel) {
                                _root.settingsModel.macroDefaultDelay = newValue
                            }
                        }
                    }
                    DisabledReason {
                        target: _delayBox
                        reason: _root._locked ? Style.stopToEdit
                            : "This profile uses the Options default. Untick \"Use the Options default\" to set its own."
                    }
                    // The unit (S98).
                    Label {
                        text: "s"
                        color: Style.fgSoft
                        font.pixelSize: Style.dp(14)
                    }
                }
            }
            OptionEntryCard {
                id: _fromOptionsRow
                readonly property bool found: _root.matches("Macros " + title)
                visible: found
                Layout.fillWidth: true
                divider: _delayRow.found
                title: "Use the Options default (Options › Actions › Macro)"

                CheckBox {
                    id: _fromOptionsBox
                    objectName: "macroDelayFromOptionsBox"
                    actionId: "profileSettings.macroDelayFromOptions"
                    enabled: !_root._locked
                    property bool shown: _root.settingsModel ? _root.settingsModel.macroDelayFromOptions : true
                    onShownChanged: checked = shown
                    Component.onCompleted: checked = shown
                    onToggled: _root._act("profileSettings.macroDelayFromOptions", { on: checked })
                }
                DisabledReason { target: _fromOptionsBox; reason: Style.stopToEdit }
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
