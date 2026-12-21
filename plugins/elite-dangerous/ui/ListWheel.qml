import QtQuick
import Gremlin.Style

// S44: the mouse wheel over a list moves that list only, in every case (middle, ends, fast
// turns); the window behind never gets it. Declare it as a child of the list (or of its
// ScrollView) and set `target` to the Flickable.
WheelHandler {
    property Flickable target: parent
    acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad
    onWheel: function (ev) {
        var t = target
        if (t) {
            var d = ev.pixelDelta.y !== 0 ? ev.pixelDelta.y
                : ev.angleDelta.y / 120 * Style.dp(60)
            var lo = t.originY
            var hi = Math.max(lo, lo + t.contentHeight - t.height)
            t.contentY = Math.max(lo, Math.min(hi, t.contentY - d))
        }
        ev.accepted = true
    }
}
