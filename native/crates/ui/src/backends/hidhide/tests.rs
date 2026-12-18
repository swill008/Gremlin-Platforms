// SPDX-License-Identifier: GPL-3.0-only

//! Tests of [`RustHidHideBackend`]: what the Python class added to the owners, against
//! `test/golden_files/hidhide_backend.json` (made by today's Python,
//! `make_hidhide_backend.py`, from `rust_install._HidHideBackend`), and the calls that go
//! straight to an owner against fakes of the owner's traits. Nothing here talks to the
//! HidHide driver, lists real devices, starts the Input Tester or opens a program.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Mutex;
use std::time::Duration;

use gremlin_core::sync::lock;
use gremlin_drivers::hidhide::{FakeHidHide, HidHideState, HidProbe};
use gremlin_drivers::hidhide_setup::OptionSpec;
use serde_json::Value as Json;

use super::*;

fn golden() -> Json {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/hidhide_backend.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("golden file")).expect("valid JSON")
}

fn s(v: &Json) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

fn strs(v: &Json) -> Vec<String> {
    v.as_array()
        .map(|a| a.iter().map(s).collect())
        .unwrap_or_default()
}

fn value_of(v: &Json) -> Value {
    match v {
        Json::Null => Value::None,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => Value::Int(n.as_i64().unwrap_or(0)),
        Json::String(t) => Value::Text(t.clone()),
        Json::Array(a) => Value::List(a.iter().map(value_of).collect()),
        Json::Object(o) => Value::Map(o.iter().map(|(k, v)| (k.clone(), value_of(v))).collect()),
    }
}

fn row_json(v: &Json) -> Row {
    v.as_object()
        .expect("row")
        .iter()
        .map(|(k, v)| (k.clone(), value_of(v)))
        .collect()
}

// ------------------------------------------------------------------ fakes

/// The settings over a map; a registered option takes its default when not there yet.
#[derive(Default)]
struct MemSettings {
    data: Mutex<BTreeMap<String, SettingValue>>,
}

fn key(section: &str, group: &str, name: &str) -> String {
    format!("{section}|{group}|{name}")
}

impl MemSettings {
    fn put(&self, name: &str, value: SettingValue) {
        lock(&self.data).insert(key(CFG_SECTION, CFG_GROUP, name), value);
    }
    fn take(&self, name: &str) -> Option<SettingValue> {
        lock(&self.data)
            .get(&key(CFG_SECTION, CFG_GROUP, name))
            .cloned()
    }
}

impl Settings for MemSettings {
    fn register(&self, option: &OptionSpec) -> Result<(), String> {
        lock(&self.data)
            .entry(key(option.section, option.group, option.name))
            .or_insert_with(|| option.default.clone());
        Ok(())
    }
    fn get(&self, section: &str, group: &str, name: &str) -> Result<SettingValue, String> {
        lock(&self.data)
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
        lock(&self.data).insert(key(section, group, name), value);
        Ok(())
    }
}

/// The system log and the Input Tester link's presence, as the setup sees them.
#[derive(Default)]
struct Env {
    lines: Mutex<Vec<(String, String)>>,
    link: bool,
}

impl Env {
    fn lines(&self) -> Vec<(String, String)> {
        std::mem::take(&mut *lock(&self.lines))
    }
}

impl SetupEnv for Env {
    fn hh_log(&self, text: &str, level: Level) {
        lock(&self.lines).push((level.name().to_owned(), format!("HidHide {text}")));
    }
    fn log_exception(&self, text: &str) {
        lock(&self.lines).push(("ERROR".to_owned(), text.to_owned()));
    }
    fn tester_link(&self) -> bool {
        self.link
    }
    fn tester_hidhide_changed(&self, _what: &str) -> Result<(), String> {
        Ok(())
    }
    fn tester_record_change(&self, _what: &str) -> Result<(), String> {
        Ok(())
    }
}

struct Sys {
    parents: HashMap<String, String>,
    descriptions: HashMap<String, String>,
}

impl HidSystem for Sys {
    fn class_instances(&self) -> Vec<String> {
        Vec::new()
    }
    fn probe(&self, _instance: &str) -> Option<HidProbe> {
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

struct Procs(Vec<Program>);

impl ProcessSource for Procs {
    fn processes(&self, wanted: Option<&HashSet<String>>) -> Vec<Program> {
        self.0
            .iter()
            .filter(|(path, _)| wanted.is_none_or(|w| w.contains(&process_paths::name(path))))
            .cloned()
            .collect()
    }
}

type Program = (String, Option<LocalTime>);

#[derive(Default)]
struct Link {
    path: Option<String>,
    result: Option<TesterFile>,
    change: Option<LocalTime>,
    launched: String,
    fail: Vec<&'static str>,
    calls: Mutex<Vec<bool>>,
}

impl TesterLink for Link {
    fn tester_path(&self) -> Result<Option<String>, String> {
        if self.fail.contains(&"path") {
            return Err("no path".into());
        }
        Ok(self.path.clone())
    }
    fn last_result(&self) -> Result<Option<TesterFile>, String> {
        if self.fail.contains(&"result") {
            return Err("no result".into());
        }
        Ok(self.result.clone())
    }
    fn last_hidhide_change(&self) -> Result<Option<LocalTime>, String> {
        if self.fail.contains(&"change") {
            return Err("no change".into());
        }
        Ok(self.change)
    }
    fn launch(&self, fresh: bool) -> Result<String, String> {
        lock(&self.calls).push(fresh);
        if self.fail.contains(&"launch") {
            return Err("could not start".into());
        }
        Ok(self.launched.clone())
    }
    fn watch(&self) -> Result<(), String> {
        if self.fail.contains(&"watch") {
            return Err("no watcher".into());
        }
        Ok(())
    }
}

struct NoDevices;

impl DillDevices for NoDevices {
    fn devices(&self) -> Vec<DillDevice> {
        vec![DillDevice {
            label: "vJoy 1".into(),
            is_virtual: true,
            vjoy_id: Some(1),
            ..DillDevice::default()
        }]
    }
}

struct Photos;

impl ModulePhotos for Photos {
    fn begin(&self) {}
    fn photo(&self, module: &str) -> String {
        format!("photo:{module}")
    }
}

/// The window placement settings over a map: only `pane-splits` is read.
#[derive(Default)]
struct Store {
    splits: Mutex<Json>,
}

impl crate::window_placement::Store for Store {
    fn ensure(&self) {}
    fn get(&self, key: &str) -> Json {
        assert_eq!(key, "pane-splits");
        lock(&self.splits).clone()
    }
    fn set(&self, key: &str, value: Json) {
        assert_eq!(key, "pane-splits");
        *lock(&self.splits) = value;
    }
}

#[derive(Default)]
struct Browser {
    urls: Mutex<Vec<String>>,
    panel: Mutex<u32>,
    panel_error: Option<String>,
}

impl Shell for Browser {
    fn open_url(&self, url: &str) {
        lock(&self.urls).push(url.to_owned());
    }
    fn open_game_controllers(&self) -> Result<(), String> {
        *lock(&self.panel) += 1;
        self.panel_error.clone().map_or(Ok(()), Err)
    }
}

/// A driver that holds a `FakeHidHide`'s state and answers the open error asked for.
struct Driver {
    inner: FakeHidHide,
    open_error: i32,
}

impl HidHide for Driver {
    fn driver_present(&self) -> bool {
        self.inner.driver_present()
    }
    fn active(&self) -> bool {
        self.inner.active()
    }
    fn set_active(&self, on: bool) -> bool {
        self.inner.set_active(on)
    }
    fn inverse(&self) -> bool {
        self.inner.inverse()
    }
    fn set_inverse(&self, on: bool) -> bool {
        self.inner.set_inverse(on)
    }
    fn blacklist(&self) -> Vec<String> {
        self.inner.blacklist()
    }
    fn set_blacklist(&self, ids: &[String]) -> bool {
        self.inner.set_blacklist(ids)
    }
    fn whitelist(&self) -> Vec<String> {
        self.inner.whitelist()
    }
    fn set_whitelist(&self, paths: &[String]) -> bool {
        self.inner.set_whitelist(paths)
    }
    fn read_state(&self) -> Option<HidHideState> {
        self.inner.read_state()
    }
    fn last_error(&self) -> String {
        self.inner.last_error()
    }
    fn last_open_error(&self) -> i32 {
        self.open_error
    }
    fn in_use_once(&self) -> bool {
        self.inner.in_use_once()
    }
    fn gremlin_exe(&self) -> String {
        self.inner.gremlin_exe()
    }
    fn full_image_name(&self, path: &str) -> String {
        self.inner.full_image_name(path)
    }
    fn driver_version(&self) -> String {
        self.inner.driver_version()
    }
    fn add_session_blacklist(&self, ids: &[String]) -> bool {
        self.inner.add_session_blacklist(ids)
    }
    fn clear_session_blacklist(&self) -> bool {
        self.inner.clear_session_blacklist()
    }
    fn list_hid_devices(&self, gaming_only: bool) -> Vec<HidDevice> {
        self.inner.list_hid_devices(gaming_only)
    }
}

struct Rig {
    backend: RustHidHideBackend,
    settings: Arc<MemSettings>,
    env: Arc<Env>,
    browser: Arc<Browser>,
    store: Arc<Store>,
    link: Arc<Link>,
}

#[derive(Default)]
struct Setting {
    link: Option<Link>,
    programs: Vec<Program>,
    sys: Option<Sys>,
    rows: Vec<HidDevice>,
    open_error: i32,
    panel_error: Option<String>,
}

fn rig(setting: Setting) -> Rig {
    let settings = Arc::new(MemSettings::default());
    let env = Arc::new(Env {
        link: setting.link.is_some(),
        ..Env::default()
    });
    let browser = Arc::new(Browser {
        panel_error: setting.panel_error,
        ..Browser::default()
    });
    let store = Arc::new(Store::default());
    let link = Arc::new(setting.link.unwrap_or_default());
    struct SharedLink(Arc<Link>);
    impl TesterLink for SharedLink {
        fn tester_path(&self) -> Result<Option<String>, String> {
            self.0.tester_path()
        }
        fn last_result(&self) -> Result<Option<TesterFile>, String> {
            self.0.last_result()
        }
        fn last_hidhide_change(&self) -> Result<Option<LocalTime>, String> {
            self.0.last_hidhide_change()
        }
        fn launch(&self, fresh: bool) -> Result<String, String> {
            self.0.launch(fresh)
        }
        fn watch(&self) -> Result<(), String> {
            self.0.watch()
        }
    }
    let inner = FakeHidHide::new();
    inner.set_hid_devices(setting.rows);
    let backend = RustHidHideBackend::new(HidHideParts {
        settings: settings.clone(),
        driver: Arc::new(Driver {
            inner,
            open_error: setting.open_error,
        }),
        env: env.clone(),
        system: Arc::new(setting.sys.unwrap_or(Sys {
            parents: HashMap::new(),
            descriptions: HashMap::new(),
        })),
        processes: Arc::new(Procs(setting.programs)),
        tester: Arc::new(SharedLink(link.clone())),
        devices: Arc::new(NoDevices),
        photos: Arc::new(Photos),
        splits: Arc::new(PlacementSplits(store.clone())),
        shell: browser.clone(),
        local_file: Arc::new(|_| String::new()),
        installed_version: Arc::new(String::new),
    });
    Rig {
        backend,
        settings,
        env,
        browser,
        store,
        link,
    }
}

fn local(text: &str) -> LocalTime {
    let when = datetime_fromisoformat(text).expect("a time");
    assert!(when.tz_offset_us.is_none());
    local_time(&when)
}

fn game(pair: &Json) -> Game {
    Game {
        name: s(&pair[0]),
        path: s(&pair[1]),
    }
}

fn lines_of(v: &Json) -> Vec<(String, String)> {
    v.as_array()
        .expect("lines")
        .iter()
        .map(|l| (s(&l[0]), s(&l[1])))
        .collect()
}

// ------------------------------------------------------------------- the tests

#[test]
fn device_rows_have_the_keys_python_gave_in_its_order() {
    let g = golden();
    let rows: Vec<Row> = g["rows"].as_array().unwrap().iter().map(row_json).collect();
    let devices: Vec<HidDevice> = rows.iter().map(hid_device_of).collect();
    let rig = rig(Setting {
        rows: devices,
        ..Setting::default()
    });
    // The fake driver returns the rows as they are, as the Python test's did; the filter is the
    // driver's.
    let got = rig.backend.list_hid_devices(false);
    let want: Vec<Row> = g["list"].as_array().unwrap().iter().map(row_json).collect();
    assert_eq!(got, want);
    // And back: a window row is the HID entry it came from.
    for (row, listed) in rows.iter().zip(&got) {
        assert_eq!(listed, &row_of(&hid_device_of(row)));
    }
}

#[test]
fn vid_pid_and_names_match_python() {
    let g = golden();
    let rig = rig(Setting::default());
    for case in g["vid_pid"].as_array().unwrap() {
        let (vid, pid) = rig.backend.vid_pid(&s(&case[0]));
        assert_eq!(serde_json::json!([vid, pid]), case[1], "{}", case[0]);
    }
    for case in g["display_name"].as_array().unwrap() {
        assert_eq!(
            rig.backend.display_name(&s(&case[0]), &s(&case[1])),
            s(&case[2]),
            "{case}"
        );
    }
}

#[test]
fn log_lines_match_python() {
    let g = golden();
    let rig = rig(Setting::default());
    for case in g["log"].as_array().unwrap() {
        let args = case["args"].as_array().unwrap();
        match s(&case["call"]).as_str() {
            "hh_log" => rig.backend.hh_log(
                &s(&args[0]),
                i32::try_from(args[1].as_i64().unwrap()).unwrap(),
            ),
            _ => rig.backend.log_set_hidden(
                args[0].as_bool().unwrap(),
                &s(&args[1]),
                &strs(&args[2]),
                &strs(&args[3]),
            ),
        }
        assert_eq!(rig.env.lines(), lines_of(&case["lines"]), "{case}");
    }
}

#[test]
fn the_programs_list_work_matches_python() {
    let g = golden();
    let rig = rig(Setting::default());
    for case in g["add_game_rows"].as_array().unwrap() {
        let games: Vec<Game> = case["games"].as_array().unwrap().iter().map(game).collect();
        let got = rig
            .backend
            .add_game_rows(&games, &s(&case["name"]), &s(&case["path"]));
        let want: Option<Vec<Game>> = case["result"]
            .as_array()
            .map(|rows| rows.iter().map(game).collect());
        assert_eq!(got, want, "{case}");
    }
    for case in g["same_path"].as_array().unwrap() {
        assert_eq!(
            rig.backend.same_path(&s(&case[0]), &s(&case[1])),
            case[2].as_bool().unwrap(),
            "{case}"
        );
    }
    for case in g["old_tester_entry"].as_array().unwrap() {
        assert_eq!(
            rig.backend.old_tester_entry(&strs(&case[0]), &s(&case[1])),
            s(&case[2]),
            "{case}"
        );
    }
}

fn file_of(v: &Json) -> Option<TesterFile> {
    let map = v.as_object()?;
    if map.is_empty() {
        return None;
    }
    let text = |key: &str| match map.get(key) {
        Some(Json::String(t)) => t.clone(),
        _ => String::new(),
    };
    Some(TesterFile {
        verdict: text("verdict"),
        written: text("written"),
        summary: text("summary"),
    })
}

#[test]
fn the_tester_result_matches_python() {
    let g = golden();
    let cases = g["tester_result"].as_array().unwrap();
    assert_eq!(cases.len(), 19 * 2 + 3);
    for case in cases {
        let fail: Vec<&'static str> = match case["fail"].as_str() {
            Some("result") => vec!["result"],
            Some("change") => vec!["change"],
            _ => vec![],
        };
        let link = (!case["no_link"].as_bool().unwrap_or(false)).then(|| Link {
            result: file_of(&case["result"]),
            change: case["change"].as_str().map(local),
            fail,
            ..Link::default()
        });
        let rig = rig(Setting {
            link,
            ..Setting::default()
        });
        let got = rig.backend.tester_result();
        let want = &case["answer"];
        let got_json =
            serde_json::json!([got.result.map(|(a, b)| vec![a, b]), got.clock, got.stale]);
        // Python's "no result" is (None, None, False); a result with an unreadable time has
        // an empty clock.
        assert_eq!(got_json, *want, "{case}");
        assert_eq!(rig.env.lines(), lines_of(&case["log"]), "{case}");
    }
}

#[test]
fn the_tester_path_launch_and_problem_match_python() {
    let g = golden();
    for case in g["tester_path"].as_array().unwrap() {
        let label = s(&case["label"]);
        let link = match label.as_str() {
            "link" => Some(Link {
                path: Some(r"C:\Gremlin\Gremlin Input Tester.exe".into()),
                ..Link::default()
            }),
            "none" => Some(Link::default()),
            "raises" => Some(Link {
                path: Some("x".into()),
                fail: vec!["path"],
                ..Link::default()
            }),
            _ => None,
        };
        let rig = rig(Setting {
            link,
            ..Setting::default()
        });
        assert_eq!(rig.backend.tester_path(), s(&case["path"]), "{label}");
        assert_eq!(rig.env.lines(), lines_of(&case["log"]), "{label}");
        assert_eq!(
            rig.backend.tester_link_present(),
            case["present"].as_bool().unwrap(),
            "{label}"
        );
    }
    for case in g["tester_path_problem"].as_array().unwrap() {
        let label = s(&case["label"]);
        let link = match label.as_str() {
            "link" => Some(Link {
                path: Some(r"C:\Gremlin\Gremlin Input Tester.exe".into()),
                ..Link::default()
            }),
            "none" => Some(Link::default()),
            _ => None,
        };
        let rig = rig(Setting {
            link,
            ..Setting::default()
        });
        assert_eq!(
            rig.backend.tester_path_problem(&strs(&case["paths"])),
            s(&case["result"]),
            "{case}"
        );
    }
    for case in g["launch_tester"].as_array().unwrap() {
        let label = s(&case["label"]);
        let link = (label != "no_link").then(|| Link {
            launched: match label.as_str() {
                "message" => "not built".into(),
                _ => String::new(),
            },
            fail: if label == "raises" {
                vec!["launch"]
            } else {
                vec![]
            },
            ..Link::default()
        });
        let rig = rig(Setting {
            link,
            ..Setting::default()
        });
        let fresh = case["fresh"].as_bool().unwrap();
        let (ok, text) = rig.backend.launch_tester(fresh);
        assert_eq!(serde_json::json!([ok, text]), case["answer"], "{label}");
        assert_eq!(rig.env.lines(), lines_of(&case["log"]), "{label}");
        match case["calls"].as_array() {
            Some(calls) => assert_eq!(
                *lock(&rig.link.calls),
                calls
                    .iter()
                    .map(|c| c.as_bool().unwrap())
                    .collect::<Vec<_>>(),
                "{label}"
            ),
            None => assert!(lock(&rig.link.calls).is_empty()),
        }
    }
}

fn programs_of(g: &Json) -> Vec<Program> {
    g["programs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| (s(&p[0]), p[1].as_str().map(local)))
        .collect()
}

#[test]
fn the_process_checks_match_python() {
    let g = golden();
    let images: Vec<Program> = strs(&g["images"]).into_iter().map(|p| (p, None)).collect();
    let rig_images = rig(Setting {
        programs: images,
        ..Setting::default()
    });
    for case in g["game_path_problems"].as_array().unwrap() {
        let games: Vec<Game> = case["games"].as_array().unwrap().iter().map(game).collect();
        assert_eq!(
            rig_images.backend.game_path_problems(&games),
            strs(&case["result"]),
            "{case}"
        );
    }
    let tester = r"C:\Gremlin\Gremlin Input Tester.exe";
    for case in g["stale_programs"].as_array().unwrap() {
        let label = s(&case["label"]);
        let link = (label != "no_link").then(|| Link {
            path: (label != "tester_missing").then(|| tester.to_owned()),
            change: (label != "no_change").then(|| local("2026-12-12T10:30:00")),
            fail: if label == "change_raises" {
                vec!["change"]
            } else {
                vec![]
            },
            ..Link::default()
        });
        let rig = rig(Setting {
            link,
            programs: programs_of(&g),
            ..Setting::default()
        });
        let games: Vec<Game> = case["games"].as_array().unwrap().iter().map(game).collect();
        let (out_games, tester_text) = rig.backend.stale_programs(&games);
        assert_eq!(
            serde_json::json!([out_games, tester_text]),
            case["answer"],
            "{label}"
        );
        assert_eq!(rig.env.lines(), lines_of(&case["log"]), "{label}");
    }
}

#[test]
fn the_window_size_and_divider_match_python() {
    let g = golden();
    for case in g["window"].as_array().unwrap() {
        let rig = rig(Setting::default());
        rig.backend.ensure_options();
        rig.settings.put(
            "window-width",
            SettingValue::Int(case["width"].as_i64().unwrap()),
        );
        rig.settings.put(
            "window-height",
            SettingValue::Int(case["height"].as_i64().unwrap()),
        );
        rig.settings.put(
            "split-ratio",
            SettingValue::Int(case["split"].as_i64().unwrap()),
        );
        if let Some(text) = case["splits"].as_str() {
            *lock(&rig.store.splits) = Json::String(text.to_owned());
        }
        let got = serde_json::json!([
            rig.backend.window_width(),
            rig.backend.window_height(),
            rig.backend.split_share()
        ]);
        assert_eq!(got, case["answer"], "{case}");
    }
    for case in g["save_window_size"].as_array().unwrap() {
        let rig = rig(Setting::default());
        rig.backend.save_window_size(
            case["width"].as_i64().unwrap(),
            case["height"].as_i64().unwrap(),
        );
        assert_eq!(
            rig.settings.take("window-width"),
            Some(SettingValue::Int(case["stored"][0].as_i64().unwrap()))
        );
        assert_eq!(
            rig.settings.take("window-height"),
            Some(SettingValue::Int(case["stored"][1].as_i64().unwrap()))
        );
    }
    let rig = rig(Setting::default());
    *lock(&rig.store.splits) = Json::String(r#"{"zed": 0.5, "a": 1}"#.to_owned());
    for case in g["save_split"].as_array().unwrap() {
        rig.backend
            .save_split_share(case["share"].as_f64().unwrap());
        assert_eq!(
            lock(&rig.store.splits).as_str().unwrap(),
            s(&case["stored"]),
            "{case}"
        );
    }
}

#[test]
fn access_denied_is_the_in_use_error() {
    let g = golden();
    for case in g["access_denied"].as_array().unwrap() {
        let rig = rig(Setting {
            open_error: i32::try_from(case[0].as_i64().unwrap()).unwrap(),
            ..Setting::default()
        });
        assert_eq!(
            rig.backend.access_denied(),
            case[1].as_bool().unwrap(),
            "{case}"
        );
    }
}

#[test]
fn a_scan_forgets_the_photos_python_forgot() {
    let g = golden();
    for case in g["forget_unlisted_photos"].as_array().unwrap() {
        let rig = rig(Setting::default());
        let pairs = |v: &Json| -> Vec<(String, String)> {
            v.as_object()
                .unwrap()
                .iter()
                .map(|(k, v)| (k.clone(), s(v)))
                .collect()
        };
        rig.backend.save_photos(&pairs(&case["photos"]));
        rig.backend.save_links(&pairs(&case["links"]));
        rig.env.lines();
        let rows: Vec<Row> = case["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(row_json)
            .collect();
        rig.backend.forget_unlisted_photos(&rows);
        let mut after = rig.backend.load_photos();
        after.sort();
        let mut want = pairs(&case["after"]);
        want.sort();
        assert_eq!(after, want, "{case}");
        assert_eq!(rig.env.lines(), lines_of(&case["log"]), "{case}");
    }
}

#[test]
fn the_reset_devices_check_matches_python() {
    let g = golden();
    let map = |v: &Json| -> HashMap<String, String> {
        v.as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), s(v)))
            .collect()
    };
    for case in g["reset_available"].as_array().unwrap() {
        let rig = rig(Setting {
            sys: Some(Sys {
                parents: map(&g["parents"]),
                descriptions: map(&g["descriptions"]),
            }),
            ..Setting::default()
        });
        let rows: Vec<Row> = case["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(row_json)
            .collect();
        assert_eq!(
            rig.backend.reset_available(&rows),
            case["result"].as_bool().unwrap(),
            "{case}"
        );
    }
}

#[test]
fn the_saved_setup_goes_through_the_setup_owner() {
    let rig = rig(Setting::default());
    rig.backend.save_cloak(true);
    assert_eq!(rig.backend.saved_cloak(), Some(true));
    rig.backend.save_list_mode(true);
    assert_eq!(rig.backend.saved_block_list(), Some(true));
    rig.backend.save_hidden(&["HID\\A".to_owned()]);
    assert_eq!(rig.backend.saved_hidden(), Some(vec!["HID\\A".to_owned()]));
    rig.backend.mark_managed();
    assert!(rig.backend.hidhide_managed());
    rig.backend.clear_managed();
    assert!(!rig.backend.hidhide_managed());
    rig.backend.save_gaming_only(true);
    assert!(rig.backend.saved_gaming_only());
    let games = vec![
        Game {
            name: "B".into(),
            path: r"C:\b.exe".into(),
        },
        Game {
            name: "a".into(),
            path: r"C:\a.exe".into(),
        },
    ];
    rig.backend.save_games(&games);
    let loaded = rig.backend.load_games();
    assert_eq!(
        loaded.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(),
        ["a", "B"]
    );
    // A setting that cannot be read reads as Python's guard did: nothing, logged.
    rig.settings
        .put("cloak", SettingValue::Text("maybe".into()));
    assert_eq!(rig.backend.saved_cloak(), None);
}

#[test]
fn the_settings_error_is_kept_between_calls() {
    struct Failing(MemSettings);
    impl Settings for Failing {
        fn register(&self, option: &OptionSpec) -> Result<(), String> {
            self.0.register(option)
        }
        fn get(&self, section: &str, group: &str, name: &str) -> Result<SettingValue, String> {
            self.0.get(section, group, name)
        }
        fn set(&self, _: &str, _: &str, _: &str, _: SettingValue) -> Result<(), String> {
            Err("disk full".into())
        }
    }
    let env = Arc::new(Env::default());
    let backend = RustHidHideBackend::new(HidHideParts {
        settings: Arc::new(Failing(MemSettings::default())),
        driver: Arc::new(FakeHidHide::new()),
        env: env.clone(),
        system: Arc::new(Sys {
            parents: HashMap::new(),
            descriptions: HashMap::new(),
        }),
        processes: Arc::new(Procs(Vec::new())),
        tester: Arc::new(Link::default()),
        devices: Arc::new(NoDevices),
        photos: Arc::new(Photos),
        splits: Arc::new(PlacementSplits(Arc::new(Store::default()))),
        shell: Arc::new(Browser::default()),
        local_file: Arc::new(|_| String::new()),
        installed_version: Arc::new(String::new),
    });
    assert_eq!(backend.settings_error(), "");
    backend.save_cloak(true);
    assert_eq!(
        backend.settings_error(),
        "The program couldn't save the HidHide settings: disk full"
    );
    backend.clear_settings_error();
    assert_eq!(backend.settings_error(), "");
}

#[test]
fn the_shell_calls_and_the_watcher() {
    let linked = rig(Setting {
        link: Some(Link::default()),
        panel_error: Some("no joy.cpl".into()),
        ..Setting::default()
    });
    linked.backend.open_url("https://example.invalid/x");
    assert_eq!(*lock(&linked.browser.urls), ["https://example.invalid/x"]);
    linked.backend.open_game_controllers();
    assert_eq!(*lock(&linked.browser.panel), 1);
    assert_eq!(
        linked.env.lines(),
        [(
            "WARNING".to_owned(),
            "HidHide joy.cpl failed: no joy.cpl".to_owned()
        )]
    );
    assert!(linked.backend.watch_results());
    assert!(linked.backend.watch_results());
    let none = rig(Setting::default());
    assert!(!none.backend.watch_results());
    let failing = rig(Setting {
        link: Some(Link {
            fail: vec!["watch"],
            ..Link::default()
        }),
        ..Setting::default()
    });
    assert!(!failing.backend.watch_results());
    assert_eq!(
        failing.env.lines(),
        [(
            "ERROR".to_owned(),
            "Input Tester watcher not connected".to_owned()
        )]
    );
}

#[test]
fn the_picture_source_reads_a_file_or_its_url() {
    let rig = rig(Setting::default());
    let dir = std::env::temp_dir().join(format!("hidhide-pic-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("pic.png");
    std::fs::write(&file, b"x").unwrap();
    let plain = file.to_string_lossy().into_owned();
    let got = rig.backend.picture_source(&plain).expect("found");
    assert!(got.to_lowercase().ends_with("pic.png"));
    assert!(!got.starts_with(r"\\?\"));
    let url = format!("file:///{}", plain.replace('\\', "/"));
    assert_eq!(rig.backend.picture_source(&url), Some(got));
    assert_eq!(rig.backend.picture_source(&dir.to_string_lossy()), None);
    assert_eq!(rig.backend.picture_source("file:///nope/never.png"), None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn iso_times_read_as_python_reads_them() {
    for (text, want) in [
        ("2026-12-12T10:45:10", Some(("10:45", false))),
        ("2026-12-12 09:15", Some(("09:15", false))),
        ("2026-12-12", Some(("00:00", false))),
        ("20261212T080000", Some(("08:00", false))),
        ("2026-12-12T08", Some(("08:00", false))),
        ("2026-12-12T08:00:00.5", Some(("08:00", false))),
        ("2026-12-12T09:00:00+00:00", Some(("09:00", true))),
        ("2026-12-12T09:00:00Z", Some(("09:00", true))),
        ("2026-02-30T08:00:00", None),
        ("2026-12-12T24:00:00", None),
        ("garbage", None),
        ("", None),
        ("2026-12-12T", None),
        ("2026-13-01", None),
        ("0000-01-01", None),
    ] {
        let got = datetime_fromisoformat(text)
            .map(|when| (local_time(&when).hhmm(), when.tz_offset_us.is_some()));
        assert_eq!(
            got.as_ref().map(|(t, a)| (t.as_str(), *a)),
            want,
            "{text:?}"
        );
    }
}

/// A result written as an ISO week date (`2026-W50-1` is Monday 2026-12-07) reads its clock
/// and is older than the change at 2026-12-12 10:30, so it is stale. The old reader answered
/// "not a date" here: the clock was empty and nothing was stale.
#[test]
fn a_week_date_result_reads_its_clock_and_is_stale() {
    let link = Link {
        result: file_of(&serde_json::json!({
            "verdict": "pass",
            "written": "2026-W50-1T07:15:00",
            "summary": "ok",
        })),
        change: Some(local("2026-12-12T10:30:00")),
        ..Link::default()
    };
    let rig = rig(Setting {
        link: Some(link),
        ..Setting::default()
    });
    let got = rig.backend.tester_result();
    assert_eq!(got.clock.as_deref(), Some("07:15"));
    assert!(got.stale);
}

/// The window reloads its list while the Input Tester's result changes and the saved setup
/// is written: every call is short and one backend serves all threads.
#[test]
fn threads_calling_together_do_not_lose_the_settings_error_or_a_write() {
    let rig = Arc::new(rig(Setting::default()));
    let workers: Vec<_> = (0..8)
        .map(|n| {
            let rig = Arc::clone(&rig);
            gremlin_core::threads::start(
                &format!("hidhide-race-{n}"),
                move || {
                    for i in 0..25 {
                        rig.backend.save_cloak(i % 2 == 0);
                        let _ = rig.backend.saved_cloak();
                        let _ = rig.backend.settings_error();
                        let _ = rig.backend.window_width();
                        rig.backend.save_split_share(0.4);
                        let _ = rig.backend.split_share();
                    }
                },
                None,
            )
            .expect("start")
        })
        .collect();
    for worker in &workers {
        assert!(worker.wait(Duration::from_secs(30)), "a worker did not end");
    }
    assert!(rig.backend.saved_cloak().is_some());
    assert_eq!(rig.backend.settings_error(), "");
    assert_eq!(rig.backend.split_share(), 0.4);
}

/// The program's reading of a `file:` URL is Qt's own `QUrl(url).toLocalFile()`: every URL of the
/// golden file (made by PySide6's `QUrl`, odd forms included) reads the same through Qt here.
#[cfg(feature = "qt_base")]
#[test]
fn file_urls_read_as_qt_reads_them() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../test/golden_files/hidhide_setup_expected.json"
    );
    let g: Json = serde_json::from_str(&std::fs::read_to_string(path).expect("golden")).unwrap();
    let rows = g["to_local_file"].as_array().expect("rows");
    assert!(rows.len() > 40, "the odd URLs are in the golden file");
    for row in rows {
        let url = row[0].as_str().unwrap();
        assert_eq!(qt_local_file(url), row[1].as_str().unwrap(), "{row}");
    }
}

/// `card_photo` hands a `file:` text to the Qt reading and a plain path to nothing.
#[test]
fn card_photo_asks_the_port_for_file_text_only() {
    let dir = std::env::temp_dir().join(format!("gremlin_hh_card_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("p.png");
    std::fs::write(&file, b"png").unwrap();
    let asked = Arc::new(Mutex::new(Vec::<String>::new()));
    let (seen, local) = (Arc::clone(&asked), file.display().to_string());
    let backend = RustHidHideBackend::new(HidHideParts {
        settings: Arc::new(MemSettings::default()),
        driver: Arc::new(FakeHidHide::new()),
        env: Arc::new(Env::default()),
        system: Arc::new(Sys {
            parents: HashMap::new(),
            descriptions: HashMap::new(),
        }),
        processes: Arc::new(Procs(Vec::new())),
        tester: Arc::new(Link::default()),
        devices: Arc::new(NoDevices),
        photos: Arc::new(Photos),
        splits: Arc::new(PlacementSplits(Arc::new(Store::default()))),
        shell: Arc::new(Browser::default()),
        local_file: Arc::new(move |url| {
            seen.lock().unwrap().push(url.to_owned());
            local.clone()
        }),
        installed_version: Arc::new(String::new),
    });
    let plain = backend.card_photo(&file.display().to_string()).unwrap();
    assert!(asked.lock().unwrap().is_empty());
    assert_eq!(backend.card_photo("file:///anything").unwrap(), plain);
    assert_eq!(*asked.lock().unwrap(), vec!["file:///anything".to_owned()]);
    assert_eq!(backend.card_photo(""), None);
    let _ = std::fs::remove_dir_all(&dir);
}

/// 20: the HidHide window shows the installer's version (the one Drivers shows), the driver
/// file's only when there is none. The old code always showed the file's (1.4.181.0).
#[test]
fn driver_version_is_the_installers_then_the_files() {
    let make = |installer: &'static str| {
        let driver = FakeHidHide::new();
        driver.set_driver_version("1.4.181.0");
        RustHidHideBackend::new(HidHideParts {
            settings: Arc::new(MemSettings::default()),
            driver: Arc::new(driver),
            env: Arc::new(Env::default()),
            system: Arc::new(Sys {
                parents: HashMap::new(),
                descriptions: HashMap::new(),
            }),
            processes: Arc::new(Procs(Vec::new())),
            tester: Arc::new(Link::default()),
            devices: Arc::new(NoDevices),
            photos: Arc::new(Photos),
            splits: Arc::new(PlacementSplits(Arc::new(Store::default()))),
            shell: Arc::new(Browser::default()),
            local_file: Arc::new(|_| String::new()),
            installed_version: Arc::new(move || installer.to_owned()),
        })
    };
    assert_eq!(make("1.5.230").driver_version(), "1.5.230");
    assert_eq!(make("").driver_version(), "1.4.181.0");
}
