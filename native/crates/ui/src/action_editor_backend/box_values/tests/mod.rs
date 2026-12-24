// SPDX-License-Identifier: GPL-3.0-only

//! The box values' tests (contract 5.3): each kind's reader on its element, its list and its write into an open
//! editor's box draft, over the fake port, the editors' [`FakeWorld`] and fixed facts.

#![allow(clippy::unwrap_used, reason = "test code")]

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use gremlin_core::event::InputType;
use gremlin_core::health::{Facts, Row};
use gremlin_core::modules::{Claim, Kind};
use gremlin_core::profile_model::{LoadContext, ProfileModel};
use gremlin_core::profile_xml::{Element, Profile};
use gremlin_core::usages::UsageFacts;
use gremlin_core::wiring::LogicalDevice;

use super::super::tests::FakeWorld;
use super::super::{send_osc, CallCx, RustEditorBackend};
use super::{joined, lines_of, Own, ValueFacts};
use crate::action_editor_host::Handle;
use crate::editor_error::EditorError;
use crate::profile_qml::fake::FakePort;
use crate::profile_qml::with_open;

mod control;
mod guard;
mod logical;
mod modes;
mod osc;
mod outputs;
mod table;

pub(super) const PAD: &str = "11111111-1111-4111-8111-111111111111";
pub(super) const STICK: &str = "22222222-2222-4222-8222-222222222222";

/// What the program knows in these tests: vJoy devices with their claims, driver ids and module names.
#[derive(Default)]
pub(super) struct Known {
    pub claims: BTreeMap<u32, Claim>,
    pub driver: BTreeMap<u32, BTreeSet<u32>>,
    pub names: BTreeMap<u32, String>,
}

impl Facts for Known {
    fn plugged(&self, _: &str, _: &str) -> bool {
        true
    }
    fn device_name(&self, _: &str, held: &str) -> String {
        held.to_owned()
    }
    fn vjoy_off(&self, id: u32) -> bool {
        !self.claims.contains_key(&id)
    }
    fn vjoy_claim(&self, id: u32) -> Claim {
        self.claims.get(&id).cloned().unwrap_or_default()
    }
    fn vjoy_driver_ids(&self, id: u32, kind: Kind) -> BTreeSet<u32> {
        match kind {
            Kind::Button => self.driver.get(&id).cloned().unwrap_or_default(),
            _ => BTreeSet::new(),
        }
    }
    fn xbox_pad_count(&self) -> u32 {
        2
    }
    fn xbox_pad_label(&self, pad: u32) -> String {
        format!("Pad {pad}")
    }
    fn xbox_available(&self) -> bool {
        true
    }
    fn osc_target_ids(&self) -> Vec<String> {
        vec!["t1".to_owned()]
    }
    fn osc_output_enabled(&self) -> bool {
        true
    }
    fn osc_input(&self, _: &str) -> Option<(InputType, i64)> {
        None
    }
    fn file_accessible(&self, _: &str) -> bool {
        true
    }
    fn logical(&self) -> LogicalDevice {
        LogicalDevice::new(Vec::new())
    }
    fn key_name(&self, _: u32, _: bool) -> String {
        String::new()
    }
}

impl UsageFacts for Known {
    fn vjoy_module_name(&self, id: u32) -> String {
        self.names.get(&id).cloned().unwrap_or_default()
    }
}

/// vJoy 1 with the driver's buttons `driver` and the module's claim `claimed`.
pub(super) fn vjoy(
    driver: std::ops::RangeInclusive<u32>,
    claimed: std::ops::RangeInclusive<u32>,
) -> Known {
    let claim = Claim {
        buttons: claimed.collect(),
        ..Claim::default()
    };
    Known {
        claims: BTreeMap::from([(1, claim)]),
        driver: BTreeMap::from([(1, driver.collect())]),
        names: BTreeMap::new(),
    }
}

pub(super) fn facts_of(known: Known) -> ValueFacts {
    ValueFacts {
        facts: Some(Arc::new(known)),
        vjoy_devices: vec![1],
        ..ValueFacts::default()
    }
}

/// A version 17 profile with these boxes in its library, these inputs and these modes (each a child of none).
pub(super) fn profile_text(library: &str, inputs: &str, modes: &[&str]) -> String {
    let modes: String = modes.iter().map(|m| format!("<mode>{m}</mode>")).collect();
    format!(
        "<profile version=\"17\"><inputs>{inputs}</inputs><settings><startup-mode>Default</startup-mode>\
         <macro-default-delay>0.05</macro-default-delay><macro-delay-source>options</macro-delay-source>\
         </settings><library>{library}</library><modes>{modes}</modes></profile>"
    )
}

/// A button input of `device` whose one start reaches `to`.
pub(super) fn button_input(device: &str, id: u32, start: &str, to: &str) -> String {
    format!(
        "<input><device-id>{device}</device-id><input-type>button</input-type><mode>Default</mode>\
         <input-id>{id}</input-id><binding id=\"{start}\"><behavior>button</behavior>\
         <connect id=\"e{}\" to=\"{to}\"/></binding></input>",
        &start[1..]
    )
}

pub(super) fn property(kind: &str, name: &str, value: &str) -> String {
    format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
}

/// A box of `kind` with these properties.
pub(super) fn action(id: &str, kind: &str, properties: &[(&str, &str, &str)]) -> String {
    let props: String = properties
        .iter()
        .map(|(t, n, v)| property(t, n, v))
        .collect();
    format!(
        "<action id=\"{id}\" type=\"{kind}\">{props}{}</action>",
        property("string", "action-label", "")
    )
}

pub(super) struct World {
    pub port: Arc<FakePort>,
    pub backend: RustEditorBackend,
}

/// Send OSC's targets in these tests: the file's list.
struct Targets(Vec<send_osc::OscTarget>);

impl send_osc::OscWorld for Targets {
    fn targets(&self) -> Vec<send_osc::OscTarget> {
        self.0.clone()
    }
    fn cant_send_text(&self, _: &str, _: &str) -> String {
        String::new()
    }
}

/// Map to Xbox's pads in these tests: 1 and 2 on.
struct Pads;

impl super::super::map_to_xbox::XboxWorld for Pads {
    fn pads_on(&self) -> Vec<i64> {
        vec![1, 2]
    }
    fn pad_label(&self, pad: i64) -> String {
        format!("Pad {pad}")
    }
    fn cant_send_text(&self, _: i64) -> String {
        String::new()
    }
}

/// A backend over this profile text, with Send OSC's and Map to Xbox's calls registered.
pub(super) fn world(text: &str) -> World {
    crate::binding_pages::testkit::ensure_registry();
    let ctx = LoadContext {
        rules: Some(Arc::new(gremlin_actions::validity::rules())),
        ..LoadContext::default()
    };
    let mut model = ProfileModel::load(text, None, &ctx).unwrap();
    let mut n = 0u64;
    model.set_id_source(move || {
        n += 1;
        format!("00000000-0000-4000-8000-{n:012}")
    });
    let port = Arc::new(FakePort::new(Some(model)));
    let world = Arc::new(FakeWorld {
        port: Arc::clone(&port),
        facts: json!({"priorities": []}),
        trace_on: Mutex::new(false),
    });
    let backend = RustEditorBackend::new(port.clone(), world);
    send_osc::register(
        &backend,
        Arc::new(Targets(vec![send_osc::OscTarget {
            id: "t1".into(),
            name: "Mixer".into(),
            host: "192.168.1.20".into(),
            port: "9000".into(),
        }])),
    );
    super::super::map_to_xbox::register(&backend, Arc::new(Pads));
    World { port, backend }
}

impl World {
    /// An editor over a new draft of the box.
    pub fn editor(&self, id: &str) -> Handle {
        let draft = with_open(&*self.port, |m| m.open_box_draft(id).unwrap()).unwrap();
        self.backend.open_box_editor(draft).expect("an editor")
    }

    pub fn on<T>(
        &self,
        handle: Handle,
        f: impl FnOnce(&CallCx<'_>) -> Result<T, EditorError>,
    ) -> Result<T, EditorError> {
        self.backend
            .on_editor(handle, f)
            .map(|answer| answer.expect("the draft is open"))
    }

    /// The draft's settings now.
    pub fn draft(&self, handle: Handle) -> Element {
        self.on(handle, |cx| cx.settings()).unwrap()
    }

    /// The box itself.
    pub fn saved(&self, id: &str) -> Element {
        with_open(&*self.port, |m| m.action(id).cloned().unwrap()).unwrap()
    }

    pub fn profile(&self) -> Profile {
        with_open(&*self.port, |m| m.document().clone()).unwrap()
    }

    /// The draft's lines as drawn text.
    pub fn lines(&self, handle: Handle, facts: &ValueFacts) -> Vec<String> {
        let profile = self.profile();
        text_lines(&self.draft(handle), facts, &profile)
    }
}

/// An element's lines as drawn text.
pub(super) fn text_lines(action: &Element, facts: &ValueFacts, profile: &Profile) -> Vec<String> {
    lines_of(
        action,
        facts,
        Own {
            profile,
            device: None,
        },
    )
    .iter()
    .map(|line| joined(line))
    .collect()
}

/// One row of the usage walk: `device` · Button `input` in `mode` reaching the box `to`.
pub(super) fn row(device: &str, name: &str, input: u32, mode: &str, to: &str) -> Row {
    Row {
        source: "open".into(),
        source_name: String::new(),
        source_path: String::new(),
        device_guid: device.into(),
        device_name: name.into(),
        mode: mode.into(),
        input_type: "button".into(),
        input_id: input.to_string(),
        binding_index: 0,
        action_tag: "map-to-vjoy".into(),
        path: vec![to.into()],
        inherited_from: String::new(),
        targets: Vec::new(),
        target_keys: Vec::new(),
        references: Vec::new(),
        unlinked: None,
    }
}

pub(super) fn values(pairs: &[(&str, Value)]) -> serde_json::Map<String, Value> {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), v.clone()))
        .collect()
}
