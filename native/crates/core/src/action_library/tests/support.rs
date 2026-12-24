// SPDX-License-Identifier: GPL-3.0-only

//! What the Action Library tests share: boxes, flows, a temporary folder and a store over it
//! with a recording `note`, a counting `changed` and a virtual clock.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use crate::action_library::{ActionLibrary, FlowLevel, OpenEnd, OscInputRow, SavedFlow};
use crate::clock::VirtualClock;
use crate::file_refs::Places;
use crate::profile_xml::{parse_element, Element};

/// The wall time the tests' clock starts at (2025-12-24 12:00 UTC).
pub(super) const START: u64 = 1_766_577_600;

/// A folder under the system's temporary folder, removed when dropped.
pub(super) struct TempDir(PathBuf);

impl TempDir {
    pub(super) fn new(tag: &str) -> TempDir {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let n = COUNT.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "gremlin-action-library-{tag}-{}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }

    pub(super) fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// An element from its XML text.
pub(super) fn element(xml: &str) -> Element {
    parse_element(xml).unwrap()
}

fn place_xml(place: Option<(i32, i32)>) -> String {
    place.map_or_else(String::new, |(x, y)| format!(r#"<place x="{x}" y="{y}"/>"#))
}

/// A Tempo box with the golden's settings, its place and its connections (`id`, `point`, `to`).
pub(super) fn tempo(
    id: &str,
    place: Option<(i32, i32)>,
    connects: &[(&str, &str, &str)],
) -> Element {
    let connects: String = connects
        .iter()
        .map(|(c, point, to)| format!(r#"<connect id="{c}" point="{point}" to="{to}"/>"#))
        .collect();
    element(&format!(
        r#"<action id="{id}" type="tempo"><property type="float"><name>threshold</name><value>0.5</value></property><property type="string"><name>activate-on</name><value>release</value></property>{}{connects}</action>"#,
        place_xml(place)
    ))
}

/// A Map to vJoy box sending vJoy 1 button `button`.
pub(super) fn vjoy(id: &str, button: u32, place: Option<(i32, i32)>) -> Element {
    element(&format!(
        r#"<action id="{id}" type="map-to-vjoy"><property type="int"><name>vjoy-device-id</name><value>1</value></property><property type="int"><name>vjoy-input-id</name><value>{button}</value></property><property type="input_type"><name>vjoy-input-type</name><value>button</value></property>{}</action>"#,
        place_xml(place)
    ))
}

/// A box of `kind` with no settings, connected on `out` to `to`.
pub(super) fn kind(id: &str, kind: &str, to: &[&str]) -> Element {
    let connects: String = to
        .iter()
        .enumerate()
        .map(|(i, to)| format!(r#"<connect id="{id}-c{i}" point="out" to="{to}"/>"#))
        .collect();
    element(&format!(
        r#"<action id="{id}" type="{kind}">{connects}</action>"#
    ))
}

/// A Simple flow of these boxes and open ends (`n`, `to`).
pub(super) fn flow(name: &str, boxes: Vec<Element>, open_ends: &[(u32, &str)]) -> SavedFlow {
    SavedFlow {
        name: name.to_owned(),
        description: format!("{name}, described."),
        level: FlowLevel::Simple,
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

/// A short / long press flow called `name` (its boxes already local and placed from 0).
pub(super) fn press(name: &str) -> SavedFlow {
    flow(
        name,
        vec![
            tempo(
                "b1",
                Some((0, 0)),
                &[("c1", "short", "b2"), ("c2", "long", "b3")],
            ),
            vjoy("b2", 1, Some((220, 0))),
            vjoy("b3", 2, None),
        ],
        &[(1, "b1")],
    )
}

/// The user's folders the tests hide (`Places`).
pub(super) fn places() -> Places {
    Places::new(r"C:\Users\Zed", r"C:\Users\Zed\Documents\Gremlin\profiles")
}

/// A store over a temporary folder, with what it said and how often it changed.
pub(super) struct World {
    pub(super) dir: TempDir,
    pub(super) lib: ActionLibrary,
    pub(super) notes: Arc<Mutex<Vec<String>>>,
    pub(super) changes: Arc<AtomicU32>,
    pub(super) clock: VirtualClock,
}

impl World {
    pub(super) fn new(tag: &str, built_ins: Vec<SavedFlow>) -> World {
        let dir = TempDir::new(tag);
        let folder = dir.path().join("action library");
        World::over(dir, folder, built_ins)
    }

    /// A store over `folder` (made before the store when `files` are written there first).
    pub(super) fn over(dir: TempDir, folder: PathBuf, built_ins: Vec<SavedFlow>) -> World {
        let notes: Arc<Mutex<Vec<String>>> = Arc::default();
        let changes: Arc<AtomicU32> = Arc::default();
        let clock = VirtualClock::new(
            SystemTime::UNIX_EPOCH + Duration::from_secs(START),
            Duration::from_secs(100),
        );
        let recorder = Arc::clone(&notes);
        let counter = Arc::clone(&changes);
        let lib = ActionLibrary::new(
            folder,
            "2.0.7".to_owned(),
            places(),
            built_ins,
            Arc::new(move |line: &str| recorder.lock().unwrap().push(line.to_owned())),
            Arc::new(move || {
                counter.fetch_add(1, Ordering::SeqCst);
            }),
            Arc::new(clock.clone()),
        );
        World {
            dir,
            lib,
            notes,
            changes,
            clock,
        }
    }

    /// The Action Library folder.
    pub(super) fn folder(&self) -> PathBuf {
        self.lib.folder()
    }

    /// Moves the clock on by `secs` seconds.
    pub(super) fn later(&self, secs: u64) {
        let _ = self.clock.step(Duration::from_secs(secs));
    }

    pub(super) fn changes(&self) -> u32 {
        self.changes.load(Ordering::SeqCst)
    }

    pub(super) fn notes(&self) -> Vec<String> {
        self.notes.lock().unwrap().clone()
    }

    /// The names of the items, in the store's order.
    pub(super) fn names(&self) -> Vec<String> {
        self.lib.items().into_iter().map(|i| i.flow.name).collect()
    }

    /// The `.gflow` file names in the folder, sorted.
    pub(super) fn files(&self) -> Vec<String> {
        let mut out: Vec<String> = std::fs::read_dir(self.folder())
            .map(|rd| {
                rd.filter_map(Result::ok)
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        out.sort();
        out
    }
}

/// A Condition box that tests OSC input `kind` `number` (`uid`: its `osc-uid`, "" for none).
pub(super) fn osc_test(id: &str, kind: &str, number: i64, uid: &str) -> Element {
    let prop = |t: &str, name: &str, value: &str| {
        format!(r#"<property type="{t}"><name>{name}</name><value>{value}</value></property>"#)
    };
    let mut input = prop("string", "device-guid", crate::device_class::UUID_OSC)
        + &prop("string", "input-type", kind)
        + &prop("int", "input-id", &number.to_string());
    if !uid.is_empty() {
        input += &prop("string", "osc-uid", uid);
    }
    element(&format!(
        r#"<action id="{id}" type="condition"><condition>{}<input>{input}</input></condition></action>"#,
        prop("string", "condition-type", "joystick")
    ))
}

/// An OSC input row as OSC's file holds it (`OscRow::to_json`'s keys, a few settings).
pub(super) fn osc_row(uid: &str, kind: &str, number: i64, address: &str) -> OscInputRow {
    serde_json::json!({"uid": uid, "type": kind, "id": number, "label": address,
        "address": address, "mode": "button", "data": [], "deadzone": [0.0, 1.0]})
    .as_object()
    .unwrap()
    .clone()
}
