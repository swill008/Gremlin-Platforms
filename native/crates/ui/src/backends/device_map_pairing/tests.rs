// SPDX-License-Identifier: GPL-3.0-only

//! The Device Map pairing backend against `rust_install._DeviceMapBackend.items_for_guid`
//! (`test/golden_files/make_device_map_pairing_expected.py`), and the reads that go through
//! the module files' owner and the program's world.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use gremlin_core::error::Result;
use gremlin_core::owners::{Doc, FileOwner};
use gremlin_core::sync::lock;
use serde_json::json;

use super::*;
use crate::backends::test_support::NoFacts;

const GOLDEN: &str =
    include_str!("../../../../../../test/golden_files/device_map_pairing_expected.json");

#[derive(Default)]
struct World {
    profile: Option<Profile>,
    dir: PathBuf,
}

impl DeviceMapWorld for World {
    fn with_profile(&self, read: &mut dyn FnMut(Option<&Profile>)) {
        read(self.profile.as_ref());
    }
    fn facts(&self) -> Arc<dyn UsageFacts> {
        Arc::new(NoFacts)
    }
    fn vjoy_guid(&self, id: i64) -> String {
        format!("vjoy-{id}")
    }
    fn device_name(&self, guid: &str) -> String {
        format!("name of {guid}")
    }
    fn vjoy_module_name(&self, id: i64) -> String {
        format!("Gremlin vJoy {id}")
    }
    fn vjoy_claim(&self, id: i64) -> Value {
        if id == 1 {
            json!({"axes": [1]})
        } else {
            Value::Null
        }
    }
    fn module_file(&self, name: &str, _guid: &str) -> PathBuf {
        self.dir.join(name).join("module.json")
    }
    fn reported_ids(&self, _guid: &str) -> IdSets {
        (vec![1, 2], vec![3], vec![])
    }
    fn connected_ids(&self, guid: &str) -> Option<IdSets> {
        (guid == "here").then(|| (vec![2, 1], vec![], vec![4]))
    }
    fn osc_names(&self, _guid: &str) -> BTreeMap<String, String> {
        BTreeMap::from([("btn:1".to_owned(), "/fire".to_owned())])
    }
    fn profile_generation(&self) -> u64 {
        7
    }
}

/// Module files read from the real folder; nothing else is asked of it here.
struct Files(Mutex<u32>);

impl FileOwner for Files {
    fn owner_name(&self) -> &'static str {
        "module-store"
    }
    fn owned_paths(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn flush(&self) {}
}

impl ModuleStoreOwner for Files {
    fn read_path(&self, path: &Path) -> Doc {
        *lock(&self.0) += 1;
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default()
    }
    fn update_path(
        &self,
        _: &Path,
        _: &mut dyn FnMut(&mut Doc) -> bool,
        _: &str,
        _: bool,
    ) -> Result<bool> {
        Ok(false)
    }
    fn delete_path(&self, _: &Path, _: &str) -> Result<()> {
        Ok(())
    }
    fn delete(&self, _: &str, _: &str, _: bool, _: &str) -> String {
        String::new()
    }
    fn ensure_device_dir(&self, _: &str, _: &str) -> Result<PathBuf> {
        Ok(PathBuf::new())
    }
    fn sync_dir_name(&self, _: &str, _: &str) {}
}

fn repo_file(relative: &str) -> String {
    let path: PathBuf = [env!("CARGO_MANIFEST_DIR"), "..", "..", "..", relative]
        .iter()
        .collect();
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn pairing_over(profile: Option<Profile>, dir: PathBuf) -> RustDeviceMapPairing {
    RustDeviceMapPairing::new(
        Arc::new(World { profile, dir }),
        Arc::new(Files(Mutex::new(0))),
    )
}

/// The view as `_DeviceMapBackend.items_for_guid` hands it over, narrowed as the models read
/// it back (`item_view`): the kind's number (a mouse control is 5), the id, the uses, the
/// walked actions.
fn view_json(view: &ItemView) -> Value {
    let kind = match view.kind {
        ItemKind::Key => 1,
        ItemKind::Axis => 2,
        ItemKind::Button => 3,
        ItemKind::Hat => 4,
        ItemKind::Mouse => 5,
    };
    let refs: Vec<Value> = view
        .refs
        .iter()
        .map(|r| {
            let target = match &r.target {
                Target::Vjoy(id, kind, control) => json!(["vjoy", id, kind, control, ""]),
                Target::Xbox(pad, control) => json!(["xbox", pad, 0, 0, control]),
                _ => json!(["", 0, 0, 0, ""]),
            };
            json!([r.usage.role, r.usage.own, r.usage.action_tag, target])
        })
        .collect();
    let sequences: Vec<Value> = view
        .sequences
        .iter()
        .map(|s| match s {
            None => Value::Null,
            Some(walked) => json!(walked),
        })
        .collect();
    json!([kind, view.input_id, refs, sequences])
}

/// The golden as the models read it: a role the models don't read is "other"; a kind that is
/// not a key or joystick control is the mouse's.
fn narrowed_golden(item: &Value) -> Value {
    let kind = item[0]
        .as_i64()
        .filter(|k| (1..=4).contains(k))
        .unwrap_or(5);
    let refs: Vec<Value> = item[2]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            let role = if r[0] == "sends-output" {
                "sends-output"
            } else {
                "other"
            };
            let target = match r[3][0].as_str() {
                Some("vjoy" | "xbox") => r[3].clone(),
                _ => json!(["", 0, 0, 0, ""]),
            };
            json!([role, r[1], r[2], target])
        })
        .collect();
    json!([kind, item[1], refs, item[3]])
}

#[test]
fn the_items_of_every_device_match_the_python_backend() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let mut items = 0;
    let mut sequences = 0;
    for run in golden["runs"].as_array().unwrap() {
        let profile = run["profile"].as_str().unwrap();
        let pairing = pairing_over(
            Some(gremlin_core::profile_xml::read(&repo_file(profile)).unwrap()),
            PathBuf::new(),
        );
        for guid in run["guids"].as_array().unwrap() {
            let guid = guid.as_str().unwrap();
            let got: Vec<Value> = pairing.items_for_guid(guid).iter().map(view_json).collect();
            let want: Vec<Value> = run["items"][guid]
                .as_array()
                .unwrap()
                .iter()
                .map(narrowed_golden)
                .collect();
            assert_eq!(
                got.len(),
                want.len(),
                "{profile} / {guid:?}: number of inputs"
            );
            for (i, (g, w)) in got.iter().zip(&want).enumerate() {
                assert_eq!(g, w, "{profile} / {guid:?}: input {i}");
            }
            items += got.len();
            sequences += got
                .iter()
                .map(|g| g[3].as_array().unwrap().len())
                .sum::<usize>();
        }
    }
    assert!(
        items >= 25 && sequences >= 25,
        "{items} inputs, {sequences} sequences"
    );
}

#[test]
fn no_open_profile_has_no_items() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    assert_eq!(golden["no_profile"], 0);
    let pairing = pairing_over(None, PathBuf::new());
    assert!(pairing
        .items_for_guid("11111111-1111-4111-8111-111111111111")
        .is_empty());
}

#[test]
fn names_claims_ids_and_generation_come_from_the_world() {
    let pairing = pairing_over(None, PathBuf::new());
    assert_eq!(pairing.vjoy_guid(3), "vjoy-3");
    assert_eq!(pairing.device_name("g"), "name of g");
    assert_eq!(pairing.vjoy_module_name(2), "Gremlin vJoy 2");
    assert_eq!(pairing.vjoy_claim(1), json!({"axes": [1]}));
    assert_eq!(pairing.vjoy_claim(2), json!({}));
    assert_eq!(pairing.reported_ids("x"), (vec![1, 2], vec![3], vec![]));
    assert_eq!(pairing.connected_ids("nowhere"), None);
    let (b, a, h) = pairing.connected_ids("here").unwrap();
    assert_eq!(b.into_iter().collect::<Vec<_>>(), [1, 2]);
    assert!(a.is_empty());
    assert_eq!(h.into_iter().collect::<Vec<_>>(), [4]);
    assert_eq!(pairing.osc_names("x")["btn:1"], "/fire");
    assert_eq!(pairing.profile_generation(), 7);
}

#[test]
fn the_module_file_is_read_and_stamped_through_the_owner() {
    let dir = std::env::temp_dir().join(format!("gremlin_w6_pairing_{}", std::process::id()));
    std::fs::create_dir_all(dir.join("Stick")).unwrap();
    let file = dir.join("Stick").join("module.json");
    std::fs::write(&file, br#"{"device": "Stick", "claim": {"axes": [1]}}"#).unwrap();
    let pairing = pairing_over(None, dir.clone());
    let doc = pairing.read_doc("Stick", "g");
    assert_eq!(doc["device"], "Stick");
    let (nanos, size) = pairing.module_stamp("Stick", "g").unwrap();
    assert_eq!(size, std::fs::metadata(&file).unwrap().len());
    assert!(nanos > 0);
    // Missing and damaged files read as nothing there.
    assert!(pairing.read_doc("Nowhere", "g").is_empty());
    assert_eq!(pairing.module_stamp("Nowhere", "g"), None);
    std::fs::write(&file, b"{ not json").unwrap();
    assert!(pairing.read_doc("Stick", "g").is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_made_error_is_logged_to_the_system_log() {
    crate::test_log::capture_logs();
    pairing_over(None, PathBuf::new()).gremlin_error("Invalid device map entry");
    assert!(crate::test_log::logged("ERROR: Invalid device map entry"));
}
