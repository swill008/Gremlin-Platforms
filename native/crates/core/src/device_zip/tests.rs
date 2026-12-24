// SPDX-License-Identifier: GPL-3.0-only

//! The expected entries come from the old program (saved answers, kept by hand,
//! which mirrors `test/unit/test_device_zip`, `test_b2_zip` and `test_ld_pack`).
//! Compared: the entry names (pictures sorted, the old program's order is a set's), every entry's
//! text exactly, and the wires as JSON. Zip timestamps and compression bytes are not
//! compared.

use std::path::PathBuf;

use serde_json::{json, Value};

use super::*;
use crate::device_class::UUID_OSC;
use crate::library_copy::{BatchResult, ChangeFn};
use crate::profile_model::LoadContext;
use crate::profile_xml::parse_element;
use crate::stores::PackMembers;

pub(crate) const LEFT: &str = "Left stick";
pub(crate) const BRACED: &str = "{97B77B40-07D8-11F0-8028-444553540000}";
pub(crate) const LEFT_ID: &str = "97b77b40-07d8-11f0-8028-444553540000";
pub(crate) const GHOST: &str = "Ghost stick";
pub(crate) const GHOST_GUID: &str = "{AAAAAAAA-0000-1111-2222-333344445555}";
pub(crate) const BROKEN: &str = "Broken stick";
pub(crate) const BROKEN_GUID: &str = "{BBBBBBBB-0000-1111-2222-333344445555}";

pub(crate) fn json_of(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn meta() -> Value {
    json_of(include_str!("testdata/meta.json"))
}

fn expected(case: &str) -> Value {
    json_of(match case {
        "plain" => include_str!("testdata/plain.json"),
        "wires" => include_str!("testdata/wires.json"),
        "wires_flight" => include_str!("testdata/wires_flight.json"),
        "wires_nomodes" => include_str!("testdata/wires_nomodes.json"),
        "nofile" => include_str!("testdata/nofile.json"),
        "nofile_nobind" => include_str!("testdata/nofile_nobind.json"),
        "damaged" => include_str!("testdata/damaged.json"),
        "setup_plain" => include_str!("testdata/setup_plain.json"),
        "setup_wires" => include_str!("testdata/setup_wires.json"),
        "setup_exact" => include_str!("testdata/setup_exact.json"),
        "setup_damaged" => include_str!("testdata/setup_damaged.json"),
        "setup_nofile" => include_str!("testdata/setup_nofile.json"),
        other => panic!("no expected file {other}"),
    })
}

pub(crate) fn profile() -> ProfileModel {
    ProfileModel::load(
        include_str!("testdata/profile.xml"),
        Some(PathBuf::from("profile.xml")),
        &LoadContext::default(),
    )
    .unwrap()
}

/// The module store and the program, as the old run had them.
pub(crate) struct Env {
    broken_device_json: String,
    /// An image outside the device's folder this PC can read: (how the module names it, bytes).
    pub(crate) outside: std::cell::RefCell<Option<(String, Vec<u8>)>>,
    /// Why Left stick's module file can't be read (None: it can).
    pub(crate) damage: std::cell::RefCell<Option<String>>,
    /// The read failed only because another program holds the file (the module is busy).
    pub(crate) busy: std::cell::Cell<bool>,
    /// The sounds this PC can read: (stored path, bytes).
    pub(crate) sounds: std::cell::RefCell<Vec<(String, Vec<u8>)>>,
    /// Left stick's `pictures/photo.png` after a test replaced it (None: the test file's).
    pub(crate) photo: std::cell::RefCell<Option<Vec<u8>>>,
}

impl Env {
    pub(crate) fn new() -> Env {
        Env {
            broken_device_json: expected("setup_damaged")["files"]["exact/device.json"]
                .as_str()
                .unwrap()
                .to_owned(),
            outside: std::cell::RefCell::new(None),
            damage: std::cell::RefCell::new(None),
            busy: std::cell::Cell::new(false),
            sounds: std::cell::RefCell::new(Vec::new()),
            photo: std::cell::RefCell::new(None),
        }
    }

    fn photo_bytes(&self) -> Vec<u8> {
        self.photo
            .borrow()
            .clone()
            .unwrap_or_else(|| include_bytes!("testdata/inputs_left/pictures/photo.png").to_vec())
    }

    fn key(name: &str) -> &'static str {
        match name {
            LEFT => "left",
            GHOST => "ghost",
            BROKEN => "broken",
            other => panic!("unknown device {other}"),
        }
    }

    fn damaged_reason() -> String {
        let refusals = json_of(include_str!("testdata/refusals.json"));
        refusals["damaged_reason"].as_str().unwrap().to_owned()
    }
}

impl WireEnv for Env {
    fn vjoy_module_name(&self, vjoy: i64) -> String {
        if vjoy == 1 { "vJoy 1" } else { "" }.to_owned()
    }
    fn vjoy_allows(&self, vjoy: i64, _kind: &str, number: i64) -> bool {
        !(vjoy == 1 && number == 4)
    }
    fn logical_uid_of(&self, _kind: &str, _number: i64) -> Option<String> {
        None
    }
    fn osc_resolve(&self, _uid: Option<&str>, _kind: &str, _number: i64) -> OscResolved {
        OscResolved::default()
    }
    fn osc_rows(&self) -> Vec<Value> {
        Vec::new()
    }
    fn vjoy_guid(&self, vjoy: i64) -> String {
        if vjoy == 1 {
            LEFT_ID.to_owned()
        } else {
            String::new()
        }
    }
}

impl GmapEnv for Env {
    fn shown_name_of(&self, name: &str, _guid: &str) -> String {
        meta()[Env::key(name)]["device"]
            .as_str()
            .unwrap()
            .to_owned()
    }
    fn id_key(&self, name: &str, _guid: &str) -> String {
        meta()[Env::key(name)]["id"].as_str().unwrap().to_owned()
    }
    fn direction_for(&self, name: &str, _guid: &str) -> String {
        meta()[Env::key(name)]["direction"]
            .as_str()
            .unwrap()
            .to_owned()
    }
    fn code_version(&self) -> String {
        "9.9.9-test".into()
    }
    fn now_iso(&self) -> String {
        "2026-01-02T03:04:05".into()
    }
    fn folder_name(&self, name: &str, _guid: &str) -> String {
        meta()[Env::key(name)]["folder"]
            .as_str()
            .unwrap()
            .to_owned()
    }
    fn module_source(&self, name: &str, _guid: &str) -> Option<ModuleSource> {
        match name {
            LEFT => {
                let bytes = include_bytes!("testdata/inputs_left/module.json").to_vec();
                let doc = serde_json::from_slice(&bytes).unwrap();
                Some(ModuleSource {
                    bytes,
                    doc,
                    damaged: self.damage.borrow().clone().unwrap_or_default(),
                    busy: self.busy.get(),
                })
            }
            BROKEN => Some(ModuleSource {
                bytes: include_bytes!("testdata/inputs_broken_module.bin").to_vec(),
                doc: json!({}),
                damaged: Env::damaged_reason(),
                busy: false,
            }),
            _ => None,
        }
    }
    fn picture(&self, name: &str, _guid: &str, rel: &str) -> Option<Vec<u8>> {
        if name != LEFT {
            return None;
        }
        Some(match rel {
            "pictures/photo.png" => self.photo_bytes(),
            "pictures/chip.png" => {
                include_bytes!("testdata/inputs_left/pictures/chip.png").to_vec()
            }
            "pictures/device-image.png" => {
                include_bytes!("testdata/inputs_left/pictures/device-image.png").to_vec()
            }
            _ => return None,
        })
    }
    fn sound(&self, stored: &str) -> Option<Vec<u8>> {
        let sounds = self.sounds.borrow();
        let found = sounds.iter().find(|(path, _)| path == stored);
        found.map(|(_, bytes)| bytes.clone())
    }
    fn source_picture(&self, _name: &str, _guid: &str, stored: &str) -> Option<Vec<u8>> {
        self.outside
            .borrow()
            .as_ref()
            .filter(|(named, _)| named == stored)
            .map(|(_, bytes)| bytes.clone())
    }
    fn folder_files(&self, name: &str, _guid: &str) -> Result<Members, String> {
        match name {
            // Not in the old program's order: build_setup sorts.
            LEFT => Ok(vec![
                (
                    "pictures/unused.png".into(),
                    include_bytes!("testdata/inputs_left/pictures/unused.png").to_vec(),
                ),
                ("pictures/photo.png".into(), self.photo_bytes()),
                (
                    "pictures/device-image.png".into(),
                    include_bytes!("testdata/inputs_left/pictures/device-image.png").to_vec(),
                ),
                (
                    "pictures/chip.png".into(),
                    include_bytes!("testdata/inputs_left/pictures/chip.png").to_vec(),
                ),
                (
                    "module.json".into(),
                    include_bytes!("testdata/inputs_left/module.json").to_vec(),
                ),
                (
                    "device.json".into(),
                    include_bytes!("testdata/inputs_left/device.json").to_vec(),
                ),
            ]),
            BROKEN => Ok(vec![
                (
                    "module.json".into(),
                    include_bytes!("testdata/inputs_broken_module.bin").to_vec(),
                ),
                (
                    "device.json".into(),
                    self.broken_device_json.clone().into_bytes(),
                ),
            ]),
            _ => Ok(Vec::new()),
        }
    }
    fn is_output_name(&self, name: &str) -> bool {
        name.to_lowercase().starts_with("vjoy")
    }
    fn makes_device_photo(&self, doc: &Value) -> bool {
        doc.get("direction").and_then(Value::as_str) != Some("dest")
    }
    fn output_module(&self, name: &str) -> Option<OutputModule> {
        (name == "vJoy 1").then(|| OutputModule {
            guid: String::new(),
            slug: "vJoy 1".into(),
            doc: json_of(include_str!("testdata/inputs_vjoy1/module.json")),
        })
    }
    fn output_picture(&self, name: &str, rel: &str) -> Option<Vec<u8>> {
        (name == "vJoy 1" && rel == "pictures/vj.png")
            .then(|| include_bytes!("testdata/inputs_vjoy1/pictures/vj.png").to_vec())
    }
}

fn is_picture(name: &str) -> bool {
    name.contains("pictures/")
}

/// Names (pictures sorted among themselves, the rest in order) and every entry's text.
fn check(case: &str, members: &Members) {
    let want = expected(case);
    let want_order: Vec<String> = want["order"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let got_order: Vec<String> = members.iter().map(|(n, _)| n.clone()).collect();
    let (mut a, mut b) = (want_order.clone(), got_order.clone());
    a.sort();
    b.sort();
    assert_eq!(b, a, "{case}: entry names");
    let plain = |v: &[String]| -> Vec<String> {
        v.iter()
            .filter(|n| !is_picture(n) && !n.starts_with(EXACT_ENTRY))
            .cloned()
            .collect()
    };
    assert_eq!(plain(&got_order), plain(&want_order), "{case}: entry order");
    for (name, data) in members {
        let text = String::from_utf8(data.clone()).unwrap();
        assert_eq!(
            text,
            want["files"][name].as_str().unwrap(),
            "{case}: {name}"
        );
    }
}

fn members_of(
    name: &str,
    guid: &str,
    wires: Option<&Value>,
    opts: &GmapOptions<'_>,
) -> Result<Members, String> {
    gmap_members(&Env::new(), name, guid, wires, opts)
}

fn wires_all() -> Value {
    json_of(include_str!("testdata/wires_all.json"))
}

#[test]
fn plain_export_has_the_label_the_module_and_only_the_named_pictures() {
    let opts = GmapOptions {
        made_by: "  Stacie  W ",
        note: "For the A-10.\n",
        ..GmapOptions::default()
    };
    let got = members_of(LEFT, BRACED, None, &opts).unwrap();
    check("plain", &got);
    // Never the unused picture, device.json or the outside reference.
    let names: Vec<&str> = got.iter().map(|(n, _)| n.as_str()).collect();
    assert!(!names
        .iter()
        .any(|n| n.contains("unused") || n.contains("device.json")));
}

#[test]
fn export_with_bindings_carries_wires_and_the_output_module_with_its_picture() {
    let wires = collect_wires(&profile(), LEFT_ID, None, &Env::new());
    let got = members_of(LEFT, BRACED, Some(&wires), &GmapOptions::default()).unwrap();
    check("wires", &got);
}

#[test]
fn export_of_chosen_modes_keeps_those_wires_their_tree_and_actions() {
    let wires = collect_wires(&profile(), LEFT_ID, None, &Env::new());
    let modes = vec!["Flight".to_owned()];
    let opts = GmapOptions {
        modes: Some(&modes),
        ..GmapOptions::default()
    };
    check(
        "wires_flight",
        &members_of(LEFT, BRACED, Some(&wires), &opts).unwrap(),
    );
}

#[test]
fn wires_without_modes_add_the_part_name_but_no_wires_file() {
    let none = collect_wires(&profile(), "", None, &Env::new());
    let got = members_of(LEFT, BRACED, Some(&none), &GmapOptions::default()).unwrap();
    check("wires_nomodes", &got);
}

#[test]
fn a_stick_with_no_module_file_gets_only_its_bindings() {
    let wires = collect_wires(&profile(), LEFT_ID, None, &Env::new());
    let opts = GmapOptions {
        no_file_ok: true,
        ..GmapOptions::default()
    };
    check(
        "nofile",
        &members_of(GHOST, GHOST_GUID, Some(&wires), &opts).unwrap(),
    );
    check(
        "nofile_nobind",
        &members_of(GHOST, GHOST_GUID, None, &opts).unwrap(),
    );
}

#[test]
fn a_damaged_module_file_goes_in_as_it_is_with_its_reason() {
    let opts = GmapOptions {
        keep_damaged: true,
        ..GmapOptions::default()
    };
    let got = members_of(BROKEN, BROKEN_GUID, None, &opts).unwrap();
    check("damaged", &got);
    assert_eq!(
        got[1].1,
        include_bytes!("testdata/inputs_broken_module.bin")
    );
}

#[test]
fn refusals_read_as_python_says_them() {
    let refusals = json_of(include_str!("testdata/refusals.json"));
    let opts = GmapOptions::default();
    assert_eq!(
        members_of(GHOST, GHOST_GUID, None, &opts).unwrap_err(),
        refusals["no_file"].as_str().unwrap()
    );
    assert_eq!(
        members_of(BROKEN, BROKEN_GUID, None, &opts).unwrap_err(),
        refusals["damaged"].as_str().unwrap()
    );
    assert_eq!(
        members_of("  ", "", None, &opts).unwrap_err(),
        refusals["empty_name"].as_str().unwrap()
    );
}

#[test]
fn collect_wires_matches_python() {
    let model = profile();
    let env = Env::new();
    assert_eq!(collect_wires(&model, LEFT_ID, None, &env), wires_all());
    // Braces and capitals are the same device.
    assert_eq!(collect_wires(&model, BRACED, None, &env), wires_all());
    let only = vec!["Default".to_owned()];
    assert_eq!(
        collect_wires(&model, LEFT_ID, Some(&only), &env),
        json_of(include_str!("testdata/wires_default.json"))
    );
    assert_eq!(
        collect_wires(&model, "", None, &env),
        json_of(include_str!("testdata/wires_none.json"))
    );
    assert_eq!(
        collect_wires(&model, "11111111-2222-3333-4444-555555555555", None, &env),
        json_of(include_str!("testdata/wires_other.json"))
    );
}

#[test]
fn only_modes_none_is_the_wires_as_they_are() {
    let wires = wires_all();
    assert_eq!(only_modes(&wires, None), wires);
}

#[test]
fn the_library_build_keeps_the_whole_folder_for_an_autosave() {
    let env = Env::new();
    let model = profile();
    let wires = collect_wires(&model, LEFT_ID, None, &env);
    let setups = json_of(include_str!("testdata/setups.json"));
    let cases: [(&str, &str, &str, Option<&Value>, bool); 5] = [
        ("setup_plain", LEFT, BRACED, None, false),
        ("setup_wires", LEFT, BRACED, Some(&wires), false),
        ("setup_exact", LEFT, BRACED, Some(&wires), true),
        ("setup_damaged", BROKEN, BROKEN_GUID, None, true),
        (
            "setup_nofile",
            GHOST,
            GHOST_GUID,
            Some(&collect_wires(&model, GHOST_GUID, None, &env)),
            true,
        ),
    ];
    for (case, name, guid, wires, keep) in cases {
        let built = build_setup(&env, name, guid, wires, keep).unwrap();
        let members = PackMembers::read(&built.data).unwrap().members;
        check(case, &members);
        let want = &setups[case];
        assert_eq!(
            built.damaged.as_ref().map(|(e, _)| e.as_str()),
            want["damaged"].as_str(),
            "{case}: damaged entry"
        );
        assert_eq!(
            built.exact.as_ref().map(|(e, _)| e.as_str()),
            want["exact"].as_str(),
            "{case}: exact entry"
        );
        let pack = DevicePack::read(&built.data).unwrap();
        let found = contents(&pack);
        let c = &want["contents"];
        assert_eq!(json!(found.holds), c["holds"], "{case}: holds");
        assert_eq!(json!(found.modes), c["modes"], "{case}: modes");
        assert_eq!(json!(found.actions), c["actions"], "{case}: actions");
        assert_eq!(Value::Object(found.vjoys), c["vjoys"], "{case}: vjoys");
    }
}

struct Profiles;

impl ProfilePort for Profiles {
    fn read(&self, path: &str, f: &mut dyn FnMut(&ProfileModel)) -> Result<(), String> {
        if path == "missing.xml" {
            return Err("missing.xml could not be read.".into());
        }
        f(&profile());
        Ok(())
    }
    fn batch(&self, _paths: &[String], _label: &str, _change: &mut ChangeFn<'_>) -> BatchResult {
        unimplemented!()
    }
    fn exists(&self, _stored: &str) -> bool {
        true
    }
}

#[test]
fn keep_drafts_name_hold_and_cover_as_keep_does() {
    // device_library._keep: one setup per profile, called what the user typed (S73); an autosave
    // is titled by its reason and covers what it was asked to keep.
    let env = Env::new();
    let paths = vec!["C:/profiles/Flight Profile.xml".to_owned()];
    let user = KeepRequest {
        origin: "user",
        own: true,
        reason: "",
        parts: None,
        name: "",
        description: "",
        keep_damaged: false,
    };
    let got = keep_drafts(&env, &Profiles, LEFT, BRACED, &paths, &user).unwrap();
    assert_eq!(got.len(), 1);
    let d = &got[0];
    assert_eq!(d.name, "", "no name typed");
    assert_eq!(d.holds, ["setup", "device_map", "appearance", "bindings"]);
    assert_eq!(d.covers, None);
    assert_eq!(d.module_file, "");
    assert_eq!(
        d.profiles,
        [
            json!({"name": "Flight Profile", "path": "C:/profiles/Flight Profile.xml",
                "modes": ["Default", "Flight"], "actions": 9})
        ]
    );
    assert_eq!(Value::Object(d.vjoys.clone()), json!({"1": 13, "2": 6}));

    // Only the selected parts are held.
    let some = vec!["bindings".to_owned()];
    let parts = KeepRequest {
        parts: Some(&some),
        name: "Mine",
        description: "Why",
        ..user
    };
    let got = keep_drafts(&env, &Profiles, LEFT, BRACED, &paths, &parts).unwrap();
    assert_eq!(
        (got[0].name.as_str(), got[0].description.as_str()),
        ("Mine", "Why")
    );
    assert_eq!(got[0].holds, ["bindings"]);

    // An autosave of a stick with no profile: titled by its reason, the folder exact.
    let auto = KeepRequest {
        origin: "autosave",
        own: false,
        reason: "Autosave: Swap",
        parts: None,
        name: "",
        description: "",
        keep_damaged: true,
    };
    let got = keep_drafts(&env, &Profiles, LEFT, BRACED, &[], &auto).unwrap();
    assert_eq!(got[0].name, "Autosave: Swap");
    assert!(got[0].profiles.is_empty());
    assert_eq!(got[0].covers.as_deref(), Some(&PARTS.map(String::from)[..]));
    assert_eq!(got[0].module_file, "module.json");

    // A damaged module file: kept as is, held as "setup_damaged" while "setup" is wanted.
    let got = keep_drafts(&env, &Profiles, BROKEN, BROKEN_GUID, &[], &auto).unwrap();
    assert_eq!(got[0].holds, ["setup_damaged"]);
    assert_eq!(got[0].module_file, "damaged");

    // A profile that can't be read stops it, nothing built.
    let bad = vec!["missing.xml".to_owned()];
    assert_eq!(
        keep_drafts(&env, &Profiles, LEFT, BRACED, &bad, &user).unwrap_err(),
        "missing.xml could not be read."
    );
    assert_eq!(
        keep_drafts(&env, &Profiles, "", BRACED, &paths, &user).unwrap_err(),
        "Choose a device."
    );
}

#[test]
fn current_pack_is_the_exact_build_with_what_it_holds() {
    let env = Env::new();
    let got = current_pack(&env, LEFT, BRACED, Some(&profile())).unwrap();
    assert_eq!(got.holds, ["setup", "device_map", "appearance", "bindings"]);
    assert_eq!(got.modes, ["Default", "Flight"]);
    let members = PackMembers::read(&got.data).unwrap();
    assert!(members.get("exact/module.json").is_some());
    let damaged = current_pack(&env, BROKEN, BROKEN_GUID, None).unwrap();
    assert_eq!(damaged.holds, ["setup_damaged"]);
}

// ---- Logical Device and OSC ids ----

struct IdEnv;

impl WireEnv for IdEnv {
    fn vjoy_module_name(&self, _vjoy: i64) -> String {
        String::new()
    }
    fn vjoy_allows(&self, _vjoy: i64, _kind: &str, _number: i64) -> bool {
        true
    }
    fn logical_uid_of(&self, kind: &str, number: i64) -> Option<String> {
        (kind == "button" && number == 7).then(|| "u-seven".to_owned())
    }
    fn osc_resolve(&self, uid: Option<&str>, kind: &str, number: i64) -> OscResolved {
        match uid {
            Some(u) if u == "gone" => OscResolved {
                ident: None,
                uid: Some(u.into()),
            },
            Some(u) => OscResolved {
                ident: Some(("axis".into(), 9)),
                uid: Some(u.into()),
            },
            None if kind == "button" && number == 2 => OscResolved {
                ident: Some(("button".into(), 2)),
                uid: Some("osc-row-1".into()),
            },
            None => OscResolved::default(),
        }
    }
    fn osc_rows(&self) -> Vec<Value> {
        vec![
            json!({"uid": "osc-row-1", "type": "button", "id": 2, "label": "fire"}),
            json!({"uid": "other", "type": "button", "id": 3, "label": "no"}),
        ]
    }
}

fn small_profile() -> ProfileModel {
    let text = format!(
        r#"<?xml version="1.0" ?>
<profile version="17">
    <inputs>
        <input>
            <device-id>11111111-2222-3333-4444-555555555555</device-id>
            <input-type>button</input-type>
            <mode>Default</mode>
            <input-id>5</input-id>
            <binding id="aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa">
                <behavior>button</behavior>
                <connect id="c1c1c1c1-aaaa-4aaa-8aaa-aaaaaaaaaaaa" to="bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb"/>
            </binding>
        </input>
        <input>
            <device-id>{osc}</device-id>
            <input-type>button</input-type>
            <mode>Default</mode>
            <input-id>2</input-id>
            <binding id="a2a2a2a2-aaaa-4aaa-8aaa-aaaaaaaaaaaa">
                <behavior>button</behavior>
                <connect id="c2c2c2c2-aaaa-4aaa-8aaa-aaaaaaaaaaaa" to="bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb"/>
            </binding>
        </input>
    </inputs>
    <settings><startup-mode>Default</startup-mode><macro-default-delay>0.05</macro-default-delay></settings>
    <library>
        <action id="bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb" type="map-to-logical-device">
            <property type="int"><name>logical-input-id</name><value>7</value></property>
            <property type="input_type"><name>logical-input-type</name><value>button</value></property>
        </action>
    </library>
    <modes><mode>Default</mode></modes>
    <devices/>
</profile>"#,
        osc = "a7c3e91b-4d2f-4e18-9b06-2f8c1d5a6e70"
    );
    ProfileModel::load(&text, None, &LoadContext::default()).unwrap()
}

#[test]
fn the_export_carries_the_logical_devices_permanent_id() {
    let model = small_profile();
    let wires = collect_wires(&model, "11111111-2222-3333-4444-555555555555", None, &IdEnv);
    let action = wires["actions"][0].as_str().unwrap();
    assert!(action.contains("<property type=\"string\"><name>logical-input-uid</name><value>u-seven</value></property></action>"), "{action}");
    // An action that has its id already is left alone.
    let mut with_id = parse_element(action).unwrap();
    let before = et_tostring(&with_id);
    with_logical_uids(&mut with_id, &IdEnv);
    assert_eq!(et_tostring(&with_id), before);
}

#[test]
fn osc_input_blocks_get_their_permanent_id_and_their_rows_travel() {
    let model = small_profile();
    let wires = collect_wires(&model, "a7c3e91b-4d2f-4e18-9b06-2f8c1d5a6e70", None, &IdEnv);
    let block = wires["modes"][0]["inputs"][0].as_str().unwrap();
    assert!(
        block.contains("<input-id>2</input-id><osc-uid>osc-row-1</osc-uid>"),
        "{block}"
    );
    assert_eq!(
        wires["osc"],
        json!([{"uid": "osc-row-1", "type": "button", "id": 2, "label": "fire"}])
    );
    // Only the rows the chosen modes use stay.
    let kept = only_modes(&wires, Some(&["Default".to_owned()]));
    assert_eq!(kept["osc"], wires["osc"]);
}

#[test]
fn small_pure_helpers_match_python() {
    assert_eq!(normal_ref("Left stick/chip.png"), "pictures/chip.png");
    assert_eq!(normal_ref("qml\\maps\\a.png"), "pictures/a.png");
    assert_eq!(normal_ref("  "), "");
    assert_eq!(normal_ref("C:/x/y.png"), "C:/x/y.png");
    assert_eq!(normal_ref("file:///c/y.png"), "file:///c/y.png");
    assert_eq!(picture_name("pictures/a.png"), "a.png");
    assert_eq!(picture_name("pictures/a/b.png"), "");
    assert_eq!(picture_name("C:/x.png"), "");
    assert_eq!(
        braced_guid("97b77b4007d811f08028444553540000"),
        "{97B77B40-07D8-11F0-8028-444553540000}"
    );
    assert!(guid_like("{97B77B40-07D8-11F0-8028-444553540000}"));
    assert!(!guid_like("name:vjoy_1"));
    assert_eq!(
        dumps_indent2(&json!({"a": [], "b": {}, "c": ["é", 1.0, 2]})),
        "{\n  \"a\": [],\n  \"b\": {},\n  \"c\": [\n    \"\\u00e9\",\n    1.0,\n    2\n  ]\n}"
    );
    assert_eq!(
        uuid_matches("x 0123ABCD-0123-0123-0123-0123456789ab y"),
        ["0123abcd-0123-0123-0123-0123456789ab"]
    );
}

// ---- RUST-GMAP-DIFFS ------------------------------------------------------------------

#[test]
fn actions_are_written_as_python_writes_them() {
    // Hand-edited XML: the Condition's connections and its label and mode out of order, a Map
    // to Xbox with " Left-Stick-X ", pad 9 and a numeric bool, a Chain with steps left empty.
    // The settings come as Python wrote them, then the place and the connections grouped by
    // point in the kind's point order (3.1).
    let model = ProfileModel::load(
        include_str!("testdata/profile_norm.xml"),
        Some(PathBuf::from("profile_norm.xml")),
        &LoadContext::default(),
    )
    .unwrap();
    let got = collect_wires(&model, LEFT_ID, None, &Env::new());
    let want = json_of(include_str!("testdata/wires_norm.json"));
    for key in ["outputs", "tree"] {
        assert_eq!(got[key], want[key], "{key}");
    }
    let (g, w) = (
        got["actions"].as_array().unwrap(),
        want["actions"].as_array().unwrap(),
    );
    assert_eq!(g.len(), w.len());
    for (a, b) in g.iter().zip(w) {
        assert_eq!(a, b);
    }
    assert_eq!(got, want);
    // The walk follows the points in order: the true point's boxes before the false one's.
    let actions: Vec<&str> = got["actions"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let at = |id: &str| {
        actions
            .iter()
            .position(|a| a.contains(&format!("<action id=\"{id}")))
            .unwrap()
    };
    assert!(at("6f0eca22") < at("e522fe6a"));
}

#[test]
fn a_bad_wires_file_is_refused_on_read_back_with_pythons_text() {
    let case = json_of(include_str!("testdata/read_back_bad.json"));
    let env = Env::new();
    let built = build_setup(&env, LEFT, BRACED, Some(&case["wires"]), false).unwrap();
    assert_eq!(
        read_back(&built.data).unwrap_err(),
        case["problem"].as_str().unwrap()
    );
    // A good pack reads back.
    let good = build_setup(&env, LEFT, BRACED, Some(&wires_all()), false).unwrap();
    assert!(read_back(&good.data).is_ok());
}

// ---- the actions' write hooks (RUST-GMAP-DIFFS) ----

fn vjoy_blocks(wires: &Value) -> Vec<String> {
    wires["actions"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|a| a.as_str())
        .filter(|a| a.contains("type=\"map-to-vjoy\""))
        .map(str::to_owned)
        .collect()
}

fn rules_with(
    hook: crate::profile_model::WriteHook,
) -> std::sync::Arc<crate::profile_model::ActionRules> {
    let mut rules = crate::profile_model::ActionRules::new();
    rules.register("map-to-vjoy", "Map to vJoy", |_| Vec::new());
    rules.register_writer("map-to-vjoy", hook);
    std::sync::Arc::new(rules)
}

#[test]
fn an_unfinished_action_is_left_out_of_the_actions_and_its_wire_with_it() {
    // D-XI-FIXES 8, 08 S124: not kept as a wire with an empty action, so an import never
    // replaces a working wire by it; it is said instead.
    let mut model = profile();
    let before = collect_wires(&model, LEFT_ID, None, &Env::new());
    assert!(!vjoy_blocks(&before).is_empty());
    let mut rules = crate::profile_model::ActionRules::new();
    rules.register("map-to-vjoy", "Map to vJoy", |_| {
        vec!["Choose a vJoy device.".to_owned()]
    });
    rules.register_writer("map-to-vjoy", |a, _| Some(a.clone()));
    model.set_rules(Some(std::sync::Arc::new(rules)));
    let after = collect_wires_report(&model, LEFT_ID, None, &Env::new());
    assert!(vjoy_blocks(&after.wires).is_empty());
    // Still named by the Macro's vJoy step, which is written (D-XI-FIXES 5).
    assert_eq!(after.wires["outputs"], json!(["vJoy 1"]));
    assert!(!after.left_out.is_empty());
}

/// 16 S5: a finished box of a known kind whose settings can't be read (its write hook can't load
/// it) is kept exactly as written, with its connections and place, and its wire with it; it is
/// not left out. Fails on the old code: the hook's None dropped it like an unfinished box.
#[test]
fn a_box_whose_settings_cant_be_read_is_kept_as_written_with_its_wire() {
    let mut model = profile();
    let before = vjoy_blocks(&collect_wires(&model, LEFT_ID, None, &Env::new()));
    assert!(!before.is_empty());
    model.set_rules(Some(rules_with(|_, _| None)));
    let after = collect_wires_report(&model, LEFT_ID, None, &Env::new());
    let kept = vjoy_blocks(&after.wires);
    assert_eq!(kept.len(), before.len());
    let as_written: Vec<String> = model
        .library()
        .iter()
        .filter(|a| a.attribute("type") == Some("map-to-vjoy"))
        .map(crate::profile_model::actions::et_tostring)
        .collect();
    for block in &kept {
        assert!(
            as_written.contains(block),
            "kept exactly as written: {block}"
        );
    }
    assert!(after.left_out.is_empty(), "{:?}", after.left_out);
}

#[test]
fn an_action_the_hook_writes_gets_the_label_and_mode_last_as_python_writes_them() {
    let mut model = profile();
    model.set_rules(Some(rules_with(|action, _| {
        let mut node = Element::new("action");
        node.attributes = action.attributes.clone();
        node.children
            .push(Node::Element(Element::with_text("marker", "x")));
        Some(node)
    })));
    let wires = collect_wires(&model, LEFT_ID, None, &Env::new());
    let blocks = vjoy_blocks(&wires);
    assert!(!blocks.is_empty());
    for block in blocks {
        assert!(
            block.contains("<marker>x</marker><property type=\"string\"><name>action-label</name>")
        );
        assert!(
            block.ends_with("</value></property></action>")
                && block.contains("<name>activation-mode</name>")
        );
    }
}

/// 10 LIB-DUP-INPUT-WORD: the words a pack line gives each kind of input stay exactly as they
/// were now that it takes them from the pack's own (`base_name`, `mouse_word`). Passes on the
/// old code too: it pins the text.
#[test]
fn input_words_keep_their_text() {
    let env = Env::new();
    let input = |kind: &str, id: &str| crate::profile_xml::Input {
        device_id: BRACED.to_owned(),
        input_type: kind.to_owned(),
        mode: "Default".to_owned(),
        input_id: id.to_owned(),
        osc_uid: None,
        bindings: Vec::new(),
        action_name: String::new(),
    };
    let line = |kind: &str, id: &str| super::collect::input_word(&input(kind, id), &env);
    assert_eq!(line("axis", "2"), "Axis 2");
    assert_eq!(line("hat", "1"), "Hat 1");
    assert_eq!(line("button", "3"), "Button 3");
    assert_eq!(line("mouse", "1"), "Mouse Left");
    assert_eq!(line("mouse", "10"), "Mouse Wheel Up");
    assert_eq!(line("mouse", "7"), "Mouse 7");
    assert_eq!(line("virtual-button", "4"), "Control 4");
}

/// 08 #43: a `.gmap` of some modes keeps only the OSC rows their inputs use; a row of a mode
/// left out goes, and with no row left the list goes too. Passes on today's code: it pins the
/// filter that had no test (each row is kept when its permanent id is in a kept input block).
#[test]
fn only_the_osc_rows_of_the_chosen_modes_stay() {
    let block = |id: i64, uid: &str| {
        format!(
            "<input><device-id>{UUID_OSC}</device-id><input-type>button</input-type>\
             <input-id>{id}</input-id><osc-uid>{uid}</osc-uid></input>"
        )
    };
    let a = "0f1e2d3c-4b5a-4968-8776-a5b4c3d2e1f0";
    let b = "1f1e2d3c-4b5a-4968-8776-a5b4c3d2e1f0";
    let wires = json!({
        "modes": [
            {"name": "A", "lines": ["Button 1"], "inputs": [block(1, a)]},
            {"name": "B", "lines": ["Button 2"], "inputs": [block(2, b)]},
        ],
        "actions": [],
        "outputs": [],
        "tree": {"A": "", "B": ""},
        "osc": [
            {"uid": a, "type": "button", "id": 1, "label": "/a"},
            {"uid": b, "type": "button", "id": 2, "label": "/b"},
        ],
    });
    let kept = only_modes(&wires, Some(&["A".to_owned()]));
    assert_eq!(
        kept["osc"],
        json!([{"uid": a, "type": "button", "id": 1, "label": "/a"}])
    );
    let none = only_modes(&wires, Some(&["C".to_owned()]));
    assert!(none.get("osc").is_none(), "{none}");
}
