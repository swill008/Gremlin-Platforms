// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Help's "Open ›" and "Show me ›" links on the main window (01 S139,
// D-01-HELP-LINKS): linkCheck(link) and linkReveal(link) return "" or why
// the link can't be shown now (Main.qml hands them to Style.helpLinks).
// Show me points without choosing: a menu drops down with the item pulsing,
// a button pulses; nothing is triggered.
// Part of Main.qml (_mainHelp); names it uses are the window's, found through the window's context.

import QtQuick
import QtQuick.Window
import Gremlin.Menus
import "helpers.js" as Helpers
import "help_links.js" as HelpLinks

QtObject {
    // What show:devicemappingeditor/<objectName> may point at in the Device
    // Mapping Editor window (07 S126, D-07-PLANES-FOLLOWUP Q1a); its revealForHelp shows
    // them. Known here so links check without the window open.
    // One per area (user 2026-10-11): each menu's title in the bar, the two
    // side panels, Properties, the Background banner and row.
    readonly property var deviceMappingEditorTargets: [
        "dmeMenuFile", "dmeMenuEdit", "dmeMenuView", "dmeMenuInsert", "dmeMenuArrange",
        "dmeMenuLeader", "dmeMenuFormat", "dmeMenuHelp",
        "chipsSide", "layersSide", "propsPanel", "dmeBgBanner", "dmeBgRow"]

    // Visible text compared without "…", "&" or case.
    function norm(text) {
        return String(text || "").replace(/…/g, "").replace(/\.\.\./g, "")
                                 .replace(/&/g, "").trim().toLowerCase()
    }

    // Toolbar buttons by caption, tooltip and other names (Run and Stop
    // are one button).
    function toolbarButton(name) {
        var want = norm(name)
        var buttons = _toolbar.buttons
        for (var i = 0; i < buttons.length; ++i) {
            var b = buttons[i]
            var names = [b.caption, b.tooltip]
            if (b === _toolbar.toggleButton)
                names = names.concat(["Run", "Stop", "Run the profile", "Stop the profile"])
            for (var j = 0; j < names.length; ++j)
                if (norm(names[j]) === want)
                    return b
        }
        return null
    }

    function modeBarControl(name) {
        var want = norm(name)
        if (want === "" || want === "mode")
            return _modeBar.selector
        if (want === "manage modes")
            return _modeBar.manageModesButton
        return null
    }

    // A row of a menu: available now if shown and enabled; a submenu if it
    // has something in it.
    function rowUsable(item) {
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
    function menuPath(parts) {
        var bar = _root.menuBar
        var path = parts.join("/")
        if (!bar || parts.length < 2)
            return { error: "No such menu item: " + path }
        var top = null
        var topIndex = -1
        for (var i = 0; i < bar.count; ++i) {
            var m = bar.menuAt(i)
            if (m && norm(m.title) === norm(parts[0])) {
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
                if (row && row.text !== undefined && norm(row.text) === norm(parts[p])) {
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

    function linkCheck(link) {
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
            var found = menuPath(rest)
            if (found.error)
                return found.error
            for (var k = 0; k < found.rows.length; ++k)
                if (!rowUsable(found.rows[k]))
                    return rest.join(" › ") + " can't be used now."
            return ""
        }
        if (parts[0] === "toolbar")
            return toolbarButton(rest.join("/")) ? "" : "No such toolbar button: " + rest.join("/")
        if (parts[0] === "modebar")
            return modeBarControl(rest.join("/")) ? "" : "No such mode bar control: " + rest.join("/")
        if (parts[0] === "option") {
            var hit = _helpOptionLabels.findSetting(rest.join("/"))
            return hit && hit.length ? "" : "No such setting in Options: " + rest.join("/")
        }
        if (parts[0] === "optionpage")
            return HelpLinks.isOptionPage(rest.join("/")) ? "" : "No such page in Options: " + rest.join("/")
        if (parts[0] === "devicemappingeditor")
            return deviceMappingEditorTargets.indexOf(rest.join("/")) >= 0
                ? "" : "No such place in the Device Mapping Editor: " + rest.join("/")
        return "Not a link to the program: " + link
    }

    // The main window shown, in front and active (also for a plugin's go-to).
    function front() {
        if (_root.visibility === Window.Minimized || !_root.visible)
            _root.showNormal()
        _root.raise()
        _root.requestActivate()
    }

    function pulse(item) {
        var component = Qt.createComponent("Pulse.qml")
        return component.status === Component.Ready ? component.createObject(item) : null
    }

    // Scrolls a toolbar or page-bar flick so the control shows.
    function scrollTo(item, flick) {
        if (!flick || !flick.interactive)
            return
        var at = item.mapToItem(flick.contentItem, 0, 0)
        if (at.x < flick.contentX)
            flick.contentX = at.x
        else if (at.x + item.width > flick.contentX + flick.width)
            flick.contentX = Math.min(flick.contentWidth - flick.width, at.x + item.width - flick.width)
    }

    function linkReveal(link) {
        var why = linkCheck(link)
        if (why !== "")
            return why
        var parsed = HelpLinks.parse(link)
        var parts = parsed.parts
        if (parsed.kind === "open") {
            if (!Commands.trigger(parts[0]))
                front()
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
            return map.revealForHelp(rest.join("/"), pulse)
        }
        front()
        if (parts[0] === "toolbar") {
            var button = toolbarButton(rest.join("/"))
            scrollTo(button, _toolbar.flick)
            pulse(button)
            return ""
        }
        if (parts[0] === "modebar") {
            pulse(modeBarControl(rest.join("/")))
            return ""
        }
        // A menu: drop each menu down in turn, mark the last row and pulse
        // it. Nothing is chosen.
        var found = menuPath(rest)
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
                pulse(row)
        }
        return ""
    }
}
