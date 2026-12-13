// -*- coding: utf-8; -*-
// SPDX-License-Identifier: GPL-3.0-only

import QtQuick
import QtQuick.Window
import Gremlin.UI
import Gremlin.Style
import Gremlin.Backend

Item {
    id: _mem
    property Window host: null
    property string name: ""
    property int defaultWidth: Style.dp(800)
    property int defaultHeight: Style.dp(600)

    readonly property WindowPlacement _place: WindowPlacement {}

    function restore() {
        if (host && name.length)
            _place.restoreTool(host, name, defaultWidth, defaultHeight)
    }

    // The window has a saved size (a window that fits itself to its content
    // does so only while it has none; D-SENS-SPACE).
    function hasSaved() {
        return !!host && name.length > 0 && _place.hasTool(name)
    }

    function save() {
        if (host && name.length)
            _place.saveTool(host, name)
    }

    Component.onCompleted: restore()

    Connections {
        target: host
        function onClosing() { _mem.save() }
        function onWidthChanged() { if (host && host.visible) _timer.restart() }
        function onHeightChanged() { if (host && host.visible) _timer.restart() }
    }

    Timer {
        id: _timer
        interval: 400
        repeat: false
        onTriggered: _mem.save()
    }
}
