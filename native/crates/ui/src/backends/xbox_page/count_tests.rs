// SPDX-License-Identifier: GPL-3.0-only

//! One build of the Xbox page asks the program once per question, not once per input, and the
//! next build asks afresh (a change to the profile between two builds shows).

use std::sync::Mutex;

use gremlin_core::sync::lock;

use super::*;
use crate::backends::device_map_pairing::count_facts::CountingFacts;

/// An action id the profile reader accepts.
fn uid(n: usize) -> String {
    format!("00000000-0000-4000-8000-{n:012}")
}

const DEVICE: &str = "11111111-1111-4111-8111-111111111111";

fn profile_text(buttons: usize) -> String {
    let mut inputs = String::new();
    let mut library = String::new();
    for n in 1..=buttons {
        let (a, r) = (uid(n), uid(n + 100));
        inputs.push_str(&format!(
            "<input><device-id>{DEVICE}</device-id><input-type>button</input-type><mode>Default</mode>\
             <input-id>{n}</input-id><action-configuration><root-action>{r}</root-action>\
             <behavior>button</behavior></action-configuration></input>"
        ));
        library.push_str(&format!(
            "<action id=\"{a}\" type=\"map-to-xbox\">\
             <property type=\"int\"><name>xbox-device-id</name><value>1</value></property>\
             <property type=\"string\"><name>xbox-target</name><value>a</value></property>\
             </action><action id=\"{r}\" type=\"root\"><actions><action-id>{a}</action-id></actions></action>"
        ));
    }
    format!(
        "<profile version=\"16\"><inputs>{inputs}</inputs><library>{library}</library>\
         <modes><mode>Default</mode></modes></profile>"
    )
}

struct CountWorld {
    profile: Mutex<Profile>,
    facts: Arc<CountingFacts>,
    labels: Mutex<usize>,
}

impl XboxPageWorld for CountWorld {
    fn with_profile(&self, read: &mut dyn FnMut(Option<&Profile>)) {
        read(Some(&*lock(&self.profile)));
    }
    fn facts(&self) -> Arc<dyn UsageFacts> {
        self.facts.clone()
    }
    fn device_label(&self, guid: &str) -> String {
        *lock(&self.labels) += 1;
        guid.to_owned()
    }
    fn logical_label(&self, _input_type: &str, _number: i64) -> Option<String> {
        None
    }
    fn pads_on(&self) -> Vec<i64> {
        Vec::new()
    }
    fn pad_label(&self, pad: i64) -> String {
        format!("pad {pad}")
    }
    fn report(&self, _pad: i64) -> Option<PadReport> {
        None
    }
    fn driver_installed(&self) -> bool {
        true
    }
    fn driver_version(&self) -> String {
        String::new()
    }
    fn driver_problem(&self) -> (String, String) {
        (String::new(), String::new())
    }
    fn open_url(&self, _url: &str) {}
    fn open_joy_cpl(&self) -> Result<(), String> {
        Ok(())
    }
}

fn page(buttons: usize) -> (Arc<CountWorld>, RustXboxBackend) {
    let world = Arc::new(CountWorld {
        profile: Mutex::new(gremlin_core::profile_xml::read(&profile_text(buttons)).unwrap()),
        facts: Arc::new(CountingFacts::new()),
        labels: Mutex::new(0),
    });
    let backend = RustXboxBackend::new(world.clone());
    (world, backend)
}

/// Fails on the old code: `devices()` called `item_usages_alone` over the raw facts for every
/// input, so with 8 Map to Xbox buttons the pad count and the driver check were each asked 8
/// times (and the device's label 8 times); now each is asked once for the page.
#[test]
fn one_page_build_asks_each_question_once() {
    let (world, backend) = page(8);
    let devices = backend.devices();
    assert_eq!(devices.len(), 1);
    assert_eq!(devices[0].items.len(), 8);
    assert!(world.facts.total() > 0, "nothing was asked");
    assert_eq!(world.facts.most_asked(), 1, "{:?}", world.facts.repeated());
    assert_eq!(*lock(&world.labels), 1, "the device's label once");
}

/// The next build asks the program again and sees the profile as it is then.
#[test]
fn the_next_build_sees_a_change() {
    let (world, backend) = page(3);
    assert_eq!(backend.devices()[0].items.len(), 3);
    let first = world.facts.total();
    world.facts.reset();
    *lock(&world.profile) = gremlin_core::profile_xml::read(&profile_text(5)).unwrap();
    assert_eq!(backend.devices()[0].items.len(), 5);
    assert_eq!(world.facts.total(), first, "the second build asked afresh");
}
