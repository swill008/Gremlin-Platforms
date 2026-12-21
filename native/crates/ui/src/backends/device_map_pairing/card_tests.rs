// SPDX-License-Identifier: GPL-3.0-only

//! One Device Mapping Editor card build reads the program once per question, not once per
//! input and pass: the chips ask nothing (they read no uses), each mapped-control model asks
//! each question once for its kind's inputs, and the next build asks afresh (a change in
//! between shows).

use std::sync::{Arc, Mutex};

use serde_json::Value;

use super::count_facts::CountingFacts;
use super::tests::Files;
use super::*;
use crate::device_map::chips::{chips_for_guid, mapped_rows};

/// An action id the profile reader accepts.
fn uid(n: usize) -> String {
    format!("00000000-0000-4000-8000-{n:012}")
}

const DEVICE: &str = "11111111-1111-4111-8111-111111111111";

/// `buttons` buttons and one axis of one device, each sending to a vJoy 1 control.
fn profile_text(buttons: usize) -> String {
    let mut inputs = String::new();
    let mut library = String::new();
    let mut add = |kind: &str, id: usize, n: usize| {
        let (a, r) = (uid(n), uid(n + 100));
        inputs.push_str(&format!(
            "<input><device-id>{DEVICE}</device-id><input-type>{kind}</input-type><mode>Default</mode>\
             <input-id>{id}</input-id><action-configuration><root-action>{r}</root-action>\
             <behavior>{kind}</behavior></action-configuration></input>"
        ));
        library.push_str(&format!(
            "<action id=\"{a}\" type=\"map-to-vjoy\">\
             <property type=\"int\"><name>vjoy-device-id</name><value>1</value></property>\
             <property type=\"int\"><name>vjoy-input-id</name><value>{id}</value></property>\
             <property type=\"input_type\"><name>vjoy-input-type</name><value>{kind}</value></property>\
             </action><action id=\"{r}\" type=\"root\"><actions><action-id>{a}</action-id></actions></action>"
        ));
    };
    for n in 1..=buttons {
        add("button", n, n);
    }
    add("axis", 1, buttons + 1);
    format!(
        "<profile version=\"16\"><inputs>{inputs}</inputs><library>{library}</library>\
         <modes><mode>Default</mode></modes></profile>"
    )
}

struct CardWorld {
    profile: Profile,
    facts: Arc<CountingFacts>,
}

impl DeviceMapWorld for CardWorld {
    fn with_profile(&self, read: &mut dyn FnMut(Option<&Profile>)) {
        read(Some(&self.profile));
    }
    fn facts(&self) -> Arc<dyn UsageFacts> {
        self.facts.clone()
    }
    fn vjoy_guid(&self, id: i64) -> String {
        format!("vjoy-{id}")
    }
    fn device_name(&self, _guid: &str) -> String {
        String::new()
    }
    fn vjoy_module_name(&self, _id: i64) -> String {
        String::new()
    }
    fn vjoy_claim(&self, _id: i64) -> Value {
        Value::Null
    }
    fn module_file(&self, name: &str, _guid: &str) -> PathBuf {
        PathBuf::from(name)
    }
    fn reported_ids(&self, _guid: &str) -> IdSets {
        (vec![1, 2, 3], vec![1], vec![])
    }
    fn connected_ids(&self, _guid: &str) -> Option<IdSets> {
        None
    }
    fn osc_names(&self, _guid: &str) -> BTreeMap<String, String> {
        BTreeMap::new()
    }
    fn profile_generation(&self) -> u64 {
        0
    }
}

fn card(buttons: usize) -> (RustDeviceMapPairing, Arc<CountingFacts>) {
    let facts = Arc::new(CountingFacts::new());
    let world = CardWorld {
        profile: gremlin_core::profile_xml::read(&profile_text(buttons)).unwrap(),
        facts: facts.clone(),
    };
    let pairing = RustDeviceMapPairing::new(Arc::new(world), Arc::new(Files(Mutex::new(0))));
    (pairing, facts)
}

/// The editor's builds of one card, in the order the page makes them: the chips, then the
/// button, axis and hat models.
fn build(pairing: &RustDeviceMapPairing) {
    chips_for_guid(pairing, DEVICE, None).unwrap();
    for kind in [ItemKind::Button, ItemKind::Axis, ItemKind::Hat] {
        mapped_rows(pairing, DEVICE, kind).unwrap();
    }
}

/// Fails on the old code: every pass (the chips' and each model's) walked every input of the
/// device with `item_usages_alone` over the raw facts, so with 8 buttons a vJoy's off switch
/// and claim were asked 8 times per pass (about 25 times a build); now the chips ask nothing
/// and each model asks each question once.
#[test]
fn a_card_build_asks_each_question_once() {
    let (pairing, facts) = card(8);
    chips_for_guid(&pairing, DEVICE, None).unwrap();
    assert_eq!(facts.total(), 0, "the chips read no uses");
    mapped_rows(&pairing, DEVICE, ItemKind::Button).unwrap();
    assert!(facts.total() > 0, "the button model asked nothing");
    assert!(facts.repeated().is_empty(), "{:?}", facts.repeated());
    facts.reset();
    build(&pairing);
    // Eight buttons and one axis: the two models that have inputs ask the same questions
    // once each, so no question is asked more than twice in the whole build.
    assert!(facts.most_asked() <= 2, "{:?}", facts.repeated());
}

/// The kind-narrowed read gives the rows the whole read gives for that kind, and the chips'
/// read gives the same inputs without uses.
#[test]
fn the_narrowed_reads_match_the_whole_one() {
    let (pairing, _facts) = card(4);
    let whole = pairing.items_for_guid(DEVICE);
    for kind in [ItemKind::Button, ItemKind::Axis, ItemKind::Hat] {
        let want: Vec<(Option<i64>, usize)> = whole
            .iter()
            .filter(|i| i.kind == kind)
            .map(|i| (i.input_id, i.refs.len()))
            .collect();
        let got: Vec<(Option<i64>, usize)> = pairing
            .items_of_kind(DEVICE, kind)
            .iter()
            .map(|i| (i.input_id, i.refs.len()))
            .collect();
        assert_eq!(got, want);
    }
    let plain = pairing.inputs_for_guid(DEVICE);
    assert_eq!(plain.len(), whole.len());
    assert!(plain.iter().all(|i| i.refs.is_empty()));
    assert!(whole.iter().any(|i| !i.refs.is_empty()));
}

/// The next build asks the program again: a vJoy turned on between two builds changes what
/// the second build reads (nothing is kept from the first). Fails if a build kept its answers.
#[test]
fn the_next_build_sees_a_change() {
    let (pairing, facts) = card(3);
    let why = |pairing: &RustDeviceMapPairing| -> Vec<String> {
        pairing
            .items_of_kind(DEVICE, ItemKind::Button)
            .iter()
            .flat_map(|i| i.refs.iter().map(|r| r.usage.why.clone()))
            .filter(|w| !w.is_empty())
            .collect()
    };
    let before = why(&pairing);
    assert!(!before.is_empty());
    assert!(
        before.iter().all(|w| w.contains("is not Found.")),
        "{before:?}"
    );
    facts.set_vjoy_off(false);
    let after = why(&pairing);
    assert_ne!(before, after, "the second build did not ask again");
    assert!(
        after.iter().all(|w| w.contains("has no Buttons")),
        "{after:?}"
    );
}
