// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// The Device Mapping Editor's commands: the command menus and their keys, favourites,
// and the menu commands that open other windows or act on the map.
// Part of DialogDeviceMappingEditor.qml (_dmCommands); names it uses are the editor's.

import QtQuick
import Gremlin.Style
import "helpers.js" as Helpers
import "rig_commands.js" as RigCommands

QtObject {
    function deleteOrBreak() {
        var e = _ed()
        if (!e)
            return
        // A spine, a table cell, or every selected item; a group breaks up.
        // Through rig_commands.js when it applies (07 S137: Repeat sees it).
        if (editing && RigCommands.enabled(e, "edit.delete"))
            RigCommands.run(e, "edit.delete")
        else
            e.deleteSelected()
        applySelected()
        _dmPool.refreshReservoir()
    }

    function toggleProps() {
        if (!_layersSide.open) {
            // Properties lives in the right panel: bring it out with it.
            propsOn = true
            _layersSide.unfold()
            return
        }
        propsOn = !propsOn
    }

    // The store's list and count to the editor (its right-click menu).
    function applyFavouritesToEditor() {
        var e = _ed()
        if (!e || !favouritesReady)
            return
        var ids = []
        var list = _opts.favourites || []
        for (var i = 0; i < list.length; i++)
            ids.push(String(list[i]))
        if (e.favourites !== undefined)
            e.favourites = ids
        if (e.favouritesShown !== undefined && _opts.favouritesShown !== undefined)
            e.favouritesShown = Number(_opts.favouritesShown)
    }

    // A star at the end of a menu-bar row (07 S136), shown on hover.
    function addStar(row, id) {
        if (!row || !id)
            return
        // Room for the star after the key (kept as a binding, as the scale can change).
        row.rightPadding = Qt.binding(function() { return Style.dp(30) })
        _starComp.createObject(row, { cmdId: id, row: row })
    }

    // A menu's title in the menu bar.
    function menuBarItem(name) {
        var menu = _helpMenus[name]
        for (var i = 0; menu && i < _menuBar.count; ++i)
            if (_menuBar.menuAt(i) === menu)
                return _menuBar.itemAt(i)
        return null
    }

    // The view-only banner's "File › Device" link (D-TESTLIST-1 item 4):
    // the File menu opens from the menu bar with its Device list out.
    function openDeviceMenu() {
        var bar = menuBarItem("dmeMenuFile")
        if (!bar)
            return false
        if (!_fileMenu.opened)
            bar.triggered()
        for (var i = 0; i < _fileMenu.count; i++) {
            var it = _fileMenu.itemAt(i)
            if (it && it.subMenu === _deviceMenu) {
                if (!_deviceMenu.opened)
                    it.triggered()
                return true
            }
        }
        return false
    }

    // Ctrl+F and View > Search layers… (07 S102): to the Layers search box,
    // opening Layers first. Later, so a just-opened pane is shown.
    function searchLayers() {
        if (!editing)
            return
        _layersSide.unfold()
        Qt.callLater(function() { _layersPanel.focusSearch() })
    }

    // Only while this window has the focus (not while Keyboard Shortcuts
    // or Options does) and nothing is being typed.
    function keyOk(on) {
        return !!on && keysHere && !typingNow()
    }

    // Help > Keyboard Shortcuts… and Ctrl+K (07 S100): its own window.
    function openShortcuts() {
        _shortcutsWin.openFor(_editorWin)
    }

    // Edit > Device Map Options… and Ctrl+, (07 S98): its own window.
    function openOptions() {
        _optionsWin.openFor(_editorWin)
    }

    // The keys as Shortcut sequences: Return is both Enter keys; a key that
    // needs Shift for its sign also comes as the shifted sign.
    function keySequences(key) {
        var k = String(key)
        if (k === "Return" || k === "Enter")
            return ["Return", "Enter"]
        if (k === "Ctrl+Shift+]")
            return [k, "Ctrl+}"]
        if (k === "Ctrl+Shift+[")
            return [k, "Ctrl+{"]
        return [k]
    }

    // A command key from the list may run now: its command can be used,
    // nothing is being typed, and Return is not finishing a path.
    function cmdKeyOk(id, key) {
        if (!keyOk(cmdOk(id)))
            return false
        if (key === "Return" || key === "Enter") {
            var e = _ed()
            if (e && e.drawTool && e.drawTool.length)
                return false
        }
        return true
    }

    // Fills Insert, Arrange and Format from RigCommands.list() once (07
    // S134): a submenu per `sub` at its first item, in list order, ahead
    // of the menu's own rows; and a Shortcut for each key, except hintOnly
    // ones (the window has their Shortcut already).
    function buildCommandMenus() {
        if (_cmdRows.length)
            return
        var menus = { "Insert": _insertMenu, "Arrange": _arrangeMenu, "Leader": _leaderMenu, "Format": _formatMenu }
        var at = { "Insert": 0, "Arrange": 0, "Leader": 0, "Format": 0 }
        var subs = {}
        var rows = []
        // Each menu that holds command rows gets one hover watcher, which
        // shows a greyed row's reason (07 S121). It sits beside the menu's
        // list, not in it: a Menu takes every item put in its list as a row,
        // and a row that fills the list it is laid out in never settles (the
        // window froze on opening Insert > Shape, F-SHAPE).
        var watched = []
        function watch(m) {
            if (watched.indexOf(m) < 0) {
                watched.push(m)
                _cmdWhyComp.createObject(m.contentItem.parent, { list: m.contentItem })
            }
        }
        var entries = RigCommands.list(_ed()) || []
        for (var i = 0; i < entries.length; i++) {
            var c = entries[i]
            var menu = menus[c.menu]
            if (!menu)
                continue
            // A "-" row is a separator between a menu's groups.
            if (c.id === "-") {
                if (c.sub && c.sub.length) {
                    var inSub = subs[c.menu + "/" + c.sub]
                    if (inSub)
                        inSub.addItem(_cmdSepComp.createObject(inSub.contentItem))
                } else {
                    menu.insertItem(at[c.menu]++, _cmdSepComp.createObject(menu.contentItem))
                }
                continue
            }
            var host = menu
            if (c.sub && c.sub.length) {
                var subKey = c.menu + "/" + c.sub
                if (!subs[subKey]) {
                    subs[subKey] = _cmdMenuComp.createObject(menu, { title: c.sub })
                    menu.insertMenu(at[c.menu]++, subs[subKey])
                }
                host = subs[subKey]
            }
            // Made inside the menu's list (a visual item), so Qt doesn't warn
            // "not placed in the graphics scene" before insertItem places it.
            var item = _cmdItemComp.createObject(host.contentItem, { cmdId: c.id, text: c.text, hint: c.key || "" })
            watch(host)
            if (host === menu)
                menu.insertItem(at[c.menu]++, item)
            else
                host.addItem(item)
            rows.push({ id: c.id, item: item })
            if (c.key && c.key.length && !c.hintOnly)
                _cmdKeyComp.createObject(_editorWin, { cmdId: c.id, cmdKey: c.key, sequences: keySequences(c.key) })
        }
        _cmdRows = rows
    }

    // View > Zoom In / Zoom Out (07 S133): a step about the view's middle.
    function zoomStep(factor) {
        var e = _ed()
        var f = e ? e.face : null
        if (!f || !f.zoomAt)
            return
        f.zoomAt(NaN, NaN, factor)
        _dmView.captureView()
        _dmView.persistUi()
    }

    // File > History: this map's saved versions (Tools > History).
    function openHistory() {
        if (!targetName.length)
            return
        // By this device's id, every area (twin sticks apart; a save that
        // also changed claims shows too), as Module Setup does (08 Q15);
        // entries from before device folders by its name (08 S43).
        Helpers.createComponent("DialogHistory.qml", {
            filter: JSON.stringify({
                deviceId: _fileWatch.deviceIdFor(targetName, targetGuid),
                deviceName: targetName
            }),
            filterLabel: targetName
        })
    }

    function setGuidesShown(on) {
        guidesOn = on
        var e = _ed()
        if (e)
            e.guidesOn = on
        _dmView.persistUi()
    }

    // A text field or a name being typed has the keys.
    function typingNow() {
        var e = _ed()
        if (e && e.renameId)
            return true
        var f = _editorWin.activeFocusItem
        return !!f && f.cursorPosition !== undefined && f.readOnly !== true
    }

    // Right-click > Show in Layers (07 S136): Layers unfolds (unpinned, it
    // slides over) and its row is scrolled to and lit.
    function showInLayers(id) {
        if (!id)
            return
        _layersSide.unfold()
        _layersPanel.revealNode(id)
        // Again once a just-opened panel is laid out.
        Qt.callLater(function() { _layersPanel.revealNode(id) })
    }
    // Right-click > Properties... (07 S136): as View > Properties (F4) when
    // it is off: Layers unfolds with Properties shown.
    function showProperties() {
        propsOn = true
        _layersSide.unfold()
    }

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

    function refreshKeysHere() {
        var here = !(_shortcutsWin.visible && _shortcutsWin.contentItem.activeFocus)
                   && !(_optionsWin.visible && _optionsWin.contentItem.activeFocus)
        if (keysHere !== here)
            keysHere = here
    }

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
}
