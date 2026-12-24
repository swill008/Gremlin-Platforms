// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Backend
import Gremlin.Device
import Gremlin.Profile
import Gremlin.Menus as Menus
import Gremlin.Style
import Gremlin.UI
import "confirm.js" as Confirm
import "window_actions.js" as WindowActions

ApplicationWindow {
    id: _mapper

    // Opens at the size it was left at (capped to the screen).
    ToolWindowMemory {
        host: _mapper
        name: "autoMappingTool"
        defaultWidth: _mapper.minimumWidth
        defaultHeight: _mapper.minimumHeight
    }
    font.pixelSize: Style.fontSize
    minimumWidth: Style.fitWidth(Style.dp(900), Screen)
    minimumHeight: Style.fitHeight(Style.dp(400), Screen)

    color: Style.background
    U.Universal.theme: Style.theme

    title: "Auto Mapping Tool"

    // Off while the Overwrite question is open: there Enter and Esc cancel.

    // Declared actions (13 S119-S125): this window's key is "autoMapping".
    property string _actions: ""
    function _act(id, args) { return Menus.Commands.runOwn(_actions, id, args || {}) }
    // The module checkbox (a delegate) a name or slug names, or null.
    function _box(list, row) {
        var n = String(row || "").toLowerCase()
        for (var i = 0; i < list.count; i++) {
            var it = list.itemAtIndex(i)
            if (it && (String(it.text).toLowerCase() === n || String(it.moduleSlug).toLowerCase() === n))
                return it
        }
        return null
    }
    function _boxNames(list) {
        var out = []
        for (var i = 0; i < list.count; i++)
            if (list.itemAtIndex(i))
                out.push(list.itemAtIndex(i).text)
        return out
    }
    function _create() {
        var run = function() {
            _statusMessage.text = tools.createMappings(
                _modeSelector.currentText,
                selectedInputModules,
                selectedOutputModules,
                _overwriteNonEmpty.checked,
                _repeatDevices.checked,
                _claimOutputs.checked,
                _mapper.toolbarMode
            )
            _undoRun.undoable = tools.canUndoRun()
            // The selected modules stay selected, so
            // Create again uses them (08 S105, D-08-AUTOMAP-KEEP).
        }
        if (!_overwriteNonEmpty.checked) {
            run()
            return
        }
        // Overwrite removes every action already on those inputs
        // (08 S95): the shared question (01 S140).
        _mapper._question = Confirm.ask(_statusMessage, {
            title: "Replace the actions in mode " + _modeSelector.currentText + "?",
            text: "Overwrite used inputs is on. This removes every action already on the selected "
                + "inputs in that mode, macros included, and replaces them "
                + "with new ones.",
            note: "To undo this, use Undo this run in the result, or Restore to before this change in History.",
            action: "Replace Actions",
            onAccept: function() {
                _mapper._question = null
                run()
            },
            onCancel: function() { _mapper._question = null }
        })
    }
    function _declare() {
        _actions = Menus.Commands.openWindow(_mapper, "autoMapping")
        var onArg = function(about) { return { name: "on", type: "bool", required: true, about: about } }
        var rowArg = function(list) {
            return { name: "row", type: "string", required: true, about: "The module's shown name or slug.",
                     choices: function() { return _mapper._boxNames(list) } }
        }
        Menus.Commands.defineActions(_actions, [
            { id: "autoMapping.input", text: "Select an input module",
              args: [rowArg(_inputList), onArg("True to select the module.")],
              enabled: function(a) { return !!_mapper._box(_inputList, a.row) },
              reason: function(a) { return "No input module called " + a.row + "." },
              run: function(a) { _mapper._box(_inputList, a.row).checked = !!a.on } },
            { id: "autoMapping.output", text: "Select an output module",
              args: [rowArg(_outputList), onArg("True to select the module.")],
              enabled: function(a) { return !!_mapper._box(_outputList, a.row) },
              reason: function(a) { return "No output module called " + a.row + "." },
              run: function(a) { _mapper._box(_outputList, a.row).checked = !!a.on } },
            { id: "autoMapping.overwrite", text: "Overwrite used inputs", args: [onArg("True to overwrite used inputs.")],
              checked: function() { return _overwriteNonEmpty.checked },
              run: function(a) { _overwriteNonEmpty.checked = !!a.on } },
            { id: "autoMapping.combine", text: "Combine onto selected outputs", args: [onArg("True to combine onto the selected outputs.")],
              checked: function() { return _repeatDevices.checked },
              run: function(a) { _repeatDevices.checked = !!a.on } },
            { id: "autoMapping.claimOutputs", text: "Also claim the matching outputs on the output module",
              args: [onArg("True to claim the matching outputs.")],
              checked: function() { return _claimOutputs.checked },
              run: function(a) { _claimOutputs.checked = !!a.on } },
            // Asks its question only when Overwrite used inputs is on.
            { id: "autoMapping.create", text: "Create 1:1 Actions", destructive: true, undoable: true,
              run: function() { _mapper._create() } },
            { id: "autoMapping.undoRun", text: "Undo this run",
              enabled: function() { return _undoRun.undoable },
              reason: function() { return "There is no run to undo." },
              run: function() {
                  var answer = tools.undoRun()
                  _statusMessage.text = answer.text || ""
                  _undoRun.undoable = tools.canUndoRun()
                  // A refusal has a code: busy while History is still writing (08 S24), refused
                  // for a run that can't be undone; action.run answers it as an error.
                  if (answer.code)
                      return { error: answer.text, code: answer.code }
              } }
        ])
    }
    Component.onCompleted: _declare()
    Component.onDestruction: _actions = WindowActions.closeWindow(_actions)
    onClosing: _actions = WindowActions.closeWindow(_actions)

    Shortcut { sequence: "Esc"; enabled: !_mapper._question; onActivated: {} }
    Shortcut { sequence: "Return"; enabled: !_mapper._question; onActivated: {} }
    Shortcut { sequence: "Enter"; enabled: !_mapper._question; onActivated: {} }

    // The Rust lists (Gremlin.Backend); they live as long as this window.
    readonly property AutoMappingToolInputModel _inputModules: AutoMappingToolInputModel {}
    readonly property AutoMappingToolOutputModel _outputModules: AutoMappingToolOutputModel {}
    readonly property Tools tools: Tools {}

    // The open Overwrite question (01 S140), for tests.
    property var _question: null
    property var selectedInputModules: ({})
    property var selectedOutputModules: ({})
    // The card it was opened from: its module starts selected.
    property string initialSlug: ""
    // The toolbar's mode (the one being edited), and the mode picked here.
    readonly property string toolbarMode:
        (typeof uiState !== "undefined" && uiState) ? uiState.currentMode : ""
    property string chosenMode: toolbarMode
    onChosenModeChanged: _modeSelector.showChosen()

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Style.dp(10)

        RunningNote {}

        RowLayout {
            ColumnLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.rightMargin: Style.dp(10)

                RowLayout {
                    Label {
                        text: "Input module"
                    }

                    LayoutHorizontalSpacer {
                        Layout.preferredHeight: Style.dp(1)
                        color: Style.accent
                    }
                }

                JGListView {
                    Layout.fillHeight: true
                    Layout.fillWidth: true

                    id: _inputList
                    model: _inputModules

                    delegate: CheckBox {
                        actionId: "autoMapping.input"
                        readonly property string moduleSlug: model.slug
                        onToggled: _mapper._act("autoMapping.input", { row: text, on: checked })
                        width: ListView.view.width - Style.dp(10)

                        text: model.name
                        // A checkbox stays when the list is rebuilt (a stick
                        // plugged in or out); else the card's own module.
                        checked: (model.slug in selectedInputModules)
                                 ? selectedInputModules[model.slug]
                                 : model.slug === _mapper.initialSlug

                        onCheckedChanged: () => {
                            selectedInputModules[model.slug] = checked
                        }
                        Component.onCompleted: selectedInputModules[model.slug] = checked
                    }
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true

                RowLayout {
                    Label {
                        text: "Output module"
                    }

                    LayoutHorizontalSpacer {
                        Layout.preferredHeight: Style.dp(1)
                        color: Style.accent
                    }
                }

                JGListView {
                    Layout.fillWidth: true
                    Layout.fillHeight: true

                    id: _outputList
                    model: _outputModules

                    delegate: CheckBox {
                        actionId: "autoMapping.output"
                        readonly property string moduleSlug: model.slug
                        onToggled: _mapper._act("autoMapping.output", { row: text, on: checked })
                        width: ListView.view.width - Style.dp(10)

                        text: model.name
                        // A checkbox stays when the list is rebuilt (a stick
                        // plugged in or out); else the card's own module.
                        checked: (model.slug in selectedOutputModules)
                                 ? selectedOutputModules[model.slug]
                                 : model.slug === _mapper.initialSlug

                        onCheckedChanged: () => {
                            selectedOutputModules[model.slug] = checked
                        }
                        Component.onCompleted: selectedOutputModules[model.slug] = checked
                    }
                }
            }
        }

        RowLayout {
            Label {
                text: "Select Mode"
            }

            ComboBox {
                id: _modeSelector
                objectName: "autoMappingMode"

                readonly property ModeListModel _modes:
                    ModelFactory.create("ModeListModel", _modeSelector, {})

                model: _modes

                // Rebuilt when the profile changes (Create does): the
                // picked mode stays picked.
                Connections {
                    target: _modeSelector._modes
                    function onModelReset() { Qt.callLater(_modeSelector.showChosen) }
                }

                textRole: "name"

                // Starts on the toolbar's mode (08 S108, D-08-AUTOMAP-MODE).
                function showChosen() {
                    var index = find(_mapper.chosenMode)
                    if (index >= 0)
                        currentIndex = index
                }

                Component.onCompleted: showChosen()
                onActivated: _mapper.chosenMode = currentText

                background: Rectangle {
                    implicitWidth: Style.dp(120)
                    implicitHeight: Style.dp(32)
                    border.width: Style.dp(1)
                    border.color: _modeSelector.down || _modeSelector.hovered
                            ? _modeSelector.U.Universal.baseMediumColor
                            : _modeSelector.U.Universal.baseMediumLowColor
                    color: _modeSelector.down
                            ? _modeSelector.U.Universal.listMediumColor
                            : (Style.isDarkMode ? _modeSelector.U.Universal.altMediumLowColor : Style._light.item)
                }

                delegate: Menus.DropdownRow {
                    noAction: "Picks a value of its combo box; the combo box value is set as data."
                    combo: _modeSelector
                }
            }

            LayoutHorizontalSpacer {}

            Switch {
                id: _overwriteNonEmpty
                actionId: "autoMapping.overwrite"
                onToggled: _mapper._act("autoMapping.overwrite", { on: checked })

                text: "Overwrite used inputs"

                Component.onCompleted: checked = tools.lastOverwriteUsedInputs()
            }

            Switch {
                id: _repeatDevices
                actionId: "autoMapping.combine"
                onToggled: _mapper._act("autoMapping.combine", { on: checked })

                text: "Combine onto selected outputs"
            }
        }

        RowLayout {
            Switch {
                id: _claimOutputs
                actionId: "autoMapping.claimOutputs"
                onToggled: _mapper._act("autoMapping.claimOutputs", { on: checked })

                text: "Also claim the matching outputs on the output module"
                checked: false
                ToolTip.visible: hovered
                ToolTip.text: "When it's off, actions are made only for outputs the output module already claims. When it's on, the program claims the outputs the new actions need first."
            }
        }

        RowLayout {
            Layout.topMargin: Style.dp(10)

            Button {
                actionId: "autoMapping.create"
                text: "Create 1:1 Actions"

                onClicked: () => _mapper._act("autoMapping.create")
            }

            Button {
                id: _undoRun

                // True while the last run's History entry can be restored (08 S97).
                property bool undoable: false

                objectName: "undoRunButton"
                actionId: "autoMapping.undoRun"
                text: "Undo this run"
                enabled: undoable
                ToolTip.visible: hovered
                ToolTip.text: "Puts back every input and claim the last run changed, as the Auto Mapping Tool entry's Restore to before this change in History does."

                onClicked: () => _mapper._act("autoMapping.undoRun")
            }

            Label {
                id: _statusMessage

                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                Layout.leftMargin: Style.dp(10)
                Layout.rightMargin: Style.dp(10)

                text: "Select an input module and an output module, then create 1:1 actions."
            }

            IconButton {
                noAction: "Only a help button; its text shows on hover and nothing changes."
                text: bsi.icons.help
                font.pixelSize: Style.dp(24)

                PointerTip {
                    text: "More in Help (F1): Tools › Auto Mapping Tool. This tool builds starting 1:1 Map to vJoy actions.\n\n"
                        + "Select Mode starts on the toolbar's mode; pick another to make actions there.\n\n"
                        + "It doesn't match devices by name. It uses the order shown in the lists. The first selected input gets an action to the first selected output, the second input to the second output, and so on.\n\n"
                        + "Overwrite used inputs: replaces the actions those controls already have in the selected mode. Leave it off, and those actions stay as they are.\n\n"
                        + "Combine onto selected outputs: leave it off when each input should have its own output. Turn it on when you select more inputs than outputs.\n\n"
                        + "Also claim the matching outputs: when it's off, the program makes actions only for outputs the output module already claims. It lists the rest as skipped. When it's on, it claims the outputs the new actions need first."
                }
            }
        }
    }
}
