// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Controls
import QtQuick.Controls.Universal as U
import QtQuick.Layouts
import QtQuick.Window

import Gremlin.Backend
import Gremlin.Device
import Gremlin.Style
import Gremlin.Menus
import Gremlin.UI
import "rig_commands.js" as RigCommands

ApplicationWindow {
    font.pixelSize: Style.fontSize
    id: _editorWin

    // ToolWindowMemory sets the saved or default size when the window opens.
    width: 1180
    height: 980
    minimumWidth: Style.fitWidth(Style.dp(880), Screen)
    minimumHeight: Style.fitHeight(Style.dp(720), Screen)

    color: Style.background
    U.Universal.theme: Style.theme

    title: targetName.length ? ("Device Mapping Editor — " + targetName) : "Device Mapping Editor"

    ToolWindowMemory {
        host: _editorWin
        name: "device-mapping-editor"
        defaultWidth: Style.dp(1180)
        defaultHeight: Style.dp(980)
    }

    // The editor's code, by job (each file says what it holds).
    DeviceMapActionList { id: _dmActions }
    DeviceMapRecovery { id: _dmRecovery }
    DeviceMapEditSession { id: _dmEdit }
    DeviceMapSceneRead { id: _dmScene }
    DeviceMapPool { id: _dmPool }
    DeviceMapLayouts { id: _dmLayouts }
    DeviceMapViewState { id: _dmView }
    DeviceMapPlanes { id: _dmPlanes }
    DeviceMapCommandMenus { id: _dmCommands }
    DeviceMapPictures { id: _dmPictures }
    DeviceMapCardSync { id: _dmSync }
    DeviceMapExport { id: _dmExport }
    DeviceMapOpening { id: _dmOpen }
    DeviceMapSidePanels { id: _dmSides }
    DeviceMapHelpReveal { id: _dmReveal }
    DeviceMapMessages { id: _dmMsg }
    DeviceMapWindowCalls { id: _dmCalls }

    onClosing: (e) => {
        if (_allowClose || !editing)
            return
        if (!isDirty()) {
            _dmEdit.endEditUnsaved()
            return
        }
        e.accepted = false
        askLeave("close")
    }

    property string leaveKind: ""
    property string targetName: ""
    // The map's parts of the module file as this window last read or wrote
    // them: another window may change the file meanwhile (History Restore,
    // Device Pack, Module Setup's Import Image; 07 Q6).
    property string _fileParts: ""
    // A Save that asked Keep mine / Take theirs: its report flag, and
    // whether a leave (close, switch...) waits for it.
    property bool _conflictReport: true
    property bool _leaveAfterSave: false
    property bool _conflictAsking: false

    function filePartsNow() {
        return targetName.length ? _fileWatch.mapParts(targetName, targetGuid) : ""
    }

    function askLeave(kind) {
        leaveKind = kind
        // (A Save's Keep mine / Take theirs question, if open, is replaced.)
        _conflictAsking = false
        _leaveAfterSave = false
        _saveGate.detail = "You haven't saved your changes in the editor. If you leave now, they'll be lost."
        _saveGate.ask()
    }
    property string targetGuid: ""
    // Given by Main.qml when it opens the window; not used: the map's own
    // background is all that shows (07 S11).
    property string loadedDevice: ""
    property string pendingDevice: ""
    property string pendingGuid: ""
    property bool faceLive: false

    // Device list changes (plugged in, unplugged): bindings that ask the list
    // follow this.
    property int devTick: 0
    // The device is plugged in now (outputs, Keyboard, Logical Device and OSC
    // always; a stick only while connected). Live values and recording ask this.
    readonly property bool targetConnected: {
        devTick
        return targetName.length > 0 && _devices.available(targetGuid, targetName)
    }
    // The map shows while the device is plugged in, or has a module (it is in the
    // device list then, 07 S5), and an edit stays on screen (so it can be saved or
    // cancelled) when its stick is unplugged. A device with no module and no
    // stick is covered: Export still works without the stick.
    readonly property bool mapShown: targetName.length > 0 && (targetConnected || editing || targetRow !== null)
    // The line at the top of the map (07 S5, S8): the device isn't plugged in.
    readonly property bool notConnected: targetName.length > 0 && !targetConnected && (editing || targetRow !== null)
    // One card per device: devices coming and going leave it (and its undo
    // history) alone.
    readonly property string cardKey: targetName.length ? (targetGuid + "|" + targetName) : ""
    // Another device: the last message was about the old one (gripe 71).
    onCardKeyChanged: clearStatus()
    // The device's row in the list, for its id and what it is wired to.
    readonly property var targetRow: {
        devTick
        var rows = _devices.listRows() || []
        for (var i = 0; i < rows.length; i++) {
            if (isTarget(rows[i].guid, rows[i].name))
                return rows[i]
        }
        return null
    }

    Connections {
        target: _devices
        function onModelReset() {
            var was = _editorWin.targetConnected
            _editorWin.devTick++
            // The stick came back: its map loads again (an edit keeps its work).
            if (!was && _editorWin.targetConnected && !_editorWin.editing) {
                try {
                    _editorWin.loadLive()
                } catch (e) {
                    console.warn("Device Mapping Editor reload failed", e)
                }
            }
        }
    }

    property int _nameTick: 0
    property bool editing: false
    // No tool rows (07 S99): the menu bar, Chips on the left and the right
    // side panel (Layers, Properties under it). Device Map Options and
    // Keyboard Shortcuts are small windows of their own (S98, S100).
    onEditingChanged: {
        poolDrag = false
        Qt.callLater(fitSides)
        if (editing)
            Qt.callLater(_dmPool.refreshReservoir)
        else
            _dmPlanes.setEditPlane("foreground")
    }
    property var liveNodes
    property var workNodes
    // The bottom background picture ("the device's photo", 07 S127) of the
    // map shown, for the view: its load and size recover the view.
    property string photoOverride: ""
    property bool fittedThisEdit: false
    property real viewPctSave: 1
    property real viewPanX: 0
    property real viewPanY: 0
    property string selectedId: ""
    property bool _allowClose: false
    property var resItems
    property int resTick: 0
    property string poolFilter: ""
    onPoolFilterChanged: _dmPool.refreshReservoir()
    property bool poolDrag: false
    property string poolKind: "btn"
    property int poolHw: 0
    property string poolName: ""
    property real poolX: 0
    property real poolY: 0
    property bool gridOn: true
    property bool snapOn: true
    property bool snapEntOn: true
    // Properties' Width/Height link (07 S155), kept with the device's other view settings.
    property bool linkSize: true
    property int gridSize: 8
    property bool saveOk: true

    // The Rust ViewerDeviceModel, HardwareProfile, ModuleFileWatch and
    // DeviceMapOptions (Gremlin.Backend); they live as long as this window.
    readonly property ViewerDeviceModel _devices: ViewerDeviceModel {}
    readonly property HardwareProfile _hw: HardwareProfile {}
    readonly property ModuleFileWatch _fileWatch: ModuleFileWatch {}
    readonly property DeviceMapOptions _opts: DeviceMapOptions {}
    Connections {
        target: _opts
        function onChanged() { _dmView.applyOptionsToEditor() }
    }
    // Space held: the map pans with a left-drag in Edit (07 S14).
    readonly property DeviceMapSpaceKey _spaceKey: DeviceMapSpaceKey {}
    Binding {
        target: _cardLoader.item && _cardLoader.item.editorItem ? _cardLoader.item.editorItem.face : null
        property: "spaceHeld"
        value: _spaceKey.held && !(_cardLoader.item.editorItem.renameId)
        when: !!(_cardLoader.item && _cardLoader.item.editorItem && _cardLoader.item.editorItem.face)
        restoreMode: Binding.RestoreNone
    }

    Instantiator {
        id: _inputDeviceItems
        model: _devices
        delegate: ThemedMenuItem {
            required property string name
            required property string guid
            required property string label
            text: label
            // Listed during an edit too: switching asks to save first.
            checkable: true
            checked: name === _editorWin.targetName
            actionId: "deviceMap.device.open"
            onTriggered: {
                // A click flips 'checked': the checkbox follows the device shown.
                checked = Qt.binding(() => name === _editorWin.targetName)
                _editorWin.act("device.open", { row: guid.length ? guid : label })
            }
        }
        // File → Device: the devices to switch to, under their own heading.
        onObjectAdded: function(index, object) {
            _deviceMenu.insertItem(index, object)
        }
        onObjectRemoved: function(index, object) {
            _deviceMenu.removeItem(object)
        }
    }

    readonly property DeviceNames _names:
        ModelFactory.create("DeviceNames", _editorWin, {})
    Connections {
        target: _names
        function onChanged() { _editorWin._nameTick++ }
    }

    function displayName(guid, name) {
        if (!_names) {
            return name
        }
        return _nameTick, _names.display(guid, name)
    }

    function sameGuid(a, b) {
        var left = String(a || "").toLowerCase().replace(/[{}-]/g, "")
        var right = String(b || "").toLowerCase().replace(/[{}-]/g, "")
        return left.length > 0 && left === right
    }

    function isTarget(guid, name) {
        if (sameGuid(guid, targetGuid))
            return true
        if (!targetName.length)
            return false
        var raw = String(name || "")
        var shown = String(displayName(guid, raw) || "")
        var t = targetName.toLowerCase()
        return raw.toLowerCase() === t || shown.toLowerCase() === t
    }

    function parseDoc(text) {
        try {
            var d = JSON.parse(text)
            return (d && d.nodes) ? d : null
        } catch (e) {
            return null
        }
    }

    function hydrateOverlays(list) {
        if (!list)
            return
        var e = _ed()
        if (e)
            _dmScene.giveLookMaker(e)
        var i
        for (i = 0; i < list.length; i++) {
            var n = list[i]
            if (n && n.shape === "image" && n.src) {
                n.srcUrl = _hw.imageUrl(n.src)
                // A picture's look (07 S43) shows from an adjusted copy.
                if (n.look && e && e.refreshLookUrl)
                    e.refreshLookUrl(n)
            }
        }
    }

    function notePhoto(list) {
        photoOverride = _dmScene.bottomPictureUrl(list)
    }


    // The first frames after a load (Response Times): the second frame the
    // window starts after the load ends the step. Not nested, so a mark. A
    // window that is hidden or minimized makes no frames: the mark is dropped
    // then, not left to end with a huge time when it is shown again.
    property int _paintFrames: 0
    function _dropPaintMark() {
        if (_paintFrames > 0) {
            _paintFrames = 0
            _hw.responseDrop("window.first_paint")
        }
    }
    // Not yet shown for the first time counts as able: the opening's load runs before the show.
    property bool _shownOnce: false
    onVisibleChanged: {
        if (visible) {
            _shownOnce = true
            _registerActions()
        } else {
            _unregisterActions()
        }
    }
    readonly property bool _canPaint: visibility !== Window.Minimized && (visible || !_shownOnce)
    on_CanPaintChanged: if (!_canPaint) _dropPaintMark()
    Connections {
        target: _editorWin
        function onAfterAnimating() {
            if (_editorWin._paintFrames <= 0)
                return
            _editorWin._paintFrames--
            if (_editorWin._paintFrames === 0)
                _hw.responseSince("window.first_paint")
            else
                _editorWin.update()
        }
    }

    function loadLive(followChange) { return _dmOpen.loadLive(followChange) }

    // The card is made again when the device changes (Repeater model); the
    // step ends in the Loader's onLoaded.
    function cardSource() {
        _hw.responseBegin("card.create")
        return _cardComp
    }

    property string _damageSaid: ""

    // File › Edit Mapping, Ctrl+E and the view-only banner's link all
    // start editing here, with the same refusals (D-FIXLIST-B1).
    readonly property bool canEnterEdit: !editing && targetName.length > 0

    function editorNodesNow() { return _dmOpen.editorNodesNow() }

    // 01 S216: the size of each copy of this window's device-map data, read by the Trace tab's
    // Memory › Windows walk (the window root's gremlinMemoryCopies); [{name, chars}].
    function gremlinMemoryCopies() { return _dmCalls.memoryCopies() }

    // The map at the start of this edit as the editor tidied it (default
    // leaders, names, stacking filled in): tidying is not a change. null:
    // compared with the saved map (a restored or copied map, or before the
    // editor is done).
    property var editBase: null
    property bool _baseWanted: false

    function isDirty() { return _dmOpen.isDirty() }

    // --- recovery copies (Device Map Options → Recovery copies) -----------

    property string _lastRecovery: ""
    property var _pendingRecovery: null

    Timer {
        id: _recoveryTimer
        interval: Math.max(10, Number(_opts.values["recovery-seconds"]) || 60) * 1000
        repeat: true
        running: _editorWin.editing && _opts.values["recovery-copies"] !== false
        onTriggered: _dmRecovery.recoveryNow()
    }

    function discardEdit() { return _dmOpen.discardEdit() }

    function requestLeaveForAppQuit() { return _dmOpen.requestLeaveForAppQuit() }

    function finishLeave() { return _dmOpen.finishLeave() }

    function openColorField(field, hex, anchorItem) { return _dmCalls.openColorField(field, hex, anchorItem) }

    function applySelected() { return _dmOpen.applySelected() }

    function showBlank() { return _dmOpen.showBlank() }

    function clearToBlank() { return _dmOpen.clearToBlank() }

    function openBlank() { return _dmOpen.openBlank() }

    function finishSwitch(next) { return _dmOpen.finishSwitch(next) }

    function rememberDevice(name, guid) { return _dmOpen.rememberDevice(name, guid) }

    function rememberedDevice() { return _dmOpen.rememberedDevice() }

    function openForDevice(name, guid) { return _dmOpen.openForDevice(name, guid) }

    // --- the control API's action list (13 S118-S127) --------------------------
    // One declaration: the Insert, Arrange, Leader, Format and Edit commands
    // come from rig_commands.js (RigCommands.actions); the rest are the
    // window's own below. A menu item, a key, a button and the API all run the
    // same function (act(id, args) runs one of these by its id).
    property string _actions: ""
    readonly property string _needEdit: "Start editing the device map first (File > Edit Mapping)."
    readonly property string _needDevice: "Choose a device first."

    function act(id, args) { return _dmCalls.act(id, args) }

    function _registerActions() { return _dmCalls._registerActions() }

    function _unregisterActions() { return _dmCalls._unregisterActions() }

    Component.onDestruction: _unregisterActions()

    function armPrintArea() { return _dmCalls.armPrintArea() }
    function openPrintAreaColor() { return _dmCalls.openPrintAreaColor() }
    function askDeleteTemplate(name) { return _dmCalls.askDeleteTemplate(name) }

    Component.onCompleted: {
        _hw.responseBegin("window.map_editor_open")
        try {
            _openSteps()
        } finally {
            _hw.responseEnd("window.map_editor_open")
        }
    }

    function _openSteps() {
        // Insert, Arrange and Format from the command list (07 S134).
        _dmCommands.buildCommandMenus()
        // The kept side panels, divider and print area frame (07 S99).
        readPanelStore()
        Qt.callLater(restoreSides)
        profileModes = _hw.profileModes()
        liveNodes = []
        workNodes = []
        resItems = []
        if (_devices)
            _devices.reload()
        // Opened with no device: on the one it was last on, when that is still there.
        if (!targetName.length) {
            var last = rememberedDevice()
            if (last) {
                targetGuid = last.guid
                targetName = last.name
            }
        }
        if (!targetName.length) {
            loadedDevice = ""
            showBlank()
            return
        }
        loadedDevice = targetName
        rememberDevice(targetName, targetGuid)
        if (!loadLive())
            showBlank()
        Qt.callLater(_dmRecovery.offerRecovery)
    }

    DismissibleDialog {
        id: _recoverGate
        onConfirmed: _dmRecovery.restoreRecovery()
        onDiscarded: {
            _editorWin._pendingRecovery = null
            _dmRecovery.clearRecovery()
            _dmRecovery.putSavedMapBack()
        }
        onCancelled: _dmRecovery.putOffRecovery()
    }

    // What just happened, at the right of the status bar (gripe 71):
    // plain for done, red for failed. It stays until the next action (a map
    // press, a command, a step in the history) or another device, or the
    // next message. Nothing moves when it comes or goes.
    property string statusText: ""
    property bool statusFailed: false
    property string statusUndoText: ""
    property var _statusUndo: null
    property int _statusHistAt: -1

    function showStatus(text, failed, undoText, onUndo) {
        return _dmMsg.showStatus(text, failed, undoText, onUndo)
    }

    function clearStatus() { return _dmMsg.clearStatus() }

    function statusActed(anyStep) { return _dmMsg.statusActed(anyStep) }

    function say(text, failed) { return _dmMsg.say(text, failed) }

    function tellFailure(title, message) { return _dmMsg.tellFailure(title, message) }

    // Leave questions (Save / Discard / Cancel), and Save's question when
    // the module file changed elsewhere during the edit (07 Q6): Keep mine
    // / Take theirs / Cancel.
    DismissibleDialog {
        id: _saveGate
        onSaveChosen: _dmEdit.confirmLeaveSave()
        onConfirmed: {
            if (!_editorWin._conflictAsking)
                return
            var leave = _editorWin._leaveAfterSave
            _editorWin._conflictAsking = false
            _editorWin._leaveAfterSave = false
            _dmEdit.saveEdit(_editorWin._conflictReport, true)
            if (leave && _editorWin.saveOk)
                _editorWin.finishLeave()
        }
        onDiscardChosen: {
            if (!_editorWin._conflictAsking) {
                _dmEdit.confirmLeaveDiscard()
                return
            }
            var leave = _editorWin._leaveAfterSave
            _editorWin._conflictAsking = false
            _editorWin._leaveAfterSave = false
            _dmEdit.takeTheirs()
            if (leave)
                _editorWin.finishLeave()
        }
        onCancelled: {
            _editorWin._conflictAsking = false
            _editorWin._leaveAfterSave = false
            _editorWin.pendingDevice = ""
        }
    }

    // Outside Edit the map follows its module file when another window
    // changes it (History Restore, Device Pack, Module Setup; 07 Q6), told
    // by the store's "module files changed" notice (D-01-OWNER-NOTICES).
    Connections {
        target: _fileWatch
        function onChanged() {
            if (!_editorWin.visible || _editorWin.editing)
                return
            if (_editorWin.loadedDevice !== _editorWin.targetName)
                return
            if (_editorWin.filePartsNow() === _editorWin._fileParts)
                return
            _editorWin.loadLive(true)
        }
    }

    function askResetLayout() { return _dmCalls.askResetLayout() }

    function openGuide() { return _dmCalls.openGuide() }

    function _ed() {
        return _cardLoader.item ? _cardLoader.item.editorItem : null
    }

    // What Ctrl+C copied, kept when another device's map opens (each map
    // has its own editor: copy on one stick, paste on the other).
    property var keptCopy: []
    property int keptCopySerial: -1

    function carryCopy(card) { return _dmCalls.carryCopy(card) }

    // Press to find, a pressed control with no chip (07 S163). Option "Filter
    // the pool to a control that isn't on the map" on: the filter becomes its
    // name. Off: the filter stays; the pool scrolls to the control's entry and
    // lights it for about 2 s, and the note says so when the filter hides it.
    property string poolFlashKey: ""
    Timer {
        id: _poolFlashTimer
        interval: 2000
        onTriggered: _editorWin.poolFlashKey = ""
    }

    // --- side panels: Chips and Layers (07 S99, S128-S131) -----------------

    // The map area's least width: below it the pinned side panels unpin and
    // fold, Chips first, then Layers (S131).
    readonly property real mapMinWidth: Style.dp(420)
    // A side panel this window unpinned and folded for room (S131): it comes
    // back as it was when there is room, unless the user changed it in
    // between. That fold isn't kept.
    property bool chipsSqueezed: false
    property bool layersSqueezed: false

    // Puts the side panels as they were kept (at start and after Reset
    // Panels).
    // Set once the kept side-panel state is on the panels (restoreSides runs
    // a moment after the window opens; an Edit started before that runs it
    // first, so a panel's built-in width is never saved over the kept one).
    property bool sidesRestored: false
    function restoreSides() { return _dmSides.restoreSides() }

    function sideChangedByUser(panel, id) { return _dmSides.sideChangedByUser(panel, id) }

    // The Layers/Properties divider's share (Layers' part) and the print
    // area's frame, kept in the Device Map settings (07 S99). The store's
    // getters are slots: read again whenever it says something changed.
    property real propsSplit: 0.6
    property bool printAreaOn: false
    function readPanelStore() { return _dmSides.readPanelStore() }
    Connections {
        target: _opts
        function onPanelsChanged() { _editorWin.readPanelStore() }
    }

    function setPrintAreaShown(on) { return _dmSides.setPrintAreaShown(on) }

    function resetPanels() { return _dmSides.resetPanels() }

    // Properties under Layers (07 S135): shown while something is selected,
    // unless View > Properties (F4) hid it.
    // Kept between sessions (07 S99, user 2026-10-11); read from and saved
    // to the panel store.
    property bool propsOn: true
    onPropsOnChanged: _opts.setPropsShown(propsOn)
    readonly property bool propsHasSelection: {
        var ed = _ed()
        return editing && !!ed && ((ed.selectedIds || []).length > 0 || ed.selectedId !== "")
    }
    readonly property bool propsShown: propsOn && propsHasSelection
    function runEdit(id) { return _dmCalls.runEdit(id) }

    // --- favourites (07 S136) -------------------------------------------------
    // Command ids kept by Device Map Options (a program setting); the star on
    // a menu-bar row adds or removes one, the right-click menu shows them.
    readonly property bool favouritesReady: typeof _opts.toggleFavourite === "function"
    readonly property var favouriteIds: (favouritesReady && _opts.favourites) ? _opts.favourites : []
    Connections {
        target: _opts
        ignoreUnknownSignals: true
        function onFavouritesChanged() { _dmCommands.applyFavouritesToEditor() }
        function onFavouritesShownChanged() { _dmCommands.applyFavouritesToEditor() }
    }

    function fitSides() { return _dmSides.fitSides() }

    // --- background and foreground planes (07 S111-S127) ------------------

    // Background mode: the editor is editing the background (07 S113).
    readonly property bool bgMode: {
        var e = _ed()
        return editing && !!e && e.editPlane === "background"
    }
    // The first-time line in the banner, shown this time only (07 S114).
    property bool bgHintNow: false
    // The Background row's eye (07 S120): a program setting.
    readonly property bool bgHidden: _opts.values["bm-bg-hidden"] === true

    // The menus Help's Show me › points at, by objectName: their title in
    // the menu bar is pulsed. Insert, Arrange and Leader work only while
    // editing.
    readonly property var _helpMenus: ({
        dmeMenuFile: _fileMenu, dmeMenuEdit: _editMenu, dmeMenuView: _viewMenu,
        dmeMenuInsert: _insertMenu, dmeMenuArrange: _arrangeMenu,
        dmeMenuLeader: _leaderMenu, dmeMenuFormat: _formatMenu, dmeMenuHelp: _helpMenu
    })
    readonly property var _helpEditOnlyMenus: ["dmeMenuInsert", "dmeMenuArrange", "dmeMenuLeader"]

    function revealForHelp(name, pulse) { return _dmReveal.revealForHelp(name, pulse) }

    Timer {
        id: _planeViewTimer
        interval: 300
        onTriggered: {
            var e = _editorWin._ed()
            if (e && Number(_opts.values["bm-bg-opacity"]) !== Number(e.bgViewOpacity))
                _opts.set("bm-bg-opacity", Number(e.bgViewOpacity))
        }
    }

    Connections {
        target: _cardLoader.item ? _cardLoader.item.editorItem : null
        ignoreUnknownSignals: true
        function onPlaneMoved(plane, count) { _dmPlanes.notePlaneMoved(plane, count) }
    }

    // Eyedropper: the next click anywhere in the window takes the colour
    // under it for the picker's field; Esc gives up.
    property string eyedropField: ""

    // The device's ruler guides (saved with the view) and whether they show.
    // The print area ({fx, fy, fw, fh} of the page, or null: the whole
    // page): every export and print takes it. Saved with the map.
    property var printArea: null
    // Print & Export, saved with the map: the paper ("fit": the print
    // area's own shape), its orientation, the margins, the scale (100% =
    // the bottom background picture's own pixels; with none, the page 1920
    // px wide), the Page (light: white, every color's lightness turned
    // over) and Include background, the same for every print and export.
    property var printSetup: ({ paper: "fit", landscape: false, margin: "quarter", scale: 100, light: false, includeBg: true })
    readonly property var paperInches: ({
        letter: [8.5, 11], legal: [8.5, 14], tabloid: [11, 17],
        a3: [11.69, 16.54], a4: [8.27, 11.69], a5: [5.83, 8.27]
    })
    readonly property var marginInches: ({ none: 0, quarter: 0.25, half: 0.5 })

    property var guidesX: []
    property var guidesY: []
    property bool guidesOn: true

    // --- action labels (Device Map Options → Labels) ------------------------

    // The mode whose actions the chips show; "" follows the program: the
    // running mode while the profile runs, else the mode shown in the main
    // window.
    property string labelMode: ""
    // Set at start and by onProfileLabelsChanged (no binding to overwrite).
    property var profileModes: []
    readonly property string labelModeNow: {
        if (labelMode.length)
            return labelMode
        if (typeof backend !== "undefined" && backend && backend.gremlinActive)
            return backend.currentMode
        return (typeof uiState !== "undefined" && uiState) ? uiState.currentMode : ""
    }
    onLabelModeNowChanged: _dmView.refreshActionLabels()

    Connections {
        target: _hw
        function onProfileLabelsChanged() {
            _editorWin.profileModes = _hw.profileModes()
            if (_editorWin.labelMode.length && _editorWin.profileModes.indexOf(_editorWin.labelMode) < 0)
                _editorWin.labelMode = ""
            _dmView.refreshActionLabels()
        }
    }

    // The chosen mode follows a rename (it went back to following the
    // program); a deleted one goes back to following the program.
    Connections {
        target: typeof signal !== "undefined" ? signal : null
        function onModeRenamed(oldName, newName) {
            if (_editorWin.labelMode === oldName)
                _editorWin.labelMode = newName
        }
        function onModeDeleted(name) {
            if (_editorWin.labelMode === name)
                _editorWin.labelMode = ""
        }
    }


    // The undo position right after Fit to Photo Frame: undoing back past it
    // makes Fit available again.
    property int fitHistAt: -1

    // The parts of the ui block that belong to an edit (07 Q1): written by
    // Save, taken back by Cancel. The rest (view, zoom, grid, guides shown)
    // is kept at once.
    readonly property var editUiKeys: ["printArea", "print", "guidesX", "guidesY"]
    // The edit parts as the edit started (or was last saved).
    property var _editUi: null

    function openChipMenu(x, y) {
        applySelected()
    }

    // A key works only while nothing is being typed (07 S133).

    // False while Keyboard Shortcuts or Options holds the keyboard. Qt
    // reports one `active` for this window and its transient children, so
    // the child's own focus decides (checked off-screen, 2026-10-11).
    // A plain property kept by refreshKeysHere (its inputs change as focus moves
    // between the windows; a binding on them looped with the Shortcut items it
    // enables, the window audit's K2).
    property bool keysHere: true
    Connections {
        target: _shortcutsWin
        function onVisibleChanged() { _dmCommands.refreshKeysHere() }
    }
    Connections {
        target: _shortcutsWin.contentItem
        function onActiveFocusChanged() { _dmCommands.refreshKeysHere() }
    }
    Connections {
        target: _optionsWin
        function onVisibleChanged() { _dmCommands.refreshKeysHere() }
    }
    Connections {
        target: _optionsWin.contentItem
        function onActiveFocusChanged() { _dmCommands.refreshKeysHere() }
    }
    // Back in the Device Mapping Editor (it holds the keyboard again): an unpinned
    // Keyboard Shortcuts window closes (07 S100; its own focus-out isn't
    // reported while it is a transient child of this window).
    onKeysHereChanged: {
        if (keysHere && _shortcutsWin.visible && !_shortcutsWin.pinned)
            _shortcutsWin.close()
    }

    // Insert, Arrange and Format (07 S134): the commands from
    // rig_commands.js, the same code the right-click menus run. cmdRev
    // goes up as a menu opens, so checkboxes read the selection again.
    property int cmdRev: 0
    // Menu rows made from rig_commands.js: { id, item }.
    property var _cmdRows: []

    // Device Map Options (07 S98) and Keyboard Shortcuts (S100): small
    // windows of their own.
    DeviceMapOptionsWindow {
        id: _optionsWin
        opts: _opts
        onColorRequested: (key, hex) => _editorWin.openColorField("printAreaColor", hex, null)
    }
    DeviceMapShortcuts {
        id: _shortcutsWin
        menuBar: _menuBar
    }

    // --- Print & Export: every picture comes from RigRenderer ---------------

    // A hidden copy of the map draws each print, export and preview at its
    // own size; the map on screen is never touched.
    // 100 % comes from the background picture with the most detail; the
    // pictures' own sizes are read from their files (07 S83).
    RigRenderer {
        id: _renderer
        sizeOf: function(u) { return _hw.pictureSize(u) }
    }

    // An export is being drawn or written (07 S101): one at a time, so
    // Print & Export's Export buttons wait for it.
    property bool _exportDrawing: false
    property string _exportTarget: ""
    readonly property bool exportBusy: _exportDrawing || _hw.exporting === true

    Connections {
        target: _hw
        function onAreaSaved(ok, error) {
            if (ok)
                return
            console.warn("Device Mapping Editor export failed: " + _editorWin._exportTarget)
            // Which file and why (07 Q19), as Template export says.
            _dmExport.exportFailed(error || _hw.exportError() || "Export failed.")
        }
    }

    // --- mirror, and copy another device's layout ------------------------------

    property var savedLayouts: []
    property var _copyFrom: null

    DeviceMapCopyDialog { id: _copyDlg }

    // --- saved styles: the name for Save this style ----------------------------

    property string _styleKind: ""
    property string _styleFields: ""

    function askStyleName(kind, fieldsJson) {
        _styleKind = kind
        _styleFields = fieldsJson
        _styleNameDlg.open()
    }

    DeviceMapStyleNameDialog { id: _styleNameDlg }

    // --- layout templates (File → Templates) ---------------------------------

    property var templateList: []

    function refreshTemplates() {
        templateList = _hw.templates()
    }

    function layoutNow() {
        return editing ? editorNodesNow() : liveNodes
    }

    DismissibleDialog {
        id: _templateReplace
        property string pendingName: ""
        onConfirmed: _dmLayouts.saveTemplateAs(pendingName, true)
    }

    DeviceMapTemplateNameDialog { id: _templateNameDlg }

    // Rename, export, delete and import templates.
    DeviceMapTemplatesDialog { id: _templatesDlg }

    // File > Print & Export: its window, and the print area shown on the
    // map to move and resize while it is open.
    // Show Print Area is put back as it was when the window closes (34).
    property bool _printAreaBefore: false
    PrintExportWindow {
        id: _printWin
        host: _editorWin
        exporter: _dmExport
        onVisibleChanged: {
            if (!visible)
                _editorWin.setPrintAreaShown(_editorWin._printAreaBefore)
        }
        transientParent: _editorWin
    }

    // The mode badge at the right of the menu bar (07 S165, 04 S102): the
    // header "Mode: <name>" and the pill. A Labels Mode chosen by hand is
    // shown as the mode, with no pill.
    // Parts of the window in their own files; the editor's code names them as before.
    DeviceMapMenuParts { id: _menuParts }
    DeviceMapFileDialogs { id: _fileDlgs }
    readonly property var _starComp: _menuParts.starComp
    readonly property var _cmdItemComp: _menuParts.cmdItemComp
    readonly property var _cmdWhyComp: _menuParts.cmdWhyComp
    readonly property var _cmdMenuComp: _menuParts.cmdMenuComp
    readonly property var _cmdSepComp: _menuParts.cmdSepComp
    readonly property var _cmdKeyComp: _menuParts.cmdKeyComp
    readonly property var _bgPictureDialog: _fileDlgs.bgPictureDialog
    readonly property var _overlayDialog: _fileDlgs.overlayDialog
    readonly property var _choosePictureDialog: _fileDlgs.choosePictureDialog
    readonly property var _exportPngDialog: _fileDlgs.exportPngDialog
    readonly property var _exportJpgDialog: _fileDlgs.exportJpgDialog
    readonly property var _exportPdfDialog: _fileDlgs.exportPdfDialog
    readonly property var _templateExportFile: _fileDlgs.templateExportFile
    readonly property var _templateImportFile: _fileDlgs.templateImportFile
    readonly property var _arrangeMenu: _menuBar.menuArrange
    readonly property var _bgBanner: _mapHost.bgBanner
    readonly property var _cardComp: _mapHost.cardComp
    readonly property var _cardLoader: _mapHost.cardLoader
    readonly property var _chipsSide: _leftSlot.chipsSide
    readonly property var _copyBg: _copyDlg.copyBg
    readonly property var _copyMirror: _copyDlg.copyMirror
    readonly property var _deviceMenu: _menuBar.menuDevice
    readonly property var _editMenu: _menuBar.menuEdit
    readonly property var _fileMenu: _menuBar.menuFile
    readonly property var _formatMenu: _menuBar.menuFormat
    readonly property var _helpMenu: _menuBar.menuHelp
    readonly property var _insertMenu: _menuBar.menuInsert
    readonly property var _layersPanel: _rightSlot.layersPanel
    readonly property var _layersSide: _rightSlot.layersSide
    readonly property var _leaderMenu: _menuBar.menuLeader
    readonly property var _poolFloat: _leftSlot.poolFloat
    readonly property var _propsPanel: _rightSlot.propsPanel
    readonly property var _resFlick: _leftSlot.resFlick
    readonly property var _resRep: _leftSlot.resRep
    readonly property var _styleName: _styleNameDlg.styleName
    readonly property var _templateName: _templateNameDlg.templateName
    readonly property var _templatesMessage: _templatesDlg.templatesMessage
    readonly property var _viewMenu: _menuBar.menuView

    ModeBadge {
        objectName: "dmeModeBadge"
        z: 2
        anchors.right: parent.right
        anchors.rightMargin: Style.dp(10)
        anchors.top: parent.top
        height: _menuBar.height
        fixedMode: _editorWin.labelMode
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // The menu bar (07 S135), in its order; a separator between groups.
        DeviceMapMenuBar { id: _menuBar }

        // The view-only banner (D-FIXLIST-B1 item 1): one slim line under
        // the menu bar while the map is live (not editing), in the
        // Background-mode banner's look. No close button; hidden while
        // editing. Two texts (D-TESTLIST-1 item 4): with no device, how to
        // choose one (its "File › Device" link opens that menu); with a
        // device, its link starts editing as File › Edit Mapping does.
        DeviceMapViewOnlyBanner { id: _viewOnlyBanner }

        RowLayout {
            id: _mapRow
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 0
            onWidthChanged: Qt.callLater(_editorWin.fitSides)

            // Chips (07 S128-S131): a side panel on the left edge, folded to a
            // strip or out at its width. Pinned it takes its width from the
            // map area; unpinned it is drawn over the map (this slot's z).
            DeviceMapChipsSide { id: _leftSlot }

            DeviceMapCanvas { id: _mapHost }

            // Layers (07 S128-S131): a side panel on the right edge, as Chips.
            DeviceMapLayersSide { id: _rightSlot }
        }

        // The status line: the view's size, the plane being edited, what the
        // tool does, and the module file (its full path on hover).
        DeviceMapStatusBar { id: _statusLine }
    }

    Rectangle {
        parent: _mapHost
        visible: poolDrag && editing
        z: 2000
        width: Math.max(Style.dp(36), _ghostLab.implicitWidth + Style.dp(18))
        height: Style.dp(26)
        radius: Style.dp(13)
        x: poolX - width * 0.5
        y: poolY - height * 0.5
        color: "#14532D"
        border.color: "#4ADE80"
        border.width: Style.dp(1)
        Text {
            id: _ghostLab
            anchors.centerIn: parent
            text: poolName
            color: "#BBF7D0"
            font.pixelSize: Style.dp(11)
        }
    }

    function _toHex(c) {
        var r = Math.round(c.r * 255)
        var g = Math.round(c.g * 255)
        var b = Math.round(c.b * 255)
        if (r < 0) r = 0
        if (r > 255) r = 255
        if (g < 0) g = 0
        if (g > 255) g = 255
        if (b < 0) b = 0
        if (b > 255) b = 255
        var rs = r.toString(16)
        var gs = g.toString(16)
        var bs = b.toString(16)
        if (rs.length < 2) rs = "0" + rs
        if (gs.length < 2) gs = "0" + gs
        if (bs.length < 2) bs = "0" + bs
        return "#" + rs + gs + bs
    }

    MouseArea {
        property string noAction: "Takes the color under the pointer; color.pick sets one by value."
        id: _eyedrop
        parent: _editorWin.contentItem
        anchors.fill: parent
        z: 1000
        visible: _editorWin.eyedropField !== ""
        cursorShape: Qt.CrossCursor
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        onClicked: (m) => {
            if (m.button === Qt.RightButton) {
                _editorWin.eyedropField = ""
                return
            }
            var p = mapToItem(null, m.x, m.y)
            _dmPictures.takeEyedrop(p.x, p.y)
        }
        Keys.onEscapePressed: _editorWin.eyedropField = ""
    }

    DeviceMapColorPopup { id: _colorPop }
}
