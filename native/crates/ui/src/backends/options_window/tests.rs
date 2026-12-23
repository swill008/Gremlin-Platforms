// SPDX-License-Identifier: GPL-3.0-only

//! The Options window backend against what the old program's `OptionsWindowBackend` answered for the
//! program's real settings (`test/golden_files/options_backend.json`), and the changes it
//! makes through the owners.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use gremlin_core::clock::SystemClock;
use gremlin_core::config::{Config, HatDirection, PropertyType, Value as Setting};
use gremlin_core::notices::{Delivery, NoticeHub, Topic};
use serde_json::{json, Map, Value as Json};

use super::layout;
use super::*;
use crate::backends::test_support::hub;

const GOLDEN: &str = include_str!("../../../../../../test/golden_files/options_backend.json");

fn golden() -> Json {
    serde_json::from_str(GOLDEN).expect("golden is JSON")
}

fn key_of(json: &Json) -> Key {
    let parts: Vec<&str> = json
        .as_array()
        .expect("key")
        .iter()
        .map(|p| p.as_str().expect("text"))
        .collect();
    (parts[0].into(), parts[1].into(), parts[2].into())
}

/// The registered value as the setting owner holds it.
fn typed(kind: &str, value: &Json) -> Setting {
    let text = || value.as_str().expect("text value").to_owned();
    match kind {
        "int" => Setting::Int(value.as_i64().expect("int")),
        "float" => Setting::Float(value.as_f64().expect("float")),
        "bool" => Setting::Bool(value.as_bool().expect("bool")),
        "path" => Setting::path(&text()),
        "hat_direction" => Setting::Hat(HatDirection::from_name(&text()).expect("hat")),
        "string" | "selection" | "input_type" | "axis_mode" | "activation-mode" | "uuid"
        | "point2d" => Setting::Text(text()),
        _ => Setting::Json(value.clone()),
    }
}

fn temp_path(tag: &str) -> std::path::PathBuf {
    use std::sync::atomic::AtomicU32;
    static N: AtomicU32 = AtomicU32::new(0);
    let n = N.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("gremlin-j2w1b-{}-{tag}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir.join("configuration.json")
}

fn config_from_golden(tag: &str) -> Arc<Config> {
    let config = Config::open(temp_path(tag), Arc::new(SystemClock));
    for entry in golden()["registrations"].as_array().expect("list") {
        let kind = entry["type"].as_str().expect("type");
        let key = key_of(&entry["key"]);
        let props: Map<String, Json> = entry["properties"].as_object().cloned().unwrap_or_default();
        config
            .register(
                &key.0,
                &key.1,
                &key.2,
                PropertyType::from_name(kind).expect("type name"),
                typed(kind, &entry["value"]),
                entry["description"].as_str().unwrap_or(""),
                props,
                entry["expose"].as_bool().expect("expose"),
            )
            .unwrap_or_else(|e| panic!("register {key:?}: {e}"));
    }
    Arc::new(config)
}

fn rows_from_golden() -> Vec<RowOption> {
    golden()["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .map(|r| RowOption {
            key: key_of(&r["key"]),
            description: r["description"].as_str().expect("text").to_owned(),
            qml_path: r["qml"].as_str().expect("text").to_owned(),
        })
        .collect()
}

#[derive(Default)]
struct FakeStartup {
    read: Mutex<Option<bool>>,
    note: Mutex<Option<String>>,
    allow: Mutex<bool>,
    writes: Mutex<Vec<bool>>,
}

impl StartupEntry for FakeStartup {
    fn read(&self) -> Option<bool> {
        *self.read.lock().unwrap()
    }
    fn note(&self) -> Option<String> {
        self.note.lock().unwrap().clone()
    }
    fn write(&self, on: bool) -> bool {
        self.writes.lock().unwrap().push(on);
        *self.allow.lock().unwrap()
    }
}

struct FakeProcesses;

impl ProcessList for FakeProcesses {
    fn processes(&self) -> Vec<String> {
        vec!["b.exe".into(), "a.exe".into()]
    }
}

struct Rig {
    backend: RustOptionsWindowBackend,
    config: Arc<Config>,
    startup: Arc<FakeStartup>,
    config_changed: Arc<AtomicUsize>,
}

fn rig(tag: &str) -> Rig {
    let config = config_from_golden(tag);
    let (notices, _main) = hub();
    let config_changed = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&config_changed);
    notices.subscribe(
        Topic::ConfigChanged,
        Delivery::Auto,
        Arc::new(move |_| {
            counter.fetch_add(1, Ordering::SeqCst);
        }),
    );
    let startup = Arc::new(FakeStartup::default());
    let backend = RustOptionsWindowBackend::new(
        config.clone(),
        rows_from_golden(),
        notices,
        startup.clone(),
        Arc::new(FakeProcesses),
    );
    Rig {
        backend,
        config,
        startup,
        config_changed,
    }
}

/// A model value as the golden writes it.
fn as_json(value: &Value) -> Json {
    match value {
        Value::None => Json::Null,
        Value::Bool(b) => json!(b),
        Value::Int(i) => json!(i),
        Value::Float(f) => json!(f),
        Value::Text(t) => json!(t),
        Value::List(items) => Json::Array(items.iter().map(as_json).collect()),
        Value::Map(pairs) => {
            Json::Object(pairs.iter().map(|(k, v)| (k.clone(), as_json(v))).collect())
        }
    }
}

fn keys_json(keys: &[Key]) -> Json {
    Json::Array(keys.iter().map(|k| json!([k.0, k.1, k.2])).collect())
}

fn display_groups(json: &Json) -> Vec<DisplayGroup> {
    json.as_array()
        .expect("groups")
        .iter()
        .map(|g| DisplayGroup {
            title: g[0].as_str().expect("title").to_owned(),
            keys: g[1].as_array().expect("keys").iter().map(key_of).collect(),
        })
        .collect()
}

#[test]
fn the_sections_are_what_python_listed() {
    let r = rig("sections");
    let got: Vec<Json> = r
        .backend
        .sections()
        .iter()
        .map(|s| {
            let groups: Vec<Json> = s
                .groups
                .as_ref()
                .expect("groups")
                .iter()
                .map(|g| json!([g.title, keys_json(&g.keys)]))
                .collect();
            json!([s.title, groups])
        })
        .collect();
    assert_eq!(Json::Array(got), golden()["sections"]);
}

/// Gripe 113: Options has no OSC page; OSC's settings are in OSC's Module Setup. Fails on the old
/// layout, which held a page "OSC" with the one `module-setup` row.
#[test]
fn options_has_no_osc_page_and_no_module_setup_row() {
    let r = rig("no_osc_page");
    let titles: Vec<String> = r.backend.sections().into_iter().map(|s| s.title).collect();
    assert!(!titles.contains(&"OSC".to_owned()), "{titles:?}");
    assert!(r
        .backend
        .sections()
        .iter()
        .flat_map(|s| s.groups.iter().flatten())
        .flat_map(|g| g.keys.iter())
        .all(|k| k.2 != "module-setup"));
}

#[test]
fn show_whats_new_after_an_update_is_the_row_below_check_for_updates() {
    // 01 S204 (D-WN-CHANGELOG): Options > General > Startup and Tray, directly below Check for
    // updates, named as the spec says, with the sentence that explains it. Fails on the old
    // code: there was no such row.
    let r = rig("whats_new_row");
    let startup = r
        .backend
        .sections()
        .into_iter()
        .next()
        .and_then(|s| s.groups)
        .and_then(|groups| groups.into_iter().find(|g| g.title == "Startup and Tray"))
        .expect("the General section's Startup and Tray group");
    let names: Vec<&str> = startup.keys.iter().map(|k| k.2.as_str()).collect();
    assert_eq!(
        &names[..2],
        ["check-for-updates", "show-whats-new-after-update"]
    );
    let k = key("global", "general", "show-whats-new-after-update");
    assert_eq!(layout::row_name(&k), "Show What's New after an update");
    assert_eq!(
        r.backend.entry_description(&k),
        "After an update, show a bar that says what changed. The notes are always in Help \u{203a} What's New."
    );
}

#[test]
fn the_group_rows_are_what_python_listed() {
    let r = rig("group_rows");
    for case in golden()["group_rows"].as_array().expect("cases") {
        let section = case["section"].as_str().expect("section");
        let groups = (!case["groups"].is_null()).then(|| display_groups(&case["groups"]));
        let got: Vec<Json> = r
            .backend
            .group_rows(section, groups.as_deref())
            .iter()
            .map(|g| {
                json!([
                    g.heading,
                    g.keys.as_ref().map_or(Json::Null, |k| keys_json(k)),
                    g.stored
                ])
            })
            .collect();
        assert_eq!(Json::Array(got), case["out"], "{section:?} {groups:?}");
    }
}

#[test]
fn the_entry_keys_are_what_python_listed() {
    let r = rig("entry_keys");
    for case in golden()["entry_keys"].as_array().expect("cases") {
        let keys: Option<Vec<Key>> = (!case["keys"].is_null()).then(|| {
            case["keys"]
                .as_array()
                .expect("keys")
                .iter()
                .map(key_of)
                .collect()
        });
        let got = r.backend.entry_keys(
            case["section"].as_str().expect("section"),
            case["group"].as_str().expect("group"),
            keys.as_deref(),
        );
        assert_eq!(keys_json(&got), case["out"], "{case}");
    }
}

#[test]
fn every_role_of_every_setting_is_what_python_answered() {
    let r = rig("roles");
    let mut checked = 0;
    for case in golden()["entry_values"].as_array().expect("cases") {
        let key = key_of(&case["key"]);
        for (role, name) in EntryRole::ALL {
            let wanted = &case["roles"][name];
            if wanted.get("raised").is_some() {
                continue;
            }
            let got = as_json(&r.backend.entry_value(&key, role));
            assert_eq!(&got, wanted, "{key:?} {name}");
            checked += 1;
        }
        assert_eq!(
            json!(r.backend.entry_description(&key)),
            case["description"],
            "{key:?} description"
        );
        assert_eq!(
            json!(r.backend.full_title(&key)),
            case["full_title"],
            "{key:?}"
        );
        assert_eq!(json!(layout::row_name(&key)), case["title"], "{key:?}");
    }
    assert!(checked > 200, "{checked}");
}

#[test]
fn titles_search_text_and_dependencies_are_what_python_answered() {
    let r = rig("titles");
    for case in golden()["titles"].as_array().expect("cases") {
        let got = layout::entry_title(
            case["name"].as_str().expect("name"),
            case["key"].as_str().expect("key"),
        );
        assert_eq!(json!(got), case["out"], "{case}");
    }
    for case in golden()["search_text"].as_array().expect("cases") {
        assert_eq!(
            json!(r.backend.search_text(case["in"].as_str().expect("in"))),
            case["out"],
            "{case}"
        );
    }
    for case in golden()["depends_on"].as_array().expect("cases") {
        assert_eq!(
            json!(r
                .backend
                .depends_on(&key_of(&case["key"]), &key_of(&case["changed"]))),
            case["out"],
            "{case}"
        );
    }
}

#[test]
fn the_list_settings_are_what_python_read() {
    let r = rig("lists");
    let priorities: Vec<Json> = r
        .backend
        .action_priorities()
        .iter()
        .map(|(n, s)| json!([n, s]))
        .collect();
    assert_eq!(Json::Array(priorities), golden()["priorities"]);
    let loading: Vec<Json> = r
        .backend
        .auto_loading()
        .iter()
        .map(|(p, e, on)| json!([p, e, on]))
        .collect();
    assert_eq!(Json::Array(loading), golden()["auto_loading"]);
}

fn key(s: &str, g: &str, n: &str) -> Key {
    (s.into(), g.into(), n.into())
}

#[test]
fn a_switch_is_stored_and_tells_the_hub() {
    let r = rig("switch");
    let k = key("global", "general", "check-for-updates");
    assert_eq!(r.backend.set_entry(&k, Value::Bool(false)), Some(true));
    assert_eq!(
        r.config.value(&k.0, &k.1, &k.2).unwrap(),
        Setting::Bool(false)
    );
    assert_eq!(r.config_changed.load(Ordering::SeqCst), 1);
    // The same value again is still "changed": Options emitted configChanged every time.
    assert_eq!(r.backend.set_entry(&k, Value::Bool(false)), Some(true));
    assert_eq!(r.config_changed.load(Ordering::SeqCst), 2);
}

#[test]
fn a_choice_shown_in_other_words_is_stored_as_it_was() {
    let r = rig("choice");
    let k = key("global", "general", "device-change-behavior");
    assert_eq!(
        r.backend.set_entry(&k, Value::Text("Stop".into())),
        Some(true)
    );
    assert_eq!(
        r.config.value(&k.0, &k.1, &k.2).unwrap(),
        Setting::Text("Disable".into())
    );
    assert_eq!(
        r.backend.entry_value(&k, EntryRole::Value),
        Value::Text("Stop".into())
    );
    let k = key("profile", "automation", "no-profile-action");
    assert_eq!(
        r.backend.set_entry(&k, Value::Text("Keep running".into())),
        Some(true)
    );
    assert_eq!(
        r.config.value(&k.0, &k.1, &k.2).unwrap(),
        Setting::Text("keep".into())
    );
}

#[test]
fn the_default_profile_row_waits_for_its_choice() {
    let r = rig("waits");
    let row = key("profile", "automation", "default-profile");
    let choice = key("profile", "automation", "no-profile-action");
    r.backend
        .set_entry(&choice, Value::Text("Keep running".into()));
    assert_eq!(
        r.backend.entry_value(&row, EntryRole::Enabled),
        Value::Bool(false)
    );
    r.backend
        .set_entry(&choice, Value::Text("Load the default profile".into()));
    assert_eq!(
        r.backend.entry_value(&row, EntryRole::Enabled),
        Value::Bool(true)
    );
    assert!(r.backend.depends_on(&row, &choice));
}

#[test]
fn a_file_row_takes_text_and_shows_it_as_text() {
    let r = rig("path");
    let k = key("profile", "automation", "default-profile");
    assert_eq!(
        r.backend
            .set_entry(&k, Value::Text("C:/profiles/main.xml".into())),
        Some(true)
    );
    assert_eq!(
        r.config.value(&k.0, &k.1, &k.2).unwrap(),
        Setting::path("C:/profiles/main.xml")
    );
    assert_eq!(
        r.backend.entry_value(&k, EntryRole::Value),
        Value::Text("C:\\profiles\\main.xml".into())
    );
    assert_eq!(
        r.backend.set_entry(&k, Value::Text(String::new())),
        Some(true)
    );
    assert_eq!(
        r.backend.entry_value(&k, EntryRole::Value),
        Value::Text(String::new()),
        "no file chosen shows empty, not \".\""
    );
    let before = r.config_changed.load(Ordering::SeqCst);
    assert_eq!(r.backend.set_entry(&k, Value::Bool(true)), None);
    assert_eq!(r.config_changed.load(Ordering::SeqCst), before);
}

#[test]
fn a_refused_change_says_nothing_and_changes_nothing() {
    let r = rig("refused");
    assert_eq!(
        r.backend
            .set_entry(&key("no", "such", "setting"), Value::Bool(true)),
        None
    );
    let k = key("global", "general", "check-for-updates");
    let before = r.config.value(&k.0, &k.1, &k.2).unwrap();
    assert_eq!(
        r.backend.set_entry(&k, Value::Text("yes".into())),
        None,
        "wrong type"
    );
    assert_eq!(r.config.value(&k.0, &k.1, &k.2).unwrap(), before);
    assert_eq!(r.config_changed.load(Ordering::SeqCst), 0);
}

#[test]
fn start_with_windows_follows_windows_and_goes_through_its_writer() {
    let r = rig("startup");
    let k = key("global", "general", "start-with-windows");
    // The real store is blocked: the stored value shows.
    let stored = r.config.value(&k.0, &k.1, &k.2).unwrap();
    assert_eq!(
        r.backend.entry_value(&k, EntryRole::Value),
        Value::Bool(matches!(stored, Setting::Bool(true)))
    );
    *r.startup.read.lock().unwrap() = Some(true);
    assert_eq!(
        r.backend.entry_value(&k, EntryRole::Value),
        Value::Bool(true)
    );
    *r.startup.note.lock().unwrap() = Some("Off in Windows.".into());
    assert_eq!(
        r.backend.entry_value(&k, EntryRole::Description),
        Value::Text("Off in Windows.".into())
    );
    // Windows refuses: nothing is stored, nothing is announced, the row says "not changed".
    *r.startup.allow.lock().unwrap() = false;
    assert_eq!(r.backend.set_entry(&k, Value::Bool(true)), Some(false));
    assert_eq!(r.config.value(&k.0, &k.1, &k.2).unwrap(), stored);
    assert_eq!(r.config_changed.load(Ordering::SeqCst), 0);
    *r.startup.allow.lock().unwrap() = true;
    assert_eq!(r.backend.set_entry(&k, Value::Bool(true)), Some(true));
    assert_eq!(
        r.config.value(&k.0, &k.1, &k.2).unwrap(),
        Setting::Bool(true)
    );
    assert_eq!(*r.startup.writes.lock().unwrap(), [true, true]);
    assert_eq!(r.config_changed.load(Ordering::SeqCst), 1);
}

#[test]
fn the_add_action_menu_and_auto_loading_rows_are_saved_as_lists() {
    let r = rig("saved_lists");
    r.backend
        .set_action_priorities(&[("Macro".into(), false), ("Tempo".into(), true)]);
    assert_eq!(
        r.backend.action_priorities(),
        [("Macro".to_owned(), false), ("Tempo".to_owned(), true)]
    );
    r.backend
        .set_auto_loading(&[("a.xml".into(), "a.exe".into(), true)]);
    assert_eq!(
        r.backend.auto_loading(),
        [("a.xml".to_owned(), "a.exe".to_owned(), true)]
    );
    let stored = r
        .config
        .value("profile", "automation", "entries-auto-loading")
        .unwrap();
    assert_eq!(stored, Setting::Json(json!([["a.xml", "a.exe", true]])));
}

#[test]
fn a_damaged_list_reads_as_nothing() {
    let r = rig("damaged");
    r.config
        .set(
            "action",
            "general",
            "action-priorities",
            Setting::Json(json!([["Macro", true], ["broken"]])),
        )
        .unwrap();
    assert!(r.backend.action_priorities().is_empty());
}

#[test]
fn the_processes_come_from_their_owner() {
    let r = rig("processes");
    assert_eq!(r.backend.processes(), ["b.exe", "a.exe"]);
}

/// Gripe 78: the Auto-load entry is a line "Program" (box, pencil, Choose File..., Running
/// Programs...) and a line "Profile" (box, Choose File...), with backslashes. Fails on the old
/// source: three near-identical buttons above two unlabelled boxes.
#[test]
fn the_auto_load_entry_has_a_program_line_and_a_profile_line() {
    let src =
        include_str!("../../../../../../qml/OptionProfileAutoLoading.qml").replace("\r\n", "\n");
    for text in [
        "text: \"Program\"",
        "text: \"Profile\"",
        "text: \"Running Programs\\u2026\"",
    ] {
        assert!(src.contains(text), "{text}");
    }
    assert_eq!(src.matches("text: \"Choose File\\u2026\"").count(), 2);
    for old in ["Select Profile", "Browse Executable", "Select Executable"] {
        assert!(!src.contains(old), "{old}");
    }
    let program = src.find("text: \"Program\"").unwrap();
    let profile = src.find("text: \"Profile\"").unwrap();
    assert!(program < profile, "Program line first");
    // Paths from the running list are shown and kept with backslashes.
    assert!(src.contains("_root.backslashed(model.display)"));
}

/// Gripe 100: History's title for the HidHide switch uses the switch's own words, "Changed
/// Gaming devices only". Fails on the old code, which made "Gaming only" from the name.
#[test]
fn the_hidhide_switch_has_its_own_words_in_history() {
    assert_eq!(
        layout::entry_title("gaming-only", "display/hidhide/gaming-only"),
        "Gaming devices only"
    );
}

/// The Options backend over the program's own registry (every setting registered as at start).
fn registered_backend(tag: &str) -> RustOptionsWindowBackend {
    let path = temp_path(tag);
    let config = Arc::new(Config::open(path.clone(), Arc::new(SystemClock)));
    let here = path.parent().expect("its folder").display().to_string();
    gremlin_core::settings_registry::register_with(&config, &here, &here).expect("registered");
    let (notices, _main) = hub();
    RustOptionsWindowBackend::new(
        config,
        rows_from_golden(),
        notices,
        Arc::new(FakeStartup::default()),
        Arc::new(FakeProcesses),
    )
}

/// The setting names of Interface › Display, top to bottom.
fn interface_display(backend: &RustOptionsWindowBackend) -> Vec<String> {
    backend
        .sections()
        .into_iter()
        .find(|s| s.title == "Interface")
        .and_then(|s| s.groups)
        .and_then(|groups| groups.into_iter().find(|g| g.title == "Display"))
        .expect("Interface \u{203a} Display")
        .keys
        .into_iter()
        .map(|k| k.2)
        .collect()
}

/// 01 S223 (the approved picture `options-interface-software-drawing.png`): Draw with the
/// processor (software) is a row of Interface › Display, right under Ignore Windows display
/// scaling, a switch (a yes/no setting with no row of its own), off, with the sentence the
/// picture shows. The setting comes from the program's own registry. Fails on the old code: no
/// such setting and no such row.
#[test]
fn software_drawing_is_a_row_of_interface_display() {
    let backend = registered_backend("software_drawing");
    assert_eq!(
        interface_display(&backend),
        [
            "dark-mode",
            "ui-scale",
            "disable-windows-scaling",
            "software-drawing",
            "gdi-text"
        ]
    );
    let k = key("ui", "general", "software-drawing");
    assert_eq!(layout::row_name(&k), "Draw with the processor (software)");
    assert_eq!(
        as_json(&backend.entry_value(&k, EntryRole::DataType)),
        json!("bool")
    );
    assert_eq!(
        as_json(&backend.entry_value(&k, EntryRole::Value)),
        json!(false)
    );
    assert_eq!(
        backend.entry_description(&k),
        "Saves memory while windows are shown; uses more processor and more memory in the tray. \
         Takes effect after a restart."
    );
}

/// 01 S246 (the approved picture `options-interface-gdi-text.png`): Draw text with Windows GDI
/// (uses less memory) is the last row of Interface › Display, right under Draw with the processor
/// (software), a switch, on by default, with the sentence the picture shows. Fails on the old
/// code: no such setting and no such row.
#[test]
fn gdi_text_is_the_row_under_software_drawing_and_on_by_default() {
    let backend = registered_backend("gdi_text");
    let names = interface_display(&backend);
    let under = names
        .iter()
        .position(|n| n == "software-drawing")
        .expect("software drawing");
    assert_eq!(names.get(under + 1).map(String::as_str), Some("gdi-text"));
    assert_eq!(names.last().map(String::as_str), Some("gdi-text"));
    let k = key("ui", "general", "gdi-text");
    assert_eq!(
        layout::row_name(&k),
        "Draw text with Windows GDI (uses less memory)"
    );
    assert_eq!(
        as_json(&backend.entry_value(&k, EntryRole::DataType)),
        json!("bool")
    );
    assert_eq!(
        as_json(&backend.entry_value(&k, EntryRole::Value)),
        json!(true)
    );
    assert_eq!(
        backend.entry_description(&k),
        "Saves memory in the tray. Text looks the same in most windows. Takes effect after a \
         restart."
    );
}

/// 01 S248 (tour T28, picture 1b): Options has a Logs page right after Folders that holds every
/// setting affecting log files: the logs folder, then Diagnostic logs and Log When Not
/// Responding, then the sizes and copies, in that order; General has no Diagnostics group and
/// Folders no Logs folder row. Fails on the old layout: no Logs page, Diagnostics under General
/// and the logs folder on Folders.
#[test]
fn the_logs_page_follows_folders_and_holds_every_log_setting() {
    let logs = [
        key("global", "files", "logs-folder"),
        key("global", "general", "debug"),
        key("global", "general", "log-when-not-responding"),
        key("global", "logs", "max-mb"),
        key("global", "logs", "copies"),
        key("global", "logs", "trace-max-mb"),
        key("global", "logs", "crash-dumps"),
    ];
    let mut available: std::collections::BTreeSet<Key> = logs.iter().cloned().collect();
    available.insert(key("global", "files", "data-folder"));
    available.insert(key("global", "general", "check-for-updates"));
    let sections = layout::main_layout(&available);
    let titles: Vec<&str> = sections.iter().map(|s| s.title.as_str()).collect();
    assert_eq!(titles, ["General", "Folders", "Logs"]);
    let groups = |title: &str| -> Vec<Vec<Key>> {
        sections
            .iter()
            .find(|s| s.title == title)
            .and_then(|s| s.groups.clone())
            .unwrap_or_default()
            .into_iter()
            .map(|g| g.keys)
            .collect()
    };
    assert_eq!(
        groups("Logs"),
        [logs[..1].to_vec(), logs[1..3].to_vec(), logs[3..].to_vec()]
    );
    assert!(groups("General").concat().iter().all(|k| !logs.contains(k)));
    assert!(groups("Folders").concat().iter().all(|k| !logs.contains(k)));
}

/// 01 S248: the Logs page's rows are named as in picture 1b, and the sentence "When a log is
/// full, the oldest copy is deleted." sits under their card only. Fails on the old code: the
/// rows had no names of their own and no group had a line under it.
#[test]
fn the_logs_rows_have_the_pictures_names_and_the_line_under_them() {
    let names: Vec<String> = ["max-mb", "copies", "trace-max-mb", "crash-dumps"]
        .iter()
        .map(|n| layout::row_name(&key("global", "logs", n)))
        .collect();
    assert_eq!(
        names,
        [
            "Each log is up to (MB)",
            "Older copies to keep of each log",
            "Trace file (trace.log) up to (MB)",
            "Crash dumps to keep",
        ]
    );
    // The Trace's old Max size keeps its own name in History.
    assert_eq!(
        layout::entry_title("max-mb", "debug/trace/max-mb"),
        "Max mb"
    );
    assert_eq!(
        layout::group_note(&[key("global", "logs", "max-mb")]),
        "When a log is full, the oldest copy is deleted."
    );
    assert_eq!(layout::group_note(&[key("global", "general", "debug")]), "");
    assert_eq!(layout::group_note(&[]), "");
}
