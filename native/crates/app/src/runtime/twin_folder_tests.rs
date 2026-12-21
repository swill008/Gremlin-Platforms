// SPDX-License-Identifier: GPL-3.0-only

//! A stick whose own folder is "<name> (N)" because another device's folder has the plain
//! name is named "<name> (N)" too, stored by its id like any twin (02 S13, S15, S16, 03 S5,
//! S132). Real folders in a temporary modules folder, a fake driver; nothing reaches a driver.

#![allow(clippy::unwrap_used, reason = "test code")]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::modules::{numbered_folder_name, read_folders};
use gremlin_core::notices::{Delivery, MainThread, Notice, NoticeHub, Origin, Topic};
use gremlin_core::sync::lock;
use log::Level;

use super::devices::{
    DeviceDriver, DeviceEnv, DeviceInfo, DeviceList, HotPlug, HotPlugSink, VJoySetup,
};

const LOW: &str = "7E570001-0001-7E57-7E57-000000000001";
const HIGH: &str = "7E570002-0002-7E57-7E57-000000000002";

struct Rig {
    modules: PathBuf,
    plugged: Mutex<Vec<DeviceInfo>>,
    twins: Mutex<BTreeMap<String, String>>,
}

impl Rig {
    fn new(tag: &str) -> Arc<Rig> {
        let modules =
            std::env::temp_dir().join(format!("gremlin-twin-folders-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&modules);
        std::fs::create_dir_all(&modules).unwrap();
        Arc::new(Rig {
            modules,
            plugged: Mutex::default(),
            twins: Mutex::default(),
        })
    }

    /// A device folder with its id and a module file naming the device.
    fn folder(&self, folder: &str, id: &str, device: &str) {
        let dir = self.modules.join(folder);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("device.json"),
            serde_json::json!({"format": 1, "id": id, "name": device}).to_string(),
        )
        .unwrap();
        std::fs::write(
            dir.join("module.json"),
            serde_json::json!({"kind": "control.hardware", "device": device}).to_string(),
        )
        .unwrap();
    }

    fn plug(&self, guid: &str, name: &str) {
        lock(&self.plugged).push(DeviceInfo {
            guid: guid.to_owned(),
            name: name.to_owned(),
            vendor_id: 0x7E57,
            product_id: 1,
            axes: vec![1, 2],
            axis_lookup: DeviceInfo::lookup_of_listed(&[1, 2]),
            button_count: 4,
            hat_count: 0,
            vjoy_id: -1,
        });
    }

    fn list(self: &Arc<Self>) -> Arc<DeviceList> {
        DeviceList::new(
            Arc::clone(self) as Arc<dyn DeviceDriver>,
            Arc::clone(self) as Arc<dyn VJoySetup>,
            Arc::clone(self) as Arc<dyn DeviceEnv>,
            Arc::new(Quiet),
            Arc::new(Here),
        )
    }

    fn names(list: &DeviceList) -> BTreeMap<String, String> {
        list.joystick_devices()
            .into_iter()
            .map(|d| (d.guid, d.name))
            .collect()
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.modules);
    }
}

impl DeviceDriver for Rig {
    fn devices(&self) -> Vec<DeviceInfo> {
        lock(&self.plugged).clone()
    }
}

impl VJoySetup for Rig {
    fn ids(&self) -> Vec<u32> {
        Vec::new()
    }
    fn layout(&self, _vjoy_id: u32) -> (u32, u32, u32) {
        (8, 8, 4)
    }
    fn hats_continuous(&self, _vjoy_id: u32) -> bool {
        true
    }
    fn reset_vjoy(&self) {}
}

impl DeviceEnv for Rig {
    fn is_own_pad(&self, _device: &DeviceInfo) -> bool {
        false
    }
    fn saved_twins(&self) -> BTreeMap<String, String> {
        lock(&self.twins).clone()
    }
    fn save_twins(&self, twins: &BTreeMap<String, String>) {
        *lock(&self.twins) = twins.clone();
    }
    fn file_bound_guid(&self, _name: &str) -> String {
        String::new()
    }
    fn numbered_name(&self, name: &str, guid: &str) -> Option<String> {
        numbered_folder_name(&read_folders(&self.modules), guid, name)
    }
    fn has_module_file(&self, _name: &str, _guid: &str) -> bool {
        true
    }
    fn profile_names(&self) -> BTreeMap<String, String> {
        BTreeMap::new()
    }
    fn forget_aliases(&self, _device_gone: &dyn Fn(&str) -> bool) {}
    fn forget_hidhide(&self, _label_gone: &dyn Fn(&str) -> bool) {}
    fn follow_layouts(&self, _devices: &[DeviceInfo]) {}
    fn sync_dir_name(&self, _name: &str, _guid: &str) {}
    fn trace_event(&self, _text: &str) {}
    fn log(&self, _level: Level, _text: &str) {}
}

struct Here;

impl MainThread for Here {
    fn is_main(&self) -> bool {
        true
    }
    fn post(&self, job: Box<dyn FnOnce() + Send>) {
        job();
    }
}

struct Quiet;

impl NoticeHub for Quiet {
    fn subscribe(
        &self,
        _topic: Topic,
        _delivery: Delivery,
        _handler: gremlin_core::notices::Handler,
    ) -> gremlin_core::notices::SubscriptionId {
        gremlin_core::notices::SubscriptionId(0)
    }
    fn unsubscribe(&self, _id: gremlin_core::notices::SubscriptionId) {}
    fn send(&self, _notice: Notice, _origin: Origin) {}
}

#[derive(Default)]
struct Told(AtomicUsize);

impl HotPlugSink for Told {
    fn let_go(&self, _guid: &str) {}
    fn reconnected(&self, _guid: &str) {}
    fn devices_read(&self) {}
    fn changed_by(&self, _what: &str) {}
    fn device_change(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

/// Fails on the old code: a stick plugged in alone, whose folder is "Pilot (2)" because
/// another stick's folder is "Pilot", kept the plain name "Pilot" (so Home showed one card).
/// The number stays while it is alone (02 S15) and is stored by its id.
#[test]
fn a_stick_alone_with_a_numbered_folder_takes_its_number() {
    let rig = Rig::new("alone");
    rig.folder("Pilot", LOW, "Pilot");
    rig.folder("Pilot (2)", HIGH, "Pilot (2)");
    rig.plug(HIGH, "Pilot");
    let list = rig.list();
    list.initialize().unwrap();
    assert_eq!(Rig::names(&list)[HIGH], "Pilot (2)");
    assert_eq!(lock(&rig.twins)[HIGH], "Pilot (2)");
    // A later scan keeps it (the stored twin name counts while its base is the driver's).
    list.initialize().unwrap();
    assert_eq!(Rig::names(&list)[HIGH], "Pilot (2)");
}

/// Fails on the old code: with both plugged in, the number went to the stick with the higher
/// id, whatever the folders said, so the lower stick, whose folder is "Pilot (2)", was named
/// "Pilot" and the two names disagreed with the folders.
#[test]
fn both_plugged_in_the_number_agrees_with_the_folder() {
    let rig = Rig::new("both");
    rig.folder("Pilot (2)", LOW, "Pilot (2)");
    rig.folder("Pilot", HIGH, "Pilot");
    rig.plug(LOW, "Pilot");
    rig.plug(HIGH, "Pilot");
    let list = rig.list();
    list.initialize().unwrap();
    let names = Rig::names(&list);
    assert_eq!(names[LOW], "Pilot (2)");
    assert_eq!(names[HIGH], "Pilot");
    assert_eq!(lock(&rig.twins).len(), 1, "no other number is given");
}

/// Guard (passes on the old code too): a driver whose own name ends in "(2)" is not numbered
/// again, and a stick that came back with a new Windows id and takes its old folder keeps
/// its one card and its plain name (03 S109).
#[test]
fn a_driver_name_with_a_number_and_a_stick_with_a_new_id_stay_as_they_are() {
    let rig = Rig::new("guards");
    rig.folder("Gadget", LOW, "Gadget");
    rig.folder("Gadget (2)", HIGH, "Gadget (2)");
    rig.folder("Throttle", "7E570003000300037E57000000000003", "Throttle");
    rig.plug(HIGH, "Gadget (2)");
    // Its id changed: no folder holds it, the folder of its name is the old stick's.
    rig.plug("7E570004-0004-7E57-7E57-000000000004", "Throttle");
    let list = rig.list();
    list.initialize().unwrap();
    let names = Rig::names(&list);
    assert_eq!(names[HIGH], "Gadget (2)");
    assert_eq!(names["7E570004-0004-7E57-7E57-000000000004"], "Throttle");
    assert!(lock(&rig.twins).is_empty());
}

/// Fails on the old code: `note_folder_made` did not exist. A folder "Pilot (2)" made for a
/// stick (Import as a new device, Save Module of another model) gives the stick, plugged in
/// or not, its number at once and tells the listeners once; Restore Import takes it away
/// with the folder.
#[test]
fn a_folder_made_and_removed_names_and_unnames_the_stick_at_once() {
    let rig = Rig::new("made");
    rig.folder("Pilot", LOW, "Pilot");
    rig.plug(HIGH, "Pilot");
    let list = rig.list();
    list.initialize().unwrap();
    assert_eq!(Rig::names(&list)[HIGH], "Pilot");

    let sink = Arc::new(Told::default());
    let hot = HotPlug::with_delay(
        Arc::clone(&list),
        Arc::clone(&sink) as Arc<dyn HotPlugSink>,
        Duration::from_secs(60),
    );
    rig.folder("Pilot (2)", HIGH, "Pilot");
    hot.folder_made("Pilot", HIGH);
    assert_eq!(Rig::names(&list)[HIGH], "Pilot (2)");
    assert_eq!(lock(&rig.twins)[HIGH], "Pilot (2)");
    assert_eq!(sink.0.load(Ordering::SeqCst), 1);
    // A second call changes nothing and tells nothing.
    hot.folder_made("Pilot", HIGH);
    assert_eq!(sink.0.load(Ordering::SeqCst), 1);

    std::fs::remove_dir_all(rig.modules.join("Pilot (2)")).unwrap();
    hot.folder_gone(HIGH);
    assert_eq!(Rig::names(&list)[HIGH], "Pilot");
    assert!(lock(&rig.twins).is_empty());
    assert_eq!(sink.0.load(Ordering::SeqCst), 2);
    hot.terminate();
}

/// Fails on the old code: an imported stick that is not plugged in had no stored name, so its
/// labels were the plain name until it was plugged in; now its twin name is stored at once,
/// under its id in the form the scan keys it by.
#[test]
fn an_unplugged_stick_gets_its_stored_name_when_its_folder_is_made() {
    let rig = Rig::new("unplugged");
    rig.folder("Pilot", LOW, "Pilot");
    rig.folder("Pilot (2)", HIGH, "Pilot (2)");
    let list = rig.list();
    list.initialize().unwrap();
    assert!(list.note_folder_made("Pilot", &format!("{{{HIGH}}}")));
    assert_eq!(lock(&rig.twins)[HIGH], "Pilot (2)");
}

/// Two sticks plugged in together were named apart before the import: undoing the import takes
/// the folder away, not the name.
#[test]
fn an_undone_import_leaves_two_plugged_sticks_named_apart() {
    let rig = Rig::new("undone-plugged");
    rig.plug(LOW, "Pilot");
    rig.plug(HIGH, "Pilot");
    let list = rig.list();
    list.initialize().unwrap();
    assert_eq!(Rig::names(&list)[HIGH], "Pilot (2)");
    assert!(!list.note_folder_gone(HIGH));
    assert_eq!(Rig::names(&list)[HIGH], "Pilot (2)");
    assert_eq!(lock(&rig.twins)[HIGH], "Pilot (2)");
}

/// 03 S153: an imported setup moved to the stick: the name stored for its old id is the
/// stick's, plugged in as it is, and the listeners are told. With none stored, the number the
/// stick had only because the setup's folder was there goes. New: `id_moved` did not exist.
#[test]
fn a_setup_moved_to_a_stick_brings_its_name() {
    for (stored, want) in [
        (vec![(LOW, "Pilot (2)")], "Pilot (2)"),
        (Vec::new(), "Pilot"),
    ] {
        let rig = Rig::new(&format!("moved-{}", stored.len()));
        for (id, name) in &stored {
            lock(&rig.twins).insert((*id).to_owned(), (*name).to_owned());
        }
        rig.folder("Pilot", LOW, "Pilot");
        rig.folder("Pilot (3)", HIGH, "Pilot (3)");
        rig.plug(HIGH, "Pilot");
        let list = rig.list();
        list.initialize().unwrap();
        assert_eq!(Rig::names(&list)[HIGH], "Pilot (3)");
        let sink = Arc::new(Told::default());
        let hot = HotPlug::with_delay(
            Arc::clone(&list),
            Arc::clone(&sink) as Arc<dyn HotPlugSink>,
            Duration::from_secs(60),
        );
        hot.id_moved(&LOW.replace('-', ""), HIGH);
        assert_eq!(Rig::names(&list)[HIGH], want);
        let twins = lock(&rig.twins).clone();
        assert!(!twins.contains_key(LOW));
        assert_eq!(
            twins.get(HIGH).map(String::as_str),
            stored.first().map(|s| s.1)
        );
        assert_eq!(sink.0.load(Ordering::SeqCst), 1);
        hot.terminate();
    }
}

/// 03 S151: one owner answers which controls a device has. Unplugged it is what the device's
/// own folder keeps (found by its id in any spelling, also without a name, and never a twin's);
/// plugged in it is the live list; a device with no module here has none.
#[test]
fn a_devices_controls_come_from_the_stick_or_from_its_own_folder() {
    let rig = Rig::new("controls");
    rig.folder("Pilot", LOW, "Pilot");
    rig.folder("Pilot (2)", HIGH, "Pilot (2)");
    std::fs::write(
        rig.modules.join("Pilot (2)").join("device.json"),
        serde_json::json!({"format": 1, "id": HIGH, "name": "Pilot (2)", "controls":
            {"buttons": 3, "axes": 2, "hats": 1, "axisIds": [1, 7]}})
        .to_string(),
    )
    .unwrap();
    let list = rig.list();
    list.initialize().unwrap();
    let owner = crate::known_controls::DeviceControls::new(
        Arc::clone(&list),
        rig.modules.clone(),
        Arc::new(gremlin_core::modules::DeviceContext::default),
    );
    let stored = gremlin_core::modules::KnownControls::full(vec![1, 7], 3, 1);
    let braces = format!("{{{}}}", HIGH.to_lowercase());
    assert_eq!(owner.of(HIGH, ""), Some(stored.clone()));
    assert_eq!(owner.of(&braces, "Pilot (2)"), Some(stored));
    let low = owner.of(LOW, "Pilot").unwrap();
    assert!(low.is_empty() && !low.complete);
    assert_eq!(
        owner.of("CCCCCCCC-0000-4000-8000-000000000003", "Other"),
        None
    );
    assert_eq!(owner.of("", "Pilot"), None);
    rig.plug(HIGH, "Pilot");
    list.initialize().unwrap();
    assert_eq!(
        owner.of(HIGH, ""),
        Some(gremlin_core::modules::KnownControls::full(vec![1, 2], 4, 0))
    );
}

/// 02 TW-TWIN-NAME: the list keeps each stick's own driver name beside its numbered shown
/// name (the Input Tester's Windows name). Fails on the old code: there was no
/// `driver_name`, the driver's name was lost when the twin was numbered.
#[test]
fn a_twin_keeps_its_drivers_own_name() {
    let rig = Rig::new("driver-name");
    rig.folder("Pilot (2)", LOW, "Pilot (2)");
    rig.folder("Pilot", HIGH, "Pilot");
    rig.plug(LOW, "Pilot");
    rig.plug(HIGH, "Pilot");
    let list = rig.list();
    list.initialize().unwrap();
    assert_eq!(Rig::names(&list)[LOW], "Pilot (2)");
    assert_eq!(list.driver_name(LOW).as_deref(), Some("Pilot"));
    assert_eq!(
        list.driver_name(&LOW.to_lowercase()).as_deref(),
        Some("Pilot")
    );
    assert_eq!(list.driver_name(HIGH).as_deref(), Some("Pilot"));
    assert_eq!(
        list.driver_name("7E570009-0009-7E57-7E57-000000000009"),
        None
    );
}
