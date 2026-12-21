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
import "device_library_open.js" as DeviceLibraryOpen
import "help_links.js" as HelpLinks
import "control_menu.js" as ControlMenu
import "action_bridge.js" as ActionBridge

ApplicationWindow {
    font.pixelSize: Style.fontSize

    // "* name" (the * means unsaved changes); the title bar shows
    // "Gremlin-Platforms R2 1.0.30 - * name" (window_plumbing/titles.rs, 01 S57).
    title: (profileDirty ? "* " : "") + (backend ? backend.windowTitle : "Untitled")

    // Unsaved changes, checked while the window is in front (edits only
    // happen then) and right after a load or save. The cheap check: it
    // rebuilds the profile only after an edit (04 Q19); the questions use
    // the exact profileContainsUnsavedChanges.
    property bool profileDirty: false
    function refreshProfileDirty() {
        profileDirty = !!(backend && backend.profileLooksUnsaved)
    }
    Timer {
        interval: 1500
        repeat: true
        running: Qt.application.state === Qt.ApplicationActive
        onTriggered: refreshProfileDirty()
    }
    Connections {
        target: backend
        function onWindowTitleChanged() { Qt.callLater(refreshProfileDirty) }
        function onProfileChanged() { Qt.callLater(refreshProfileDirty) }
        // A Logical Device edit (its file is saved with the profile, 04 S2).
        function onUnsavedChanged() { Qt.callLater(refreshProfileDirty) }
    }

    // Unsaved profile edits a crash left (04 S94): Restore / Discard /
    // Not now, as the Device Mapping Editor's Autosave. Not now keeps the copy for the
    // next open of the profile.
    function offerProfileRecovery() {
        if (!backend || typeof backend.takeRecoveryOffer !== "function")
            return
        var offer = backend.takeRecoveryOffer()
        if (!offer || offer.name === undefined)
            return
        _profileRecoveryGate.recoveryPath = String(offer.path || "")
        var when = String(offer.savedAt || "").replace("T", " at ")
        _profileRecoveryGate.choose("Unsaved Edits Found",
                                    "The profile " + offer.name + " has edits" + (when.length ? " from " + when : "")
                                    + " that you never saved, probably because the program closed unexpectedly.

"
                                    + "Restore opens them, and you save to keep them. Discard deletes them.",
                                    "Restore", "Discard")
        _profileRecoveryGate.cancelText = "Not now"
    }
    Connections {
        target: backend
        function onRecoveryOfferChanged() { Qt.callLater(offerProfileRecovery) }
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
    visible: true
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
                return { id: c.id, text: c.text, group: c.group || "", window: c.window === true }
            })
    }

    function _apiRunCommand(id) {
        var c = Commands.get(id)
        if (!c || (c.owner !== "main" && c.owner !== "plugins"))
            return false
        return Commands.trigger(id)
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
    // painted frame ends "start.first_frame", which startup.rs marked at main.
    // A window started hidden (the tray) paints nothing: the step is given up.
    function _timeFirstFrame() {
        if (typeof windowTrace === "undefined" || !windowTrace)
            return
        // After the program has shown the window (it does, before the event loop runs).
        Qt.callLater(function() {
            if (!_root.visible) {
                windowTrace.responseDrop("start.first_frame", "")
                return
            }
            var painted = function() {
                _root.frameSwapped.disconnect(painted)
                windowTrace.responseSince("start.first_frame", "")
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
        refreshPluginCommands()
        refreshPluginNotices()
        shortcutCommands = Commands.withShortcuts()
        // The control API lists and runs these commands by id, through the
        // same Commands.trigger the menus and the palette use.
        if (backend)
            backend.setCommandBridge(_apiCommandList, _apiRunCommand)
        // The action list (13 S118-S119): this window's token first, so its own and its
        // pages' actions have an owner; action.list opens a closed tool window by its
        // title or key through _openWindowByName.
        _actions = Commands.openWindow(_root, "main")
        Commands.setWindowOpener(_openWindowByName)
        if (backend)
            backend.setActionBridge(ActionBridge.apiActionList, ActionBridge.apiActionRun)
        _windowPlacement.restore(_root)
        Qt.callLater(function() { _placementTracked = true })
        refreshSourceModuleCount()
        // Tool windows reach closeActionPanes() through Helpers.
        Helpers.setMainWindow(_root)
        Style.helpLinks = { check: _helpLinkCheck, reveal: _helpLinkReveal }
        Qt.callLater(offerProfileRecovery)
        Qt.callLater(offerHidHideFinish)
        Qt.callLater(function() { _root._startAsked = true })
        Qt.callLater(declareMainActions)
    }

    Component.onDestruction: () => {
        Commands.closeWindow(String(_actions))
        if (Style.helpLinks && Style.helpLinks.check === _helpLinkCheck)
            Style.helpLinks = null
    }

    // Help's "Open ›" and "Show me ›" links (01 S139, D-01-HELP-LINKS).
    // check(link) and reveal(link) return "" or why it can't be shown now.
    // Show me points without choosing: a menu drops down with the item
    // pulsing, a button pulses; nothing is triggered.

    // Visible text compared without "…", "&" or case.
    function _helpNorm(text) {
        return String(text || "").replace(/…/g, "").replace(/\.\.\./g, "")
                                 .replace(/&/g, "").trim().toLowerCase()
    }

    // Toolbar buttons by caption, tooltip and other names (Run and Stop
    // are one button).
    function _helpToolbarButton(name) {
        var want = _helpNorm(name)
        var buttons = _toolbar.buttons
        for (var i = 0; i < buttons.length; ++i) {
            var b = buttons[i]
            var names = [b.caption, b.tooltip]
            if (b === _toolbar.toggleButton)
                names = names.concat(["Run", "Stop", "Run the profile", "Stop the profile"])
            for (var j = 0; j < names.length; ++j)
                if (_helpNorm(names[j]) === want)
                    return b
        }
        return null
    }

    function _helpModeBarControl(name) {
        var want = _helpNorm(name)
        if (want === "" || want === "mode")
            return _modeBar.selector
        if (want === "manage modes")
            return _modeBar.manageModesButton
        return null
    }

    // A row of a menu: available now if shown and enabled; a submenu if it
    // has something in it.
    function _helpRowUsable(item) {
        if (item.subMenu) {
            if (typeof item.subMenu.compactNow === "function")
                item.subMenu.compactNow()
            return item.subMenu.enabled
                    && (typeof item.subMenu.hasShown !== "function" || item.subMenu.hasShown())
        }
        if (typeof item.refresh === "function")
            item.refresh()
        return item.shown !== false && item.enabled
    }

    // {chain: [menus], rows: [row in each menu], error} for a menu path:
    // chain[0] is the menu bar's menu, rows[k] the row picked in chain[k].
    function _helpMenuPath(parts) {
        var bar = _root.menuBar
        var path = parts.join("/")
        if (!bar || parts.length < 2)
            return { error: "No such menu item: " + path }
        var top = null
        var topIndex = -1
        for (var i = 0; i < bar.count; ++i) {
            var m = bar.menuAt(i)
            if (m && _helpNorm(m.title) === _helpNorm(parts[0])) {
                top = m
                topIndex = i
                break
            }
        }
        if (!top)
            return { error: "No such menu item: " + path }
        var chain = [top]
        var rows = []
        var menu = top
        for (var p = 1; p < parts.length; ++p) {
            var found = null
            for (var r = 0; r < menu.count; ++r) {
                var row = menu.itemAt(r)
                if (row && row.text !== undefined && _helpNorm(row.text) === _helpNorm(parts[p])) {
                    found = row
                    break
                }
            }
            if (!found)
                return { error: "No such menu item: " + path }
            rows.push(found)
            if (p < parts.length - 1) {
                if (!found.subMenu)
                    return { error: "No such menu item: " + path }
                menu = found.subMenu
                chain.push(menu)
            }
        }
        return { chain: chain, rows: rows, topIndex: topIndex, error: "" }
    }

    // Options' settings by label, without opening Options (findSetting
    // ignores case; a repeated label also matches with its group).
    readonly property ConfigSectionModel _helpOptionLabels: ConfigSectionModel {}

    function _helpLinkCheck(link) {
        var parsed = HelpLinks.parse(link)
        var parts = parsed.parts
        if (parsed.kind === "open") {
            var id = parts[0]
            if (!HelpLinks.isAllowedOpen(id) || !Commands.get(id))
                return "Help can't open this: " + id
            // Not enabled means that page is the one showing already:
            // reveal brings the main window to the front.
            return ""
        }
        if (parsed.kind !== "show" || !parts.length)
            return "Not a link to the program: " + link
        var rest = parts.slice(1)
        if (parts[0] === "menu") {
            var found = _helpMenuPath(rest)
            if (found.error)
                return found.error
            for (var k = 0; k < found.rows.length; ++k)
                if (!_helpRowUsable(found.rows[k]))
                    return rest.join(" › ") + " can't be used now."
            return ""
        }
        if (parts[0] === "toolbar")
            return _helpToolbarButton(rest.join("/")) ? "" : "No such toolbar button: " + rest.join("/")
        if (parts[0] === "modebar")
            return _helpModeBarControl(rest.join("/")) ? "" : "No such mode bar control: " + rest.join("/")
        if (parts[0] === "option") {
            var hit = _helpOptionLabels.findSetting(rest.join("/"))
            return hit && hit.length ? "" : "No such setting in Options: " + rest.join("/")
        }
        if (parts[0] === "optionpage")
            return HelpLinks.isOptionPage(rest.join("/")) ? "" : "No such page in Options: " + rest.join("/")
        if (parts[0] === "devicemappingeditor")
            return _helpDeviceMappingEditorTargets.indexOf(rest.join("/")) >= 0
                ? "" : "No such place in the Device Mapping Editor: " + rest.join("/")
        return "Not a link to the program: " + link
    }

    // What show:devicemappingeditor/<objectName> may point at in the Device
    // Mapping Editor window (07 S126, D-07-PLANES-FOLLOWUP Q1a); its revealForHelp shows
    // them. Known here so links check without the window open.
    // One per area (user 2026-10-11): each menu's title in the bar, the two
    // side panels, Properties, the Background banner and row.
    readonly property var _helpDeviceMappingEditorTargets: [
        "dmeMenuFile", "dmeMenuEdit", "dmeMenuView", "dmeMenuInsert", "dmeMenuArrange",
        "dmeMenuLeader", "dmeMenuFormat", "dmeMenuHelp",
        "chipsSide", "layersSide", "propsPanel", "dmeBgBanner", "dmeBgRow"]

    function _helpFront() {
        if (_root.visibility === Window.Minimized || !_root.visible)
            _root.showNormal()
        _root.raise()
        _root.requestActivate()
    }

    function _helpPulse(item) {
        var component = Qt.createComponent("Pulse.qml")
        return component.status === Component.Ready ? component.createObject(item) : null
    }

    // Scrolls a toolbar or page-bar flick so the control shows.
    function _helpScrollTo(item, flick) {
        if (!flick || !flick.interactive)
            return
        var at = item.mapToItem(flick.contentItem, 0, 0)
        if (at.x < flick.contentX)
            flick.contentX = at.x
        else if (at.x + item.width > flick.contentX + flick.width)
            flick.contentX = Math.min(flick.contentWidth - flick.width, at.x + item.width - flick.width)
    }

    function _helpLinkReveal(link) {
        var why = _helpLinkCheck(link)
        if (why !== "")
            return why
        var parsed = HelpLinks.parse(link)
        var parts = parsed.parts
        if (parsed.kind === "open") {
            if (!Commands.trigger(parts[0]))
                _helpFront()
            return ""
        }
        var rest = parts.slice(1)
        if (parts[0] === "option") {
            Commands.trigger("tools.options")
            var win = Helpers.windowOf("DialogOptions.qml")
            if (!win || typeof win.revealSetting !== "function")
                return "Options didn't open."
            return win.revealSetting(rest.join("/")) ? "" : "No such setting in Options: " + rest.join("/")
        }
        if (parts[0] === "optionpage") {
            Commands.trigger("tools.options")
            var options = Helpers.windowOf("DialogOptions.qml")
            if (!options || typeof options.showPage !== "function")
                return "Options didn't open."
            return options.showPage(rest.join("/")) ? "" : "No such page in Options: " + rest.join("/")
        }
        if (parts[0] === "devicemappingeditor") {
            // The window as it is, or opened blank (it picks a device).
            var map = deviceMappingEditorWindow()
            if (!map)
                openBlankDeviceMappingEditor()
            map = deviceMappingEditorWindow()
            if (!map || typeof map.revealForHelp !== "function")
                return "The Device Mapping Editor didn't open."
            return map.revealForHelp(rest.join("/"), _helpPulse)
        }
        _helpFront()
        if (parts[0] === "toolbar") {
            var button = _helpToolbarButton(rest.join("/"))
            _helpScrollTo(button, _toolbar.flick)
            _helpPulse(button)
            return ""
        }
        if (parts[0] === "modebar") {
            _helpPulse(_helpModeBarControl(rest.join("/")))
            return ""
        }
        // A menu: drop each menu down in turn, mark the last row and pulse
        // it. Nothing is chosen.
        var found = _helpMenuPath(rest)
        var bar = _root.menuBar
        var barItem = bar.itemAt(found.topIndex)
        found.chain[0].popup(barItem, 0, barItem.height)
        for (var k = 0; k < found.rows.length; ++k) {
            var menu = found.chain[k]
            var row = found.rows[k]
            for (var r = 0; r < menu.count; ++r)
                if (menu.itemAt(r) === row)
                    menu.currentIndex = r
            if (row.subMenu)
                row.subMenu.popup(row, row.width, 0)
            else
                _helpPulse(row)
        }
        return ""
    }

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

    function panelDeviceId() {
        var guid = uiState ? String(uiState.currentDevice || "") : ""
        if (guid.length)
            return guid
        return configTitleName
    }

    function applyDisplayPanel() {
        var id = panelDeviceId()
        _panelDevice = id
        _panelReady = false
        if (configDirection === "dest")
            outputViewPanel = id.length ? _windowPlacement.displayPanelOpen("output", id) : true
        _panelReady = true
    }

    function rememberDisplayPanel() {
        if (!_panelReady || configDirection !== "dest")
            return
        var id = _panelDevice.length ? _panelDevice : panelDeviceId()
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

    // The card's device name (its folder is found from it and its id).
    function cardDeviceName(card) {
        if (!card)
            return ""
        return card.rawName || card.name || ""
    }

    function openLogicalDeviceNow() {
        if (!uiState)
            return
        _panelReady = false
        configTitleName = "Logical Device"
        configDirection = "logical"
        refreshSourceModuleCount()
        uiState.setCurrentDevice(uiState.logicalDeviceGuid)
        uiState.setCurrentTab("logical")
        uiState.setCurrentRoom("configuration")
    }

    function openLogicalDevice() {
        if (uiState && uiState.currentRoom === "configuration" && uiState.currentTab === "logical")
            return
        // Home has no unsaved device pane. Do not wait on hidden leave dialogs.
        if (!uiState || uiState.currentRoom !== "configuration") {
            openLogicalDeviceNow()
            return
        }
        leaveDisplayThen(function() { openLogicalDeviceNow() })
    }

    function openDeviceBindingsNow(card) {
        if (!uiState || !card)
            return
        _panelReady = false
        _moduleModel.setFocus(card.slug)
        configTitleName = cardDeviceName(card)
        refreshDestBound()
        configDirection = card.direction || "source"
        uiState.setCurrentDevice(card.guid)
        uiState.setCurrentTab(card.tab || "physical")
        uiState.setCurrentRoom("configuration")
        applyDisplayPanel()
        refreshSourceModuleCount()
        // The page shows the new device at once, not after the deferred
        // sync (SHAKE-STRESS-09); the later call then changes nothing.
        syncDeviceBindingsPage()
    }

    // The device under the open Device Bindings page can change without a card
    // click: an unplugged stick with no module moves the page to the first
    // stick left, or to the Logical Device when none is (UIState, 02 S33); one
    // with a module keeps the page and any open action draft. The page then
    // belongs to that device: title, focused card, direction and panels
    // (05 S105).
    // Counts the card list's reloads, so a binding that asks for a card follows
    // a device being plugged in or out.
    property int _cardsRev: 0
    Connections {
        target: _moduleModel
        function onModelReset() { ++_root._cardsRev }
    }

    function _plainGuid(text) {
        return String(text || "").toUpperCase().replace(/[{}-]/g, "")
    }

    function _cardForGuid(guid) {
        var want = _plainGuid(guid)
        if (!want.length)
            return null
        var rev = _cardsRev
        var card = _moduleModel ? _moduleModel.cardForGuid(String(guid)) : null
        return card && card.guid ? card : null
    }

    function followShownDevice() {
        if (!uiState || uiState.currentRoom !== "configuration")
            return
        if (uiState.currentTab === "logical") {
            if (configDirection !== "logical") {
                _panelReady = false
                configTitleName = "Logical Device"
                configDirection = "logical"
            }
            return
        }
        if (uiState.currentTab !== "physical")
            return
        var card = _cardForGuid(uiState.currentDevice)
        if (!card || !card.slug)
            return
        var focused = _moduleModel.focusedCardMap()
        if (focused && focused.slug === card.slug && configTitleName === cardDeviceName(card))
            return
        openDeviceBindingsNow(card)
    }

    Connections {
        target: uiState
        function onDeviceChanged() { Qt.callLater(_root.followShownDevice) }
        function onTabChanged() { Qt.callLater(_root.followShownDevice) }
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

    function outputPane() {
        return _pageHost.outputLoader.item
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

    function logicalPane() {
        return _pageHost.logicalLoader.item
    }

    // The OSC page (09 S129): the Logical Device page's pane rules.
    function oscPane() {
        return _pageHost.oscPageLoader.item
    }

    // Tools > OSC Monitor (09 S138): the OSC page with its Monitor shown.
    property bool _oscMonitorWanted: false

    function openOscMonitor() {
        if (!uiState)
            return
        var card = _cardForGuid(uiState.oscDeviceGuid) || _moduleModel.cardMap("osc")
        var page = oscPane()
        if (page && uiState.currentRoom === "configuration" && uiState.currentTab === "osc") {
            page.showMonitor()
            return
        }
        _oscMonitorWanted = true
        if (card)
            openDeviceBindingsForCard(card)
    }

    // Each open page with unsaved edits asks in turn (Save / Discard /
    // Cancel); its leaveResolved() comes back here for the next one.
    function _leavePages() {
        var pages = [outputPane(), deviceBindingsPane(), keyboardPane(), logicalPane(), oscPane()]
        var out = []
        for (var i = 0; i < pages.length; ++i)
            out.push(_paneOf(pages[i]))
        return out
    }

    // What answers the leave / pane calls for a page: its shared ActionPane
    // (`property alias actionPane`), or the page itself (Output View).
    function _paneOf(page) {
        return page ? (page.actionPane || page) : null
    }

    function continueDisplayLeave() {
        var output = outputPane()
        if (output)
            output.leaveMessage = _quitPending ? "You haven't saved your Appearance changes. If you quit now, they'll be lost." : ""
        var pages = _leavePages()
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

    // The open action panes (Device Bindings, Keyboard, Logical Device and
    // OSC pages). Tools that change bindings behind a pane (Auto Mapping Tool
    // Create, History Restore, Device Pack import) close them first, or a
    // later OK would write the pane's old copy back (05 Q8,
    // D-05-DRAFT-OUTDATED).
    function _actionPanes() {
        var panes = []
        var all = [deviceBindingsPane(), keyboardPane(), logicalPane(), oscPane()]
        for (var i = 0; i < all.length; ++i)
            if (all[i])
                panes.push(_paneOf(all[i]))
        return panes
    }

    function _paneChanged(pane) {
        return typeof pane.paneHasChanges === "function" && !!pane.paneHasChanges()
    }

    // Closes a pane without saving (its draft is dropped).
    function _closeActionPane(pane) {
        if (typeof pane.closeActionPane === "function")
            pane.closeActionPane()
        else if (typeof pane.closePaneNow === "function")
            pane.closePaneNow()
    }

    // Closes the action panes, then calls then(). A pane with changes that
    // are not saved asks first: Discard closes them and goes on, Cancel
    // keeps them open and then() is not called.
    function closeActionPanes(then) {
        var panes = _actionPanes()
        var changed = false
        for (var i = 0; i < panes.length; ++i)
            changed = changed || _paneChanged(panes[i])
        var go = function() {
            var open = _actionPanes()
            for (var j = 0; j < open.length; ++j)
                _closeActionPane(open[j])
            if (typeof then === "function")
                then()
        }
        if (!changed) {
            go()
            return
        }
        _dialogs.actionPaneGate.confirmThen("Unsaved Changes",
                                    "You have unsaved changes in the action editor.",
                                    "Discard", go, null, true)
    }

    // Run (toolbar and tray). An action pane with changes asks first
    // ("Save or discard the open action first?", 06 Q6): the profile runs
    // as saved, and the panes are locked while it runs. Stop never asks.
    function toggleRun() {
        if (!backend)
            return
        if (_editLock.locked) {
            // Running: Stop never asks.
            backend.toggleActiveState()
            return
        }
        var panes = _actionPanes()
        var changed = false
        for (var i = 0; i < panes.length; ++i)
            changed = changed || _paneChanged(panes[i])
        if (!changed) {
            _closeActionPanesThenRun()
            return
        }
        // From the tray the window may be hidden: the question must show.
        if (!_root.visible)
            _root.show()
        _root.raise()
        _root.requestActivate()
        _dialogs.runGate.ask("Save or discard the open action first?")
    }

    function _closeActionPanesThenRun() {
        var open = _actionPanes()
        for (var j = 0; j < open.length; ++j)
            _closeActionPane(open[j])
        if (backend && !backend.gremlinActive)
            backend.toggleActiveState()
    }

    // Save in each pane with changes; false (the pane stays open and Run
    // waits) when one could not be saved, for example an unfinished action.
    function _saveChangedPanes() {
        var panes = _actionPanes()
        for (var i = 0; i < panes.length; ++i) {
            var pane = panes[i]
            if (!_paneChanged(pane))
                continue
            if (typeof pane.savePane !== "function" || !pane.savePane())
                return false
        }
        return true
    }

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

    // The Keyboard page (CF-Q7).
    function keyboardPane() {
        return _pageHost.keyboardPageLoader.item
    }

    // Unsaved Output View display options or an edited action pane on the
    // Device Bindings, Keyboard, Logical or OSC page.
    function displayUnsaved() {
        var pages = _leavePages()
        for (var i = 0; i < pages.length; ++i) {
            var page = pages[i]
            if (page && page.hasUnsaved && page.hasUnsaved())
                return true
        }
        return false
    }

    function openDeviceBindingsForCard(card) {
        if (!uiState || !card)
            return
        var name = cardDeviceName(card)
        var direction = card.direction || "source"
        if (uiState.currentRoom === "configuration" && configTitleName === name && configDirection === direction) {
            applyDisplayPanel()
            return
        }
        leaveDisplayThen(function() { openDeviceBindingsNow(card) })
    }

    function refreshSourceModuleCount() {
        var slugs = _moduleModel ? _moduleModel.pileLeaders("source") : []
        sourceModuleCount = slugs ? slugs.length : 0
        slugs = _moduleModel ? _moduleModel.pileLeaders("dest") : []
        destModuleCount = slugs ? slugs.length : 0
    }

    function moduleIndex(slugs, focus) {
        var index = 0
        for (var i = 0; i < slugs.length; ++i) {
            if (String(slugs[i]) === focus)
                return i
            var members = _moduleModel.pileMembers(slugs[i]) || []
            for (var m = 0; m < members.length; ++m) {
                if (String(members[m]) === focus)
                    return i
            }
        }
        return index
    }

    // The list under the title: offered on a device's page when there is more than one.
    // The list holds the input devices, Keyboard, OSC and the Logical Device, so it is
    // offered on every one of their pages.
    readonly property bool deviceListOffered:
        (configDirection === "source" || configDirection === "logical") && sourceModuleCount > 0
    property var _deviceChoices: []
    property string _deviceChoiceCurrent: ""

    function openDeviceListData() {
        if (!deviceListOffered)
            return false
        var list = deviceStepList("source")
        // The pile's leader stands for its members, as < and > count them.
        var current = "logical"
        if (configDirection !== "logical" && list.length)
            current = String(list[moduleIndex(list.map(function(e) { return e.slug }),
                                              String(_moduleModel.focusedSlug || ""))].slug)
        // The Logical Device is a choice here; < and > still step through the list only.
        if (!list.some(function(e) { return e.slug === "logical" }))
            list.push({ slug: "logical", card: null, label: "Logical Device" })
        _deviceChoices = list
        _deviceChoiceCurrent = current
        return true
    }

    function openDeviceList() {
        if (!openDeviceListData())
            return
        var anchor = _pageHost.title.configTitle.visible ? _pageHost.title.configTitle : _pageHost.title.deviceListArrow
        _pageHost.title.deviceMenu.popup(anchor, 0, anchor.height)
    }

    // The devices < and > step through, in their order (the Logical Device
    // page is a step of the input cycle, to-do 132), each named as the page
    // title names it (the user's name, 10 S7). The list under the title
    // shows these same entries (to-do 85).
    function deviceStepList(direction) {
        var slugs = _moduleModel ? (_moduleModel.pileLeaders(direction) || []) : []
        var list = []
        for (var i = 0; i < slugs.length; ++i) {
            var card = _moduleModel.cardMap(slugs[i])
            if (card && card.slug)
                list.push({ slug: String(slugs[i]), card: card,
                            label: _moduleModel.shownName(String(card.guid || ""), cardDeviceName(card)) })
        }
        return list
    }

    function cycleModules(direction, step) {
        var shown = configDirection === "logical" ? "source" : configDirection
        if (shown !== direction || !_moduleModel)
            return
        var list = deviceStepList(direction)
        if (list.length < 2)
            return
        var focus = configDirection === "logical" ? "logical"
                                                  : String(_moduleModel.focusedSlug || "")
        var index = moduleIndex(list.map(function(e) { return e.slug }), focus)
        openDeviceBindingsForCard(list[(index + step + list.length) % list.length].card)
    }

    // The device chosen in the list under the title.
    function chooseDevice(card) {
        if (!card)
            openLogicalDevice()
        else if (card.slug)
            openDeviceBindingsForCard(card)
    }

    // The same choice by the device's shown name (the action's row argument).
    function chooseDeviceByName(name) {
        if (!openDeviceListData())
            return
        var want = String(name).toLowerCase()
        for (var i = 0; i < _deviceChoices.length; ++i) {
            if (String(_deviceChoices[i].label).toLowerCase() === want) {
                chooseDevice(_deviceChoices[i].card)
                return
            }
        }
    }

    function toggleVjoyViewer() {
        Helpers.toggleComponent("DialogInputViewer.qml")
    }

    function toggleOutputAppearance() {
        var output = outputPane()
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

    // 13 S119: action.list {page} shows one of this window's pages first, as its own
    // menu command does; false when there is no such page (or it needs a device: an
    // Output View opens from its card's action).
    function showPage(pageKey) {
        switch (String(pageKey)) {
        case "home":
            closeWorkRoom()
            return true
        case "bindings":
            openDeviceBindingsForFocus()
            return true
        case "logical":
            openLogicalDevice()
            return true
        case "keyboard":
        case "osc": {
            var card = _moduleModel ? _moduleModel.cardMap(String(pageKey)) : null
            if (!card)
                return false
            openDeviceBindingsForCard(card)
            return true
        }
        case "xboxView": {
            var pad = _moduleModel ? _moduleModel.cardMap("xbox") : null
            if (!pad || !pad.slug)
                return false
            openXboxOutputView()
            return true
        }
        default:
            return false
        }
    }

    // The tool windows action.list may open (S119), by window key (S120); a name that is
    // not a key is matched against the commands' shown text.
    readonly property var _windowCommands: ({
        viewer: "tools.vjoyViewer", calibration: "tools.calibration", hidhide: "tools.hidhide",
        xboxSetup: "tools.xboxSetup", drivers: "tools.drivers", deviceInfo: "tools.deviceInfo",
        library: "tools.deviceLibrary", devicePack: "tools.devicePack",
        deviceMap: "tools.deviceMappingEditor", autoMapping: "tools.autoMappingTool",
        modes: "tools.manageModes", search: "tools.search", health: "tools.health",
        plugins: "plugins.window", screenSaver: "tools.screenSaverMode", history: "tools.history",
        options: "tools.options", liveLog: "debug.liveLog", help: "help.guide",
        update: "help.updates", whatsNew: "help.whatsNew", diagnostics: "help.diagnostics",
        about: "help.about"
    })
    function _openWindowByName(name) {
        var want = String(name || "").trim()
        var id = _windowCommands[want] || ""
        if (!id.length) {
            var fold = want.toLowerCase()
            for (var k in _windowCommands) {
                var text = String(Commands.textOf(_windowCommands[k]) || "")
                if (text.replace(/[\u2026.]+$/, "").trim().toLowerCase() === fold) {
                    id = _windowCommands[k]
                    break
                }
            }
        }
        return id.length > 0 && Commands.trigger(id)
    }

    function cycleDeviceBindings(step) {
        cycleModules("source", step)
    }

    function cycleOutput(step) {
        cycleModules("dest", step)
    }

    // 03 S159: the Home vJoy card's Claim link runs the same claim step as the Output View's
    // Claim button (ModuleClaimedInputModel.claimNotClaimed), on the card's vJoy.
    readonly property ModuleClaimedInputModel _homeClaim: ModuleClaimedInputModel {}
    function claimUnclaimedForCard(card) {
        if (!card)
            return
        _homeClaim.deviceName = String(card.rawName || card.name || "")
        _homeClaim.guid = String(card.guid || "")
        _homeClaim.claimNotClaimed()
    }

    function openOutputViewForCard(card) {
        openDeviceBindingsForCard(card)
    }

    // Menu commands act on the selected card (the Home page's focus).
    function openDeviceBindingsForFocus() {
        var card = _moduleModel.focusedCardMap()
        if (card && card.slug)
            openDeviceBindingsForCard(card)
        else if (uiState)
            uiState.setCurrentRoom("configuration")
    }

    // card: the card a card command came from; menu commands leave it out
    // and get the selected card.
    function openConfigureModule(direction, card) {
        if (!card || !card.slug)
            card = _moduleModel.focusedCardMap()
        // Tools > Output (Input) Module Setup on a card of the other kind
        // opens the first device of the asked kind: an input stick's
        // module must not be saved as an output module.
        if (direction && card && card.slug && (card.direction || "source") !== direction)
            card = _moduleModel.firstCardMap(direction)
        // The Xbox output has no Module Setup (it claims nothing), and nor
        // has the Logical Device (GL-146).
        if (card && (card.bus === "XInput" || card.tab === "xbox" || card.tab === "logical"))
            return
        if (direction && (!card || !card.slug))
            return
        var want = direction
        if (!want && card && card.direction === "dest")
            want = "dest"
        if (!want)
            want = "source"
        var name = card ? cardDeviceName(card) : ""
        var guid = card ? (card.guid || "") : ""
        if (configureWin) {
            var old = configureWin
            if (old.deviceName === name && old.deviceGuid === guid && old.direction === want) {
                old.raise()
                old.requestActivate()
                return
            }
            // Another device: the open window's controls and photo belong to
            // its own device, so close it (it asks about unsaved changes
            // first) and open a fresh one. If it stays open, the user is
            // answering that question; leave it in front and open the asked
            // one once it closes (Discard, or Save then OK). Cancel drops
            // the request (03 S40).
            _setupRequest = { "from": old, "direction": direction, "card": card }
            old.close()
            if (old.visible) {
                _dropSetupRequestOnCancel(old)
                old.raise()
                old.requestActivate()
                return
            }
            _setupRequest = null
            configureWin = null
        }
        // The one window Main.qml makes itself (the others are made by
        // helpers.js createHere): timed the same way (Response Times, 01 S205).
        var timing = typeof windowTrace !== "undefined" && windowTrace
        if (timing) {
            windowTrace.responseMark("window.first_frame", "Module Setup")
            windowTrace.responseBegin("window.open", "Module Setup")
        }
        try {
            _makeConfigureModule(want, name, guid, timing)
        } finally {
            if (timing)
                windowTrace.responseEnd("window.open")
        }
    }

    function _makeConfigureModule(want, name, guid, timing) {
        var comp = Qt.createComponent("DialogConfigureModule.qml")
        if (comp.status !== Component.Ready) {
            if (timing)
                windowTrace.responseDrop("window.first_frame", "Module Setup")
            console.log(comp.errorString())
            return
        }
        if (timing)
            windowTrace.responseBegin("window.create", "")
        var win = comp.createObject(_root, {
            "direction": want,
            "deviceName": name,
            "deviceGuid": guid,
            "moduleModel": _moduleModel
        })
        if (timing)
            windowTrace.responseEnd("window.create")
        if (!win) {
            if (timing)
                windowTrace.responseDrop("window.first_frame", "Module Setup")
            return
        }
        configureWin = win
        if (timing) {
            var painted = function() {
                win.frameSwapped.disconnect(painted)
                windowTrace.responseSince("window.first_frame", "Module Setup")
            }
            win.frameSwapped.connect(painted)
        }
        // Runs after the window's own onClosing: a close it held open (to
        // ask about unsaved changes) keeps it.
        win.closing.connect(function(close) {
            if (close && !close.accepted)
                return
            var next = (_root._setupRequest && _root._setupRequest.from === win) ? _root._setupRequest : null
            if (next)
                _root._setupRequest = null
            Qt.callLater(function() {
                if (_root.configureWin === win)
                    _root.configureWin = null
                win.destroy()
                if (next)
                    _root.openConfigureModule(next.direction, next.card)
            })
        })
        win.show()
        win.raise()
        win.requestActivate()
    }

    // Module Setup for another device, asked for while the open one asks
    // about its unsaved changes: {from, direction, card}.
    property var _setupRequest: null

    // Cancel on the open window's unsaved-changes question keeps it and
    // drops the request for the other device.
    function _dropSetupRequestOnCancel(win) {
        var parts = win.contentData || win.data || []
        for (var i = 0; i < parts.length; i++) {
            var gate = parts[i]
            if (!gate || !gate.visible || typeof gate.ask !== "function" || !gate.cancelled)
                continue
            var drop = function() {
                gate.cancelled.disconnect(drop)
                if (_root._setupRequest && _root._setupRequest.from === win)
                    _root._setupRequest = null
            }
            gate.cancelled.connect(drop)
            return
        }
    }

    // Opens (or brings forward) the card's viewer; it never closes one that
    // is already open (the toolbar's Toggle buttons do that). The Xbox
    // output's live pads are on its Output View.
    function pairingForCard(card) {
        if (!card)
            return
        if (card.bus === "XInput" || card.tab === "xbox" || card.slug === "xbox")
            openOutputViewForCard(card)
        else
            Helpers.createComponent("DialogInputViewer.qml")
    }

    // Xbox Setup (D-XBOX-PADS): the ViGEmBus check and how many Xbox pads
    // are on. From the Xbox card's menu, the palette and the Xbox Output
    // View's "Open Xbox Setup".
    function openXboxSetup() {
        return Helpers.createComponent("DialogXboxSetup.qml")
    }

    // Tools › Drivers (06 S185); finishHidHide opens it on the second half
    // of a HidHide update (06 S186).
    function openDrivers(finishHidHide) {
        return Helpers.createComponent("WindowDrivers.qml",
                                       { finishHidHideOnOpen: finishHidHide === true })
    }

    // At start: a HidHide update waiting for its second half (06 S186).
    // The Rust DriversModel (Gremlin.Backend); it lives as long as this window.
    readonly property DriversModel _driversAtStart: DriversModel {}

    function offerHidHideFinish() {
        if (!_driversAtStart.pendingHidHide)
            return
        var prompt = Helpers.createComponent("DialogDriverPrompt.qml", {
            title: "Finish the HidHide update, step 2 of 2",
            body: "The program will now install HidHide " + _driversAtStart.pendingVersion
                  + ". Windows will ask for administrator permission.",
            okText: "Install now",
            cancelText: "Later"
        })
        if (prompt)
            prompt.accepted.connect(function() { openDrivers(true) })
    }

    // The Xbox output's Output View (its card is always there).
    function openXboxOutputView() {
        var card = _moduleModel ? _moduleModel.cardMap("xbox") : null
        if (card && card.slug)
            openOutputViewForCard(card)
    }

    function closeWorkRoomNow() {
        if (!uiState)
            return
        _panelReady = false
        configTitleName = ""
        configDirection = ""
        uiState.setCurrentRoom("status")
        uiState.setCurrentTab("physical")
    }

    function closeWorkRoom() {
        leaveDisplayThen(function() { closeWorkRoomNow() })
    }

    function closeDeletedDevice(card) {
        var name = card ? String(card.rawName || card.name || "").trim() : ""
        var guid = card ? String(card.guid || "") : ""
        if (name && (configTitleName === name || (uiState && String(uiState.currentDevice || "") === guid)))
            closeWorkRoomNow()
        // Its windows close without asking: Save would write the deleted
        // device's module file again (07 Q7).
        var dropped = false
        var map = deviceMappingEditorWindow()
        if (map && (String(map.targetName || "") === name || String(map.targetGuid || "") === guid)) {
            dropped = deviceMappingEditorNeedsLeave()
            map._allowClose = true
            map.close()
        }
        var setup = configureWin
        if (setup && (String(setup.deviceName || "") === name || String(setup.deviceGuid || "") === guid)) {
            dropped = dropped || (typeof setup.hasUnsavedWork === "function" && setup.hasUnsavedWork())
            setup.allowClose = true
            setup.close()
        }
        if (dropped) {
            _notificationDialog.title = "Device Deleted"
            _notificationDialog.text = (name.length ? name : "The device") + " was deleted, so its open windows were closed without saving."
            _notificationDialog.open()
        }
    }

    // Same as opening a profile: asks only when there is something to lose,
    // and offers Save.
    // The open panes and drafts ask first, then the profile (01 S71), as
    // Load and Recent do.
    function requestNewProfile() {
        leaveDisplayThen(function() {
            guardUnsavedChanges(function() { backend.newProfile() }, false)
        })
    }

    function saveCurrentProfile() {
        if (!backend) {
            return
        }
        var fpath = backend.profilePath()
        if (fpath === "") {
            openSaveAs()
        } else {
            saveProfileChecked(fpath, function(ok) { showSaveResult(ok, fpath) })
        }
    }

    // File > Save As: never carries a follow-up left from an earlier quit.
    function openSaveAs() {
        _dialogs.saveProfileFileDialog.afterSave = null
        _dialogs.saveProfileFileDialog.afterSaveQuitting = false
        _dialogs.saveProfileFileDialog.open()
    }

    // Saves the profile to path, asking first when the save would leave
    // out unfinished actions (an action with an error is not written).
    // then(ok) runs after the save; onCancel when the user goes back to
    // finish them instead.
    function saveProfileChecked(path, then, onCancel) {
        var doSave = function() { then(backend.saveProfile(path)) }
        var unfinished = backend.unfinishedActions()
        if (!unfinished.length) {
            doSave()
            return
        }
        _dialogs.unfinishedGate.confirmThen("Unfinished Actions", unfinishedMessage(unfinished),
                                    "Save without them", doSave, onCancel || null, true)
    }

    function unfinishedMessage(list) {
        var shown = list.slice(0, 6).map(function(t) { return "• " + t }).join("\n")
        var more = list.length > 6 ? "\n…and " + (list.length - 6) + " more." : ""
        var head = list.length === 1 ? "1 action isn't finished. It" : list.length + " actions aren't finished. They"
        return head + " will be left out of the saved profile:\n\n" + shown + more
            + "\n\nCancel to go back and finish them."
    }

    // A quit (or restart, or update install) that waited on a save is
    // called off.
    function cancelQuitRequest() {
        if (backend)
            backend.setRestartOnExit(false)
        if (updater)
            updater.setInstallOnExit(false)
    }

    function deviceMappingEditorWindow() {
        return Helpers.windowOf("DialogDeviceMappingEditor.qml")
    }

    function openDeviceMappingEditorForCard(card) {
        var name = ""
        var guid = ""
        if (card) {
            name = String(card.rawName || card.name || "")
            guid = String(card.guid || "")
        }
        name = name.trim()
        if (!name.length)
            return
        var existing = deviceMappingEditorWindow()
        if (existing && existing.openForDevice) {
            existing.openForDevice(name, guid)
            existing.show()
            existing.raise()
            existing.requestActivate()
            return
        }
        Helpers.createComponent("DialogDeviceMappingEditor.qml", {
            "targetName": name,
            "targetGuid": guid
        })
    }

    // For the command list (main_commands.js), which keeps no window list of
    // its own (helpers.js keeps one list for the whole program).
    function openTool(spec) {
        Helpers.createComponent(spec)
    }

    // The Plugins window's list and the Plugins menu's (15 S3, S4). One model for both, so a
    // plugin enabled in the window shows in the menu at once.
    readonly property PluginsModel _pluginsModel: PluginsModel {
        onChanged: _root.refreshPluginCommands()
        onNoticesChanged: _root.refreshPluginNotices()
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
    function refreshPluginNotices() {
        var list = []
        try {
            list = JSON.parse(_pluginsModel.noticesJson)
        } catch (e) {
            list = []
        }
        pluginNotices = list
    }

    // One command per plugin that is on (plugin.open.<id>, owner "plugins"): the menu, the
    // Command Palette and the control API all read them from the one command list.
    function refreshPluginCommands() {
        var list = []
        try {
            list = JSON.parse(_pluginsModel.enabledList())
        } catch (e) {
            list = []
        }
        Commands.removeOwner("plugins")
        Commands.defineAll(list.map(function(p) {
            return { id: "plugin.open." + p.id, text: p.name, group: "Plugins", window: true,
                     keywords: "plugin",
                     run: function() { openPlugin(p.id) } }
        }), "plugins")
        // After the commands exist, so each menu item finds its command.
        enabledPlugins = list
    }

    // Opens a plugin's own window; a QML file that doesn't load says which file and line.
    function openPlugin(id) {
        var text = ""
        try {
            var r = JSON.parse(_pluginsModel.open(String(id)))
            if (r && r.ok === false)
                text = String(r.text || "")
        } catch (e) {
            text = "The plugin's window could not be opened."
        }
        if (text.length) {
            _notificationDialog.title = "Plugin"
            _notificationDialog.text = text
            _notificationDialog.open()
        }
    }

    // The Device Library window (10 S2), on a device and one of its
    // pages ("save", "copy", "swap", "output") or on nothing ("", "", "").
    function openDeviceLibrary(deviceName, guid, action) {
        DeviceLibraryOpen.openDeviceLibrary(String(deviceName || ""), String(guid || ""),
                                            String(action || ""))
    }

    // The Device Library's row menus (10 S15, S44), for target {name, guid,
    // slug} (device_library_open.js toMain): Home's Delete Device, Module
    // Setup, Device Mapping Editor, Show on Home, and Device Bindings (S80).
    // Returns a Result as JSON text.
    function libraryAction(action, target) {
        var name = String(target.name || "")
        var card = _moduleModel.cardMap(String(target.slug || ""))
        if (action === "deleteDevice") {
            var raw = _moduleModel.deleteDevice(name, String(target.guid || ""))
            try {
                if (JSON.parse(raw).ok)
                    _root.closeDeletedDevice(card && card.slug ? card : { "rawName": name, "guid": target.guid })
            } catch (err) {}
            return raw
        }
        if (action === "history") {
            // 10 S56: Tools > History on this device, card or not: its
            // module file's changes (as Module Setup's History, 08 Q15)
            // and the Device Library's changes that list it.
            var guid = String(target.guid || "")
            Helpers.createComponent("DialogHistory.qml", {
                "filter": JSON.stringify({ "ofDevice": {
                    "deviceId": String(_moduleModel.deviceIdFor(guid, name) || ""),
                    "guid": guid,
                    "name": name
                } }),
                "filterLabel": String(target.shown || name)
            })
            return JSON.stringify({ "ok": true })
        }
        if (action === "editBindings" && deviceKindOf(target.guid) === "logical") {
            openLogicalDevice()
            _comeToFront()
            return JSON.stringify({ "ok": true })
        }
        if (!card || !card.slug)
            return JSON.stringify({ "ok": false, "error": (target.shown || name) + " has no card on Home." })
        if (action === "moduleSetup")
            _root.openConfigureModule(card.direction === "dest" ? "dest" : "source", card)
        else if (action === "deviceMappingEditor")
            _root.openDeviceMappingEditorForCard(card)
        else if (action === "home")
            _root.showCardOnHome(card)
        else if (action === "editBindings") {
            openDeviceBindingsForCard(card)
            _comeToFront()
        } else
            return JSON.stringify({ "ok": false, "error": "Unknown action " + action })
        return JSON.stringify({ "ok": true })
    }

    function _comeToFront() {
        if (!_root.visible)
            _root.show()
        _root.raise()
        _root.requestActivate()
    }

    // Show on Home: the main window in front, on Home, with that card
    // selected and scrolled into view.
    function showCardOnHome(card) {
        if (uiState && uiState.currentRoom !== "status")
            uiState.setCurrentRoom("status")
        _moduleModel.setFocus(card.slug)
        _comeToFront()
        Qt.callLater(function() {
            var page = _pageHost.statusLoader.item
            var item = page && page.cardBySlug ? page.cardBySlug(card.slug) : null
            var flick = item ? item.parent : null
            while (flick && flick.contentY === undefined)
                flick = flick.parent
            if (!flick)
                return
            var at = item.mapToItem(flick.contentItem, 0, 0)
            if (at.y >= flick.contentY && at.y + item.height <= flick.contentY + flick.height)
                return
            var most = Math.max(0, flick.contentHeight - flick.height)
            flick.contentY = Math.min(most, Math.max(0, at.y - Style.dp(12)))
        })
    }

    // The same, with properties (Tools > History shows everything, even
    // when it is open on one device's changes).
    // Every tool window is made here (Helpers.createComponent from any window
    // calls this): its QML context and closing handler belong to this window,
    // which lives as long as the program, not to the window that opened it.
    function makeToolWindow(spec, properties) {
        return Helpers.createHere(spec, properties)
    }

    function openToolWith(spec, properties) {
        Helpers.createComponent(spec, properties)
    }

    // Options on one of its "This profile" pages (the palette's Options rows, 88).
    function openOptionsPage(id) {
        Commands.trigger("tools.options")
        var options = Helpers.windowOf("DialogOptions.qml")
        if (options && typeof options.showPage === "function")
            options.showPage(String(id))
    }

    // A Recent file that won't open (moved, deleted, damaged) offers
    // Forget It, as at start (04 Q15): backend.loadRecentProfile reports
    // it with recentProfileFailed instead of an error box.
    function loadRecent(file) {
        if (backend)
            leaveDisplayThen(function() {
                guardUnsavedChanges(function() {
                    if (typeof backend.loadRecentProfile === "function")
                        backend.loadRecentProfile(file)
                    else
                        backend.loadProfile(file)
                })
            })
    }

    function offerForgetRecent(path, why) {
        _dialogs.lastProfileGate.confirmThen(
            "Recent Profile Didn't Open",
            "This profile didn't open:\n" + path + "\n\n" + why
            + "\n\nForget it, so it isn't listed under Recent or opened at start? "
            + "The file itself stays.",
            "Forget It",
            function() { backend.forgetProfile(path) })
        _dialogs.lastProfileGate.cancelText = "Keep"
    }

    function fileNameOf(path) {
        var text = String(path || "")
        var cut = Math.max(text.lastIndexOf("/"), text.lastIndexOf("\\"))
        return cut >= 0 ? text.slice(cut + 1) : text
    }

    function openBlankDeviceMappingEditor() {
        var existing = deviceMappingEditorWindow()
        if (existing && existing.openBlank) {
            existing.openBlank()
            return
        }
        Helpers.createComponent("DialogDeviceMappingEditor.qml", {
            "targetName": "",
            "targetGuid": ""
        })
    }

    function deviceMappingEditorNeedsLeave() {
        var w = deviceMappingEditorWindow()
        if (!w)
            return false
        if (!w.editing)
            return false
        if (typeof w.isDirty !== "function")
            return false
        return w.isDirty()
    }

    function offerDeviceMappingEditorLeaveThenQuit() {
        var w = deviceMappingEditorWindow()
        if (!w)
            return false
        if (typeof w.requestLeaveForAppQuit === "function") {
            w.requestLeaveForAppQuit()
            return true
        }
        return false
    }

    function deactivateThenQuit() {
        if (deviceMappingEditorNeedsLeave()) {
            offerDeviceMappingEditorLeaveThenQuit()
            return
        }
        // Quitting stops a running profile once, in shutdown_cleanup.
        _quitting = true
        Qt.quit()
    }

    // Set once the quit has asked everything: the close the quit makes
    // then goes through onClosing without asking again or clearing a
    // restart or install.
    property bool _quitting: false

    // A tool window with unsaved work (Configure module, Calibration), or
    // null. Quitting would close it without its own Save question.
    function toolWindowWithUnsavedWork() {
        var wins = [configureWin, Helpers.windowOf("DialogCalibration.qml")]
        for (var i = 0; i < wins.length; i++) {
            var w = wins[i]
            if (w && w.visible && typeof w.hasUnsavedWork === "function" && w.hasUnsavedWork())
                return w
        }
        return null
    }

    // Brings that window forward and lets it ask about its unsaved work;
    // the quit stops there. True when there was one.
    function stopQuitForToolWindow() {
        var w = toolWindowWithUnsavedWork()
        if (!w)
            return false
        cancelQuitRequest()
        w.show()
        w.raise()
        w.requestActivate()
        w.close()
        return true
    }

    // restart: start Gremlin again once it has shut down. update: run the
    // downloaded installer once it has shut down. Any other quit clears both.
    function quitGremlin(restart, update) {
        if (stopQuitForToolWindow())
            return
        if (backend)
            backend.setRestartOnExit(!!restart)
        if (updater)
            updater.setInstallOnExit(!!update)
        // Panels and the Logical pane first, then the profile, then quit.
        _quitPending = true
        leaveDisplayThen(function() {
            _quitPending = false
            guardUnsavedChanges(deactivateThenQuit, true)
        })
    }

    property bool _quitPending: false

    // Runs action once unsaved profile changes are saved or discarded (same as R16's
    // guardUnsavedChanges). Cancel drops the action. quitting: a cancel also clears
    // the restart request.
    function guardUnsavedChanges(action, quitting) {
        if (backend && backend.profileContainsUnsavedChanges) {
            _dialogs.saveBeforeContinueDialog.pendingAction = action
            _dialogs.saveBeforeContinueDialog.quitting = !!quitting
            _dialogs.saveBeforeContinueDialog.detail = quitting
                ? "You have unsaved changes in the current profile. If you quit now, they'll be lost."
                : "You have unsaved changes in the current profile. If you continue now, they'll be lost."
            _dialogs.saveBeforeContinueDialog.ask()
        } else {
            action()
        }
    }

    function showSaveResult(ok, path) {
        var where = path ? String(path) : ""
        if (ok) {
            // A save that works shows only in the status bar (04 S16, 70).
            if (backend)
                backend.noteSave(where.length ? ("Saved the profile to " + where) : "Saved the profile.")
        } else {
            // The profile was written but a file its Save also writes was
            // not (04 S13): that message names the file.
            var problem = backend ? backend.saveProblem() : ""
            _dialogs.saveResultDialog.announce(false, problem !== ""
                ? problem : "This isn't saved yet. It's only on this screen until you save.")
            if (backend)
                backend.noteSave(problem !== "" ? problem : "The profile wasn't saved.")
        }
    }

    // Debug › Tracing (main_commands.js): tracing on or off (D-01-TRACE).
    // The Rust TraceSwitch (Gremlin.Backend).
    readonly property TraceSwitch _tracing: TraceSwitch {}

    // Tools › Input Tester… (main_commands.js, D-02-INPUT-TESTER): starts
    // the separate tester program; a message when it can't.
    readonly property InputTesterLink _inputTesterLink:
        ModelFactory.create("InputTesterLink", _root, {})

    // The device's background picture (07 S157): draws it, hidden, when
    // devicePhotoMaker asks (gremlin/ui/device_photo.py).
    DevicePhotoHost {}

    // Search (D-01-SEARCH-INDEX): the one Search window, raised when open,
    // with textOrQuery in its box: text as it is ('vjoy:"2 button 30"'), or
    // an old-style query dict as prefix text (control_menu.js searchTextOf).
    // Nothing (null): the window as it was left.
    function openSearch(textOrQuery) {
        var win = Helpers.createComponent("DialogSearch.qml")
        var text = ControlMenu.searchTextOf(textOrQuery)
        if (win && text.length) {
            if (typeof win.searchFor === "function")
                win.searchFor(text)
            else if (typeof win.fill === "function")
                win.fill(text)
        }
        return win
    }

    // The device's name as Search knows it (device:"<name>"), by guid.
    function searchDeviceName(guid) {
        if (uiState && _plainGuid(guid) === _plainGuid(uiState.logicalDeviceGuid))
            return "Logical Device"
        return cardDeviceName(_cardForGuid(guid))
    }

    // Going to a Search result, by device kind (the card's page tab): one
    // entry per kind; a new kind of device adds its own (PLUG-IN POINT,
    // D-01-SEARCH-INDEX). Each takes (card, deviceGuid) and opens the
    // device's page; the card is null for the Logical Device.
    readonly property var goToHandlers: ({
        "logical": function(card, guid) { openLogicalDeviceNow() },
        "physical": function(card, guid) { openDeviceBindingsNow(card) },
        "keyboard": function(card, guid) { openDeviceBindingsNow(card) },
        "osc": function(card, guid) { openDeviceBindingsNow(card) },
        "xbox": function(card, guid) { openDeviceBindingsNow(card) }
    })

    // The device kind of a guid: "logical" or its card's tab; "" when no
    // card shows it.
    function deviceKindOf(guid) {
        if (uiState && _plainGuid(guid) === _plainGuid(uiState.logicalDeviceGuid))
            return "logical"
        var card = _cardForGuid(guid)
        return card ? String(card.tab || "physical") : ""
    }

    // A Search result (a SearchRow's fields, gremlin/search_index.py) shown
    // where it lives: "open" in the open profile (goToBinding); "profile",
    // another profile file: unsaved changes asked about first (Save /
    // Discard / Cancel), then that file opened and the row shown; "library":
    // the Device Library on that device's setup. False when nothing is done.
    function goToSearchRow(row) {
        if (!row)
            return false
        var source = String(row.source || "")
        var title = String(row.custom_name || row.input_label || "")
        var go = function() {
            goToBinding(row.device_guid, row.mode, row.input_type, row.input_id,
                        row.binding_index, title, row.device_name)
        }
        if (source === "library") {
            openDeviceLibrary(String(row.device_name || ""), String(row.device_guid || ""), "")
            return true
        }
        if (source === "open") {
            go()
            return true
        }
        if (source !== "profile" || !backend)
            return false
        var path = String(row.source_path || "")
        if (!path.length)
            return false
        if (_samePath(path, backend.profilePath())) {
            go()
            return true
        }
        leaveDisplayThen(function() {
            guardUnsavedChanges(function() {
                backend.loadProfile(path)
                // Only once that file is the open profile (a file that
                // didn't load leaves the old one, and its error).
                if (_samePath(path, backend.profilePath()))
                    Qt.callLater(go)
            })
        })
        return true
    }

    function _samePath(a, b) {
        var norm = function(p) {
            return String(p || "").replace(/^file:\/\/\/?/, "").replace(/\\/g, "/").toLowerCase()
        }
        return norm(a).length > 0 && norm(a) === norm(b)
    }

    // A Search result (D-01-SEARCH): that mode, the device's own page
    // (Device Bindings, Keyboard, Logical Device or OSC) and its row shown,
    // flashed and opened in the pane. The Search window stays open.
    property var _goTo: null

    // deviceName (optional): the result's device name, for a device with no
    // card on Home (stub cards hidden, so it has no input module).
    function goToBinding(deviceGuid, mode, inputType, inputId, bindingIndex, title, deviceName) {
        if (!uiState)
            return
        var guid = String(deviceGuid || "")
        var kind = deviceKindOf(guid)
        if (!kind.length) {
            var named = String(deviceName || "").trim()
            if (named.length)
                _tellNoInputModule({ "rawName": named, "guid": guid })
            return
        }
        var open = goToHandlers[kind]
        if (!open)
            return
        var card = kind === "logical" ? null : _cardForGuid(guid)
        // No input module (a stub card): its page has no rows to show, so
        // say so (gap SEARCH-NO-MODULE, S166).
        var bare = !!(card && card.isStub)
        leaveDisplayThen(function() {
            var name = String(mode || "")
            if (name.length) {
                if (backend)
                    backend.selectMode(name)
                else
                    uiState.setCurrentMode(name)
            }
            open(card, guid)
            if (bare) {
                _tellNoInputModule(card)
                return
            }
            _goTo = { key: _rowKeyOf(inputType, inputId), mode: name,
                      title: String(title || ""), tries: 0, shown: 0 }
            _goToTimer.restart()
        })
    }

    // A Search result's device has no input module (a stub card, or no
    // card at all): says so, with Open Device Mapping Editor on that device.
    function _tellNoInputModule(card) {
        var name = cardDeviceName(card) || "This device"
        _dialogs.noModuleGate.confirmThen("No Input Module",
            name + " has no input module, so its bindings can't be shown here.",
            "Open Device Mapping Editor",
            function() {
                openDeviceMappingEditorForCard({ "name": name, "guid": String(card.guid || "") })
            })
        _dialogs.noModuleGate.cancelText = "Close"
    }

    // The row key the pages use ("parent:button:5"); a key's [scan code,
    // extended] becomes its key id (gremlin.modules.claim.key_id).
    function _rowKeyOf(inputType, inputId) {
        var type = Number(inputType)
        var word = type === 2 ? "axis" : (type === 4 ? "hat" : "button")
        var id = inputId
        if (type === 1 && id !== null && typeof id === "object" && id.length >= 2)
            id = (Number(id[0]) & 0xFFFF) | ((id[1] ? 1 : 0) << 16)
        return "parent:" + word + ":" + Math.floor(Number(id))
    }

    // The page's row list (its ControlTree).
    function _treeIn(item) {
        var stack = item ? [item] : []
        while (stack.length) {
            var it = stack.pop()
            if (it && typeof it.showKey === "function" && it.highlightKey !== undefined)
                return it
            var kids = (it && it.children) || []
            for (var i = 0; i < kids.length; i++)
                stack.push(kids[i])
        }
        return null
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
            var tree = _root._treeIn(page)
            if (!tree || !tree.showKey(go.key))
                return
            if (go.shown > 0) {
                stop()
                _root._goTo = null
                return
            }
            go.shown = go.tries
            if (page.actionPane)
                page.actionPane.openAt(go.key, -1, go.title)
        }
    }

    function openInputTester() {
        var message = _inputTesterLink.launch()
        if (message.length) {
            _notificationDialog.title = "Input Tester"
            _notificationDialog.text = message
            _notificationDialog.open()
        }
    }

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

    // The one locked-while-running rule (B5a, 06 S13): Run asks about
    // open action panes only when it starts a Run.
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
            onActivated: Commands.trigger(modelData.id)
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
            var logi = logicalPane()
            if (logi)
                logi.setMode(uiState.currentMode)
            var osc = oscPane()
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
        function onRecentProfileFailed(path, why) { _root.offerForgetRecent(path, why) }
    }

    Connections {
        target: backend

        function onLastProfileFailed(path, why) {
            _dialogs.lastProfileGate.confirmThen(
                "Last Profile Didn't Open",
                "The profile used last didn't open:\n" + path + "\n\n" + why
                + "\n\nA new, empty profile is open instead. Forget this profile, so it "
                + "isn't opened at start or listed under Recent? The file itself stays.",
                "Forget It",
                function() { backend.forgetProfile(path) })
            _dialogs.lastProfileGate.cancelText = "Keep"
        }

        // Open action panes belong to the old profile; nothing unsaved is left by now.
        function onProfileChanged() {
            var pages = [_root.deviceBindingsPane(), _root.keyboardPane(),
                         _root.logicalPane(), _root.oscPane()]
            for (var i = 0; i < pages.length; ++i) {
                var pane = _root._paneOf(pages[i])
                if (pane && pane.closePaneNow)
                    pane.closePaneNow()
            }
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
            _helpFront()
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
        if (toolWindowWithUnsavedWork()) {
            close.accepted = false
            stopQuitForToolWindow()
            return
        }
        if (displayUnsaved() || (backend && backend.profileContainsUnsavedChanges)) {
            close.accepted = false
            quitGremlin(false)
            return
        }
        if (deviceMappingEditorNeedsLeave()) {
            offerDeviceMappingEditorLeaveThenQuit()
            close.accepted = false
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
