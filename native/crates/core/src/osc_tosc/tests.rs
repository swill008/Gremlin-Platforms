// SPDX-License-Identifier: GPL-3.0-only

//! The TouchOSC reader against what Python's `osc_tosc.parse` gave over the same files
//! (`osc_tosc_bulk_expected.json`, written by `test/golden_files/make_osc_tosc_bulk_expected.py`).

use serde_json::{json, Value};

use super::*;
use crate::osc_device::testkit::golden_tosc_bulk;

/// A decoded base64 string (the golden keeps each file's bytes).
pub(crate) fn b64(text: &str) -> Vec<u8> {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::new();
    let mut bits = 0u32;
    let mut have = 0;
    for c in text.bytes().filter(|c| *c != b'=') {
        let v = ALPHABET.iter().position(|a| *a == c).expect("base64") as u32;
        bits = (bits << 6) | v;
        have += 6;
        if have >= 8 {
            have -= 8;
            out.push((bits >> have) as u8);
            bits &= (1 << have) - 1;
        }
    }
    out
}

pub(crate) fn temp_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("gremlin-tosc-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn every_file_reads_as_python_read_it() {
    let golden = golden_tosc_bulk();
    let dir = temp_dir("parse");
    let mut checked = 0;
    for (name, case) in golden["tosc"].as_object().unwrap() {
        let path = dir.join(format!("{name}.tosc"));
        std::fs::write(&path, b64(case["data"].as_str().unwrap())).unwrap();
        let got = match parse(&path) {
            Ok((rows, skipped)) => {
                let rows: Vec<Value> = rows.iter().map(|r| Value::Object(r.to_json())).collect();
                json!({"rows": rows, "skipped": skipped})
            }
            Err(refused) => {
                let mut text = refused.to_string();
                if text.starts_with("The TouchOSC layout is not valid XML: ") {
                    text = "The TouchOSC layout is not valid XML: *".to_owned();
                }
                json!({"refused": text})
            }
        };
        assert_eq!(got, case["result"], "{name}");
        checked += 1;
    }
    assert!(checked > 35, "{checked}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_missing_file_is_refused_with_pythons_words() {
    let path = std::env::temp_dir().join("gremlin-tosc-missing-file.tosc");
    let _ = std::fs::remove_file(&path);
    let refused = parse(&path).unwrap_err().to_string();
    let shown = crate::py_repr::str_repr(&path.to_string_lossy());
    assert_eq!(
        refused,
        format!("Can't read the TouchOSC file: [Errno 2] No such file or directory: {shown}")
    );
}

#[test]
fn a_file_over_the_limit_is_refused_unread() {
    let dir = temp_dir("big");
    let path = dir.join("big.tosc");
    std::fs::write(&path, vec![0u8; MAX_BYTES + 1]).unwrap();
    assert_eq!(
        parse(&path).unwrap_err().to_string(),
        "The TouchOSC file is too big (over 10 MB)."
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_range_may_be_not_a_number_or_infinite() {
    // Python's `float("nan")` and `float("inf")` read; JSON cannot hold them, so the golden
    // does not.
    let xml = br#"<lexml><node type="FADER"><properties/><messages><osc><enabled>1</enabled><send>1</send><path><partial><type>CONSTANT</type><value>/f</value></partial></path><arguments><partial><type>VALUE</type><value>x</value><scaleMin>nan</scaleMin><scaleMax>inf</scaleMax></partial></arguments></osc></messages></node></lexml>"#;
    let (rows, skipped) = parse_xml(xml).unwrap();
    assert!(skipped.is_empty());
    let (low, high) = rows[0].range.unwrap();
    assert!(low.is_nan());
    assert!(high.is_infinite() && high > 0.0);
}
