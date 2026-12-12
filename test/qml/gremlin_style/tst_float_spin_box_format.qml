// SPDX-License-Identifier: GPL-3.0-only
//
// A FloatSpinBox shows its number with its decimals from the start (04 S98).
//
// At value 0 the box showed "0" instead of "0.00": the custom text format was
// set after the limits, and setting the value 0 again changed nothing, so the
// shown text was never redrawn with it. Non-zero values were right.
//
// Moved from test/unit/test_float_spin_box_format.py (PySide6) to Qt Quick Test
// (D-RUST-J-WINDOW-TOOLS item 2); the four cases and their texts are the same.
//
// Spec: 04-profile-modes S98.
import QtQuick
import QtTest

TestCase {
    id: testCase
    name: "FloatSpinBoxFormat"
    when: windowShown
    width: 300
    height: 100

    // The SpinBox the FloatSpinBox loads: the item that has a displayText.
    function spinBoxIn(item) {
        for (var i = 0; i < item.children.length; i++) {
            var child = item.children[i]
            if (child.displayText !== undefined && child.stepSize !== undefined)
                return child
            var found = spinBoxIn(child)
            if (found)
                return found
        }
        return null
    }

    // (value, decimals) -> the text the box should show.
    function test_the_box_shows_its_decimals_from_the_start_data() {
        return [
            { tag: "0|2", value: "0", decimals: "2", shown: "0.00" },
            { tag: "0|3", value: "0", decimals: "3", shown: "0.000" },
            { tag: "0.5|2", value: "0.5", decimals: "2", shown: "0.50" },
            { tag: "-1|2", value: "-1", decimals: "2", shown: "-1.00" }
        ]
    }

    function test_the_box_shows_its_decimals_from_the_start(data) {
        var box = Qt.createQmlObject(
            "import QtQuick; import Gremlin.Base; FloatSpinBox { "
            + "minValue: -1.0; maxValue: 1.0; value: " + data.value
            + "; decimals: " + data.decimals + " }", testCase)
        verify(box !== null)
        wait(50)
        var spin = spinBoxIn(box)
        verify(spin !== null, "NO SPINBOX")
        compare(spin.displayText, data.shown)
        box.destroy()
    }
}
