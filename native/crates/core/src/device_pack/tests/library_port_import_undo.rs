// SPDX-License-Identifier: GPL-3.0-only

//! What a Copy or Restore in the Device Library gets from the importer (10 S69) and what its
//! Undo takes back (10 S41). On the code before D-SHARE-DEVICES the port gave the modes, the
//! counts and the missing Logical Device inputs only, passed no choices on, and said nothing
//! of what an import made.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::fs;
use std::sync::Mutex;

use serde_json::json;

use super::*;
use crate::library_copy::{Choices, Onto, PackPort};
use crate::library_made::Made;
use crate::library_made::MadeFile;
use crate::profile_model::LoadContext;
use crate::stores::PackMembers;

const RIGHT: &str = "{12345678-1234-1234-1234-1234567890AB}";
const OTHER: &str = "22222222-2222-2222-2222-222222222222";
const LABEL: &str = r#"{"format":"gremlin-device","version":1,"device":"Left stick","deviceName":"Left stick","id":"97B77B4007D811F08028444553540000","parts":["folder","bindings"]}"#;
const MODULE: &str = r#"{"kind":"control.hardware","device":"Left stick","claim":{"buttons":[1,2],"axes":[],"hats":[],"keys":[],"friendly":{}},"nodes":[]}"#;

/// The Logical Device's inputs and the vJoys this PC has.
#[derive(Default)]
struct World {
    vjoys: Vec<i64>,
    logical: Mutex<Vec<(String, InputType, i64)>>,
}

impl World {
    fn rows(&self) -> std::sync::MutexGuard<'_, Vec<(String, InputType, i64)>> {
        self.logical
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl PackWorld for World {
    fn logical_by_uid(&self, uid: &str) -> bool {
        self.rows().iter().any(|(u, _, _)| u == uid)
    }
    fn logical_exists(&self, kind: InputType, number: i64) -> bool {
        self.rows()
            .iter()
            .any(|(_, k, n)| (*k, *n) == (kind, number))
    }
    fn logical_create(
        &self,
        kind: InputType,
        number: i64,
        uid: Option<&str>,
    ) -> Result<(String, i64), String> {
        let uid = uid.map_or_else(|| format!("made-{number}"), str::to_owned);
        self.rows().push((uid.clone(), kind, number));
        Ok((uid, number))
    }
    fn logical_remove(&self, uid: &str) {
        self.rows().retain(|(u, _, _)| u != uid);
    }
    fn logical_save(&self) -> Result<(), String> {
        Ok(())
    }
    fn osc_resolve(
        &self,
        _uid: Option<&str>,
        _kind: InputType,
        _number: i64,
    ) -> (Option<OscIdent>, Option<String>) {
        (None, None)
    }
    fn osc_create(&self, _row: &Doc) -> Option<String> {
        None
    }
    fn osc_save(&self) -> Result<(), String> {
        Ok(())
    }
    fn logical_ident_of_uid(&self, uid: &str) -> Option<(InputType, i64)> {
        self.rows()
            .iter()
            .find(|(u, _, _)| u == uid)
            .map(|(_, k, n)| (*k, *n))
    }
    fn logical_delete(&self, kind: InputType, number: i64) {
        self.rows().retain(|(_, k, n)| (*k, *n) != (kind, number));
    }
    fn osc_row_of_uid(&self, _uid: &str) -> Option<(OscIdent, String)> {
        None
    }
    fn osc_delete(&self, _uid: &str) {}
    fn osc_targets(&self) -> Vec<Doc> {
        Vec::new()
    }
    fn osc_target_add(&self, _target: &Doc) -> Result<(), String> {
        Ok(())
    }
    fn osc_target_remove(&self, _id: &str) {}
    fn vjoy_driver_problem(&self) -> (String, String) {
        (String::new(), String::new())
    }
    fn vjoy_exists(&self, number: i64) -> bool {
        self.vjoys.contains(&number)
    }
    fn xbox_driver_problem(&self) -> (String, String) {
        (String::new(), String::new())
    }
    fn key_label(&self, ident: &str) -> String {
        ident.to_owned()
    }
}

fn property(kind: &str, name: &str, value: &str) -> String {
    format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
}

/// One input (Button `number` in `mode`) and its root action over `child`.
fn input(number: i64, mode: &str, device: &str) -> String {
    format!(
        "<input><device-id>{device}</device-id><input-type>button</input-type><mode>{mode}</mode><input-id>{number}</input-id><action-configuration><root-action>1111111{number}-1111-4111-8111-111111111111</root-action><behavior>button</behavior></action-configuration></input>"
    )
}

fn root(number: i64) -> String {
    format!(
        "<action id=\"1111111{number}-1111-4111-8111-111111111111\" type=\"root\">{}<action-id>2222222{number}-2222-4222-8222-222222222222</action-id></action>",
        property("string", "action-label", "root")
    )
}

fn child(number: i64, tag: &str, properties: &str) -> String {
    format!("<action id=\"2222222{number}-2222-4222-8222-222222222222\" type=\"{tag}\">{properties}</action>")
}

const SENDER: &str = "97b77b40-07d8-11f0-8028-444553540000";

/// A device file: Button 1 (Landing, under Flight) to vJoy 2, Button 2 to Logical button 7,
/// Button 3 to a Macro step of another stick.
fn pack(dir: &Dir) -> String {
    let wires = json!({
        "modes": [
            {"name": "Default", "inputs": [input(2, "Default", SENDER), input(3, "Default", SENDER)]},
            {"name": "Landing", "inputs": [input(1, "Landing", SENDER)]},
        ],
        "actions": [
            root(1),
            child(1, "map-to-vjoy", &property("int", "vjoy-device-id", "2")),
            root(2),
            child(2, "map-to-logical-device", &format!(
                "{}{}{}",
                property("string", "logical-input-uid", "uid-seven"),
                property("string", "logical-input-type", "button"),
                property("int", "logical-input-id", "7"),
            )),
            root(3),
            child(3, "macro", &format!(
                "<macro-action type=\"joystick\">{}{}{}</macro-action>",
                property("string", "device-guid", OTHER),
                property("string", "input-type", "button"),
                property("int", "input-id", "4"),
            )),
        ],
        "tree": {"Default": "", "Flight": "Default", "Landing": "Flight"},
    })
    .to_string();
    let bytes = PackMembers {
        members: [
            ("gmap.json", LABEL),
            ("module.json", MODULE),
            ("bindings/wires.json", &wires),
        ]
        .iter()
        .map(|(n, d)| ((*n).to_owned(), d.as_bytes().to_vec()))
        .collect(),
    }
    .write()
    .unwrap();
    let path = dir.0.join("friend.gmap");
    fs::write(&path, bytes).unwrap();
    path.to_string_lossy().into_owned()
}

/// A store whose Right stick has its own folder.
fn store(dir: &Dir) -> (FakeStore, PathBuf) {
    let root = dir.0.join("modules");
    let folder = root.join("Right stick");
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("device.json"),
        r#"{"id": "123456781234123412341234567890AB", "name": "Right stick"}"#,
    )
    .unwrap();
    (FakeStore::new(&root), folder)
}

fn profile(library: &str, inputs: &str) -> ProfileModel {
    ProfileModel::load(
        &format!("<profile version=\"16\"><settings><startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay></settings><devices/><modes><mode>Default</mode></modes><library>{library}</library><inputs>{inputs}</inputs></profile>"),
        None,
        &LoadContext::default(),
    )
    .unwrap_or_else(|e| panic!("{e}"))
}

fn onto(choices: &Choices) -> Onto<'_> {
    Onto {
        guid: RIGHT,
        choices,
        keep_links: false,
    }
}

const WIRES: [&str; 2] = ["wire:Default", "wire:Landing"];

fn wires() -> Vec<String> {
    WIRES.iter().map(|w| (*w).to_owned()).collect()
}

/// Fails on the old code: none of this was in the plan.
#[test]
fn the_plan_says_what_the_bindings_do_here() {
    let dir = Dir::new();
    let (store, _) = store(&dir);
    let world = World {
        vjoys: vec![1, 3],
        ..World::default()
    };
    let imp = PackImport::new(&store, &world);
    let choices = Choices::default();
    let plan = PackPort::plan_wires(
        &imp,
        &pack(&dir),
        &wires(),
        None,
        &onto(&choices),
        Some(&profile("", "")),
    )
    .unwrap();
    assert_eq!(plan.outputs.len(), 1);
    let output = &plan.outputs[0];
    assert_eq!((output.name.as_str(), output.actions), ("vJoy 2", 1));
    assert!(!output.here);
    assert_eq!(output.choices, ["vJoy 1", "vJoy 3"]);
    assert_eq!(output.to, "vJoy 1", "a free vJoy is offered first");
    assert_eq!(
        plan.missing_logical,
        [("button".to_owned(), 7, "uid-seven".to_owned())]
    );
    // The parent comes with its child.
    assert_eq!(plan.makes_modes, ["Landing", "Flight"]);
    assert_eq!(plan.other_devices, ["Third stick"]);
}

/// Fails on the old code: the vJoy followed an output module of the file only, and the Library
/// passed no choice on.
#[test]
fn the_outputs_go_where_the_user_sends_them_also_without_an_output_module() {
    let dir = Dir::new();
    let (store, _) = store(&dir);
    let world = World::default();
    let imp = PackImport::new(&store, &world);
    let choices = Choices::of(Some(&json!({"outputs": {"vJoy 2": "vJoy 1"}})));
    let mut open = profile("", "");
    let done = PackPort::apply(
        &imp,
        &pack(&dir),
        "Right stick",
        &wires(),
        Some(&mut open),
        false,
        &onto(&choices),
    );
    assert!(done.ok, "{}", done.error);
    let vjoys: Vec<PackRef> = open
        .library()
        .iter()
        .flat_map(|a| refs_of(&et_tostring(a)))
        .filter(|r| matches!(r, PackRef::Vjoy(_)))
        .collect();
    assert_eq!(vjoys, [PackRef::Vjoy(1)]);
}

/// 10 S76, S81: a configuration that came from somebody else's stick (the id in the file isn't
/// this stick's) goes onto the user's own: its inputs, and the actions that name its own stick.
/// Another stick an action names stays that one.
#[test]
fn a_file_of_another_physical_stick_goes_onto_this_one() {
    let dir = Dir::new();
    let (store, folder) = store(&dir);
    let world = World::default();
    let imp = PackImport::new(&store, &world);
    let choices = Choices::default();
    let file = pack(&dir);
    let items: Vec<String> = std::iter::once("in.checks".to_owned())
        .chain(wires())
        .collect();
    let mut open = profile("", "");
    for named in [OTHER, SENDER] {
        let mut members = PackMembers::read(&fs::read(&file).unwrap()).unwrap();
        for (_, data) in &mut members.members {
            *data = String::from_utf8(data.clone())
                .unwrap()
                .replace(OTHER, named)
                .into_bytes();
        }
        fs::write(&file, members.write().unwrap()).unwrap();
        let done = PackPort::apply(
            &imp,
            &file,
            "Right stick",
            &items,
            Some(&mut open),
            false,
            &onto(&choices),
        );
        assert!(done.ok, "{}", done.error);
        let right = parse_guid(RIGHT).unwrap();
        assert_eq!(open.inputs().count(), 3);
        assert!(open.inputs().all(|i| i.device_id == right));
        let sticks: Vec<PackRef> = open
            .library()
            .iter()
            .flat_map(|a| refs_of(&et_tostring(a)))
            .filter(|r| matches!(r, PackRef::Stick(_)))
            .collect();
        let want = if named == OTHER {
            OTHER
        } else {
            right.as_str()
        };
        assert_eq!(sticks, [PackRef::Stick(want.to_owned())]);
        assert!(!open.xml_text().to_lowercase().contains(SENDER));
    }
    // Its module file is this stick's too.
    let module = fs::read_to_string(folder.join("module.json")).unwrap();
    assert!(module.contains("Right stick"), "{module}");
    assert!(!module.to_lowercase().contains(SENDER), "{module}");
}

/// Fails on the old code: what an import made was dropped, so Undo left it. The record goes
/// through `library.json`, so it works after a restart.
#[test]
fn what_an_import_made_is_recorded_and_taken_back_unless_it_is_used() {
    let dir = Dir::new();
    let (store, _) = store(&dir);
    let world = World::default();
    let imp = PackImport::new(&store, &world);
    let choices = Choices::of(Some(&json!({"createLogical": true})));
    let mut open = profile("", "");
    let file = pack(&dir);
    let put = |open: &mut ProfileModel| {
        PackPort::apply(
            &imp,
            &file,
            "Right stick",
            &wires(),
            Some(open),
            false,
            &onto(&choices),
        )
    };
    let done = put(&mut open);
    assert!(done.ok, "{}", done.error);
    assert_eq!(done.made.logical, ["uid-seven"]);
    assert_eq!(done.made.modes.len(), 1);
    assert!(open.mode_exists("Flight") && open.mode_exists("Landing"));
    // A second profile gets its modes; the input is made once.
    let second = put(&mut profile("", ""));
    assert!(second.ok && second.made.logical.is_empty());
    assert_eq!(second.made.modes, done.made.modes);
    assert_eq!(world.rows().len(), 1);

    let mut change = Map::new();
    change.insert("detail".into(), done.made.detail().unwrap());
    let text = Value::Object(change).to_string();
    let Value::Object(change) = serde_json::from_str(&text).unwrap() else {
        panic!("a change is an object");
    };
    let made = Made::of_change(&change);
    assert_eq!(made, done.made);

    // An action still names it: it stays.
    let used = imp.used_by(&made, &open);
    assert!(used.contains("uid-seven"));
    let back = PackPort::take_back(&imp, &made, &used);
    assert_eq!(
        back.notes,
        ["These stay on the Logical Device because they have actions now: Button 7."]
    );
    assert_eq!(world.rows().len(), 1);
    // Nothing does: it goes.
    let used = imp.used_by(&made, &profile("", ""));
    assert!(used.is_empty());
    let back = PackPort::take_back(&imp, &made, &used);
    assert!(back.logical && back.notes.is_empty(), "{back:?}");
    assert!(world.rows().is_empty());
    assert!(Made::of_change(&Map::new()).is_empty());
}

fn made_file(folder: &Path, file: &str, before: Option<&[u8]>) -> Made {
    let wrote = fs::read(folder.join(file)).unwrap();
    Made {
        files: vec![MadeFile {
            device: crate::module_folders::dir_id(folder),
            file: file.to_owned(),
            folder: folder.file_name().unwrap().to_string_lossy().into_owned(),
            before: before.map(<[u8]>::to_vec),
            wrote: crate::fingerprint::sha1_hex(&wrote, 40),
        }],
        ..Made::default()
    }
}

/// Fails on the old code: a sound a Copy brought stayed in the stick's folder for good.
#[test]
fn a_sound_the_change_brought_goes_again_unless_an_action_plays_it() {
    let dir = Dir::new();
    let (store, folder) = store(&dir);
    let world = World::default();
    let imp = PackImport::new(&store, &world);
    fs::create_dir_all(folder.join("sounds")).unwrap();
    let sound = folder.join("sounds").join("beep.wav");
    fs::write(&sound, b"RIFF").unwrap();
    let made = made_file(&folder, "sounds/beep.wav", None);
    let plays = profile(
        &format!(
            "{}{}",
            root(1),
            child(
                1,
                "play-sound",
                &property(
                    "string",
                    "filename",
                    "&lt;device 12345678-1234-1234-1234-1234567890ab&gt;\\sounds\\beep.wav",
                )
            )
        ),
        &input(1, "Default", OTHER),
    );
    let used = imp.used_by(&made, &plays);
    let back = PackPort::take_back(&imp, &made, &used);
    assert!(sound.is_file(), "an action plays it");
    assert_eq!(
        back.notes,
        ["These sounds stay because actions play them now: beep.wav."]
    );
    PackPort::take_back(&imp, &made, &BTreeSet::new());
    assert!(!sound.exists());
    // Gone already: nothing to say.
    let again = PackPort::take_back(&imp, &made, &BTreeSet::new());
    assert!(again.notes.is_empty(), "{again:?}");
}

/// Fails on the old code: nothing kept the output module an import replaced. One saved again
/// since is named for Undo's question, and goes back after a yes (question 8 a).
#[test]
fn a_replaced_output_module_is_put_back_also_after_a_later_save() {
    let dir = Dir::new();
    let (store, _) = store(&dir);
    let folder = dir.0.join("modules").join("vJoy 1");
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("device.json"),
        r#"{"id": "name:vjoy_1", "name": "vJoy 1"}"#,
    )
    .unwrap();
    let module = folder.join("module.json");
    let old = br#"{"device":"vJoy 1","direction":"dest","claim":{"buttons":[1]}}"#;
    fs::write(&module, old).unwrap();
    let output = r#"{"device":"vJoy 1","direction":"dest","claim":{"buttons":[2],"axes":[],"hats":[]},"pack":{"exportedName":"vJoy 1","slug":"vjoy_1"}}"#;
    let bytes = PackMembers {
        members: [
            ("gmap.json", LABEL),
            ("module.json", MODULE),
            ("bindings/outputs/vjoy_1.json", output),
        ]
        .iter()
        .map(|(n, d)| ((*n).to_owned(), d.as_bytes().to_vec()))
        .collect(),
    }
    .write()
    .unwrap();
    let file = dir.0.join("output.gmap");
    fs::write(&file, bytes).unwrap();
    let world = World::default();
    let imp = PackImport::new(&store, &world);
    let choices = Choices::default();
    let items = vec!["out:vjoy_1.checks".to_owned(), "in.checks".to_owned()];
    let put = || {
        let done = PackPort::apply(
            &imp,
            &file.to_string_lossy(),
            "Right stick",
            &items,
            None,
            false,
            &onto(&choices),
        );
        assert!(done.ok, "{}", done.error);
        done.made
    };
    let made = put();
    // The stick's own module file is the autosave's to put back.
    assert_eq!(made.files.len(), 1, "{made:?}");
    assert_eq!(made.files[0].device, "name:vjoy_1");
    assert_ne!(fs::read(&module).unwrap(), old);
    PackPort::take_back(&imp, &made, &BTreeSet::new());
    assert_eq!(fs::read(&module).unwrap(), old);

    let made = put();
    fs::write(&module, b"{\"device\":\"vJoy 1\"}").unwrap();
    assert_eq!(
        PackPort::changed_since(&imp, &made, &BTreeSet::new()),
        ["vJoy 1\\module.json"]
    );
    let back = PackPort::take_back(&imp, &made, &BTreeSet::new());
    assert!(back.notes.is_empty(), "{back:?}");
    assert_eq!(fs::read(&module).unwrap(), old);
}
