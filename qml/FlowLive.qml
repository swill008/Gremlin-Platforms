// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import Gremlin.Backend
import "flow_cull.js" as Cull
import "flow_lights.js" as Lights
import "flow_find.js" as Find

// The live layer of the Binding Flow Editor's canvas: the lights of the
// newest record (16 S107-S113: shown while the profile runs, out 2 s after the
// record arrived by `_fade`, gone when the profile stops) and press to find
// (16 S105: one PairLiveThrottle per joystick device of the Setup tree, read
// every 50 ms while the window is shown, contract decision 14, and at once when
// a button or hat event moves a reader's stamp, so a tap shorter than one read
// is still seen pressed; a new press calls `editor.pressFound(device, control)`,
// and the editor's `found` outlines the control's boxes and brings them into
// view). Nothing here changes the profile.
Item {
    id: _live

    // The FlowCanvas.
    property var canvas: null
    readonly property var editor: canvas ? canvas.editor : null

    readonly property var lights: Lights.parse(editor ? editor.lightsJson : "")
    property bool _lightsOn: false
    // The record the chart draws now, or null.
    readonly property var shown: _lightsOn && editor && editor.running ? lights : null

    // Assigned, never bound (a binding would be overwritten); read through foundIds.
    property var _setFound
    readonly property var foundIds: _setFound || ({})
    property string foundText: ""

    readonly property var setup: editor && editor.setupJson ? JSON.parse(editor.setupJson) : null
    readonly property var controls: Find.controls(setup)
    // One reader per device, changed only when the devices change: a Setup
    // filter or Find text gives a new tree but keeps the readers.
    // No initial value: _keepDevices sets it, and an initial `[]` would be a binding that
    // the first set overwrites (qt.qml.binding.removal, the window audit).
    property var _setDevices
    readonly property var devices: _setDevices || []
    property var _prev

    onControlsChanged: _keepDevices()
    Component.onCompleted: _keepDevices()

    function _keepDevices() {
        var d = Find.devices(controls)
        if (String(d) !== String(_setDevices))
            _setDevices = d
    }

    onLightsChanged: {
        _lightsOn = !!lights
        if (lights)
            _fade.restart()
        else
            _fade.stop()
    }

    function read(device, kind, index) {
        var reader = _reads.objectAt(devices.indexOf(device))
        if (!reader)
            return 0
        if (kind === "axis")
            return reader.axisValue(index)
        if (kind === "hat")
            return reader.hatValue(index)
        return reader.buttonValue(index)
    }

    // The window is shown: the readers are read.
    readonly property bool _reading: !!canvas && canvas.visible && !!editor
                                     && !!Window.window && Window.window.visible

    // A reader's button or hat stamp moved: that event is read now, not at the
    // next 50 ms read, which a quick tap's release would beat (16 S105).
    function _stamped() {
        if (_reading)
            tick()
    }

    function tick() {
        var t = Find.tick(controls, read, _prev)
        _prev = t.prev
        // Not mid-drag: what is shown would change under the pointer.
        if (t.hit && canvas.drag.kind === "" && editor)
            editor.pressFound(t.hit.device, t.hit.control)
    }

    // Outlines the found control's boxes in every lane and brings them into view.
    function showFound() {
        var f = editor && editor.foundJson ? JSON.parse(editor.foundJson) : null
        var lanes = canvas.chart.lanes
        var ids = []
        var found = {}
        for (var i = 0; f && i < lanes.length; i++) {
            var list = lanes[i].bindings || []
            for (var j = 0; j < list.length; j++) {
                var b = list[j]
                if (b.control.device === f.device && b.control.control === f.control) {
                    var id = b.pending ? Cull.pendingId(i, j) : b.start
                    ids.push(id)
                    found[id] = true
                }
            }
        }
        _setFound = found
        foundText = f ? (f.text || "") : ""
        canvas.bringIntoView(ids)
    }

    Timer {
        id: _fade
        interval: Lights.FADE_MS
        onTriggered: _live._lightsOn = false
    }

    Instantiator {
        id: _reads
        model: _live.devices
        delegate: PairLiveThrottle {
            guid: modelData
            onButtonStampChanged: _live._stamped()
            onHatStampChanged: _live._stamped()
        }
    }

    Timer {
        interval: 50
        repeat: true
        running: _live._reading
        onTriggered: _live.tick()
    }

    Connections {
        target: _live.editor
        ignoreUnknownSignals: true
        function onFound() { _live.showFound() }
    }
}
