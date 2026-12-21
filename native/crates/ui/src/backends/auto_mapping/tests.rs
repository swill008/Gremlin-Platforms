// SPDX-License-Identifier: GPL-3.0-only

//! The Auto Mapping Tool backend: golden rows from Python's `auto_mapping_tool.input_modules` /
//! `output_modules` (saved answers, kept by hand), the error channel, and the hub subscriptions.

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
    /// The slugs of the modules whose device is not plugged in.
    gone: Vec<String>,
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

    fn connected(&self, module: &Module) -> bool {
        !self.gone.contains(&module.slug)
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
            gone: Vec::new(),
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
        gone: Vec::new(),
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

/// Fails on the old code: the input list gave an unplugged device's name as it was, so
/// nothing told it from a plugged-in one (D-OFFLINE-EDIT, 03 S150).
#[test]
fn an_input_module_of_a_device_that_is_not_plugged_in_ends_in_not_connected() {
    let stick = |slug: &str, name: &str| Module {
        slug: slug.into(),
        dir: PathBuf::from(format!("M/{slug}")),
        name: name.into(),
        bound_guid: String::new(),
        direction: Direction::Source,
        claim: Claim {
            buttons: [1].into_iter().collect(),
            ..Claim::default()
        },
        calibration: BTreeMap::new(),
        folder_id: String::new(),
    };
    let registry = FakeRegistry {
        inputs: Ok(vec![stick("here", "Here"), stick("gone", "Gone")]),
        own: BTreeMap::new(),
        vjoy: Ok(Vec::new()),
        gone: vec!["gone".to_owned()],
    };
    let backend = RustAutoMappingBackend::new(Arc::new(registry));
    let names: Vec<String> = backend
        .modules(Kind::Input)
        .unwrap()
        .into_iter()
        .map(|row| row.name)
        .collect();
    assert_eq!(names, ["Gone (Not connected)", "Here"]);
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
    for id in ids {
        hub.unsubscribe(id);
    }
    hub.send(Notice::Plain(Topic::ProfileChanged), Origin::Rust);
    assert_eq!(sink.0.load(Ordering::SeqCst), 3);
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

/// The fake with the driver's listed vJoy devices (03 S119).
struct WithListed(FakeRegistry, Vec<(u32, String)>);

impl ModuleRegistry for WithListed {
    fn inputs(&self) -> Result<Vec<Module>, String> {
        self.0.inputs()
    }
    fn device_dir(&self, name: &str, guid: &str) -> PathBuf {
        self.0.device_dir(name, guid)
    }
    fn vjoy_modules(&self) -> Result<Vec<(u32, Module)>, String> {
        self.0.vjoy_modules()
    }
    fn listed_vjoy(&self) -> Vec<(u32, String)> {
        self.1.clone()
    }
    fn connected(&self, module: &Module) -> bool {
        self.0.connected(module)
    }
}

/// 03 S119: the output list shows every vJoy device the driver lists; one with no output
/// module reads "vJoy 1 (no output module)" and its row has no folder (the mapper makes the
/// module when a run needs it). Fails on the old code: only vJoy devices that had a module
/// file were listed, so vJoy 1 was missing.
#[test]
fn the_output_list_has_every_vjoy_also_one_with_no_module() {
    let vjoy2 = Module {
        slug: "vjoy-device-2".into(),
        dir: PathBuf::from("M/vjoy-device-2"),
        name: "vJoy Device 2".into(),
        bound_guid: "g2".into(),
        direction: Direction::Dest,
        claim: Claim::default(),
        calibration: BTreeMap::new(),
        folder_id: String::new(),
    };
    let registry = WithListed(
        FakeRegistry {
            inputs: Ok(Vec::new()),
            own: BTreeMap::new(),
            vjoy: Ok(vec![(2, vjoy2)]),
            gone: Vec::new(),
        },
        vec![(1, "g1".to_owned()), (2, "g2".to_owned())],
    );
    let backend = RustAutoMappingBackend::new(Arc::new(registry));
    let names: Vec<String> = backend
        .modules(Kind::Output)
        .unwrap()
        .into_iter()
        .map(|row| row.name)
        .collect();
    assert_eq!(names, ["vJoy 1 (no output module)", "vJoy Device 2"]);
    let rows = backend.output_module_rows().unwrap();
    assert!(rows[0].1.dir.as_os_str().is_empty(), "vJoy 1 has no folder");
    assert!(!rows[1].1.dir.as_os_str().is_empty());
}
