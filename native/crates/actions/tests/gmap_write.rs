// SPDX-License-Identifier: GPL-3.0-only

//! Every action type writes itself as the old program's `to_xml()` does (RUST-GMAP-DIFFS): the
//! write hook of each tag, run on the cases in `testdata/gmap_in/<tag>.xml`, gives the
//! bytes the old program wrote (`testdata/gmap_out/<tag>.json`, made by
//! saved answers, kept by hand). A null expectation: the old program leaves
//! the action out (unfinished, fails to load, or to xml raises).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

use gremlin_actions::gmap_write::tags;
use gremlin_core::device_zip::OscResolved;
use gremlin_core::keys::{Key, KeyLayout, KeyTables};
use gremlin_core::profile_model::{normalize_uuid, WriteCtx, WriteEnv, Written};
use gremlin_core::profile_xml::{parse_element, Element};
use serde_json::Value;

fn data(kind: &str, tag: &str, ext: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("testdata")
        .join(kind)
        .join(format!("{tag}.{ext}"));
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

/// The keyboard layout of `test/golden_files/key_tables.json` (what the generator's
/// `install_fake` gives the old program's `keyboard`).
struct FakeLayout {
    scan_to_vk: HashMap<u32, u32>,
    vk_to_scan: HashMap<u32, u32>,
    to_unicode: HashMap<u32, String>,
    char_to_vk: HashMap<char, i16>,
}

impl FakeLayout {
    fn load() -> Self {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../test/golden_files/key_tables.json");
        let doc: Value = serde_json::from_str(
            &fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())),
        )
        .unwrap_or_else(|e| panic!("key_tables.json: {e}"));
        let table = |name: &str| -> Vec<(String, Value)> {
            doc["layout"][name]
                .as_object()
                .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                .unwrap_or_default()
        };
        let ints = |name: &str| -> HashMap<u32, u32> {
            table(name)
                .into_iter()
                .filter_map(|(k, v)| Some((k.parse().ok()?, u32::try_from(v.as_u64()?).ok()?)))
                .collect()
        };
        Self {
            scan_to_vk: ints("scan_to_vk"),
            vk_to_scan: ints("vk_to_scan"),
            to_unicode: table("to_unicode")
                .into_iter()
                .filter_map(|(k, v)| Some((k.parse().ok()?, v.as_str()?.to_owned())))
                .collect(),
            char_to_vk: table("char_to_vk")
                .into_iter()
                .filter_map(|(k, v)| Some((k.chars().next()?, i16::try_from(v.as_i64()?).ok()?)))
                .collect(),
        }
    }
}

impl KeyLayout for FakeLayout {
    fn scan_to_virtual(&self, value: u32) -> u32 {
        self.scan_to_vk.get(&value).copied().unwrap_or(0)
    }
    fn virtual_to_scan(&self, virtual_code: u32) -> u32 {
        self.vk_to_scan.get(&virtual_code).copied().unwrap_or(0)
    }
    fn vk_key_scan(&self, character: char) -> i16 {
        self.char_to_vk.get(&character).copied().unwrap_or(-1)
    }
    fn to_unicode(&self, virtual_code: u32) -> Option<String> {
        self.to_unicode.get(&virtual_code).cloned()
    }
}

/// The Logical Device, OSC rows and OSC targets of `testdata/gmap_env.json` (the files
/// the generator loads into the old program), and the fake layout's keys.
struct GoldenEnv {
    logical: Vec<(String, String, i64)>,
    osc: Vec<(String, String, i64)>,
    targets: Vec<(String, String)>,
    layout: FakeLayout,
    keys: RefCell<KeyTables>,
}

impl GoldenEnv {
    fn load() -> Self {
        let doc: Value = serde_json::from_str(
            &fs::read_to_string(
                Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/gmap_env.json"),
            )
            .unwrap_or_default(),
        )
        .unwrap_or_else(|e| panic!("gmap_env.json: {e}"));
        let rows = |value: &Value| -> Vec<(String, String, i64)> {
            value
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|r| {
                            Some((
                                r["uid"].as_str()?.to_owned(),
                                r["type"].as_str()?.to_owned(),
                                r["id"].as_i64()?,
                            ))
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        Self {
            logical: rows(&doc["logical"]["controls"]),
            osc: rows(&doc["osc"]["inputs"]),
            targets: doc["osc_targets"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|t| {
                            Some((t["id"].as_str()?.to_owned(), t["name"].as_str()?.to_owned()))
                        })
                        .collect()
                })
                .unwrap_or_default(),
            layout: FakeLayout::load(),
            keys: RefCell::new(KeyTables::new()),
        }
    }
}

impl WriteEnv for GoldenEnv {
    fn logical_identifier_of_uid(&self, uid: &str) -> Option<(String, i64)> {
        self.logical
            .iter()
            .find(|r| r.0 == uid)
            .map(|r| (r.1.clone(), r.2))
    }
    fn logical_uid_of(&self, kind: &str, number: i64) -> Option<String> {
        self.logical
            .iter()
            .find(|r| r.1 == kind && r.2 == number)
            .map(|r| r.0.clone())
    }
    /// `osc_persist.resolve_osc_reference`.
    fn osc_resolve(&self, uid: Option<&str>, kind: &str, number: i64) -> OscResolved {
        if let Some(uid) = uid.filter(|u| !u.is_empty()) {
            return OscResolved {
                ident: self
                    .osc
                    .iter()
                    .find(|r| r.0 == uid)
                    .map(|r| (r.1.clone(), r.2)),
                uid: Some(uid.to_owned()),
            };
        }
        match self.osc.iter().find(|r| r.1 == kind && r.2 == number) {
            Some(r) => OscResolved {
                ident: Some((r.1.clone(), r.2)),
                uid: Some(r.0.clone()),
            },
            None => OscResolved::default(),
        }
    }
    fn osc_target_name(&self, id: &str) -> Option<String> {
        self.targets.iter().find(|t| t.0 == id).map(|t| t.1.clone())
    }
    fn key_from_code(&self, scan_code: u32, is_extended: bool) -> Option<Key> {
        self.keys
            .borrow_mut()
            .key_from_code(&self.layout, scan_code, is_extended)
            .ok()
    }
    fn key_from_name(&self, name: &str) -> Option<Key> {
        self.keys
            .borrow_mut()
            .key_from_name(&self.layout, name)
            .ok()
    }
}

fn check(tag: &str) {
    let golden_env = GoldenEnv::load();
    let rules = gremlin_actions::validity::rules();
    assert!(
        rules.writer_tags().contains(&tag),
        "{tag} has no write hook registered"
    );
    let cases: Element = parse_element(&data("gmap_in", tag, "xml"))
        .unwrap_or_else(|e| panic!("{tag}: cases do not parse: {e}"));
    let want: serde_json::Value = serde_json::from_str(&data("gmap_out", tag, "json"))
        .unwrap_or_else(|e| panic!("{tag}: expected json: {e}"));
    let Some(want) = want.as_array() else {
        panic!("{tag}: expected json is not a list");
    };
    let actions: Vec<&Element> = cases.elements().filter(|e| e.tag == "action").collect();
    assert_eq!(actions.len(), want.len(), "{tag}: case count");
    // What the old program's library holds when each action loads: the actions before it that
    // loaded (`loaded` in the golden, unfinished ones included).
    let mut loaded: HashSet<String> = HashSet::new();
    for (i, (action, expected)) in actions.iter().zip(want).enumerate() {
        let has_action = |id: &str| loaded.contains(&normalize_uuid(id));
        let ctx = WriteCtx {
            has_action: &has_action,
            env: &golden_env,
        };
        let got = match rules.write(action, &ctx) {
            Written::Node(node) => Some(gremlin_core::profile_model::actions::et_tostring(&node)),
            Written::Dropped => None,
            Written::Unknown => panic!("{tag}: no hook ran"),
        };
        let expected_loaded = expected["loaded"].as_bool() == Some(true);
        let mut expected = expected["xml"].as_str().map(str::to_owned);
        // On purpose different from the old program (05 S45, decision 2a, full check 2026-12-14): a
        // Condition action holding an unfinished condition (a Keyboard one with no key, a test
        // not set) is unfinished, so its save drops it. The old program's golden writes it.
        if tag == "condition" && !gremlin_actions::validity::rules().is_valid(action) {
            expected = None;
        }
        assert_eq!(got, expected, "{tag}: case {i} ({})", expected_id(action));
        if expected_loaded {
            loaded.insert(normalize_uuid(action.attribute("id").unwrap_or("")));
        }
    }
}

fn expected_id(action: &Element) -> String {
    action.attribute("id").unwrap_or("").to_owned()
}

macro_rules! tags {
    ($($name:ident => $tag:literal),* $(,)?) => {
        $(#[test] fn $name() { check($tag); })*
        #[test]
        fn every_tag_is_tested() {
            let tested = [$($tag),*];
            // The kinds are the registry's (16 S47): a new kind without a golden case fails here.
            let tags = tags();
            for tag in &tags {
                assert!(tested.contains(tag), "{tag} has no gmap write test");
            }
            assert_eq!(tested.len(), tags.len());
        }
    };
}

tags! {
    axis_delta => "axis-delta",
    axis_sensitivity => "axis-sensitivity",
    chain => "chain",
    change_mode => "change-mode",
    condition => "condition",
    description => "description",
    double_tap => "double-tap",
    dual_axis_deadzone => "dual-axis-deadzone",
    hat_buttons => "hat-buttons",
    load_profile => "load-profile",
    macro_action => "macro",
    map_to_keyboard => "map-to-keyboard",
    map_to_logical_device => "map-to-logical-device",
    map_to_mouse => "map-to-mouse",
    map_to_vjoy => "map-to-vjoy",
    map_to_xbox => "map-to-xbox",
    merge_axis => "merge-axis",
    pause_resume => "pause-resume",
    play_sound => "play-sound",
    response_curve => "response-curve",
    run_command => "run-command",
    send_osc => "send-osc",
    smart_toggle => "smart-toggle",
    split_axis => "split-axis",
    tempo => "tempo",
    text_to_speech => "text-to-speech",
    wait => "wait",
}
