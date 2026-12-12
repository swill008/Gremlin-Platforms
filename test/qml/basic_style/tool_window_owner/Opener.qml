// SPDX-License-Identifier: GPL-3.0-only
//
// A tool window that opens another one, as the Device Library opens its Help:
// it imports qml/helpers.js, so it has its own copy of the script.
import QtQuick
import "../../../../qml/helpers.js" as Helpers

Window {
    width: 200
    height: 100
    function openTool(url) {
        return Helpers.createComponent(url, {})
    }
}
