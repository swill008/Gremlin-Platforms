// SPDX-License-Identifier: GPL-3.0-only

//! The writers of files Python also reads, against the bytes Python writes
//! (`pyjson_writers_testdata/expected.json`, kept by hand; the Python generator was retired
//! 2026-12-21). The source values hold NaN, Infinity, a big int, a lone surrogate, text
//! beyond ASCII, DEL and control characters, floats in both notations.

use serde_json::{Map, Value};

use crate::pyjson::{dumps, parse, parse_refusing_constants, Style};
use crate::stores::{history_line, ConfigFile, ModuleFile, RecoveryCopy};
use crate::wire::encode_body;

struct Expected {
    source: String,
    plain: String,
    cases: Map<String, Value>,
}

fn expected() -> Expected {
    let raw = include_str!("pyjson_writers_testdata/expected.json");
    let Value::Object(mut doc) = serde_json::from_str::<Value>(raw).unwrap() else {
        panic!("expected.json is an object");
    };
    let text = |doc: &mut Map<String, Value>, key: &str| match doc.remove(key) {
        Some(Value::String(s)) => s,
        other => panic!("{key}: {other:?}"),
    };
    let Some(Value::Object(cases)) = doc.remove("cases") else {
        panic!("cases");
    };
    Expected {
        source: text(&mut doc, "source"),
        plain: text(&mut doc, "plain"),
        cases,
    }
}

impl Expected {
    fn case(&self, name: &str) -> &str {
        self.cases[name].as_str().unwrap()
    }
    fn source_doc(&self) -> Map<String, Value> {
        match parse(&self.source).unwrap() {
            Value::Object(map) => map,
            _ => panic!("object"),
        }
    }
    fn plain_doc(&self) -> Map<String, Value> {
        match parse(&self.plain).unwrap() {
            Value::Object(map) => map,
            _ => panic!("object"),
        }
    }
}

#[test]
fn every_style_writes_python_bytes() {
    let e = expected();
    let src = Value::Object(e.source_doc());
    let plain = Value::Object(e.plain_doc());
    assert_eq!(dumps(&src, &Style::indent(2)), e.case("indent2"));
    assert_eq!(
        dumps(&plain, &Style::indent(2).utf8()),
        e.case("indent2_utf8")
    );
    assert_eq!(
        dumps(&src, &Style::indent(4).sorted()),
        e.case("indent4_sorted")
    );
    assert_eq!(dumps(&src, &Style::DEFAULT), e.case("default"));
    assert_eq!(
        dumps(&plain, &Style::DEFAULT.utf8()),
        e.case("default_utf8")
    );
    assert_eq!(
        dumps(&plain, &Style::COMPACT.utf8()),
        e.case("compact_utf8")
    );
}

#[test]
fn module_files_and_device_packs_write_python_bytes() {
    let e = expected();
    let want = format!("{}\n", e.case("indent2"));
    let file = ModuleFile::read(&e.source).unwrap();
    assert_eq!(file.write(), want);
    assert_eq!(crate::device_pack::module_text(&e.source_doc()), want);
}

#[test]
fn settings_file_writes_sorted_four_space_indent() {
    let e = expected();
    let file = ConfigFile::read(&e.source).unwrap();
    assert_eq!(file.write(), format!("{}\n", e.case("indent4_sorted")));
}

#[test]
fn history_line_and_recovery_copy_write_python_bytes() {
    let e = expected();
    assert_eq!(
        history_line(&e.plain_doc()),
        format!("{}\n", e.case("default_utf8"))
    );
    let text = e.plain_doc()["text"].as_str().unwrap().to_owned();
    let copy = RecoveryCopy {
        path: "C:\\p\u{e9}.xml".into(),
        saved_at: "2026-12-11T19:00:00".into(),
        xml: text,
    };
    assert_eq!(copy.write(), e.case("recovery"));
}

#[test]
fn driver_pending_file_has_no_final_line_end() {
    let e = expected();
    assert_eq!(
        crate::stores::pending_write(&e.source_doc()),
        e.case("indent2")
    );
}

#[test]
fn pipe_frame_body_is_compact_utf8() {
    let e = expected();
    assert_eq!(
        String::from_utf8(encode_body(&e.plain_doc())).unwrap(),
        e.case("compact_utf8")
    );
}

#[test]
fn a_lone_surrogate_and_held_numbers_survive_a_round_trip() {
    let e = expected();
    let again = parse(&dumps(&Value::Object(e.source_doc()), &Style::indent(2))).unwrap();
    assert_eq!(again, Value::Object(e.source_doc()));
}

#[test]
fn a_nan_at_any_depth_is_refused_as_python_refuses_it() {
    let want = Err("NaN is not valid JSON".to_owned());
    assert_eq!(parse_refusing_constants(r#"{"a": [1, {"b": NaN}]}"#), want);
    assert_eq!(
        parse_refusing_constants(r#"{"a": {"b": -Infinity}, "c": NaN}"#),
        Err("-Infinity is not valid JSON".to_owned())
    );
    let depth = 1500;
    let deep = format!("{}NaN{}", "[".repeat(depth), "]".repeat(depth));
    assert_eq!(parse_refusing_constants(&deep), want);
    let fine = format!("{}1{}", "[".repeat(depth), "]".repeat(depth));
    assert!(parse_refusing_constants(&fine).is_ok());
}
