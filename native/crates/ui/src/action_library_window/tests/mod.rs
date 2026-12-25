// SPDX-License-Identifier: GPL-3.0-only

//! The Action Library window's rules over a fake program side and A's store over a temporary
//! folder (no Qt). Every test fails on the A head (`s2/a-store`, 03fc73022): there is no
//! `action_library_window` module there, so the tests don't build (their fail-first proof).
//! One subject per file.

mod details;
mod how_it_flows;
mod memory;
mod menu;
mod rows;
mod runs;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use gremlin_core::action_library::{
    ActionLibrary, FlowLevel, FlowNote, FlowTexts, ItemKey, NoteTarget, OpenEnd, SavedFlow,
};
use gremlin_core::clock::VirtualClock;
use gremlin_core::file_refs::Places;
use gremlin_core::notices::{Delivery, Handler, Notice, NoticeHub, Origin, SubscriptionId, Topic};
use gremlin_core::profile_xml::{parse_element, Element};
use serde_json::Value;

use super::LibraryWindow;
use crate::backends::action_library::ActionLibraryEnv;
use crate::window_placement::Store;

/// A folder under the system's temporary folder, removed when dropped.
pub(super) struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> TempDir {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let n = COUNT.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "gremlin-library-window-{tag}-{}-{n}",
            std::process::id()
        ));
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

pub(super) fn element(xml: &str) -> Element {
    parse_element(xml).unwrap()
}

fn place_xml(place: Option<(i32, i32)>) -> String {
    place.map_or_else(String::new, |(x, y)| format!(r#"<place x="{x}" y="{y}"/>"#))
}

fn connects_xml(id: &str, connects: &[(&str, &str)]) -> String {
    connects
        .iter()
        .enumerate()
        .map(|(i, (point, to))| {
            format!(
                r#"<connect id="{id}c{}" point="{point}" to="{to}"/>"#,
                i + 1
            )
        })
        .collect()
}

/// A box of `kind` (no settings), its place and its connections (`point`, `to`).
pub(super) fn boxed(
    id: &str,
    kind: &str,
    place: Option<(i32, i32)>,
    connects: &[(&str, &str)],
) -> Element {
    element(&format!(
        r#"<action id="{id}" type="{kind}">{}{}</action>"#,
        place_xml(place),
        connects_xml(id, connects)
    ))
}

/// A Tempo box (0.5 s) with its place and its connections.
pub(super) fn tempo(id: &str, place: Option<(i32, i32)>, connects: &[(&str, &str)]) -> Element {
    element(&format!(
        r#"<action id="{id}" type="tempo"><property type="float"><name>threshold</name><value>0.5</value></property><property type="string"><name>activate-on</name><value>release</value></property>{}{}</action>"#,
        place_xml(place),
        connects_xml(id, connects)
    ))
}

/// A Map to vJoy box sending vJoy 1 button `button`.
pub(super) fn vjoy(id: &str, button: u32, place: Option<(i32, i32)>) -> Element {
    element(&format!(
        r#"<action id="{id}" type="map-to-vjoy"><property type="int"><name>vjoy-device-id</name><value>1</value></property><property type="int"><name>vjoy-input-id</name><value>{button}</value></property><property type="input_type"><name>vjoy-input-type</name><value>button</value></property>{}</action>"#,
        place_xml(place)
    ))
}

/// A Wait box of `ms` milliseconds, repeating while held.
pub(super) fn wait(id: &str, ms: u32, connects: &[(&str, &str)]) -> Element {
    element(&format!(
        r#"<action id="{id}" type="wait"><property type="int"><name>wait-ms</name><value>{ms}</value></property><property type="string"><name>repeat-mode</name><value>hold</value></property>{}</action>"#,
        connects_xml(id, connects)
    ))
}

/// A flow of these boxes and open ends (`n`, `to`), at `level`.
pub(super) fn flow(
    name: &str,
    level: FlowLevel,
    boxes: Vec<Element>,
    open_ends: &[(u32, &str)],
) -> SavedFlow {
    SavedFlow {
        name: name.to_owned(),
        description: format!("{name}, described. More words."),
        level,
        boxes,
        open_ends: open_ends
            .iter()
            .map(|(n, to)| OpenEnd {
                n: *n,
                to: (*to).to_owned(),
            })
            .collect(),
        stick: None,
        osc_targets: Vec::new(),
        osc_inputs: Vec::new(),
        texts: None,
    }
}

/// A short / long press flow (a button flow of 3 boxes and 1 open end).
pub(super) fn press(name: &str, level: FlowLevel) -> SavedFlow {
    flow(
        name,
        level,
        vec![
            tempo("b1", None, &[("short", "b2"), ("long", "b3")]),
            vjoy("b2", 1, None),
            vjoy("b3", 2, None),
        ],
        &[(1, "b1")],
    )
}

/// An axis flow: one Response Curve box.
pub(super) fn curve(name: &str, level: FlowLevel) -> SavedFlow {
    flow(
        name,
        level,
        vec![boxed("b1", "response-curve", None, &[])],
        &[(1, "b1")],
    )
}

/// A built-in with all its texts: "Hold to repeat a key" (Simple, a button), Smart Toggle into
/// a Wait that goes round again, notes on the open end and the Wait box.
pub(super) fn repeat_builtin() -> SavedFlow {
    let mut f = flow(
        "Hold to repeat a key",
        FlowLevel::Simple,
        vec![
            boxed("b1", "smart-toggle", None, &[("out", "b2")]),
            wait("b2", 200, &[("out", "b1")]),
        ],
        &[(1, "b1")],
    );
    f.description = "Holding the button presses the key again and again.".to_owned();
    f.texts = Some(FlowTexts {
        where_to_use: "On a button you hold to scroll.".to_owned(),
        how_it_flows: vec![
            FlowNote {
                target: NoteTarget::OpenEnd(1),
                text: "your control connects here".to_owned(),
            },
            FlowNote {
                target: NoteTarget::Box("b2".to_owned()),
                text: "waits, then goes round again while held".to_owned(),
            },
        ],
        settings_to_change: String::new(),
    });
    f
}

/// The settings (`global/internal`) as a map.
#[derive(Default)]
pub(super) struct Settings(Mutex<HashMap<String, Value>>);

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

/// A hub that delivers nothing.
struct QuietHub;

impl NoticeHub for QuietHub {
    fn subscribe(&self, _: Topic, _: Delivery, _: Handler) -> SubscriptionId {
        SubscriptionId(0)
    }
    fn unsubscribe(&self, _: SubscriptionId) {}
    fn send(&self, _: Notice, _: Origin) {}
}

/// The program side: A's store over a temporary folder, the settings, the Show in Folder port
/// and whether the profile runs.
pub(super) struct Fake {
    _dir: TempDir,
    pub(super) store: Arc<ActionLibrary>,
    pub(super) settings: Arc<Settings>,
    pub(super) shown: Mutex<Vec<PathBuf>>,
    pub(super) running: AtomicBool,
    clock: VirtualClock,
}

impl ActionLibraryEnv for Fake {
    fn store(&self) -> Arc<ActionLibrary> {
        Arc::clone(&self.store)
    }
    fn settings(&self) -> Arc<dyn Store + Send + Sync> {
        Arc::clone(&self.settings) as Arc<dyn Store + Send + Sync>
    }
    fn show_folder(&self, folder: &Path) {
        self.shown.lock().unwrap().push(folder.to_owned());
    }
    fn hub(&self) -> Arc<dyn NoticeHub> {
        Arc::new(QuietHub)
    }
    fn running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }
}

impl Fake {
    /// Moves the store's clock on, so the next item saved is the newest.
    pub(super) fn later(&self) {
        let _ = self.clock.step(Duration::from_secs(60));
    }

    /// Saves `flow` to Mine (a new item, newest first).
    pub(super) fn mine(&self, flow: SavedFlow) -> ItemKey {
        self.later();
        self.store
            .save_to_mine(flow, gremlin_core::action_library::NameClash::KeepBoth)
            .unwrap()
    }

    /// Imports `flow` through a written `.gflow` file.
    pub(super) fn imported(&self, flow: &SavedFlow) -> ItemKey {
        self.later();
        let text = gremlin_core::action_library::write_gflow(
            flow,
            gremlin_core::action_library::FileUse::Export,
            "2.0.7",
        );
        let path = self._dir.0.join(format!("{}.gflow", flow.name));
        std::fs::write(&path, text).unwrap();
        let report = self.store.import_files(&[path]);
        assert!(report.refused.is_empty(), "{report:?}");
        report.added[0].clone()
    }

    /// The Action Library folder.
    pub(super) fn folder(&self) -> PathBuf {
        self.store.folder()
    }
}

/// A fake with these built-ins, settings already holding `settings` (`tool-rows` and others).
pub(super) fn fake_with(built_ins: Vec<SavedFlow>, settings: Settings) -> Arc<Fake> {
    crate::binding_pages::testkit::ensure_registry();
    let dir = TempDir::new("w");
    let clock = VirtualClock::new(
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_766_577_600),
        Duration::from_secs(100),
    );
    let store = ActionLibrary::new(
        dir.0.join("action library"),
        "2.0.7".to_owned(),
        Places::new(r"C:\Users\Zed", r"C:\Users\Zed\Documents\Gremlin\profiles"),
        built_ins,
        Arc::new(|_: &str| {}),
        Arc::new(|| {}),
        Arc::new(clock.clone()),
    );
    Arc::new(Fake {
        _dir: dir,
        store: Arc::new(store),
        settings: Arc::new(settings),
        shown: Mutex::new(Vec::new()),
        running: AtomicBool::new(false),
        clock,
    })
}

/// A fake with two built-ins: "Short / long press" (Simple, button) and "Axis curve (gentle
/// centre)" (Simple, axis), then "Hold to repeat a key" with its texts.
pub(super) fn fake() -> Arc<Fake> {
    fake_with(
        vec![
            press("Short / long press", FlowLevel::Simple),
            curve("Axis curve (gentle centre)", FlowLevel::Simple),
            repeat_builtin(),
        ],
        Settings::default(),
    )
}

/// The window over `env` (Show and Level kept).
pub(super) fn window(env: &Arc<Fake>) -> LibraryWindow {
    LibraryWindow::new(Arc::clone(env) as Arc<dyn ActionLibraryEnv>, true)
}

pub(super) fn parsed(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("{e}: {text}"))
}

/// The group of `list` with `key`.
pub(super) fn group<'a>(list: &'a Value, key: &str) -> &'a Value {
    list["groups"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["key"] == key)
        .unwrap_or_else(|| panic!("no group {key}"))
}

/// The names of a group's rows, in order.
pub(super) fn names(group: &Value) -> Vec<String> {
    group["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["name"].as_str().unwrap().to_owned())
        .collect()
}

/// The row called `name` in `list`.
pub(super) fn row<'a>(list: &'a Value, name: &str) -> &'a Value {
    list["groups"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|g| g["rows"].as_array().unwrap())
        .find(|r| r["name"] == name)
        .unwrap_or_else(|| panic!("no row {name}"))
}
