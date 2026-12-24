// SPDX-License-Identifier: GPL-3.0-only

// The program's Rust ActionRegistry (native/crates/ui action_registry_model.rs), as far as the
// tests need it: a few kinds in its kindsJson form (tag, name, heading; 16 S47).
import QtQml

QtObject {
    readonly property string kindsJson: JSON.stringify([
        { tag: "tempo", name: "Tempo", heading: "timing" },
        { tag: "map-to-vjoy", name: "Map to vJoy", heading: "map_to" },
        { tag: "response-curve", name: "Response Curve", heading: "shape" }
    ])
    readonly property string headingsJson: "[]"
}
