// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): a Device Pack in the layout before the Binding Flow Editor (16 S279, S303;
//! 08 S60, S151). A pack is the old layout when its profile part, the input and action blocks of
//! `bindings/wires.json`, has the old shape ([`crate::profile_xml::is_old_layout`]), whatever
//! number its `gmap.json` says: by shape, not by number. A pack with no bindings in it is never
//! the old layout, so a pack of number 1 or 2 with none is read as it is.

use serde_json::Value;

use crate::profile_xml::{is_old_layout, parse_element};

/// ONE-TIME (OT-8): true when any input or action block of these wires has the old shape (an
/// `<action-configuration>`, a `<root-action>`, or an `<action-id>` inside an `<action>`). A
/// block that can't be read is the shape check's business elsewhere (`wires_problem`).
pub fn wires_are_old_layout(wires: &Value) -> bool {
    let inputs = wires
        .get("modes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|mode| mode.get("inputs").and_then(Value::as_array))
        .flatten();
    let actions = wires
        .get("actions")
        .and_then(Value::as_array)
        .into_iter()
        .flatten();
    inputs
        .chain(actions)
        .filter_map(Value::as_str)
        .filter_map(|block| parse_element(block).ok())
        .any(|block| is_old_layout(&block))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const OLD_INPUT: &str = "<input><device-id>d</device-id><input-type>button</input-type>\
        <mode>Default</mode><input-id>1</input-id><action-configuration>\
        <root-action>aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa</root-action><behavior>button</behavior>\
        </action-configuration></input>";
    const NEW_INPUT: &str = "<input><device-id>d</device-id><input-type>button</input-type>\
        <mode>Default</mode><input-id>1</input-id><binding id=\"s1\"><behavior>button</behavior>\
        <connect id=\"c1\" to=\"b1\"/></binding></input>";

    /// 16 S279, 3.1: the old lists are found in the input blocks and in the action blocks (a
    /// Tempo's `<action-id>`); the new layout and a pack with no bindings are not. Old code:
    /// there was no shape test, only the number.
    #[test]
    fn the_old_layout_is_found_by_its_shape_in_inputs_and_actions() {
        let old_inputs = json!({"modes": [{"name": "Default", "inputs": [OLD_INPUT]}]});
        assert!(wires_are_old_layout(&old_inputs));
        let old_actions = json!({"actions": [
            "<action id=\"t\" type=\"tempo\"><short-actions><action-id>x</action-id></short-actions></action>"
        ]});
        assert!(wires_are_old_layout(&old_actions));
        let new = json!({"modes": [{"name": "Default", "inputs": [NEW_INPUT]}],
            "actions": ["<action id=\"b1\" type=\"map-to-vjoy\"><place x=\"1\" y=\"2\"/></action>"]});
        assert!(!wires_are_old_layout(&new));
        assert!(!wires_are_old_layout(&json!({"modes": [], "actions": []})));
        assert!(!wires_are_old_layout(&json!({})));
    }
}
