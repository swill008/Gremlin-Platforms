// SPDX-License-Identifier: GPL-3.0-only

//! The program's facts for one walk over a profile: what is asked for every action (a vJoy's
//! claim, what its driver has, a device's name) is asked of the program once. The program makes
//! its answers afresh each time, which a walk over a thousand bindings can't wait for. Keep one
//! only as long as the walk.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::hash::Hash;

use crate::event::InputType;
use crate::health::Facts;
use crate::modules::{Claim, Kind};
use crate::wiring::LogicalDevice;

use super::UsageFacts;

type Told<K, V> = RefCell<HashMap<K, V>>;

fn once<K: Eq + Hash, V: Clone>(told: &Told<K, V>, key: K, ask: impl FnOnce() -> V) -> V {
    let known = told.borrow().get(&key).cloned();
    known.unwrap_or_else(|| {
        let answer = ask();
        told.borrow_mut().insert(key, answer.clone());
        answer
    })
}

pub(crate) struct AskOnce<'a> {
    facts: &'a dyn UsageFacts,
    names: Told<(String, String), String>,
    off: Told<u32, bool>,
    claims: Told<u32, Claim>,
    driver_ids: Told<(u32, &'static str), BTreeSet<u32>>,
    modules: Told<u32, String>,
    pads: Told<u32, String>,
    pad_count: Told<(), u32>,
    xbox: Told<(), bool>,
    xbox_on: Told<(), bool>,
    targets: Told<(), Vec<String>>,
    osc_on: Told<(), bool>,
    osc_inputs: Told<String, Option<(InputType, i64)>>,
    logical: Told<(), LogicalDevice>,
    keys: Told<(u32, bool), String>,
}

impl<'a> AskOnce<'a> {
    pub(crate) fn new(facts: &'a dyn UsageFacts) -> AskOnce<'a> {
        AskOnce {
            facts,
            names: Told::default(),
            off: Told::default(),
            claims: Told::default(),
            driver_ids: Told::default(),
            modules: Told::default(),
            pads: Told::default(),
            pad_count: Told::default(),
            xbox: Told::default(),
            xbox_on: Told::default(),
            targets: Told::default(),
            osc_on: Told::default(),
            osc_inputs: Told::default(),
            logical: Told::default(),
            keys: Told::default(),
        }
    }
}

impl Facts for AskOnce<'_> {
    fn plugged(&self, guid: &str, name: &str) -> bool {
        self.facts.plugged(guid, name)
    }
    fn device_name(&self, guid: &str, held: &str) -> String {
        let key = (guid.to_owned(), held.to_owned());
        once(&self.names, key, || self.facts.device_name(guid, held))
    }
    fn vjoy_off(&self, vjoy_id: u32) -> bool {
        once(&self.off, vjoy_id, || self.facts.vjoy_off(vjoy_id))
    }
    fn vjoy_claim(&self, vjoy_id: u32) -> Claim {
        once(&self.claims, vjoy_id, || self.facts.vjoy_claim(vjoy_id))
    }
    fn vjoy_driver_ids(&self, vjoy_id: u32, kind: Kind) -> BTreeSet<u32> {
        once(&self.driver_ids, (vjoy_id, kind.name()), || {
            self.facts.vjoy_driver_ids(vjoy_id, kind)
        })
    }
    fn xbox_pad_count(&self) -> u32 {
        once(&self.pad_count, (), || self.facts.xbox_pad_count())
    }
    fn xbox_pad_label(&self, pad: u32) -> String {
        once(&self.pads, pad, || self.facts.xbox_pad_label(pad))
    }
    fn xbox_available(&self) -> bool {
        once(&self.xbox, (), || self.facts.xbox_available())
    }
    fn xbox_output_on(&self) -> bool {
        once(&self.xbox_on, (), || self.facts.xbox_output_on())
    }
    fn osc_target_ids(&self) -> Vec<String> {
        once(&self.targets, (), || self.facts.osc_target_ids())
    }
    fn osc_output_enabled(&self) -> bool {
        once(&self.osc_on, (), || self.facts.osc_output_enabled())
    }
    fn osc_input(&self, uid: &str) -> Option<(InputType, i64)> {
        once(&self.osc_inputs, uid.to_owned(), || {
            self.facts.osc_input(uid)
        })
    }
    fn file_accessible(&self, path: &str) -> bool {
        self.facts.file_accessible(path)
    }
    fn logical(&self) -> LogicalDevice {
        once(&self.logical, (), || self.facts.logical())
    }
    fn key_name(&self, scan_code: u32, extended: bool) -> String {
        once(&self.keys, (scan_code, extended), || {
            self.facts.key_name(scan_code, extended)
        })
    }
}

impl UsageFacts for AskOnce<'_> {
    fn vjoy_module_name(&self, vjoy_id: u32) -> String {
        once(&self.modules, vjoy_id, || {
            self.facts.vjoy_module_name(vjoy_id)
        })
    }
    fn device_ids(&self, guid: &str) -> Option<(u16, u16)> {
        self.facts.device_ids(guid)
    }
}
