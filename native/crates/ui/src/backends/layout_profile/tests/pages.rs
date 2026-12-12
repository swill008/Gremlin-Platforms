// SPDX-License-Identifier: GPL-3.0-only

//! The Keyboard page's random walk over the real profile: [`KeyboardPage`] with its profile
//! questions answered by [`RustLayoutProfile`] (a keyboard key's id crosses the page's
//! `key_id` and the profile's `extended << 8 | scan code` here) and a plain in-memory key
//! layout. The Device Bindings, Logical Device and OSC pages walk the same way through
//! [`TestWorld::profile`] when their agents move onto it.

use std::cell::RefCell;

use super::*;
use crate::binding_pages::control_layout::{ControlLayout, Event};
use crate::binding_pages::keyboard_layout::{
    Code, KeyLayout, KeyboardBackend, KeyboardEnv, KeyboardEvent, KeyboardPage,
};
use crate::binding_pages::live_follow::FollowState;
use crate::binding_pages::random_walk::{exact, run_all};

const KEYBOARD: &str = "6f1d2b61-d5a0-11cf-bfc7-444553540000";
const MIXED: &str = "test/golden_files/profile/devices_mixed.xml";

/// The page's backend: the real profile, and a key layout kept in memory.
struct KeyboardOverProfile {
    profile: RustLayoutProfile,
    layout: RefCell<KeyLayout>,
    /// The unsaved names (`set_pending`); None until the page sets some. The file's names:
    /// none.
    names: RefCell<Option<Vec<(String, String)>>>,
}

impl ProfileAccess for KeyboardOverProfile {
    crate::binding_pages::forward_profile!(profile);
}

impl KeyboardEnv for KeyboardOverProfile {
    fn layout(&self) -> KeyLayout {
        self.layout.borrow().clone()
    }
    fn friendly_name_for(&self, ident: i64) -> String {
        let key = format!("key:{ident}");
        match &*self.names.borrow() {
            Some(names) => names
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| v.clone())
                .unwrap_or_else(|| self.friendly_name(ident)),
            None => self.friendly_name(ident),
        }
    }
    fn friendly_name(&self, _ident: i64) -> String {
        String::new()
    }
    fn set_pending(&mut self, layout: &KeyLayout, names: &[(String, String)]) {
        *self.layout.borrow_mut() = layout.clone();
        *self.names.borrow_mut() = Some(names.to_vec());
    }
    fn profile_codes(&self) -> Vec<Code> {
        self.profile
            .device_inputs()
            .into_iter()
            .map(|k| crate::binding_pages::keyboard_layout::key_code(k.id))
            .collect()
    }
    fn key_name(&self, code: Code) -> String {
        format!("Key {}", code.0)
    }
    fn virtual_code(&self, code: Code) -> Option<i64> {
        Some(code.0)
    }
}

impl KeyboardBackend for KeyboardOverProfile {
    fn event(&self, _event: &Event) {}
    fn keyboard_event(&self, _event: &KeyboardEvent) {}
    fn guid_text(&self) -> String {
        KEYBOARD.to_owned()
    }
    fn item_note(&self, real: Option<&InputKey>) -> String {
        self.profile.item_note(real, None)
    }
    fn follow_state(&self) -> FollowState {
        FollowState {
            input_highlighting: true,
            suspended: false,
            runtime_active: false,
        }
    }
}

#[test]
fn random_walk_keyboard_over_the_real_profile() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let facts = ScenarioFacts::from_spec(&golden["scenarios"]["partly"], &golden["key_names"]);
    let xml = repo_file(MIXED);
    let worlds: RefCell<Vec<Arc<TestWorld>>> = RefCell::new(Vec::new());
    let keys: [Code; 5] = [
        (30, false),
        (57, false),
        (42, true),
        (29, false),
        (1, false),
    ];
    let counts = run_all(
        "Keyboard over the real profile",
        || {
            let world = TestWorld::from_xml(&xml);
            world.set_facts(facts.clone());
            worlds.borrow_mut().push(world.clone());
            let backend = KeyboardOverProfile {
                profile: world.profile(KEYBOARD),
                layout: RefCell::default(),
                names: RefCell::default(),
            };
            let mut m = ControlLayout::new(KeyboardPage::new(backend));
            m.page.load();
            m
        },
        |m, rng| {
            let (scan, ext) = keys[rng.below(keys.len())];
            m.add_key(&[scan, i64::from(ext)], "").map(|_| ())
        },
        exact,
    );
    assert!(counts.steps >= crate::binding_pages::random_walk::STEPS);
    for op in ["action_ok", "delete_action", "delete_input"] {
        assert!(
            counts.by_op.get(op).copied().unwrap_or(0) > 0,
            "no {op} in {counts:?}"
        );
    }
    let start = TestWorld::from_xml(&xml).xml();
    let changed = worlds.borrow().iter().filter(|w| w.xml() != start).count();
    assert!(changed >= 3, "only {changed} walks changed the profile");
    for world in worlds.borrow().iter() {
        let text = world.xml();
        let back = ProfileModel::load(&text, None, &super::super::test_world::load_context())
            .expect("the profile a walk left reads back");
        assert_eq!(back.xml_text(), text);
    }
}
