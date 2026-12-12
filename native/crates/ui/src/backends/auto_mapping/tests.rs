// SPDX-License-Identifier: GPL-3.0-only

//! The Auto Mapping Tool backend: golden rows from Python's `auto_mapping_tool.input_modules` /
//! `output_modules` (`testdata/gen_golden.py`), the error channel, and the hub subscriptions.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicUsize, Ordering};

use gremlin_core::modules::{Claim, Direction};
use gremlin_core::notices::{Notice, Origin};
use serde_json::Value;

use super::*;
use crate::backends::test_support::hub;

const GOLDEN: &str = include_str!("testdata/golden.json");

fn ids(value: &Value, key: &str) -> BTreeSet<u32> {
    value[key]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_u64)
                .map(|n| n as u32)
                .collect()
        })
        .unwrap_or_default()
}

fn module_of(value: &Value) -> Module {
    let claim = &value["claim"];
    Module {
        slug: value["slug"].as_str().unwrap().into(),
        dir: PathBuf::from(value["dir"].as_str().unwrap()),
        name: value["name"].as_str().unwrap().into(),
        bound_guid: value["guid"].as_str().unwrap().into(),
        direction: if value["out"].as_bool().unwrap() {
            Direction::Dest
        } else {
            Direction::Source
        },
        claim: Claim {
            buttons: ids(claim, "buttons"),
            axes: ids(claim, "axes"),
            hats: ids(claim, "hats"),
            keys: ids(claim, "keys").into_iter().collect(),
            ..Claim::default()
        },
        calibration: BTreeMap::new(),
        folder_id: String::new(),
    }
}

struct FakeRegistry {
    inputs: Result<Vec<Module>, String>,
    own: BTreeMap<String, PathBuf>,
    vjoy: Result<Vec<(u32, Module)>, String>,
}

impl ModuleRegistry for FakeRegistry {
    fn inputs(&self) -> Result<Vec<Module>, String> {
        self.inputs.clone()
    }

    fn device_dir(&self, name: &str, guid: &str) -> PathBuf {
        self.own
            .get(&format!("{name}|{guid}"))
            .cloned()
            .unwrap_or_else(|| PathBuf::from(format!("M/unknown/{name}|{guid}")))
    }

    fn vjoy_modules(&self) -> Result<Vec<(u32, Module)>, String> {
        self.vjoy.clone()
    }
}

fn rows_json(rows: &[RawRow]) -> Value {
    Value::Array(
        rows.iter()
            .map(|r| {
                serde_json::json!([
                    r.name,
                    r.slug,
                    r.guid.clone().map_or(Value::Null, Value::from),
                    r.vjoy_id.map_or(Value::Null, Value::from)
                ])
            })
            .collect(),
    )
}

#[test]
fn rows_match_what_python_gives_for_every_golden_case() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let cases = golden.as_object().unwrap();
    assert!(cases.len() >= 6);
    for (name, case) in cases {
        let registry = FakeRegistry {
            inputs: Ok(case["modules"]
                .as_array()
                .unwrap()
                .iter()
                .map(module_of)
                .collect()),
            own: case["own"]
                .as_object()
                .unwrap()
                .iter()
                .map(|(k, v)| (k.clone(), PathBuf::from(v.as_str().unwrap())))
                .collect(),
            vjoy: Ok(case["vjoy"]
                .as_array()
                .unwrap()
                .iter()
                .map(|pair| (pair[0].as_u64().unwrap() as u32, module_of(&pair[1])))
                .collect()),
        };
        let backend = RustAutoMappingBackend::new(Arc::new(registry));
        assert_eq!(
            rows_json(&backend.modules(Kind::Input).unwrap()),
            case["inputs"],
            "{name}: inputs"
        );
        assert_eq!(
            rows_json(&backend.modules(Kind::Output).unwrap()),
            case["outputs"],
            "{name}: outputs"
        );
    }
}

#[test]
fn a_read_that_raised_carries_its_text_for_the_list_to_log() {
    let backend = RustAutoMappingBackend::new(Arc::new(FakeRegistry {
        inputs: Err("OSError: no modules folder".into()),
        own: BTreeMap::new(),
        vjoy: Err("RuntimeError: no output layer".into()),
    }));
    assert_eq!(
        backend.modules(Kind::Input),
        Err("OSError: no modules folder".to_owned())
    );
    assert_eq!(
        backend.modules(Kind::Output),
        Err("RuntimeError: no output layer".to_owned())
    );
}

struct CountSink(AtomicUsize);

impl AutoMappingSink for CountSink {
    fn changed(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn the_lists_read_again_on_the_three_hub_notices_and_no_others() {
    let (hub, _main) = hub();
    let sink = Arc::new(CountSink(AtomicUsize::new(0)));
    let ids = follow(hub.as_ref(), sink.clone());
    assert_eq!(ids.len(), 3);
    for (i, topic) in [
        Topic::ProfileChanged,
        Topic::ConfigChanged,
        Topic::ModuleFilesChanged,
    ]
    .into_iter()
    .enumerate()
    {
        hub.send(Notice::Plain(topic), Origin::Rust);
        assert_eq!(sink.0.load(Ordering::SeqCst), i + 1, "{topic:?}");
    }
    // The topics the old Python screen did not follow are not followed now.
    for topic in [
        Topic::BindingsChanged,
        Topic::ModesChanged,
        Topic::ActionsChanged,
    ] {
        hub.send(Notice::Plain(topic), Origin::Rust);
    }
    assert_eq!(sink.0.load(Ordering::SeqCst), 3);
    // A Python-origin notice (the hybrid) reaches the lists too.
    hub.send(Notice::Plain(Topic::ProfileChanged), Origin::Python);
    assert_eq!(sink.0.load(Ordering::SeqCst), 4);
    for id in ids {
        hub.unsubscribe(id);
    }
    hub.send(Notice::Plain(Topic::ProfileChanged), Origin::Rust);
    assert_eq!(sink.0.load(Ordering::SeqCst), 4);
}

#[test]
fn a_notice_sent_from_a_worker_thread_reaches_the_lists_on_the_main_thread() {
    let (hub, main) = hub();
    let sink = Arc::new(CountSink(AtomicUsize::new(0)));
    follow(hub.as_ref(), sink.clone());
    let sender = hub.clone();
    std::thread::spawn(move || {
        sender.send(Notice::Plain(Topic::ModuleFilesChanged), Origin::Rust);
    })
    .join()
    .expect("sender thread");
    assert_eq!(sink.0.load(Ordering::SeqCst), 0);
    assert_eq!(main.run_pending(), 1);
    assert_eq!(sink.0.load(Ordering::SeqCst), 1);
}
