// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs

import Gremlin.Menus
import Gremlin.Style
import Gremlin.UI
import "helpers.js" as Helpers
import "control_menu.js" as ControlMenu
import Gremlin.Backend

// The Appearance panel of the control lists (05 S125): each page
// (Device Bindings, Logical Device, Keyboard, OSC) keeps its own look in
// program settings (WindowPlacement listAppearanceFor(pageKey, scopeKey),
// AP2). Device Bindings passes the shown device as scopeKey: each device
// keeps its own look, falling back to the page's shared one, and "Apply to
// all devices" makes the shown look the shared one for every device;
// "Copy from device…" loads the shared look or another device's into the
// panel, unsaved until Save Appearance (D-05-APPEARANCE-COPY-FROM). The
// page binds its ControlTree's appearance properties to this panel's
// properties of the same names, calls load() once, and closes the panel on
// closed(); a new scopeKey loads that device's look.
Rectangle {
    id: _panel

    property string title: "Appearance"
    // Whose look this is: "device-bindings", "logical", "keyboard" or "osc".
    required property string pageKey
    // The device whose look this is on Device Bindings (its guid); "" on
    // the other pages (one look per page).
    property string scopeKey: ""
    // Device Bindings: the devices "Copy from device…" offers, as
    // [{label, scope}] (scope as scopeKey); the shown device is left out
    // here and the shared look is added first.
    property var scopeChoices: []
    // The live bars / LED dots rows (the Device Bindings page).
    property bool liveOptions: false

    // The panel asks to be hidden (× with nothing unsaved, or after the
    // unsaved-changes question).
    signal closed()

    // The action list (13 S119): the page's action key, and the panel's own
    // actions "<key>.appearance.*", declared under the window's token and
    // gone when the panel is.
    readonly property string actionKey: pageKey === "device-bindings" ? "bindings"
        : (pageKey === "xbox-output" ? "xboxView" : pageKey)
    property string _actionOwner: ""
    // The flag boxes and fold sections, by "<section>/<text>" and title;
    // set up when the panel is made (a literal here would be a binding).
    property var _flags: null
    property var _sections: null

    function _declareActions() {
        ControlMenu.undeclare(_actionOwner)
        var P = actionKey + ".appearance"
        var flagNames = function() { return Object.keys(_flags || {}) }
        var sectionNames = function() { return Object.keys(_sections || {}) }
        var specs = [
            { id: P + ".close", text: "Close the panel", page: actionKey, run: function() { requestClose() } },
            { id: P + ".openAll", text: "Open All", page: actionKey, run: function() { setAllSections(true) } },
            { id: P + ".closeAll", text: "Close All", page: actionKey, run: function() { setAllSections(false) } },
            { id: P + ".section.toggle", text: "Open or fold a section", page: actionKey,
              args: [{ name: "section", type: "choice", required: true, choices: sectionNames,
                       about: "The section's title." }],
              run: function(a) {
                  var f = (_sections || {})[String(a.section)]
                  if (!f)
                      throw new Error("not_found: No section called '" + a.section + "'.")
                  f.toggled(!f.open)
              } },
            { id: P + ".flag", text: "Set a check box", page: actionKey,
              args: [{ name: "flag", type: "choice", required: true, choices: flagNames,
                       about: "The check box, as <section>/<its text>." },
                     { name: "on", type: "bool", required: true, about: "Selected or not." }],
              run: function(a) {
                  var b = (_flags || {})[String(a.flag)]
                  if (!b)
                      throw new Error("not_found: No check box called '" + a.flag + "'.")
                  b.checked = !!a.on
                  b.userSet(!!a.on)
              } },
            { id: P + ".color.choose", text: "Choose a color", page: actionKey,
              args: [{ name: "target", type: "string", required: true, about: "The color's name (its row)." }],
              run: function(a) { _colorTarget = String(a.target); _colorDlg.open() } },
            { id: P + ".color.set", text: "Set a color", page: actionKey,
              args: [{ name: "target", type: "string", required: true, about: "The color's name (its row)." },
                     { name: "color", type: "string", required: true, about: "The color, like #rrggbb." }],
              run: function(a) { _panel[userColourOf(String(a.target)) || "colorParentSet"] = String(a.color) } },
            { id: P + ".color.default", text: "Default color", page: actionKey,
              args: [{ name: "target", type: "string", required: true, about: "The color's name (its row)." }],
              enabled: function(a) { return !a || a.target === undefined || userColourOf(String(a.target)).length > 0 },
              reason: function() { return "That color has no default to go back to." },
              run: function(a) {
                  var n = userColourOf(String(a.target))
                  if (n.length)
                      _panel[n] = ""
              } },
            { id: P + ".resetBindings", text: "Reset Bindings to Defaults", page: actionKey,
              run: function() { resetBindings() } },
            { id: P + ".resetGroupDetails", text: "Reset Group details to Defaults", page: actionKey,
              run: function() { resetGroupDetails() } },
            { id: P + ".resetRowDetails", text: "Reset Row details to Defaults", page: actionKey,
              run: function() { resetRowDetails() } },
            { id: P + ".reset", text: "Reset Appearance", page: actionKey, run: function() { reset() } },
            { id: P + ".save", text: "Save Appearance", page: actionKey, run: function() { save() } },
            { id: P + ".applyToAll", text: "Apply to all devices", page: actionKey,
              enabled: function() { return scopeKey.length > 0 },
              reason: function() { return "Only Device Bindings keeps a look per device." },
              run: function() { applyToAll() } },
            { id: P + ".copyFrom", text: "Copy from device…", page: actionKey,
              args: [{ name: "from", type: "choice", required: true, about: "The look to copy.",
                       choices: function() { return copyChoices().map(function(c) { return c.label }) } }],
              enabled: function() { return scopeKey.length > 0 },
              reason: function() { return "Only Device Bindings keeps a look per device." },
              run: function(a) {
                  var c = copyChoices().filter(function(x) { return x.label === a.from })
                  if (!c.length)
                      throw new Error("not_found: No look called '" + a.from + "'.")
                  copyFrom(c[0].scope, c[0].label)
              } }
        ]
        _actionOwner = ControlMenu.declare(_panel.Window.window, actionKey + ".appearance", specs)
    }
    Connections {
        target: _panel.Window.window
        ignoreUnknownSignals: true
        function on_ActionsChanged() { _panel._declareActions() }
    }
    Component.onCompleted: {
        _flags = {}
        _sections = {}
        _declareActions()
    }
    Component.onDestruction: ControlMenu.undeclare(_actionOwner)

    property int parentHeight: 44
    property int childHeight: 32
    property int rowSpacing: 4
    property int groupInside: 0
    // Row placement (AP3): alignment and width % of input and action rows,
    // and extra space above each group after the first.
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
    // Display colours: colorXSet is the user's choice ("" when never changed);
    // colorX is shown and follows Dark mode until a choice is made.
    property string colorGroupSet: ""
    readonly property color colorGroup: colorGroupSet.length ? colorGroupSet : Style.bgRaised
    property string parentPadShape: "sides"
    property int parentPad: 0
    property int parentPadTop: 0
    property int parentPadRight: 8
    property int parentPadBottom: 0
    property int parentPadLeft: 24
    property int parentRadius: 3
    property string colorParentSet: ""
    readonly property color colorParent: colorParentSet.length ? colorParentSet : Style.bgCard
    property int parentIndent: 16
    property int childIndent: 32
    property string childPadShape: "sides"
    property int childPad: 0
    property int childPadTop: 0
    property int childPadRight: 8
    property int childPadBottom: 0
    property int childPadLeft: 0
    property int childRadius: 3
    property string colorChildSet: ""
    readonly property color colorChild: colorChildSet.length ? colorChildSet : Style.bgCard
    property bool showChildren: true
    property bool showSummary: true
    // The written-by line's text size.
    property int summaryFont: 11
    property int parentFont: 13
    property int groupFont: 15
    property int childFont: 13
    property int targetFont: 11
    property string colorActionTargetSet: ""
    readonly property color colorActionTarget: colorActionTargetSet.length ? colorActionTargetSet : Style.fgMuted
    property bool parentBold: true
    property string colorTextSet: ""
    readonly property color colorText: colorTextSet.length ? colorTextSet : Style.fg
    property string colorMutedSet: ""
    readonly property color colorMuted: colorMutedSet.length ? colorMutedSet : Style.fgMuted
    property string colorSelectedSet: ""
    readonly property color colorSelected: colorSelectedSet.length ? colorSelectedSet : Style.infoFill
    property string colorSelectBorderSet: ""
    readonly property color colorSelectBorder: colorSelectBorderSet.length ? colorSelectBorderSet : Style.line
    property string colorBorderSet: ""
    readonly property color colorBorder: colorBorderSet.length ? colorBorderSet : Style.line
    property int caretSize: 18
    property string colorCaretSet: ""
    readonly property color colorCaret: colorCaretSet.length ? colorCaretSet : Style.fg
    property int gripWidth: 8
    property int gripHeight: 18
    property int gripRadius: 2
    property string colorGripSet: ""
    readonly property color colorGrip: colorGripSet.length ? colorGripSet : Style.lineStrong
    property string _colorTarget: "parent"
    property string toastText: ""
    property string savedDisplay: ""
    property bool openShown: false
    property bool openHandles: false
    property bool openList: false
    property bool openRows: false
    property bool openGroup: false
    property bool openParent: false
    property bool openChild: false
    property bool openText: false
    property bool openSelection: false
    property bool openLive: false
    // Live lights and bars (Device Bindings only; ControlTree liveDecoration).
    property bool showLiveBars: true
    property bool showLeds: true
    property string colorLiveSet: ""
    readonly property color colorLive: colorLiveSet.length ? colorLiveSet : Style.ok
    // "Bindings [n]" and a box per target after each input's name (05 S142,
    // S125; D-05-BINDINGS-BOXES). Not on the Xbox Output View.
    property bool openBindings: false
    property bool showBindings: true
    property int bindingsWordSize: 12
    property string bindingsWordColorSet: ""
    readonly property color bindingsWordColor: bindingsWordColorSet.length ? bindingsWordColorSet : Style.fgMuted
    property int bindingsNumberSize: 12
    property bool bindingsNumberMono: true
    property string bindingsNumberColorSet: ""
    readonly property color bindingsNumberColor: bindingsNumberColorSet.length ? bindingsNumberColorSet : Style.bindingText
    property bool bindingsBrackets: true
    property int bindingTargetSize: 12
    property bool bindingTargetMono: true
    property string bindingTargetTextColorSet: ""
    readonly property color bindingTargetTextColor: bindingTargetTextColorSet.length ? bindingTargetTextColorSet : Style.bindingText
    property string bindingTargetBgColorSet: ""
    readonly property color bindingTargetBgColor: bindingTargetBgColorSet.length ? bindingTargetBgColorSet : Style.bindingBg
    property string bindingTargetBorderColorSet: ""
    readonly property color bindingTargetBorderColor: bindingTargetBorderColorSet.length ? bindingTargetBorderColorSet : Style.bindingBorder
    property int bindingTargetBorderWidth: 1
    property bool bindingTargetRounded: true
    property int bindingTargetRadius: 5
    property int bindingTargetSpacing: 6
    // Batch L: details on the group line and on each bindable row (05
    // Group details / Row details). Not on the Xbox Output View.
    property bool openGroupDetails: false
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
    property bool openRowDetails: false
    property bool rowActionTypes: false
    property bool rowOutputNotFound: false
    property bool rowOtherModes: false
    property bool rowSystemName: false
    property bool rowHasCondition: false
    property bool rowNoBindings: false
    property bool rowWrapDetails: false

    readonly property WindowPlacement _place: WindowPlacement {}

    color: Style.bgCard
    border.color: Style.line
    border.width: Style.dp(1)

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Style.dp(10)
        spacing: Style.dp(8)

        RowLayout {
            Label {
                text: _panel.title
                color: Style.fg
                font.bold: true
                font.pixelSize: Style.dp(13)
                Layout.fillWidth: true
            }
            Button {
                actionId: _panel.actionKey + ".appearance.close"
                text: "×"
                implicitWidth: Style.dp(28)
                onClicked: _panel.requestClose()
            }
        }
        RowLayout {
            spacing: Style.dp(8)
            Button { actionId: _panel.actionKey + ".appearance.openAll"; text: "Open All"; onClicked: _panel.setAllSections(true) }
            Button { actionId: _panel.actionKey + ".appearance.closeAll"; text: "Close All"; onClicked: _panel.setAllSections(false) }
            Item { Layout.fillWidth: true }
        }

        ScrollView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            ColumnLayout {
                width: Style.dp(330)
                spacing: Style.dp(12)

                FoldSection {
                    title: "Shown"
                    open: _panel.openShown
                    onToggled: (v) => { _panel.openShown = v }
                    FlagBox { text: "Show action rows"; source: _panel.showChildren; onUserSet: (v) => { _panel.showChildren = v } }
                    FlagBox { text: "Show written by"; source: _panel.showSummary; onUserSet: (v) => { _panel.showSummary = v } }
                    RowLayout {
                        Label { text: "Written-by size"; color: Style.fg; Layout.fillWidth: true }
                        TrackSpin { objectName: "appearance_summaryFont"; from: 9; to: 20; source: _panel.summaryFont; onUserSet: (v) => { _panel.summaryFont = v } }
                    }
                }
                // Not on the Xbox Output View: its rows list their sources.
                FoldSection {
                    objectName: "appearanceBindingsSection"
                    title: "Bindings"
                    visible: _panel.pageKey !== "xbox-output"
                    open: _panel.openBindings
                    onToggled: (v) => { _panel.openBindings = v }
                    RowLayout {
                        Label { text: "\"Bindings\" size"; color: Style.fg; Layout.fillWidth: true }
                        TrackSpin { objectName: "appearance_bindingsWordSize"; from: 8; to: 24; source: _panel.bindingsWordSize; onUserSet: (v) => { _panel.bindingsWordSize = v } }
                    }
                    ColorPick { label: "\"Bindings\" color"; swatch: _panel.bindingsWordColor; target: "bindingsWord" }
                    RowLayout {
                        Label { text: "Number size"; color: Style.fg; Layout.fillWidth: true }
                        TrackSpin { objectName: "appearance_bindingsNumberSize"; from: 8; to: 24; source: _panel.bindingsNumberSize; onUserSet: (v) => { _panel.bindingsNumberSize = v } }
                    }
                    ChoicePick { label: "Number font"; choices: ["Monospace", "List font"]; source: _panel.bindingsNumberMono ? 0 : 1; onUserSet: (i) => { _panel.bindingsNumberMono = i === 0 } }
                    ColorPick { label: "Number color"; swatch: _panel.bindingsNumberColor; target: "bindingsNumber" }
                    FlagBox { text: "Brackets"; source: _panel.bindingsBrackets; onUserSet: (v) => { _panel.bindingsBrackets = v } }
                    RowLayout {
                        Label { text: "Target size"; color: Style.fg; Layout.fillWidth: true }
                        TrackSpin { objectName: "appearance_bindingTargetSize"; from: 8; to: 24; source: _panel.bindingTargetSize; onUserSet: (v) => { _panel.bindingTargetSize = v } }
                    }
                    ChoicePick { label: "Target font"; choices: ["Monospace", "List font"]; source: _panel.bindingTargetMono ? 0 : 1; onUserSet: (i) => { _panel.bindingTargetMono = i === 0 } }
                    ColorPick { label: "Target text color"; swatch: _panel.bindingTargetTextColor; target: "bindingTargetText" }
                    ColorPick { label: "Target background"; swatch: _panel.bindingTargetBgColor; target: "bindingTargetBg" }
                    ColorPick { label: "Target border color"; swatch: _panel.bindingTargetBorderColor; target: "bindingTargetBorder" }
                    RowLayout {
                        Label { text: "Border width"; color: Style.fg; Layout.fillWidth: true }
                        TrackSpin { objectName: "appearance_bindingTargetBorderWidth"; from: 0; to: 6; source: _panel.bindingTargetBorderWidth; onUserSet: (v) => { _panel.bindingTargetBorderWidth = v } }
                    }
                    ChoicePick { label: "Corners"; choices: ["Square", "Rounded"]; source: _panel.bindingTargetRounded ? 1 : 0; onUserSet: (i) => { _panel.bindingTargetRounded = i === 1 } }
                    RowLayout {
                        enabled: _panel.bindingTargetRounded
                        Label { text: "Roundness"; color: Style.fg; Layout.fillWidth: true }
                        TrackSpin { objectName: "appearance_bindingTargetRadius"; from: 0; to: 16; source: _panel.bindingTargetRadius; onUserSet: (v) => { _panel.bindingTargetRadius = v } }
                    }
                    RowLayout {
                        Label { text: "Space between boxes"; color: Style.fg; Layout.fillWidth: true }
                        TrackSpin { objectName: "appearance_bindingTargetSpacing"; from: 0; to: 24; source: _panel.bindingTargetSpacing; onUserSet: (v) => { _panel.bindingTargetSpacing = v } }
                    }
                    Button { actionId: _panel.actionKey + ".appearance.resetBindings"; text: "Reset to Defaults"; onClicked: _panel.resetBindings() }
                }
                FoldSection {
                    objectName: "appearanceGroupDetailsSection"
                    title: "Group details"
                    visible: _panel.pageKey !== "xbox-output"
                    open: _panel.openGroupDetails
                    onToggled: (v) => { _panel.openGroupDetails = v }
                    FlagBox { text: "Controls by type"; source: _panel.groupControlsByType; onUserSet: (v) => { _panel.groupControlsByType = v } }
                    FlagBox { text: "Bindings by type"; source: _panel.groupBindingsByType; onUserSet: (v) => { _panel.groupBindingsByType = v } }
                    FlagBox { text: "No bindings"; source: _panel.groupNoBindings; onUserSet: (v) => { _panel.groupNoBindings = v } }
                    FlagBox { text: "Binding output not found"; source: _panel.groupOutputNotFound; onUserSet: (v) => { _panel.groupOutputNotFound = v } }
                    FlagBox { text: "Output devices"; source: _panel.groupOutputDevices; onUserSet: (v) => { _panel.groupOutputDevices = v } }
                    FlagBox { text: "Action types"; source: _panel.groupActionTypes; onUserSet: (v) => { _panel.groupActionTypes = v } }
                    FlagBox { text: "Custom names"; source: _panel.groupCustomNames; onUserSet: (v) => { _panel.groupCustomNames = v } }
                    FlagBox { text: "Other modes"; source: _panel.groupOtherModes; onUserSet: (v) => { _panel.groupOtherModes = v } }
                    FlagBox { text: "Wrap details"; source: _panel.groupWrapDetails; onUserSet: (v) => { _panel.groupWrapDetails = v } }
                    FlagBox { text: "Hide empty"; source: _panel.groupHideEmpty; onUserSet: (v) => { _panel.groupHideEmpty = v } }
                    Button { actionId: _panel.actionKey + ".appearance.resetGroupDetails"; text: "Reset to Defaults"; onClicked: _panel.resetGroupDetails() }
                }
                FoldSection {
                    objectName: "appearanceRowDetailsSection"
                    title: "Row details"
                    visible: _panel.pageKey !== "xbox-output"
                    open: _panel.openRowDetails
                    onToggled: (v) => { _panel.openRowDetails = v }
                    FlagBox { text: "Bindings and targets"; source: _panel.showBindings; onUserSet: (v) => { _panel.showBindings = v } }
                    FlagBox { text: "Action types"; source: _panel.rowActionTypes; onUserSet: (v) => { _panel.rowActionTypes = v } }
                    FlagBox { text: "Binding output not found"; source: _panel.rowOutputNotFound; onUserSet: (v) => { _panel.rowOutputNotFound = v } }
                    FlagBox { text: "Other modes"; source: _panel.rowOtherModes; onUserSet: (v) => { _panel.rowOtherModes = v } }
                    FlagBox { text: "System name"; source: _panel.rowSystemName; onUserSet: (v) => { _panel.rowSystemName = v } }
                    FlagBox { text: "Has a condition"; source: _panel.rowHasCondition; onUserSet: (v) => { _panel.rowHasCondition = v } }
                    FlagBox { text: "No bindings"; source: _panel.rowNoBindings; onUserSet: (v) => { _panel.rowNoBindings = v } }
                    FlagBox { text: "Wrap details"; source: _panel.rowWrapDetails; onUserSet: (v) => { _panel.rowWrapDetails = v } }
                    Button { actionId: _panel.actionKey + ".appearance.resetRowDetails"; text: "Reset to Defaults"; onClicked: _panel.resetRowDetails() }
                }
                FoldSection {
                    title: "Live"
                    visible: _panel.liveOptions
                    open: _panel.openLive
                    onToggled: (v) => { _panel.openLive = v }
                    FlagBox { text: "Show live bars"; source: _panel.showLiveBars; onUserSet: (v) => { _panel.showLiveBars = v } }
                    FlagBox { text: "Show LED dots"; source: _panel.showLeds; onUserSet: (v) => { _panel.showLeds = v } }
                    ColorPick { label: "Live bar"; swatch: _panel.colorLive; target: "live" }
                }
                FoldSection {
                    title: "Handles"
                    open: _panel.openHandles
                    onToggled: (v) => { _panel.openHandles = v }
                    RowLayout {
                        Label { text: "Caret size"; color: Style.fg; Layout.fillWidth: true }
                        TrackSpin { objectName: "appearance_caretSize"; from: 12; to: 36; source: _panel.caretSize; onUserSet: (v) => { _panel.caretSize = v } }
                    }
                    ColorPick { label: "Caret color"; swatch: _panel.colorCaret; target: "caret" }
                    RowLayout {
                        Label { text: "Pad width"; color: Style.fg; Layout.fillWidth: true }
                        TrackSpin { objectName: "appearance_gripWidth"; from: 4; to: 36; source: _panel.gripWidth; onUserSet: (v) => { _panel.gripWidth = v } }
                    }
                    RowLayout {
                        Label { text: "Pad height"; color: Style.fg; Layout.fillWidth: true }
                        TrackSpin { objectName: "appearance_gripHeight"; from: 8; to: 42; source: _panel.gripHeight; onUserSet: (v) => { _panel.gripHeight = v } }
                    }
                    ColorPick { label: "Pad color"; swatch: _panel.colorGrip; target: "grip" }
                    RowLayout {
                        Label { text: "Pad corner"; color: Style.fg; Layout.fillWidth: true }
                        TrackSpin { objectName: "appearance_gripRadius"; from: 0; to: 16; source: _panel.gripRadius; onUserSet: (v) => { _panel.gripRadius = v } }
                    }
                }
                FoldSection {
                    title: "List"
                    open: _panel.openList
                    onToggled: (v) => { _panel.openList = v }
                    RowLayout {
                        Label { text: "Space between rows"; color: Style.fg; Layout.fillWidth: true }
                        TrackSpin { objectName: "appearance_rowSpacing"; from: 0; to: 48; source: _panel.rowSpacing; onUserSet: (v) => { _panel.rowSpacing = v } }
                    }
                    Label { text: "Padding"; color: Style.fgMuted; font.pixelSize: Style.dp(11) }
                    PadFields {
                        padKey: "listPad"
                        shape: _panel.listPadShape
                        size: _panel.listPad
                        padTop: _panel.listPadTop
                        padRight: _panel.listPadRight
                        padBottom: _panel.listPadBottom
                        padLeft: _panel.listPadLeft
                        onEdited: (shape, size, padTop, padRight, padBottom, padLeft) => {
                            _panel.listPadShape = shape
                            _panel.listPad = size
                            _panel.listPadTop = padTop
                            _panel.listPadRight = padRight
                            _panel.listPadBottom = padBottom
                            _panel.listPadLeft = padLeft
                        }
                    }
                }
                FoldSection {
                    title: "Rows"
                    open: _panel.openRows
                    onToggled: (v) => { _panel.openRows = v }
                    Label { text: "Input rows"; color: Style.fgMuted; font.pixelSize: Style.dp(11) }
                    AlignPick { objectName: "appearanceParentAlign"; source: _panel.parentAlign; onUserSet: (v) => { _panel.parentAlign = v } }
                    RowLayout {
                        Label { text: "Width %"; color: Style.fg; Layout.fillWidth: true }
                        TrackSpin { objectName: "appearance_parentWidthPct"; from: 20; to: 100; source: _panel.parentWidthPct; onUserSet: (v) => { _panel.parentWidthPct = v } }
                    }
                    Label { text: "Action rows"; color: Style.fgMuted; font.pixelSize: Style.dp(11) }
                    AlignPick { objectName: "appearanceChildAlign"; source: _panel.childAlign; onUserSet: (v) => { _panel.childAlign = v } }
                    RowLayout {
                        Label { text: "Width %"; color: Style.fg; Layout.fillWidth: true }
                        TrackSpin { objectName: "appearance_childWidthPct"; from: 20; to: 100; source: _panel.childWidthPct; onUserSet: (v) => { _panel.childWidthPct = v } }
                    }
                    RowLayout {
                        Label { text: "Space between groups"; color: Style.fg; Layout.fillWidth: true }
                        TrackSpin { objectName: "appearance_groupSpacing"; from: 0; to: 48; source: _panel.groupSpacing; onUserSet: (v) => { _panel.groupSpacing = v } }
                    }
                }
                FoldSection {
                    title: "Group"
                    open: _panel.openGroup
                    onToggled: (v) => { _panel.openGroup = v }
                    RowLayout {
                        Label { text: "Space inside the group"; color: Style.fg; Layout.fillWidth: true }
                        TrackSpin { objectName: "appearance_groupInside"; from: 0; to: 48; source: _panel.groupInside; onUserSet: (v) => { _panel.groupInside = v } }
                    }
                    Label { text: "Padding"; color: Style.fgMuted; font.pixelSize: Style.dp(11) }
                    PadFields {
                        padKey: "groupPad"
                        shape: _panel.groupPadShape
                        size: _panel.groupPad
                        padTop: _panel.groupPadTop
                        padRight: _panel.groupPadRight
                        padBottom: _panel.groupPadBottom
                        padLeft: _panel.groupPadLeft
                        onEdited: (shape, size, padTop, padRight, padBottom, padLeft) => {
                            _panel.groupPadShape = shape
                            _panel.groupPad = size
                            _panel.groupPadTop = padTop
                            _panel.groupPadRight = padRight
                            _panel.groupPadBottom = padBottom
                            _panel.groupPadLeft = padLeft
                        }
                    }
                    RowLayout {
                        Label { text: "Corner radius"; color: Style.fg; Layout.fillWidth: true }
                        TrackSpin { objectName: "appearance_groupRadius"; from: 0; to: 16; source: _panel.groupRadius; onUserSet: (v) => { _panel.groupRadius = v } }
                    }
                    ColorPick { label: "Color"; swatch: _panel.colorGroup; target: "group" }
                }
                FoldSection {
                    title: "Parent Row"
                    open: _panel.openParent
                    onToggled: (v) => { _panel.openParent = v }
                    RowLayout {
                        Label { text: "Height"; color: Style.fg; Layout.fillWidth: true }
                        TrackSpin { objectName: "appearance_parentHeight"; from: 32; to: 80; source: _panel.parentHeight; onUserSet: (v) => { _panel.parentHeight = v } }
                    }
                    RowLayout {
                        Label { text: "Indent inside group"; color: Style.fg; Layout.fillWidth: true }
                        TrackSpin { objectName: "appearance_parentIndent"; from: 0; to: 160; source: _panel.parentIndent; onUserSet: (v) => { _panel.parentIndent = v } }
                    }
                    Label { text: "Padding"; color: Style.fgMuted; font.pixelSize: Style.dp(11) }
                    PadFields {
                        padKey: "parentPad"
                        shape: _panel.parentPadShape
                        size: _panel.parentPad
                        padTop: _panel.parentPadTop
                        padRight: _panel.parentPadRight
                        padBottom: _panel.parentPadBottom
                        padLeft: _panel.parentPadLeft
                        onEdited: (shape, size, padTop, padRight, padBottom, padLeft) => {
                            _panel.parentPadShape = shape
                            _panel.parentPad = size
                            _panel.parentPadTop = padTop
                            _panel.parentPadRight = padRight
                            _panel.parentPadBottom = padBottom
                            _panel.parentPadLeft = padLeft
                        }
                    }
                    RowLayout {
                        Label { text: "Corner radius"; color: Style.fg; Layout.fillWidth: true }
                        TrackSpin { objectName: "appearance_parentRadius"; from: 0; to: 16; source: _panel.parentRadius; onUserSet: (v) => { _panel.parentRadius = v } }
                    }
                    ColorPick { label: "Row color"; swatch: _panel.colorParent; target: "parent" }
                }
                FoldSection {
                    title: "Action Row"
                    open: _panel.openChild
                    onToggled: (v) => { _panel.openChild = v }
                    RowLayout {
                        Label { text: "Height"; color: Style.fg; Layout.fillWidth: true }
                        TrackSpin { objectName: "appearance_childHeight"; from: 24; to: 80; source: _panel.childHeight; onUserSet: (v) => { _panel.childHeight = v } }
                    }
                    RowLayout {
                        Label { text: "Indent past parent"; color: Style.fg; Layout.fillWidth: true }
                        TrackSpin { objectName: "appearance_childIndent"; from: 0; to: 160; source: _panel.childIndent; onUserSet: (v) => { _panel.childIndent = v } }
                    }
                    Label { text: "Padding"; color: Style.fgMuted; font.pixelSize: Style.dp(11) }
                    PadFields {
                        padKey: "childPad"
                        shape: _panel.childPadShape
                        size: _panel.childPad
                        padTop: _panel.childPadTop
                        padRight: _panel.childPadRight
                        padBottom: _panel.childPadBottom
                        padLeft: _panel.childPadLeft
                        onEdited: (shape, size, padTop, padRight, padBottom, padLeft) => {
                            _panel.childPadShape = shape
                            _panel.childPad = size
                            _panel.childPadTop = padTop
                            _panel.childPadRight = padRight
                            _panel.childPadBottom = padBottom
                            _panel.childPadLeft = padLeft
                        }
                    }
                    RowLayout {
                        Label { text: "Corner radius"; color: Style.fg; Layout.fillWidth: true }
                        TrackSpin { objectName: "appearance_childRadius"; from: 0; to: 16; source: _panel.childRadius; onUserSet: (v) => { _panel.childRadius = v } }
                    }
                    ColorPick { label: "Row color"; swatch: _panel.colorChild; target: "child" }
                }
                FoldSection {
                    title: "Text"
                    open: _panel.openText
                    onToggled: (v) => { _panel.openText = v }
                    RowLayout {
                        Label { text: "Parent text size"; color: Style.fg; Layout.fillWidth: true }
                        TrackSpin { objectName: "appearance_parentFont"; from: 10; to: 22; source: _panel.parentFont; onUserSet: (v) => { _panel.parentFont = v } }
                    }
                    RowLayout {
                        Label { text: "Group text size"; color: Style.fg; Layout.fillWidth: true }
                        TrackSpin { objectName: "appearance_groupFont"; from: 10; to: 22; source: _panel.groupFont; onUserSet: (v) => { _panel.groupFont = v } }
                    }
                    FlagBox { text: "Bold names"; source: _panel.parentBold; onUserSet: (v) => { _panel.parentBold = v } }
                    RowLayout {
                        Label { text: "Action name size"; color: Style.fg; Layout.fillWidth: true }
                        TrackSpin { objectName: "appearance_childFont"; from: 9; to: 20; source: _panel.childFont; onUserSet: (v) => { _panel.childFont = v } }
                    }
                    RowLayout {
                        Label { text: "Action target size"; color: Style.fg; Layout.fillWidth: true }
                        TrackSpin { objectName: "appearance_targetFont"; from: 9; to: 20; source: _panel.targetFont; onUserSet: (v) => { _panel.targetFont = v } }
                    }
                    ColorPick { label: "Text color"; swatch: _panel.colorText; target: "text" }
                    ColorPick { label: "Muted text"; swatch: _panel.colorMuted; target: "muted" }
                    ColorPick { label: "Action target"; swatch: _panel.colorActionTarget; target: "actionTarget" }
                }
                FoldSection {
                    title: "Selection"
                    open: _panel.openSelection
                    onToggled: (v) => { _panel.openSelection = v }
                    ColorPick { label: "Fill of a selected row"; swatch: _panel.colorSelected; target: "selected" }
                    ColorPick { label: "Line around a selected row"; swatch: _panel.colorSelectBorder; target: "selectBorder" }
                }
            }
        }

        RowLayout {
            spacing: Style.dp(6)
            Button {
                actionId: _panel.actionKey + ".appearance.reset"
                Layout.fillWidth: true
                Layout.preferredHeight: Style.dp(44)
                text: "Reset\nAppearance"
                onClicked: _panel.reset()
                contentItem: Text {
                    text: parent.text
                    color: Style.onColor
                    font.pixelSize: Style.dp(12)
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
                background: Rectangle {
                    implicitHeight: Style.dp(44)
                    color: parent.down ? Style.dangerPressed : (parent.hovered ? Style.dangerBright : Style.danger)
                    border.width: Style.dp(1)
                    border.color: parent.hovered ? Style.dangerTextSoft : Style.dangerHover
                }
            }
            Button {
                actionId: _panel.actionKey + ".appearance.save"
                Layout.fillWidth: true
                Layout.preferredHeight: Style.dp(44)
                text: "Save\nAppearance"
                highlighted: true
                onClicked: _panel.save()
                contentItem: Text {
                    text: parent.text
                    color: Style.onColor
                    font.pixelSize: Style.dp(12)
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
            }
            // Device Bindings only: the shown look for every device.
            Button {
                actionId: _panel.actionKey + ".appearance.applyToAll"
                objectName: "applyAppearanceAll"
                visible: _panel.scopeKey.length > 0
                Layout.fillWidth: true
                Layout.preferredHeight: Style.dp(44)
                text: "Apply to all\ndevices"
                highlighted: true
                onClicked: _panel.applyToAll()
                ToolTip.visible: hovered
                ToolTip.text: "Use this look for every device on Device Bindings"
                contentItem: Text {
                    text: parent.text
                    color: Style.onColor
                    font.pixelSize: Style.dp(12)
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
            }
            // Device Bindings only: another device's look (or the shared
            // one) shown here, not saved.
            Button {
                id: _copyButton
                actionId: _panel.actionKey + ".appearance.copyFrom"
                objectName: "copyAppearanceFrom"
                visible: _panel.scopeKey.length > 0
                Layout.fillWidth: true
                Layout.preferredHeight: Style.dp(44)
                text: "Copy from\ndevice…"
                highlighted: true
                onClicked: _copyMenu.popup(_copyButton, 0, _copyButton.height)
                ToolTip.visible: hovered
                ToolTip.text: "Loads another device's look here. It isn't saved until you choose Save Appearance."
                contentItem: Text {
                    text: parent.text
                    color: Style.onColor
                    font.pixelSize: Style.dp(12)
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
                ThemedMenu {
                    id: _copyMenu
                    objectName: "copyAppearanceMenu"
                    property var choices: []
                    // Filled before ThemedMenu checks its rows (it hides rows added later).
                    beforeShow: function() { choices = _panel.copyChoices() }
                    Instantiator {
                        model: _copyMenu.choices
                        delegate: ThemedMenuItem {
                            required property var modelData
                            actionId: _panel.actionKey + ".appearance.copyFrom"
                            text: modelData.label
                            onTriggered: _panel.copyFrom(modelData.scope, modelData.label)
                        }
                        onObjectAdded: (index, object) => _copyMenu.insertItem(index, object)
                        onObjectRemoved: (index, object) => _copyMenu.removeItem(object)
                    }
                }
            }
        }
    }

    component FoldSection: ColumnLayout {
        id: fold
        property string title: ""
        property bool open: false
        signal toggled(bool value)
        default property alias body: _body.data
        Layout.fillWidth: true
        spacing: Style.dp(4)
        Component.onCompleted: { if (_panel._sections) _panel._sections[title] = fold }

        Rectangle {
            Layout.fillWidth: true
            height: Style.dp(26)
            color: Style.bgRaised
            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: Style.dp(8)
                anchors.rightMargin: Style.dp(8)
                spacing: Style.dp(6)
                Label {
                    text: fold.open ? "\u25BC" : "\u25B6"
                    color: Style.fg
                    font.pixelSize: Style.dp(10)
                }
                Label {
                    text: fold.title
                    color: Style.fg
                    font.pixelSize: Style.dp(11)
                    font.bold: true
                    Layout.fillWidth: true
                }
            }
            MouseArea {
                property string actionId: _panel.actionKey + ".appearance.section.toggle"
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: fold.toggled(!fold.open)
            }
        }
        ColumnLayout {
            id: _body
            visible: fold.open
            Layout.fillWidth: true
            spacing: Style.dp(4)
        }
    }

    component TrackSpin: SpinBox {
        property int source: 0
        signal userSet(int value)
        editable: true
        Component.onCompleted: value = source
        onSourceChanged: if (value !== source) value = source
        onValueModified: userSet(value)
    }

    component FlagBox: CheckBox {
        id: _flag
        actionId: _panel.actionKey + ".appearance.flag"
        property bool source: false
        signal userSet(bool value)
        Component.onCompleted: {
            checked = source
            // Named by its section (the fold it sits in) and its text.
            var fold = parent ? parent.parent : null
            if (_panel._flags)
                _panel._flags[(fold && fold.title ? fold.title : "") + "/" + text] = _flag
        }
        onSourceChanged: if (!pressed) checked = source
        onClicked: userSet(checked)
    }

    component AlignPick: RowLayout {
        id: _alignRow
        property string source: "left"
        signal userSet(string value)
        readonly property var values: ["left", "center", "right"]
        Layout.fillWidth: true
        Label { text: "Alignment"; color: Style.fg; Layout.preferredWidth: Style.dp(70) }
        ComboBox {
            id: _alignBox
            objectName: _alignRow.objectName + "Box"
            Layout.fillWidth: true
            model: ["Left", "Center", "Right"]
            Component.onCompleted: currentIndex = Math.max(0, _alignRow.values.indexOf(_alignRow.source))
            onActivated: _alignRow.userSet(_alignRow.values[currentIndex])
        }
        onSourceChanged: _alignBox.currentIndex = Math.max(0, _alignRow.values.indexOf(_alignRow.source))
    }

    // A labelled drop-down; source and userSet are the chosen index.
    component ChoicePick: RowLayout {
        id: _choiceRow
        property string label: ""
        property var choices: []
        property int source: 0
        signal userSet(int index)
        Layout.fillWidth: true
        Label { text: _choiceRow.label; color: Style.fg; Layout.preferredWidth: Style.dp(150) }
        ComboBox {
            id: _choiceBox
            objectName: "appearanceChoice_" + _choiceRow.label.replace(/[^A-Za-z0-9]+/g, "")
            Layout.fillWidth: true
            model: _choiceRow.choices
            Component.onCompleted: currentIndex = _choiceRow.source
            onActivated: _choiceRow.userSet(currentIndex)
        }
        onSourceChanged: _choiceBox.currentIndex = source
    }

    component PadFields: ColumnLayout {
        property string padKey: "pad"
        property string shape: "box"
        property int size: 8
        property int padTop: 0
        property int padRight: 8
        property int padBottom: 0
        property int padLeft: 8
        signal edited(string shape, int size, int padTop, int padRight, int padBottom, int padLeft)
        onShapeChanged: if (_shapePick) _shapePick.currentIndex = _shapePick.pick(shape)
        Layout.fillWidth: true
        spacing: Style.dp(4)

        RowLayout {
            Label { text: "Shape"; color: Style.fg; Layout.preferredWidth: Style.dp(70) }
            ComboBox {
                id: _shapePick
                objectName: "appearance_" + padKey + "Shape"
                Layout.fillWidth: true
                model: ["Same on all sides", "Each side"]
                function pick(value) { return value === "sides" ? 1 : 0 }
                Component.onCompleted: currentIndex = pick(shape)
                onActivated: {
                    if (currentIndex === 0)
                        edited("box", size, size, size, size, size)
                    else
                        edited("sides", size, padTop, padRight, padBottom, padLeft)
                }
            }
        }
        RowLayout {
            visible: shape !== "sides"
            Label { text: "Size"; color: Style.fg; Layout.fillWidth: true }
            TrackSpin { objectName: "appearance_" + padKey + "Size"; from: 0; to: 48; source: size; onUserSet: (v) => { edited("box", v, v, v, v, v) } }
        }
        RowLayout {
            visible: shape === "sides"
            Label { text: "Top"; color: Style.fg; Layout.fillWidth: true }
            TrackSpin { objectName: "appearance_" + padKey + "Top"; from: 0; to: 48; source: padTop; onUserSet: (v) => { edited("sides", size, v, padRight, padBottom, padLeft) } }
        }
        RowLayout {
            visible: shape === "sides"
            Label { text: "Right"; color: Style.fg; Layout.fillWidth: true }
            TrackSpin { objectName: "appearance_" + padKey + "Right"; from: 0; to: 48; source: padRight; onUserSet: (v) => { edited("sides", size, padTop, v, padBottom, padLeft) } }
        }
        RowLayout {
            visible: shape === "sides"
            Label { text: "Bottom"; color: Style.fg; Layout.fillWidth: true }
            TrackSpin { objectName: "appearance_" + padKey + "Bottom"; from: 0; to: 48; source: padBottom; onUserSet: (v) => { edited("sides", size, padTop, padRight, v, padLeft) } }
        }
        RowLayout {
            visible: shape === "sides"
            Label { text: "Left"; color: Style.fg; Layout.fillWidth: true }
            TrackSpin { objectName: "appearance_" + padKey + "Left"; from: 0; to: 48; source: padLeft; onUserSet: (v) => { edited("sides", size, padTop, padRight, padBottom, v) } }
        }
    }

    component ColorPick: RowLayout {
        property string label: ""
        property color swatch: Style.bgCard
        property string target: ""
        Layout.fillWidth: true
        Label {
            text: label
            color: Style.fg
            wrapMode: Text.WordWrap
            Layout.preferredWidth: Style.dp(150)
            Layout.maximumWidth: Style.dp(160)
        }
        Button {
            actionId: _panel.actionKey + ".appearance.color.choose"
            Layout.fillWidth: true
            text: "Choose\u2026"
            onClicked: { _panel._colorTarget = target; _colorDlg.selectedColor = swatch; _colorDlg.open() }
            background: Rectangle { color: swatch; border.color: Style.line; border.width: 1; radius: 3 }
            // Dark text on a light swatch, white on a dark one.
            contentItem: Label { text: parent.text; color: swatch.hslLightness > 0.6 ? Style.onLight : Style.onColor; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter }
        }
        // Back to the colour that follows Dark mode.
        Button {
            actionId: _panel.actionKey + ".appearance.color.default"
            readonly property string setName: _panel.userColourOf(target)
            visible: setName.length > 0
            enabled: visible && _panel[setName].length > 0
            text: "Default"
            onClicked: _panel[setName] = ""
        }
    }

    function numVal(v, d) {
        var n = Number(v)
        return (v === undefined || v === null || v === "" || isNaN(n)) ? d : n
    }

    function alignVal(v) {
        return (v === "center" || v === "right") ? v : "left"
    }

    function displayPayload() {
        return {
            "rowSpacing": rowSpacing,
            "groupInside": groupInside,
            "parentAlign": parentAlign,
            "parentWidthPct": parentWidthPct,
            "childAlign": childAlign,
            "childWidthPct": childWidthPct,
            "groupSpacing": groupSpacing,
            "listPadShape": listPadShape,
            "listPad": listPad,
            "listPadTop": listPadTop,
            "listPadRight": listPadRight,
            "listPadBottom": listPadBottom,
            "listPadLeft": listPadLeft,
            "groupPadShape": groupPadShape,
            "groupPad": groupPad,
            "groupPadTop": groupPadTop,
            "groupPadRight": groupPadRight,
            "groupPadBottom": groupPadBottom,
            "groupPadLeft": groupPadLeft,
            "groupRadius": groupRadius,
            "colorGroup": colorGroupSet,
            "parentHeight": parentHeight,
            "parentPadShape": parentPadShape,
            "parentPad": parentPad,
            "parentPadTop": parentPadTop,
            "parentPadRight": parentPadRight,
            "parentPadBottom": parentPadBottom,
            "parentPadLeft": parentPadLeft,
            "parentRadius": parentRadius,
            "colorParent": colorParentSet,
            "parentIndent": parentIndent,
            "childHeight": childHeight,
            "childIndent": childIndent,
            "childPadShape": childPadShape,
            "childPad": childPad,
            "childPadTop": childPadTop,
            "childPadRight": childPadRight,
            "childPadBottom": childPadBottom,
            "childPadLeft": childPadLeft,
            "childRadius": childRadius,
            "colorChild": colorChildSet,
            "showChildren": showChildren,
            "showSummary": showSummary,
            "summaryFont": summaryFont,
            "parentFont": parentFont,
            "groupFont": groupFont,
            "childFont": childFont,
            "targetFont": targetFont,
            "colorActionTarget": colorActionTargetSet,
            "parentBold": parentBold,
            "colorText": colorTextSet,
            "colorMuted": colorMutedSet,
            "colorSelected": colorSelectedSet,
            "colorSelectBorder": colorSelectBorderSet,
            "colorBorder": colorBorderSet,
            "caretSize": caretSize,
            "colorCaret": colorCaretSet,
            "gripWidth": gripWidth,
            "gripHeight": gripHeight,
            "gripRadius": gripRadius,
            "colorGrip": colorGripSet,
            "showLiveBars": showLiveBars,
            "showLeds": showLeds,
            "colorLive": colorLiveSet,
            "showBindings": showBindings,
            "bindingsWordSize": bindingsWordSize,
            "bindingsWordColor": bindingsWordColorSet,
            "bindingsNumberSize": bindingsNumberSize,
            "bindingsNumberMono": bindingsNumberMono,
            "bindingsNumberColor": bindingsNumberColorSet,
            "bindingsBrackets": bindingsBrackets,
            "bindingTargetSize": bindingTargetSize,
            "bindingTargetMono": bindingTargetMono,
            "bindingTargetTextColor": bindingTargetTextColorSet,
            "bindingTargetBgColor": bindingTargetBgColorSet,
            "bindingTargetBorderColor": bindingTargetBorderColorSet,
            "bindingTargetBorderWidth": bindingTargetBorderWidth,
            "bindingTargetRounded": bindingTargetRounded,
            "bindingTargetRadius": bindingTargetRadius,
            "bindingTargetSpacing": bindingTargetSpacing,
            "groupControlsByType": groupControlsByType,
            "groupBindingsByType": groupBindingsByType,
            "groupNoBindings": groupNoBindings,
            "groupOutputNotFound": groupOutputNotFound,
            "groupOutputDevices": groupOutputDevices,
            "groupActionTypes": groupActionTypes,
            "groupCustomNames": groupCustomNames,
            "groupOtherModes": groupOtherModes,
            "groupWrapDetails": groupWrapDetails,
            "groupHideEmpty": groupHideEmpty,
            "rowActionTypes": rowActionTypes,
            "rowOutputNotFound": rowOutputNotFound,
            "rowOtherModes": rowOtherModes,
            "rowSystemName": rowSystemName,
            "rowHasCondition": rowHasCondition,
            "rowNoBindings": rowNoBindings,
            "rowWrapDetails": rowWrapDetails
        }
    }

    function applyDisplay(v) {
        if (!v)
            return
        rowSpacing = numVal(v.rowSpacing, 4)
        groupInside = numVal(v.groupInside, 0)
        parentAlign = alignVal(v.parentAlign)
        parentWidthPct = Math.max(20, Math.min(100, numVal(v.parentWidthPct, 100)))
        childAlign = alignVal(v.childAlign)
        childWidthPct = Math.max(20, Math.min(100, numVal(v.childWidthPct, 100)))
        groupSpacing = numVal(v.groupSpacing, 0)
        listPadShape = v.listPadShape || "sides"
        listPad = numVal(v.listPad, 0)
        listPadTop = numVal(v.listPadTop, 0)
        listPadRight = numVal(v.listPadRight, 0)
        listPadBottom = numVal(v.listPadBottom, 0)
        listPadLeft = numVal(v.listPadLeft, 0)
        groupPadShape = v.groupPadShape || "sides"
        groupPad = numVal(v.groupPad, 0)
        groupPadTop = numVal(v.groupPadTop, 0)
        groupPadRight = numVal(v.groupPadRight, 8)
        groupPadBottom = numVal(v.groupPadBottom, 0)
        groupPadLeft = numVal(v.groupPadLeft, 8)
        groupRadius = numVal(v.groupRadius, 3)
        colorGroupSet = Helpers.userColour(v.colorGroup, "#27272A")
        parentHeight = numVal(v.parentHeight, 44)
        parentPadShape = v.parentPadShape || "sides"
        parentPad = numVal(v.parentPad, 0)
        parentPadTop = numVal(v.parentPadTop, 0)
        parentPadRight = numVal(v.parentPadRight, 8)
        parentPadBottom = numVal(v.parentPadBottom, 0)
        parentPadLeft = numVal(v.parentPadLeft, 24)
        parentRadius = numVal(v.parentRadius, 3)
        colorParentSet = Helpers.userColour(v.colorParent, "#18181B")
        parentIndent = numVal(v.parentIndent, 16)
        childHeight = numVal(v.childHeight, 32)
        childIndent = numVal(v.childIndent, 32)
        childPadShape = v.childPadShape || "sides"
        childPad = numVal(v.childPad, 0)
        childPadTop = numVal(v.childPadTop, 0)
        childPadRight = numVal(v.childPadRight, 8)
        childPadBottom = numVal(v.childPadBottom, 0)
        childPadLeft = numVal(v.childPadLeft, 0)
        childRadius = numVal(v.childRadius, 3)
        colorChildSet = Helpers.userColour(v.colorChild, "#18181B")
        showChildren = v.showChildren !== false
        showSummary = v.showSummary !== false
        summaryFont = numVal(v.summaryFont, 11)
        parentFont = numVal(v.parentFont, 13)
        groupFont = numVal(v.groupFont, 15)
        childFont = numVal(v.childFont, 13)
        targetFont = numVal(v.targetFont, 11)
        colorActionTargetSet = Helpers.userColour(v.colorActionTarget, "#A1A1AA")
        parentBold = v.parentBold !== false
        colorTextSet = Helpers.userColour(v.colorText, "#E4E4E7")
        colorMutedSet = Helpers.userColour(v.colorMuted, "#A1A1AA")
        colorSelectedSet = Helpers.userColour(v.colorSelected, "#1E3A5F")
        colorSelectBorderSet = Helpers.userColour(v.colorSelectBorder, "#3F3F46")
        colorBorderSet = Helpers.userColour(v.colorBorder, "#3F3F46")
        caretSize = numVal(v.caretSize, 18)
        colorCaretSet = Helpers.userColour(v.colorCaret, "#E4E4E7")
        gripWidth = numVal(v.gripWidth, 8)
        gripHeight = numVal(v.gripHeight, 18)
        gripRadius = numVal(v.gripRadius, 2)
        colorGripSet = Helpers.userColour(v.colorGrip, "#52525B")
        showLiveBars = v.showLiveBars !== false
        showLeds = v.showLeds !== false
        colorLiveSet = Helpers.userColour(v.colorLive, "#22C55E")
        showBindings = v.showBindings !== false
        bindingsWordSize = numVal(v.bindingsWordSize, 12)
        bindingsWordColorSet = colourVal(v.bindingsWordColor)
        bindingsNumberSize = numVal(v.bindingsNumberSize, 12)
        bindingsNumberMono = v.bindingsNumberMono !== false
        bindingsNumberColorSet = colourVal(v.bindingsNumberColor)
        bindingsBrackets = v.bindingsBrackets !== false
        bindingTargetSize = numVal(v.bindingTargetSize, 12)
        bindingTargetMono = v.bindingTargetMono !== false
        bindingTargetTextColorSet = colourVal(v.bindingTargetTextColor)
        bindingTargetBgColorSet = colourVal(v.bindingTargetBgColor)
        bindingTargetBorderColorSet = colourVal(v.bindingTargetBorderColor)
        bindingTargetBorderWidth = numVal(v.bindingTargetBorderWidth, 1)
        bindingTargetRounded = v.bindingTargetRounded !== false
        bindingTargetRadius = numVal(v.bindingTargetRadius, 5)
        bindingTargetSpacing = numVal(v.bindingTargetSpacing, 6)
        groupControlsByType = v.groupControlsByType !== false
        groupBindingsByType = v.groupBindingsByType !== false
        groupNoBindings = v.groupNoBindings === true
        groupOutputNotFound = v.groupOutputNotFound === true
        groupOutputDevices = v.groupOutputDevices === true
        groupActionTypes = v.groupActionTypes === true
        groupCustomNames = v.groupCustomNames === true
        groupOtherModes = v.groupOtherModes === true
        groupWrapDetails = v.groupWrapDetails === true
        groupHideEmpty = v.groupHideEmpty === true
        rowActionTypes = v.rowActionTypes === true
        rowOutputNotFound = v.rowOutputNotFound === true
        rowOtherModes = v.rowOtherModes === true
        rowSystemName = v.rowSystemName === true
        rowHasCondition = v.rowHasCondition === true
        rowNoBindings = v.rowNoBindings === true
        rowWrapDetails = v.rowWrapDetails === true
    }

    // A saved colour; "" (the theme's) when none was chosen.
    function colourVal(v) {
        return typeof v === "string" ? v : ""
    }

    function userColourOf(target) {
        var names = { group: "colorGroupSet", parent: "colorParentSet", child: "colorChildSet", actionTarget: "colorActionTargetSet", text: "colorTextSet", muted: "colorMutedSet", selected: "colorSelectedSet", selectBorder: "colorSelectBorderSet", border: "colorBorderSet", caret: "colorCaretSet", grip: "colorGripSet", live: "colorLiveSet", bindingsWord: "bindingsWordColorSet", bindingsNumber: "bindingsNumberColorSet", bindingTargetText: "bindingTargetTextColorSet", bindingTargetBg: "bindingTargetBgColorSet", bindingTargetBorder: "bindingTargetBorderColorSet" }
        return names[target] || ""
    }

    function applyDisplayDefaults() {
        rowSpacing = 4
        groupInside = 0
        parentAlign = "left"
        parentWidthPct = 100
        childAlign = "left"
        childWidthPct = 100
        groupSpacing = 0
        listPadShape = "sides"
        listPad = 0
        listPadTop = 0
        listPadRight = 0
        listPadBottom = 0
        listPadLeft = 0
        groupPadShape = "sides"
        groupPad = 0
        groupPadTop = 0
        groupPadRight = 8
        groupPadBottom = 0
        groupPadLeft = 8
        groupRadius = 3
        colorGroupSet = ""
        parentHeight = 44
        parentPadShape = "sides"
        parentPad = 0
        parentPadTop = 0
        parentPadRight = 8
        parentPadBottom = 0
        parentPadLeft = 24
        parentRadius = 3
        colorParentSet = ""
        parentIndent = 16
        childHeight = 32
        childIndent = 32
        childPadShape = "sides"
        childPad = 0
        childPadTop = 0
        childPadRight = 8
        childPadBottom = 0
        childPadLeft = 0
        childRadius = 3
        colorChildSet = ""
        showChildren = true
        showSummary = true
        summaryFont = 11
        parentFont = 13
        groupFont = 15
        childFont = 13
        targetFont = 11
        colorActionTargetSet = ""
        parentBold = true
        colorTextSet = ""
        colorMutedSet = ""
        colorSelectedSet = ""
        colorSelectBorderSet = ""
        colorBorderSet = ""
        caretSize = 18
        colorCaretSet = ""
        gripWidth = 8
        gripHeight = 18
        gripRadius = 2
        colorGripSet = ""
        showLiveBars = true
        showLeds = true
        colorLiveSet = ""
        resetBindings()
        resetGroupDetails()
        resetRowDetails()
        setAllSections(false)
    }

    // The Bindings section's Reset to defaults: this section only.
    function resetBindings() {
        bindingsWordSize = 12
        bindingsWordColorSet = ""
        bindingsNumberSize = 12
        bindingsNumberMono = true
        bindingsNumberColorSet = ""
        bindingsBrackets = true
        bindingTargetSize = 12
        bindingTargetMono = true
        bindingTargetTextColorSet = ""
        bindingTargetBgColorSet = ""
        bindingTargetBorderColorSet = ""
        bindingTargetBorderWidth = 1
        bindingTargetRounded = true
        bindingTargetRadius = 5
        bindingTargetSpacing = 6
    }

    // The Group details section's Reset to defaults: this section only.
    function resetGroupDetails() {
        groupControlsByType = true
        groupBindingsByType = true
        groupNoBindings = false
        groupOutputNotFound = false
        groupOutputDevices = false
        groupActionTypes = false
        groupCustomNames = false
        groupOtherModes = false
        groupWrapDetails = false
        groupHideEmpty = false
    }

    // The Row details section's Reset to defaults: this section only.
    function resetRowDetails() {
        showBindings = true
        rowActionTypes = false
        rowOutputNotFound = false
        rowOtherModes = false
        rowSystemName = false
        rowHasCondition = false
        rowNoBindings = false
        rowWrapDetails = false
    }

    function setAllSections(v) {
        openShown = v
        openHandles = v
        openList = v
        openRows = v
        openGroup = v
        openParent = v
        openChild = v
        openText = v
        openSelection = v
        openLive = v
        openBindings = v
        openGroupDetails = v
        openRowDetails = v
    }

    function rememberDisplay() {
        savedDisplay = JSON.stringify(displayPayload())
    }

    function dirty() {
        return savedDisplay.length > 0 && JSON.stringify(displayPayload()) !== savedDisplay
    }

    // Shows the scope's saved look; keys it doesn't have take their defaults.
    function _showLook(scope) {
        var v = {}
        try {
            v = JSON.parse(_place.listAppearanceFor(pageKey, scope))
        } catch (e) {
            v = {}
        }
        if (!v || typeof v !== "object" || Array.isArray(v) || Object.keys(v).length === 0)
            applyDisplayDefaults()
        else
            applyDisplay(v)
    }

    // Reads this page's setting.
    function load() {
        _showLook(scopeKey)
        rememberDisplay()
    }

    // "Copy from device…": the shared look, then every other device.
    function copyChoices() {
        var out = [{ label: "Shared Device Bindings look", scope: "" }]
        var list = scopeChoices || []
        for (var i = 0; i < list.length; ++i) {
            var scope = String(list[i].scope || "")
            if (scope.length && scope !== scopeKey)
                out.push({ label: String(list[i].label || ""), scope: scope })
        }
        return out
    }

    // Loads another look into the panel without saving: it shows at once
    // and counts as an unsaved change until Save Appearance.
    function copyFrom(scope, label) {
        _showLook(String(scope || ""))
        toastText = "Copied from " + label + ". Save Appearance to keep it."
        _savedToast.open()
    }

    function save() {
        _place.setListAppearanceFor(pageKey, scopeKey,
                                    JSON.stringify(displayPayload()))
        rememberDisplay()
        toastText = scopeKey.length ? "Saved for this device." : "Saved for this page."
        _savedToast.open()
    }

    // With a device: its defaults are saved as its own look, so it doesn't
    // fall back to the shared one.
    function reset() {
        applyDisplayDefaults()
        if (scopeKey.length) {
            _place.setListAppearanceFor(pageKey, scopeKey,
                                        JSON.stringify(displayPayload()))
            rememberDisplay()
        }
        toastText = "Appearance reset to the defaults."
        _savedToast.open()
    }

    // The shown look for every device: the shared look, device looks cleared.
    function applyToAll() {
        _place.applyListAppearanceToAll(pageKey, JSON.stringify(displayPayload()))
        rememberDisplay()
        toastText = "Saved for every device."
        _savedToast.open()
    }

    onScopeKeyChanged: load()

    function requestClose() {
        if (!dirty()) {
            _panel.closed()
            return
        }
        _displayGate.ask("You haven't saved your Appearance changes. If you close this panel, they'll be lost.")
    }

    ColorDialog {
        id: _colorDlg
        title: "Choose Color"
        onAccepted: {
            _panel[userColourOf(_colorTarget) || "colorParentSet"] = selectedColor.toString()
        }
    }

    DismissibleDialog {
        id: _displayGate
        onSaveChosen: {
            save()
            _panel.closed()
        }
        onDiscardChosen: {
            load()
            _panel.closed()
        }
    }

    Popup {
        id: _savedToast
        parent: Overlay.overlay
        anchors.centerIn: parent
        modal: true
        dim: true
        Overlay.modal: Rectangle { color: Style.dim }
        closePolicy: Popup.CloseOnPressOutside | Popup.CloseOnEscape
        padding: Style.dp(18)
        background: Rectangle {
            color: Style.bgRaised
            border.color: Style.lineStrong
            radius: Style.dp(6)
        }
        contentItem: Label {
            text: toastText
            color: Style.fgStrong
            font.pixelSize: Style.dp(14)
            horizontalAlignment: Text.AlignHCenter
        }
        Timer {
            id: _savedTimer
            interval: 1400
            onTriggered: _savedToast.close()
        }
        onOpened: _savedTimer.restart()
        onClosed: _savedTimer.stop()
    }

}
