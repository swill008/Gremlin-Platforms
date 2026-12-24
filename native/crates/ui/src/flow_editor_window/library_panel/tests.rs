// SPDX-License-Identifier: GPL-3.0-only

//! The docked Action Library panel's stage 2 parts (16 S154, S155, S157, S158; contract B 3.4,
//! 5.2): the panel lists the window's items through the one row builder, Show and Level start
//! at All and Any every time, the shown control's kind is given with Fits off, the Plain actions
//! start closed, and every row has `fits`. No Qt. Every test fails on the commit before this
//! one (`8d4e2c419`): `LibraryState` has no `show` or `level`, there is no `library_view` and no
//! `store_items`, so the tests don't build there.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime};

use gremlin_core::action_library::{
    ActionLibrary, FlowLevel, ItemKey, NameClash, OpenEnd, SavedFlow,
};
use gremlin_core::action_registry;
use gremlin_core::clock::VirtualClock;
use gremlin_core::event::InputType;
use gremlin_core::file_refs::Places;
use gremlin_core::notices::{Delivery, Handler, Notice, NoticeHub, Origin, SubscriptionId, Topic};
use gremlin_core::profile_xml::parse_element;
use serde_json::Value;

use super::{library_json, store_items, LibraryState};
use crate::action_library_window::rows::{self, LevelFilter, ShowFilter};
use crate::action_library_window::LibraryWindow;
use crate::backends::action_library::{self as library_env, ActionLibraryEnv};
use crate::flow_editor_window::tests::{editor, fake, parsed, STICK};
use crate::window_placement::Store;

/// A folder under the system's temporary folder, removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new() -> TempDir {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let n = COUNT.fetch_add(1, Ordering::SeqCst);
        let dir =
            std::env::temp_dir().join(format!("gremlin-library-panel-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[derive(Default)]
struct Settings(Mutex<HashMap<String, Value>>);

impl Store for Settings {
    fn ensure(&self) {}
    fn get(&self, key: &str) -> Value {
        self.0
            .lock()
            .unwrap()
            .get(key)
            .cloned()
            .unwrap_or(Value::Null)
    }
    fn set(&self, key: &str, value: Value) {
        self.0.lock().unwrap().insert(key.to_owned(), value);
    }
}

struct QuietHub;

impl NoticeHub for QuietHub {
    fn subscribe(&self, _: Topic, _: Delivery, _: Handler) -> SubscriptionId {
        SubscriptionId(0)
    }
    fn unsubscribe(&self, _: SubscriptionId) {}
    fn send(&self, _: Notice, _: Origin) {}
}

/// The program side: A's store over a temporary folder.
struct Env {
    _dir: TempDir,
    store: Arc<ActionLibrary>,
    settings: Arc<Settings>,
    clock: VirtualClock,
}

impl ActionLibraryEnv for Env {
    fn store(&self) -> Arc<ActionLibrary> {
        Arc::clone(&self.store)
    }
    fn settings(&self) -> Arc<dyn Store + Send + Sync> {
        Arc::clone(&self.settings) as Arc<dyn Store + Send + Sync>
    }
    fn show_folder(&self, _: &Path) {}
    fn hub(&self) -> Arc<dyn NoticeHub> {
        Arc::new(QuietHub)
    }
    fn running(&self) -> bool {
        false
    }
}

/// A flow of one `kind` box, at `level`, its one open end into that box.
fn flow(name: &str, kind: &str, level: FlowLevel) -> SavedFlow {
    SavedFlow {
        name: name.to_owned(),
        description: format!("{name}, described. More words."),
        level,
        boxes: vec![parse_element(&format!(r#"<action id="b1" type="{kind}"/>"#)).unwrap()],
        open_ends: vec![OpenEnd {
            n: 1,
            to: "b1".to_owned(),
        }],
        stick: None,
        osc_targets: Vec::new(),
        osc_inputs: Vec::new(),
        texts: None,
    }
}

/// An env with two built-ins (a Simple axis flow and an Advanced button flow) and, in Mine, one
/// Simple axis flow and one Advanced button flow.
fn env() -> Arc<Env> {
    crate::binding_pages::testkit::ensure_registry();
    let dir = TempDir::new();
    let clock = VirtualClock::new(
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_766_577_600),
        Duration::from_secs(100),
    );
    let store = ActionLibrary::new(
        dir.0.join("action library"),
        "2.0.7".to_owned(),
        Places::new(r"C:\Users\Zed", r"C:\Users\Zed\Documents\Gremlin\profiles"),
        vec![
            flow("Gentle centre", "response-curve", FlowLevel::Simple),
            flow("Double tap", "double-tap", FlowLevel::Advanced),
        ],
        Arc::new(|_: &str| {}),
        Arc::new(|| {}),
        Arc::new(clock.clone()),
    );
    let env = Arc::new(Env {
        _dir: dir,
        store: Arc::new(store),
        settings: Arc::new(Settings::default()),
        clock,
    });
    for saved in [
        flow("My curve", "response-curve", FlowLevel::Simple),
        flow("My tap", "double-tap", FlowLevel::Advanced),
    ] {
        let _ = env.clock.step(Duration::from_secs(60));
        let key: ItemKey = env.store.save_to_mine(saved, NameClash::KeepBoth).unwrap();
        assert!(matches!(key, ItemKey::File(_)));
    }
    env
}

/// One test installs its env at a time: the installed env is the program's one.
static INSTALLED: Mutex<()> = Mutex::new(());

/// Holds the installed env for a test and takes it away again.
struct Installed(
    #[allow(dead_code, reason = "held for the test's length")] MutexGuard<'static, ()>,
);

fn install(env: &Arc<Env>) -> Installed {
    let guard = INSTALLED.lock().unwrap_or_else(|e| e.into_inner());
    library_env::install(Arc::clone(env) as Arc<dyn ActionLibraryEnv>);
    Installed(guard)
}

impl Drop for Installed {
    fn drop(&mut self) {
        library_env::uninstall();
    }
}

/// The panel's groups over `env`'s items with `state` and no control.
fn panel_groups(env: &Env, state: &LibraryState) -> Value {
    let offered = rows::offered(None);
    library_json(state, None, None, &offered, &env.store.items(), false)["groups"].clone()
}

fn group<'a>(groups: &'a Value, key: &str) -> &'a Value {
    groups
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["key"] == key)
        .unwrap_or_else(|| panic!("no group {key}"))
}

fn names(group: &Value) -> Vec<String> {
    group["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["name"].as_str().unwrap().to_owned())
        .collect()
}

/// 16 S157, B-Q1 a: for the same Find, Show and Level the panel's groups and the window's list
/// are the same groups with the same rows (key, name, fits, flow fields), because both are made
/// by `rows::groups`; the panel keeps its Stage 1 keys on top. Fails on the base: the panel had
/// one Plain group and no store items.
#[test]
fn the_panel_lists_the_windows_items() {
    let env = env();
    for (find, show, level) in [
        ("", "all", "any"),
        ("curve", "all", "any"),
        ("", "flows", "advanced"),
        ("tap", "flows", "simple"),
        ("", "actions", "any"),
    ] {
        let mut window = LibraryWindow::new(Arc::clone(&env) as Arc<dyn ActionLibraryEnv>, false);
        assert_eq!(
            window.set_filter(Some(find), Some(show), Some(level), None),
            ""
        );
        let window = parsed(&window.list_json());
        let state = LibraryState {
            find: find.to_owned(),
            show: ShowFilter::of_word(show).unwrap(),
            level: LevelFilter::of_word(level).unwrap(),
            ..LibraryState::default()
        };
        let panel = panel_groups(&env, &state);
        let (panel, window) = (
            panel.as_array().unwrap(),
            window["groups"].as_array().unwrap(),
        );
        assert_eq!(panel.len(), window.len(), "{find}/{show}/{level}");
        for (p, w) in panel.iter().zip(window) {
            for field in ["key", "title", "open", "takesBoxes"] {
                assert_eq!(p[field], w[field], "{field} of {}", w["key"]);
            }
            let (p_rows, w_rows) = (p["rows"].as_array().unwrap(), w["rows"].as_array().unwrap());
            assert_eq!(p_rows.len(), w_rows.len(), "{}", w["key"]);
            for (pr, wr) in p_rows.iter().zip(w_rows) {
                for field in ["key", "name", "kind", "fits", "first", "enabled"] {
                    assert_eq!(pr[field], wr[field], "{field} of {}", wr["name"]);
                }
            }
        }
    }
    // The items really are the store's: Mine's two flows, newest first, under their group.
    let groups = panel_groups(&env, &LibraryState::default());
    assert_eq!(names(group(&groups, "mine")), ["My tap", "My curve"]);
    assert_eq!(group(&groups, "builtIn")["title"], "Built-in flows (2)");
    assert_eq!(group(&groups, "imported")["title"], "Imported (0)");
}

/// 16 S158: Show starts at All and Level at Any each time the editor opens; the panel keeps
/// neither (a second editor starts at All and Any again, whatever the first was set to); a word
/// that is not a choice is `bad_args` and changes nothing. Fails on the base: no `show`, no
/// `level`, no `library_view`.
#[test]
fn show_and_level_start_all_and_any_every_time() {
    let env = fake();
    let mut ed = editor(&env);
    let start = parsed(&ed.library_json());
    assert_eq!(
        (start["show"].as_str(), start["level"].as_str()),
        (Some("all"), Some("any"))
    );

    let narrowed = parsed(&ed.library_view("flows", "advanced"));
    assert_eq!(
        (narrowed["show"].as_str(), narrowed["level"].as_str()),
        (Some("flows"), Some("advanced"))
    );
    // Show Flows leaves the Plain actions out.
    assert!(narrowed["groups"]
        .as_array()
        .unwrap()
        .iter()
        .all(|g| g["key"] != "plain"));
    // An empty word leaves a part as it is.
    let level_only = parsed(&ed.library_view("", "simple"));
    assert_eq!(
        (level_only["show"].as_str(), level_only["level"].as_str()),
        (Some("flows"), Some("simple"))
    );
    let refused = parsed(&ed.library_view("everything", ""));
    assert_eq!(refused["code"], "bad_args");
    assert_eq!(
        refused["error"],
        "'show' must be one of: all, actions, flows."
    );
    assert_eq!(parsed(&ed.library_json())["show"], "flows");

    let again = parsed(&editor(&env).library_json());
    assert_eq!(
        (again["show"].as_str(), again["level"].as_str()),
        (Some("all"), Some("any"))
    );
}

/// 16 S155: `control_input` is the shown control's kind even with Fits off (the Library window
/// starts its Fits from it); "" with no control shown. Fails on the base: no such key.
#[test]
fn control_input_is_given_with_fits_off() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(parsed(&ed.library_json())["control_input"], "");

    ed.show_control(STICK, "axis 1", "");
    let on = parsed(&ed.library_json());
    assert_eq!(
        (on["control_input"].as_str(), on["fits"]["on"].as_bool()),
        (Some("axis"), Some(true))
    );

    assert_eq!(ed.fits_toggle(), "");
    let off = parsed(&ed.library_json());
    assert_eq!(
        (off["control_input"].as_str(), off["fits"]["on"].as_bool()),
        (Some("axis"), Some(false))
    );
    // The Stage 1 `fits` object stays exactly {text, on}.
    assert_eq!(
        off["fits"],
        serde_json::json!({"text": "Fits: any control", "on": false})
    );

    ed.show_control(STICK, "button 1", "");
    assert_eq!(parsed(&ed.library_json())["control_input"], "button");
    assert_eq!(ed.show_everything(), "");
    assert_eq!(parsed(&ed.library_json())["control_input"], "");
}

/// 16 S154, S157, risk 9 b: in the panel and in the window the Plain actions group starts
/// closed, and Built-in flows, Mine and Imported start open. Fails on the base: the panel's one
/// group was `"open": true` and the three flow groups did not exist.
#[test]
fn plain_actions_start_closed_and_the_others_open() {
    let env = env();
    let editor_env = fake();
    let ed = editor(&editor_env);
    let from_editor = parsed(&ed.library_json())["groups"].clone();
    let from_panel = panel_groups(&env, &LibraryState::default());
    let window = LibraryWindow::new(Arc::clone(&env) as Arc<dyn ActionLibraryEnv>, false);
    let from_window = parsed(&window.list_json())["groups"].clone();
    for (which, groups) in [
        ("editor", from_editor),
        ("panel", from_panel),
        ("window", from_window),
    ] {
        let opens: Vec<(&str, bool)> = groups
            .as_array()
            .unwrap()
            .iter()
            .map(|g| (g["key"].as_str().unwrap(), g["open"].as_bool().unwrap()))
            .collect();
        assert_eq!(
            opens,
            [
                ("plain", false),
                ("builtIn", true),
                ("mine", true),
                ("imported", true)
            ],
            "{which}"
        );
    }
}

/// 3.4: every row, Plain ones too, carries `fits` (the inputs it takes, in the order button,
/// axis, hat) and a `key`; a Plain row's key is `plain:<tag>`, a flow's is the store's. Fails on
/// the base: rows had neither.
#[test]
fn every_panel_row_has_fits() {
    let env = env();
    let groups = panel_groups(&env, &LibraryState::default());
    let plain = group(&groups, "plain")["rows"].as_array().unwrap().clone();
    assert!(!plain.is_empty());
    for row in &plain {
        let tag = row["tag"].as_str().unwrap();
        let wanted: Vec<&str> = [
            (InputType::JoystickButton, "button"),
            (InputType::JoystickAxis, "axis"),
            (InputType::JoystickHat, "hat"),
        ]
        .into_iter()
        .filter(|(input, _)| action_registry::accepts(tag, *input))
        .map(|(_, word)| word)
        .collect();
        let got: Vec<&str> = row["fits"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        assert_eq!(got, wanted, "{tag}");
        assert_eq!(row["key"], format!("plain:{tag}"));
    }
    let curve = group(&groups, "mine")["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "My curve")
        .unwrap()
        .clone();
    assert_eq!(curve["fits"], serde_json::json!(["axis"]));
    assert!(curve["key"].as_str().unwrap().starts_with("file:"));
    assert_eq!(curve["levelTag"], "Simple");
    // Stage 1's row keys stay.
    for key in ["name", "tag", "heading", "what_it_does", "enabled"] {
        assert!(plain[0].get(key).is_some(), "{key}");
    }
}

/// The editor's own list reads the installed program side: the store's items are in its groups,
/// Fits narrows the flows by what they fit, and with nothing installed the groups are there and
/// empty. Fails on the base: the panel had one group of Plain actions.
#[test]
fn the_editors_list_follows_the_installed_store_and_fits() {
    let env = env();
    let editor_env = fake();
    let mut ed = editor(&editor_env);
    {
        let _installed = install(&env);
        assert_eq!(store_items().len(), 4);
        let all = parsed(&ed.library_json());
        assert_eq!(
            names(group(&all["groups"], "builtIn")),
            ["Gentle centre", "Double tap"]
        );
        assert_eq!(names(group(&all["groups"], "mine")), ["My tap", "My curve"]);

        // An axis shown and Fits on: the flows that fit an axis only.
        ed.show_control(STICK, "axis 1", "");
        let fitting = parsed(&ed.library_json());
        assert_eq!(
            names(group(&fitting["groups"], "builtIn")),
            ["Gentle centre"]
        );
        assert_eq!(names(group(&fitting["groups"], "mine")), ["My curve"]);
        assert_eq!(group(&fitting["groups"], "mine")["title"], "Mine (1)");

        // Level narrows flows only: Advanced keeps the two Advanced flows when Fits is off.
        assert_eq!(ed.fits_toggle(), "");
        let advanced = parsed(&ed.library_view("", "advanced"));
        assert_eq!(names(group(&advanced["groups"], "builtIn")), ["Double tap"]);
        assert_eq!(names(group(&advanced["groups"], "mine")), ["My tap"]);
        assert!(!names(group(&advanced["groups"], "plain")).is_empty());
    }
    assert!(store_items().is_empty());
    let none = parsed(&ed.library_json());
    assert_eq!(group(&none["groups"], "mine")["title"], "Mine (0)");
}
