// SPDX-License-Identifier: GPL-3.0-only

//! The program's facts for one build: every window, page, card or list build (and every walk
//! over a profile) makes one [`AskOnce`] at its top and passes it down, so each question (a
//! vJoy's claim, what its driver has, a device's name, whether it is plugged in) is asked of
//! the program once. The program makes its answers afresh each time, which a walk over a
//! thousand bindings can't wait for. Keep one only as long as the build: never in a field that
//! outlives it, never on a timer; the next build makes a new one and sees what changed.
//!
//! It answers every [`Facts`] and [`UsageFacts`] question; the guard test
//! `core/tests/ask_once_covers_facts.rs` fails when a question has no override here.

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

/// Whom the answers come from: the facts given, or the snapshot made for this build.
enum Source<'a> {
    Lent(&'a dyn UsageFacts),
    Own(Box<dyn UsageFacts + 'a>),
}

/// One build's answers (see the module text).
pub struct AskOnce<'a> {
    source: Source<'a>,
    plugged: Told<(String, String), bool>,
    names: Told<(String, String), String>,
    off: Told<u32, bool>,
    claims: Told<u32, Claim>,
    driver_ids: Told<(u32, &'static str), BTreeSet<u32>>,
    modules: Told<u32, String>,
    usb_ids: Told<String, Option<(u16, u16)>>,
    pads: Told<u32, String>,
    pad_count: Told<(), u32>,
    xbox: Told<(), bool>,
    xbox_on: Told<(), bool>,
    targets: Told<(), Vec<String>>,
    osc_on: Told<(), bool>,
    osc_inputs: Told<String, Option<(InputType, i64)>>,
    files: Told<String, bool>,
    logical: Told<(), LogicalDevice>,
    keys: Told<(u32, bool), String>,
}

impl<'a> AskOnce<'a> {
    /// One build's answers over `facts`: over the snapshot `facts` makes for one build when it
    /// has one ([`UsageFacts::snapshot_for_build`]: the program's lists its joysticks and vJoy
    /// devices once), else over `facts` itself.
    pub fn new(facts: &'a dyn UsageFacts) -> AskOnce<'a> {
        let source = match facts.snapshot_for_build() {
            Some(own) => Source::Own(own),
            None => Source::Lent(facts),
        };
        AskOnce::over(source)
    }

    /// One build's answers over facts made for this build (the program's
    /// `Engine::build_facts`).
    pub fn owning(facts: Box<dyn UsageFacts + 'a>) -> AskOnce<'a> {
        AskOnce::over(Source::Own(facts))
    }

    fn over(source: Source<'a>) -> AskOnce<'a> {
        AskOnce {
            source,
            plugged: Told::default(),
            names: Told::default(),
            off: Told::default(),
            claims: Told::default(),
            driver_ids: Told::default(),
            modules: Told::default(),
            usb_ids: Told::default(),
            pads: Told::default(),
            pad_count: Told::default(),
            xbox: Told::default(),
            xbox_on: Told::default(),
            targets: Told::default(),
            osc_on: Told::default(),
            osc_inputs: Told::default(),
            files: Told::default(),
            logical: Told::default(),
            keys: Told::default(),
        }
    }

    fn facts(&self) -> &dyn UsageFacts {
        match &self.source {
            Source::Lent(facts) => *facts,
            Source::Own(facts) => facts.as_ref(),
        }
    }
}

impl Facts for AskOnce<'_> {
    fn plugged(&self, guid: &str, name: &str) -> bool {
        let key = (guid.to_owned(), name.to_owned());
        once(&self.plugged, key, || self.facts().plugged(guid, name))
    }
    fn device_name(&self, guid: &str, held: &str) -> String {
        let key = (guid.to_owned(), held.to_owned());
        once(&self.names, key, || self.facts().device_name(guid, held))
    }
    fn vjoy_off(&self, vjoy_id: u32) -> bool {
        once(&self.off, vjoy_id, || self.facts().vjoy_off(vjoy_id))
    }
    fn vjoy_claim(&self, vjoy_id: u32) -> Claim {
        once(&self.claims, vjoy_id, || self.facts().vjoy_claim(vjoy_id))
    }
    fn vjoy_driver_ids(&self, vjoy_id: u32, kind: Kind) -> BTreeSet<u32> {
        once(&self.driver_ids, (vjoy_id, kind.name()), || {
            self.facts().vjoy_driver_ids(vjoy_id, kind)
        })
    }
    fn xbox_pad_count(&self) -> u32 {
        once(&self.pad_count, (), || self.facts().xbox_pad_count())
    }
    fn xbox_pad_label(&self, pad: u32) -> String {
        once(&self.pads, pad, || self.facts().xbox_pad_label(pad))
    }
    fn xbox_available(&self) -> bool {
        once(&self.xbox, (), || self.facts().xbox_available())
    }
    fn xbox_output_on(&self) -> bool {
        once(&self.xbox_on, (), || self.facts().xbox_output_on())
    }
    fn osc_target_ids(&self) -> Vec<String> {
        once(&self.targets, (), || self.facts().osc_target_ids())
    }
    fn osc_output_enabled(&self) -> bool {
        once(&self.osc_on, (), || self.facts().osc_output_enabled())
    }
    fn osc_input(&self, uid: &str) -> Option<(InputType, i64)> {
        once(&self.osc_inputs, uid.to_owned(), || {
            self.facts().osc_input(uid)
        })
    }
    fn file_accessible(&self, path: &str) -> bool {
        once(&self.files, path.to_owned(), || {
            self.facts().file_accessible(path)
        })
    }
    fn logical(&self) -> LogicalDevice {
        once(&self.logical, (), || self.facts().logical())
    }
    fn key_name(&self, scan_code: u32, extended: bool) -> String {
        once(&self.keys, (scan_code, extended), || {
            self.facts().key_name(scan_code, extended)
        })
    }
}

impl UsageFacts for AskOnce<'_> {
    fn vjoy_module_name(&self, vjoy_id: u32) -> String {
        once(&self.modules, vjoy_id, || {
            self.facts().vjoy_module_name(vjoy_id)
        })
    }
    fn device_ids(&self, guid: &str) -> Option<(u16, u16)> {
        once(&self.usb_ids, guid.to_owned(), || {
            self.facts().device_ids(guid)
        })
    }
    /// Already one build's answers: an `AskOnce` made over this one asks this one.
    fn snapshot_for_build(&self) -> Option<Box<dyn UsageFacts + '_>> {
        None
    }
}

#[cfg(test)]
mod tests;
