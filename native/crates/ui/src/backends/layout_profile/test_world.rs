// SPDX-License-Identifier: GPL-3.0-only

//! The one shared test-support helper of the layout pages (J2 wave 3, PG-P): a
//! [`LayoutWorld`] over a plain open profile, the program's facts faked from the usages
//! generator's scenarios, and the recording of the notifications. Page agents (Logical,
//! OSC, Hardware, Keyboard) make their pages' profile through [`TestWorld`] and add any
//! page-test helper here, not in their own file, so the four pages test over one
//! implementation of the profile questions.
//!
//! ```ignore
//! let world = TestWorld::from_xml(xml);          // an open profile, ids counting from 1
//! let mut profile = world.profile(GUID);         // RustLayoutProfile: ProfileAccess + LayoutHost
//! let page = MemoryPage::new(profile, queue, GUID, &groups, &items);
//! ```

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use gremlin_core::event::InputType;
use gremlin_core::health::Facts;
use gremlin_core::layout_world::LayoutWorld;
use gremlin_core::library_profiles::OpenProfile;
use gremlin_core::modules::{guid_key, Claim, Kind};
use gremlin_core::profile_model::{LoadContext, ProfileModel};
use gremlin_core::sync::lock;
use gremlin_core::usages::UsageFacts;
use gremlin_core::wiring::{LogicalControl, LogicalDevice};
use serde_json::{Map, Value};

use super::RustLayoutProfile;

/// A file of the repository, by its path from the repository root.
pub(crate) fn repo_file(relative: &str) -> String {
    let path: PathBuf = [env!("CARGO_MANIFEST_DIR"), "..", "..", "..", relative]
        .iter()
        .collect();
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    text.trim_start_matches('\u{feff}').to_owned()
}

/// An action id the profile reader accepts.
pub(crate) fn action_uid(n: usize) -> String {
    format!("00000000-0000-4000-8000-{n:012}")
}

/// A version 17 profile of `rows` button inputs of the device `device` in Default, each with one
/// binding to its own Map to vJoy box.
pub(crate) fn button_rows_profile(device: &str, rows: usize) -> String {
    let (mut inputs, mut library) = (String::new(), String::new());
    for n in 1..=rows {
        let (a, start, connection) = (action_uid(n), action_uid(n + 1000), action_uid(n + 2000));
        inputs.push_str(&format!(
            "<input><device-id>{device}</device-id><input-type>button</input-type>\
             <mode>Default</mode><input-id>{n}</input-id>\
             <binding id=\"{start}\"><behavior>button</behavior>\
             <connect id=\"{connection}\" to=\"{a}\"/></binding></input>"
        ));
        library.push_str(&format!(
            "<action id=\"{a}\" type=\"map-to-vjoy\">\
             <property type=\"int\"><name>vjoy-device-id</name><value>1</value></property>\
             <property type=\"int\"><name>vjoy-input-id</name><value>{n}</value></property>\
             <property type=\"input_type\"><name>vjoy-input-type</name><value>button</value></property>\
             </action>"
        ));
    }
    format!(
        "<profile version=\"17\"><inputs>{inputs}</inputs><settings>\
         <startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay>\
         <macro-delay-source>options</macro-delay-source></settings>\
         <library>{library}</library><modes><mode>Default</mode></modes></profile>"
    )
}

type VjoyFake = (bool, Claim, BTreeMap<&'static str, BTreeSet<u32>>);

/// The program's state as the saved answers fake it (`SCENARIOS`), read from the
/// scenario's JSON.
#[derive(Default)]
pub(crate) struct ScenarioFacts {
    unplugged: HashSet<String>,
    vjoy: BTreeMap<u32, VjoyFake>,
    vjoy_names: BTreeMap<u32, String>,
    xbox_count: u32,
    xbox_available: bool,
    osc_targets: Vec<String>,
    osc_enabled: bool,
    osc_inputs: Vec<gremlin_core::osc_rows::OscInput>,
    controls: Vec<LogicalControl>,
    key_names: BTreeMap<String, String>,
    device_names: BTreeMap<String, String>,
}

fn numbers(value: &Value) -> BTreeSet<u32> {
    value
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|n| n.as_u64().and_then(|n| u32::try_from(n).ok()))
                .collect()
        })
        .unwrap_or_default()
}

fn texts(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|t| t.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

fn text_map(value: &Value) -> BTreeMap<String, String> {
    value
        .as_object()
        .map(|o| {
            o.iter()
                .filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_owned())))
                .collect()
        })
        .unwrap_or_default()
}

impl ScenarioFacts {
    /// `spec`: one entry of the generator's `SCENARIOS`; `key_names`: its `key_names`.
    pub(crate) fn from_spec(spec: &Value, key_names: &Value) -> Arc<Self> {
        let mut fake = Self {
            xbox_count: u32::try_from(spec["xbox"]["count"].as_u64().unwrap_or(1)).unwrap_or(1),
            xbox_available: spec["xbox"]["available"].as_bool().unwrap_or(false),
            osc_enabled: spec["osc"]["enabled"].as_bool().unwrap_or(false),
            osc_targets: texts(&spec["osc"]["targets"]),
            osc_inputs: gremlin_core::osc_rows::load_inputs(&spec["osc"]["inputs"]).rows,
            unplugged: texts(&spec["unplugged"])
                .iter()
                .map(|g| guid_key(g))
                .collect(),
            key_names: text_map(key_names),
            device_names: text_map(&spec["device_names"]),
            vjoy_names: text_map(&spec["vjoy_names"])
                .into_iter()
                .filter_map(|(k, v)| Some((k.parse().ok()?, v)))
                .collect(),
            ..Self::default()
        };
        for (id, v) in spec["vjoy"].as_object().into_iter().flatten() {
            let listed = v["listed"].as_bool().unwrap_or(false);
            let mut doc = Map::new();
            doc.insert(
                "claim".to_owned(),
                v.get("claim").cloned().unwrap_or(Value::Null),
            );
            let driver: BTreeMap<&'static str, BTreeSet<u32>> = if listed {
                ["axes", "buttons", "hats"]
                    .iter()
                    .map(|k| (*k, numbers(&v["driver"][*k])))
                    .collect()
            } else {
                BTreeMap::new()
            };
            if let Ok(id) = id.parse() {
                fake.vjoy.insert(id, (listed, Claim::read(&doc), driver));
            }
        }
        for c in spec["logical"].as_array().into_iter().flatten() {
            if let (Some(kind), Some(id), Some(uid)) = (
                c["type"]
                    .as_str()
                    .and_then(|t| InputType::from_name(t).ok()),
                c["id"].as_u64().and_then(|n| u32::try_from(n).ok()),
                c["uid"].as_str(),
            ) {
                fake.controls.push(LogicalControl {
                    input_type: kind,
                    id,
                    uid: uid.to_owned(),
                });
            }
        }
        Arc::new(fake)
    }
}

impl Facts for ScenarioFacts {
    fn plugged(&self, guid: &str, _name: &str) -> bool {
        !self.unplugged.contains(&guid_key(guid))
    }
    fn device_name(&self, guid: &str, _held: &str) -> String {
        self.device_names
            .get(&guid_key(guid))
            .cloned()
            .unwrap_or_default()
    }
    fn vjoy_off(&self, vjoy_id: u32) -> bool {
        self.vjoy.get(&vjoy_id).is_none_or(|(listed, _, _)| !listed)
    }
    fn vjoy_claim(&self, vjoy_id: u32) -> Claim {
        self.vjoy
            .get(&vjoy_id)
            .map(|v| v.1.clone())
            .unwrap_or_default()
    }
    fn vjoy_driver_ids(&self, vjoy_id: u32, kind: Kind) -> BTreeSet<u32> {
        let bucket = match kind {
            Kind::Axis => "axes",
            Kind::Hat => "hats",
            _ => "buttons",
        };
        self.vjoy
            .get(&vjoy_id)
            .and_then(|v| v.2.get(bucket).cloned())
            .unwrap_or_default()
    }
    fn xbox_pad_count(&self) -> u32 {
        self.xbox_count
    }
    fn xbox_pad_label(&self, pad: u32) -> String {
        if pad == 1 {
            "Xbox 360 Controller".to_owned()
        } else {
            format!("Xbox 360 {pad}")
        }
    }
    fn xbox_available(&self) -> bool {
        self.xbox_available
    }
    fn osc_target_ids(&self) -> Vec<String> {
        self.osc_targets.clone()
    }
    fn osc_output_enabled(&self) -> bool {
        self.osc_enabled
    }
    fn osc_input(&self, uid: &str) -> Option<(InputType, i64)> {
        self.osc_inputs
            .iter()
            .find(|r| r.uid_text() == Some(uid))
            .map(|r| (r.input_type, r.id))
    }
    fn file_accessible(&self, _path: &str) -> bool {
        false
    }
    fn logical(&self) -> LogicalDevice {
        LogicalDevice::new(self.controls.clone())
    }
    fn key_name(&self, scan_code: u32, extended: bool) -> String {
        let key = format!("{scan_code},{}", if extended { "True" } else { "False" });
        self.key_names.get(&key).cloned().unwrap_or_default()
    }
}

impl UsageFacts for ScenarioFacts {
    fn vjoy_module_name(&self, vjoy_id: u32) -> String {
        self.vjoy_names.get(&vjoy_id).cloned().unwrap_or_default()
    }
}

/// The load context the program's profile owner uses: the real action rules.
pub(crate) fn load_context() -> LoadContext {
    LoadContext {
        rules: Some(Arc::new(gremlin_actions::validity::rules())),
        ..LoadContext::default()
    }
}

/// Ids as the old generators made them: `00000000-0000-4000-8000-<n>` from `first`.
pub(crate) fn python_ids(model: &mut ProfileModel, first: u64) {
    let mut n = first;
    model.set_id_source(move || {
        let id = format!("00000000-0000-4000-8000-{n:012}");
        n += 1;
        id
    });
}

/// The Logical Device's controls with their uids.
type LogicalUids = Vec<(InputType, i64, String)>;

/// An open profile (or none) as a [`LayoutWorld`]: what the pages ask of the program is a
/// field a test sets.
pub(crate) struct TestWorld {
    pub(crate) model: Mutex<Option<ProfileModel>>,
    pub(crate) facts: Mutex<Option<Arc<dyn UsageFacts + Send + Sync>>>,
    pub(crate) locked: AtomicBool,
    /// `input_name` answers: (device, type, id) to the stick's own name.
    pub(crate) input_names: Mutex<BTreeMap<(String, String, i64), String>>,
    /// Every notification and `actionsChanged`, in order.
    pub(crate) notes: Mutex<Vec<String>>,
    /// R8: the Mode gate's active mode and the paused fact.
    pub(crate) active_mode: Mutex<String>,
    pub(crate) paused: AtomicBool,
    /// R6: how many times a page announced a change.
    pub(crate) announced: Mutex<u32>,
    /// The Logical Device's controls with their uids (`logical_uids`).
    pub(crate) logical_uids: Mutex<LogicalUids>,
    /// How many times the profile was asked for (`with`): a batch is one.
    pub(crate) with_calls: std::sync::atomic::AtomicU32,
}

impl TestWorld {
    fn with_model(model: Option<ProfileModel>) -> Arc<Self> {
        Arc::new(Self {
            model: Mutex::new(model),
            facts: Mutex::new(None),
            locked: AtomicBool::new(false),
            input_names: Mutex::new(BTreeMap::new()),
            notes: Mutex::new(Vec::new()),
            active_mode: Mutex::new(String::new()),
            paused: AtomicBool::new(false),
            announced: Mutex::new(0),
            logical_uids: Mutex::new(Vec::new()),
            with_calls: std::sync::atomic::AtomicU32::new(0),
        })
    }

    /// An open profile read from `xml`, new ids counting from 1.
    pub(crate) fn from_xml(xml: &str) -> Arc<Self> {
        crate::binding_pages::testkit::ensure_registry();
        let mut model = ProfileModel::load(xml, None, &load_context()).expect("test profile");
        python_ids(&mut model, 1);
        Self::with_model(Some(model))
    }

    /// An open profile that is new and empty.
    pub(crate) fn empty() -> Arc<Self> {
        crate::binding_pages::testkit::ensure_registry();
        let mut model = ProfileModel::new();
        model.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
        python_ids(&mut model, 1);
        Self::with_model(Some(model))
    }

    /// No profile open.
    pub(crate) fn closed() -> Arc<Self> {
        Self::with_model(None)
    }

    /// The program's facts (a usages scenario).
    pub(crate) fn set_facts(&self, facts: Arc<dyn UsageFacts + Send + Sync>) {
        *lock(&self.facts) = Some(facts);
    }

    /// The pages' profile questions for the device `guid`.
    pub(crate) fn profile(self: &Arc<Self>, guid: &str) -> RustLayoutProfile {
        RustLayoutProfile::new(self.clone(), guid)
    }

    /// `f` over the open profile (None: none is open).
    pub(crate) fn run_model<T>(&self, f: impl FnOnce(&mut ProfileModel) -> T) -> Option<T> {
        lock(&self.model).as_mut().map(f)
    }

    /// The open profile's XML text (`Profile._xml_text()`), empty when none is open.
    pub(crate) fn xml(&self) -> String {
        lock(&self.model)
            .as_ref()
            .map(ProfileModel::xml_text)
            .unwrap_or_default()
    }

    pub(crate) fn notes(&self) -> Vec<String> {
        lock(&self.notes).clone()
    }
}

impl OpenProfile for TestWorld {
    fn with(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>)) {
        self.with_calls.fetch_add(1, Ordering::SeqCst);
        f(lock(&self.model).as_mut());
    }

    fn announce(&self) {
        *lock(&self.announced) += 1;
    }
}

impl LayoutWorld for TestWorld {
    fn editing_locked(&self) -> bool {
        self.locked.load(Ordering::SeqCst)
    }
    fn facts(&self) -> Option<Arc<dyn UsageFacts + Send + Sync>> {
        lock(&self.facts).clone()
    }
    fn input_name(&self, device: &str, kind: InputType, id: i64) -> Option<String> {
        lock(&self.input_names)
            .get(&(device.to_owned(), kind.name().to_owned(), id))
            .cloned()
    }
    fn show_notification(&self, title: &str, text: &str) {
        lock(&self.notes).push(format!("notify {title}|{text}"));
    }
    fn actions_changed(&self) {
        lock(&self.notes).push("actionsChanged".to_owned());
    }
    fn active_mode(&self) -> String {
        lock(&self.active_mode).clone()
    }
    fn paused(&self) -> bool {
        self.paused.load(Ordering::SeqCst)
    }
    fn logical_uids(&self) -> Vec<(InputType, i64, String)> {
        lock(&self.logical_uids).clone()
    }
}

/// Manage Modes over the open profile of a [`TestWorld`].
pub(crate) struct Modes(pub(crate) Arc<TestWorld>);

impl crate::profile_qml::ProfilePort for Modes {
    fn with_profile(&self, f: &mut dyn FnMut(&mut ProfileModel)) -> bool {
        self.0.run_model(f).is_some()
    }
    fn send(&self, _: gremlin_core::notices::Notice) {}
    fn editing_locked(&self) -> bool {
        false
    }
    fn options_macro_delay(&self) -> f64 {
        0.05
    }
    fn vjoy_axes(&self) -> Vec<(i64, Vec<i64>)> {
        Vec::new()
    }
    fn rename_running_mode(&self, _: &str, _: &str) {}
    fn drop_running_mode(&self, _: &str) {}
    fn follow_editor(&self, _: &str, _: &str) {}
}

/// Plays Manage Modes' notices to a page, as the program's hub does.
pub(crate) fn tell_page<P: crate::binding_pages::control_layout::Page>(
    page: &mut crate::binding_pages::control_layout::ControlLayout<P>,
    outs: Vec<crate::profile_qml::Out>,
) {
    use crate::profile_qml::Out;
    use gremlin_core::notices::Notice;
    for out in outs {
        match out {
            Out::Notice(Notice::ModeRenamed { old, new }) => page.on_mode_renamed(&old, &new),
            Out::Notice(Notice::ModeDeleted(name)) => page.on_mode_deleted(&name),
            _ => {}
        }
    }
}
