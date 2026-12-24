// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import Gremlin.Backend
import "flow_cull.js" as Cull
import "flow_lights.js" as Lights
import "flow_find.js" as Find

// The live layer of the Binding Flow Editor's canvas: each control's lights
// (16 S107-S113, D-16-LIGHTS-PER-CONTROL: shown while the profile runs; a
// control's own go out 2 s after its last record arrived, or 2 s after its
// release while it is held, read by the press-to-find reads below, by `_fade`;
// never with View › Fade Highlights off; all gone when the profile stops; the
// lit controls are `litKeys`, which the Setup tree lights too) and press to find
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
    // View › Fade Highlights (D-16-LIGHTS-PER-CONTROL), on unless the editor says off.
    readonly property bool fade: !editor || editor.fadeHighlights !== false
    // When each control's last record or its release came (ms), and the `n` of its
    // lights last seen, by key: changed in place, never assigned.
    readonly property var _since: ({})
    readonly property var _seen: ({})
    // The controls lit now, {"<device>/<control>": true}: assigned, never bound.
    property var _setLit
    readonly property var litKeys: _setLit || ({})
    // The records the chart draws now (the lit controls' together), or null.
    readonly property var shown: editor && editor.running ? Lights.merge(lights, litKeys) : null

    // Assigned, never bound (a binding would be overwritten); read through foundIds.
    property var _setFound
    readonly property var foundIds: _setFound || ({})

    readonly property var setup: editor && editor.setupJson ? JSON.parse(editor.setupJson) : null
    readonly property var controls: Find.controls(setup)
    // One reader per device, changed only when the devices change: a Setup
    // filter or Find text gives a new tree but keeps the readers.
    // No initial value: _keepDevices sets it, and an initial `[]` would be a binding that
    // the first set overwrites (qt.qml.binding.removal, the window audit).
    property var _setDevices
    readonly property var devices: _setDevices || []
    property var _prev
    // Each axis's samples of the last second (flow_find.js moving), changed in place.
    readonly property var _track: ({})
    // Screen Saver Mode's Movement needed, in percent (the one Options setting, read by the
    // editor); 0 until it is known, which counts no axis.
    readonly property int movementPct: editor && editor.controllerMovementPct > 0 ? editor.controllerMovementPct : 0

    onControlsChanged: _keepDevices()
    Component.onCompleted: _keepDevices()

    function _keepDevices() {
        var d = Find.devices(controls)
        if (String(d) !== String(_setDevices))
            _setDevices = d
    }

    onLightsChanged: {
        var now = Date.now()
        var keys = lights ? lights.keys : []
        for (var i = 0; i < keys.length; i++) {
            var n = lights.controls[keys[i]].n
            if (_seen[keys[i]] !== n) {
                _seen[keys[i]] = n
                _since[keys[i]] = now
            }
        }
        _relight()
    }
    onFadeChanged: _relight()

    // Which controls are lit now (flow_lights.js litAt), and when the next goes out.
    function _relight() {
        var t = Lights.litAt(lights, _since, _prev || ({}), fade, Date.now())
        if (!_sameKeys(t.on, litKeys))
            _setLit = t.on
        if (t.next > 0) {
            _fade.interval = Math.max(1, Math.ceil(t.next))
            _fade.restart()
        } else {
            _fade.stop()
        }
    }

    function _sameKeys(a, b) {
        var ka = Object.keys(a)
        if (ka.length !== Object.keys(b).length)
            return false
        for (var i = 0; i < ka.length; i++) {
            if (!b[ka[i]])
                return false
        }
        return true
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
        var was = _prev || ({})
        var t = Find.tick(controls, read, _prev, movementPct, Date.now(), _track)
        _prev = t.prev
        // A held control (an axis: while it keeps moving) stays lit; its lights fade from its release (16 S112,
        // D-16-LIGHTS-PER-CONTROL).
        var moved = false
        for (var key in t.prev) {
            if (!!was[key] === t.prev[key])
                continue
            moved = true
            if (was[key])
                _since[key] = Date.now()
        }
        if (moved && lights)
            _relight()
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
        canvas.bringIntoView(ids)
    }

    Timer {
        id: _fade
        interval: Lights.FADE_MS
        onTriggered: _live._relight()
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
