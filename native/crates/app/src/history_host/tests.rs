// SPDX-License-Identifier: GPL-3.0-only

//! The app's History host against saved answers (`testdata/expected.json`, kept by hand): the texts it gives History (module
//! files in the Device Pack's words, Options names and choices, Device Library lines, plug-in
//! names) and what each restore leaves behind (the modules folder, the settings, the open
//! profile). The same real owners the program holds sit behind it: a real History with its
//! writer thread, the module store, the settings file, the open profile, the Device Library.
//! Races: a restore while the writer writes, two restores at once.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use gremlin_core::config::{Config, PropertyType};
use gremlin_core::history::{FolderFiles, GROUP_KIND};
use gremlin_core::history_modules::ModuleHistory;
use gremlin_core::library::{DiskFs, InternalInput, LibraryEnv, SetUp};
use gremlin_core::module_store::FolderModuleHistory;
use gremlin_core::modules::DeviceContext;
use gremlin_core::notices::{Delivery, MainThread};
use gremlin_core::py_repr::value_repr;
use serde_json::json;

use super::*;
use crate::library_host::HistorySteps;
use crate::profile_host::tests::{spawn, world, TestHistory, World};
use crate::profile_host::AppProfileFiles;
use crate::store_env::{AppModuleHistoryEnv, AppStoreEnv};

const EXPECTED: &str = include_str!("testdata/expected.json");

fn golden() -> Value {
    serde_json::from_str(EXPECTED).unwrap()
}

// ---- the world around the host ----------------------------------------------------------

/// Options' words, answered from what the old program said.
struct GoldenWords {
    titles: Vec<(String, String, String)>,
    choices: Vec<(Vec<String>, String, String)>,
    identity: bool,
}

impl GoldenWords {
    fn from(doc: &Value, identity: bool) -> Self {
        let titles = ["entryTitle", "entryTitleMore"]
            .iter()
            .flat_map(|k| doc["texts"][k].as_array().into_iter().flatten())
            .map(|r| {
                (
                    r["name"].as_str().unwrap().to_owned(),
                    r["key"].as_str().unwrap().to_owned(),
                    r["out"].as_str().unwrap().to_owned(),
                )
            })
            .collect();
        let choices = doc["texts"]["shownChoice"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r["value"].is_string())
            .map(|r| {
                (
                    r["key"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|k| k.as_str().unwrap().to_owned())
                        .collect(),
                    r["value"].as_str().unwrap().to_owned(),
                    r["out"].as_str().unwrap().to_owned(),
                )
            })
            .collect();
        Self {
            titles,
            choices,
            identity,
        }
    }
}

impl SettingsWords for GoldenWords {
    fn entry_title(&self, name: &str, key: &str) -> String {
        if self.identity {
            return name.to_owned();
        }
        self.titles
            .iter()
            .find(|(n, k, _)| n == name && k == key)
            .map(|(_, _, out)| out.clone())
            .unwrap_or_else(|| panic!("no recorded title for {name} {key}"))
    }

    fn shown_choice(&self, section: &str, group: &str, name: &str, stored: &str) -> String {
        self.choices
            .iter()
            .find(|(k, v, _)| k == &[section, group, name] && v == stored)
            .map_or_else(|| stored.to_owned(), |(_, _, out)| out.clone())
    }
}

/// The program's answers, fixed.
struct FixedWorld {
    running: AtomicBool,
    profiles: PathBuf,
}

impl HistoryWorld for FixedWorld {
    fn local_offset(&self, _at: f64) -> i64 {
        3600
    }
    fn profile_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }
    fn key_label(&self, ident: &str) -> String {
        // The key table's answer for scan code 30; an unknown id lists as "Key N".
        if ident == "30" {
            "A".to_owned()
        } else {
            format!("Key {ident}")
        }
    }
    fn profiles_dir(&self) -> PathBuf {
        self.profiles.clone()
    }
}

struct NoEnv;

impl LibraryEnv for NoEnv {
    fn connected(&self) -> Vec<(String, String)> {
        Vec::new()
    }
    fn set_up(&self) -> Vec<SetUp> {
        Vec::new()
    }
    fn is_built_in_guid(&self, _guid: &str) -> bool {
        false
    }
    fn internal_inputs(&self) -> Vec<InternalInput> {
        Vec::new()
    }
    fn device_kind(&self, _guid: &str, _own_name: &str) -> String {
        String::new()
    }
    fn alias(&self, _guid: &str, default: &str) -> String {
        default.to_owned()
    }
    fn set_alias(&self, _guid: &str, _name: &str) -> String {
        String::new()
    }
    fn remove_device_folder(&self, _name: &str, _guid: &str) -> String {
        String::new()
    }
}

/// Everything behind the host, as the program holds it.
struct Rig {
    w: World,
    history: Arc<History>,
    host: Arc<AppHistoryHost>,
    config: Arc<Config>,
    store: Arc<StoreHost>,
    modules: PathBuf,
    activity: Arc<ActivityLog>,
    heard: Arc<Mutex<Vec<&'static str>>>,
    running: Arc<FixedWorld>,
}

fn rig_with(tag: &str, identity_words: bool, bind: bool) -> Rig {
    let w = world(tag, 0);
    let doc = golden();
    let clock: Arc<dyn Clock> = Arc::new(w.clock.clone());
    let activity = Arc::new(ActivityLog::new());
    let running = Arc::new(FixedWorld {
        running: AtomicBool::new(false),
        profiles: w.dir.0.join("profiles"),
    });
    let host = AppHistoryHost::new(
        Arc::clone(&running) as Arc<dyn HistoryWorld>,
        Arc::new(GoldenWords::from(&doc, identity_words)),
        Arc::clone(&w.hub) as Arc<dyn NoticeHub>,
        Arc::clone(&activity),
        Arc::clone(&clock),
    );
    let history = History::shared(
        Box::new(FolderFiles::new(w.dir.0.join("history"))),
        Arc::clone(&host) as Arc<dyn HistoryHost>,
        Arc::clone(&clock),
    );
    let modules = w.dir.0.join("modules");
    std::fs::create_dir_all(&modules).unwrap();
    let store_env = AppStoreEnv::new(
        Arc::new(DeviceContext::default),
        Arc::clone(&activity),
        Arc::clone(&w.hub) as Arc<dyn NoticeHub>,
        Arc::clone(&w.main) as Arc<dyn MainThread>,
        Arc::new(|| Ok(())),
    );
    let module_history = ModuleHistory::new(Arc::new(AppModuleHistoryEnv::new(
        modules.clone(),
        Arc::new(DeviceContext::default),
    )));
    let store = Arc::new(StoreHost::new(
        modules.clone(),
        Arc::new(FolderModuleHistory::new(
            Arc::clone(&history),
            module_history,
        )),
        Arc::clone(&clock),
        Arc::new(store_env),
    ));
    let config = Arc::new(Config::open(
        w.dir.0.join("configuration.json"),
        Arc::clone(&clock),
    ));
    let library = Arc::new(LibraryHost::new(
        Box::new(DiskFs::new(w.dir.0.join("library"))),
        Box::new(NoEnv),
        Arc::clone(&clock),
        Arc::clone(&w.host),
        Arc::new(AppProfileFiles::new(
            w.dir.0.clone(),
            Vec::new(),
            Arc::clone(&clock),
        )),
        Arc::new(TestHistory(Arc::clone(&w.env))),
        Arc::new(HistorySteps::new(Arc::clone(&history))),
        Some(&history),
    ));
    let heard = Arc::new(Mutex::new(Vec::new()));
    for (topic, name) in [
        (Topic::ConfigChanged, "configChanged"),
        (Topic::ProfileChanged, "profileChanged"),
    ] {
        let heard = Arc::clone(&heard);
        w.hub.subscribe(
            topic,
            Delivery::Direct,
            Arc::new(move |_| heard.lock().unwrap().push(name)),
        );
    }
    if bind {
        host.bind(Targets {
            config: Arc::clone(&config) as Arc<dyn ConfigOwner>,
            profile: Arc::clone(&w.host),
            library,
            store: Arc::clone(&store),
            history: Arc::downgrade(&history),
        });
    }
    Rig {
        w,
        history,
        host,
        config,
        store,
        modules,
        activity,
        heard,
        running,
    }
}

fn rig(tag: &str) -> Rig {
    rig_with(tag, false, true)
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .map(|s| s.as_str().unwrap().to_owned())
        .collect()
}

fn entry_of(v: &Value) -> Entry {
    v.as_object().unwrap().clone()
}

// ---- texts ---------------------------------------------------------------------------------

#[test]
fn module_files_read_in_the_device_packs_words_as_python_does() {
    let r = rig("texts-module");
    let doc = golden();
    let mut count = 0;
    for key in ["moduleText", "moduleTextMore"] {
        for case in doc["texts"][key].as_array().unwrap() {
            let shown = case["shown"].is_array().then(|| strings(&case["shown"]));
            let got = r
                .host
                .module_text(&entry_of(&case["doc"]), shown.as_deref());
            // The old program showed the stored number; it is a factor (1.2 is 120 %), as the
            // editor shows it (D-XI-FIXES, gripe 11).
            let want = case["out"]
                .as_str()
                .unwrap()
                .replace("Zoom: 120%", "Zoom: 12000%");
            assert_eq!(got, want, "{key}: {} shown {shown:?}", case["doc"]);
            count += 1;
        }
    }
    assert_eq!(count, 13);
}

#[test]
fn options_names_choices_and_titles_are_the_words_options_shows() {
    let r = rig("texts-words");
    let doc = golden();
    for case in doc["texts"]["entryTitle"].as_array().unwrap() {
        assert_eq!(
            r.host.entry_title(
                case["name"].as_str().unwrap(),
                case["key"].as_str().unwrap()
            ),
            case["out"].as_str().unwrap()
        );
    }
    // A choice of a text is looked up; any other value is shown as its `str`.
    for case in doc["texts"]["shownChoice"].as_array().unwrap() {
        let key = strings(&case["key"]);
        // Gripe 100: a switch reads Off / On here, where the old golden says False / True.
        let want = match case["value"].as_bool() {
            Some(true) => "On",
            Some(false) => "Off",
            None => case["out"].as_str().unwrap(),
        };
        assert_eq!(
            r.host
                .shown_choice(&key[0], &key[1], &key[2], &case["value"]),
            want,
            "{case}"
        );
    }
    // The settings title is made from the names the settings hook gave (none: the raw names).
    let plain = rig_with("texts-title", true, true);
    for key in ["settingsTitle", "settingsTitleMore"] {
        let cases = doc["texts"][key].as_array().unwrap();
        for case in cases {
            assert_eq!(
                plain.host.settings_history_title(&strings(&case["keys"])),
                case["out"].as_str().unwrap(),
                "{case}"
            );
        }
    }
}

#[test]
fn library_lines_and_plugin_names_are_the_saved_answers() {
    let r = rig("texts-library");
    let doc = golden();
    for key in ["libraryText", "libraryTextMore"] {
        let cases = doc["texts"][key].as_array().unwrap();
        for case in cases {
            let side = case["side"].as_object();
            assert_eq!(
                r.host.library_text(side),
                case["out"].as_str().unwrap(),
                "{case}"
            );
        }
    }
    for key in ["pluginName", "pluginNameMore"] {
        let cases = doc["texts"][key].as_array().unwrap();
        for case in cases {
            assert_eq!(
                r.host.plugin_name(case["tag"].as_str().unwrap()),
                case["out"].as_str().unwrap()
            );
        }
    }
}

// ---- the small answers ----------------------------------------------------------------------

#[test]
fn limits_come_from_options_and_never_go_below_one() {
    let r = rig("limits");
    // Not set up yet: the defaults.
    assert_eq!(r.host.limits(), None);
    for (name, initial) in [("keep-days", 90), ("max-megabytes", 20)] {
        r.config
            .register(
                "global",
                "history",
                name,
                PropertyType::Int,
                gremlin_core::config::Value::Int(initial),
                "test",
                json!({"min": 0, "max": 10000}).as_object().unwrap().clone(),
                true,
            )
            .unwrap();
    }
    assert_eq!(r.host.limits(), Some((90, 20)));
    r.config
        .set("global", "history", "keep-days", Setting::Int(0))
        .unwrap();
    r.config
        .set("global", "history", "max-megabytes", Setting::Int(-4))
        .unwrap();
    assert_eq!(r.host.limits(), Some((1, 1)));
    // A host before its owners are bound answers with the defaults, as an `except Exception` would.
    let early = rig_with("limits-early", false, false);
    assert_eq!(early.host.limits(), None);
}

#[test]
fn an_unbound_host_says_the_program_is_still_starting() {
    let r = rig_with("unbound", false, false);
    let entry = Entry::new();
    assert_eq!(
        r.host.restore_input(&entry, None),
        (false, "The program is still starting.".to_owned())
    );
    assert_eq!(
        r.host.restore_library(&entry, None),
        (false, "The program is still starting.".to_owned())
    );
    assert!(r.host.settings_values(None).is_err());
}

#[test]
fn paths_are_compared_as_files_and_the_copy_is_utf8_with_a_mark() {
    let r = rig("paths");
    let dir = &r.w.dir.0;
    std::fs::create_dir_all(dir.join("profiles")).unwrap();
    std::fs::write(dir.join("a.xml"), "x").unwrap();
    let a = dir.join("a.xml").to_string_lossy().into_owned();
    let upper = a.to_uppercase().replace('\\', "/");
    assert!(r.host.same_path(&a, &upper));
    assert!(r
        .host
        .same_path(&a, &dir.join("sub/../a.xml").to_string_lossy()));
    assert!(!r.host.same_path(&a, &dir.join("b.xml").to_string_lossy()));
    assert!(!r.host.same_path("", ""));
    assert!(r.host.file_exists(&dir.join("a.xml")));
    assert!(!r.host.file_exists(&dir.join("b.xml")));
    assert!(r.host.inside_profiles_dir(&dir.join("profiles")));
    assert!(r.host.inside_profiles_dir(&dir.join("profiles/sub")));
    assert!(!r.host.inside_profiles_dir(&dir.join("profiles-other")));
    assert!(!r.host.inside_profiles_dir(dir));
    let copy = dir.join("copy.xml");
    r.host.write_profile_copy(&copy, "a\r\nb\n").unwrap();
    // `newline=""`: line ends as they are; `utf-8-sig`: a byte order mark first.
    assert_eq!(std::fs::read(&copy).unwrap(), b"\xEF\xBB\xBFa\r\nb\n");
    assert!(r.host.write_profile_copy(dir, "x").is_err());
}

#[test]
fn the_running_programs_world_answers_from_the_system_and_the_programs_tables() {
    let world = SystemWorld::new(
        PathBuf::from("profiles"),
        Arc::new(|| true),
        Arc::new(|ident| format!("named {ident}")),
    );
    // The time zone of this PC at that moment: a whole number of seconds within a day.
    assert!(world.local_offset(1_796_985_000.0).abs() <= 14 * 3600);
    assert!(world.profile_running());
    assert_eq!(world.key_label("30"), "named 30");
    assert_eq!(world.profiles_dir(), PathBuf::from("profiles"));
}

#[test]
fn a_write_is_one_activity_line_in_pythons_words() {
    let r = rig("traced");
    assert_eq!(r.activity.pending(), 0);
    r.host.traced("C:/Hist/modules.jsonl", true);
    r.host.traced("C:/Hist/modules.jsonl", false);
    assert_eq!(r.activity.pending(), 2);
    let dest = r.w.dir.0.join("logs.txt");
    r.activity.write_to(&dest).unwrap();
    let text = std::fs::read_to_string(dest).unwrap();
    assert_eq!(
        text.replace("\r\n", "\n"),
        "SAVE | History | record | c:\\hist\\modules.jsonl | ok\n\
         SAVE | History | record | c:\\hist\\modules.jsonl | error\n"
            .replace("c:\\hist", &activity_log::shown_path(Path::new("C:/Hist")))
    );
    assert_eq!(r.host.local_offset(0.0), 3600);
    r.running.running.store(true, Ordering::SeqCst);
    assert!(r.host.profile_running());
}

// ---- module files -----------------------------------------------------------------------------

/// The files under `base`: relative path to the text of a json file or `sha1:` of the rest.
fn tree(base: &Path) -> BTreeMap<String, String> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(&path, out);
            } else {
                out.push(path);
            }
        }
    }
    let mut files = Vec::new();
    walk(base, &mut files);
    files
        .into_iter()
        .map(|path| {
            let rel = path
                .strip_prefix(base)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            let data = std::fs::read(&path).unwrap();
            let shown = if rel.ends_with(".json") {
                String::from_utf8(data).unwrap().replace("\r\n", "\n")
            } else {
                format!("sha1:{}", gremlin_core::fingerprint::sha1_hex(&data, 40))
            };
            (rel, shown)
        })
        .collect()
}

fn module_entries(r: &Rig) -> Vec<Value> {
    r.history.flush();
    r.history
        .entries(Some("modules"))
        .iter()
        .map(|e| json!([e["area"], e["title"], e["kind"]]))
        .collect()
}

fn trees_equal(got: &BTreeMap<String, String>, want: &Value, what: &str) {
    let want: BTreeMap<String, String> = want
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.as_str().unwrap().replace("\r\n", "\n")))
        .collect();
    assert_eq!(got, &want, "{what}");
}

/// Sets a module scenario up as the golden's generator did.
fn module_setup(r: &Rig, case: &Value) {
    for device in case["devices"].as_array().unwrap() {
        r.store
            .ensure_device_dir(device[0].as_str().unwrap(), device[1].as_str().unwrap())
            .unwrap();
    }
    for (rel, data) in case["files"].as_object().unwrap() {
        let path = r.modules.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, data.as_str().unwrap()).unwrap();
    }
    // The kept copies: named by their content.
    for pic in case["side"]["pictures"].as_array().into_iter().flatten() {
        let Some(kept) = pic.get("kept").and_then(Value::as_str) else {
            continue;
        };
        if let Some(data) = case["kept"].get(kept).and_then(Value::as_str) {
            let name = r.history.keep_file(data.as_bytes(), &format!("{kept}.png"));
            assert_eq!(
                name,
                pic["keptFile"].as_str().unwrap(),
                "kept name of {kept}"
            );
        }
    }
    if case["name"].as_str().unwrap().contains("can't be written") {
        std::fs::create_dir_all(r.modules.join("Test Stick/module.json")).unwrap();
    }
}

#[test]
fn restoring_a_module_file_leaves_what_python_leaves() {
    let doc = golden();
    for (n, case) in doc["modules"].as_array().unwrap().iter().enumerate() {
        let name = case["name"].as_str().unwrap();
        let r = rig(&format!("module-{n}"));
        module_setup(&r, case);
        trees_equal(
            &tree(&r.modules),
            &case["before"],
            &format!("{name}: before"),
        );
        r.history.flush();
        r.heard.lock().unwrap().clear();
        let (ok, message) = r.host.restore_module(
            &entry_of(&case["entry"]),
            case["side"].as_object().unwrap(),
            r.history.as_ref(),
        );
        let want = &case["result"];
        assert_eq!(ok, want[0].as_bool().unwrap(), "{name}: ok ({message})");
        let want_message = want[1].as_str().unwrap();
        // Question 22 a: the file's own name and the reason in plain words; the OS's own words
        // (they carry a temporary file's name) go to the log.
        assert_eq!(message, want_message, "{name}");
        assert!(
            !message.contains("WinError") && !message.contains("Errno"),
            "{name}: {message}"
        );
        trees_equal(&tree(&r.modules), &case["tree"], &format!("{name}: after"));
        let heard = r.heard.lock().unwrap().clone();
        if ok {
            // `_changed_everywhere`.
            assert_eq!(heard, ["configChanged", "profileChanged"], "{name}");
        } else {
            assert!(heard.is_empty(), "{name}: {heard:?}");
        }
        let entries: Vec<Value> = module_entries(&r);
        let want_entries: Vec<Value> = case["entries"].as_array().unwrap().clone();
        assert_eq!(entries, want_entries, "{name}: History entries");
    }
}

// ---- settings --------------------------------------------------------------------------------

fn setting_of_registered(initial: &Value, kind: &str) -> Setting {
    match kind {
        "float" => Setting::Float(initial.as_f64().unwrap()),
        "int" => Setting::Int(initial.as_i64().unwrap()),
        "bool" => Setting::Bool(initial.as_bool().unwrap()),
        "string" => Setting::Text(initial.as_str().unwrap().to_owned()),
        _ => Setting::Json(initial.clone()),
    }
}

fn register_settings(r: &Rig) -> Vec<(String, String, String, String, Value)> {
    let doc = golden();
    let mut out = Vec::new();
    for row in doc["registered"].as_array().unwrap() {
        let [section, group, name, kind, initial, props] = row.as_array().unwrap().as_slice()
        else {
            panic!("a registered row has six parts");
        };
        let (section, group, name, kind) = (
            section.as_str().unwrap(),
            group.as_str().unwrap(),
            name.as_str().unwrap(),
            kind.as_str().unwrap(),
        );
        let property = match kind {
            "float" => PropertyType::Float,
            "int" => PropertyType::Int,
            "bool" => PropertyType::Bool,
            "string" => PropertyType::String,
            _ => PropertyType::List,
        };
        r.config
            .register(
                section,
                group,
                name,
                property,
                setting_of_registered(initial, kind),
                "test",
                props.as_object().unwrap().clone(),
                true,
            )
            .unwrap();
        out.push((
            section.to_owned(),
            group.to_owned(),
            name.to_owned(),
            kind.to_owned(),
            initial.clone(),
        ));
    }
    out
}

/// `type(v).__name__:v` as the generator wrote it.
fn shown_values(
    r: &Rig,
    registered: &[(String, String, String, String, Value)],
) -> BTreeMap<String, String> {
    registered
        .iter()
        .map(|(s, g, n, ..)| {
            let value = r.config.value(s, g, n).unwrap();
            let shown = match value {
                Setting::Text(t) => format!("str:{t}"),
                Setting::Int(i) => format!("int:{i}"),
                Setting::Bool(b) => format!("bool:{}", if b { "True" } else { "False" }),
                Setting::Float(f) => format!("float:{}", value_repr(&json!(f))),
                Setting::Json(j) => format!("list:{}", value_repr(&j)),
                other => panic!("{other:?}"),
            };
            (format!("{s}/{g}/{n}"), shown)
        })
        .collect()
}

#[test]
fn restoring_settings_leaves_what_python_leaves() {
    let doc = golden();
    let r = rig("settings");
    let registered = register_settings(&r);
    for case in doc["settings"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        for (s, g, n, kind, initial) in &registered {
            r.config
                .set(s, g, n, setting_of_registered(initial, kind))
                .unwrap();
        }
        let side = case["side"].as_object().unwrap();
        // `History::restore_settings`, step by step.
        r.heard.lock().unwrap().clear();
        let result = match r.host.settings_values(Some(side)) {
            Err(message) => (false, message),
            Ok(values) => {
                for (section, group, key, value) in &values {
                    r.host.set_setting(section, group, key, value);
                }
                r.host.settings_changed();
                (true, "Settings restored.".to_owned())
            }
        };
        let want = &case["result"];
        assert_eq!(result.0, want[0].as_bool().unwrap(), "{name}");
        assert_eq!(result.1, want[1].as_str().unwrap(), "{name}");
        let got = shown_values(&r, &registered);
        let want_values: BTreeMap<String, String> = case["values"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned()))
            .collect();
        assert_eq!(got, want_values, "{name}");
        assert_eq!(
            *r.heard.lock().unwrap(),
            if result.0 {
                vec!["configChanged"]
            } else {
                vec![]
            },
            "{name}"
        );
    }
}

#[test]
fn a_restore_of_settings_through_history_applies_at_once_or_sets() {
    let r = rig("settings-history");
    let registered = register_settings(&r);
    let applied = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&applied);
    r.history.register_apply_now(
        ("global", "ui", "ui-scale"),
        Box::new(move |value: &Value| {
            seen.lock().unwrap().push(value.clone());
            true
        }),
    );
    let id = r.history.write_now(
        "settings",
        "Changed ui-scale, keep-days",
        json!({"keys": ["global/ui/ui-scale", "global/history/keep-days"]}),
        json!({"global/ui/ui-scale": "1.0", "global/history/keep-days": "90"}),
        json!({"global/ui/ui-scale": "2.0", "global/history/keep-days": "10"}),
        "settings",
    );
    let out = r.history.restore(&id, "after", false);
    assert!(out.ok, "{}", out.message);
    // The scale is put back through its own control; the other is an ordinary setting.
    assert_eq!(*applied.lock().unwrap(), vec![json!(2.0)]);
    let shown = shown_values(&r, &registered);
    assert_eq!(shown["global/history/keep-days"], "int:10");
    assert_eq!(shown["global/ui/ui-scale"], "float:1.0");
}

// ---- the open profile ----------------------------------------------------------------------------

/// The device of the test profile (connected in the test world).
const STICK: &str = "11111111-1111-4111-8111-111111111111";

/// A version 17 profile: button 1 reaches `a`; buttons 2 and 5 both reach `x`.
fn input_profile() -> String {
    let input = |id: u32, start: &str, to: &str| {
        format!(
            "<input><device-id>{STICK}</device-id><input-type>button</input-type>\
             <mode>Default</mode><input-id>{id}</input-id><binding id=\"{start}\">\
             <behavior>button</behavior><connect id=\"c{id}\" to=\"{to}\"/></binding></input>"
        )
    };
    let note = |id: &str, label: &str| {
        format!(
            "<action id=\"{id}\" type=\"description\"><property type=\"string\">\
             <name>action-label</name><value>{label}</value></property></action>"
        )
    };
    format!(
        "<?xml version=\"1.0\" ?><profile version=\"17\"><inputs>{}{}{}</inputs>\
         <settings><startup-mode>Last Active</startup-mode>\
         <macro-default-delay>0.05</macro-default-delay></settings><library>{}{}</library>\
         <modes><mode>Default</mode></modes><scripts/><devices/></profile>",
        input(1, "s1", "a"),
        input(2, "s2", "x"),
        input(5, "s5", "x"),
        note("a", "alone"),
        note("x", "shared"),
    )
}

/// The rig with `input_profile` open at `p.xml`.
fn input_rig(tag: &str) -> (Rig, PathBuf) {
    let r = rig(tag);
    let profile = r.w.dir.0.join("p.xml");
    std::fs::write(&profile, input_profile()).unwrap();
    r.w.host.load(&profile).unwrap();
    r.w.host.set_profile_path(Some(profile.clone()));
    (r, profile)
}

fn input_entry(profile: Option<&Path>, device: &str, kind: &str, id: &str, mode: &str) -> Entry {
    let named = profile.map_or_else(
        || "other.xml".to_owned(),
        |p| p.to_string_lossy().into_owned(),
    );
    entry_of(&json!({"subject": {
        "profile": named, "profileName": "p.xml", "deviceId": device,
        "inputType": kind, "inputId": id, "mode": mode}}))
}

fn snapshot_of(input: &str, actions: &[&str]) -> Entry {
    entry_of(&json!({"input": input, "actions": actions}))
}

/// 08 S40: what a restore says when it can't put an input back, and nothing changes.
#[test]
fn restoring_an_input_says_why_it_cant_and_changes_nothing() {
    let (r, profile) = input_rig("input-refused");
    let before = r.w.host.with_open(|m| m.xml_text());
    let cases = [
        (
            input_entry(None, STICK, "button", "1", "Default"),
            "Open p.xml first.",
        ),
        (
            input_entry(Some(&profile), "nonsense", "button", "1", "Default"),
            "That device isn't known.",
        ),
        (
            input_entry(Some(&profile), STICK, "button", "x", "Default"),
            "It couldn't be restored: the saved value 'x' isn't a whole number",
        ),
    ];
    for (entry, said) in cases {
        let got = r.host.restore_input(&entry, None);
        assert_eq!(got, (false, said.to_owned()));
    }
    assert_eq!(r.w.host.with_open(|m| m.xml_text()), before);
}

/// 08 S40: an input's boxes go back as an unsaved change; a box another control also reaches
/// stays one box, takes the entry's settings, and the message names the other control. Fails
/// today: the restore read `<action-configuration>` and said nothing of other controls.
#[test]
fn a_restored_input_keeps_a_shared_box_one_and_names_the_other_control() {
    let (r, profile) = input_rig("input-shared");
    let start = format!(
        "<input><device-id>{STICK}</device-id><input-type>button</input-type><mode>Default</mode>\
         <input-id>5</input-id><binding id=\"s5\"><behavior>button</behavior>\
         <connect id=\"c5\" to=\"x\"/></binding></input>"
    );
    let boxed = "<action id=\"x\" type=\"description\"><property type=\"string\">\
         <name>action-label</name><value>was</value></property></action>";
    let side = snapshot_of(&start, &[boxed]);
    let entry = input_entry(Some(&profile), STICK, "button", "5", "Default");
    r.heard.lock().unwrap().clear();
    let (ok, said) = r.host.restore_input(&entry, Some(&side));
    assert!(ok, "{said}");
    assert!(said.starts_with("Restored into the open profile. Save the profile to keep it."));
    assert!(said.contains("Description is also used by"), "{said}");
    assert!(said.contains("Button 2 in Default"), "{said}");
    let xml = r.w.host.with_open(|m| m.xml_text());
    assert_eq!(xml.matches("type=\"description\"").count(), 2, "{xml}");
    assert!(xml.contains("<value>was</value>"));
    assert_eq!(
        *r.heard.lock().unwrap(),
        ["configChanged", "profileChanged"]
    );
}

/// C6 (post-C batch 2, the lead: "a shared box may be restored (04 S74), and the notice names
/// every other input it changed"; V3's `ProfileModel::restore_input`): restoring Button 5 puts
/// the shared box back with other content, so Button 2's actions changed too; the notice says
/// so after the "also used by" line, both kept. FAILS without V3's app hunk (ca52d5275): the
/// notice named the other control only as a user of the box.
#[test]
fn a_restored_shared_box_names_the_other_input_it_changed() {
    let (r, profile) = input_rig("input-shared-changed");
    let start = format!(
        "<input><device-id>{STICK}</device-id><input-type>button</input-type><mode>Default</mode>\
         <input-id>5</input-id><binding id=\"s5\"><behavior>button</behavior>\
         <connect id=\"c5\" to=\"x\"/></binding></input>"
    );
    let boxed = "<action id=\"x\" type=\"description\"><property type=\"string\">\
         <name>action-label</name><value>was</value></property></action>";
    let side = snapshot_of(&start, &[boxed]);
    let entry = input_entry(Some(&profile), STICK, "button", "5", "Default");
    let (ok, said) = r.host.restore_input(&entry, Some(&side));
    assert!(ok, "{said}");
    let used = said
        .find(" is also used by ")
        .expect("the used-by line stays");
    let changed = said
        .find(" This also changed the actions of ")
        .unwrap_or_else(|| panic!("no C6 line: {said}"));
    assert!(used < changed, "used, then changed: {said}");
    assert!(said[changed..].contains("Button 2 in Default"), "{said}");
    assert!(said.ends_with('.'), "{said}");
}

/// 08 S145, 16 S302: an input saved before the Binding Flow Editor is put back in the new layout,
/// and the entry's side is not changed. Fails today: no converter.
#[test]
fn an_old_layout_input_is_put_back_in_the_new_layout() {
    let (r, profile) = input_rig("input-old");
    let old_input = format!(
        "<input><device-id>{STICK}</device-id><input-type>button</input-type><mode>Default</mode>\
         <input-id>1</input-id><action-configuration><root-action>r</root-action>\
         <behavior>button</behavior></action-configuration></input>"
    );
    let old_actions = [
        "<action id=\"r\" type=\"root\"><actions><action-id>m</action-id></actions></action>",
        "<action id=\"m\" type=\"description\"><property type=\"string\"><name>action-label</name>\
         <value>old</value></property></action>",
    ];
    let side = snapshot_of(&old_input, &old_actions);
    let kept = side.clone();
    let entry = input_entry(Some(&profile), STICK, "button", "1", "Default");
    let (ok, said) = r.host.restore_input(&entry, Some(&side));
    assert!(ok, "{said}");
    let xml = r.w.host.with_open(|m| m.xml_text());
    assert!(xml.contains("<value>old</value>"), "{xml}");
    assert!(xml.contains("<binding "));
    assert!(!xml.contains("action-configuration") && !xml.contains("root-action"));
    assert_eq!(side, kept);
}

/// 04 S49 (D-04-NO-PROFILE-EDITS-RUNNING): while a Run goes, History Restore of an input puts
/// nothing back and says nothing; after Stop it works.
#[test]
fn restoring_an_input_does_nothing_while_a_run_goes() {
    let (r, profile) = input_rig("input-locked");
    let entry = input_entry(Some(&profile), STICK, "button", "1", "Default");
    let running = Arc::new(AtomicBool::new(true));
    let flag = Arc::clone(&running);
    *r.w.env.run_going.lock().unwrap() = Some(Arc::new(move || flag.load(Ordering::SeqCst)));
    let before = r.w.host.with_open(|m| m.xml_text());
    r.heard.lock().unwrap().clear();
    assert_eq!(r.host.restore_input(&entry, None), (false, String::new()));
    assert_eq!(
        r.w.host.with_open(|m| m.xml_text()),
        before,
        "nothing put back"
    );
    assert!(r.heard.lock().unwrap().is_empty(), "nothing announced");
    running.store(false, Ordering::SeqCst);
    let (ok, _) = r.host.restore_input(&entry, None);
    assert!(ok, "after Stop it is put back");
}

// ---- the Device Library --------------------------------------------------------------------------

#[test]
fn a_library_restore_knows_which_side_it_puts_back() {
    let r = rig("library");
    // Nothing on the side: nothing to put back.
    let entry = entry_of(&json!({"before": {}, "after": {}}));
    assert_eq!(
        r.host.restore_library(&entry, entry["before"].as_object()),
        (false, "There's nothing to restore.".to_owned())
    );
    assert_eq!(
        r.host.restore_library(&entry, None),
        (false, "There's nothing to restore.".to_owned())
    );
    // The side that is the entry's "before" is put back as "Restored", the other as
    // "Reapplied" (`which = "before" if side is entry.get("before") else "after"`).
    let entry = entry_of(&json!({
        "before": {"text": null, "files": []},
        "after": {"text": null, "files": []},
    }));
    let (ok, text) = r.host.restore_library(&entry, entry["before"].as_object());
    assert!(ok, "{text}");
    assert_eq!(
        text,
        "Restored the Device Library change; later changes stay."
    );
    let (ok, text) = r.host.restore_library(&entry, entry["after"].as_object());
    assert!(ok, "{text}");
    assert_eq!(
        text,
        "Reapplied the Device Library change; later changes stay."
    );
}

// ---- races -------------------------------------------------------------------------------------

fn keep_and_entry(r: &Rig, round: usize) -> (String, Entry) {
    let data = format!("picture of round {round}");
    let kept = r.history.keep_file(data.as_bytes(), "p.png");
    let guid = "AAAAAAAA-0000-0000-0000-000000000001";
    r.store.ensure_device_dir("Race Stick", guid).unwrap();
    let text = json!({"device": "Race Stick", "boundGuidLocal": guid,
        "nodes": [{"shape": "image", "src": "pictures/p.png"}], "claim": {"buttons": [round]}});
    let entry = json!({
        "area": "modules", "kind": "save", "title": "Saved Race Stick",
        "subject": {"deviceId": guid, "device": "Race Stick"},
        "before": {"text": null},
        "after": {"text": text.to_string(),
            "pictures": [{"ref": "pictures/p.png", "keptFile": kept}]},
    });
    (kept, entry_of(&entry))
}

/// A restore while the writer is busy with other entries: the restore waits for nothing it
/// does not own, the module file and its picture are whole afterwards, and every entry the
/// other thread recorded is written.
#[test]
fn a_restore_while_the_writer_writes_leaves_whole_files_and_every_entry() {
    for round in 0..4 {
        let r = rig(&format!("race-writer-{round}"));
        let (_kept, entry) = keep_and_entry(&r, round);
        let id = r.history.write_now(
            "modules",
            "Saved Race Stick",
            json!({"deviceId": "AAAAAAAA-0000-0000-0000-000000000001", "device": "Race Stick"}),
            json!({"text": null}),
            entry["after"].clone(),
            "save",
        );
        let history = Arc::clone(&r.history);
        let writer = spawn("race recorder", move || {
            for n in 0..60 {
                history.record(
                    "settings",
                    &format!("Changed thing {n}"),
                    json!({"keys": [format!("global/x/k{n}")]}),
                    json!({format!("global/x/k{n}"): "a"}),
                    json!({format!("global/x/k{n}"): "b"}),
                    "settings",
                );
            }
            Ok::<(), String>(())
        });
        let out = r.history.restore(&id, "after", false);
        writer.join().unwrap();
        assert!(out.ok, "{}", out.message);
        assert_eq!(out.message, "Restored Race Stick/module.json.");
        let module = r.modules.join("Race Stick/module.json");
        let text = std::fs::read_to_string(&module).unwrap();
        assert!(
            serde_json::from_str::<Value>(&text).is_ok(),
            "whole: {text}"
        );
        assert_eq!(
            std::fs::read_to_string(r.modules.join("Race Stick/pictures/p.png")).unwrap(),
            format!("picture of round {round}")
        );
        r.history.flush();
        assert_eq!(r.history.entries(Some("settings")).len(), 60);
        // The restore is one group linked to the entry it restored.
        let groups: Vec<_> = r
            .history
            .entries(Some("modules"))
            .into_iter()
            .filter(|e| e.get("of") == Some(&json!(id)))
            .collect();
        assert_eq!(groups.len(), 1, "{round}");
        let kinds: Vec<_> = groups.iter().map(|g| g["kind"].clone()).collect();
        assert!(kinds
            .iter()
            .all(|k| *k == json!(GROUP_KIND) || *k == json!("save")));
    }
}

/// Two restores in a row, the second asked before the writer has written the first one's
/// entry (the History window asks from the main thread, one at a time): each is a group of
/// its own, linked to the entry it restored, and the second one's version is the file's.
#[test]
fn two_restores_queued_back_to_back_are_two_groups() {
    for round in 0..6 {
        let r = rig(&format!("race-queued-{round}"));
        let (ids, guid) = two_saves(&r);
        let first = r.history.restore(&ids[0], "after", false);
        let second = r.history.restore(&ids[1], "after", false);
        assert!(
            first.ok && second.ok,
            "{} / {}",
            first.message,
            second.message
        );
        let text = std::fs::read_to_string(r.modules.join("Race Stick/module.json")).unwrap();
        let doc: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(doc["claim"]["buttons"][0], json!(2), "{text}");
        assert_eq!(doc["boundGuidLocal"], json!(guid));
        r.history.flush();
        let all = r.history.entries(Some("modules"));
        let mut linked: Vec<String> = all
            .iter()
            .filter_map(|e| e.get("of").and_then(Value::as_str).map(str::to_owned))
            .collect();
        linked.sort();
        let mut want = ids.clone();
        want.sort();
        assert_eq!(linked, want, "round {round}: one group per restore");
    }
}

fn two_saves(r: &Rig) -> (Vec<String>, &'static str) {
    let guid = "AAAAAAAA-0000-0000-0000-000000000001";
    r.store.ensure_device_dir("Race Stick", guid).unwrap();
    let mut ids = Vec::new();
    for (n, kind) in ["one", "two"].iter().enumerate() {
        let text = json!({"device": "Race Stick", "boundGuidLocal": guid,
            "claim": {"buttons": [n + 1]}})
        .to_string();
        ids.push(r.history.write_now(
            "modules",
            &format!("Saved {kind}"),
            json!({"deviceId": guid, "device": "Race Stick"}),
            json!({"text": null}),
            json!({"text": text}),
            "save",
        ));
    }
    (ids, guid)
}

/// Two restores asked from two threads at once: History holds one group at a time, so what
/// is promised is only that neither fails and the module file is whole, the one or the other.
#[test]
fn two_restores_from_two_threads_leave_a_whole_file() {
    for round in 0..4 {
        let r = rig(&format!("race-two-{round}"));
        let (ids, _) = two_saves(&r);
        let (a, b) = (Arc::clone(&r.history), Arc::clone(&r.history));
        let (ia, ib) = (ids[0].clone(), ids[1].clone());
        let first = spawn("restore one", move || {
            Ok::<_, String>(a.restore(&ia, "after", false))
        });
        let second = spawn("restore two", move || {
            Ok::<_, String>(b.restore(&ib, "after", false))
        });
        let (x, y) = (first.join().unwrap(), second.join().unwrap());
        assert!(x.ok && y.ok, "{} / {}", x.message, y.message);
        let text = std::fs::read_to_string(r.modules.join("Race Stick/module.json")).unwrap();
        let doc: Value = serde_json::from_str(&text).unwrap();
        let buttons = doc["claim"]["buttons"][0].as_i64().unwrap();
        assert!(buttons == 1 || buttons == 2, "{text}");
        r.history.flush();
    }
}

/// A Restore of a deleted device puts an import backup back in its own place, but never over a
/// newer file of that name with other bytes (the folder was made again): that one stays and the
/// restored copy goes beside it. Old code wrote over it.
#[test]
fn an_import_backup_is_not_put_over_a_newer_file_of_its_name() {
    let dir = std::env::temp_dir().join(format!("gp-imported-beside-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let dest = dir.join("module 1.json");
    // Nothing there: its own place.
    assert_eq!(beside_a_newer_file(dest.clone(), b"old"), dest);
    // The same bytes there: its own place (nothing is lost).
    std::fs::write(&dest, b"old").unwrap();
    assert_eq!(beside_a_newer_file(dest.clone(), b"old"), dest);
    // Newer bytes: it goes beside, and again beside that.
    std::fs::write(&dest, b"newer").unwrap();
    let second = dir.join("module 1 (2).json");
    assert_eq!(beside_a_newer_file(dest.clone(), b"old"), second);
    std::fs::write(&second, b"other").unwrap();
    assert_eq!(
        beside_a_newer_file(dest.clone(), b"old"),
        dir.join("module 1 (3).json")
    );
    assert_eq!(std::fs::read(&dest).unwrap(), b"newer");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_bad_saved_setting_value_is_described_in_plain_words() {
    let r = rig("settings-plain");
    register_settings(&r);
    let one = |key: &str, text: &str| {
        let mut side = serde_json::Map::new();
        side.insert(key.to_owned(), json!(text));
        r.host.settings_values(Some(&side)).unwrap_err()
    };
    let float = one("global/ui/ui-scale", "abc");
    assert_eq!(
        float,
        "It couldn't be restored: the saved value 'abc' of 'UI scale' isn't a decimal number."
    );
    assert!(!float.contains("could not convert"));
    let int = one("global/history/keep-days", "x");
    assert!(!int.contains("invalid literal"), "{int}");
    assert!(int.ends_with("isn't a whole number."), "{int}");
    let flag = one("global/ui/flag", "7");
    assert!(!flag.contains("Invalid bool"), "{flag}");
    assert!(flag.ends_with("isn't yes or no."), "{flag}");
    let key = one("nonsense", "1");
    assert!(!key.contains("unpack"), "{key}");
    assert_eq!(
        key,
        "It couldn't be restored: the saved setting name 'nonsense' isn't in the form section/group/name."
    );
}
