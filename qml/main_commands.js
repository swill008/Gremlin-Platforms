// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The main window's commands (Gremlin.Menus commands.js): each one defined
// once, with its name, shortcut and when it can be used. The menu bar, the
// shortcuts and the command palette are built from this list. window: true
// marks a command that opens a window of its own (not a page of this one);
// the control API's window.open needs it (13 S29).
// Code-behind for Main.qml (imported without .pragma library): it uses the
// window's ids and functions directly.

function _room() {
    return uiState ? String(uiState.currentRoom || "") : ""
}

function _layout(mode) {
    return function() { return _moduleModel.splitMode === mode }
}

// The tool windows action.list may open (S119), by window key (S120); a name that is
// not a key is matched against the commands' shown text. Main.qml hands
// openWindowByName to Commands.setWindowOpener.
var _windowCommands = {
    viewer: "tools.vjoyViewer", calibration: "tools.calibration", hidhide: "tools.hidhide",
    xboxSetup: "tools.xboxSetup", drivers: "tools.drivers", deviceInfo: "tools.deviceInfo",
    library: "tools.deviceLibrary", devicePack: "tools.devicePack",
    deviceMap: "tools.deviceMappingEditor", flowEditor: "tools.bindingFlowEditor", actionLibrary: "tools.actionLibrary",
    autoMapping: "tools.autoMappingTool",
    modes: "tools.manageModes", search: "tools.search", health: "tools.health",
    plugins: "plugins.window", screenSaver: "tools.screenSaverMode", history: "tools.history",
    options: "tools.options", liveLog: "debug.liveLog", logFiles: "debug.logFiles",
    help: "help.guide",
    update: "help.updates", whatsNew: "help.whatsNew", diagnostics: "help.diagnostics",
    about: "help.about"
}

// ONE-TIME (OT-8): the update window (CONVWIN's) is not a window the API opens: it opens when files need
// updating (13 S161), so a closed one answers not_ready (the opener's {error, code}).
var _updateWindowKeys = ["convert", "update your files for the binding flow editor"]

function openWindowByName(name) {
    var want = String(name || "").trim()
    if (_updateWindowKeys.indexOf(want.toLowerCase()) >= 0)
        return { error: "The update window opens only when there are files to update.", code: "not_ready" }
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

function commandList() {
    return [
        // File
        { id: "file.new", text: "New Profile", group: "File", shortcut: "Ctrl+N",
          run: function() { requestNewProfile() } },
        { id: "file.load", text: "Load Profile…", group: "File", shortcut: "Ctrl+O",
          keywords: "open", run: function() { _dialogs.loadProfileFileDialog.open() } },
        { id: "file.save", text: "Save Profile", group: "File", shortcut: "Ctrl+S",
          run: function() { saveCurrentProfile() } },
        { id: "file.saveAs", text: "Save Profile As…", group: "File", shortcut: "Ctrl+Shift+S",
          run: function() { openSaveAs() } },
        { id: "file.programFolder", text: "Open Program Folder", group: "File",
          keywords: "install explorer", run: function() { backend.openProgramFolder() } },
        { id: "file.dataFolder", text: "Open Data Folder", group: "File",
          keywords: "profiles modules settings user explorer",
          run: function() { backend.openDataFolder() } },
        { id: "file.exit", text: "Exit", group: "File", keywords: "quit close",
          run: function() { quitGremlin() } },

        // View
        { id: "view.home", text: "Home", group: "View", keywords: "devices cards status",
          enabled: function() { return _room() !== "status" },
          run: function() { closeWorkRoom() } },
        { id: "view.deviceBindings", text: "Device Bindings", group: "View", keywords: "bindings configuration actions",
          run: function() { openDeviceBindingsForFocus() } },
        { id: "view.layout.single", text: "Single list", group: "View › Home Layout",
          checked: _layout("none"), run: function() { _moduleModel.setSplitMode("none") } },
        { id: "view.layout.side", text: "Side by side", group: "View › Home Layout",
          checked: _layout("vertical"), run: function() { _moduleModel.setSplitMode("vertical") } },
        { id: "view.layout.stacked", text: "Stacked", group: "View › Home Layout",
          checked: _layout("horizontal"), run: function() { _moduleModel.setSplitMode("horizontal") } },
        // The Xbox output's Output View (live pads and its controls); Help's
        // Open links use it. Not a menu item or a palette entry.
        { id: "view.xboxOutput", text: "Xbox Output View", group: "View",
          palette: false, menu: false, run: function() { openXboxOutputView() } },
        { id: "view.palette", text: "Command Palette…", group: "View", shortcut: "Ctrl+K",
          palette: false, run: function() { _commandPalette.open() } },

        // Tools
        { id: "tools.vjoyViewer", text: "vJoy Viewer", group: "Tools › Viewers", window: true,
          run: function() { openTool("DialogInputViewer.qml") } },
        // The Input Tester (D-02-INPUT-TESTER): what a game sees through HidHide.
        { id: "tools.inputTester", text: "Input Tester…", group: "Tools › Viewers",
          keywords: "hidhide game sees hidden visible check test devices",
          run: function() { openInputTester() } },
        { id: "tools.calibration", text: "Calibration", group: "Tools › Device Setup", window: true,
          run: function() { openTool("DialogCalibration.qml") } },
        { id: "tools.hidhide", text: "HidHide", group: "Tools › Device Setup", window: true, keywords: "hide devices",
          run: function() { openTool("DialogHardwareHide.qml") } },
        // Xbox Setup (D-XBOX-PADS): the ViGEmBus check and how many Xbox
        // pads are on. Its menu place is the Xbox card's menu.
        { id: "tools.xboxSetup", text: "Xbox Setup…", group: "Tools › Device Setup", window: true,
          keywords: "xbox pads vigem vigembus driver controllers count",
          menu: false, run: function() { openXboxSetup() } },
        // Drivers (06 S185, D-06-DRIVERS): install, update and set up vJoy,
        // ViGEmBus and HidHide through Gremlin Device Helper.
        { id: "tools.drivers", text: "Drivers…", group: "Tools", window: true,
          keywords: "vjoy vigembus hidhide driver install update",
          run: function() { openDrivers() } },
        { id: "tools.configureInput", text: "Input Module Setup", group: "Tools › Device Setup", window: true,
          run: function() { openConfigureModule("source") } },
        { id: "tools.configureOutput", text: "Output Module Setup", group: "Tools › Device Setup", window: true,
          run: function() { openConfigureModule("dest") } },
        { id: "tools.deviceInfo", text: "Device Information", group: "Tools › Device Setup", window: true,
          run: function() { openTool("DialogDeviceInformation.qml") } },
        // The Device Library (10 S2): every device and its saved setups.
        { id: "tools.deviceLibrary", text: "Device Library…", group: "Tools › Device Setup", window: true,
          keywords: "configuration setup autosaved copy swap change vjoy output replace stick",
          run: function() { openDeviceLibrary("", "", "") } },
        // Export / Import Device (08 S111, D-FIXLIST-B2): one window for
        // .gmap files; from here it opens on its Export tab.
        { id: "tools.devicePack", text: "Export / Import Device", group: "Tools › Device Setup", window: true,
          run: function() { openToolWith("DialogDevicePack.qml", { mode: "export" }) } },
        { id: "tools.logical", text: "Logical Device", group: "Tools › Mapping",
          enabled: function() {
              return !(uiState && uiState.currentRoom === "configuration" && uiState.currentTab === "logical")
          },
          run: function() { openLogicalDevice() } },
        { id: "tools.deviceMappingEditor", text: "Device Mapping Editor", group: "Tools › Mapping", window: true,
          run: function() { openBlankDeviceMappingEditor() } },
        // The one Binding Flow Editor window (16 S141, S257); the API's window.open may name a
        // control to show (13 S162). The words flow, connection and library find it (S259).
        { id: "tools.bindingFlowEditor", text: "Binding Flow Editor", group: "Tools › Mapping", window: true,
          optional: ["device", "control", "mode"],
          keywords: "flow connection connections boxes binding library",
          run: function(a) {
              return openBindingFlowEditor(a && a.device || "", a && a.control || "", a && a.mode || "")
          } },
        // The one Action Library window (16 S151; 01 S258; 13 S162): no arguments, and it opens while the
        // profile runs. The words flow, connection and library find it (16 S144).
        { id: "tools.actionLibrary", text: "Action Library", group: "Tools › Mapping", window: true,
          keywords: "flow flows connection connections library action actions built-in mine imported plain",
          run: function() { return openActionLibrary("") } },
        { id: "tools.autoMappingTool", text: "Auto Mapping Tool", group: "Tools › Mapping", window: true,
          run: function() { openTool("DialogAutoMappingTool.qml") } },
        { id: "tools.manageModes", text: "Manage Modes", group: "Tools › Mapping", window: true,
          run: function() { openTool("DialogManageModes.qml") } },
        // Search (D-01-SEARCH): every use of an input, output, mode or action type.
        { id: "tools.search", text: "Search…", group: "Tools › Mapping", window: true, shortcut: "Ctrl+Shift+F",
          keywords: "search find index type key keys action name profile profiles uses where used vjoy xbox osc mouse mode device listen",
          run: function() { openSearch(null) } },
        // Health (01 S197, D-01-HEALTH): bindings with a problem, why, and the fix.
        { id: "tools.health", text: "Health…", group: "Tools › Mapping", window: true,
          keywords: "health problems broken missing not found used twice no bindings not plugged unplugged vjoy check fix",
          run: function() { openTool("DialogHealth.qml") } },
        // Plugins (15 S3, S4): the Plugins window. Each plugin that is on adds its own
        // plugin.open.<id> command, defined at run time by Main.qml (owner "plugins").
        { id: "plugins.window", text: "Plugins\u2026", group: "Plugins", window: true,
          keywords: "plugin plugins extension add-on elite dangerous enable disable turn on off remove",
          run: function() { openToolWith("WindowPlugins.qml", { plugins: _pluginsModel }) } },
        // The OSC Monitor (D-09-OSC-MONITOR, 09 S138): the OSC page with
        // its Monitor shown.
        { id: "tools.oscMonitor", text: "OSC Monitor", group: "Tools",
          keywords: "osc messages traffic network incoming outgoing",
          run: function() { openOscMonitor() } },
        // Screen Saver Mode (12 S1): Gremlin's own keyboard-and-mouse idle
        // clock that starts the screen saver or powers off the displays.
        { id: "tools.screenSaverMode", text: "Screen Saver Mode…", group: "Tools", window: true,
          keywords: "screen saver idle display off power oled burn-in awake monitor sleep",
          run: function() { openTool("WindowScreenSaverMode.qml") } },
        { id: "tools.history", text: "History", group: "Tools", window: true,
          keywords: "undo restore versions changes saved",
          run: function() { openToolWith("DialogHistory.qml", { filter: "" }) } },
        { id: "tools.options", text: "Options", group: "Tools", window: true, keywords: "settings preferences",
          run: function() { openTool("DialogOptions.qml") } },
        // One row per page of "This profile", so the words of a page open that
        // page, not General (88).
        { id: "tools.options.startupMacros", text: "Options › Startup and macros", group: "Tools",
          keywords: "settings profile macro startup mode delay",
          run: function() { openOptionsPage("startup-macros") } },
        { id: "tools.options.vjoy", text: "Options › vJoy", group: "Tools",
          keywords: "settings profile vjoy initial axis value",
          run: function() { openOptionsPage("vjoy") } },
        { id: "tools.options.scripts", text: "Options › Scripts", group: "Tools",
          keywords: "settings profile scripts python",
          run: function() { openOptionsPage("scripts") } },

        // Debug
        { id: "debug.liveLog", text: "Live Log Reader", group: "Debug", window: true,
          run: function() { openTool("DialogLiveLog.qml") } },
        // Log Files (01 S250): every log file, its older copies and the crash dumps; clear
        // them to the Recycle Bin, or empty a log in use. Right below Live Log Reader.
        { id: "debug.logFiles", text: "Log Files\u2026", group: "Debug", window: true,
          keywords: "logs log files clear old copies delete recycle bin crash dumps empty size",
          run: function() { openTool("WindowLogFiles.qml") } },
        // Control tracing (D-01-TRACE): the same switch as the Live Log
        // Reader's Trace tab; it keeps running with the window closed.
        { id: "debug.tracing", text: "Tracing", group: "Debug",
          keywords: "trace controls stick vjoy hidhide out of step",
          checked: function() { return _tracing.on },
          run: function() { _tracing.toggle() } },
        // The QML debug server (01 S241): selected means the program is running with it on.
        // Selecting restarts with it on (the default services and connection), clearing
        // restarts without it; the same unsaved-work question as a restart. The next
        // start's flags are kept only for this restart (a quit called off clears them).
        { id: "debug.qmlDebugServer", text: "QML Debug Server", group: "Debug",
          keywords: "qml debug server profiler inspector qt creator",
          checked: function() { return !!(backend && backend.qmlDebugOn) },
          run: function() {
              if (!backend)
                  return
              // Nothing is ended where the program cannot restart (a test copy): the same
              // refusal as qml.debug.start, before the next start's flags are kept.
              var refusal = String(backend.qmlDebugRestartRefusal())
              if (refusal !== "") {
                  _errorDialog.text = refusal
                  _errorDialog.detailedText = ""
                  _errorDialog.open()
                  return
              }
              backend.setNextStartQmlDebug(!backend.qmlDebugOn)
              quitGremlin(true, false)
          } },
        // The main window's state to system.log (01 S178): changes nothing.
        { id: "debug.saveWindowState", text: "Save Window State", group: "Debug",
          keywords: "window tray pages blank state trace",
          run: function() {
              if (typeof windowTrace !== "undefined" && windowTrace)
                  windowTrace.saveWindowState()
          } },

        // Help
        { id: "help.guide", text: "Help", group: "Help", window: true, shortcut: "F1",
          run: function() { openToolWith("DialogHelp.qml", { chapter: "" }) } },
        { id: "help.updates", text: "Check for Updates", group: "Help", window: true,
          run: function() {
              openTool("DialogUpdate.qml")
              if (updater && updater.state !== "downloading" && updater.state !== "ready")
                  updater.check(true)
          } },
        // The full list of versions in its usual state (01 S203e).
        { id: "help.whatsNew", text: "What's New…", group: "Help", window: true,
          keywords: "release notes changes version",
          run: function() { openTool("WindowWhatsNew.qml") } },
        { id: "help.diagnostics", text: "Save Diagnostics…", group: "Help", window: true,
          keywords: "zip logs report problem support",
          run: function() { openTool("DialogSaveDiagnostics.qml") } },
        { id: "help.about", text: "About", group: "Help", window: true,
          run: function() { openTool("DialogAbout.qml") } }
    ]
}

// The main window's actions that are not menu commands (13 S119-S121): the
// toolbar's Run / Stop and vJoy Viewer toggles, the page title's device steps
// and list, the Recent and device-list menu items, Appearance. A control that
// does what a menu command does uses that command's id instead. Declared by
// Main.qml's declareMainActions() under the window's own owner.
function actionList() {
    function _dest() { return configDirection === "dest" }
    function _steps() { return (_dest() ? destModuleCount : sourceModuleCount) > 1 }
    function _recent() {
        var list = backend ? backend.recentProfiles : []
        var out = []
        for (var i = 0; i < list.length; ++i)
            out.push(fileNameOf(list[i]))
        return out
    }
    function _recentPath(name) {
        var list = backend ? backend.recentProfiles : []
        for (var i = 0; i < list.length; ++i) {
            if (String(fileNameOf(list[i])).toLowerCase() === String(name).toLowerCase())
                return list[i]
        }
        return ""
    }
    function _devices() { return _deviceChoices.map(function(e) { return e.label }) }
    return [
        { id: "main.toggleRun", text: backend && backend.gremlinActive ? "Stop" : "Run",
          enabled: function() { return !!backend },
          reason: function() { return "The program is not ready yet." },
          run: function() { toggleRun() } },
        { id: "main.vjoyViewer.toggle", text: "vJoy Viewer",
          run: function() { toggleVjoyViewer() } },
        { id: "main.outputAppearance.toggle", text: "Appearance…",
          enabled: function() { return _dest() },
          reason: function() { return "Open an output module first." },
          run: function() { toggleOutputAppearance() } },
        { id: "main.module.previous", text: "Previous module",
          enabled: _steps,
          reason: function() { return "There is no other module to step to." },
          run: function() { _dest() ? cycleOutput(-1) : cycleDeviceBindings(-1) } },
        { id: "main.module.next", text: "Next module",
          enabled: _steps,
          reason: function() { return "There is no other module to step to." },
          run: function() { _dest() ? cycleOutput(1) : cycleDeviceBindings(1) } },
        { id: "main.device.list", text: "Devices",
          enabled: function() { return deviceListOffered },
          reason: function() { return "Open a device page first." },
          run: function() { openDeviceList() } },
        { id: "main.device.choose", text: "Choose device",
          args: [ { name: "row", type: "choice", required: true,
                    about: "The device's shown name, as the device list shows it.",
                    choices: function() { openDeviceListData(); return _devices() } } ],
          enabled: function() { return deviceListOffered },
          reason: function() { return "Open a device page first." },
          run: function(args) { chooseDeviceByName(args.row) } },
        { id: "main.whatsNewBanner.open", text: "What's New",
          enabled: function() { return _whatsNewBanner.visible },
          reason: function() { return "The What's New banner is not showing." },
          run: function() {
              if (whatsNew)
                  whatsNew.showBannerNotes()
              _whatsNewBanner.openNotes()
          } },
        { id: "main.whatsNewBanner.dismiss", text: "Close What's New banner",
          enabled: function() { return _whatsNewBanner.visible },
          reason: function() { return "The What's New banner is not showing." },
          run: function() { if (whatsNew) whatsNew.dismissBanner() } },
        { id: "main.recent.load", text: "Recent profile",
          args: [ { name: "row", type: "choice", required: true,
                    about: "The profile's file name, as the Recent menu shows it.",
                    choices: _recent } ],
          run: function(args) { loadRecent(_recentPath(args.row)) } }
    ]
}
