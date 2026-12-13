// SPDX-License-Identifier: GPL-3.0-only

//! The Calibration backend over real module folders in a temporary directory, a fake world
//! (sticks, axes), a module store that reads and writes those files and a settings map.
//! Expected values follow `gremlin.modules.calibration` and `rust_install._CalibrationBackend`
//! (`test_batch1_module_pages.py`, `test_twin_devices.py`, `test_calibration_device_id.py`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

use gremlin_core::config::{PropertyType, Value as ConfigValue};
use gremlin_core::error::{ErrorText, GremlinError, Result};
use gremlin_core::modules::ConnectedDevice;
use gremlin_core::owners::FileOwner;
use gremlin_core::sync::lock;
use serde_json::json;

use super::*;

const A: &str = "{6F1D2B61-D5A0-11CF-BFC7-444553540000}";
const B: &str = "{AB1D2B61-D5A0-11CF-BFC7-444553540001}";

/// A folder under the system temp directory, removed at the end.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "gremlin_w2a_calibration_{}_{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[derive(Default)]
struct World {
    dir: PathBuf,
    sticks: Mutex<Vec<ConnectedDevice>>,
    vjoys: Mutex<Vec<(u32, String)>>,
    axes: Mutex<HashMap<String, Vec<u32>>>,
    reloaded: Mutex<Vec<(String, u32)>>,
}

impl CalibrationWorld for World {
    fn modules_dir(&self) -> PathBuf {
        self.dir.clone()
    }
    fn sources(&self) -> GateSources {
        GateSources {
            sticks: lock(&self.sticks).clone(),
            vjoys: lock(&self.vjoys).clone(),
            ..GateSources::default()
        }
    }
    fn axes(&self, guid: &str) -> Option<Vec<u32>> {
        lock(&self.axes).get(&guid_key(guid)).cloned()
    }
    fn reload_calibration(&self, guid: &str, axis_id: u32) {
        lock(&self.reloaded).push((guid.to_owned(), axis_id));
    }
}

/// Module files on disk: reads and writes the JSON, records the writer.
#[derive(Default)]
struct Store {
    writes: Mutex<Vec<(PathBuf, String, bool)>>,
    refuse: Mutex<bool>,
    fail: Mutex<bool>,
}

impl FileOwner for Store {
    fn owner_name(&self) -> &'static str {
        "module_store"
    }
    fn owned_paths(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn flush(&self) {}
}

impl ModuleStoreOwner for Store {
    fn read_path(&self, path: &Path) -> Doc {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default()
    }
    fn update_path(
        &self,
        path: &Path,
        change: &mut dyn FnMut(&mut Doc) -> bool,
        who: &str,
        report: bool,
    ) -> Result<bool> {
        if *lock(&self.fail) {
            return Err(GremlinError::Io {
                source: std::io::Error::other("disk full"),
                context: format!("Could not write {}", path.display()),
            });
        }
        if *lock(&self.refuse) {
            return Ok(false);
        }
        let mut doc = self.read_path(path);
        if !change(&mut doc) {
            return Ok(false);
        }
        std::fs::write(path, serde_json::to_string(&doc).expect("json")).expect("write");
        lock(&self.writes).push((path.to_path_buf(), who.to_owned(), report));
        Ok(true)
    }
    // Not used by the Calibration backend (the store owner grew these in the module store finish).
    fn delete_path(&self, _path: &Path, _who: &str) -> Result<()> {
        Ok(())
    }
    fn delete(&self, _name: &str, _guid: &str, _pictures: bool, _who: &str) -> String {
        String::new()
    }
    fn ensure_device_dir(&self, _name: &str, _guid: &str) -> Result<PathBuf> {
        Ok(PathBuf::new())
    }
    fn sync_dir_name(&self, _name: &str, _guid: &str) {}
}

#[derive(Default)]
struct Settings {
    data: Mutex<HashMap<(String, String, String), ConfigValue>>,
    /// The keys `value` was asked for that do not exist (each is an ERROR line in the real
    /// Config: "No parameter with key ... exists.").
    missing_reads: Mutex<Vec<String>>,
}

impl FileOwner for Settings {
    fn owner_name(&self) -> &'static str {
        "config"
    }
    fn owned_paths(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn flush(&self) {}
}

impl ConfigOwner for Settings {
    fn value(&self, section: &str, group: &str, name: &str) -> Result<ConfigValue> {
        let found = lock(&self.data)
            .get(&(section.into(), group.into(), name.into()))
            .cloned();
        if found.is_none() {
            lock(&self.missing_reads).push(format!("{section}/{group}/{name}"));
        }
        // UNLOGGED: a missing entry is a KeyError in Python's config, not a GremlinError.
        found.ok_or_else(|| GremlinError::Gremlin(ErrorText::unlogged("no such entry")))
    }
    fn set(&self, section: &str, group: &str, name: &str, value: ConfigValue) -> Result<()> {
        lock(&self.data).insert((section.into(), group.into(), name.into()), value);
        Ok(())
    }
    fn exists(&self, section: &str, group: &str, name: &str) -> bool {
        lock(&self.data).contains_key(&(section.into(), group.into(), name.into()))
    }
    fn sections(&self) -> Vec<String> {
        Vec::new()
    }
    fn groups(&self, _s: &str) -> Vec<String> {
        Vec::new()
    }
    fn entries(&self, _s: &str, _g: &str) -> Vec<String> {
        Vec::new()
    }
    fn description(&self, _s: &str, _g: &str, _n: &str) -> Result<String> {
        Ok(String::new())
    }
    fn properties(&self, _s: &str, _g: &str, _n: &str) -> Result<gremlin_core::owners::Doc> {
        Ok(gremlin_core::owners::Doc::new())
    }
    fn data_type(&self, _s: &str, _g: &str, _n: &str) -> Result<PropertyType> {
        Err(GremlinError::gremlin("unused"))
    }
}

struct Fixture {
    _dir: TempDir,
    root: PathBuf,
    world: Arc<World>,
    store: Arc<Store>,
    settings: Arc<Settings>,
    backend: RustCalibrationBackend,
}

fn fixture() -> Fixture {
    let dir = TempDir::new();
    let root = dir.0.clone();
    let world = Arc::new(World {
        dir: root.clone(),
        ..World::default()
    });
    let store = Arc::new(Store::default());
    let settings = Arc::new(Settings::default());
    let backend = RustCalibrationBackend::new(world.clone(), store.clone(), settings.clone());
    Fixture {
        _dir: dir,
        root,
        world,
        store,
        settings,
        backend,
    }
}

impl Fixture {
    /// A device folder `name` with its module file (and its id file when `id` is given).
    fn module(&self, name: &str, doc: serde_json::Value, id: Option<&str>) -> PathBuf {
        let dir = self.root.join(name);
        std::fs::create_dir_all(&dir).expect("folder");
        std::fs::write(dir.join("module.json"), doc.to_string()).expect("module");
        if let Some(id) = id {
            std::fs::write(
                dir.join("device.json"),
                json!({"id": id, "name": name}).to_string(),
            )
            .expect("id");
        }
        dir.join("module.json")
    }

    fn stick(&self, name: &str, guid: &str) {
        lock(&self.world.sticks).push(ConnectedDevice {
            guid: guid.to_owned(),
            name: name.to_owned(),
        });
    }

    fn file(&self, path: &Path) -> serde_json::Value {
        serde_json::from_str(&std::fs::read_to_string(path).expect("read")).expect("json")
    }
}

fn curve(low: i64, center_low: i64, center_high: i64, high: i64, with_center: bool) -> Curve {
    Curve {
        low,
        center_low,
        center_high,
        high,
        with_center,
    }
}

#[test]
fn a_stick_with_its_own_folder_is_one_row() {
    let f = fixture();
    let path = f.module(
        "pJoy Pro",
        json!({"device": "pJoy Pro", "direction": "source", "boundGuidLocal": A}),
        Some("6F1D2B61D5A011CFBFC7444553540000"),
    );
    f.stick("pJoy Pro", A);
    let rows = f.backend.modules();
    assert_eq!(
        rows,
        vec![ModuleRow {
            name: "pJoy Pro".into(),
            slug: "pJoy Pro".into(),
            key: "pJoy Pro".into(),
            guid: A.into(),
            path: path.to_string_lossy().into_owned(),
            rebind: false,
        }]
    );
    assert_eq!(
        f.backend.module_file_path("PJOY PRO "),
        rows[0].path,
        "case and spaces"
    );
    assert_eq!(f.backend.module_file_path("nothing"), "");
    assert_eq!(f.backend.module_file_path("  "), "");
}

#[test]
fn no_module_an_output_module_and_the_built_in_inputs_are_not_listed() {
    let f = fixture();
    f.module(
        "Keyboard",
        json!({"device": "Keyboard"}),
        Some("6F1D2B61D5A011CFBFC7444553540000"),
    );
    f.module(
        "vJoy Device 1",
        json!({"device": "vJoy Device 1", "direction": "dest", "boundGuidLocal": B}),
        Some("AB1D2B61D5A011CFBFC7444553540001"),
    );
    f.stick("Keyboard", A);
    f.stick("vJoy Device 1", B);
    f.stick("Nothing Here", "{11111111-2222-3333-4444-555555555555}");
    assert!(f.backend.modules().is_empty());
}

#[test]
fn two_sticks_on_one_file_are_both_listed_each_by_its_own_name() {
    // `test_calibration_lists_both_sticks_that_share_a_file` (GL-088, 03 S100): a folder
    // with no id is used by every stick of its name.
    let f = fixture();
    let path = f.module(
        "Stick",
        json!({"device": "Stick", "direction": "source"}),
        None,
    );
    f.stick("Stick", A);
    f.stick("Stick", B);
    let rows = f.backend.modules();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].guid, A, "sorted by name, then id");
    assert_eq!(rows[0].key, "Stick");
    assert_eq!(rows[1].key, format!("Stick@{}", guid_key(B)));
    assert!(rows.iter().all(|r| r.rebind && r.name == "Stick"));
    // The second stick's key picks the second stick; saving through it records its id.
    assert!(f
        .backend
        .write_axes(&rows[1].key, &[(1, curve(-100, -5, 5, 100, true))]));
    let doc = f.file(&path);
    assert_eq!(doc["calibration"]["1"], json!([-100, -5, 5, 100, true]));
    assert_eq!(doc["boundGuidLocal"], json!(B), "the id the stick has now");
    assert_eq!(
        f.backend.open(&rows[1].key),
        None,
        "its axes are not known: not connected"
    );
}

#[test]
fn rows_are_sorted_by_lower_case_name_then_id() {
    let f = fixture();
    f.module(
        "b stick",
        json!({"device": "b stick", "boundGuidLocal": A}),
        Some("6F1D2B61D5A011CFBFC7444553540000"),
    );
    f.module(
        "A Stick",
        json!({"device": "A Stick", "boundGuidLocal": B}),
        Some("AB1D2B61D5A011CFBFC7444553540001"),
    );
    f.stick("b stick", A);
    f.stick("A Stick", B);
    let names: Vec<String> = f.backend.modules().into_iter().map(|r| r.name).collect();
    assert_eq!(names, vec!["A Stick".to_owned(), "b stick".to_owned()]);
}

#[test]
fn open_gives_the_sticks_axes_in_the_devices_order_with_their_labels() {
    let f = fixture();
    f.module(
        "pJoy Pro",
        json!({"device": "pJoy Pro", "boundGuidLocal": A}),
        Some("6F1D2B61D5A011CFBFC7444553540000"),
    );
    f.stick("pJoy Pro", A);
    assert_eq!(
        f.backend.open("pjoy pro"),
        None,
        "not connected as far as the driver knows"
    );
    lock(&f.world.axes).insert(guid_key(A), vec![2, 1, 9]);
    let info = f.backend.open("pjoy pro").expect("open");
    assert_eq!(info.guid, "6f1d2b61-d5a0-11cf-bfc7-444553540000");
    assert_eq!(
        info.axes,
        vec![
            AxisInfo {
                axis_id: 2,
                label: "Y Axis".into()
            },
            AxisInfo {
                axis_id: 1,
                label: "X Axis".into()
            },
            AxisInfo {
                axis_id: 9,
                label: "Axis 9".into()
            },
        ]
    );
    assert_eq!(f.backend.open("no such"), None);
}

#[test]
fn the_axes_the_file_claims_come_sorted() {
    let f = fixture();
    f.module(
        "pJoy Pro",
        json!({"device": "pJoy Pro", "boundGuidLocal": A,
               "claim": {"buttons": [], "axes": [3, 1, 2], "hats": [], "keys": []}}),
        Some("6F1D2B61D5A011CFBFC7444553540000"),
    );
    f.stick("pJoy Pro", A);
    assert_eq!(f.backend.claimed_axes("pjoy pro"), Some(vec![1, 2, 3]));
    assert_eq!(f.backend.claimed_axes("nothing"), None);
}

#[test]
fn a_saved_curve_comes_from_the_module_then_the_older_data_then_the_default() {
    let f = fixture();
    f.module(
        "pJoy Pro",
        json!({"device": "pJoy Pro", "boundGuidLocal": A,
               "calibration": {"1": [-100, 0, 0, 30000, true], "2": [5, 0, 0, 5, true],
                               "3": [-1, 0, 0, 1, false]}}),
        Some("6F1D2B61D5A011CFBFC7444553540000"),
    );
    f.stick("pJoy Pro", A);
    // The older program data (Configuration().get_calibration) under the upper-case id.
    for (axis, raw) in [
        ("2", json!([-7, 0, 0, 7, true])),
        ("4", json!([-9, 1, 2, 9, false])),
    ] {
        f.settings
            .set(
                "calibration",
                "6F1D2B61-D5A0-11CF-BFC7-444553540000",
                axis,
                ConfigValue::Json(raw),
            )
            .expect("set");
    }
    let saved = |axis| f.backend.saved_curve("pjoy pro", A, axis);
    assert_eq!(saved(1), curve(-100, 0, 0, 30000, true), "the module's");
    assert_eq!(
        saved(2),
        curve(-7, 0, 0, 7, true),
        "the module's one is unusable: older data"
    );
    assert_eq!(
        saved(3),
        curve(-1, 0, 0, 1, false),
        "no centre is a valid curve"
    );
    assert_eq!(
        saved(4),
        curve(-9, 1, 2, 9, false),
        "no curve in the module: older data"
    );
    assert_eq!(saved(5), Curve::default(), "nothing stored");
    // 02 S38 (F-UI17): an axis with no older data is asked about first (`exists`), never read
    // as a missing key: the real Config logged six "No parameter with key" ERROR lines for
    // each open of Calibration. On the old code axes 5 and the unknown stick's were read.
    assert_eq!(
        *lock(&f.settings.missing_reads),
        Vec::<String>::new(),
        "no read of a key that does not exist"
    );
    assert_eq!(
        f.backend.saved_curve("nothing", "not a guid", 1),
        Curve::default(),
        "no such stick"
    );
}

#[test]
fn each_twin_keeps_its_own_calibration() {
    // `test_each_twin_keeps_its_own_calibration`: two folders, two ids, two curves.
    let f = fixture();
    f.module(
        "pJoy Pro",
        json!({"device": "pJoy Pro", "boundGuidLocal": A, "calibration": {"1": [-100, 0, 0, 30000, true]}}),
        Some("6F1D2B61D5A011CFBFC7444553540000"),
    );
    f.module(
        "pJoy Pro (2)",
        json!({"device": "pJoy Pro (2)", "boundGuidLocal": B, "calibration": {"1": [-200, 0, 0, 30000, true]}}),
        Some("AB1D2B61D5A011CFBFC7444553540001"),
    );
    f.stick("pJoy Pro", A);
    f.stick("pJoy Pro (2)", B);
    let rows = f.backend.modules();
    assert_eq!(
        rows.iter().map(|r| r.slug.as_str()).collect::<Vec<_>>(),
        ["pJoy Pro", "pJoy Pro (2)"]
    );
    assert_eq!(f.backend.saved_curve("pjoy pro", A, 1).low, -100);
    assert_eq!(f.backend.saved_curve("pjoy pro (2)", B, 1).low, -200);
}

#[test]
fn write_axes_writes_every_axis_in_one_save_as_the_calibration_writer() {
    let f = fixture();
    let path = f.module(
        "pJoy Pro",
        json!({"device": "pJoy Pro", "boundGuidLocal": A, "other": 1,
               "calibration": {"1": [-1, 0, 0, 1, true], "7": [-5, 0, 0, 5, true]}}),
        Some("6F1D2B61D5A011CFBFC7444553540000"),
    );
    f.stick("pJoy Pro", A);
    assert!(f.backend.write_axes(
        "pjoy pro",
        &[
            (1, curve(-100, -5, 5, 100, true)),
            (2, curve(0, 0, 0, 50, false))
        ]
    ));
    let doc = f.file(&path);
    assert_eq!(
        doc["calibration"],
        json!({"1": [-100, -5, 5, 100, true], "2": [0, 0, 0, 50, false], "7": [-5, 0, 0, 5, true]})
    );
    assert_eq!(doc["other"], json!(1));
    assert_eq!(doc["boundGuidLocal"], json!(A), "found by id: not rebound");
    assert_eq!(lock(&f.store.writes).len(), 1, "one save for both axes");
    assert_eq!(lock(&f.store.writes)[0].1, "Calibration");
    assert!(
        lock(&f.store.writes)[0].2,
        "a damaged file is told to the user"
    );
}

#[test]
fn write_axes_refuses_what_the_next_load_would_drop_and_what_it_cannot_find() {
    let f = fixture();
    let path = f.module(
        "pJoy Pro",
        json!({"device": "pJoy Pro", "boundGuidLocal": A}),
        Some("6F1D2B61D5A011CFBFC7444553540000"),
    );
    f.stick("pJoy Pro", A);
    let ok = curve(-100, 0, 0, 100, true);
    assert!(
        !f.backend
            .write_axes("pjoy pro", &[(1, curve(100, 0, 0, -100, true))]),
        "low above high"
    );
    assert!(
        !f.backend
            .write_axes("pjoy pro", &[(1, ok), (2, curve(-100, 50, 0, 100, true))]),
        "centre order"
    );
    assert!(!f.backend.write_axes("pjoy pro", &[]), "no axes");
    assert!(
        !f.backend.write_axes("nothing", &[(1, ok)]),
        "no such stick"
    );
    assert!(lock(&f.store.writes).is_empty());
    assert!(f.file(&path).get("calibration").is_none());
    *lock(&f.store.refuse) = true;
    assert!(
        !f.backend.write_axes("pjoy pro", &[(1, ok)]),
        "refused by the store (a damaged file)"
    );
    *lock(&f.store.refuse) = false;
    *lock(&f.store.fail) = true;
    assert!(
        !f.backend.write_axes("pjoy pro", &[(1, ok)]),
        "a failed write is false"
    );
}

#[test]
fn a_calibration_entry_that_is_not_a_table_is_left_alone() {
    // Python: `dict(doc["calibration"])` raised, so nothing was written.
    let f = fixture();
    let path = f.module(
        "pJoy Pro",
        json!({"device": "pJoy Pro", "boundGuidLocal": A, "calibration": [1, 2]}),
        Some("6F1D2B61D5A011CFBFC7444553540000"),
    );
    f.stick("pJoy Pro", A);
    assert!(!f
        .backend
        .write_axes("pjoy pro", &[(1, curve(-100, 0, 0, 100, true))]));
    assert_eq!(f.file(&path)["calibration"], json!([1, 2]));
}

#[test]
fn the_id_key_is_the_stores() {
    // `test_device_id_of_gives_the_rows_id_key`; expected from Python's `store.id_key`.
    let f = fixture();
    assert_eq!(
        f.backend.device_id_key("pJoy Pro", A),
        "6F1D2B61D5A011CFBFC7444553540000"
    );
    assert_eq!(f.backend.device_id_key("pJoy Pro", ""), "name:pjoy_pro");
}

#[test]
fn reloading_a_curve_goes_to_the_worlds_input_handling() {
    let f = fixture();
    f.backend.reload_calibration(A, 3);
    assert_eq!(*lock(&f.world.reloaded), vec![(A.to_owned(), 3)]);
}

#[test]
fn guids_read_as_python_uuid_does() {
    assert_eq!(
        canonical_guid("{6F1D2B61-D5A0-11CF-BFC7-444553540000}").as_deref(),
        Some("6f1d2b61-d5a0-11cf-bfc7-444553540000")
    );
    assert_eq!(
        canonical_guid("urn:uuid:6F1D2B61D5A011CFBFC7444553540000").as_deref(),
        Some("6f1d2b61-d5a0-11cf-bfc7-444553540000")
    );
    assert_eq!(canonical_guid("6F1D2B61"), None);
    assert_eq!(canonical_guid("ZZ1D2B61D5A011CFBFC7444553540000"), None);
}

// ---- the live feed ----------------------------------------------------------------------

#[derive(Default)]
struct Seen {
    axes: Mutex<Vec<(String, u32, i64)>>,
    devices: Mutex<u32>,
}

impl CalibrationSink for Seen {
    fn axis_event(&self, guid: &str, axis_id: u32, raw: i64) {
        lock(&self.axes).push((guid.to_owned(), axis_id, raw));
    }
    fn devices_changed(&self) {
        *lock(&self.devices) += 1;
    }
}

#[test]
fn only_hardware_axis_events_with_a_raw_value_reach_the_models() {
    // `_calibration_axis_event` (GL-244).
    let seen = Arc::new(Seen::default());
    let feed = CalibrationFeed::new(seen.clone());
    let event = |is_axis, synthetic, raw| JoystickEvent {
        device_guid: A,
        is_axis,
        identifier: 3,
        synthetic,
        raw,
    };
    feed.joystick_event(&event(true, false, Some(-32768)));
    feed.joystick_event(&event(true, true, Some(5)));
    feed.joystick_event(&event(false, false, Some(5)));
    feed.joystick_event(&event(true, false, None));
    feed.device_change();
    assert_eq!(*lock(&seen.axes), vec![(A.to_owned(), 3, -32768)]);
    assert_eq!(*lock(&seen.devices), 1);
}

// ---- the Python program's answers -------------------------------------------------------

/// `test/golden_files/calibration_expected.json`, made by `make_calibration_expected.py`
/// from Python's `rust_install._CalibrationBackend` over temp module folders and fakes.
const GOLDEN: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../test/golden_files/calibration_expected.json"
));

fn curve_json(c: Curve) -> Value {
    json!([c.low, c.center_low, c.center_high, c.high, c.with_center])
}

/// A path as the golden holds it: relative to the modules folder, forward slashes.
fn relative(path: &str, root: &Path) -> String {
    let root = root.to_string_lossy().replace('\\', "/");
    path.replace('\\', "/")
        .strip_prefix(&format!("{root}/"))
        .unwrap_or(path)
        .to_owned()
}

/// Python's module path (under its own temp folder) as `<folder>/module.json`; "" stays "".
fn python_path(path: &str) -> String {
    let path = path.replace('\\', "/");
    path.rsplit("/modules/").next().unwrap_or("").to_owned()
}

#[test]
fn every_golden_scenario_answers_as_python_did() {
    let golden: serde_json::Map<String, Value> = serde_json::from_str(GOLDEN).expect("golden");
    assert!(golden.len() >= 9);
    for (name, case) in &golden {
        let (input, expected) = (&case["input"], &case["expected"]);
        let f = fixture();
        for folder in input["folders"].as_array().expect("folders") {
            let dir = f.root.join(folder["name"].as_str().expect("name"));
            std::fs::create_dir_all(&dir).expect("dir");
            if let Some(id) = folder["id"].as_str() {
                std::fs::write(
                    dir.join("device.json"),
                    json!({"id": id, "name": folder["name"]}).to_string(),
                )
                .expect("id");
            }
            match &folder["module"] {
                Value::Null => {}
                Value::String(text) => std::fs::write(dir.join("module.json"), text).expect("m"),
                doc => std::fs::write(dir.join("module.json"), doc.to_string()).expect("m"),
            }
        }
        for stick in input["sticks"].as_array().expect("sticks") {
            f.stick(stick[0].as_str().expect("n"), stick[1].as_str().expect("g"));
        }
        for (guid, axes) in input["axes"].as_object().expect("axes") {
            let axes = axes.as_array().expect("a");
            lock(&f.world.axes).insert(
                guid_key(guid),
                axes.iter()
                    .map(|a| a.as_u64().expect("axis") as u32)
                    .collect(),
            );
        }
        for (guid, per_axis) in input["config"].as_object().expect("config") {
            let upper = canonical_guid(guid).expect("guid").to_uppercase();
            for (axis, raw) in per_axis.as_object().expect("axes") {
                f.settings
                    .set("calibration", &upper, axis, ConfigValue::Json(raw.clone()))
                    .expect("set");
            }
        }
        let b = &f.backend;
        // modules()
        let rows = b.modules();
        let want = expected["rows"].as_array().expect("rows");
        let got: Vec<Value> = rows
            .iter()
            .map(|r| {
                json!([
                    r.name,
                    r.slug,
                    r.key,
                    r.guid,
                    relative(&r.path, &f.root),
                    r.rebind
                ])
            })
            .collect();
        let want: Vec<Value> = want
            .iter()
            .map(|r| {
                let mut r = r.clone();
                r[4] = json!(python_path(r[4].as_str().expect("path")));
                r
            })
            .collect();
        assert_eq!(got, want, "{name}: modules()");
        // The probes.
        for (key, entry) in expected["probe"].as_object().expect("probe") {
            let path = b.module_file_path(key);
            let want_path = python_path(entry["path"].as_str().expect("p"));
            assert_eq!(
                relative(&path, &f.root),
                want_path,
                "{name}: path of {key:?}"
            );
            assert_eq!(
                b.claimed_axes(key).map(|a| json!(a)).unwrap_or(Value::Null),
                entry["claimed"],
                "{name}: claimed axes of {key:?}"
            );
            let open = b.open(key).map_or(Value::Null, |d| {
                json!([
                    d.guid,
                    d.axes
                        .iter()
                        .map(|a| json!([a.axis_id, a.label]))
                        .collect::<Vec<_>>()
                ])
            });
            assert_eq!(open, entry["open"], "{name}: open({key:?})");
            let guid = rows
                .iter()
                .find(|r| r.key == *key)
                .map_or("{6F1D2B61-D5A0-11CF-BFC7-444553540000}".to_owned(), |r| {
                    r.guid.clone()
                });
            for (axis, curve) in entry["saved"].as_object().expect("saved") {
                let got = b.saved_curve(
                    key,
                    guid.trim_matches(|c| c == '{' || c == '}'),
                    axis.parse().expect("axis"),
                );
                assert_eq!(
                    &curve_json(got),
                    curve,
                    "{name}: saved curve {key:?} axis {axis}"
                );
            }
        }
        for (stick_name, want) in expected["id_keys"].as_object().expect("ids") {
            let (n, g) = stick_name.split_once('|').expect("name|guid");
            assert_eq!(
                &json!(b.device_id_key(n, g)),
                want,
                "{name}: id key of {stick_name}"
            );
        }
        // The writes, in order, each on the file the earlier ones left.
        for write in expected["writes"].as_array().expect("writes") {
            let key = write["key"].as_str().expect("key");
            let axes: Vec<(u32, Curve)> = write["axes"]
                .as_array()
                .expect("axes")
                .iter()
                .map(|a| {
                    let n = |i: usize| a[i].as_i64().expect("n");
                    (
                        n(0) as u32,
                        curve(n(1), n(2), n(3), n(4), a[5].as_bool().expect("b")),
                    )
                })
                .collect();
            assert_eq!(
                b.write_axes(key, &axes),
                write["ok"],
                "{name}: write {key:?} {axes:?}"
            );
            let path = b.module_file_path(key);
            if !path.is_empty() {
                let after = std::fs::read_to_string(&path)
                    .ok()
                    .and_then(|t| serde_json::from_str::<Value>(&t).ok())
                    .unwrap_or(json!("unreadable"));
                assert_eq!(after, write["after"], "{name}: file after write {key:?}");
            }
        }
    }
}
