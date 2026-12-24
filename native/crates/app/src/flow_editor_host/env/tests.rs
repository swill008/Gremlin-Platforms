// SPDX-License-Identifier: GPL-3.0-only

//! The env's reading of OSC's targets for Save as Flow (16 S180; question D-Q9 a). Before
//! `osc_target_rows` existed this failed to build.

use serde_json::json;

use super::*;

fn doc(value: Value) -> Doc {
    value.as_object().cloned().unwrap()
}

/// A target's id, name, network address and port reach the flow; a row with no id is left out
/// and a port outside 1 to 65535 (0 too) is OSC's default. Fails on the old code: no `osc_target_rows`.
#[test]
fn osc_rows_become_flow_targets_with_address_and_port() {
    let rows = vec![
        doc(json!({"id": "a1", "name": "Companion", "host": " 192.168.0.5 ", "port": 9000})),
        doc(json!({"id": "", "name": "No id", "host": "x", "port": 1})),
        doc(json!({"id": "b2", "name": "Odd", "host": "", "port": 99999999})),
        doc(json!({"id": "c3", "name": "Zero", "host": "", "port": 0})),
    ];
    let got = osc_target_rows(&rows);
    assert_eq!(
        got,
        vec![
            FlowOscTarget {
                id: "a1".to_owned(),
                name: "Companion".to_owned(),
                host: "192.168.0.5".to_owned(),
                port: 9000,
            },
            FlowOscTarget {
                id: "b2".to_owned(),
                name: "Odd".to_owned(),
                host: String::new(),
                port: 8000,
            },
            FlowOscTarget {
                id: "c3".to_owned(),
                name: "Zero".to_owned(),
                host: String::new(),
                port: 8000,
            },
        ]
    );
}
