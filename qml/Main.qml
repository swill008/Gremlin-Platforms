// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Dialogs
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Backend
import Gremlin.Base
import Gremlin.Device
import Gremlin.Profile
import Gremlin.Style
import Gremlin.UI

import Gremlin.Menus

import "helpers.js" as Helpers
import "window_registry.js" as Registry
import "main_commands.js" as MainCommands
import "open_ids.js" as OpenIds
import "action_bridge.js" as ActionBridge

ApplicationWindow {
    font.pixelSize: Style.fontSize

    // "* name" (the * means unsaved changes); the title bar shows
    // "Gremlin-Platforms R2 1.0.30 - * name" (window_plumbing/titles.rs, 01 S57).
    title: (profileDirty ? "* " : "") + (backend ? backend.windowTitle : "Untitled")

    // The window's code by job, one QtObject part each (they use its ids and
    // functions; the same method as the Device Mapping Editor's parts).
    MainDevices { id: _mainDevices }
    MainPanes { id: _mainPanes }
    MainConvert { id: _mainConvert }
    MainProfile { id: _mainProfile }
    MainQuit { id: _mainQuit }
    MainPlugins { id: _mainPlugins }
    MainSearch { id: _mainSearch }
    MainHelp { id: _mainHelp }
    MainWindows { id: _mainWindows }
    MainDevicePages { id: _mainPages }
    MainGoTo { id: _mainGoTo }
    MainProfileSave { id: _mainSave }
    MainRun { id: _mainRun }

    // Unsaved changes, checked while the window is in front (edits only
    // happen then) and right after a load or save (MainProfile.qml).
    property bool profileDirty: false
    Timer {
        interval: 1500
        repeat: true
        running: Qt.application.state === Qt.ApplicationActive
        onTriggered: _mainProfile.refreshProfileDirty()
    }
    Connections {
        target: backend
        function onWindowTitleChanged() { Qt.callLater(_mainProfile.refreshProfileDirty) }
        function onProfileChanged() { Qt.callLater(_mainProfile.refreshProfileDirty) }
        // A Logical Device edit (its file is saved with the profile, 04 S2).
        function onUnsavedChanged() { Qt.callLater(_mainProfile.refreshProfileDirty) }
    }

    // Unsaved profile edits a crash left (04 S94, MainProfile.qml).
    Connections {
        target: backend
        function onRecoveryOfferChanged() { Qt.callLater(_mainProfile.offerProfileRecovery) }
    }
    DismissibleDialog {
        id: _profileRecoveryGate
        objectName: "profileRecoveryGate"
        property string recoveryPath: ""
        onConfirmed: backend.restoreRecovery(recoveryPath)
        onDiscarded: backend.discardRecovery(recoveryPath)
    }
    // A setup imported as a new device, when a stick of its kind is plugged in
    // (03 S153). Looked for once the start's own questions had their turn.
    readonly property ImportedSetup _importedSetup:
        ModelFactory.create("ImportedSetup", _root, {})
    property bool _startAsked: false
    DialogImportedSetup {
        setups: _importedSetup
        windowShown: _root._startAsked && _root.visible && !_root.trayed
        running: !!(backend && backend.gremlinActive)
    }
    // When the window is narrower than the toolbar with captions, the buttons
    // show their icons only (the tooltips still name them; MainToolbar.qml).
    readonly property bool toolbarCompact: width < Math.ceil(_toolbar.widthFor(true))
    // The open page's item and its own controls for the bar (a page may
    // declare `property Component pageBar`; none means an empty bar).
    readonly property Item currentPageItem: {
        var loaders = [_pageHost.statusLoader, _pageHost.outputLoader, _pageHost.logicalLoader, _pageHost.oscPageLoader,
                       _pageHost.deviceBindingsPageLoader, _pageHost.keyboardPageLoader, _pageHost.xboxLoader]
        for (var i = 0; i < loaders.length; i++)
            if (loaders[i].visible && loaders[i].item)
                return loaders[i].item
        return null
    }
    readonly property Component currentPageBar:
        currentPageItem && currentPageItem.pageBar ? currentPageItem.pageBar : null
    // Never narrower than the toolbar with icons only or the bar under it
    // with the list narrowed (so Manage Modes stays in the window), and
    // never wider or taller than the screen.
    minimumWidth: Style.fitWidth(Math.max(Style.dp(1300), Math.ceil(_toolbar.widthFor(false)),
                                          Math.ceil(_modeBar.widthFor(false))), Screen)
    minimumHeight: Style.fitHeight(Style.dp(700), Screen)
    // WindowPlacement sets the saved or default size at startup.
    width: 1400
    height: 900
    // Made hidden and placed while hidden (_windowPlacement.restore below); the start shows it
    // once, in its saved state (start_steps.rs show_main_window; 01 S79, S194).
    visible: false
    id: _root

    property string lastSaveText: ""

    readonly property WindowPlacement _windowPlacement:
        WindowPlacement {}

    // Size and place are saved half a second after the window stops moving or
    // changing size, not only when it closes (01 S79: Exit, the tray's Exit and
    // a restart never reached the close handler). Tracking starts once the
    // saved place is restored.
    property bool _placementTracked: false
    Timer {
        id: _placementTimer
        interval: 500
        onTriggered: {
            if (_root._placementTracked && _root.visibility !== Window.Minimized
                    && _root.visibility !== Window.Hidden)
                _root._windowPlacement.save(_root)
        }
    }
    function _placementChanged() {
        if (_placementTracked)
            _placementTimer.restart()
    }
    onXChanged: _placementChanged()
    onYChanged: _placementChanged()
    onWidthChanged: _placementChanged()
    onHeightChanged: _placementChanged()
    onVisibilityChanged: _placementChanged()

    // Every way out (File > Exit, the tray's Exit, restart, update, the mapping
    // editor's quit) ends in the program's quit: one save there catches a move or
    // resize of the last 500 ms (17).
    Connections {
        target: Qt.application
        function onAboutToQuit() {
            if (_root._placementTracked && _root.visibility !== Window.Minimized
                    && _root.visibility !== Window.Hidden)
                _root._windowPlacement.save(_root)
        }
    }

    // The mode selector's list (the toolbar): kept with the window, which
    // lives for the app.
    readonly property ModeListModel _modeList:
        ModelFactory.create("ModeListModel", _root, {})

    // The commands that have a shortcut (main_commands.js).
    property var shortcutCommands: []

    // Hidden to the tray (rust_install.enter_tray, window_plumbing.cpp): the pages are
    // unloaded to give their memory back. The binding pages stay while they hold
    // unsaved display or Logical Device edits.
    property bool trayed: false
    property bool _keepConfigInTray: false
    readonly property bool _configLive: !trayed || _keepConfigInTray

    // For the control API (Backend.setCommandBridge): the main window's
    // commands, and running one by id as a menu click does.
    function _apiCommandList() {
        return Commands.all().filter(function(c) { return c.owner === "main" || c.owner === "plugins" })
            .map(function(c) {
                return { id: c.id, text: c.text, group: c.group || "", window: c.window === true,
                         optional: c.optional || [] }
            })
    }

    // id: the command's id; args: its arguments as JSON text, "" for none (only a command that
    // declares `optional` ones takes them). Answers true or false (whether it ran), or the
    // command's own {error, code} (the Binding Flow Editor's "no such control"), as
    // Commands.trigger answers it (13 S162).
    function _apiRunCommand(id, args) {
        var c = Commands.get(String(id))
        if (!c || (c.owner !== "main" && c.owner !== "plugins"))
            return false
        return Commands.trigger(String(id), undefined, args ? JSON.parse(String(args)) : undefined)
    }

    // For the control API (Backend.setOpenIdBridge, 13 S143): the page and editor open ids
    // (open_ids.js), kept apart from the commands; the menu, the shortcuts and the command
    // palette never read them. The run is given {id, args} as JSON text and answers true
    // once the page or editor shows.
    function _apiOpenIdList() {
        return OpenIds.list()
    }

    function _apiOpenIdRun(text) {
        return OpenIds.run(JSON.parse(String(text)))
    }

    function enterTray() {
        _keepConfigInTray = displayUnsaved()
        trayed = true
    }

    function leaveTray() {
        trayed = false
        _keepConfigInTray = false
    }

    // The start's last step (Response Times, 01 S205): the main window's first
    // painted frame ends "start.first_frame", which startup.rs marked at main, and
    // "startup.first_frame" (01 S230), which program.rs marked after this file loaded.
    // A window started hidden (the tray) paints nothing: the step is given up.
    function _timeFirstFrame() {
        if (typeof windowTrace === "undefined" || !windowTrace)
            return
        // After the program has shown the window (it does, before the event loop runs).
        Qt.callLater(function() {
            if (!_root.visible) {
                windowTrace.responseDrop("start.first_frame", "")
                windowTrace.responseDrop("startup.first_frame", "")
                return
            }
            var painted = function() {
                _root.frameSwapped.disconnect(painted)
                windowTrace.responseSince("start.first_frame", "")
                windowTrace.responseSince("startup.first_frame", "")
            }
            _root.frameSwapped.connect(painted)
        })
    }

    Component.onCompleted: () => {
        _timeFirstFrame()
        if (backend) {
            Style.isDarkMode = backend.useDarkMode
        }
        Commands.defineAll(MainCommands.commandList(), "main")
        _pluginsModel.refresh()
        _mainPlugins.refreshPluginCommands()
        _mainPlugins.refreshPluginNotices()
        shortcutCommands = Commands.withShortcuts()
        // The control API lists and runs these commands by id, through the
        // same Commands.trigger the menus and the palette use.
        if (backend) {
            backend.setCommandBridge(_apiCommandList, _apiRunCommand)
            backend.setOpenIdBridge(_apiOpenIdList, _apiOpenIdRun)
        }
        // The action list (13 S118-S119): this window's token first, so its own and its
        // pages' actions have an owner; action.list opens a closed tool window by its
        // title or key through MainCommands.openWindowByName.
        _actions = Commands.openWindow(_root, "main")
        Commands.setWindowOpener(MainCommands.openWindowByName)
        // The User actions row of Trace (01 S227): the shared controls report a use to it.
        Commands.setUserTrace(UserTrace)
        if (backend)
            backend.setActionBridge(ActionBridge.apiActionList, ActionBridge.apiActionRun)
        _windowPlacement.restore(_root)
        Qt.callLater(function() { _placementTracked = true })
        refreshSourceModuleCount()
        // Tool windows reach the main window through Helpers.
        Helpers.setMainWindow(_root)
        _helpLinksBridge = { check: _mainHelp.linkCheck, reveal: _mainHelp.linkReveal }
        Style.helpLinks = _helpLinksBridge
        Qt.callLater(_mainProfile.offerProfileRecovery)
        Qt.callLater(offerHidHideFinish)
        Qt.callLater(function() { _root._startAsked = true })
        Qt.callLater(declareMainActions)
    }

    Component.onDestruction: () => {
        Commands.closeWindow(String(_actions))
        if (Style.helpLinks === _helpLinksBridge)
            Style.helpLinks = null
    }

    // Help's "Open ›" and "Show me ›" links (01 S139, D-01-HELP-LINKS) are
    // checked and shown by MainHelp.qml. Options' settings by label, without
    // opening Options (findSetting ignores case; a repeated label also
    // matches with its group).
    property var _helpLinksBridge: null
    readonly property ConfigSectionModel _helpOptionLabels: ConfigSectionModel {}

    U.Universal.theme: Style.theme
    color: Style.background

    property string configTitleName: ""
    // Moves when a card's shown name may have changed (the user's name for
    // a device, 10 S7): the Device Bindings page title reads it afresh.
    property int namesRev: 0

    function configTitleShown() {
        return namesRev, _moduleModel.shownName(uiState ? String(uiState.currentDevice || "") : "",
                                                configTitleName)
    }
    onConfigTitleNameChanged: {
        syncOutputView()
        Qt.callLater(syncDeviceBindingsPage)
    }
    property string configDirection: ""
    property int sourceModuleCount: 0
    property int destModuleCount: 0
    // The Output View's Appearance panel, open or closed per device. The
    // Device Bindings, Keyboard, Logical and OSC pages keep their own.
    property bool outputViewPanel: true
    property bool _panelReady: false
    property string _panelDevice: ""

    function rememberDisplayPanel() {
        if (!_panelReady || configDirection !== "dest")
            return
        var id = _panelDevice.length ? _panelDevice : _mainDevices.panelDeviceId()
        if (!id.length)
            return
        _windowPlacement.setDisplayPanelOpen("output", id, outputViewPanel)
    }

    function refreshDestBound() {
        if (_pageHost.title.destBound)
            _pageHost.title.destBound.text = _moduleModel.boundLine(configTitleName)
    }
    // Module Setup: one at a time, also kept in the shared window list.
    property var configureWin: null
    onConfigureWinChanged: Registry.track("DialogConfigureModule.qml", configureWin)

    readonly property ModuleListModel _moduleModel:
        ModuleListModel {}

    function openLogicalDevice() { return _mainPages.openLogicalDevice() }

    // Counts the card list's reloads, so a binding that asks for a card follows
    // a device being plugged in or out.
    property int _cardsRev: 0
    Connections {
        target: _moduleModel
        function onModelReset() { ++_root._cardsRev }
    }

    function _cardForGuid(guid) {
        var want = _mainDevices.plainGuid(guid)
        if (!want.length)
            return null
        var rev = _cardsRev
        var card = _moduleModel ? _moduleModel.cardForGuid(String(guid)) : null
        return card && card.guid ? card : null
    }

    // The open Device Bindings page follows its device when that changes
    // without a card click (02 S33, 05 S105; MainDevices.qml).
    Connections {
        target: uiState
        function onDeviceChanged() { Qt.callLater(_mainDevices.followShownDevice) }
        function onTabChanged() { Qt.callLater(_mainDevices.followShownDevice) }
    }

    property var _afterDisplayLeave: null

    function leaveDisplayThen(next) {
        _afterDisplayLeave = next
        continueDisplayLeave()
    }

    // The joystick Device Bindings page (05 S121-S131).
    function deviceBindingsPane() {
        return _pageHost.deviceBindingsPageLoader.item
    }

    function syncOutputView() {
        var view = _pageHost.outputLoader.item
        if (!view)
            return
        view.guid = uiState ? uiState.currentDevice : ""
        view.deviceName = configTitleName
    }

    // The Device Bindings page shows the open device under its module name.
    function syncDeviceBindingsPage() {
        var page = _pageHost.deviceBindingsPageLoader.item
        if (!page || !uiState || uiState.currentTab !== "physical")
            return
        var guid = String(uiState.currentDevice || "")
        if (page.guid !== guid || page.deviceName !== configTitleName)
            page.setDevice(guid, configTitleName)
    }

    // Tools > OSC Monitor (09 S138): the OSC page with its Monitor shown.
    property bool _oscMonitorWanted: false

    function openOscMonitor() { return _mainPages.openOscMonitor() }

    function continueDisplayLeave() {
        var output = _mainPanes.outputPane()
        if (output)
            output.leaveMessage = _quitPending ? "You haven't saved your Appearance changes. If you quit now, they'll be lost." : ""
        var pages = _mainPanes.leavePages()
        for (var i = 0; i < pages.length; ++i) {
            var page = pages[i]
            if (page && page.hasUnsaved && page.hasUnsaved()) {
                page.requestLeave()
                return
            }
        }
        var next = _afterDisplayLeave
        _afterDisplayLeave = null
        if (next)
            next()
    }

    // Box settings with changes not applied ask Save / Discard / Cancel before Load, New and
    // Quit (05 S26); Cancel stays where it was and nothing after it runs. With nothing open it
    // goes on at once. Page switches never ask.
    function askBoxSettings(proceed) {
        var editor = Helpers.windowOf("WindowBindingFlowEditor.qml")
        if (editor && typeof editor.guardSettings === "function")
            editor.guardSettings(proceed)
        else
            proceed()
    }

    function toggleRun() { return _mainRun.toggleRun() }

    function cancelDisplayLeave() {
        _afterDisplayLeave = null
        _oscMonitorWanted = false
        if (_quitPending) {
            _quitPending = false
            if (backend)
                backend.setRestartOnExit(false)
            if (updater)
                updater.setInstallOnExit(false)
        }
    }

    // Unsaved Output View display options.
    function displayUnsaved() {
        var pages = _mainPanes.leavePages()
        for (var i = 0; i < pages.length; ++i) {
            var page = pages[i]
            if (page && page.hasUnsaved && page.hasUnsaved())
                return true
        }
        return false
    }

    function openDeviceBindingsForCard(card) { return _mainPages.openDeviceBindingsForCard(card) }

    function refreshSourceModuleCount() {
        var slugs = _moduleModel ? _moduleModel.pileLeaders("source") : []
        sourceModuleCount = slugs ? slugs.length : 0
        slugs = _moduleModel ? _moduleModel.pileLeaders("dest") : []
        destModuleCount = slugs ? slugs.length : 0
    }

    // The list under the title: offered on a device's page when there is more than one.
    // The list holds the input devices, Keyboard, OSC and the Logical Device, so it is
    // offered on every one of their pages.
    readonly property bool deviceListOffered:
        (configDirection === "source" || configDirection === "logical") && sourceModuleCount > 0
    property var _deviceChoices: []
    property string _deviceChoiceCurrent: ""

    function openDeviceListData() { return _mainPages.openDeviceListData() }

    function openDeviceList() { return _mainPages.openDeviceList() }

    function chooseDevice(card) { return _mainPages.chooseDevice(card) }

    function chooseDeviceByName(name) { return _mainPages.chooseDeviceByName(name) }

    function toggleVjoyViewer() { return _mainWindows.toggleVjoyViewer() }

    function toggleOutputAppearance() {
        var output = _mainPanes.outputPane()
        if (outputViewPanel && output && output.requestClose) {
            output.requestClose()
            return
        }
        outputViewPanel = !outputViewPanel
        rememberDisplayPanel()
    }

    // The action owner of this window's own actions (the token Commands.openWindow
    // gave) or of one of its pages: "<token>/<page>".
    property var _actions: ""
    // The owner a box shown in this window (the driver prompt) or an Options row adds
    // its own actions under (as DialogOptions gives it).
    readonly property string actionOwner: String(_actions)
    function pageOwner(page) {
        return page ? String(_actions) + "/" + page : String(_actions)
    }
    // Pages and the controls of this window run their own declared action
    // from a click, so a click and an action cannot drift (13 S119).
    function runOwnAction(id, args) {
        return Commands.runOwn(_actions, id, args || {})
    }
    function declarePageActions(page, specs) {
        Commands.defineActions(pageOwner(page), specs)
    }
    function removePageActions(page) {
        Commands.removeOwner(pageOwner(page))
    }
    function declareMainActions() {
        Commands.defineActions(pageOwner(""), MainCommands.actionList())
    }

    function showPage(pageKey) { return _mainPages.showPage(pageKey) }

    function cycleDeviceBindings(step) { return _mainPages.cycleDeviceBindings(step) }

    function cycleOutput(step) { return _mainPages.cycleOutput(step) }

    // 03 S159: the Home vJoy card's Claim link runs the same claim step as the Output View's
    // Claim button (ModuleClaimedInputModel.claimNotClaimed), on the card's vJoy.
    readonly property ModuleClaimedInputModel _homeClaim: ModuleClaimedInputModel {}
    function claimUnclaimedForCard(card) { return _mainPages.claimUnclaimedForCard(card) }

    function openOutputViewForCard(card) { return _mainPages.openOutputViewForCard(card) }

    function openDeviceBindingsForFocus() { return _mainPages.openDeviceBindingsForFocus() }

    function openConfigureModule(direction, card, opener) { return _mainWindows.openConfigureModule(direction, card, opener) }

    // Module Setup for another device, asked for while the open one asks
    // about its unsaved changes: {from, direction, card}.
    property var _setupRequest: null

    function pairingForCard(card) { return _mainWindows.pairingForCard(card) }

    function openXboxSetup() { return _mainWindows.openXboxSetup() }

    function openDrivers(finishHidHide) { return _mainWindows.openDrivers(finishHidHide) }

    // At start: a HidHide update waiting for its second half (06 S186).
    // The Rust DriversModel (Gremlin.Backend); it lives as long as this window.
    readonly property DriversModel _driversAtStart: DriversModel {}

    function offerHidHideFinish() { return _mainWindows.offerHidHideFinish() }

    function openXboxOutputView() { return _mainWindows.openXboxOutputView() }

    function closeWorkRoom() { return _mainPages.closeWorkRoom() }

    function closeDeletedDevice(card) { return _mainWindows.closeDeletedDevice(card) }

    function requestNewProfile() { return _mainSave.requestNewProfile() }

    function saveCurrentProfile() { return _mainSave.saveCurrentProfile() }

    function openSaveAs() { return _mainSave.openSaveAs() }

    function saveProfileThen(action) { return _mainSave.saveProfileThen(action) }

    function saveProfileChecked(path, then, onCancel) {
        return _mainSave.saveProfileChecked(path, then, onCancel)
    }

    function cancelQuitRequest() { return _mainSave.cancelQuitRequest() }

    function deviceMappingEditorWindow() { return _mainWindows.deviceMappingEditorWindow() }

    function openDeviceMappingEditorForCard(card) { return _mainWindows.openDeviceMappingEditorForCard(card) }

    function openTool(spec) { return _mainWindows.openTool(spec) }

    // The Plugins window's list and the Plugins menu's (15 S3, S4). One model for both, so a
    // plugin enabled in the window shows in the menu at once.
    readonly property PluginsModel _pluginsModel: PluginsModel {
        onChanged: _mainPlugins.refreshPluginCommands()
        onNoticesChanged: _mainPlugins.refreshPluginNotices()
    }
    // [{id, name}] of the plugins that are on, in the order the menu lists them.
    property var enabledPlugins: []

    // Plugin notices (15 S4, gripe list 2 item 14): the plugins' lines for the footer and
    // Health's Plugins part, from _pluginsModel.noticesJson ([{id, pluginId, plugin, level, text}],
    // oldest first). The user's choice 2026-12-19 is pending: whether they add to the red
    // number of the Health button. One switch: false = the red number stays bindings only.
    readonly property bool pluginNoticesInRedNumber: false
    property var pluginNotices: []
    readonly property var newestPluginNotice: pluginNotices.length > 0
        ? pluginNotices[pluginNotices.length - 1] : null

    function openDeviceLibrary(deviceName, guid, action) {
        return _mainWindows.openDeviceLibrary(deviceName, guid, action)
    }

    function libraryAction(action, target) { return _mainWindows.libraryAction(action, target) }

    function makeToolWindow(spec, properties) { return _mainWindows.makeToolWindow(spec, properties) }

    function openToolWith(spec, properties) { return _mainWindows.openToolWith(spec, properties) }

    function openOptionsPage(id) { return _mainWindows.openOptionsPage(id) }

    function loadRecent(file) { return _mainSave.loadRecent(file) }

    function fileNameOf(path) {
        var text = String(path || "")
        var cut = Math.max(text.lastIndexOf("/"), text.lastIndexOf("\\"))
        return cut >= 0 ? text.slice(cut + 1) : text
    }

    function openBlankDeviceMappingEditor() { return _mainWindows.openBlankDeviceMappingEditor() }

    // ONE-TIME (OT-8): the update window for a file in the old layout (16 S279).
    function convertOne(path, then) { return _mainConvert.convertOne(path, then) }

    function sayOldLayout(path, host) { return _mainConvert.sayOldLayout(path, host) }

    // Loads a profile the person chose: an old-layout file goes to the update window first.
    function loadProfileByPerson(path) { return _mainConvert.loadByPerson(path) }

    // The Binding Flow Editor (16 S142): control "" shows the window as it was left;
    // otherwise shows that control. Answers "" or the editor's {error, code} object.
    function openBindingFlowEditor(device, control, mode) {
        return _mainWindows.openBindingFlowEditor(device, control, mode)
    }

    // The Action Library (16 S151): row "" shows the window as it was left; otherwise selects that row.
    // Answers "" or the window's {error, code} object.
    function openActionLibrary(row) {
        return _mainWindows.openActionLibrary(row)
    }

    function deviceMappingEditorNeedsLeave() { return _mainWindows.deviceMappingEditorNeedsLeave() }

    // Set once the quit has asked everything: the close the quit makes
    // then goes through onClosing without asking again or clearing a
    // restart or install.
    property bool _quitting: false

    function quitGremlin(restart, update) { return _mainSave.quitGremlin(restart, update) }

    property bool _quitPending: false

    function guardUnsavedChanges(action, quitting) { return _mainSave.guardUnsavedChanges(action, quitting) }

    function showSaveResult(ok, path) { return _mainSave.showSaveResult(ok, path) }

    // Debug › Tracing (main_commands.js): tracing on or off (D-01-TRACE).
    // The Rust TraceSwitch (Gremlin.Backend).
    readonly property TraceSwitch _tracing: TraceSwitch {}

    // Tools › Input Tester… (main_commands.js, D-02-INPUT-TESTER): starts
    // the separate tester program; a message when it can't.
    readonly property InputTesterLink _inputTesterLink:
        ModelFactory.create("InputTesterLink", _root, {})

    // The device's background picture (07 S157): draws it, hidden, when
    // devicePhotoMaker asks (device_photo_model.rs).
    DevicePhotoHost {}

    function openSearch(textOrQuery) { return _mainGoTo.openSearch(textOrQuery) }

    function searchDeviceName(guid) { return _mainGoTo.searchDeviceName(guid) }

    // Going to a Search result, by device kind (the card's page tab): one
    // entry per kind; a new kind of device adds its own (PLUG-IN POINT,
    // D-01-SEARCH-INDEX). Each takes (card, deviceGuid) and opens the
    // device's page; the card is null for the Logical Device.
    readonly property var goToHandlers: ({
        "logical": function(card, guid) { _mainDevices.openLogicalDeviceNow() },
        "physical": function(card, guid) { _mainDevices.openDeviceBindingsNow(card) },
        "keyboard": function(card, guid) { _mainDevices.openDeviceBindingsNow(card) },
        "osc": function(card, guid) { _mainDevices.openDeviceBindingsNow(card) },
        "xbox": function(card, guid) { _mainDevices.openDeviceBindingsNow(card) }
    })

    function goToSearchRow(row) { return _mainGoTo.goToSearchRow(row) }

    // A Search result (D-01-SEARCH): that mode, the device's own page
    // (Device Bindings, Keyboard, Logical Device or OSC) and its row shown
    // and flashed. The Search window stays open.
    property var _goTo: null

    function goToBinding(deviceGuid, mode, inputType, inputId, bindingIndex, title, deviceName) {
        return _mainGoTo.goToBinding(deviceGuid, mode, inputType, inputId, bindingIndex, title, deviceName)
    }


    // Waits for the page to load in the new mode, then shows the row; once
    // more a moment later, as a page shows its current input after loading.
    Timer {
        id: _goToTimer
        interval: 100
        repeat: true
        onTriggered: {
            var go = _root._goTo
            if (!go || ++go.tries > 50) {
                stop()
                _root._goTo = null
                return
            }
            var page = _root.currentPageItem
            if (!page || (go.mode.length && page.mode !== go.mode))
                return
            if (go.shown > 0 && go.tries < go.shown + 3)
                return
            var tree = _mainSearch.treeIn(page)
            if (!tree || !tree.showKey(go.key))
                return
            if (go.shown > 0) {
                stop()
                _root._goTo = null
                return
            }
            go.shown = go.tries
        }
    }

    function openInputTester() { return _mainWindows.openInputTester() }

    ErrorDialog {
        id: _errorDialog

        // Most errors are not fatal (an OSC port in use, a file that won't
        // load); the message says what happened.
        title: "Error"
    }

    // The load and other notices: the same box as the error box (108).
    ErrorDialog {
        id: _notificationDialog
    }

    // The one locked-while-running rule (B5a, 06 S13).
    readonly property EditLock _editLock: EditLock {}

    MainDialogs {
        id: _dialogs
        mainWindow: _root
    }

    HintsTooltip {
        id: _hintsTooltip

        hints: []
    }

    // The menu bar, shortcuts and command palette all come from one list of
    // commands (main_commands.js). Menus show only what can be used now.
    menuBar: MainMenuBar {
        mainWindow: _root
    }

    // A shortcut for each command that has one.
    Instantiator {
        model: _root.shortcutCommands
        delegate: Shortcut {
            required property var modelData
            sequence: modelData.shortcut
            onActivated: Commands.trigger(modelData.id, "shortcut")
        }
    }

    CommandPalette {
        id: _commandPalette
        owners: ["main", "plugins"]
    }

    header: ColumnLayout {
        spacing: 0

        MainToolbar {
            id: _toolbar
            mainWindow: _root
        }

        // After an update, when Show What's New after an update is on:
        // "Updated to <version>" with What's New, which opens the full list
        // with the new versions unfolded, and a close button (01 S183).
        WhatsNewBanner {
            id: _whatsNewBanner
            // ONE-TIME (OT-8): held while the Update your files window is open or the start
            // waits for it (01 S268): What's New shows after that window.
            // (_window and _waiting are MainConvert's private state, read as CONVWIN's W-12 says.)
            visible: shown && _mainConvert._window === null && !_mainConvert._waiting
            onOpenNotes: _root.openTool("WindowWhatsNew.qml")
        }

        // Under the toolbar on every page (01 S58a): Mode, its list and
        // Manage Modes always on the left, a divider, then the open page's
        // own controls (its pageBar, if it has one).
        MainModeBar {
            id: _modeBar
            mainWindow: _root
        }
    }

    footer: MainFooter {
        mainWindow: _root
    }

    BootstrapIcons {
        id: bsi
        resource: "qrc:///BootstrapIcons"
    }

    Connections {
        target: uiState

        function onDeviceChanged() {
            syncOutputView()
            Qt.callLater(_root.syncDeviceBindingsPage)
        }
        // The Device Bindings and Keyboard pages follow the mode themselves.
        function onModeChanged() {
            if (!uiState) {
                return
            }
            var logi = _mainPanes.logicalPane()
            if (logi)
                logi.setMode(uiState.currentMode)
            var osc = _mainPanes.oscPane()
            if (osc)
                osc.setMode(uiState.currentMode)
            _modeBar.selector.currentIndex = _modeBar.selector.find(uiState.currentMode)
        }
    }
    // backend.recentProfileFailed (B4's side of 04 Q15); ignored until the
    // backend has it.
    Connections {
        target: backend
        ignoreUnknownSignals: true
        function onRecentProfileFailed(path, why) { _mainProfile.offerForgetRecent(path, why) }
    }

    Connections {
        target: backend

        function onLastProfileFailed(path, why) {
            // ONE-TIME (OT-8): an old-layout profile gets the update window's answer, not
            // Forget It (16 Q69).
            if (_mainConvert.lastProfileFailed(path, why))
                return
            _dialogs.lastProfileGate.confirmThen(
                "Last Profile Didn't Open",
                "The profile used last didn't open:\n" + path + "\n\n" + why
                + "\n\nA new, empty profile is open instead. Forget this profile, so it "
                + "isn't opened at start or listed under Recent? The file itself stays.",
                "Forget It",
                function() { backend.forgetProfile(path) })
            _dialogs.lastProfileGate.cancelText = "Keep"
        }

        function onQuitRequested() {
            _root.quitGremlin()
        }

        function onRestartRequested() {
            _root.quitGremlin(true)
        }

        function onSaveNoted(text) {
            _root.lastSaveText = text
        }
    }
    Connections {
        target: updater

        function onOfferUpdate() {
            Helpers.createComponent("DialogUpdate.qml")
        }

        function onInstallRequested() {
            _root.quitGremlin(false, true)
        }
    }
    Connections {
        target: signal

        function onConfigChanged() {
            if (backend) {
                Style.isDarkMode = backend.useDarkMode
            }
        }

        function onShowError(message, details) {
            _errorDialog.text = message
            _errorDialog.detailedText = details
            _errorDialog.open()
        }

        function onShowNotification(title, message) {
            _notificationDialog.title = title
            _notificationDialog.text = message
            _notificationDialog.open()
        }

        // Options' OSC line: OSC's Module Setup, as its card opens it
        // (D-09-OSC-FILE).
        function onOpenOscModuleSetup() {
            var card = _cardForGuid(uiState ? uiState.oscDeviceGuid : "")
            if (card && card.slug)
                _root.openConfigureModule("source", card)
        }

        // The OSC page's "Feedback settings…": OSC's Module Setup on that
        // tab (09 S154).
        function onOpenOscModuleSetupAt(tab) {
            onOpenOscModuleSetup()
            if (configureWin && configureWin.oscTab !== undefined) {
                configureWin.oscTab = ""
                configureWin.oscTab = String(tab || "")
            }
        }

        // A plugin's window asks to see one of its bindings (15 S19): the same
        // path as Search's Open. `json` is {device, deviceName, mode, inputType,
        // inputId, bindingIndex, title}.
        function onGoToBindingAt(json) {
            var r
            try {
                r = JSON.parse(String(json || ""))
            } catch (e) {
                return
            }
            if (!r)
                return
            _mainHelp.front()
            goToBinding(r.device, r.mode, r.inputType, r.inputId, r.bindingIndex,
                        r.title, r.deviceName)
        }

        // OSC Setup's Feedback tab "Edit on the OSC page" (09 S154).
        function onOpenOscPage() {
            if (!uiState)
                return
            var card = _cardForGuid(uiState.oscDeviceGuid) || _moduleModel.cardMap("osc")
            if (card)
                _root.openDeviceBindingsForCard(card)
        }
    }

    onClosing: (close) => {
        _windowPlacement.save(_root)
        if (_quitting)
            return
        if (backend)
            backend.setRestartOnExit(false)
        if (updater)
            updater.setInstallOnExit(false)
        // Same order as File > Exit: tool windows, panels, then the profile,
        // then quit.
        if (_mainQuit.toolWindowWithUnsavedWork()) {
            close.accepted = false
            _mainQuit.stopQuitForToolWindow()
            return
        }
        if (displayUnsaved() || (backend && backend.profileContainsUnsavedChanges)) {
            close.accepted = false
            quitGremlin(false)
            return
        }
        if (deviceMappingEditorNeedsLeave()) {
            _mainQuit.offerDeviceMappingEditorLeaveThenQuit()
            close.accepted = false
            return
        }
        // An open Binding Flow Editor asks about its box settings first (05 S26).
        if (Helpers.windowOf("WindowBindingFlowEditor.qml")) {
            close.accepted = false
            quitGremlin(false)
            return
        }
        // Nothing to ask: the X quits the program, the same as File > Exit,
        // also while a tool window (they have no parent) is open (01 Q1).
        _quitting = true
        Qt.quit()
    }

    MainPageHost {
        id: _pageHost
        mainWindow: _root
    }
}
