// SPDX-License-Identifier: GPL-3.0-only

//! The imported setup's question over the program's real owners (03 S153): a stick's own file,
//! imported as a new device, and a stick of the same kind with another id plugged in after it.
//! Each world is made on a thread of its own, which is its main thread. New: on the old code
//! the second stick took the imported folder by itself and its actions stayed with the old id.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::sync::mpsc;
use std::time::Duration;

use gremlin_core::device_pack::{item_ids, read_zip};
use gremlin_core::event::InputType;
use gremlin_core::profile_model::InputKey;
use gremlin_ui::backends::device_pack::{PackOwners, RustPackBackend};
use gremlin_ui::device_pack_window::{Assembled, PackBackend};
use serde_json::{json, Map, Value};

use super::*;
use crate::program_screens::tests::{world, World};

const LIMIT: Duration = Duration::from_secs(30);
const NAME: &str = "Pilot";
/// The stick the file came from, and the one plugged in later (`test.plug` "device").
const SAMS: &str = "7E570021-0021-7E57-7E57-000000000021";
const HERE: &str = "7E570022-0022-7E57-7E57-000000000022";

fn within(test: impl FnOnce() + Send + 'static) {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        test();
        let _ = tx.send(());
    });
    match rx.recv_timeout(LIMIT) {
        Ok(()) => {}
        Err(mpsc::RecvTimeoutError::Timeout) => panic!("it hangs: no end within {LIMIT:?}"),
        Err(mpsc::RecvTimeoutError::Disconnected) => panic!("it failed (see the panic above)"),
    }
}

/// A profile whose button 2 of `guid` sends an OSC message.
fn profile_xml(guid: &str) -> String {
    let (root, action) = (
        "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa",
        "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb",
    );
    let target = gremlin_core::osc_files::default_target();
    format!(
        r#"<?xml version="1.0" ?><profile version="14"><inputs><input><device-id>{guid}</device-id><input-type>button</input-type><mode>Default</mode><input-id>2</input-id><action-configuration><root-action>{root}</root-action><behavior>button</behavior></action-configuration></input></inputs><settings><startup-mode>Default</startup-mode><macro-default-delay>0.05</macro-default-delay></settings><library><action id="{root}" type="root"><actions><action-id>{action}</action-id></actions><property type="string"><name>action-label</name><value>Root</value></property><property type="activation-mode"><name>activation-mode</name><value>disallowed</value></property></action><action id="{action}" type="send-osc"><property type="string"><name>target</name><value>{}</value></property><property type="string"><name>target-name</name><value>Default</value></property><property type="string"><name>address</name><value>/x</value></property><property type="string"><name>action-label</name><value>Send OSC</value></property><property type="activation-mode"><name>activation-mode</name><value>press</value></property></action></library><modes><mode>Default</mode></modes><devices/></profile>"#,
        target["id"].as_str().unwrap()
    )
}

struct Rig {
    w: World,
    library: ProgramLibrary,
    setups: Arc<ImportedSetups>,
    /// The guids as the program lists them: the file's stick and the one plugged in.
    sams: String,
    here: String,
}

impl Rig {
    /// Sam's stick exported, gone with its folder, its file imported as a new device into an
    /// empty profile; then a stick of the same kind is plugged in.
    fn new(tag: &str) -> Rig {
        let w = world(tag);
        let library = w.install();
        let setups = ImportedSetups::new(&w.runtime, &library, &w.config, &w.notices).unwrap();
        let mut rig = Rig {
            w,
            library,
            setups,
            sams: String::new(),
            here: String::new(),
        };
        rig.sams = rig.plug(SAMS);
        let store = rig.w.runtime.store().unwrap();
        let module = store
            .ensure_device_dir(NAME, &rig.sams)
            .unwrap()
            .join("module.json");
        std::fs::write(
            &module,
            json!({"kind": "control.hardware", "device": NAME, "direction": "source",
                   "boundGuidLocal": rig.sams,
                   "claim": {"buttons": [1, 2], "axes": [], "hats": []}})
            .to_string(),
        )
        .unwrap();
        rig.load("sam.xml", &profile_xml(&rig.sams));
        let backend =
            RustPackBackend::new(Arc::clone(&rig.library.pack_owners) as Arc<dyn PackOwners>);
        let pack = rig.w.dir.join("Pilot.gmap").display().to_string();
        let planned = backend
            .plan_pack(NAME, None, &Map::new(), &rig.sams)
            .unwrap();
        let Assembled::Built(plan) = planned else {
            panic!("the export was refused: {planned:?}");
        };
        assert_eq!(backend.write_pack(plan, &pack).unwrap()["ok"], json!(true));

        rig.call("test.unplug", &json!({"device": rig.sams}));
        std::fs::remove_dir_all(module.parent().unwrap()).unwrap();
        rig.library.host.profile().open_new();
        let ids = item_ids(&read_zip(&std::fs::read(&pack).unwrap()).unwrap()).unwrap();
        let items: Vec<String> = ids
            .input
            .into_iter()
            .chain(ids.modes.iter().map(|m| format!("wire:{m}")))
            .collect();
        let chosen = json!({"items": items, "outputs": {}, "createLogical": false});
        let out = backend
            .import_as_new(&pack, "", chosen.as_object().unwrap())
            .unwrap();
        assert_eq!(out["ok"], json!(true), "{out}");
        assert!(rig.setups.next().is_none(), "no stick is here yet");
        rig.here = rig.plug(HERE);
        rig
    }

    fn call(&self, name: &str, args: &Value) -> Value {
        let api = crate::test_mode::control_api(self.w.runtime.engine().unwrap(), "test");
        let out = api.dispatch(name, Some(args));
        assert_eq!(out["ok"], json!(true), "{out}");
        out["result"].clone()
    }

    fn plug(&self, id: &str) -> String {
        let out = self.call(
            "test.plug",
            &json!({"name": NAME, "axes": 2, "buttons": 8, "hats": 1, "device": id}),
        );
        assert_eq!(out["listed"], json!(true), "{out}");
        out["device"].as_str().unwrap().to_owned()
    }

    fn load(&self, name: &str, text: &str) {
        let path = self.w.dir.join(name);
        std::fs::write(&path, text).unwrap();
        self.library.host.profile().load(&path).unwrap();
    }

    /// The open profile has actions on button 2 of this device.
    fn bound(&self, guid: &str) -> bool {
        let key = InputKey::new(guid, InputType::JoystickButton, 2, "Default");
        self.library
            .host
            .profile()
            .with_open(|model| model.input(&key).is_some_and(|i| !i.bindings.is_empty()))
    }

    fn device(&self, folder: &str) -> Value {
        let file = self.w.dir.join("modules").join(folder).join("device.json");
        serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap()
    }
}

/// Plugged in, asked, applied: the folder, the open profile and a saved one are the stick's,
/// an autosave of the imported device is in the Device Library, and it isn't asked again.
#[test]
fn the_setup_becomes_the_sticks() {
    within(|| {
        let rig = Rig::new("setup-apply");
        assert!(rig.bound(&rig.sams) && !rig.bound(&rig.here));
        let saved = rig.w.folders.profiles_dir().join("flying.xml");
        std::fs::create_dir_all(saved.parent().unwrap()).unwrap();
        std::fs::write(&saved, profile_xml(&rig.sams)).unwrap();

        let (question, file) = rig.setups.next().expect("the question");
        assert!(
            question.starts_with("You have an imported setup"),
            "{question}"
        );
        assert!(question.contains("for this device, Pilot."), "{question}");
        assert!(file.starts_with("Pilot.gmap, imported "), "{file}");
        assert!(rig.setups.answer(true));

        let device = rig.device(NAME);
        assert!(device.get("imported").is_none(), "{device}");
        assert_eq!(
            device["id"],
            json!(rig.here.replace(['-', '{', '}'], "").to_uppercase())
        );
        assert!(rig.bound(&rig.here) && !rig.bound(&rig.sams));
        let text = std::fs::read_to_string(&saved).unwrap().to_uppercase();
        assert!(text.contains(HERE) && !text.contains(SAMS), "{text}");
        let kept = rig.library.host.library().devices().iter().any(|row| {
            row.setups
                .iter()
                .any(|s| s.reason == "Autosave: before applying an imported setup")
        });
        assert!(kept, "the autosave");
        assert!(rig.setups.next().is_none());
        rig.w.finish();
    });
}

/// Not Now: the actions and the folder stay with the imported device, the stick has a folder
/// of its own and the setup isn't asked about again.
#[test]
fn not_now_leaves_both_devices() {
    within(|| {
        let rig = Rig::new("setup-not-now");
        assert!(rig.setups.next().is_some());
        assert!(rig.setups.answer(false));
        assert!(rig.bound(&rig.sams) && !rig.bound(&rig.here));
        assert!(rig.device(NAME).get("imported").is_none());
        let id = |guid: &str| json!(guid.replace(['-', '{', '}'], "").to_uppercase());
        assert_eq!(rig.device(NAME)["id"], id(&rig.sams));
        assert_eq!(rig.device("Pilot (2)")["id"], id(&rig.here));
        assert!(rig.setups.next().is_none());
        rig.w.finish();
    });
}

/// The stick went while the question was open: nothing moves, and it waits for the next time.
#[test]
fn a_stick_that_went_meanwhile_gets_nothing() {
    within(|| {
        let rig = Rig::new("setup-gone");
        assert!(rig.setups.next().is_some());
        rig.call("test.unplug", &json!({"device": rig.here}));
        assert!(!rig.setups.answer(true));
        assert!(rig.bound(&rig.sams));
        assert!(rig.device(NAME).get("imported").is_some());
        assert!(!rig.setups.answer(true), "no question is open");
        rig.w.finish();
    });
}
