// SPDX-License-Identifier: GPL-3.0-only
// Test stand-in for the Rust PairLiveThrottle (Gremlin.Backend): no live stick, nothing pressed
// unless a test sets a value in `buttons`, `axes` or `hats` (by id) and moves the stamp, as an
// input event does.
import QtQml

QtObject {
    property string guid: ""
    property int stamp: 0
    property int axisStamp: 0
    property int buttonStamp: 0
    property int hatStamp: 0
    property var axes: ({})
    property var buttons: ({})
    property var hats: ({})
    function axisValue(id) { return axes[id] || 0 }
    function buttonValue(id) { return buttons[id] || 0 }
    function hatValue(id) { return hats[id] || 0 }
}
