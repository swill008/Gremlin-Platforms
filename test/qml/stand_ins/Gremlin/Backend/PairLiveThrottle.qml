// SPDX-License-Identifier: GPL-3.0-only
// Test stand-in for the Rust PairLiveThrottle (Gremlin.Backend): no live stick, nothing pressed.
import QtQml

QtObject {
    property string guid: ""
    property int stamp: 0
    function axisValue(id) { return 0 }
    function buttonValue(id) { return 0 }
    function hatValue(id) { return 0 }
}
