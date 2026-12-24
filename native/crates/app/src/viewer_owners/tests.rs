// SPDX-License-Identifier: GPL-3.0-only

//! The Viewer's owners over the app's: the device list over fake drivers, a real module
//! store on a temporary modules folder, the output module over the fake vJoy driver, and the
//! open profile owner holding the e2e fixture profile (Left stick's axes and buttons map to
//! vJoy 1 and 2). The rules of the lists are tested in `gremlin_core::module_pairing`
//! (golden); here the adapters answer them from the real owners.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::collections::BTreeSet;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use gremlin_core::clock::{Clock, SystemClock, VirtualClock};
use gremlin_core::event::{HatDirection, InputType};
use gremlin_core::health::Facts;
use gremlin_core::module_pairing::{
    cross_axis_rows, device_map_rows, device_rows, module_pair_rows, viewer_device_rows,
};
use gremlin_core::modules::{ConnectedDevice, ConnectedVJoy, OutputModule, UUID_OSC};
use gremlin_core::notices::hub::Hub;
use gremlin_core::notices::MainThread;
use gremlin_core::output::{VJoyWrite, VJoyWriter};
use gremlin_core::run_scope::RunScope;
use gremlin_core::store_host::{StoreEnv, StoreHost};
use gremlin_core::wiring::LogicalDevice;
use gremlin_drivers::fakes::{FakeVJoy, FakeXbox};
use gremlin_drivers::vjoy_output::VJoyOutput;
use gremlin_ui::input_viewer_window::{backend, Kind as ViewKind, ViewerBackend};

use super::*;
use crate::outputs::{VJoyOut, XboxOut};
use crate::profile_host::tests::{world, World};
use crate::runtime::devices::{DeviceDriver, DeviceEnv, VJoySetup};

const LEFT: &str = "97B77B40-07D8-11F0-8028-444553540000";
const VJOY: &str = "33333333-3333-3333-3333-333333333333";
const PROFILE: &[u8] = include_bytes!("../library_store/testdata/e2e_in.xml");
/// The name the open profile stored for Left stick (the one naming rule's stored step).
const STORED: &str = "Left stick (stored)";
/// A stick that is not plugged in: it has a module folder and a name in the profile.
const RIGHT: &str = "97B77B40-07D8-11F0-8028-444553540002";
const RIGHT_STORED: &str = "Right stick (stored)";

/// The fake joystick driver and the program's side of the device scan.
struct Drivers {
    devices: Vec<DeviceInfo>,
}

impl DeviceDriver for Drivers {
    fn devices(&self) -> Vec<DeviceInfo> {
        self.devices.clone()
    }
}

impl VJoySetup for Drivers {
    fn ids(&self) -> Vec<u32> {
        vec![1]
    }
    fn layout(&self, _vjoy_id: u32) -> (u32, u32, u32) {
        (8, 8, 4)
    }
    fn hats_continuous(&self, _vjoy_id: u32) -> bool {
        true
    }
    fn reset_vjoy(&self) {}
}

impl DeviceEnv for Drivers {
    fn is_own_pad(&self, _device: &DeviceInfo) -> bool {
        false
    }
    fn saved_twins(&self) -> BTreeMap<String, String> {
        BTreeMap::new()
    }
    fn save_twins(&self, _twins: &BTreeMap<String, String>) {}
    fn file_bound_guid(&self, _name: &str) -> String {
        String::new()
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
    fn log(&self, _level: log::Level, _text: &str) {}
}

/// A main thread that is always the caller.
struct HereMain;

impl MainThread for HereMain {
    fn is_main(&self) -> bool {
        true
    }
    fn post(&self, job: Box<dyn FnOnce() + Send>) {
        job();
    }
}

fn stick() -> DeviceInfo {
    DeviceInfo {
        guid: LEFT.to_owned(),
        name: "Left stick".to_owned(),
        vendor_id: 0x7E57,
        product_id: 1,
        axes: vec![1, 2, 3],
        axis_lookup: DeviceInfo::lookup_of_listed(&[1, 2, 3]),
        button_count: 5,
        hat_count: 1,
        vjoy_id: -1,
    }
}

fn vjoy_device() -> DeviceInfo {
    DeviceInfo {
        guid: VJOY.to_uppercase(),
        name: "vJoy Device".to_owned(),
        vendor_id: 0x1234,
        product_id: 0xBEAD,
        axes: (1..=8).collect(),
        axis_lookup: DeviceInfo::lookup_of_listed(&(1..=8).collect::<Vec<u32>>()),
        button_count: 8,
        hat_count: 4,
        vjoy_id: -1,
    }
}

/// The program's facts, quiet: Viewer lists read only the Logical Device and key names.
struct QuietFacts;

impl Facts for QuietFacts {
    fn plugged(&self, _guid: &str, _name: &str) -> bool {
        true
    }
    fn device_name(&self, _guid: &str, _held: &str) -> String {
        String::new()
    }
    fn vjoy_off(&self, _vjoy_id: u32) -> bool {
        false
    }
    fn vjoy_claim(&self, _vjoy_id: u32) -> gremlin_core::modules::Claim {
        gremlin_core::modules::Claim::default()
    }
    fn vjoy_driver_ids(&self, _vjoy_id: u32, _kind: gremlin_core::modules::Kind) -> BTreeSet<u32> {
        BTreeSet::new()
    }
    fn xbox_pad_count(&self) -> u32 {
        1
    }
    fn xbox_pad_label(&self, _pad: u32) -> String {
        String::new()
    }
    fn xbox_available(&self) -> bool {
        true
    }
    fn osc_target_ids(&self) -> Vec<String> {
        Vec::new()
    }
    fn osc_output_enabled(&self) -> bool {
        true
    }
    fn osc_input(&self, _uid: &str) -> Option<(InputType, i64)> {
        None
    }
    fn file_accessible(&self, _path: &str) -> bool {
        true
    }
    fn logical(&self) -> LogicalDevice {
        LogicalDevice::default()
    }
    fn key_name(&self, _scan_code: u32, _extended: bool) -> String {
        String::new()
    }
}

impl UsageFacts for QuietFacts {}

/// What the app has no owner for, in memory.
#[derive(Default)]
struct World2 {
    aliases: HashMap<String, String>,
    running: AtomicBool,
    /// The running mode `run_mode` answers ("" while nothing runs).
    mode: std::sync::Mutex<String>,
}

impl ViewerWorld for World2 {
    fn display_name(&self, key: &str, default: &str) -> String {
        self.aliases
            .get(key)
            .cloned()
            .unwrap_or_else(|| default.to_owned())
    }
    fn init_device_name(&self, uid: &str) -> Result<String> {
        Ok(format!("init {uid}"))
    }
    fn osc_uid(&self, _kind: &str, _number: i64) -> String {
        String::new()
    }
    fn axis_positions(&self, _uid: &str) -> Vec<(i64, f64)> {
        Vec::new()
    }
    fn input_name(&self, _guid: &str, kind: &str, id: i64) -> Option<String> {
        (kind == "axis" && id == 1).then(|| "Roll".to_owned())
    }
    fn gremlin_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }
    fn runtime_active(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }
    fn run_mode(&self) -> String {
        self.mode.lock().unwrap().clone()
    }
    fn assert_main(&self, what: &str) -> Option<String> {
        Some(format!("MainThreadError: {what}"))
    }
}

struct Rig {
    w: World,
    modules: PathBuf,
    owners: Arc<AppViewerOwners>,
    output: OutputModule,
    world: Arc<World2>,
}

struct Env {
    context: Devices,
}

impl StoreEnv for Env {
    fn notify_module_files(&self) {}
    fn devices(&self) -> DeviceContext {
        (self.context)()
    }
}

struct NoHistory;

impl gremlin_core::module_store::ModuleHistoryPort for NoHistory {
    fn is_module_file(&self, path: &Path) -> bool {
        path.file_name().is_some_and(|n| n == "module.json")
    }
    fn text_before(&self, path: &Path) -> Option<String> {
        std::fs::read_to_string(path).ok()
    }
    fn before_change(&self, _path: &Path) {}
    fn note_write(&self, _path: &Path, _text: &str, _old: Option<&str>) {}
    fn deleting(
        &self,
        _path: &Path,
        _moved_to: Option<&Path>,
        delete: &mut dyn FnMut() -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        delete()
    }
}

fn write(modules: &Path, folder: &str, id: Option<&str>, doc: Json) {
    let dir = modules.join(folder);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("module.json"), doc.to_string()).unwrap();
    if let Some(id) = id {
        std::fs::write(dir.join("device.json"), json!({"id": id}).to_string()).unwrap();
    }
}

fn rig(tag: &str) -> Rig {
    rig_with(tag, vec![stick(), vjoy_device()])
}

fn rig_with(tag: &str, devices: Vec<DeviceInfo>) -> Rig {
    let driver: Arc<dyn crate::runtime::drivers::VJoyDriver> = Arc::new(FakeVJoy::new(&[1]));
    let facts: FactsForBuild = Arc::new(|f: &mut dyn FnMut(&dyn UsageFacts)| f(&QuietFacts));
    rig_over(tag, devices, driver, facts)
}

/// The rig over this vJoy driver (under the output module and the owners) and these facts.
fn rig_over(
    tag: &str,
    devices: Vec<DeviceInfo>,
    driver: Arc<dyn crate::runtime::drivers::VJoyDriver>,
    facts: FactsForBuild,
) -> Rig {
    let w = world(tag, 0);
    let modules = w.dir.0.join("modules");
    write(
        &modules,
        "left_stick",
        Some(&LEFT.to_lowercase()),
        json!({"device": "Left stick", "boundGuidLocal": LEFT.to_lowercase(),
               "claim": {"axes": [1, 2, 3], "buttons": [1, 2, 3, 4, 5, 6], "hats": [1],
                          "friendly": {"axis:1": "Roll"}}}),
    );
    write(
        &modules,
        "right_stick",
        Some(&RIGHT.to_lowercase()),
        json!({"device": "Right stick", "boundGuidLocal": RIGHT.to_lowercase(),
               "claim": {"axes": [1], "buttons": [1, 2]}}),
    );
    write(
        &modules,
        "vJoy 1",
        None,
        json!({"device": "vJoy 1", "direction": "dest",
               "claim": {"axes": [1, 2, 3], "buttons": [1, 2, 3], "hats": [1]}}),
    );
    let drivers = Arc::new(Drivers { devices });
    let main: Arc<dyn MainThread> = Arc::new(HereMain);
    let list = DeviceList::new(
        drivers.clone(),
        drivers.clone(),
        drivers,
        Arc::new(Hub::new(Arc::clone(&main))),
        main,
    );
    list.initialize().unwrap();
    let context: Devices = Arc::new(|| DeviceContext {
        sticks: vec![ConnectedDevice {
            guid: LEFT.to_owned(),
            name: "Left stick".to_owned(),
        }],
        vjoys: vec![ConnectedVJoy {
            vjoy_id: 1,
            guid: VJOY.to_owned(),
            name: "vJoy Device".to_owned(),
        }],
        ..DeviceContext::default()
    });
    let store = Arc::new(StoreHost::new(
        modules.clone(),
        Arc::new(NoHistory),
        Arc::new(SystemClock),
        Arc::new(Env {
            context: Arc::clone(&context),
        }),
    ));
    let out = VJoyOut::new(driver);
    let clock: Arc<dyn Clock> = Arc::new(VirtualClock::starting_now());
    let output = OutputModule::new(
        Arc::new(out.clone()),
        Arc::new(XboxOut::new(Arc::new(FakeXbox::new()))),
        clock,
        &modules,
    );
    // The fixture with Left stick's name stored in it: the open profile's devices.
    let text = std::str::from_utf8(PROFILE).unwrap().replace(
        "<devices/>",
        &format!(
            "<devices><device><device-id>{}</device-id><device-name>{STORED}</device-name>\
             </device><device><device-id>{}</device-id><device-name>{RIGHT_STORED}</device-name>\
             </device></devices>",
            LEFT.to_lowercase(),
            RIGHT.to_lowercase()
        ),
    );
    assert!(text.contains(STORED), "the fixture has a devices section");
    let profile_path = w.dir.0.join("p.xml");
    std::fs::write(&profile_path, text).unwrap();
    w.host.load(&profile_path).unwrap();
    let world2 = Arc::new(World2::default());
    let owners = Arc::new(AppViewerOwners::new(
        list,
        modules.clone(),
        context,
        store,
        output.clone(),
        Arc::new(out),
        Arc::clone(&w.host),
        facts,
        world2.clone(),
    ));
    Rig {
        w,
        modules,
        owners,
        output,
        world: world2,
    }
}

#[test]
fn the_open_profiles_inputs_and_their_refs_reach_the_pairing_port() {
    let r = rig("viewer-owners-items");
    let rows = r.owners.items(&LEFT.to_lowercase()).unwrap();
    assert!(rows.len() > 6, "the fixture holds Left stick's inputs");
    assert_eq!(rows[0].input_type, Some(2), "axis 1 first");
    assert_eq!(rows[0].input_id, json!(1));
    // Any spelling of the id finds them; a name that is no id has none.
    assert_eq!(r.owners.items(&format!("{{{LEFT}}}")).unwrap(), rows);
    assert!(r.owners.items("Left stick").unwrap().is_empty());
    r.owners.items(&LEFT.to_lowercase()).unwrap();
    let refs = r.owners.item_refs(0).unwrap();
    let maps: Vec<_> = refs
        .iter()
        .filter(|x| x.role == "sends-output" && x.action_tag == "map-to-vjoy")
        .collect();
    assert_eq!(maps.len(), 1);
    assert_eq!(maps[0].target[0], json!("vjoy"));
    assert_eq!(maps[0].target[1], json!(1));
    assert!(
        refs.iter()
            .filter(|x| x.action_tag != "map-to-vjoy")
            .all(|x| x.target.is_empty()),
        "only a Map's target is read"
    );
    let error = r.owners.item_refs(9999).unwrap_err().to_string();
    assert_eq!(error, "out of range: no such item");
}

#[test]
fn the_three_lists_come_from_the_device_list_the_store_and_the_output_module() {
    let r = rig("viewer-owners-lists");
    let owners = &*r.owners;
    let sources = device_rows(owners).unwrap();
    let left = sources
        .iter()
        .find(|d| d.device_name == "Left stick")
        .expect("Left stick has wires to vJoy");
    assert_eq!(left.guid, LEFT);
    assert!(left.pair_label.starts_with("vJoy 1"));
    assert!(!left.dest_empty, "vJoy 1's module claims controls");
    let axes = module_pair_rows(owners, LEFT, "Left stick", 2).unwrap();
    assert!(!axes.is_empty());
    assert_eq!(axes[0].identifier, 1);
    assert_eq!(
        axes[0].label, "Roll",
        "the user's name for the claimed axis"
    );
    assert_eq!(axes[0].vjoy_id, 1);
    assert_eq!(axes[0].vjoy_guid, VJOY.to_uppercase());
    assert!(axes[0].dest_claimed);
    let editor = viewer_device_rows(owners).unwrap();
    // The list keeps the ids as lower-case text; the name is the one naming rule's (02
    // S151): this world knows Left stick only by the name the open profile stored.
    let row = editor
        .iter()
        .find(|d| d.guid == LEFT.to_lowercase())
        .expect("Left stick is listed");
    assert!(row.mapped);
    assert_eq!(row.pair_label, "vJoy Device 1, vJoy Device 2");
    assert_eq!(row.name, STORED);
    assert!(editor.iter().any(|d| d.name == "OSC" && !d.mapped));
    // The backend over it gives the window the same rows.
    let viewer = install_program(Arc::clone(&r.owners));
    assert!(backend().is_some());
    assert_eq!(viewer.device_rows().len(), sources.len());
    // The axis model's own axes are the pairing's (it also holds the hats and the buttons
    // that send to an axis, 03 S156, S157).
    assert_eq!(
        viewer
            .mapped_rows(LEFT, "Left stick", ViewKind::Axis)
            .iter()
            .filter(|r| r.in_type == 2)
            .count(),
        axes.len()
    );
    assert_eq!(viewer.watched_vjoy(LEFT), vec![(guid_key(VJOY), 1)]);
}

/// 03 S150: an unplugged stick whose folder is "Left stick (2)" is listed by that name, though
/// its module file has the plain one and Left stick is plugged in: the editor saves by the name
/// too, and the plain one is the connected stick's folder.
#[test]
fn an_unplugged_twin_is_listed_by_its_own_folders_name() {
    let r = rig("viewer-owners-twin");
    let id = "77777777-0000-11f0-8004-444553540000";
    std::fs::rename(r.modules.join("left_stick"), r.modules.join("Left stick")).unwrap();
    let folder = r.modules.join("Left stick (2)");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join(MODULE_FILE),
        r#"{"kind": "control.hardware", "device": "Left stick", "direction": "source", "claim": {"buttons": [1]}}"#,
    )
    .unwrap();
    std::fs::write(
        folder.join("device.json"),
        json!({"format": 1, "id": id, "name": "Left stick (2)"}).to_string(),
    )
    .unwrap();
    let rows = device_map_rows(&*r.owners).unwrap();
    let twin = rows.iter().find(|d| guid_key(&d.guid) == guid_key(id));
    let twin = twin.expect("the twin is listed");
    assert_eq!(twin.name, "Left stick (2)");
    assert!(!twin.connected);
    assert_eq!(
        r.owners.module_file(&twin.name, &twin.guid),
        folder.join(MODULE_FILE)
    );
}

/// 07 S5 (D-OFFLINE-EDIT): the Device Mapping Editor lists a device that is only a module
/// folder after the connected ones, ending in "(Not connected)", by the one naming rule; the
/// vJoy Viewer's list (03 S122) keeps only what is plugged in. Fails on the old code: the
/// list left the stick out.
#[test]
fn the_editors_list_ends_with_the_devices_that_are_not_plugged_in() {
    let r = rig("viewer-owners-unplugged");
    let owners = &*r.owners;
    let key = RIGHT.to_lowercase();
    let viewer = viewer_device_rows(owners).unwrap();
    assert!(
        viewer.iter().all(|d| d.connected && d.guid != key),
        "the vJoy Viewer's rule lists the plugged-in ones only"
    );
    let rows = device_map_rows(owners).unwrap();
    let at = rows.iter().position(|d| d.guid == key).expect("listed");
    assert_eq!(at, rows.len() - 1, "after every connected device");
    assert!(rows[..at].iter().all(|d| d.connected));
    assert!(!rows[at].connected);
    assert_eq!(rows[at].name, "Right stick", "the naming rule's name");
    // The window's rows: the label ends in the suffix, the name stays the device's own.
    let installed = install_program(Arc::clone(&r.owners));
    let shown = installed.viewer_device_rows();
    let row = shown.iter().find(|d| d.guid == key).unwrap();
    assert_eq!(row.label(), "Right stick (Not connected)");
    assert!(shown
        .iter()
        .filter(|d| d.connected)
        .all(|d| d.label() == d.name));
    // Plugged in, it is an ordinary row again (no second row, no suffix).
    let mut right = stick();
    right.guid = RIGHT.to_owned();
    right.name = "Right stick".to_owned();
    let both = rig_with("viewer-owners-plugged", vec![stick(), right, vjoy_device()]);
    let rows = device_map_rows(&*both.owners).unwrap();
    let mine: Vec<_> = rows
        .iter()
        .filter(|d| d.guid.eq_ignore_ascii_case(&key))
        .collect();
    assert_eq!(mine.len(), 1);
    assert!(mine[0].connected);
}

#[test]
fn the_output_modules_document_name_and_claim_are_the_module_files() {
    let r = rig("viewer-owners-output");
    let owners = &*r.owners;
    assert_eq!(owners.vjoy_module_name(1), "vJoy 1");
    assert_eq!(owners.vjoy_module_name(7), "");
    assert_eq!(owners.vjoy_module_name(-1), "");
    assert_eq!(
        owners.vjoy_claim(1),
        json!({"buttons": [1, 2, 3], "axes": [1, 2, 3], "hats": [1], "keys": [], "friendly": {}})
    );
    assert_eq!(owners.vjoy_claim(7), json!({}), "no module: Python's {{}}");
    let doc = owners.output_module(1).expect("a module drives vJoy 1");
    assert_eq!(doc.unwrap()["device"], "vJoy 1");
    assert!(owners.output_module(2).is_none());
    assert_eq!(owners.vjoy_guid(1), VJOY.to_uppercase());
    assert_eq!(owners.vjoy_guid(2), "");
    // The module store: a file by its device, an unknown device has none.
    assert!(owners.store_exists("Left stick", LEFT));
    assert!(!owners.store_exists("Nothing", ""));
    assert_eq!(
        owners.store_read("Left stick", LEFT).unwrap()["device"],
        "Left stick"
    );
    assert!(owners.store_read("Nothing", "").is_none());
    let _ = &r.modules;
}

#[test]
fn a_held_devices_claimed_controls_are_read_and_a_free_one_is_not_opened() {
    let r = rig("viewer-owners-state");
    let owners = &*r.owners;
    assert!(!owners.vjoy_held(1));
    assert!(
        owners.vjoy_state(1).is_empty(),
        "a read never opens a device"
    );
    assert!(owners.vjoy_hat_state(1).is_empty());
    assert_eq!(r.output.run_started(RunScope::new()), vec![1]);
    assert!(owners.vjoy_held(1));
    let mut writer = r.output.clone();
    assert!(writer.write_vjoy(1, VJoyWrite::Axis(1, 0.5)));
    assert!(writer.write_vjoy(1, VJoyWrite::Button(2, true)));
    assert!(writer.write_vjoy(1, VJoyWrite::Hat(1, HatDirection::NorthEast)));
    let state = owners.vjoy_state(1);
    let get = |kind: &str, id: i64| {
        state
            .iter()
            .find(|(k, i, _)| k == kind && *i == id)
            .map(|(_, _, v)| *v)
    };
    assert!((get("axis", 1).unwrap() - 0.5).abs() < 0.01);
    assert_eq!(get("button", 2), Some(1.0));
    assert_eq!(get("button", 1), Some(0.0));
    assert!(
        state.iter().all(|(k, _, _)| k != "hat"),
        "no hats without asking"
    );
    let hats = owners.vjoy_hat_state(1);
    let hat = hats.iter().find(|e| e.kind == "hat").unwrap();
    assert_eq!((hat.id, hat.hat, hat.present), (1, (1, 1), true));
    let order: Vec<&str> = hats.iter().map(|e| e.kind.as_str()).collect();
    assert_eq!(order.last(), Some(&"hat"), "axes, buttons, then hats");
}

#[test]
fn devices_are_plugged_in_by_their_id_and_report_their_shape() {
    let r = rig("viewer-owners-devices");
    let owners = &*r.owners;
    assert!(owners.plugged_in(LEFT, "Left stick"));
    assert!(owners.plugged_in(&LEFT.to_lowercase(), ""));
    assert!(
        !owners.plugged_in("12345678-1234-1234-1234-1234567890ab", "Left stick"),
        "never by its name"
    );
    assert!(!owners.plugged_in("", "Left stick"));
    assert!(
        owners.plugged_in(UUID_OSC, ""),
        "built-ins are always there"
    );
    assert!(owners.plugged_in("", "vJoy 3"));
    let shape = owners.device_shape(LEFT).unwrap();
    assert_eq!(
        (
            shape.axis_ids.clone(),
            shape.axis_count,
            shape.button_count,
            shape.hat_count
        ),
        (vec![1, 2, 3], 3, 5, 1)
    );
    assert!(owners
        .device_shape("12345678-1234-1234-1234-1234567890ab")
        .is_none());
    let live = owners
        .live_device(LEFT, "97B77B40-07D8-11F0-8028-444553540000")
        .unwrap();
    assert_eq!(live.uuid, "97b77b40-07d8-11f0-8028-444553540000");
    assert_eq!(live.lookup, vec![(1, 1), (2, 2), (3, 3), (0, 0)]);
    assert!(owners.live_device(LEFT, "not an id").is_none());
    assert_eq!(
        owners.vjoy_ids_by_guid(),
        vec![(guid_key(VJOY), 1)],
        "the vJoy device by its comparison id"
    );
}

#[test]
fn the_vjoy_number_is_found_by_the_driver_the_name_and_the_id() {
    let r = rig("viewer-owners-resolve");
    let owners = &*r.owners;
    assert_eq!(owners.resolve_vjoy("vJoy 1", ""), 1);
    assert_eq!(owners.resolve_vjoy("Pedals", VJOY), 1, "by its id");
    // The old program's order: a name with "vjoy" in it gives the name's number (none here) before
    // the id is tried.
    assert_eq!(owners.resolve_vjoy("vJoy Device", VJOY), 0);
    assert_eq!(owners.resolve_vjoy("Left stick", LEFT), 0);
    assert_eq!(
        owners.resolve_vjoy("vJoy 9", ""),
        9,
        "the name's number, listed or not"
    );
    assert_eq!(owners.resolve_vjoy("", ""), 0);
}

#[test]
fn input_devices_follow_the_profiles_vjoy_inputs() {
    let r = rig("viewer-owners-inputs");
    let owners = &*r.owners;
    let names = |list: Vec<(String, String)>| list.into_iter().map(|d| d.1).collect::<Vec<_>>();
    assert_eq!(names(owners.physical_devices()), ["Left stick"]);
    assert_eq!(
        names(owners.joystick_devices()),
        ["Left stick", "vJoy Device"]
    );
    assert_eq!(names(owners.input_devices()), ["Left stick"]);
    r.w.host
        .with_open(|m| m.edit_settings(|s| s.set_vjoy_as_input(1, true)));
    assert_eq!(
        names(owners.input_devices()),
        ["Left stick", "vJoy Device"],
        "vJoy 1 is read as an input now"
    );
    let ids = owners.profile_devices().unwrap();
    assert!(ids.iter().any(|d| d == &LEFT.to_lowercase()));
}

#[test]
fn built_in_names_and_labels_and_the_inputs_own_names() {
    let r = rig("viewer-owners-builtins");
    let owners = &*r.owners;
    assert_eq!(owners.device_kind(LEFT, "Left stick"), "");
    assert_eq!(owners.device_kind(UUID_OSC, ""), "osc");
    assert_eq!(owners.device_kind(VJOY, ""), "vjoy");
    assert_eq!(owners.home_key("logical_device"), "logical");
    assert_eq!(owners.home_key("osc"), "osc");
    assert_eq!(owners.home_key("vjoy"), "");
    assert!(owners.is_internal_kind("keyboard"));
    assert!(!owners.is_internal_kind("xbox"));
    assert_eq!(owners.kind_display_name("logical_device"), "Logical Device");
    assert_eq!(owners.kind_display_name("vjoy"), "vJoy");
    assert_eq!(owners.internal_inputs().len(), 3);
    // The Viewer names a device by the one rule (02 S151): a built-in's name, and an unplugged
    // device nobody named reads as "Unnamed device", the rule's last step (not the device list's text).
    assert_eq!(
        owners.device_name("A7C3E91B-4D2F-4E18-9B06-2F8C1D5A6E70"),
        "OSC"
    );
    assert_eq!(
        owners.device_name("{11111111-2222-3333-4444-555555555555}"),
        "Unnamed device"
    );
    assert_eq!(owners.builtin_label("osc", 2, 3), "OSC Axis 3");
    assert_eq!(owners.builtin_label("osc", 3, 4), "OSC Button 4");
    assert_eq!(owners.builtin_label("logical_device", 3, 2), "Button 2");
    assert_eq!(owners.builtin_label("", 3, 2), "");
    assert_eq!(owners.input_ui_string("axis", 1), "X Axis");
    assert_eq!(owners.input_ui_string("button", 3), "Button 3");
    assert_eq!(owners.input_name(LEFT, "axis", 1), Some("Roll".to_owned()));
    assert_eq!(owners.input_name(LEFT, "button", 1), None);
    // The input's own name (Rename on the input lists): none, then the one the profile holds.
    assert_eq!(owners.input_description(LEFT, "axis", 1, "Default"), "");
    r.w.host.with_open(|m| {
        let key =
            gremlin_core::profile_model::InputKey::new(LEFT, InputType::JoystickAxis, 1, "Default");
        m.set_action_name(&key, "Pitch").unwrap();
    });
    assert_eq!(
        owners.input_description(LEFT, "axis", 1, "Default"),
        "Pitch"
    );
    assert_eq!(owners.input_description(LEFT, "axis", 1, "Other mode"), "");
    // What the world answers.
    assert_eq!(owners.display_name("osc", "OSC"), "OSC");
    assert_eq!(owners.init_device_name("x").unwrap(), "init x");
    assert!(!owners.gremlin_running());
    r.world.running.store(true, Ordering::SeqCst);
    assert!(owners.gremlin_running() && owners.runtime_active());
    assert_eq!(
        owners.assert_main("viewer").as_deref(),
        Some("MainThreadError: viewer")
    );
}

/// VIEWERAPP-AXIS-LOOKUP: the old program's lookup is the driver's whole axis map as a dict, linear
/// indexes as the driver gave them and the slots past `axis_count` too; an axis number that
/// is not in the first `axis_count` slots still finds its row through it.
#[test]
fn the_axis_lookup_is_the_drivers_whole_axis_map_with_its_linear_indexes() {
    let mut odd = stick();
    odd.axes = vec![4, 2];
    // Slots: (axis 4, linear 2), (axis 2, linear 1), then one past the count (axis 7,
    // linear 1), a repeat of axis 4 (linear 3: the dict keeps the last value), the rest zero.
    odd.axis_lookup = vec![(4, 3), (2, 1), (7, 1), (0, 0)];
    let r = rig_with("viewer-owners-lookup", vec![odd, vjoy_device()]);
    let live = r
        .owners
        .live_device(LEFT, "97B77B40-07D8-11F0-8028-444553540000")
        .unwrap();
    assert_eq!(live.axis_ids, vec![4, 2]);
    assert_eq!(live.lookup, vec![(4, 3), (2, 1), (7, 1), (0, 0)]);
}

/// VIEWERAPP-XBOX-LABEL: the old program's refs hold a Map to Xbox target as text too
/// (`references.xbox` makes `str(value)`), so `labelled` is never true there; the flag only
/// kept the "Unknown Xbox target" line out of the log, which no valid target raises.
#[test]
fn a_map_to_xbox_target_is_never_labelled_and_a_valid_one_logs_nothing() {
    use gremlin_core::dest_text::xbox_short_name;
    use gremlin_core::usages::Usage;
    for value in [
        "left_stick_x",
        "left_stick_y",
        "right_stick_x",
        "right_stick_y",
        "left_trigger",
        "right_trigger",
        "a",
        "b",
        "x",
        "y",
        "left_shoulder",
        "right_shoulder",
        "left_thumb",
        "right_thumb",
        "start",
        "back",
        "guide",
        "dpad_up",
        "dpad_down",
        "dpad_left",
        "dpad_right",
        "dpad",
    ] {
        assert!(xbox_short_name(value).is_some(), "{value}");
        let r = Ref {
            usage: Usage {
                device_guid: String::new(),
                device_name: String::new(),
                mode: String::new(),
                input_type: 2,
                input_id: IdKey::Num(1),
                input_label: String::new(),
                binding_index: 0,
                role: "sends-output",
                text: String::new(),
                path: Vec::new(),
                not_found: false,
                why: String::new(),
                action_tag: "map-to-xbox".to_owned(),
                own: true,
                texts: Vec::new(),
                unlinked: None,
            },
            target: Target::Xbox(1, value.to_owned()),
        };
        let row = ref_row(&r);
        assert_eq!(row.target, vec![json!("xbox"), json!(1), json!(value)]);
    }
}

/// VIEWERAPP-OUTPUT-DOC: the old program's `output_for_vjoy` is the first output module (folder
/// order) whose own name and bound id resolve to that vJoy, not the first of a name.
#[test]
fn the_output_module_of_a_vjoy_is_the_first_one_that_resolves_to_it() {
    let r = rig("viewer-owners-output-doc");
    let bound = crate::test_mode::guid_text(&gremlin_drivers::fakes::vjoy_guid(1)).to_lowercase();
    write(
        &r.modules,
        "aaa",
        None,
        json!({"device": "Dup", "direction": "dest", "claim": {"axes": [4]}}),
    );
    write(
        &r.modules,
        "bbb",
        None,
        json!({"device": "Dup", "direction": "dest", "boundGuidLocal": bound,
               "claim": {"axes": [5]}}),
    );
    let doc = r.owners.output_module(1).unwrap().unwrap();
    assert_eq!(
        doc["claim"]["axes"],
        json!([5]),
        "bbb resolves to vJoy 1, aaa does not"
    );
}

// ---- vJoy Viewer follows the mode (03 S154-S157, to-do 211 VIEWER-COMPLAINT) --------------

/// A Map to vJoy action (`id`).
fn map_action(id: &str, vjoy: i64, kind: &str, input: i64) -> String {
    format!(
        r#"<action id="{id}" type="map-to-vjoy">
            <property type="int"><name>vjoy-device-id</name><value>{vjoy}</value></property>
            <property type="int"><name>vjoy-input-id</name><value>{input}</value></property>
            <property type="input_type"><name>vjoy-input-type</name><value>{kind}</value></property>
        </action>"#
    )
}

/// A Change Mode action (`id`) of `change` type to `target` (none for "").
fn change_action(id: &str, change: &str, target: &str) -> String {
    let target = if target.is_empty() {
        String::new()
    } else {
        format!(
            r#"<target-mode><property type="string"><name>name</name><value>{target}</value></property></target-mode>"#
        )
    };
    format!(
        r#"<action id="{id}" type="change-mode">
            <property type="string"><name>change-type</name><value>{change}</value></property>
            {target}
        </action>"#
    )
}

/// An input of Left stick in `mode` whose binding is the start `start`, connected to the box `to`.
fn bound_input(kind: &str, id: i64, mode: &str, start: &str, to: &str) -> String {
    let device = LEFT.to_lowercase();
    format!(
        r#"<input><device-id>{device}</device-id><input-type>{kind}</input-type><mode>{mode}</mode>
        <input-id>{id}</input-id><binding id="{start}"><behavior>{kind}</behavior>
        <connect id="{start}-link" to="{to}"/></binding></input>"#
    )
}

/// The person's setup in small (complaint 2026-12-20): Run and Extra (Extra inherits Run).
/// Axis 2: Y in Run, Slider 1 in Extra. Button 1: button 1 in Run (inherited by Extra).
/// Button 2: only in Extra, on the other vJoy (vJoy 2 button 30). Button 3: button 3 in
/// Run, Slider 2 in Extra. Button 5: Change Mode, Temporary, to Extra. Button 4: Previous.
fn load_mode_profile(r: &Rig) {
    load_mode_profile_with(r, &[], &[]);
}

/// [`load_mode_profile`] plus more library actions and inputs.
fn load_mode_profile_with(r: &Rig, more_library: &[String], more_inputs: &[String]) {
    let ids = |n: u32| format!("00000000-0000-4000-8000-{n:012}");
    let library = [
        map_action(&ids(101), 1, "axis", 2),
        map_action(&ids(102), 1, "axis", 7),
        map_action(&ids(103), 1, "button", 1),
        map_action(&ids(104), 2, "button", 30),
        map_action(&ids(105), 1, "button", 3),
        map_action(&ids(106), 1, "axis", 8),
        change_action(&ids(107), "Temporary", "Extra"),
        change_action(&ids(108), "Previous", ""),
    ]
    .into_iter()
    .chain(more_library.iter().cloned())
    .collect::<Vec<_>>()
    .join("\n");
    let inputs = [
        bound_input("axis", 2, "Run", &ids(1), &ids(101)),
        bound_input("axis", 2, "Extra", &ids(2), &ids(102)),
        bound_input("button", 1, "Run", &ids(3), &ids(103)),
        bound_input("button", 2, "Extra", &ids(4), &ids(104)),
        bound_input("button", 3, "Run", &ids(5), &ids(105)),
        bound_input("button", 3, "Extra", &ids(6), &ids(106)),
        bound_input("button", 5, "Run", &ids(7), &ids(107)),
        bound_input("button", 4, "Run", &ids(8), &ids(108)),
    ]
    .into_iter()
    .chain(more_inputs.iter().cloned())
    .collect::<Vec<_>>()
    .join("\n");
    let text = format!(
        r#"<?xml version="1.0" ?>
<profile version="17">
    <inputs>{inputs}</inputs>
    <settings><startup-mode>Run</startup-mode><macro-default-delay>0.05</macro-default-delay></settings>
    <library>{library}</library>
    <modes><mode>Run</mode><mode parent="Run">Extra</mode></modes>
    <scripts/>
    <devices/>
</profile>"#
    );
    let path = r.w.dir.0.join("modes.xml");
    std::fs::write(&path, text).unwrap();
    r.w.host.load(&path).unwrap();
}

fn by_id(
    rows: &[gremlin_core::module_pairing::PairRow],
    id: i64,
) -> &gremlin_core::module_pairing::PairRow {
    rows.iter()
        .find(|r| r.identifier == id)
        .unwrap_or_else(|| panic!("no row {id}"))
}

/// 03 S154, S155, S157 while nothing runs: the rows show the top mode (Run). Old code: one
/// row per input with its first target in profile order whatever the mode, no Change Mode
/// row (button 5 and 4 had none), no dimmed row (button 2 had its Extra target as if it
/// were always on), no `out_kind` / `partner`.
#[test]
fn the_rows_show_the_top_mode_while_nothing_runs() {
    let r = rig("viewer-modes-run");
    load_mode_profile(&r);
    let owners = &*r.owners;
    assert_eq!(owners.active_mode(), "Run", "the profile's first mode");
    assert_eq!(
        owners.mode_chain("Extra"),
        vec!["Extra".to_owned(), "Run".to_owned()]
    );
    let axes = module_pair_rows(owners, LEFT, "Left stick", 2).unwrap();
    let y = by_id(&axes, 2);
    assert_eq!(
        (y.vjoy_input, y.out_kind.as_str(), y.partner.as_str()),
        (2, "axis", "Y")
    );
    assert!(!y.dimmed);
    let buttons = module_pair_rows(owners, LEFT, "Left stick", 3).unwrap();
    let mut ids: Vec<i64> = buttons.iter().map(|b| b.identifier).collect();
    ids.sort_unstable();
    assert_eq!(
        ids,
        vec![1, 2, 3, 4, 5],
        "every wired button has its row, dimmed or not"
    );
    assert_eq!(by_id(&buttons, 1).partner, "1");
    let two = by_id(&buttons, 2);
    assert!(two.dimmed, "button 2 sends only in Extra");
    assert_eq!(two.vjoy_label, "\u{2014} in Run");
    assert_eq!(by_id(&buttons, 3).partner, "3");
    let five = by_id(&buttons, 5);
    assert_eq!(
        (five.out_kind.as_str(), five.partner.as_str()),
        ("mode", "Extra")
    );
    assert_eq!(by_id(&buttons, 4).partner, "Previous");
    // Button 3 sends to Slider 2 in Extra: it has an axis row, dimmed in Run.
    let cross = cross_axis_rows(owners, LEFT, "Left stick").unwrap();
    assert_eq!(cross.len(), 1);
    assert_eq!(cross[0].label, "B3");
    assert!(cross[0].dimmed);
}

/// 03 S154 (inheritance), S157 (cross-kind rows, "v2 30"): in Extra the rows change. Old
/// code: axis 2 stayed on Y, button 2 read vJoy 1 (no other-vJoy mark), button 3 kept
/// button 3 and read vJoy button 8 for Slider 2.
#[test]
fn the_rows_follow_the_running_mode_with_inheritance() {
    let r = rig("viewer-modes-extra");
    load_mode_profile(&r);
    *r.world.mode.lock().unwrap() = "Extra".to_owned();
    let owners = &*r.owners;
    assert_eq!(owners.active_mode(), "Extra");
    let axes = module_pair_rows(owners, LEFT, "Left stick", 2).unwrap();
    let y = by_id(&axes, 2);
    assert_eq!((y.vjoy_input, y.partner.as_str()), (7, "S1"));
    let buttons = module_pair_rows(owners, LEFT, "Left stick", 3).unwrap();
    assert_eq!(by_id(&buttons, 1).partner, "1", "inherited from Run");
    let two = by_id(&buttons, 2);
    assert!(!two.dimmed);
    assert_eq!((two.out_vjoy, two.vjoy_input), (2, 30));
    assert!(two.other_vjoy, "vJoy 1 is the card's usual vJoy");
    assert_eq!(two.partner, "v2 30");
    let three = by_id(&buttons, 3);
    assert_eq!(
        (three.out_kind.as_str(), three.partner.as_str()),
        ("axis", "S2")
    );
    assert_eq!(
        by_id(&buttons, 5).partner,
        "Extra",
        "the Change Mode is inherited"
    );
    let cross = cross_axis_rows(owners, LEFT, "Left stick").unwrap();
    assert!(!cross[0].dimmed);
    assert_eq!(
        (cross[0].out_kind.as_str(), cross[0].vjoy_input),
        ("axis", 8)
    );
    assert_eq!(cross[0].in_type, 3, "the row reads the button's live value");
}

/// 03 S154 (inheritance as at run time, wiring/runtime.rs table): a child mode's own binding for an
/// input replaces the parent's even when it sends nothing to vJoy. Button 6 sends to vJoy 1
/// button 6 in Run; in Extra it is bound to a keyboard key. Old code: the nearest mode with a
/// Map to vJoy decided, so Extra showed Run's button 6 live, and the row was not dimmed.
#[test]
fn a_child_modes_own_keyboard_binding_replaces_the_parents_vjoy_target() {
    let r = rig("viewer-modes-keyboard");
    let ids = |n: u32| format!("00000000-0000-4000-8000-{n:012}");
    let key = format!(r#"<action id="{}" type="map-to-keyboard"/>"#, ids(120));
    load_mode_profile_with(
        &r,
        &[map_action(&ids(121), 1, "button", 6), key],
        &[
            bound_input("button", 6, "Run", &ids(21), &ids(121)),
            bound_input("button", 6, "Extra", &ids(20), &ids(120)),
        ],
    );
    let six = |rows: &[gremlin_core::module_pairing::PairRow]| by_id(rows, 6).clone();
    let run = six(&module_pair_rows(&*r.owners, LEFT, "Left stick", 3).unwrap());
    assert!(!run.dimmed);
    assert_eq!(run.partner, "6");
    *r.world.mode.lock().unwrap() = "Extra".to_owned();
    let extra = six(&module_pair_rows(&*r.owners, LEFT, "Left stick", 3).unwrap());
    assert!(
        extra.dimmed,
        "Extra's keyboard binding replaces Run's vJoy target"
    );
    assert_eq!(extra.vjoy_label, "\u{2014} in Extra");
    assert_eq!(extra.out_kind, "");
}

/// Picture 12: the hats row reads "vJoy 1 Hat 1", not the short "vJoy 1 H1" other screens use.
/// Old code: the row's label was the shared short text with "H1".
#[test]
fn a_hat_row_reads_hat_in_full() {
    let r = rig("viewer-hat-label");
    let ids = |n: u32| format!("00000000-0000-4000-8000-{n:012}");
    load_mode_profile_with(
        &r,
        &[map_action(&ids(130), 1, "hat", 1)],
        &[bound_input("hat", 1, "Run", &ids(30), &ids(130))],
    );
    let hats = module_pair_rows(&*r.owners, LEFT, "Left stick", 4).unwrap();
    let hat = by_id(&hats, 1);
    assert!(
        hat.vjoy_label.starts_with("vJoy 1 Hat 1"),
        "{}",
        hat.vjoy_label
    );
    assert_eq!(hat.partner, "H1", "the chip keeps its short half");
}

// ---- one list build reads the drivers once ---------------------------------------------------

/// The fake vJoy driver, counting how often its device list is read (`dev.vjoy_list`).
struct CountingVJoy {
    fake: FakeVJoy,
    lists: AtomicUsize,
}

impl CountingVJoy {
    fn reads(&self) -> usize {
        self.lists.load(Ordering::SeqCst)
    }
}

impl VJoyOutput for CountingVJoy {
    fn acquire(&self, vjoy_id: u32) -> gremlin_core::Result<()> {
        self.fake.acquire(vjoy_id)
    }
    fn relinquish(&self, vjoy_id: u32) {
        self.fake.relinquish(vjoy_id);
    }
    fn set_axis(&self, vjoy_id: u32, axis: u32, value: f64) -> gremlin_core::Result<()> {
        self.fake.set_axis(vjoy_id, axis, value)
    }
    fn set_button(&self, vjoy_id: u32, button: u32, pressed: bool) -> gremlin_core::Result<()> {
        self.fake.set_button(vjoy_id, button, pressed)
    }
    fn set_hat(
        &self,
        vjoy_id: u32,
        hat: u32,
        direction: gremlin_drivers::hat::HatDirection,
    ) -> gremlin_core::Result<()> {
        self.fake.set_hat(vjoy_id, hat, direction)
    }
    fn state(&self, vjoy_id: u32) -> Option<gremlin_drivers::vjoy_output::VJoyDeviceState> {
        self.fake.state(vjoy_id)
    }
}

impl crate::runtime::drivers::VJoyDriver for CountingVJoy {
    fn ids(&self) -> Vec<u32> {
        self.lists.fetch_add(1, Ordering::SeqCst);
        self.fake.ids()
    }
    fn button_count(&self, vjoy_id: u32) -> u32 {
        self.fake.button_count(vjoy_id)
    }
}

/// One build's snapshot of the program's facts, as `Engine::build_facts` makes it: the vJoy
/// devices are listed at the first question that needs them, once for the snapshot; the rest
/// as [`QuietFacts`].
struct SnapshotFacts {
    driver: Arc<CountingVJoy>,
    ids: std::cell::OnceCell<Vec<u32>>,
}

impl SnapshotFacts {
    fn listed(&self, vjoy_id: u32) -> bool {
        use crate::runtime::drivers::VJoyDriver;
        self.ids
            .get_or_init(|| self.driver.ids())
            .contains(&vjoy_id)
    }
}

impl Facts for SnapshotFacts {
    fn plugged(&self, guid: &str, name: &str) -> bool {
        QuietFacts.plugged(guid, name)
    }
    fn device_name(&self, guid: &str, held: &str) -> String {
        QuietFacts.device_name(guid, held)
    }
    fn vjoy_off(&self, vjoy_id: u32) -> bool {
        !self.listed(vjoy_id)
    }
    fn vjoy_claim(&self, vjoy_id: u32) -> gremlin_core::modules::Claim {
        QuietFacts.vjoy_claim(vjoy_id)
    }
    fn vjoy_driver_ids(&self, vjoy_id: u32, kind: gremlin_core::modules::Kind) -> BTreeSet<u32> {
        if !self.listed(vjoy_id) {
            return BTreeSet::new();
        }
        QuietFacts.vjoy_driver_ids(vjoy_id, kind)
    }
    fn xbox_pad_count(&self) -> u32 {
        QuietFacts.xbox_pad_count()
    }
    fn xbox_pad_label(&self, pad: u32) -> String {
        QuietFacts.xbox_pad_label(pad)
    }
    fn xbox_available(&self) -> bool {
        QuietFacts.xbox_available()
    }
    fn osc_target_ids(&self) -> Vec<String> {
        QuietFacts.osc_target_ids()
    }
    fn osc_output_enabled(&self) -> bool {
        QuietFacts.osc_output_enabled()
    }
    fn osc_input(&self, uid: &str) -> Option<(InputType, i64)> {
        QuietFacts.osc_input(uid)
    }
    fn file_accessible(&self, path: &str) -> bool {
        QuietFacts.file_accessible(path)
    }
    fn logical(&self) -> LogicalDevice {
        QuietFacts.logical()
    }
    fn key_name(&self, scan_code: u32, extended: bool) -> String {
        QuietFacts.key_name(scan_code, extended)
    }
}

impl UsageFacts for SnapshotFacts {}

/// The most vJoy device list reads one build takes: the snapshot's one, and one to find which
/// vJoy the output module "vJoy 1" drives. Never one per input or per row.
const READS_PER_BUILD: usize = 2;

/// The vJoy Viewer's builds (a card's axis and button rows, the vJoy devices a card watches,
/// the card list, the Device Mapping Editor's list) each make one snapshot of the program's
/// facts at the top and pass it down, and find the output modules once: at most two reads of
/// the vJoy device list per build. The old code asked the program's facts afresh for every
/// question of every input's walk (three walks per axis build) and resolved the output modules
/// again for every row. Nothing is kept between builds: the next one reads again and sees a
/// module file changed in between.
#[test]
fn one_viewer_build_reads_the_vjoy_list_at_most_twice_and_the_next_build_is_fresh() {
    let driver = Arc::new(CountingVJoy {
        fake: FakeVJoy::new(&[1]),
        lists: AtomicUsize::new(0),
    });
    let snapshots = Arc::new(AtomicUsize::new(0));
    let (made, counted) = (Arc::clone(&driver), Arc::clone(&snapshots));
    let facts: FactsForBuild = Arc::new(move |f: &mut dyn FnMut(&dyn UsageFacts)| {
        counted.fetch_add(1, Ordering::SeqCst);
        f(&SnapshotFacts {
            driver: Arc::clone(&made),
            ids: std::cell::OnceCell::new(),
        });
    });
    let r = rig_over(
        "viewer-owners-build-reads",
        vec![stick(), vjoy_device()],
        driver.clone(),
        facts,
    );
    let owners: Arc<dyn ViewerOwners> = r.owners.clone();
    let viewer = RustViewerBackend::new(owners);
    // The output module reads its claims once (its clock stands still here): not a build's.
    let warm = viewer.mapped_rows(LEFT, "Left stick", ViewKind::Axis);
    assert!(
        warm.iter().any(|row| row.vjoy_id == 1 && row.dest_claimed),
        "Left stick's axes send to vJoy 1's claimed axes"
    );
    let build = |what: &str, run: &dyn Fn()| {
        let (reads, made) = (driver.reads(), snapshots.load(Ordering::SeqCst));
        run();
        let reads = driver.reads() - reads;
        let made = snapshots.load(Ordering::SeqCst) - made;
        assert!(
            reads <= READS_PER_BUILD,
            "{what}: {reads} reads of the vJoy list in one build"
        );
        assert_eq!(made, 1, "{what}: one snapshot of the facts for the build");
        reads
    };
    let axes = build("axis rows", &|| {
        let rows = viewer.mapped_rows(LEFT, "Left stick", ViewKind::Axis);
        assert_eq!(rows, warm, "the same rows");
    });
    assert!(axes > 0, "the build reads the list itself");
    build("button rows", &|| {
        assert!(!viewer
            .mapped_rows(LEFT, "Left stick", ViewKind::Button)
            .is_empty());
    });
    build("watched vJoy devices", &|| {
        assert_eq!(viewer.watched_vjoy(LEFT), vec![(guid_key(VJOY), 1)]);
    });
    build("card list", &|| {
        assert!(!viewer.device_rows().is_empty());
    });
    build("editor list", &|| {
        assert!(!viewer.viewer_device_rows().is_empty());
    });
    // vJoy 1's output module claims nothing now: the next build reads it again.
    write(
        &r.modules,
        "vJoy 1",
        None,
        json!({"device": "vJoy 1", "direction": "dest", "claim": {}}),
    );
    build("axis rows after the change", &|| {
        let rows = viewer.mapped_rows(LEFT, "Left stick", ViewKind::Axis);
        assert!(
            rows.iter().all(|row| row.vjoy_id != 1 || !row.dest_claimed),
            "the new claim is read: {rows:?}"
        );
    });
}

/// 03 S155, 16 S4: the partner of a Change Mode that sits two connections from the start (after a
/// Tempo's long point) is found, taking the first in reach order. Old code: it walked
/// `root_action` and the old child lists; a start has neither.
#[test]
fn item_change_mode_finds_a_change_mode_after_a_tempo() {
    let r = rig("viewer-modes-tempo");
    let ids = |n: u32| format!("00000000-0000-4000-8000-{n:012}");
    let tempo = format!(
        r#"<action id="{}" type="tempo"><connect id="{}" point="long" to="{}"/></action>"#,
        ids(139),
        ids(239),
        ids(140)
    );
    load_mode_profile_with(
        &r,
        &[tempo, change_action(&ids(140), "Switch", "Extra")],
        &[bound_input("button", 9, "Run", &ids(40), &ids(139))],
    );
    let rows = r.owners.items(&LEFT.to_lowercase()).unwrap();
    let index = rows
        .iter()
        .position(|row| row.input_type == Some(3) && row.input_id == json!(9))
        .expect("button 9 is listed");
    assert_eq!(r.owners.item_change_mode(index).as_deref(), Some("Extra"));
}
