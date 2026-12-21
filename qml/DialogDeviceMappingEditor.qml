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
import "helpers.js" as Helpers
import "confirm.js" as Confirm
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
                // A click flips 'checked': the tick follows the device shown.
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

    // followChange: the file changed elsewhere and the map follows it (not
    // an opening: a kept edit folder is left alone, it may be another
    // window's).
    function loadLive(followChange) {
        _hw.responseBegin("map.load_live")
        try {
            return _loadLiveSteps(followChange)
        } finally {
            _hw.responseEnd("map.load_live")
            if (_canPaint) {
                _hw.responseMark("window.first_paint")
                _paintFrames = 2
                _editorWin.update()
            } else {
                _dropPaintMark()
            }
        }
    }

    // The card is made again when the device changes (Repeater model); the
    // step ends in the Loader's onLoaded.
    function cardSource() {
        _hw.responseBegin("card.create")
        return _cardComp
    }

    property string _damageSaid: ""

    function _loadLiveSteps(followChange) {
        if (_hw.setDeviceGuid)
            _hw.setDeviceGuid(targetGuid)
        // An edit that never finished (the program closed mid-edit, 07 S36):
        // its temporary folder is dropped, or a Save cut short is put back.
        // Kept while unsaved edits wait to be offered: Restore and Not now
        // keep its pictures, Discard drops them (putSavedMapBack).
        if (!followChange && !editing && targetName.length)
            _hw.recoverEdit(targetName)
        _fileParts = filePartsNow()
        var text = _hw.load(targetName)
        // A damaged module file is said in this window, not only in a box behind it (35).
        // Said once per file: a live reload doesn't repeat it.
        var damaged = String(_hw.moduleDamage(targetName) || "")
        var damageLine = damaged.length ? targetName + "'s module file is damaged." : ""
        if (damageLine.length && damageLine !== _damageSaid)
            say(damageLine, true)
        _damageSaid = damageLine
        _hw.responseBegin("map.parse")
        var doc = parseDoc(text)
        _hw.responseEnd("map.parse")
        if (!doc || !doc.nodes) {
            return false
        }
        // Both planes are nodes (07 S111).
        liveNodes = JSON.parse(JSON.stringify(doc.nodes))
        _hw.responseBegin("map.hydrate")
        hydrateOverlays(liveNodes)
        notePhoto(liveNodes)
        _hw.responseEnd("map.hydrate")
        _hw.responseBegin("map.apply_ui")
        if (doc.ui)
            applyUi(doc.ui)
        applyGridToEditor()
        applyViewToFace()
        _hw.responseEnd("map.apply_ui")
        return true
    }

    // File › Edit Mapping, Ctrl+E and the view-only banner's link all
    // start editing here, with the same refusals (D-FIXLIST-B1).
    readonly property bool canEnterEdit: !editing && targetName.length > 0

    function editorNodesNow() {
        var ed = _cardLoader.item ? _cardLoader.item.editorItem : null
        if (ed && ed.nodes && ed.nodes.length)
            return ed.nodes
        return workNodes
    }

    // The map at the start of this edit as the editor tidied it (default
    // leaders, names, stacking filled in): tidying is not a change. null:
    // compared with the saved map (a restored or copied map, or before the
    // editor is done).
    property var editBase: null
    property bool _baseWanted: false

    function isDirty() {
        if (!editing)
            return false
        // The print area, print setup or guides changed in this edit.
        if (editUiChanged())
            return true
        // Both planes are nodes: a background change (a picture added,
        // replaced, moved or cleared) shows here too (07 S30). A new
        // picture always has a name of its own (07 S107).
        try {
            var now = JSON.stringify(editorNodesNow())
            var base = editBase !== null ? editBase : JSON.stringify(liveNodes)
            return now !== base
        } catch (e) {
            return true
        }
    }

    // --- recovery copies (Device Map Options → Recovery copies) -----------

    property string _lastRecovery: ""
    property var _pendingRecovery: null

    // After a device opens, or on Edit: offer unsaved edits a crash left
    // behind. True when the offer is shown.
    function offerRecovery() {
        _hw.responseBegin("window.map_editor_offer_recovery")
        try {
            return _dmRecovery._offerRecoverySteps()
        } finally {
            _hw.responseEnd("window.map_editor_offer_recovery")
        }
    }

    // The recovery copy was discarded: the pictures its edit kept go and the
    // saved map (both planes) reads again (07 S34).
    function putSavedMapBack() {
        if (editing || !targetName.length || !_hw.cancelEdit(targetName))
            return
        loadLive()
    }

    // Another device (or a blank page) is about to show: an offer still open
    // is put off, never applied to the next device or deleted.
    function dropRecoveryOffer() {
        if (!_pendingRecovery && !_recoverGate.opened)
            return
        _dmRecovery.putOffRecovery()
        if (_recoverGate.opened)
            _recoverGate.close()
    }

    Timer {
        id: _recoveryTimer
        interval: Math.max(10, Number(_opts.values["recovery-seconds"]) || 60) * 1000
        repeat: true
        running: _editorWin.editing && _opts.values["recovery-copies"] !== false
        onTriggered: _dmRecovery.recoveryNow()
    }

    function discardEdit() {
        if (editing) {
            _dmEdit.endEditUnsaved()
            // So do the print area, print setup and guides (07 Q1).
            _dmView.restoreEditUi()
        }
        _editUi = null
        editBase = null
        _baseWanted = false
        editing = false
        workNodes = []
        selectedId = ""
        notePhoto(liveNodes)
        // The discarded edits leave no undo steps behind: start the history
        // again from the live map once it is back on screen.
        Qt.callLater(function() {
            var e = _ed()
            if (e)
                e.seedHist()
        })
    }

    function requestLeaveForAppQuit() {
        show()
        raise()
        requestActivate()
        if (_allowClose || !editing || !isDirty()) {
            if (!_allowClose)
                _dmEdit.endEditUnsaved()
            _allowClose = true
            close()
            Qt.quit()
            return
        }
        askLeave("appquit")
    }

    function finishLeave() {
        if (leaveKind === "close") {
            _dmPictures.dropUnusedPictures()
            editing = false
            _allowClose = true
            close()
        } else if (leaveKind === "switch") {
            finishSwitch(pendingDevice)
        } else if (leaveKind === "blank") {
            clearToBlank()
        } else if (leaveKind === "cancel") {
            // Saved: leave Edit (the saved map is what shows).
            discardEdit()
        } else if (leaveKind === "appquit") {
            _dmPictures.dropUnusedPictures()
            _allowClose = true
            close()
            Qt.quit()
        }
    }

    function currentNode() {
        var ed = _cardLoader.item ? _cardLoader.item.editorItem : null
        if (ed && ed.selectedId) {
            return ed.nodeAt(ed.selectedId)
        }
        return null
    }

    function openColorField(field, hex, anchorItem) {
        if (!_colorPop)
            return
        _colorPop.openField(field, hex, anchorItem)
    }

    function applySelected() {
        var n = currentNode()
        selectedId = n ? n.id : ""
    }

    // No map: an empty background, never another device's pictures (07 S11).
    function showBlank() {
        liveNodes = []
        workNodes = []
        photoOverride = ""
    }

    function clearToBlank() {
        _hw.responseBegin("window.map_editor_blank")
        try {
            _clearToBlankSteps()
        } finally {
            _hw.responseEnd("window.map_editor_blank")
        }
    }

    function _clearToBlankSteps() {
        dropRecoveryOffer()
        discardEdit()
        faceLive = false
        _hw.responseBegin("card.swap")
        targetName = ""
        _hw.responseEnd("card.swap")
        loadedDevice = ""
        pendingDevice = ""
        showBlank()
    }

    function openBlank() {
        // On the device it was last on (a device that is gone: empty, as before).
        var last = rememberedDevice()
        if (last) {
            openForDevice(last.name, last.guid)
            return
        }
        if (editing && isDirty()) {
            pendingDevice = ""
            show()
            raise()
            requestActivate()
            askLeave("blank")
            return
        }
        clearToBlank()
        show()
        raise()
        requestActivate()
    }

    function finishSwitch(next) {
        _hw.responseBegin("window.map_editor_switch")
        try {
            _finishSwitchSteps(next)
        } finally {
            _hw.responseEnd("window.map_editor_switch")
        }
    }

    function _finishSwitchSteps(next) {
        var name = String(next || "")
        if (!name.length) {
            pendingDevice = ""
            return
        }
        dropRecoveryOffer()
        discardEdit()
        _hw.responseBegin("card.swap")
        // One card for the new device (cardKey follows both): with the name changed
        // first, a card for the new name and the old device was made and thrown away.
        targetName = ""
        targetGuid = pendingGuid
        targetName = name
        _hw.responseEnd("card.swap")
        loadedDevice = name
        rememberDevice(name, pendingGuid)
        // This device's own map only; never the previous device's (07 S11).
        if (!loadLive())
            showBlank()
        pendingDevice = ""
        Qt.callLater(offerRecovery)
    }

    // The device this window is on is kept, for the next time it opens (07 S2,
    // gripe 74).
    function rememberDevice(name, guid) {
        _opts.setLastDevice(String(name || ""), String(guid || ""))
    }

    // The device kept as the last one, as the device list has it now: {name,
    // guid}; null when none was kept or it is not there any more.
    function rememberedDevice() {
        var last = _opts.lastDevice() || {}
        var name = String(last.name || "")
        var guid = String(last.guid || "")
        if (!name.length)
            return null
        var rows = _devices.listRows() || []
        for (var i = 0; i < rows.length; i++) {
            var same = guid.length ? sameGuid(rows[i].guid, guid) : String(rows[i].name || "") === name
            if (same)
                return { name: String(rows[i].name || ""), guid: String(rows[i].guid || "") }
        }
        return null
    }

    function openForDevice(name, guid) {
        var next = String(name || "")
        pendingGuid = String(guid || "")
        if (!next.length)
            return
        if (next === loadedDevice && sameGuid(pendingGuid, targetGuid) && faceLive) {
            show()
            raise()
            requestActivate()
            return
        }
        if (editing && isDirty()) {
            pendingDevice = next
            show()
            raise()
            requestActivate()
            askLeave("switch")
            return
        }
        finishSwitch(next)
        show()
        raise()
        requestActivate()
    }

    // --- the control API's action list (13 S118-S127) --------------------------
    // One declaration: the Insert, Arrange, Leader, Format and Edit commands
    // come from rig_commands.js (RigCommands.actions); the rest are the
    // window's own below. A menu item, a key, a button and the API all run the
    // same function (act(id, args) runs one of these by its id).
    property string _actions: ""
    readonly property string _needEdit: "Start editing the device map first (File > Edit Mapping)."
    readonly property string _needDevice: "Choose a device first."

    function act(id, args) {
        if (!_actions.length)
            return undefined
        return Commands.runOwn(_actions, "deviceMap." + id, args || {})
    }

    function _registerActions() {
        if (_actions.length)
            return
        _actions = Commands.openWindow(_editorWin, "deviceMap")
        Commands.defineActions(_actions, RigCommands.actions(_editorWin._ed, function(id) {
            if (id.indexOf("edit.") === 0)
                _editorWin.runEdit(id)
            else
                _editorWin.runCmd(id)
        }))
        Commands.defineActions(_actions, _dmActions._windowActions())
    }

    function _unregisterActions() {
        if (!_actions.length)
            return
        var t = _actions
        _actions = ""
        Commands.closeWindow(t)
    }

    Component.onDestruction: _unregisterActions()

    // The handlers the menu items had inline, now named so the menu and the
    // action share them.
    function armPrintArea() {
        var e = _ed()
        if (!e)
            return
        setPrintAreaShown(true)
        e.printAreaArm = true
        if (e.showFindMessage)
            e.showFindMessage("Drag on the map to set the print area. Esc cancels.")
    }
    function openPrintAreaColor() {
        var e = _ed()
        openColorField("printAreaColor", (e && e.printAreaColor.length) ? e.printAreaColor : String(Style.dangerBright), null)
    }
    function askDeleteTemplate(name) {
        Confirm.ask(_editorWin.contentItem, {
            title: "Delete template “" + name + "”?",
            text: "Layouts you made from it don't change.",
            undoable: false,
            action: "Delete Template",
            onAccept: function() {
                _hw.deleteTemplate(name)
                _editorWin.refreshTemplates()
            }
        })
    }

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
        Qt.callLater(offerRecovery)
    }

    DismissibleDialog {
        id: _recoverGate
        onConfirmed: _dmRecovery.restoreRecovery()
        onDiscarded: {
            _editorWin._pendingRecovery = null
            _dmRecovery.clearRecovery()
            _editorWin.putSavedMapBack()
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
        statusText = text === undefined || text === null ? "" : String(text)
        statusFailed = failed === true
        statusUndoText = undoText ? String(undoText) : ""
        _statusUndo = typeof onUndo === "function" ? onUndo : null
        var e = _ed()
        _statusHistAt = e ? e.histAt : -1
    }

    function clearStatus() {
        showStatus("")
    }

    // The user did something: the message is old. A history step counts only
    // when it is not the one the message was made for.
    function statusActed(anyStep) {
        if (!statusText.length)
            return
        var e = _ed()
        if (anyStep || !e || e.histAt !== _statusHistAt)
            clearStatus()
    }

    function say(text, failed) {
        showStatus(text, failed === true)
    }

    // Something the user asked for did not happen: say so, in red. Asked
    // from the Templates window, it says so there.
    function tellFailure(title, message) {
        var text = message || (title + ".")
        if (_templatesDlg.opened)
            _templatesMessage.show(text, true)
        else
            say(text, true)
    }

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

    // Reset Layout (07 S61): the shared question (01 S140).
    function askResetLayout() {
        return Confirm.ask(_editorWin.contentItem, {
            title: "Reset the layout?",
            text: "This clears everything from the map: chips, leaders, hotspots, drawings, text boxes, images and tables. Your actions don't change. Choose File › Cancel to leave without keeping the reset, or Save to keep the empty map.",
            note: "Ctrl+Z brings the layout back.",
            action: "Reset Layout",
            onAccept: function() { _dmView.resetLayout() }
        })
    }

    // Help (F1): the one Help window on the Device Mapping Editor chapter (01 S128).
    function openGuide() {
        Helpers.createComponent("DialogHelp.qml", { chapter: "device-mapping-editor" })
    }

    function _ed() {
        return _cardLoader.item ? _cardLoader.item.editorItem : null
    }

    // What Ctrl+C copied, kept when another device's map opens (each map
    // has its own editor: copy on one stick, paste on the other).
    property var keptCopy: []
    property int keptCopySerial: -1

    function carryCopy(card) {
        Qt.callLater(function() {
            var e = card ? card.editorItem : null
            if (!e)
                return
            if (keptCopy.length) {
                e.copiedNodes = keptCopy
                e.clipSerial = keptCopySerial
            }
            // Both, whichever changes last: the copy and the clipboard
            // count it was made at (a stale count pasted the clipboard's
            // picture instead of the copy on the next device).
            function keep() {
                _editorWin.keptCopy = e.copiedNodes || []
                _editorWin.keptCopySerial = e.clipSerial
            }
            e.copiedNodesChanged.connect(keep)
            e.clipSerialChanged.connect(keep)
        })
    }

    // Press to find, a pressed control with no chip (07 S163). Option "Filter
    // the pool to a control that isn't on the map" on: the filter becomes its
    // name. Off: the filter stays; the pool scrolls to the control's entry and
    // lights it for about 2 s, and the note says so when the filter hides it.
    property string poolFlashKey: ""
    function findInPool(label, kind, hwId) {
        if (_opts.values["find-filters-pool"] === true) {
            poolFilter = label
            return
        }
        var e = _ed()
        var leaf = (e && e.leafKind) ? e.leafKind : function(k) { return k }
        var at = -1
        for (var i = 0; i < resItems.length; i++) {
            var row = resItems[i]
            if (row && row.hwId === hwId && leaf(row.kind) === leaf(kind)) {
                at = i
                break
            }
        }
        if (at < 0) {
            if (e && (poolFilter || "").trim().length)
                e.showFindMessage(label + " isn't on the map yet. It's in the pool. Clear the filter to see it.")
            return
        }
        poolFlashKey = resItems[at].key
        _poolFlashTimer.restart()
        scrollPoolTo(at)
    }

    // Brings the pool entry at index i into view.
    function scrollPoolTo(i) {
        var item = _resRep.itemAt(i)
        if (!item)
            return
        var top = item.y - Style.dp(4)
        _resFlick.contentY = Math.max(0, Math.min(top, _resFlick.contentHeight - _resFlick.height))
    }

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
    function restoreSides() {
        sidesRestored = true
        chipsSqueezed = false
        layersSqueezed = false
        var sides = [[_chipsSide, "chips"], [_layersSide, "layers"]]
        for (var i = 0; i < sides.length; i++) {
            var st = _opts.sidePanelState(sides[i][1]) || {}
            // Kept in logical px at 100 % UI scale.
            // A width that isn't a positive number leaves the panel's own width
            // (a NaN width is ignored by Qt and left the drawer drawn ajar).
            var kept = Number(st.width)
            if (kept > 0)
                sides[i][0].panelWidth = kept * Style.dp(1)
            sides[i][0].pinned = !!st.pinned
            sides[i][0].open = !!st.open
        }
        readPanelStore()
        Qt.callLater(fitSides)
    }

    // A strip, pin, fold arrow, resize, the View menu or a map click
    // changed a side panel: kept, and the user's choice from now on.
    // While a narrow window has unpinned it (S131), the pin it shows is the
    // window's, not the user's: opening or folding the drawer keeps only
    // open and width, and the kept pin stays for the next window. A click
    // on the pin itself keeps the pin.
    function sideChangedByUser(panel, id) {
        var squeezed = id === "chips" ? chipsSqueezed : layersSqueezed
        var state = { width: panel.panelWidth / Style.dp(1), open: panel.open }
        if (!squeezed || panel.pinned)
            state.pinned = panel.pinned
        if (id === "chips") {
            chipsSqueezed = false
        } else {
            layersSqueezed = false
        }
        _opts.setSidePanelState(id, state)
    }

    // The Layers/Properties divider's share (Layers' part) and the print
    // area's frame, kept in the Device Map settings (07 S99). The store's
    // getters are slots: read again whenever it says something changed.
    property real propsSplit: 0.6
    property bool printAreaOn: false
    function readPanelStore() {
        propsSplit = Number(_opts.propsSplit()) || 0.6
        printAreaOn = !!_opts.printAreaShown()
        propsOn = !!_opts.propsShown()
    }
    Connections {
        target: _opts
        function onPanelsChanged() { _editorWin.readPanelStore() }
    }

    // View > Show Print Area: the print area's frame on the map.
    function setPrintAreaShown(on) {
        printAreaOn = !!on
        _opts.setPrintAreaShown(!!on)
    }

    // View > Reset Panels (07 S99): the side panels and the divider as
    // they first were.
    function resetPanels() {
        _opts.resetPanels()
        propsOn = true
        restoreSides()
    }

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
    // Edit > Cut / Copy / Paste / Duplicate / Delete / Select All and their
    // keys (07 S136 S137): through rig_commands.js, as the right-click rows,
    // so Repeat sees menus and keys. The Chips pool and the selection follow
    // from the editor's nodesChanged / historyChanged (deferHistory), for
    // every way in (menus, keys, right-click).
    function runEdit(id) {
        var e = _ed()
        if (!editing || !e)
            return
        if (id === "edit.delete") {
            _dmCommands.deleteOrBreak()
            return
        }
        if (RigCommands.enabled(e, id)) {
            statusActed(true)
            RigCommands.run(e, id)
        }
    }

    // --- favourites (07 S136) -------------------------------------------------
    // Command ids kept by Device Map Options (a program setting); the star on
    // a menu-bar row adds or removes one, the right-click menu shows them.
    readonly property bool favouritesReady: typeof _opts.toggleFavourite === "function"
    readonly property var favouriteIds: (favouritesReady && _opts.favourites) ? _opts.favourites : []
    function isFavourite(id) {
        var list = favouriteIds || []
        for (var i = 0; i < list.length; i++) {
            if (list[i] === id)
                return true
        }
        return false
    }
    function toggleFavourite(id) {
        if (favouritesReady && id)
            _opts.toggleFavourite(id)
    }
    function removeFavourite(id) {
        if (typeof _opts.removeFavourite === "function" && id)
            _opts.removeFavourite(id)
    }
    Connections {
        target: _opts
        ignoreUnknownSignals: true
        function onFavouritesChanged() { _dmCommands.applyFavouritesToEditor() }
        function onFavouritesShownChanged() { _dmCommands.applyFavouritesToEditor() }
    }
    Component {
        id: _starComp
        Text {
            id: _star
            property string cmdId: ""
            property var row: null
            readonly property bool on: _editorWin.isFavourite(cmdId)
            objectName: "dmeStar_" + cmdId
            visible: _editorWin.favouritesReady && !!row
                && (_rowHover.hovered || row.highlighted || _starArea.containsMouse)
            anchors.right: parent ? parent.right : undefined
            anchors.rightMargin: Style.dp(8)
            anchors.verticalCenter: parent ? parent.verticalCenter : undefined
            text: on ? "★" : "☆"
            color: on ? Style.menuAccent : Style.menuHint
            font.pixelSize: Style.menuTextPx
            // Toggles the favourite; the row itself does not run.
            function toggle() { _editorWin.toggleFavourite(cmdId) }
            // The row's hover (its own follows the platform's hover setting).
            HoverHandler {
                id: _rowHover
                parent: _star.row
            }
            MouseArea {
                property string actionId: "deviceMap.favourite.toggle"
                id: _starArea
                anchors.fill: parent
                anchors.margins: -Style.dp(4)
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onClicked: _editorWin.act("favourite.toggle", {command: _star.cmdId})
            }
        }
    }

    // The window's width, a panel's pin or width changed: with too little
    // room for the map, Chips then Layers unpin and fold; with room again
    // they come back, Layers first (S131).
    function fitSides() {
        if (!editing)
            return
        var room = _mapRow.width - 2 * Style.dp(10)
        var strip = _chipsSide.stripWidth
        function tooNarrow() {
            return room - _chipsSide.takenWidth - _layersSide.takenWidth < mapMinWidth
        }
        if (tooNarrow() && !chipsSqueezed && _chipsSide.pinned && _chipsSide.open) {
            chipsSqueezed = true
            _chipsSide.pinned = false
            _chipsSide.open = false
        }
        if (tooNarrow() && !layersSqueezed && _layersSide.pinned && _layersSide.open) {
            layersSqueezed = true
            _layersSide.pinned = false
            _layersSide.open = false
        }
        if (layersSqueezed && !_layersSide.open
                && room - _chipsSide.takenWidth - _layersSide.shownWidth >= mapMinWidth) {
            layersSqueezed = false
            _layersSide.pinned = true
            _layersSide.open = true
        }
        if (chipsSqueezed && !layersSqueezed && !_chipsSide.open
                && room - _chipsSide.shownWidth - _layersSide.takenWidth >= mapMinWidth) {
            chipsSqueezed = false
            _chipsSide.pinned = true
            _chipsSide.open = true
        }
    }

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

    // Help's Show me › into this window (07 S126, D-07-PLANES-FOLLOWUP
    // Q1a): brings the window forward (on the first device when none is
    // shown), shows the place named and hands it to pulse: a menu's title
    // in the bar (dmeMenu…), the Chips or Layers side panel brought out
    // (chipsSide, layersSide), Properties under Layers (propsPanel), the
    // banner in Background mode (dmeBgBanner) or the Background row in
    // Layers in Foreground mode (dmeBgRow).
    // Returns "" or why not, which the message line says too.
    function revealForHelp(name, pulse) {
        var menu = _helpMenus.hasOwnProperty(name)
        if (!menu && ["chipsSide", "layersSide", "propsPanel", "dmeBgBanner", "dmeBgRow"].indexOf(name) < 0)
            return "No such place in the Device Mapping Editor: " + name
        show()
        raise()
        requestActivate()
        if (!targetName.length && _inputDeviceItems.count > 0) {
            var first = _inputDeviceItems.objectAt(0)
            openForDevice(first.name, first.guid)
        }
        var why = ""
        var needsEdit = !menu || _helpEditOnlyMenus.indexOf(name) >= 0
        if (needsEdit && !targetName.length)
            why = "Choose a device from the File menu first."
        else if (needsEdit && (!editing || !_ed()))
            why = "Start editing the map to see this."
        else if (name === "propsPanel" && !propsHasSelection)
            why = "Select an item to see its Properties."
        if (why !== "") {
            say(why)
            return why
        }
        var item = null
        if (menu) {
            item = _dmCommands.menuBarItem(name)
        } else if (name === "chipsSide") {
            // Chips folds by itself in Background mode (07 S130).
            _dmPlanes.setEditPlane("foreground")
            _chipsSide.unfold()
            item = _chipsSide
        } else if (name === "layersSide") {
            _layersSide.unfold()
            item = _layersSide
        } else if (name === "propsPanel") {
            propsOn = true
            _layersSide.unfold()
            item = _propsPanel
        } else if (name === "dmeBgBanner") {
            _dmPlanes.setEditPlane("background")
            item = _bgBanner
        } else if (name === "dmeBgRow") {
            _dmPlanes.setEditPlane("foreground")
            _layersSide.unfold()
            item = _layersPanel.bgRowPart("dmeBgRow")
        }
        if (!item || !item.visible)
            return "Can't show this now"
        if (typeof pulse === "function")
            pulse(item)
        return ""
    }

    Timer {
        id: _planeViewTimer
        interval: 300
        onTriggered: {
            var e = _editorWin._ed()
            if (e && Number(_opts.values["bm-bg-opacity"]) !== Number(e.bgViewOpacity))
                _opts.set("bm-bg-opacity", Number(e.bgViewOpacity))
        }
    }

    // Move to Background / Foreground (07 S121): the message line says so,
    // with Undo.
    function notePlaneMoved(plane, count) {
        if (!(count > 0))
            return
        showStatus("Moved to " + (plane === "background" ? "Background" : "Foreground"),
                   false, "Undo", function() { var e = _ed(); if (e) e.undo() })
    }

    Connections {
        target: _cardLoader.item ? _cardLoader.item.editorItem : null
        ignoreUnknownSignals: true
        function onPlaneMoved(plane, count) { _editorWin.notePlaneMoved(plane, count) }
    }

    // Background > Add Picture to Background… (07 S40): the top background
    // layer, fitted to the photo frame; the file waits in the edit's
    // temporary folder until Save. One Undo step.
    function addBackgroundPicture(fileUrl) {
        var e = _ed()
        if (!editing || !e || !targetName.length)
            return ""
        _hw.notePictureFolder(fileUrl)
        var why = _hw.pictureRefusal(fileUrl)
        if (why.length) {
            say(why, true)
            return ""
        }
        var rel = _hw.copyOverlay(fileUrl, targetName)
        if (!rel.length) {
            say("The background image couldn't be added.", true)
            return ""
        }
        var id = e.addOverlay(rel, _hw.imageUrl(rel),
                              { plane: "background", fitFrame: true, aspect: _hw.imageAspect(rel) })
        say("Added to the background. Undo takes it away.")
        return id
    }

    // Eyedropper: the next click anywhere in the window takes the colour
    // under it for the picker's field; Esc gives up.
    property string eyedropField: ""

    // New picture layers, each sized to its picture; a drop point centres
    // them there (several step down and right). One undo step for all.
    function addPictures(rels, at) {
        var e = _ed()
        if (!e || !rels || !rels.length) {
            say("There's no image here to add.", true)
            return
        }
        var ids = []
        for (var i = 0; i < rels.length; i++) {
            var opts = { aspect: _hw.imageAspect(rels[i]), noBump: true }
            if (at) {
                opts.fx = at.fx + i * 0.03
                opts.fy = at.fy + i * 0.03
            }
            ids.push(e.addOverlay(rels[i], _hw.imageUrl(rels[i]), opts))
        }
        e.setSelection(ids)
        e.bump()
    }

    // Picture files dropped on the map (from Explorer or another program).
    function dropPictures(urls, x, y, from) {
        var e = _ed()
        if (!e)
            return false
        if (!editing) {
            e.showFindMessage("Click Edit Mapping first, then drop the image again.")
            return false
        }
        var p = e.mapFromItem(from, x, y)
        var rels = _hw.importPictureFiles(urls, targetName)
        if (!rels || rels.length === 0) {
            // Nothing was an image: the store's own words for the first refused file (32).
            for (var i = 0; i < urls.length; i++) {
                var why = String(_hw.pictureRefusal(urls[i]) || "")
                if (why.length) {
                    say(why, true)
                    return false
                }
            }
        }
        addPictures(rels, { fx: e.xToFx(p.x), fy: e.yToFy(p.y) })
        return rels.length > 0
    }

    function applyViewToFace() {
        if (!faceLive)
            return
        var f = _cardLoader.item
        if (!f || !f.zoomFit)
            return
        var z = (viewPctSave || 1) * f.zoomFit
        f.zoom = Math.max(f.zoomMin, Math.min(f.zoomMax, z))
        f.panX = viewPanX
        f.panY = viewPanY
        if (f.clampPan)
            f.clampPan()
    }

    function applyUi(ui) {
        if (!ui)
            return
        if (ui.gridOn === true || ui.gridOn === false)
            gridOn = ui.gridOn
        if (ui.snapOn === true || ui.snapOn === false)
            snapOn = ui.snapOn
        if (ui.snapEntOn === true || ui.snapEntOn === false)
            snapEntOn = ui.snapEntOn
        if (ui.gridSize >= 1)
            gridSize = ui.gridSize
        if (ui.viewPct > 0)
            viewPctSave = ui.viewPct
        if (ui.panX === ui.panX)
            viewPanX = ui.panX
        if (ui.panY === ui.panY)
            viewPanY = ui.panY
        guidesX = Array.isArray(ui.guidesX) ? ui.guidesX : []
        guidesY = Array.isArray(ui.guidesY) ? ui.guidesY : []
        if (ui.guidesOn === true || ui.guidesOn === false)
            guidesOn = ui.guidesOn
        var a = ui.printArea
        printArea = (a && a.fw > 0 && a.fh > 0) ? { fx: +a.fx, fy: +a.fy, fw: +a.fw, fh: +a.fh } : null
        var p = ui.print || {}
        printSetup = {
            paper: (p.paper === "fit" || paperInches[p.paper]) ? p.paper : "fit",
            landscape: p.landscape === true,
            margin: marginInches[p.margin] !== undefined ? p.margin : "quarter",
            scale: (p.scale >= 10 && p.scale <= 800) ? Math.round(p.scale) : 100,
            light: p.light === true,
            // Include background (07 S123): on unless turned off.
            includeBg: p.includeBg !== false
        }
    }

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

    // The print area's shape on the chosen paper (width / height inside the
    // margins), or 0 for "fit" (any shape).
    function printAspect() {
        var p = paperInches[printSetup.paper]
        if (!p)
            return 0
        var m = 2 * (marginInches[printSetup.margin] || 0)
        var w = (printSetup.landscape ? p[1] : p[0]) - m
        var h = (printSetup.landscape ? p[0] : p[1]) - m
        return h > 0 ? w / h : 0
    }

    // A Print & Export setting changed: kept with the map; a new paper or
    // orientation reshapes the print area round its middle.
    function setPrint(key, value) {
        var next = {}
        for (var k in printSetup)
            next[k] = printSetup[k]
        next[key] = value
        printSetup = next
        var e = _ed()
        if (e) {
            e.printAspect = printAspect()
            if (key === "paper" || key === "landscape" || key === "margin")
                e.reshapePrintArea()
        }
        persistUi()
    }

    // Export pixels for each editor pixel on screen: the scale over the
    // bottom background picture's own pixels (none: the page 1920 px wide,
    // 07 S83); the renderer works it out. The same export at any window size.
    function exportFactor() {
        var e = _ed()
        if (!e)
            return 1
        return _renderer.exportFactor(e, printSetup.scale)
    }

    // The export's size in pixels: the print area at the scale, no side
    // over 16384.
    function exportPixels() {
        var e = _ed()
        if (!e)
            return { w: 0, h: 0 }
        var r = e.printAreaRect()
        var f = exportFactor()
        f = Math.min(f, 16384 / Math.max(1, r.w, r.h))
        return { w: Math.max(1, Math.round(r.w * f)), h: Math.max(1, Math.round(r.h * f)) }
    }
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

    function zoomToPage() {
        var e = _ed()
        var f = e ? e.face : null
        if (!f || !f.zoomToPage)
            return
        f.zoomToPage()
        _dmView.captureView()
        persistUi()
    }

    function zoomToSelection() {
        var e = _ed()
        if (e && e.zoomToSelection()) {
            _dmView.captureView()
            persistUi()
        }
    }

    function applyGridToEditor() {
        if (!faceLive)
            return
        var e = _cardLoader.item ? _cardLoader.item.editorItem : null
        if (!e)
            return
        e.gridOn = gridOn
        e.snapOn = snapOn
        e.snapEntOn = snapEntOn
        e.gridSize = gridSize
        e.rulerGuidesX = guidesX.slice()
        e.rulerGuidesY = guidesY.slice()
        e.guidesOn = guidesOn
        e.printArea = printArea
        e.printAspect = printAspect()
        _dmView.applyOptionsToEditor()
        if (e.repaint)
            e.repaint()
        applyViewToFace()
        _dmPlanes.applyPlaneViewToEditor()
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

    function editUiChanged() {
        return editing && _editUi !== null
            && JSON.stringify(_dmView.editUiNow()) !== JSON.stringify(_editUi)
    }

    function persistUi() {
        // No device: nothing to keep them in (they used to go to a built-in
        // default device's file).
        if (!targetName.length)
            return
        var text = _hw.load(targetName)
        var doc = parseDoc(text)
        // No module file: zoom, grid, guides and the print area don't make
        // one (it showed up as an empty input module, or, in Edit, a file
        // with the old map). They wait here; Save writes them (07 S29, S96).
        if (!doc)
            return
        var ui = _dmView.uiBag()
        if (editing) {
            // In Edit the print area, print setup and guides wait for Save.
            var kept = doc.ui || {}
            for (var i = 0; i < editUiKeys.length; i++) {
                var key = editUiKeys[i]
                if (kept[key] === undefined)
                    delete ui[key]
                else
                    ui[key] = kept[key]
            }
        }
        _hw.saveUi(targetName, JSON.stringify({ ui: ui }))
    }

    function setGridPref(key, val) {
        if (key === "gridOn") gridOn = val
        else if (key === "snapOn") snapOn = val
        else if (key === "snapEntOn") snapEntOn = val
        else if (key === "gridSize") gridSize = val
        applyGridToEditor()
        persistUi()
    }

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
    function refreshKeysHere() {
        var here = !(_shortcutsWin.visible && _shortcutsWin.contentItem.activeFocus)
                   && !(_optionsWin.visible && _optionsWin.contentItem.activeFocus)
        if (keysHere !== here)
            keysHere = here
    }
    Connections {
        target: _shortcutsWin
        function onVisibleChanged() { _editorWin.refreshKeysHere() }
    }
    Connections {
        target: _shortcutsWin.contentItem
        function onActiveFocusChanged() { _editorWin.refreshKeysHere() }
    }
    Connections {
        target: _optionsWin
        function onVisibleChanged() { _editorWin.refreshKeysHere() }
    }
    Connections {
        target: _optionsWin.contentItem
        function onActiveFocusChanged() { _editorWin.refreshKeysHere() }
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
    // goes up as a menu opens, so ticks read the selection again.
    property int cmdRev: 0
    function cmdOk(id) {
        var e = _ed()
        return editing && !!e && !!RigCommands.enabled(e, id)
    }
    function runCmd(id) {
        var e = _ed()
        if (editing && e && RigCommands.enabled(e, id)) {
            statusActed(true)
            RigCommands.run(e, id)
        }
    }

    // Menu rows made from rig_commands.js: { id, item }.
    property var _cmdRows: []

    // The rows' texts again (the rotate step follows Device Map Options).
    function refreshCommandTexts() {
        cmdRev++
        var entries = RigCommands.list(_ed()) || []
        var byId = {}
        for (var i = 0; i < entries.length; i++)
            byId[entries[i].id] = entries[i]
        for (var j = 0; j < _cmdRows.length; j++) {
            var c = byId[_cmdRows[j].id]
            if (c)
                _cmdRows[j].item.text = c.text
        }
    }

    Component {
        id: _cmdItemComp
        ThemedMenuItem {
            property string cmdId: ""
            actionId: "deviceMap." + cmdId
            // Worked out again each time its menu opens (cmdRev goes up in
            // refreshCommandTexts): what the editor's state changes without
            // telling (a picture's shape, the stacking) is read fresh (07 S161).
            enabled: { _editorWin.cmdRev; return _editorWin.cmdOk(cmdId) }
            // Greyed out: why, as its tooltip (07 S121); "" when there is no
            // reason to give.
            readonly property string whyText: {
                _editorWin.cmdRev
                if (enabled || !_editorWin.editing || typeof RigCommands.whyDisabled !== "function")
                    return ""
                var e = _editorWin._ed()
                return e ? String(RigCommands.whyDisabled(e, cmdId) || "") : ""
            }
            // On/off commands (Crop, ID Column) show a tick (07 S134).
            checkable: !!RigCommands.CHECKABLE[cmdId]
            checked: { _editorWin.cmdRev; var e = _editorWin._ed(); return checkable && RigCommands.checked(e, cmdId) }
            onTriggered: _editorWin.runCmd(cmdId)
            Component.onCompleted: _dmCommands.addStar(this, cmdId)
        }
    }
    // A disabled row gets no hover of its own, so an item over the menu's list watches
    // the pointer and shows the reason of the greyed row under it.
    Component {
        id: _cmdWhyComp
        Item {
            objectName: "dmeCmdWhy"
            property var list: null
            anchors.fill: list
            z: 100
            HoverHandler { id: _whyHover }
            // The reason of the greyed row at (x, y) in this item, or "".
            function tipAt(x, y) {
                if (!list)
                    return ""
                var q = mapToItem(list.contentItem, x, y)
                var row = list.itemAt(q.x, q.y)
                return row && !row.enabled && row.whyText ? row.whyText : ""
            }
            readonly property string tipText: _whyHover.hovered
                ? tipAt(_whyHover.point.position.x, _whyHover.point.position.y) : ""
            ToolTip.visible: tipText.length > 0
            ToolTip.text: tipText
        }
    }
    Component {
        id: _cmdMenuComp
        ThemedMenu {
            compact: false
        }
    }
    Component {
        id: _cmdSepComp
        ThemedMenuSeparator {}
    }
    Component {
        id: _cmdKeyComp
        Shortcut {
            property string cmdId: ""
            property string actionId: "deviceMap." + cmdId
            property string cmdKey: ""
            enabled: _dmCommands.cmdKeyOk(cmdId, cmdKey)
            onActivated: _editorWin.runCmd(cmdId)
            onActivatedAmbiguously: _editorWin.runCmd(cmdId)
        }
    }

    // Device Map Options (07 S98) and Keyboard Shortcuts (S100): small
    // windows of their own.
    DeviceMapOptionsWindow {
        id: _optionsWin
        opts: _opts
        onColorRequested: (key, hex) => _editorWin.openColorField("printAreaColor", hex, null)
    }
    ShortcutsWindow {
        id: _shortcutsWin
        menuBar: _menuBar
        // Its pin is kept with the panels (07 S100).
        Component.onCompleted: pinned = !!_opts.sidePanelState("shortcuts").pinned
        onPinnedChanged: _opts.setSidePanelState("shortcuts", { pinned: pinned })
        // The keys no menu shows (S134).
        keyRows: [
            { group: "Keys", text: "Nudge", keys: "Arrows" },
            { group: "Keys", text: "Nudge 10 px", keys: "Shift+Arrows" },
            { group: "Keys", text: "Finish a path", keys: "Enter" },
            { group: "Keys", text: "Undo a path point", keys: "Backspace" },
            { group: "Keys", text: "Finish a crop", keys: "Enter" },
            { group: "Keys", text: "Cancel / leave (during a drag: put it back)", keys: "Esc" }
        ]
        mouseRows: [
            { group: "Mouse", text: "Set print area", keys: "Alt+drag on empty space" },
            { group: "Mouse", text: "Copy", keys: "Alt+drag an item" },
            { group: "Mouse", text: "Keep a move on a line", keys: "Shift while dragging" },
            { group: "Mouse", text: "Skip snapping", keys: "Ctrl while dragging" },
            { group: "Mouse", text: "Free proportions", keys: "Shift+drag a corner" },
            { group: "Mouse", text: "Resize from the center", keys: "Alt+drag a handle" },
            { group: "Mouse", text: "Skew", keys: "Ctrl+Shift+drag a side handle" },
            { group: "Mouse", text: "Turn in steps", keys: "Shift+drag the round handle" },
            { group: "Mouse", text: "Lines at 45° steps", keys: "Shift while drawing" },
            { group: "Mouse", text: "Draw from the center", keys: "Alt while drawing" },
            { group: "Mouse", text: "Pan", keys: "Space+drag" },
            { group: "Mouse", text: "Pan", keys: "Middle-drag" },
            { group: "Mouse", text: "Zoom", keys: "Wheel" },
            { group: "Mouse", text: "Edit Background", keys: "Double-click the Background row" }
        ]
    }

    // Choosers open in the last folder used for their kind (01 S143).
    FilePicker {
        id: _bgPictureDialog
        kind: "picture"
        title: "Choose Background Image"
        nameFilters: ["Images (*.jpg *.jpeg *.png *.webp *.bmp)"]
        folder: _hw.imagesFolderUrl()
        onPicked: (selectedFile) => _editorWin.addBackgroundPicture(selectedFile)
    }

    FilePicker {
        id: _overlayDialog
        kind: "picture"
        title: "Import Image"
        nameFilters: ["Images (*.png *.jpg *.jpeg *.webp *.bmp)"]
        folder: _hw.imagesFolderUrl()
        onPicked: (selectedFile) => {
            _hw.notePictureFolder(selectedFile)
            var why = _hw.pictureRefusal(selectedFile)
            if (why.length) {
                _editorWin.say(why, true)
                return
            }
            var rel = _hw.copyOverlay(selectedFile, targetName)
            var e = _ed()
            // The picture's own proportions, so its box is the picture (07 S140).
            if (rel.length && e)
                e.addOverlay(rel, _hw.imageUrl(rel), { aspect: _hw.imageAspect(rel) })
        }
    }

    // Choose Picture… on a picture whose file is missing (07 S108): the new
    // file waits in the edit like any added picture; the item keeps its
    // place (one Undo step).
    FilePicker {
        id: _choosePictureDialog
        property string nodeId: ""
        function pick(id) {
            nodeId = String(id || "")
            open()
        }
        kind: "picture"
        title: "Choose Image"
        nameFilters: ["Images (*.png *.jpg *.jpeg *.webp *.bmp)"]
        folder: _hw.imagesFolderUrl()
        onPicked: (selectedFile) => {
            _hw.notePictureFolder(selectedFile)
            var e = _ed()
            var n = e ? e.nodeAt(nodeId) : null
            if (!n)
                return
            var rel = _hw.choosePictureFor(String(n.src || ""), selectedFile)
            if (rel.length)
                e.repointPicture(nodeId, rel, _hw.imageUrl(rel), _hw.imageAspect(rel))
        }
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

    // A job for the renderer: the map as it is now (the whole page with
    // whole), at pixels (the export's size unless given), on Print &
    // Export's background; onPicture(grab result, or null) once drawn.
    function _renderJob(onPicture, pixels, whole) {
        var e = _ed()
        if (!e)
            return null
        return {
            snap: _renderer.snapshot(e, whole === true),
            pixels: pixels || exportPixels(),
            light: printSetup.light === true,
            includeBg: printSetup.includeBg !== false,
            onPicture: onPicture
        }
    }

    function _say(text) {
        say(text, true)
    }

    // An export is being drawn or written (07 S101): one at a time, so
    // Print & Export's Export buttons wait for it.
    property bool _exportDrawing: false
    property string _exportTarget: ""
    readonly property bool exportBusy: _exportDrawing || _hw.exporting === true

    // A PNG, JPG or PDF of the print area, written in the background
    // (07 S101); its result comes with _hw.areaSaved.
    function exportTo(url, format) {
        if (exportBusy)
            return
        var px = exportPixels()
        var setup = JSON.stringify(printSetup)
        var target = String(url)
        var job = _renderJob(function(result) {
            _editorWin._exportDrawing = false
            if (!result) {
                console.warn("Device Mapping Editor export failed: " + target)
                _editorWin.exportFailed("The export failed because the map couldn't be drawn.")
                return
            }
            _editorWin._exportTarget = target
            if (!_hw.saveAreaAsync(result.image, px.w, px.h, target, format, setup))
                console.warn("Device Mapping Editor export not started (one is running): " + target)
        }, px)
        if (!job)
            return
        _exportDrawing = true
        _renderer.enqueue(job)
    }

    Connections {
        target: _hw
        function onAreaSaved(ok, error) {
            if (ok)
                return
            console.warn("Device Mapping Editor export failed: " + _editorWin._exportTarget)
            // Which file and why (07 Q19), as Template export says.
            _editorWin.exportFailed(error || _hw.exportError() || "Export failed.")
        }
    }

    // An export failed (72): said in Print & Export while it is open (the
    // window the user is working in), else on the message line.
    function exportFailed(text) {
        if (_printWin.visible)
            _printWin.failure = text
        else
            say(text, true)
    }

    // Print: the print area, then Windows' printer dialog.
    function printNow() {
        var px = exportPixels()
        var setup = JSON.stringify(printSetup)
        var title = targetName.length ? targetName : "Device map"
        var job = _renderJob(function(result) {
            if (result)
                _hw.printImage(result.image, px.w, px.h, title, setup)
        }, px)
        if (job)
            _renderer.enqueue(job)
    }

    // Print & Export's preview, at most maxW x maxH pixels; done(grab
    // result) once drawn. kind "page": the whole page (cut to the print
    // area as it moves); "area": the print area as the export draws it.
    function renderPreview(kind, maxW, maxH, done) {
        var e = _ed()
        if (!e)
            return
        var whole = kind === "page"
        var r = whole ? e.spaceRect() : exportPixels()
        var k = Math.min(maxW / Math.max(1, r.w), maxH / Math.max(1, r.h))
        if (!whole)
            k = Math.min(1, k)
        var size = { w: Math.max(1, Math.round(r.w * k)), h: Math.max(1, Math.round(r.h * k)) }
        var job = _renderJob(done, size, whole)
        if (!job)
            return
        job.preview = kind
        _renderer.enqueue(job)
    }

    // A preview of this kind waiting to be drawn is no longer wanted.
    function dropPreview(kind) {
        _renderer.drop(kind)
    }

    FilePicker {
        id: _exportPngDialog
        kind: "export"
        mode: "save"
        title: "Export PNG"
        defaultSuffix: "png"
        nameFilters: ["PNG image (*.png)"]
        onPicked: (selectedFile) => exportTo(selectedFile, "png")
    }
    FilePicker {
        id: _exportJpgDialog
        kind: "export"
        mode: "save"
        title: "Export JPG"
        defaultSuffix: "jpg"
        nameFilters: ["JPEG image (*.jpg *.jpeg)"]
        onPicked: (selectedFile) => exportTo(selectedFile, "jpg")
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

    function saveStyleAs(name) {
        var clean = String(name || "").trim()
        if (!clean.length)
            return
        var ok = _opts.saveStyle(clean, _styleKind, _styleFields)
        say(ok ? "Saved style " + clean + "." : (backend ? backend.lastWriteFailure() : "The style couldn't be written, so it wasn't saved. Your changes are still open here."), !ok)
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

    function saveTemplateAs(name, replace) {
        var clean = String(name || "").trim()
        if (!clean.length)
            return
        if (!replace && _hw.templateExists(clean)) {
            _templateReplace.pendingName = clean
            _templateReplace.confirm("Replace Template", "A template called " + clean + " exists. Replace it with this layout?", "Replace")
            return
        }
        var ok = _hw.saveTemplate(clean, JSON.stringify(layoutNow() || []), targetName)
        refreshTemplates()
        say(ok ? "Saved as template " + clean + "." : (backend ? backend.lastWriteFailure() : "The template couldn't be written, so it wasn't saved. Your changes are still open here."), !ok)
    }

    DismissibleDialog {
        id: _templateReplace
        property string pendingName: ""
        onConfirmed: _editorWin.saveTemplateAs(pendingName, true)
    }

    DeviceMapTemplateNameDialog { id: _templateNameDlg }

    // Rename, export, delete and import templates.
    DeviceMapTemplatesDialog { id: _templatesDlg }

    FilePicker {
        id: _templateExportFile
        property string templateName: ""
        kind: "template"
        mode: "save"
        title: "Export Template"
        defaultSuffix: "gtemplate"
        nameFilters: ["Device map template (*.gtemplate)"]
        onPicked: (selectedFile) => {
            if (!_hw.exportTemplate(templateName, selectedFile))
                _editorWin.tellFailure("Export Failed", _hw.templateError())
        }
    }

    FilePicker {
        id: _templateImportFile
        kind: "template"
        title: "Import Template"
        nameFilters: ["Device map template (*.gtemplate)"]
        onPicked: (selectedFile) => {
            var name = _hw.importTemplate(selectedFile)
            _editorWin.refreshTemplates()
            _templatesMessage.show(name.length ? "Imported template " + name + "." : "That file isn't a device map template.",
                                   !name.length)
        }
    }

    // File > Print & Export: its window, and the print area shown on the
    // map to move and resize while it is open.
    // Show Print Area is put back as it was when the window closes (34).
    property bool _printAreaBefore: false
    function openPrintExport() {
        if (!_printWin.visible)
            _printAreaBefore = printAreaOn
        setPrintAreaShown(true)
        _printWin.show()
        _printWin.raise()
        _printWin.requestActivate()
    }

    // The file dialogs, for Print & Export's buttons.
    function openExportFile(kind) {
        if (kind === "pdf")
            _exportPdfDialog.open()
        else if (kind === "jpg")
            _exportJpgDialog.open()
        else
            _exportPngDialog.open()
    }

    PrintExportWindow {
        id: _printWin
        host: _editorWin
        onVisibleChanged: {
            if (!visible)
                _editorWin.setPrintAreaShown(_editorWin._printAreaBefore)
        }
        transientParent: _editorWin
    }

    FilePicker {
        id: _exportPdfDialog
        kind: "export"
        mode: "save"
        title: "Export PDF"
        defaultSuffix: "pdf"
        nameFilters: ["PDF (*.pdf)"]
        onPicked: (selectedFile) => exportTo(selectedFile, "pdf")
    }

    // The mode badge at the right of the menu bar (07 S165, 04 S102): the
    // header "Mode: <name>" and the pill. A Labels Mode chosen by hand is
    // shown as the mode, with no pill.
    // Parts of the window in their own files; the editor's code names them as before.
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
