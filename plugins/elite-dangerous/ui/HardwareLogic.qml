// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

// Elite window: Hardware (Reset to Default, Apply, the move check), Show in Hardware and the vJoy Order check.
// Part of Main.qml (_hwCode); names it uses are the window's, found through the window's context.
// Used by: Banners, CommandActions, Main, MovePopup, WindowActions.

import QtQuick
import Gremlin.Style

QtObject {
    // ---- Hardware: Reset to Default and Apply (own keybinds) -------------------------------
    function _sameSwapByGuid(a, b) {
        if (!a || !b) return false
        if (a.empty || b.empty) return !!a.empty && !!b.empty
        if (a.same || b.same) return !!a.same && !!b.same
        return !!a.guid && a.guid === b.guid
    }

    function pickHardware(key, swap) {
        var p = ({})
        for (var k in _hwPicks) p[k] = _hwPicks[k]
        p[key] = swap
        _hwPicks = p
    }

    function applyHardware() {
        if (_filesBusy) return
        var it = _kbCode.kbItem()
        if (it && !it.active) {
            _error = qsTr("Apply changes the keybinds that are active in Elite. Make these active first.")
            return
        }
        var moves = []
        var devs = _hardware.devices || []
        for (var i = 0; i < devs.length; i++) {
            var pick = _hwPicks[devs[i].key]
            if (pick !== undefined && !_sameSwapByGuid(pick, devs[i].default))
                moves.push({ from: devs[i].key, to: pick })
        }
        if (!moves.length) return
        _error = ""
        _note = ""
        ask("move_plan", _kbCode.kbArgs({ moves: moves }), "movecheck")
    }

    function doMove() {
        var plan = _movePlan
        _movePopup.close()
        _movePlan = null
        if (!plan) return
        _filesCode.applyPlan(plan, qsTr("Moved the binds: %1").arg(plan.label || ""), function (ok) {
            if (!ok) return
            _hwPicks = ({})
            _reload.afterFilesWritten()
        })
    }

    function planText(plan) {
        var t = plan && plan.text ? plan.text : []
        return Array.isArray(t) ? t : [String(t)]
    }

    // Show in Hardware: scroll to the Hardware line of the device named `row` and mark it.
    function showDeviceInHardware(row) {
        // `row` is the exact Hardware key ("vJoy:1"); device_check gives the same keys.
        var devs = _hardware.devices || []
        var at = -1
        for (var i = 0; i < devs.length && at < 0; i++)
            if (devs[i].key === row) at = i
        _hardwareBox.highlightRow = at
        if (at < 0) return
        // In the page's content coordinates: mapping to the Flickable itself gives viewport
        // coordinates, which move with contentY, so a page already scrolled landed at the top.
        var y = _hardwareBox.mapToItem(_scroll.contentItem.contentItem, 0, 0).y + _hardwareBox.rowY(at)
        _scroll.contentItem.contentY = Math.max(0, y - Style.dp(80))
    }

    // ---- vJoy Order: Check ----------------------------------------------------------------
    function _listText(nums) {
        if (nums.length === 1) return String(nums[0])
        return nums.slice(0, nums.length - 1).join(", ") + " " + qsTr("and") + " " + nums[nums.length - 1]
    }

    // Follows the pressed control through the open profile (in the window's Mode) to the vJoy
    // devices it sends to, and says what that means for this row of the order.
    function checkReply(idx, c) {
        var vjoys = []
        if (c.isVjoy) {
            vjoys.push(c.vjoyId)
        } else {
            var mode = _modes.all.length ? _modes.all[_mapPanel.modeBox.currentIndex] : _modes.current
            var t = _j(plugin.controlTargets(JSON.stringify(c), mode)).targets || []
            for (var i = 0; i < t.length; i++)
                if (vjoys.indexOf(t[i].vjoy) < 0) vjoys.push(t[i].vjoy)
        }
        vjoys.sort(function (a, b) { return a - b })
        var current = _order.devices[idx].vjoy
        if (!vjoys.length)
            return { index: idx, text: qsTr("This control doesn't send to a vJoy device in this profile."),
                     picks: [] }
        if (vjoys.length === 1 && vjoys[0] === current) {
            _setOrder(idx, current)
            return { index: idx, text: qsTr("This control sends to vJoy device %1, as the order says.").arg(current),
                     picks: [] }
        }
        if (vjoys.length === 1)
            return { index: idx,
                     text: qsTr("This control sends to vJoy device %1, not vJoy device %2.")
                           .arg(vjoys[0]).arg(current),
                     picks: vjoys }
        return { index: idx,
                 text: qsTr("This control sends to vJoy devices %1. Pick one:").arg(_listText(vjoys)),
                 picks: vjoys }
    }

    function _setOrder(idx, vjoy) {
        var devices = _order.devices.slice()
        devices[idx] = { eliteIndex: devices[idx].eliteIndex, vjoy: vjoy, confirmed: true }
        ask("set_vjoy_order", { devices: devices }, "set_order")
    }

    function useVjoy(idx, vjoy) {
        _setOrder(idx, vjoy)
        _check = null
    }

    function vjoyWarnings() {
        var lines = []
        var have = ({})
        try {
            var v = JSON.parse(plugin.vjoyDevices())
            for (var i = 0; i < v.length; i++) have[v[i].id] = true
        } catch (e) {
            return lines
        }
        var devs = _order.devices || []
        for (var d = 0; d < devs.length; d++)
            if (devs[d].confirmed && !have[devs[d].vjoy])
                lines.push(qsTr("Elite's vJoy %1 was matched to vJoy device %2, which is not here now. Confirm it again.")
                    .arg(devs[d].eliteIndex + 1).arg(devs[d].vjoy))
        return lines
    }
}
