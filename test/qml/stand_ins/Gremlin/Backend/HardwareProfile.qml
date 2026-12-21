// SPDX-License-Identifier: GPL-3.0-only
//
// Test stand-in for the Rust HardwareProfile (Gremlin.Backend): no pictures are adjusted and no
// device has chips.
import QtQml

QtObject {
    signal profileLabelsChanged()
    function adjustedPhotoUrl(url, look) { return url }
    function chipsKey(guid) { return "" }
    function chips(guid) { return [] }
}
