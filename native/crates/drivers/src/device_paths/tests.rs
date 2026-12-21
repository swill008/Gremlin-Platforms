// SPDX-License-Identifier: GPL-3.0-only

//! Golden tests against `test/golden_files/device_paths_expected.json` (saved answers,
//! kept by hand, from the old program's device paths alone). The reader
//! is a stub that records the GUID asked; no Windows call is made.

use std::cell::RefCell;

use gremlin_core::trace::parse_uuid;
use serde_json::Value;

use super::*;

fn golden() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/device_paths_expected.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("golden file")).expect("valid JSON")
}

fn hex(g: Guid) -> String {
    format!(
        "{:08x}{:04x}{:04x}{}",
        g.data1,
        g.data2,
        g.data3,
        g.data4
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    )
}

#[test]
fn instance_id_matches_python() {
    let golden = golden();
    let cases = golden["instance_id"].as_array().expect("cases");
    assert!(cases.len() >= 10);
    for case in cases {
        // The old program's `None` is "nothing to read".
        let input = case["input"].as_str().unwrap_or("");
        assert_eq!(
            instance_id(input),
            case["result"].as_str().expect("result"),
            "{input:?}"
        );
    }
}

#[test]
fn hid_instance_matches_python() {
    let golden = golden();
    let cases = golden["hid_instance"].as_array().expect("cases");
    assert!(cases.len() >= 30);
    for case in cases {
        let text = case["guid"].as_str().expect("guid");
        let answer = case["answer"].as_str().expect("answer");
        let asked: RefCell<Option<String>> = RefCell::new(None);
        // A reader that raises in the old program answers "" here (the call cannot fail, it says "").
        let raises = case["raises"].as_bool().expect("raises");
        let read = |g: Guid| {
            *asked.borrow_mut() = Some(hex(g));
            if raises {
                String::new()
            } else {
                answer.to_owned()
            }
        };
        let reader: Option<&dyn Fn(Guid) -> String> = if case["real"].as_bool().expect("real") {
            Some(&read)
        } else {
            None
        };
        // The old program also reads `urn:uuid:` text; the program only ever holds parsed keys.
        let Some(key) = parse_uuid(text) else {
            assert!(
                text.contains("urn:") || case["result"] == "",
                "{text:?}: Python read it, the program's parser does not"
            );
            continue;
        };
        let got = hid_instance(key, reader);
        assert_eq!(got, case["result"].as_str().expect("result"), "{text:?}");
        // The gate closed: the old program never asks DirectInput, and neither do we.
        let expect_asked = case["asked"].as_str().expect("asked");
        let real = case["real"].as_bool().expect("real");
        let asked = asked.into_inner().unwrap_or_default();
        if real {
            assert_eq!(asked, expect_asked, "{text:?}");
        } else {
            assert_eq!(asked, "", "{text:?}");
            assert_eq!(expect_asked, "", "{text:?}");
        }
    }
}

#[test]
fn guid_of_is_the_uuid_int() {
    let g = guid_of(0xBF79_8031_483A_4DA2_AA99_5D64_ED36_9700);
    assert_eq!(hex(g), "bf798031483a4da2aa995d64ed369700");
    assert_eq!(g.data1, 0xBF79_8031);
    assert_eq!(g.data4[0], 0xAA);
}
