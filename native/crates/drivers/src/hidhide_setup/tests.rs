// SPDX-License-Identifier: GPL-3.0-only

//! Golden tests against `test/golden_files/hidhide_setup_expected.json` (made by today's
//! saved answers, kept by hand): the options, the saved setup's readers and
//! writers, forgetting devices, and `apply_on_start` / `apply_saved_list` over a scripted
//! driver, a dict-backed settings store and a recording log. No driver is touched.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Mutex;

use serde_json::Value;

use super::*;
use crate::hidhide::{HidDevice, HidHideState};

fn golden() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/hidhide_setup_expected.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("golden file")).expect("valid JSON")
}

fn s(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| a.iter().map(s).collect())
        .unwrap_or_default()
}

// ------------------------------------------------------------------ fakes

#[derive(Default)]
struct FakeSettings {
    data: RefCell<BTreeMap<String, SettingValue>>,
    registered: RefCell<Vec<OptionSpec>>,
    fail_register: bool,
    fail_set: RefCell<bool>,
}

fn key(section: &str, group: &str, name: &str) -> String {
    format!("{section}|{group}|{name}")
}

impl Settings for FakeSettings {
    fn register(&self, option: &OptionSpec) -> Result<(), String> {
        if self.fail_register {
            return Err("register boom".into());
        }
        self.registered.borrow_mut().push(option.clone());
        self.data
            .borrow_mut()
            .entry(key(option.section, option.group, option.name))
            .or_insert_with(|| option.default.clone());
        Ok(())
    }
    fn get(&self, section: &str, group: &str, name: &str) -> Result<SettingValue, String> {
        self.data
            .borrow()
            .get(&key(section, group, name))
            .cloned()
            .ok_or_else(|| "missing".to_owned())
    }
    fn set(
        &self,
        section: &str,
        group: &str,
        name: &str,
        value: SettingValue,
    ) -> Result<(), String> {
        if *self.fail_set.borrow() {
            return Err("disk full".into());
        }
        self.data
            .borrow_mut()
            .insert(key(section, group, name), value);
        Ok(())
    }
}

#[derive(Default)]
struct FakeEnv {
    log: RefCell<Vec<(String, String)>>,
    link: bool,
    link_fails: bool,
    link_calls: RefCell<Vec<Vec<String>>>,
}

impl SetupEnv for FakeEnv {
    fn hh_log(&self, text: &str, level: Level) {
        self.log
            .borrow_mut()
            .push((level.name().to_owned(), text.to_owned()));
    }
    fn log_exception(&self, text: &str) {
        self.log
            .borrow_mut()
            .push(("ERROR".to_owned(), text.to_owned()));
    }
    fn tester_link(&self) -> bool {
        self.link
    }
    fn tester_hidhide_changed(&self, what: &str) -> Result<(), String> {
        self.link_calls
            .borrow_mut()
            .push(vec!["hidhide_changed".into(), what.into()]);
        if self.link_fails {
            Err("link boom".into())
        } else {
            Ok(())
        }
    }
    fn tester_record_change(&self, what: &str) -> Result<(), String> {
        self.link_calls
            .borrow_mut()
            .push(vec!["record_hidhide_change".into(), what.into()]);
        if self.link_fails {
            Err("link boom".into())
        } else {
            Ok(())
        }
    }
}

/// A scripted driver that records its calls as the old program's fake did.
struct FakeDriver {
    present: bool,
    inverse: Mutex<bool>,
    active: Mutex<bool>,
    set_inverse_fails: bool,
    gremlin: String,
    images: BTreeMap<String, String>,
    calls: Mutex<Vec<Value>>,
}

impl FakeDriver {
    fn from_spec(spec: &Value) -> Self {
        Self {
            present: spec.get("present").and_then(Value::as_bool).unwrap_or(true),
            inverse: Mutex::new(
                spec.get("inverse")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            ),
            active: Mutex::new(spec.get("active").and_then(Value::as_bool).unwrap_or(false)),
            set_inverse_fails: spec.get("set_inverse_fails").and_then(Value::as_bool) == Some(true),
            gremlin: spec
                .get("gremlin_exe")
                .map_or_else(|| r"C:\gremlin\Gremlin.exe".to_owned(), s),
            images: spec
                .get("images")
                .and_then(Value::as_object)
                .map(|o| o.iter().map(|(k, v)| (k.clone(), s(v))).collect())
                .unwrap_or_default(),
            calls: Mutex::new(Vec::new()),
        }
    }
    fn note(&self, call: Value) {
        self.calls.lock().expect("lock").push(call);
    }
}

impl HidHide for FakeDriver {
    fn driver_present(&self) -> bool {
        self.note(serde_json::json!(["driver_present"]));
        self.present
    }
    fn active(&self) -> bool {
        self.note(serde_json::json!(["get_active"]));
        *self.active.lock().expect("lock")
    }
    fn set_active(&self, on: bool) -> bool {
        self.note(serde_json::json!(["set_active", on]));
        *self.active.lock().expect("lock") = on;
        true
    }
    fn inverse(&self) -> bool {
        self.note(serde_json::json!(["get_inverse"]));
        *self.inverse.lock().expect("lock")
    }
    fn set_inverse(&self, on: bool) -> bool {
        self.note(serde_json::json!(["set_inverse", on]));
        if self.set_inverse_fails {
            return false;
        }
        *self.inverse.lock().expect("lock") = on;
        true
    }
    fn blacklist(&self) -> Vec<String> {
        Vec::new()
    }
    fn set_blacklist(&self, ids: &[String]) -> bool {
        self.note(serde_json::json!(["set_blacklist", ids]));
        true
    }
    fn whitelist(&self) -> Vec<String> {
        Vec::new()
    }
    fn set_whitelist(&self, paths: &[String]) -> bool {
        self.note(serde_json::json!(["set_whitelist", paths]));
        true
    }
    fn read_state(&self) -> Option<HidHideState> {
        None
    }
    fn last_error(&self) -> String {
        String::new()
    }
    fn last_open_error(&self) -> i32 {
        0
    }
    fn in_use_once(&self) -> bool {
        false
    }
    fn gremlin_exe(&self) -> String {
        self.note(serde_json::json!(["gremlin_exe"]));
        self.gremlin.clone()
    }
    fn full_image_name(&self, path: &str) -> String {
        self.note(serde_json::json!(["full_image_name", path]));
        self.images.get(path).cloned().unwrap_or_default()
    }
    fn driver_version(&self) -> String {
        String::new()
    }
    fn add_session_blacklist(&self, _ids: &[String]) -> bool {
        true
    }
    fn clear_session_blacklist(&self) -> bool {
        true
    }
    fn list_hid_devices(&self, _gaming_only: bool) -> Vec<HidDevice> {
        Vec::new()
    }
}

fn setting_of(v: &Value) -> SettingValue {
    match v {
        Value::Bool(b) => SettingValue::Bool(*b),
        Value::Number(n) => SettingValue::Int(n.as_i64().expect("int")),
        other => SettingValue::Text(s(other)),
    }
}

/// A fresh settings store with every option registered, then `data` written over it.
fn fresh(data: &serde_json::Map<String, Value>) -> (FakeSettings, FakeEnv) {
    let settings = FakeSettings::default();
    let env = FakeEnv::default();
    {
        let driver = FakeDriver::from_spec(&Value::Null);
        let setup = Setup::new(&settings, &driver, &env);
        setup.ensure_options();
    }
    settings.registered.borrow_mut().clear();
    env.log.borrow_mut().clear();
    for (k, v) in data {
        settings.data.borrow_mut().insert(k.clone(), setting_of(v));
    }
    (settings, env)
}

fn no_data() -> serde_json::Map<String, Value> {
    serde_json::Map::new()
}

fn one(key: &str, value: Value) -> serde_json::Map<String, Value> {
    let mut m = serde_json::Map::new();
    m.insert(key.to_owned(), value);
    m
}

fn config_json(settings: &FakeSettings) -> Value {
    let mut map = serde_json::Map::new();
    for (k, v) in settings.data.borrow().iter() {
        map.insert(
            k.clone(),
            match v {
                SettingValue::Text(t) => Value::from(t.as_str()),
                SettingValue::Int(i) => Value::from(*i),
                SettingValue::Bool(b) => Value::from(*b),
            },
        );
    }
    Value::Object(map)
}

fn log_pairs(v: &Value) -> Vec<(String, String)> {
    v.as_array()
        .expect("log")
        .iter()
        .map(|l| (s(&l[0]), s(&l[1])))
        .collect()
}

fn with_setup<T>(settings: &FakeSettings, env: &FakeEnv, f: impl FnOnce(&Setup<'_>) -> T) -> T {
    let driver = FakeDriver::from_spec(&Value::Null);
    f(&Setup::new(settings, &driver, env))
}

// ------------------------------------------------------------------ tests

#[test]
fn the_options_match_python() {
    let g = golden();
    let want = g["options"].as_array().expect("options");
    let got = options();
    assert_eq!(got.len(), want.len());
    for (opt, w) in got.iter().zip(want) {
        assert_eq!(opt.section, s(&w[0]));
        assert_eq!(opt.group, s(&w[1]));
        assert_eq!(opt.name, s(&w[2]));
        assert_eq!(opt.type_name(), s(&w[3]));
        assert_eq!(
            match &opt.default {
                SettingValue::Text(t) => Value::from(t.as_str()),
                SettingValue::Int(i) => Value::from(*i),
                SettingValue::Bool(b) => Value::from(*b),
            },
            w[4]
        );
        assert_eq!(opt.description, s(&w[5]));
        let props = w[6].as_object().expect("props");
        match opt.range {
            Some((min, max)) => {
                assert_eq!(props["min"].as_i64(), Some(min));
                assert_eq!(props["max"].as_i64(), Some(max));
            }
            None => assert!(props.is_empty()),
        }
        assert_eq!(w[7].as_bool(), Some(opt.expose));
    }
    // A failing register is logged; the stored defaults are the real ones.
    let settings = FakeSettings {
        fail_register: true,
        ..FakeSettings::default()
    };
    let env = FakeEnv::default();
    with_setup(&settings, &env, |setup| setup.ensure_options());
    assert_eq!(*env.log.borrow(), log_pairs(&g["options_fail_log"]));
    let (settings, _) = fresh(&no_data());
    assert_eq!(config_json(&settings), g["defaults"]);
}

#[test]
fn the_real_config_takes_the_options_and_keeps_what_is_saved() {
    use gremlin_core::clock::SystemClock;
    let dir = std::env::temp_dir().join(format!("gremlin_hhs_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let config = Config::open(
        dir.join("configuration.json"),
        std::sync::Arc::new(SystemClock),
    );
    let env = FakeEnv::default();
    let driver = FakeDriver::from_spec(&Value::Null);
    let setup = Setup::new(&config, &driver, &env);
    setup.ensure_options();
    assert!(env.log.borrow().is_empty(), "{:?}", env.log.borrow());
    setup.save_cloak(true);
    setup.save_list_mode(true);
    setup.save_start(true);
    setup.save_hidden(&["HID\\A".to_owned()]);
    assert_eq!(setup.saved_cloak(), Ok(Some(true)));
    assert_eq!(setup.saved_block_list(), Ok(Some(true)));
    assert_eq!(setup.start_enabled(), Ok(true));
    assert_eq!(setup.saved_hidden(), Ok(Some(vec!["HID\\A".to_owned()])));
    assert_eq!(setup.settings_error(), "");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn games_load_and_save_as_python_does() {
    let g = golden();
    for case in g["load_games"].as_array().expect("cases") {
        let (settings, env) = fresh(&one("display|hidhide|games", case["raw"].clone()));
        let got = with_setup(&settings, &env, |setup| setup.load_games()).expect("games");
        let want: Vec<Game> = case["result"]
            .as_array()
            .expect("rows")
            .iter()
            .map(|r| Game {
                name: s(&r["name"]),
                path: s(&r["path"]),
            })
            .collect();
        assert_eq!(got, want, "{case}");
    }
    for case in g["save_games"].as_array().expect("cases") {
        let rows: Vec<Game> = case["rows"]
            .as_array()
            .expect("rows")
            .iter()
            .map(|r| Game {
                name: s(&r["name"]),
                path: s(&r["path"]),
            })
            .collect();
        let (settings, env) = fresh(&no_data());
        with_setup(&settings, &env, |setup| setup.save_games(&rows));
        let stored = settings
            .get(CFG_SECTION, CFG_GROUP, CFG_GAMES)
            .expect("stored");
        assert_eq!(stored, SettingValue::Text(s(&case["stored"])), "{case}");
        assert_eq!(*env.log.borrow(), log_pairs(&case["log"]), "{case}");
    }
    let (settings, env) = fresh(&no_data());
    *settings.fail_set.borrow_mut() = true;
    let fail = &g["save_fail"];
    with_setup(&settings, &env, |setup| {
        setup.save_games(&[Game {
            name: "A".into(),
            path: r"C:\a.exe".into(),
        }]);
        assert_eq!(setup.settings_error(), s(&fail["error"]));
        setup.clear_settings_error();
        assert_eq!(setup.settings_error(), s(&fail["cleared"]));
    });
    assert_eq!(*env.log.borrow(), log_pairs(&fail["log"]));
}

fn pairs(v: &Value) -> Vec<(String, String)> {
    v.as_object()
        .expect("dict")
        .iter()
        .map(|(k, v)| (k.clone(), s(v)))
        .collect()
}

#[test]
fn photos_and_links_load_and_save_as_python_does() {
    let g = golden();
    for case in g["load_dicts"].as_array().expect("cases") {
        let mut data = no_data();
        data.insert("display|hidhide|photos".into(), case["raw"].clone());
        data.insert("display|hidhide|module-links".into(), case["raw"].clone());
        let (settings, env) = fresh(&data);
        with_setup(&settings, &env, |setup| {
            assert_eq!(
                setup.load_photos().expect("photos"),
                pairs(&case["photos"]),
                "{case}"
            );
            assert_eq!(
                setup.load_links().expect("links"),
                pairs(&case["links"]),
                "{case}"
            );
        });
    }
    for case in g["save_dicts"].as_array().expect("cases") {
        let (settings, env) = fresh(&no_data());
        let rows = pairs(&case["rows"]);
        with_setup(&settings, &env, |setup| {
            setup.save_photos(&rows);
            setup.save_links(&rows);
        });
        assert_eq!(
            settings.get(CFG_SECTION, CFG_GROUP, CFG_PHOTOS),
            Ok(SettingValue::Text(s(&case["photos"])))
        );
        assert_eq!(
            settings.get(CFG_SECTION, CFG_GROUP, CFG_LINKS),
            Ok(SettingValue::Text(s(&case["links"])))
        );
    }
}

#[test]
fn forgetting_devices_matches_python() {
    let g = golden();
    for case in g["forget_devices"].as_array().expect("cases") {
        let mut data = no_data();
        data.insert(
            "display|hidhide|photos".into(),
            Value::from(pyjson::dumps(&case["photos"], &Style::DEFAULT)),
        );
        data.insert(
            "display|hidhide|module-links".into(),
            Value::from(pyjson::dumps(&case["links"], &Style::DEFAULT)),
        );
        let (settings, env) = fresh(&data);
        let gone = strs(&case["gone"]);
        with_setup(&settings, &env, |setup| {
            setup
                .forget_devices(&|label| gone.iter().any(|g| g == label))
                .expect("forget");
        });
        assert_eq!(config_json(&settings), case["config"], "{case}");
        assert_eq!(*env.log.borrow(), log_pairs(&case["log"]), "{case}");
    }
    for case in g["forget_unlisted"].as_array().expect("cases") {
        let mut data = no_data();
        data.insert(
            "display|hidhide|photos".into(),
            Value::from(pyjson::dumps(&case["photos"], &Style::DEFAULT)),
        );
        data.insert(
            "display|hidhide|module-links".into(),
            Value::from(pyjson::dumps(&case["links"], &Style::DEFAULT)),
        );
        let (settings, env) = fresh(&data);
        // `row.get("instanceIds") or [row.get("instanceId")]`.
        let rows: Vec<Vec<String>> = case["rows"]
            .as_array()
            .expect("rows")
            .iter()
            .map(|r| match r.get("instanceIds").and_then(Value::as_array) {
                Some(ids) if !ids.is_empty() => ids.iter().map(s).collect(),
                _ => vec![r.get("instanceId").map(s).unwrap_or_default()],
            })
            .collect();
        with_setup(&settings, &env, |setup| {
            setup.forget_unlisted_photos(&rows).expect("forget");
        });
        assert_eq!(config_json(&settings), case["config"], "{case}");
        assert_eq!(*env.log.borrow(), log_pairs(&case["log"]), "{case}");
    }
}

#[test]
fn the_small_readers_and_writers_match_python() {
    let g = golden();
    for row in g["simple_readers"].as_array().expect("rows") {
        let name = s(&row[0]);
        let raw = row[1].clone();
        let (key, section) = match name.as_str() {
            "saved_block_list" => (CFG_LIST_MODE, CFG_SECTION),
            "saved_cloak" => (CFG_CLOAK, CFG_SECTION),
            "saved_gaming_only" => (CFG_GAMING, CFG_SECTION),
            "hidhide_managed" => (CFG_MANAGED, CFG_SECTION),
            "start_enabled" => (ON_START_NAME, ON_START_SECTION),
            _ => (CFG_HIDDEN, CFG_SECTION),
        };
        let group = if section == ON_START_SECTION {
            ON_START_GROUP
        } else {
            CFG_GROUP
        };
        let (settings, env) = fresh(&one(&format!("{section}|{group}|{key}"), raw));
        with_setup(&settings, &env, |setup| {
            let got: Value = match name.as_str() {
                "saved_block_list" => setup
                    .saved_block_list()
                    .expect("v")
                    .map_or(Value::Null, Value::from),
                "saved_cloak" => setup
                    .saved_cloak()
                    .expect("v")
                    .map_or(Value::Null, Value::from),
                "saved_gaming_only" => Value::from(setup.saved_gaming_only().expect("v")),
                "hidhide_managed" => Value::from(setup.hidhide_managed().expect("v")),
                "start_enabled" => Value::from(setup.start_enabled().expect("v")),
                _ => setup
                    .saved_hidden()
                    .expect("v")
                    .map_or(Value::Null, |list| {
                        Value::Array(list.iter().map(|i| Value::from(i.as_str())).collect())
                    }),
            };
            assert_eq!(got, row[2], "{row}");
        });
    }
    for case in g["writers"].as_array().expect("cases") {
        let (settings, env) = fresh(&no_data());
        let arg = &case["arg"];
        with_setup(&settings, &env, |setup| match s(&case["call"]).as_str() {
            "save_list_mode" => setup.save_list_mode(arg.as_bool().expect("b")),
            "save_cloak" => setup.save_cloak(arg.as_bool().expect("b")),
            "save_start" => setup.save_start(arg.as_bool().expect("b")),
            "save_gaming_only" => setup.save_gaming_only(arg.as_bool().expect("b")),
            "mark_managed" => setup.mark_managed(),
            "clear_managed" => setup.clear_managed(),
            "save_hidden" => setup.save_hidden(&strs(arg)),
            other => panic!("{other}"),
        });
        assert_eq!(config_json(&settings), case["config"], "{case}");
        assert_eq!(*env.log.borrow(), log_pairs(&case["log"]), "{case}");
    }
}

#[test]
fn applying_the_saved_setup_matches_python() {
    let g = golden();
    for which in ["apply_saved_list", "apply_on_start"] {
        let cases = g[which].as_array().expect("cases");
        assert!(cases.len() >= 18, "{which}");
        for case in cases {
            let spec = &case["spec"];
            let mut data = spec
                .get("config")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default();
            if let Some(start) = case["start"].as_bool() {
                data.insert("global|general|hidhide-on-start".into(), Value::from(start));
            }
            let (settings, mut env) = fresh(&data);
            *settings.fail_set.borrow_mut() =
                spec.get("fail_set").and_then(Value::as_bool) == Some(true);
            env.link = spec.get("link").is_none();
            env.link_fails = spec.get("link_fails").and_then(Value::as_bool) == Some(true);
            let driver = FakeDriver::from_spec(spec);
            let setup = Setup::new(&settings, &driver, &env);
            match which {
                "apply_saved_list" => setup.apply_saved_list().expect("apply"),
                _ => setup.apply_on_start().expect("apply"),
            }
            assert_eq!(config_json(&settings), case["config"], "{which} {case}");
            assert_eq!(
                Value::Array(driver.calls.lock().expect("lock").clone()),
                case["driver_calls"],
                "{which} {case}"
            );
            let link: Vec<Vec<String>> = case["link_calls"]
                .as_array()
                .expect("link")
                .iter()
                .map(strs)
                .collect();
            assert_eq!(*env.link_calls.borrow(), link, "{which} {case}");
            assert_eq!(*env.log.borrow(), log_pairs(&case["log"]), "{which} {case}");
            assert_eq!(setup.settings_error(), s(&case["error"]), "{which} {case}");
        }
    }
}

#[test]
fn as_uri_matches_python() {
    let g = golden();
    for row in g["as_uri"].as_array().expect("rows") {
        assert_eq!(as_uri(&s(&row[0])), s(&row[1]), "{row}");
    }
}

// Windows only: the expected `file:///` text and the drive-letter paths are Windows forms.
#[cfg(windows)]
#[test]
fn card_photo_reads_file_urls_and_checks_the_file() {
    let dir = std::env::temp_dir().join(format!("gremlin_hhs_photo_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("photo one.png");
    std::fs::write(&file, b"png").expect("file");
    // The port is Qt's `toLocalFile` in the program; here it maps the one URL this test makes.
    let url = format!(
        "file:///{}",
        file.display()
            .to_string()
            .replace('\\', "/")
            .replace(' ', "%20")
    );
    let shown = file.display().to_string();
    let local_file = |text: &str| {
        assert_eq!(text, url, "only a `file:` text goes to the port");
        shown.clone()
    };
    assert_eq!(card_photo("", &local_file), None);
    assert_eq!(
        card_photo(&dir.join("gone.png").display().to_string(), &local_file),
        Some(String::new())
    );
    let plain = card_photo(&shown, &local_file).expect("plain");
    assert!(
        plain.starts_with("file:///") && plain.ends_with("/photo%20one.png"),
        "{plain}"
    );
    assert_eq!(card_photo(&url, &local_file), Some(plain));
    assert_eq!(file_url(&dir.join("gone.png")), "");
    let _ = std::fs::remove_dir_all(&dir);
}

struct FakeHidSystem {
    parents: BTreeMap<String, String>,
    descriptions: BTreeMap<String, String>,
}

impl HidSystem for FakeHidSystem {
    fn class_instances(&self) -> Vec<String> {
        Vec::new()
    }
    fn probe(&self, _instance: &str) -> Option<crate::hidhide::HidProbe> {
        None
    }
    fn description(&self, instance: &str) -> String {
        self.descriptions.get(instance).cloned().unwrap_or_default()
    }
    fn container_id(&self, _instance: &str) -> String {
        String::new()
    }
    fn parent_instance(&self, instance: &str) -> String {
        self.parents.get(instance).cloned().unwrap_or_default()
    }
}

#[test]
fn reset_rows_match_python() {
    // Made with the Reset Devices golden: `device_reset._rows_from_groups`.
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/device_reset_expected.json"
    );
    let g: Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("golden file")).expect("JSON");
    let case = &g["rows_from_groups"];
    let map = |v: &Value| -> BTreeMap<String, String> {
        v.as_object()
            .expect("map")
            .iter()
            .map(|(k, v)| (k.clone(), s(v)))
            .collect()
    };
    let sys = FakeHidSystem {
        parents: map(&case["parents"]),
        descriptions: map(&case["descriptions"]),
    };
    let groups: Vec<HidDevice> = case["groups"]
        .as_array()
        .expect("groups")
        .iter()
        .map(|g| HidDevice {
            instance_id: s(&g["instanceId"]),
            instance_ids: strs(&g["instanceIds"]),
            gaming_ids: g.get("gamingIds").map(strs),
            name: s(&g["name"]),
            can_hide: true,
            photo: String::new(),
            gaming: true,
            open_denied: false,
        })
        .collect();
    let got = reset_rows(&groups, &sys);
    let want = case["rows"].as_array().expect("rows");
    assert_eq!(got.len(), want.len());
    for (row, w) in got.iter().zip(want) {
        assert_eq!(row.hid_id, s(&w["hid_id"]));
        assert_eq!(row.usb_id, s(&w["usb_id"]));
        assert_eq!(row.bus_id, s(&w["bus_id"]));
        assert_eq!(row.bus_desc, s(&w["bus_desc"]));
        assert_eq!(row.name, s(&w["name"]));
        assert_eq!(row.windows_name, s(&w["windows_name"]));
        assert_eq!(row.vid, w["vid"].as_i64().expect("vid"));
        assert_eq!(row.pid, w["pid"].as_i64().expect("pid"));
    }
}

/// 02 S79: with Start Automatically on and no HidHide driver, the start writes one HidHide
/// line to the system log sink at WARNING (not INFO, not silent), changes no setting and
/// asks the driver nothing more than whether it is there.
#[test]
fn a_missing_driver_at_start_is_a_warning_in_the_log() {
    let (settings, env) = fresh(&one("global|general|hidhide-on-start", Value::from(true)));
    let driver = FakeDriver::from_spec(&serde_json::json!({ "present": false }));
    let before = config_json(&settings);
    Setup::new(&settings, &driver, &env)
        .apply_on_start()
        .expect("a missing driver is not a failure");
    assert_eq!(
        *env.log.borrow(),
        vec![(
            "WARNING".to_owned(),
            "start skipped, driver not present".to_owned()
        )]
    );
    assert_eq!(config_json(&settings), before);
    assert_eq!(
        *driver.calls.lock().expect("lock"),
        vec![serde_json::json!(["driver_present"])]
    );
}
