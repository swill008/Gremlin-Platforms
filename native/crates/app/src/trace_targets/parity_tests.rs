// SPDX-License-Identifier: GPL-3.0-only

//! Parity with the old program's ``targets`. Golden:
//! `test/golden_files/parity2_expected.json` (saved answers, kept by hand: the old
//! function over fake profile objects and the real `usages.walk_actions`; a root's children
//! are the boxes its start connects to, 16 S4; `dest_label` is
//! faked to the action's own label, since its text is covered by `dest_text`'s golden).
//! The same profile is written as XML here and read by `targets_in`.
//!
//! Not covered: `connected_devices` (needs the device list; its casefold sort is
//! `pytext::casefold`, covered by the pytext golden).

use super::*;

fn golden() -> serde_json::Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/parity2_expected.json"
    );
    let all: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("parity2_expected.json"))
            .expect("valid JSON");
    all["trace_targets"].clone()
}

/// The input as version 17 XML: each root of the golden's `roots` map becomes a binding start
/// (its id `<root>@<n>`, `n` the input's place in the golden, so two inputs naming one root
/// get two starts) connected to that root's children in order (`roots`: root -> children).
fn input_xml(n: usize, spec: &serde_json::Value, roots: &serde_json::Value) -> String {
    let kind = spec["type"].as_str().unwrap();
    let id = match &spec["id"] {
        serde_json::Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    let bindings: String = spec["roots"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let root = r.as_str().unwrap();
            let start = format!("{root}@{n}.{i}");
            let connects: String = roots[root]
                .as_array()
                .unwrap()
                .iter()
                .map(|kid| {
                    let kid = kid.as_str().unwrap();
                    format!("<connect id=\"{start}>{kid}\" to=\"{kid}\"/>")
                })
                .collect();
            format!("<binding id=\"{start}\"><behavior>{kind}</behavior>{connects}</binding>")
        })
        .collect();
    format!(
        "<input><device-id>{}</device-id><input-type>{kind}</input-type><mode>{}</mode>\
         <input-id>{id}</input-id>{bindings}</input>",
        spec["device"].as_str().unwrap(),
        spec["mode"].as_str().unwrap(),
    )
}

#[test]
fn each_query_gives_the_python_dictionary() {
    let g = golden();
    let inputs: String = g["inputs"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .map(|(n, spec)| input_xml(n, spec, &g["roots"]))
        .collect();
    let mut library = String::new();
    for (id, action) in g["actions"].as_object().unwrap() {
        library.push_str(&format!(
            "<action id=\"{id}\" type=\"{}\"/>",
            action["tag"].as_str().unwrap()
        ));
    }
    let xml = format!(
        "<profile version=\"17\"><inputs>{inputs}</inputs><library>{library}</library>\
         <modes><mode>Default</mode><mode>Other</mode></modes></profile>"
    );
    let profile = gremlin_core::profile_xml::read(&xml).unwrap();
    let labels = g["actions"].clone();
    // The old program's `dest_label`, faked the same way: the action's own label.
    let label = |a: &gremlin_core::profile_xml::Element| -> String {
        labels[a.attribute("id").unwrap_or("")]["label"]
            .as_str()
            .unwrap_or("")
            .to_owned()
    };
    for query in g["queries"].as_array().unwrap() {
        let device = query["device"].as_str().unwrap();
        let mut got: Vec<(String, i64, String)> = targets_in(&profile, device, &label)
            .into_iter()
            .map(|((kind, id), text)| (kind, i64::from(id), text))
            .collect();
        got.sort();
        let mut want: Vec<(String, i64, String)> = query["expect"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| {
                (
                    r[0].as_str().unwrap().to_owned(),
                    r[1].as_i64().unwrap(),
                    r[2].as_str().unwrap().to_owned(),
                )
            })
            .collect();
        want.sort();
        assert_eq!(got, want, "device {device}");
        // The same device in capitals is the same device (UUIDs compare by value).
        let mut upper: Vec<(String, i64, String)> =
            targets_in(&profile, &device.to_uppercase(), &label)
                .into_iter()
                .map(|((kind, id), text)| (kind, i64::from(id), text))
                .collect();
        upper.sort();
        assert_eq!(upper, want, "device {device} in capitals");
    }
}
