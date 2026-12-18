// SPDX-License-Identifier: GPL-3.0-only

//! Export / Import Device over the program's real owners (the notice hub, OSC's and the
//! Logical Device's rows, the held layouts, the open profile): import as new, onto what is
//! here, and Restore Import. The world is made on a thread of its own, which is its main
//! thread, so everything that hears a notice there hears it at once, as in the program; a
//! hang fails its test after 20 s and does not hold up the others.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Mutex};
use std::time::Duration;

use gremlin_core::device_pack::{item_ids, read_zip};
use gremlin_core::device_zip::WireEnv;
use gremlin_core::event::{InputType, UUID_LOGICAL_DEVICE};
use gremlin_core::held_layouts::HeldLayouts;
use gremlin_core::modules::UUID_OSC;
use gremlin_core::notices::{Delivery, Topic};
use gremlin_core::owners::{ModuleStoreOwner, OscFilesOwner};
use gremlin_core::profile_model::InputKey;
use gremlin_ui::backends::device_pack::RustPackBackend;
use gremlin_ui::device_pack_window::{Assembled, PackBackend};
use serde_json::json;

use super::*;
use crate::layout_pages::AppLayoutFiles;
use crate::library_wiring::ProgramLibrary;
use crate::program_screens::tests::{world, World};

const LIMIT: Duration = Duration::from_secs(20);
const ACTION: &str = "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb";

/// Runs `test` on its own thread; one that hangs or fails is this test's failure.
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

struct Rig {
    w: World,
    library: ProgramLibrary,
    backend: Arc<RustPackBackend>,
}

impl Rig {
    fn new(tag: &str) -> Rig {
        let w = world(tag);
        let library = w.install();
        let backend = RustPackBackend::new(Arc::clone(&library.pack_owners) as Arc<dyn PackOwners>);
        Rig {
            w,
            library,
            backend,
        }
    }

    fn profile(&self) -> &Arc<ProfileHost> {
        self.library.host.profile()
    }

    fn modules(&self) -> PathBuf {
        self.w.runtime.engine().unwrap().modules_dir()
    }

    /// The device's `.gmap`, made by the program itself.
    fn export(&self, name: &str, guid: &str) -> String {
        let dest = self
            .w
            .dir
            .join(format!("{name}.gmap"))
            .display()
            .to_string();
        let planned = self
            .backend
            .plan_pack(name, None, &Map::new(), guid)
            .unwrap();
        let Assembled::Built(plan) = planned else {
            panic!("the export was refused: {planned:?}");
        };
        let written = self.backend.write_pack(plan, &dest).unwrap();
        assert_eq!(written["ok"], json!(true), "{written}");
        dest
    }

    /// How often a subscriber of `topics` read the open profile, as an open page does.
    fn page_on(&self, topics: &[Topic]) -> Arc<AtomicUsize> {
        let reads = Arc::new(AtomicUsize::new(0));
        for topic in topics {
            let (profile, reads) = (Arc::downgrade(self.profile()), Arc::clone(&reads));
            self.w.notices.subscribe(
                *topic,
                Delivery::Auto,
                Arc::new(move |_| {
                    if let Some(profile) = profile.upgrade() {
                        profile.with_open(|model| model.mode_names());
                        reads.fetch_add(1, Ordering::SeqCst);
                    }
                }),
            );
        }
        reads
    }

    fn load(&self, name: &str, text: &str) {
        let path = self.w.dir.join(name);
        std::fs::write(&path, text).unwrap();
        self.profile().load(&path).unwrap();
    }

    /// The bound input `number` (a button of `guid`) is in the open profile.
    fn has_button(&self, guid: &str, number: i64) -> bool {
        let key = InputKey::new(guid, InputType::JoystickButton, number, "Default");
        self.profile()
            .with_open(|model| model.input(&key).is_some_and(|i| !i.bindings.is_empty()))
    }
}

fn ok(result: &Value) {
    assert_eq!(result["ok"], json!(true), "{result}");
}

/// Everything the file's module holds (`wires`: its modes instead).
fn selection(path: &str, wires: bool) -> Map<String, Value> {
    let ids = item_ids(&read_zip(&std::fs::read(path).unwrap()).unwrap()).unwrap();
    let items: Vec<String> = if wires {
        ids.modes.iter().map(|m| format!("wire:{m}")).collect()
    } else {
        ids.input
    };
    assert!(!items.is_empty(), "the file holds something to import");
    json!({"items": items, "outputs": {}, "createLogical": false})
        .as_object()
        .cloned()
        .unwrap()
}

/// A profile whose button `number` of `guid` sends an OSC message; with no button it has none.
fn profile_xml(guid: &str, button: Option<(i64, &str)>) -> String {
    let root = "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa";
    let (input, library) = button.map_or_else(Default::default, |(number, extra)| {
        (
            format!(
                "<input><device-id>{guid}</device-id><input-type>button</input-type><mode>Default</mode><input-id>{number}</input-id>{extra}<action-configuration><root-action>{root}</root-action><behavior>button</behavior></action-configuration></input>"
            ),
            format!(
                r#"<action id="{root}" type="root"><actions><action-id>{ACTION}</action-id></actions><property type="string"><name>action-label</name><value>Root</value></property><property type="activation-mode"><name>activation-mode</name><value>disallowed</value></property></action><action id="{ACTION}" type="send-osc"><property type="string"><name>target</name><value>{}</value></property><property type="string"><name>target-name</name><value>Default</value></property><property type="string"><name>address</name><value>/x</value></property><property type="string"><name>action-label</name><value>Send OSC</value></property><property type="activation-mode"><name>activation-mode</name><value>press</value></property></action>"#,
                gremlin_core::osc_files::default_target()["id"].as_str().unwrap()
            ),
        )
    });
    format!(
        r#"<?xml version="1.0" ?><profile version="14"><inputs>{input}</inputs><settings><startup-mode>Default</startup-mode><macro-default-delay>0.05</macro-default-delay></settings><library>{library}</library><modes><mode>Default</mode></modes><devices/></profile>"#
    )
}

/// OSC's file, as new, onto OSC and back. Fails on the old code: OSC told its reload inside the
/// import's lend and the open profile's own subscriber (`follow_osc`) waited for this thread's
/// lock for good. The last line needs a deleted module file to be told like a replaced one
/// (core `module_store`): on the old code the inputs stayed in the program.
#[test]
fn osc_is_imported_and_restored_without_a_hang() {
    within(|| {
        let rig = Rig::new("x4-osc");
        let osc = Arc::clone(&rig.library.owners.osc);
        let add = |address: &str| {
            osc.with_rows(|rows| {
                rows.create(InputType::JoystickButton, address, None, None, &Map::new())
            })
            .unwrap();
            osc.save("test").unwrap();
        };
        add("/fire");
        let pack = rig.export("OSC", UUID_OSC);
        add("/later");
        let chosen = selection(&pack, false);
        let reads = rig.page_on(&[Topic::OscDeviceReloaded]);

        ok(&rig
            .backend
            .apply_zip(&pack, "OSC", &chosen, UUID_OSC)
            .unwrap());
        assert_eq!(osc.len(), 1);
        assert!(reads.load(Ordering::SeqCst) > 0, "the page was told");
        ok(&rig.backend.undo_import(false).unwrap());
        assert_eq!(osc.len(), 2);

        std::fs::remove_dir_all(rig.modules().join("OSC")).unwrap();
        osc.load_file().unwrap();
        assert!(osc.is_empty());
        ok(&rig.backend.import_as_new(&pack, "", &chosen).unwrap());
        assert_eq!(osc.len(), 1);
        ok(&rig.backend.undo_import(false).unwrap());
        assert!(osc.is_empty(), "the rows follow the deleted file");
        rig.w.finish();
    });
}

/// The Logical Device's file, the same way, with a page open that reads the profile when the
/// Logical Device changes (the Logical Device page, an OSC page with such a feedback row).
/// Fails on the old code: the page's read waited for this thread's own lock for good. The last
/// line as in the OSC test.
#[test]
fn the_logical_device_is_imported_and_restored_without_a_hang() {
    within(|| {
        let rig = Rig::new("x4-logical");
        let logical = Arc::clone(&rig.library.owners.logical);
        let add = |label: &str| {
            logical
                .edit(|rows| rows.create(InputType::JoystickButton, None, None, label, "", None))
                .unwrap();
            logical.save("test").unwrap();
        };
        add("Fire");
        let pack = rig.export("Logical Device", UUID_LOGICAL_DEVICE);
        add("Later");
        let chosen = selection(&pack, false);
        let reads = rig.page_on(&[Topic::LogicalDeviceReloaded, Topic::LogicalDeviceModified]);

        ok(&rig
            .backend
            .apply_zip(&pack, "Logical Device", &chosen, UUID_LOGICAL_DEVICE)
            .unwrap());
        assert_eq!(logical.controls().len(), 1);
        assert!(reads.load(Ordering::SeqCst) > 0, "the page was told");
        ok(&rig.backend.undo_import(false).unwrap());
        assert_eq!(logical.controls().len(), 2);

        std::fs::remove_dir_all(rig.modules().join("Logical Device")).unwrap();
        logical.load_file().unwrap();
        assert!(logical.controls().is_empty());
        ok(&rig.backend.import_as_new(&pack, "", &chosen).unwrap());
        assert_eq!(logical.controls().len(), 1);
        ok(&rig.backend.undo_import(false).unwrap());
        assert!(
            logical.controls().is_empty(),
            "the rows follow the deleted file"
        );
        rig.w.finish();
    });
}

/// A stick whose page has an unsaved row change the file overwrites: the change is dropped and
/// the page told, by the import and by Restore Import. Fails on the old code: the held layouts
/// told the page inside the lend, and its read waited for this thread's own lock for good.
#[test]
fn a_stick_with_an_unsaved_layout_is_imported_and_restored_without_a_hang() {
    within(|| {
        let rig = Rig::new("x4-held");
        let (name, guid) = rig.library.store.live_names().remove(0);
        let host = Arc::clone(rig.w.runtime.store_host().unwrap());
        let file = PackStore::ensure_device_dir(&*rig.library.store, &name, &guid)
            .unwrap()
            .join("module.json");
        let write = |buttons: &[i64]| {
            let doc = json!({
                "kind": "control.hardware", "device": name, "direction": "source",
                "claim": {"buttons": buttons, "axes": [], "hats": []},
            });
            PackStore::replace(
                &*rig.library.store,
                &file,
                doc.to_string().as_bytes(),
                "test",
                true,
            )
            .unwrap();
        };
        write(&[1, 2]);
        let pack = rig.export(&name, &guid);
        write(&[1]);

        let held = Arc::new(HeldLayouts::new(
            Arc::new(AppLayoutFiles::new(Arc::clone(&host), rig.modules())),
            host as Arc<dyn ModuleStoreOwner>,
            Arc::clone(&rig.w.notices),
        ));
        assert!(rig.w.runtime.held().set(Arc::clone(&held)));
        let told: Arc<Mutex<Vec<String>>> = Arc::default();
        let (profile, log) = (Arc::downgrade(rig.profile()), Arc::clone(&told));
        held.add_listener(Arc::new(move |what, _| {
            if let Some(profile) = profile.upgrade() {
                profile.with_open(|model| model.mode_names());
                log.lock().unwrap().push(what.to_owned());
            }
        }));
        let change = json!({"groups": ["Mine"], "order": [], "group_of": {}});

        held.set_pending_layout(&guid, Some(&change), &[], &name);
        ok(&rig
            .backend
            .apply_zip(&pack, &name, &selection(&pack, false), &guid)
            .unwrap());
        assert!(!held.has_pending());
        assert_eq!(*told.lock().unwrap(), ["changed", "replaced"]);

        held.set_pending_layout(&guid, Some(&change), &[], &name);
        ok(&rig.backend.undo_import(false).unwrap());
        assert!(!held.has_pending());
        assert_eq!(
            *told.lock().unwrap(),
            ["changed", "replaced", "changed", "replaced"]
        );
        rig.w.finish();
    });
}

/// Save As between an import and its Restore Import: it is the same profile, so its wires go;
/// another profile that was never saved either is not. Fails on the old code: the profile was
/// told by its file's path, so Save As made it another one, and two unsaved ones were the same.
#[test]
fn restore_import_knows_the_profile_after_save_as_and_no_other() {
    within(|| {
        let rig = Rig::new("x4-save-as");
        let (name, guid) = rig.library.store.live_names().remove(0);
        let file = PackStore::ensure_device_dir(&*rig.library.store, &name, &guid)
            .unwrap()
            .join("module.json");
        let doc = json!({"kind": "control.hardware", "device": name, "direction": "source"});
        std::fs::write(&file, doc.to_string()).unwrap();
        rig.load("wired.xml", &profile_xml(&guid, Some((2, ""))));
        assert!(rig.has_button(&guid, 2));
        let pack = rig.export(&name, &guid);
        let wires = selection(&pack, true);

        rig.load("empty.xml", &profile_xml(&guid, None));
        ok(&rig.backend.apply_zip(&pack, &name, &wires, &guid).unwrap());
        assert!(rig.has_button(&guid, 2), "the wires came in");
        rig.profile()
            .save(&rig.w.dir.join("other name.xml"))
            .unwrap();
        ok(&rig.backend.undo_import(false).unwrap());
        assert!(!rig.has_button(&guid, 2), "the wires went again");

        rig.profile().open_new();
        ok(&rig.backend.apply_zip(&pack, &name, &wires, &guid).unwrap());
        rig.profile().open_new();
        let undone = rig.backend.undo_import(false).unwrap();
        let report = undone["report"].as_str().unwrap_or_default();
        assert!(
            report.contains("A different profile is open now"),
            "{undone}"
        );
        rig.w.finish();
    });
}

/// OSC inputs an import makes for its wires are told at once, so OSC listens for them without
/// a Run; Restore Import tells they went. Fails on the old code: an import told nothing of OSC.
#[test]
fn osc_inputs_an_import_makes_are_heard_at_once() {
    within(|| {
        let rig = Rig::new("x4-osc-wires");
        let osc = Arc::clone(&rig.library.owners.osc);
        let row = osc
            .with_rows(|rows| {
                rows.create(InputType::JoystickButton, "/fire", None, None, &Map::new())
            })
            .unwrap();
        let uid = row.uid_text().unwrap().to_owned();
        osc.save("test").unwrap();
        let extra = format!("<osc-uid>{uid}</osc-uid>");
        rig.load(
            "osc.xml",
            &profile_xml(UUID_OSC, Some((row.input_id, &extra))),
        );
        let pack = rig.export("OSC", UUID_OSC);
        osc.delete(&uid).unwrap();
        osc.save("test").unwrap();
        rig.load("empty.xml", &profile_xml(UUID_OSC, None));
        let told = rig.page_on(&[Topic::OscDeviceModified]);

        let wires = selection(&pack, true);
        ok(&rig
            .backend
            .apply_zip(&pack, "OSC", &wires, UUID_OSC)
            .unwrap());
        assert!(osc.by_uid(&uid).is_some(), "the import made the input");
        let after_import = told.load(Ordering::SeqCst);
        assert!(after_import > 0, "OSC was told of its new input");
        ok(&rig.backend.undo_import(false).unwrap());
        assert!(osc.by_uid(&uid).is_none());
        assert!(told.load(Ordering::SeqCst) > after_import);
        rig.w.finish();
    });
}

/// A Send OSC target a file brings is added to OSC's file and taken out again; an export reads
/// it whole. New: the old code had no such question, so a target was never made.
#[test]
fn osc_targets_are_added_and_removed() {
    within(|| {
        let rig = Rig::new("x4-targets");
        let store = &*rig.library.store;
        let ids = || -> Vec<String> {
            PackWorld::osc_targets(store)
                .iter()
                .map(|t| t["id"].as_str().unwrap().to_owned())
                .collect()
        };
        let before = ids();
        let desk = json!({"id": "0123abcd", "name": "Desk", "host": "10.0.0.9", "port": 9001});
        PackWorld::osc_target_add(store, desk.as_object().unwrap()).unwrap();
        assert_eq!(ids().last().map(String::as_str), Some("0123abcd"));
        let row = WireEnv::osc_target(store, "0123abcd").unwrap();
        assert_eq!((row.host.as_str(), row.port), ("10.0.0.9", 9001));
        // The targets that were here stay.
        let files = rig.w.runtime.osc_files().unwrap();
        assert_eq!(OscFilesOwner::read_targets(&**files).unwrap().len(), 2);
        PackWorld::osc_target_remove(store, "0123abcd");
        assert_eq!(ids(), before);
        rig.w.finish();
    });
}

/// A stick imported "As a new device" while another device's folder has its plain name gets
/// the folder "<name> (2)" and the name "<name> (2)" in its module file; Restore Import
/// removes the folder (02 S13, 03 S132). Fails on the old code: its module file said the
/// plain name, so both sticks were one card on Home.
#[test]
fn an_import_as_new_names_the_stick_after_its_numbered_folder() {
    within(|| {
        let rig = Rig::new("x4-numbered");
        let (name, guid) = rig.library.store.live_names().remove(0);
        let file = PackStore::ensure_device_dir(&*rig.library.store, &name, &guid)
            .unwrap()
            .join("module.json");
        let doc = json!({"kind": "control.hardware", "device": name, "direction": "source",
                         "claim": {"buttons": [1, 2]}});
        std::fs::write(&file, doc.to_string()).unwrap();
        let pack = rig.export(&name, &guid);
        let chosen = selection(&pack, false);
        // The folder of the plain name now belongs to another stick: this one has none.
        let plain = file.parent().unwrap().to_path_buf();
        std::fs::write(
            plain.join("device.json"),
            json!({"format": 1, "id": "7E570000000000007E57000000000009", "name": name})
                .to_string(),
        )
        .unwrap();
        ok(&rig.backend.import_as_new(&pack, "", &chosen).unwrap());
        let numbered = rig.modules().join(format!("{name} (2)"));
        let held: Value =
            serde_json::from_str(&std::fs::read_to_string(numbered.join("module.json")).unwrap())
                .unwrap();
        assert_eq!(held["device"], json!(format!("{name} (2)")));
        ok(&rig.backend.undo_import(false).unwrap());
        assert!(!numbered.is_dir(), "Restore Import removed the folder");
        assert!(plain.is_dir());
        rig.w.finish();
    });
}
