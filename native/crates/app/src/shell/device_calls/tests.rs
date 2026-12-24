// SPDX-License-Identifier: GPL-3.0-only

//! Tests of the device calls (claims, `module.set`, calibration, HidHide, `devices.*`, `ssm.*`).

use super::*;

use std::fs;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::config::{Config, PropertyType, Value as Setting};
use gremlin_core::owners::FileOwner;
use gremlin_drivers::hidhide::{FakeHidHide, HidDevice, HidHideState, ERROR_ACCESS_DENIED};
use gremlin_drivers::source::JoystickSource;
use gremlin_ui::calibration::{AxisInfo, DeviceInfo};

use crate::test_mode::tests::{behaviour_engine, KEY_LOOPBACK};

/// The module store over the disk, noting who each write was for.
#[derive(Default)]
struct DiskStore {
    who: Mutex<Vec<String>>,
}

impl FileOwner for DiskStore {
    fn owner_name(&self) -> &'static str {
        "module_store"
    }
    fn owned_paths(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn flush(&self) {}
}

fn read_doc(path: &Path) -> Option<Doc> {
    serde_json::from_str::<Value>(&fs::read_to_string(path).ok()?)
        .ok()?
        .as_object()
        .cloned()
}

impl ModuleStoreOwner for DiskStore {
    fn read_path(&self, path: &Path) -> Doc {
        read_doc(path).unwrap_or_default()
    }
    fn update_path(
        &self,
        path: &Path,
        change: &mut dyn FnMut(&mut Doc) -> bool,
        who: &str,
        _report: bool,
    ) -> gremlin_core::error::Result<bool> {
        if path.is_file() && read_doc(path).is_none() {
            return Ok(false);
        }
        let mut doc = read_doc(path).unwrap_or_default();
        if !change(&mut doc) {
            return Ok(false);
        }
        fs::write(path, serde_json::to_string(&doc).unwrap()).unwrap();
        lock(&self.who).push(who.to_owned());
        Ok(true)
    }
    fn delete_path(&self, _path: &Path, _who: &str) -> gremlin_core::error::Result<()> {
        Ok(())
    }
    fn delete(&self, _name: &str, _guid: &str, _pictures: bool, _who: &str) -> String {
        String::new()
    }
    fn ensure_device_dir(&self, _name: &str, _guid: &str) -> gremlin_core::error::Result<PathBuf> {
        Ok(PathBuf::new())
    }
    fn sync_dir_name(&self, _name: &str, _guid: &str) {}
}

fn config_in(dir: &Path) -> Arc<Config> {
    Arc::new(Config::open(
        dir.join("configuration.json"),
        Arc::new(SystemClock) as Arc<dyn Clock>,
    ))
}

fn parts_in(engine: &Arc<Engine>, dir: &Path, test_mode: bool) -> Parts {
    Parts::program(
        Arc::clone(engine),
        None,
        Some(dir.join("modules")),
        config_in(dir) as Arc<dyn ConfigOwner>,
        test_mode,
    )
}

fn api_of(parts: Parts) -> Arc<ControlApi> {
    let api = ControlApi::new(Arc::new(SystemClock) as Arc<dyn Clock>, || true, "test");
    register(&api, parts);
    api
}

fn blank() -> Arc<ControlApi> {
    ControlApi::new(Arc::new(SystemClock) as Arc<dyn Clock>, || true, "test")
}

fn code(answer: &Value) -> &str {
    answer["code"].as_str().unwrap_or("")
}

fn result(answer: &Value) -> &Value {
    assert_eq!(answer["ok"], json!(true), "{answer}");
    &answer["result"]
}

fn test_stick(dir: &Path) -> PathBuf {
    dir.join("modules").join("Test Stick").join("module.json")
}

/// Without the registration every device call is `unknown_call` (the old code); the
/// register function adds them, and `ssm.test` only in test mode.
#[test]
fn the_device_calls_exist_and_ssm_test_only_in_test_mode() {
    let (engine, dir) = behaviour_engine("device-calls-names", KEY_LOOPBACK);
    let names = [
        "claims.list",
        "module.set",
        "calibration.get",
        "calibration.set",
        "calibration.save",
        "hidhide.state",
        "devices.info",
        "devices.rescan",
        "ssm.status",
        "ssm.test",
    ];
    let none = blank();
    for name in names {
        assert_eq!(code(&none.dispatch(name, None)), "unknown_call", "{name}");
    }
    let normal = api_of(parts_in(&engine, &dir, false));
    let help = normal.dispatch("help", None).to_string();
    for name in &names[..9] {
        assert!(help.contains(name), "{name} is listed by help");
    }
    assert_eq!(
        code(&normal.dispatch("ssm.test", Some(&json!({"action": "now"})))),
        "unknown_call"
    );
    let test = api_of(parts_in(&engine, &dir, true));
    assert_ne!(
        code(&test.dispatch("ssm.test", Some(&json!({"action": "cancel"})))),
        "unknown_call"
    );
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// `claims.list`: inputs with what each passes on and whether the stick is plugged in,
/// outputs, an Xbox pad with no claim table, a damaged file apart, and the check ask.
#[test]
fn claims_list_shows_inputs_outputs_xbox_damaged_and_answers_a_check() {
    let (engine, dir) = behaviour_engine("claims-list", KEY_LOOPBACK);
    // The test builds damaged module folders on purpose.
    engine.rules_off();
    let xbox = dir.join("modules").join("Xbox 360 Controller");
    fs::create_dir_all(&xbox).unwrap();
    fs::write(
        xbox.join("module.json"),
        r#"{"device": "Xbox 360 Controller", "direction": "dest", "claim": {"buttons": [1]}}"#,
    )
    .unwrap();
    let broken = dir.join("modules").join("Broken Stick");
    fs::create_dir_all(&broken).unwrap();
    fs::write(broken.join("module.json"), "{oops").unwrap();
    let api = api_of(parts_in(&engine, &dir, true));
    let all = api.dispatch("claims.list", None);
    let all = result(&all);
    let stick = all["inputs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["device"] == json!("Test Stick"))
        .unwrap();
    assert_eq!(stick["plugged"], json!(true), "{all}");
    assert_eq!(stick["claims"]["axes"], json!([1, 2, 3, 4, 5, 6, 7, 8]));
    let vjoy = all["outputs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["vjoy"] == json!(1))
        .unwrap();
    assert_eq!(vjoy["claims"]["hats"], json!([1, 2, 3, 4]));
    assert_eq!(all["xbox"][0]["claims"], Value::Null);
    assert_eq!(all["damaged"][0]["slug"], json!("Broken Stick"));
    let outputs = api.dispatch("claims.list", Some(&json!({"kind": "output"})));
    assert!(result(&outputs).get("inputs").is_none());
    let one = api.dispatch(
        "claims.list",
        Some(&json!({"device": "test stick", "check": {"device": "Test Stick", "type": "axis", "id": 3}})),
    );
    assert_eq!(result(&one)["check"]["claimed"], json!(true), "{one}");
    assert_eq!(result(&one)["check"]["by"], json!("file"));
    let no = api.dispatch(
        "claims.list",
        Some(&json!({"check": {"device": "Test Stick", "type": "axis", "id": 9}})),
    );
    assert_eq!(result(&no)["check"]["claimed"], json!(false), "{no}");
    assert_eq!(result(&no)["check"]["by"], json!("not claimed"));
    let bad = api.dispatch("claims.list", Some(&json!({"device": "nobody"})));
    assert_eq!(code(&bad), "not_found");
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// `module.set` writes through the store as Module Setup's Save does (one write, one
/// History entry, "Configure Module"), replaces, adds and removes ids, names claimed
/// inputs, and refuses an input the stick lacks, an unclaimed name, an Xbox pad, a damaged
/// file and a device Module Setup is editing.
#[test]
fn module_set_changes_a_claim_through_the_store_and_refuses_what_it_must() {
    let (engine, dir) = behaviour_engine("module-set", KEY_LOOPBACK);
    // The test builds damaged module folders on purpose.
    engine.rules_off();
    let store = Arc::new(DiskStore::default());
    let mut parts = parts_in(&engine, &dir, true);
    parts.store = Some(Arc::clone(&store) as Arc<dyn ModuleStoreOwner>);
    let api = api_of(parts);
    let set = |args: Value| api.dispatch("module.set", Some(&args));
    let first = set(json!({"device": "Test Stick", "claims": {"axes": [1, 2]}}));
    assert_eq!(result(&first)["claims"]["axes"], json!([1, 2]), "{first}");
    assert_eq!(result(&first)["history"], json!("recorded"));
    assert_eq!(lock(&store.who).as_slice(), [WHO.to_owned()], "one write");
    let written = read_doc(&test_stick(&dir)).unwrap();
    assert_eq!(written["claim"]["axes"], json!([1, 2]));
    assert_eq!(
        written["claim"]["buttons"].as_array().unwrap().len(),
        128,
        "a kind left out stays"
    );
    let added = set(json!({"device": "Test Stick", "mode": "add", "claims": {"axes": [6]}}));
    assert_eq!(
        result(&added)["claims"]["axes"],
        json!([1, 2, 6]),
        "{added}"
    );
    let removed = set(json!({"device": "Test Stick", "mode": "remove", "claims": {"axes": [1]}}));
    assert_eq!(
        result(&removed)["claims"]["axes"],
        json!([2, 6]),
        "{removed}"
    );
    let named = set(json!({"device": "Test Stick", "names": {"axis:2": "Roll"}}));
    assert_eq!(result(&named)["names"]["axis:2"], json!("Roll"), "{named}");
    let cleared = set(json!({"device": "Test Stick", "names": {"axis:2": ""}}));
    assert_eq!(result(&cleared)["names"], json!({}), "{cleared}");
    let unclaimed = set(json!({"device": "Test Stick", "names": {"axis:8": "Gone"}}));
    assert_eq!(code(&unclaimed), "bad_args", "{unclaimed}");
    let missing = set(json!({"device": "Test Stick", "claims": {"axes": [99]}}));
    assert_eq!(code(&missing), "bad_args", "{missing}");
    let nothing = set(json!({"device": "Test Stick"}));
    assert_eq!(code(&nothing), "bad_args", "{nothing}");
    assert_eq!(
        code(&set(json!({"device": "nobody", "claims": {"axes": [1]}}))),
        "not_found"
    );
    // Xbox pad, damaged file.
    let xbox = dir.join("modules").join("Xbox 360 Controller");
    fs::create_dir_all(&xbox).unwrap();
    fs::write(
        xbox.join("module.json"),
        r#"{"device": "Xbox 360 Controller"}"#,
    )
    .unwrap();
    let on_xbox = set(json!({"device": "Xbox 360 Controller", "claims": {"buttons": [1]}}));
    assert_eq!(code(&on_xbox), "refused", "{on_xbox}");
    let broken = dir.join("modules").join("Broken Stick");
    fs::create_dir_all(&broken).unwrap();
    fs::write(broken.join("module.json"), "{oops").unwrap();
    let on_broken = set(json!({"device": "Broken Stick", "claims": {"axes": [1]}}));
    assert_eq!(code(&on_broken), "refused", "{on_broken}");
    assert_eq!(
        fs::read_to_string(broken.join("module.json")).unwrap(),
        "{oops"
    );
    // Module Setup is editing the device.
    let module = read_modules(&dir.join("modules"))
        .into_iter()
        .find(|m| m.name == "Test Stick")
        .unwrap();
    let edit = dir
        .join("modules")
        .join("cache")
        .join("edit-setup")
        .join(key_dir(&module.folder_id));
    fs::create_dir_all(&edit).unwrap();
    fs::write(edit.join("state.json"), "{}").unwrap();
    let busy = set(json!({"device": "Test Stick", "claims": {"axes": [1]}}));
    assert_eq!(code(&busy), "busy", "{busy}");
    assert_eq!(lock(&store.who).len(), 5, "the refused calls wrote nothing");
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// A Calibration window backend over one stick with axes 1 and 2, noting its writes.
struct FakeCalibration {
    writes: Mutex<Vec<Vec<(u32, Curve)>>>,
    reloads: Mutex<Vec<(String, u32)>>,
    fail: Mutex<bool>,
}

impl CalibrationBackend for FakeCalibration {
    fn modules(&self) -> Vec<ModuleRow> {
        vec![ModuleRow {
            name: "Test Stick".into(),
            slug: "Test Stick".into(),
            key: "Test Stick".into(),
            guid: "{7E570001-0001-7E57-7E57-000000000001}".into(),
            path: String::new(),
            rebind: false,
        }]
    }
    fn device_id_key(&self, _name: &str, _guid: &str) -> String {
        String::new()
    }
    fn open(&self, _slug: &str) -> Option<DeviceInfo> {
        Some(DeviceInfo {
            guid: "{7E570001-0001-7E57-7E57-000000000001}".into(),
            axes: vec![
                AxisInfo {
                    axis_id: 1,
                    label: "X Axis".into(),
                },
                AxisInfo {
                    axis_id: 2,
                    label: "Y Axis".into(),
                },
            ],
        })
    }
    fn claimed_axes(&self, _slug: &str) -> Option<Vec<u32>> {
        Some(vec![1])
    }
    fn saved_curve(&self, _slug: &str, _guid: &str, _axis: u32) -> Curve {
        Curve::default()
    }
    fn write_axes(&self, _slug: &str, axes: &[(u32, Curve)]) -> bool {
        if *lock(&self.fail) {
            return false;
        }
        lock(&self.writes).push(axes.to_vec());
        true
    }
    fn reload_calibration(&self, guid: &str, axis: u32) {
        lock(&self.reloads).push((guid.to_owned(), axis));
    }
    fn module_file_path(&self, _slug: &str) -> String {
        String::new()
    }
    fn log(&self, _message: &str) {}
}

/// `calibration.get` / `set` / `save`: a bad curve is refused with the window's words,
/// `set` stages (shown by `get`), `save` writes everything staged in ONE write and applies
/// each axis, `set` with `save: true` does both, and a failed write keeps the staged curve.
#[test]
fn calibration_stages_validates_and_saves_in_one_write() {
    let (engine, dir) = behaviour_engine("calibration", KEY_LOOPBACK);
    let backend = Arc::new(FakeCalibration {
        writes: Mutex::new(Vec::new()),
        reloads: Mutex::new(Vec::new()),
        fail: Mutex::new(false),
    });
    let mut parts = parts_in(&engine, &dir, true);
    parts.calibration = Some(Arc::clone(&backend) as Arc<dyn CalibrationBackend>);
    let api = api_of(parts);
    let got = api.dispatch("calibration.get", Some(&json!({"device": "Test Stick"})));
    let axes = result(&got)["axes"].as_array().unwrap().clone();
    assert_eq!(axes.len(), 2, "{got}");
    assert_eq!(axes[0]["claimed"], json!(true));
    assert_eq!(axes[1]["claimed"], json!(false));
    assert_eq!(axes[0]["saved"], json!(false), "the file has no curve");
    let bad = api.dispatch(
        "calibration.set",
        Some(&json!({"device": "Test Stick", "axis": 1, "low": 500, "high": 100})),
    );
    assert_eq!(code(&bad), "refused", "{bad}");
    assert!(
        bad.to_string()
            .contains("lowest value is above the highest"),
        "{bad}"
    );
    let outside = api.dispatch(
        "calibration.set",
        Some(&json!({"device": "Test Stick", "axis": 1, "low": -10, "high": 10, "center_low": 20, "center_high": 30})),
    );
    assert_eq!(code(&outside), "refused", "{outside}");
    let wrong_axis = api.dispatch(
        "calibration.set",
        Some(&json!({"device": "Test Stick", "axis": 7, "low": -10, "high": 10})),
    );
    assert_eq!(code(&wrong_axis), "bad_args", "{wrong_axis}");
    let huge = api.dispatch(
        "calibration.set",
        Some(&json!({"device": "Test Stick", "axis": 1, "low": -10, "high": 9_999_999_999_i64})),
    );
    assert_eq!(code(&huge), "bad_args", "{huge}");
    let nothing = api.dispatch("calibration.save", Some(&json!({"device": "Test Stick"})));
    assert_eq!(code(&nothing), "bad_args", "{nothing}");
    for axis in [1, 2] {
        let staged = api.dispatch(
            "calibration.set",
            Some(&json!({"device": "Test Stick", "axis": axis, "low": -100, "high": 100, "center_low": -5, "center_high": 5})),
        );
        assert_eq!(result(&staged)["saved"], json!(false), "{staged}");
    }
    assert!(lock(&backend.writes).is_empty(), "set only stages");
    let shown = api.dispatch(
        "calibration.get",
        Some(&json!({"device": "Test Stick", "axis": 2})),
    );
    assert_eq!(
        result(&shown)["axes"][0]["staged"]["high"],
        json!(100),
        "{shown}"
    );
    *lock(&backend.fail) = true;
    let failed = api.dispatch("calibration.save", Some(&json!({"device": "Test Stick"})));
    assert_eq!(code(&failed), "failed", "{failed}");
    *lock(&backend.fail) = false;
    let saved = api.dispatch("calibration.save", Some(&json!({"device": "Test Stick"})));
    assert_eq!(result(&saved)["saved"], json!([1, 2]), "{saved}");
    assert_eq!(lock(&backend.writes).len(), 1, "both axes in one write");
    assert_eq!(lock(&backend.writes)[0].len(), 2);
    assert_eq!(lock(&backend.reloads).len(), 2, "each axis applied at once");
    let both = api.dispatch(
        "calibration.set",
        Some(&json!({"device": "Test Stick", "axis": 1, "low": -50, "high": 50, "with_center": false, "save": true})),
    );
    assert_eq!(result(&both)["saved"], json!(true), "{both}");
    assert_eq!(lock(&backend.writes).len(), 2);
    assert!(!lock(&backend.writes)[1][0].1.with_center);
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// A HidHide another program holds open: no read works, error 5.
struct HeldHidHide;

impl HidHide for HeldHidHide {
    fn driver_present(&self) -> bool {
        false
    }
    fn active(&self) -> bool {
        false
    }
    fn set_active(&self, _on: bool) -> bool {
        false
    }
    fn inverse(&self) -> bool {
        false
    }
    fn set_inverse(&self, _on: bool) -> bool {
        false
    }
    fn blacklist(&self) -> Vec<String> {
        Vec::new()
    }
    fn set_blacklist(&self, _ids: &[String]) -> bool {
        false
    }
    fn whitelist(&self) -> Vec<String> {
        Vec::new()
    }
    fn set_whitelist(&self, _paths: &[String]) -> bool {
        false
    }
    fn read_state(&self) -> Option<HidHideState> {
        None
    }
    fn last_error(&self) -> String {
        "in use by another program (HidHide window open)".into()
    }
    fn last_open_error(&self) -> i32 {
        ERROR_ACCESS_DENIED
    }
    fn in_use_once(&self) -> bool {
        false
    }
    fn gremlin_exe(&self) -> String {
        String::new()
    }
    fn full_image_name(&self, _path: &str) -> String {
        String::new()
    }
    fn driver_version(&self) -> String {
        String::new()
    }
    fn add_session_blacklist(&self, _ids: &[String]) -> bool {
        false
    }
    fn clear_session_blacklist(&self) -> bool {
        false
    }
    fn list_hid_devices(&self, _gaming_only: bool) -> Vec<HidDevice> {
        Vec::new()
    }
}

/// `hidhide.state` reads the driver and the saved setup and changes neither: the driver
/// fake sees only reads. A held driver says `in_use`, a missing one `installed: false`.
#[test]
fn hidhide_state_reads_the_driver_and_the_saved_setup_only() {
    let (engine, dir) = behaviour_engine("hidhide-state", KEY_LOOPBACK);
    let config = config_in(&dir);
    for (name, text) in [
        ("cloak", "on"),
        ("list-mode", "block"),
        ("managed", "yes"),
        ("hidden-devices", r#"["HID\\VID_1&PID_2\\3"]"#),
        ("games", r#"[{"name": "Sim", "path": "C:\\Sim\\sim.exe"}]"#),
    ] {
        config
            .register(
                "display",
                "hidhide",
                name,
                PropertyType::String,
                Setting::Text(text.to_owned()),
                "",
                Map::new(),
                false,
            )
            .unwrap();
    }
    let driver = Arc::new(FakeHidHide::new());
    assert!(driver.set_active(true));
    assert!(driver.set_whitelist(&["C:\\Sim\\sim.exe".to_owned()]));
    driver.set_hid_devices(vec![HidDevice {
        instance_id: "HID\\VID_1&PID_2\\3".into(),
        instance_ids: vec!["HID\\VID_1&PID_2\\3".into()],
        gaming_ids: None,
        name: "Test Stick".into(),
        can_hide: true,
        photo: String::new(),
        gaming: true,
        open_denied: false,
    }]);
    assert!(driver.set_blacklist(&["HID\\VID_1&PID_2\\3".to_owned()]));
    let before = driver.calls().len();
    let mut parts = Parts::program(
        Arc::clone(&engine),
        None,
        None,
        Arc::clone(&config) as Arc<dyn ConfigOwner>,
        true,
    );
    parts.hidhide = Some(Arc::clone(&driver) as Arc<dyn HidHide>);
    let api = api_of(parts);
    let state = api.dispatch("hidhide.state", Some(&json!({"devices": true})));
    let state = result(&state);
    assert_eq!(state["installed"], json!(true), "{state}");
    assert_eq!(state["in_use"], json!(false));
    assert_eq!(state["cloak"], json!({"driver": true, "saved": true}));
    assert_eq!(state["mode"], json!({"driver": "allow", "saved": "block"}));
    assert_eq!(state["controls_hidhide"], json!(true));
    assert_eq!(state["programs"]["saved"][0]["name"], json!("Sim"));
    assert_eq!(state["programs"]["driver"], json!(["C:\\Sim\\sim.exe"]));
    assert_eq!(state["hidden"]["driver"], json!(["HID\\VID_1&PID_2\\3"]));
    assert_eq!(state["hid_devices"][0]["hidden"], json!(true));
    let calls = driver.calls();
    assert!(
        calls[before..]
            .iter()
            .all(|c| !c.starts_with("set_") && !c.contains("blacklist(")),
        "the read changed nothing: {calls:?}"
    );
    assert_eq!(
        api.dispatch("hidhide.set", None)["code"],
        json!("unknown_call")
    );
    driver.set_present(false);
    let missing = api.dispatch("hidhide.state", None);
    assert_eq!(result(&missing)["installed"], json!(false), "{missing}");
    let mut held = parts_in(&engine, &dir, true);
    held.hidhide = Some(Arc::new(HeldHidHide));
    let held = api_of(held).dispatch("hidhide.state", None);
    assert_eq!(result(&held)["in_use"], json!(true), "{held}");
    assert_eq!(result(&held)["installed"], json!(true));
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// M14: `hidhide.state` reads the driver only inside the program's own HidHide lock; while
/// a check of the watch holds it the call answers `busy` and the driver is not opened (the
/// old code opened it at once, a second opener on a one-opener driver).
#[test]
fn hidhide_state_takes_the_programs_own_lock() {
    let (engine, dir) = behaviour_engine("hidhide-lock", KEY_LOOPBACK);
    let driver = Arc::new(FakeHidHide::new());
    let make = |lock: HidHideExclusive| {
        let mut parts = parts_in(&engine, &dir, true);
        parts.hidhide = Some(Arc::clone(&driver) as Arc<dyn HidHide>);
        parts.hidhide_lock = Some(lock);
        api_of(parts)
    };
    let held = make(Arc::new(|_read: &mut dyn FnMut()| false));
    let before = driver.calls().len();
    let busy = held.dispatch("hidhide.state", None);
    assert_eq!(code(&busy), "busy", "{busy}");
    assert_eq!(driver.calls().len(), before, "the driver was not opened");
    let inside = Arc::new(Mutex::new(false));
    let free = {
        let inside = Arc::clone(&inside);
        make(Arc::new(move |read: &mut dyn FnMut()| {
            *lock(&inside) = true;
            read();
            true
        }))
    };
    let ok = free.dispatch("hidhide.state", None);
    assert_eq!(result(&ok)["installed"], json!(true), "{ok}");
    assert!(*lock(&inside), "the read ran inside the lock");
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// S101: a saved setting that can't be read as a list is told in `settings_error`
/// (the old answer showed it as empty with no word of why).
#[test]
fn hidhide_state_says_when_a_saved_setting_is_unreadable() {
    let (engine, dir) = behaviour_engine("hidhide-settings", KEY_LOOPBACK);
    let config = config_in(&dir);
    config
        .register(
            "display",
            "hidhide",
            "games",
            PropertyType::String,
            Setting::Text("not a list".to_owned()),
            "",
            Map::new(),
            false,
        )
        .unwrap();
    let mut parts = Parts::program(
        Arc::clone(&engine),
        None,
        None,
        Arc::clone(&config) as Arc<dyn ConfigOwner>,
        true,
    );
    parts.hidhide = Some(Arc::new(FakeHidHide::new()) as Arc<dyn HidHide>);
    parts.hidhide_lock = Some(Arc::new(|read: &mut dyn FnMut()| {
        read();
        true
    }));
    let api = api_of(parts);
    let state = api.dispatch("hidhide.state", None);
    let error = result(&state)["settings_error"]
        .as_str()
        .unwrap_or_default();
    assert!(error.contains("games"), "{state}");
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// `module.set` refuses a claim the vJoy driver doesn't give the device.
#[test]
fn a_claim_past_the_vjoy_driver_is_named() {
    let limits = Limits {
        axes: BTreeSet::from([1, 2]),
        buttons: BTreeSet::from([1, 2, 3]),
        hats: BTreeSet::from([1]),
    };
    assert_eq!(
        beyond_driver(&limits, &Some(vec![1, 2]), &None, &None),
        None
    );
    assert!(beyond_driver(&limits, &Some(vec![1, 3]), &None, &None)
        .unwrap()
        .contains("axis 3"));
    assert!(beyond_driver(&limits, &None, &Some(vec![4]), &None)
        .unwrap()
        .contains("button 4"));
    assert!(beyond_driver(&limits, &None, &None, &Some(vec![2]))
        .unwrap()
        .contains("hat 2"));
}

/// `ssm.status` reads; `ssm.test` needs the mode on, counts down on `start`, stops on
/// `cancel` and runs the sequence on `now`, all over the fakes.
#[test]
fn ssm_status_reads_and_ssm_test_runs_the_fake_sequence() {
    let (engine, dir) = behaviour_engine("ssm-calls", KEY_LOOPBACK);
    let api = api_of(parts_in(&engine, &dir, true));
    let status = api.dispatch("ssm.status", None);
    let status = result(&status);
    assert_eq!(status["running"], json!(false), "{status}");
    assert_eq!(status["layer"], json!("fake"));
    assert_eq!(status["settings"]["enabled"], json!(false));
    assert!(status["status"].is_object());
    // S103: the Device Helper and the devices still switched off are part of the answer.
    assert_eq!(status["helper"]["running"], json!(false), "{status}");
    assert!(status["helper"]["problem"].is_string());
    assert_eq!(status["devices"]["pending_off"], json!(0));
    let off = api.dispatch("ssm.test", Some(&json!({"action": "start"})));
    assert_eq!(code(&off), "refused", "{off}");
    // The refusal names the route that works (the window's switch), never option.set.
    let text = off["error"].to_string();
    assert!(
        text.contains("window.click") && !text.contains("option.set global"),
        "{off}"
    );
    engine.screen_saver().mode().apply(&SsmSettings {
        enabled: true,
        ..SsmSettings::default()
    });
    let started = api.dispatch("ssm.test", Some(&json!({"action": "start", "seconds": 30})));
    assert_eq!(result(&started)["started"], json!(true), "{started}");
    let left = result(&started)["test_remaining_s"].as_u64().unwrap();
    assert!((1..=30).contains(&left), "{left}");
    let cancelled = api.dispatch("ssm.test", Some(&json!({"action": "cancel"})));
    assert_eq!(
        result(&cancelled)["test_remaining_s"],
        json!(0),
        "{cancelled}"
    );
    let now = api.dispatch("ssm.test", Some(&json!({"action": "now", "tick": true})));
    assert_eq!(result(&now)["action"], json!("now"), "{now}");
    let bad = api.dispatch("ssm.test", Some(&json!({"action": "explode"})));
    assert_ne!(bad["ok"], json!(true), "{bad}");
    // Outside test mode the call does not exist.
    let normal = api_of(parts_in(&engine, &dir, false));
    assert_eq!(
        code(&normal.dispatch("ssm.test", Some(&json!({"action": "now"})))),
        "unknown_call"
    );
    assert_eq!(normal.dispatch("ssm.status", None)["ok"], json!(true));
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// Waits (bounded, 3 s) for the input path to have handled a driver event.
fn wait_for(engine: &Engine, check: impl Fn() -> bool) -> bool {
    for _ in 0..120 {
        if check() {
            return true;
        }
        engine.settle_input(Duration::from_millis(50));
        gremlin_core::sync::Event::new().wait_timeout(Duration::from_millis(25));
    }
    check()
}

/// The program's test mode built as `main` builds it, with its device list.
fn runtime_engine(tag: &str) -> (crate::runtime::Runtime, Arc<Engine>, PathBuf) {
    use gremlin_core::notices::{hub::Hub, MainThread, NoticeHub};
    let dir =
        std::env::temp_dir().join(format!("gremlin-app-devcalls-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let main = Arc::new(crate::runtime::main_jobs::MainJobs::default());
    let hub: Arc<dyn NoticeHub> = Arc::new(Hub::new(Arc::clone(&main) as Arc<dyn MainThread>));
    let runtime = crate::runtime::Runtime::build_test_mode(
        crate::runtime::TestInputs {
            clock: Arc::new(SystemClock),
            config: config_in(&dir),
            notices: hub,
            main,
        },
        &crate::runtime::Options {
            user_folder: dir.clone(),
            folders: None,
            version: "test".to_owned(),
        },
    )
    .unwrap();
    let engine = Arc::clone(runtime.engine().unwrap());
    (runtime, engine, dir)
}

/// `devices.info` lists the device list's rows (ids as four hex digits, the vJoy number,
/// no joystick id) and `devices.rescan` reads the list again at once: after the stick is
/// unplugged the answer already lacks it (no 0.2 s wait) and `devices.info` agrees; a
/// plug-in comes back the same way.
#[test]
fn devices_info_lists_and_devices_rescan_reads_the_list_again_at_once() {
    use gremlin_drivers::events::{DEVICE_CONNECTED, DEVICE_DISCONNECTED};
    let (runtime, engine, dir) = runtime_engine("info-rescan");
    let api = api_of(Parts::program(
        Arc::clone(&engine),
        runtime.devices().cloned(),
        Some(dir.join("modules")),
        config_in(&dir) as Arc<dyn ConfigOwner>,
        true,
    ));
    let info = api.dispatch("devices.info", Some(&json!({"device": "Test Stick"})));
    let stick = result(&info)["devices"][0].clone();
    assert_eq!(stick["name"], json!("Test Stick"), "{info}");
    assert_eq!(stick["vid"].as_str().unwrap().len(), 4);
    assert_eq!(stick["joystick_id"], Value::Null);
    assert_eq!(stick["plugged"], json!(true));
    assert!(stick["axes"].as_u64().unwrap() >= 1);
    let all = api.dispatch("devices.info", None);
    assert!(
        result(&all)["devices"].as_array().unwrap().len() >= 2,
        "{all}"
    );
    assert_eq!(
        code(&api.dispatch("devices.info", Some(&json!({"device": "nobody"})))),
        "not_found"
    );
    let index = engine
        .test_fakes()
        .source
        .devices()
        .into_iter()
        .position(|d| d.device_guid == gremlin_drivers::fakes::stick_guid())
        .unwrap();
    assert!(engine
        .test_fakes()
        .source
        .send_device_change(index, DEVICE_DISCONNECTED));
    assert!(wait_for(&engine, || engine
        .device_context()
        .sticks
        .is_empty()));
    let gone = api.dispatch("devices.rescan", Some(&json!({"settle": true})));
    let gone = result(&gone);
    assert!(
        gone["after"].as_u64().unwrap() <= gone["before"].as_u64().unwrap(),
        "{gone}"
    );
    let after = api.dispatch("devices.info", Some(&json!({"device": "Test Stick"})));
    assert_eq!(code(&after), "not_found", "unplugged: {after}");
    assert!(engine
        .test_fakes()
        .source
        .send_device_change(index, DEVICE_CONNECTED));
    assert!(wait_for(&engine, || !engine
        .device_context()
        .sticks
        .is_empty()));
    let back = api.dispatch("devices.rescan", None);
    assert!(result(&back)["after"].as_u64().unwrap() >= 1, "{back}");
    let again = api.dispatch("devices.info", Some(&json!({"device": "Test Stick"})));
    assert_eq!(
        result(&again)["devices"][0]["name"],
        json!("Test Stick"),
        "{again}"
    );
    runtime.shutdown(Duration::from_secs(2));
    let _ = fs::remove_dir_all(&dir);
}
