// SPDX-License-Identifier: GPL-3.0-only

//! One build asks the program each question once, every question included, and takes the
//! program's snapshot for one build when it has one.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};

use super::*;

/// Facts that count each question by name; `plugged` follows `plugged_now`.
#[derive(Default)]
struct Counting {
    asked: RefCell<BTreeMap<&'static str, usize>>,
    plugged_now: Cell<bool>,
    /// Hands a snapshot out (`snapshot_for_build`, counted under "snapshot").
    snapshots: bool,
}

impl Counting {
    fn ask(&self, name: &'static str) {
        *self.asked.borrow_mut().entry(name).or_default() += 1;
    }
    fn times(&self, name: &str) -> usize {
        self.asked.borrow().get(name).copied().unwrap_or_default()
    }
}

impl Facts for Counting {
    fn plugged(&self, _guid: &str, _name: &str) -> bool {
        self.ask("plugged");
        self.plugged_now.get()
    }
    fn device_name(&self, _guid: &str, _held: &str) -> String {
        self.ask("device_name");
        String::new()
    }
    fn vjoy_off(&self, _vjoy_id: u32) -> bool {
        self.ask("vjoy_off");
        false
    }
    fn vjoy_claim(&self, _vjoy_id: u32) -> Claim {
        self.ask("vjoy_claim");
        Claim::default()
    }
    fn vjoy_driver_ids(&self, _vjoy_id: u32, _kind: Kind) -> BTreeSet<u32> {
        self.ask("vjoy_driver_ids");
        BTreeSet::new()
    }
    fn xbox_pad_count(&self) -> u32 {
        self.ask("xbox_pad_count");
        1
    }
    fn xbox_pad_label(&self, _pad: u32) -> String {
        self.ask("xbox_pad_label");
        String::new()
    }
    fn xbox_available(&self) -> bool {
        self.ask("xbox_available");
        true
    }
    fn xbox_output_on(&self) -> bool {
        self.ask("xbox_output_on");
        true
    }
    fn osc_target_ids(&self) -> Vec<String> {
        self.ask("osc_target_ids");
        Vec::new()
    }
    fn osc_output_enabled(&self) -> bool {
        self.ask("osc_output_enabled");
        true
    }
    fn osc_input(&self, _uid: &str) -> Option<(InputType, i64)> {
        self.ask("osc_input");
        None
    }
    fn file_accessible(&self, _path: &str) -> bool {
        self.ask("file_accessible");
        true
    }
    fn logical(&self) -> LogicalDevice {
        self.ask("logical");
        LogicalDevice::default()
    }
    fn key_name(&self, _scan_code: u32, _extended: bool) -> String {
        self.ask("key_name");
        String::new()
    }
}

impl UsageFacts for Counting {
    fn vjoy_module_name(&self, _vjoy_id: u32) -> String {
        self.ask("vjoy_module_name");
        String::new()
    }
    fn device_ids(&self, _guid: &str) -> Option<(u16, u16)> {
        self.ask("device_ids");
        Some((1, 2))
    }
    fn snapshot_for_build(&self) -> Option<Box<dyn UsageFacts + '_>> {
        self.ask("snapshot");
        self.snapshots.then(|| {
            let lent: Box<dyn UsageFacts + '_> = Box::new(Lend(self));
            lent
        })
    }
}

/// A snapshot that hands every question to the counting facts under its own names.
struct Lend<'a>(&'a Counting);

impl Facts for Lend<'_> {
    fn plugged(&self, _guid: &str, _name: &str) -> bool {
        self.0.ask("snapshot.plugged");
        self.0.plugged_now.get()
    }
    fn device_name(&self, guid: &str, held: &str) -> String {
        self.0.device_name(guid, held)
    }
    fn vjoy_off(&self, vjoy_id: u32) -> bool {
        self.0.vjoy_off(vjoy_id)
    }
    fn vjoy_claim(&self, vjoy_id: u32) -> Claim {
        self.0.vjoy_claim(vjoy_id)
    }
    fn vjoy_driver_ids(&self, vjoy_id: u32, kind: Kind) -> BTreeSet<u32> {
        self.0.vjoy_driver_ids(vjoy_id, kind)
    }
    fn xbox_pad_count(&self) -> u32 {
        self.0.xbox_pad_count()
    }
    fn xbox_pad_label(&self, pad: u32) -> String {
        self.0.xbox_pad_label(pad)
    }
    fn xbox_available(&self) -> bool {
        self.0.xbox_available()
    }
    fn osc_target_ids(&self) -> Vec<String> {
        self.0.osc_target_ids()
    }
    fn osc_output_enabled(&self) -> bool {
        self.0.osc_output_enabled()
    }
    fn osc_input(&self, uid: &str) -> Option<(InputType, i64)> {
        self.0.osc_input(uid)
    }
    fn file_accessible(&self, path: &str) -> bool {
        self.0.file_accessible(path)
    }
    fn logical(&self) -> LogicalDevice {
        self.0.logical()
    }
    fn key_name(&self, scan_code: u32, extended: bool) -> String {
        self.0.key_name(scan_code, extended)
    }
}

impl UsageFacts for Lend<'_> {
    fn vjoy_module_name(&self, vjoy_id: u32) -> String {
        self.0.vjoy_module_name(vjoy_id)
    }
    fn device_ids(&self, guid: &str) -> Option<(u16, u16)> {
        self.0.device_ids(guid)
    }
}

/// Every question, three times over.
fn ask_everything(facts: &dyn UsageFacts) {
    for _ in 0..3 {
        facts.plugged("{G}", "Stick");
        facts.device_name("{G}", "");
        facts.vjoy_off(1);
        facts.vjoy_claim(1);
        facts.vjoy_driver_ids(1, Kind::Axis);
        facts.xbox_pad_count();
        facts.xbox_pad_label(1);
        facts.xbox_available();
        facts.xbox_output_on();
        facts.osc_target_ids();
        facts.osc_output_enabled();
        facts.osc_input("u");
        facts.file_accessible("C:/a.wav");
        facts.logical();
        facts.key_name(30, false);
        facts.vjoy_module_name(1);
        facts.device_ids("{G}");
    }
}

/// Fails on the old code: `plugged`, `file_accessible` and `device_ids` were passed straight
/// through, so a build asking them three times asked the program three times (the program
/// lists every joystick for each `plugged` and `device_ids`).
#[test]
fn one_build_asks_each_question_once_every_question_included() {
    let facts = Counting::default();
    let once = AskOnce::new(&facts);
    ask_everything(&once);
    let asked = facts.asked.borrow().clone();
    for (name, times) in &asked {
        if *name != "snapshot" {
            assert_eq!(*times, 1, "{name} was asked {times} times in one build");
        }
    }
    for name in [
        "plugged",
        "device_name",
        "vjoy_off",
        "vjoy_claim",
        "vjoy_driver_ids",
        "xbox_pad_count",
        "xbox_pad_label",
        "xbox_available",
        "xbox_output_on",
        "osc_target_ids",
        "osc_output_enabled",
        "osc_input",
        "file_accessible",
        "logical",
        "key_name",
        "vjoy_module_name",
        "device_ids",
    ] {
        assert_eq!(facts.times(name), 1, "{name} was not asked once");
    }
}

/// Fails on the old code (no `snapshot_for_build`; `AskOnce::new` asked the facts given): the
/// build asks the snapshot the facts make for it, once, and only that snapshot.
#[test]
fn a_build_asks_the_snapshot_the_facts_make_for_it() {
    let facts = Counting {
        snapshots: true,
        ..Counting::default()
    };
    facts.plugged_now.set(true);
    let once = AskOnce::new(&facts);
    assert_eq!(facts.times("snapshot"), 1);
    for _ in 0..3 {
        assert!(once.plugged("{G}", "Stick"));
    }
    assert_eq!(facts.times("snapshot.plugged"), 1);
    assert_eq!(
        facts.times("plugged"),
        0,
        "the facts given were asked, not the snapshot"
    );
    // An AskOnce over this one asks this one (no second snapshot).
    let inner = AskOnce::new(&once);
    assert!(inner.plugged("{G}", "Stick"));
    assert_eq!(facts.times("snapshot"), 1);
    assert_eq!(facts.times("snapshot.plugged"), 1);
}

/// A build keeps its answers only while it lasts: the next build sees a device unplugged.
#[test]
fn the_next_build_sees_what_changed() {
    let facts = Counting::default();
    facts.plugged_now.set(true);
    {
        let first = AskOnce::new(&facts);
        assert!(first.plugged("{G}", "Stick"));
        facts.plugged_now.set(false);
        assert!(first.plugged("{G}", "Stick"), "one build gives one answer");
    }
    let second = AskOnce::new(&facts);
    assert!(!second.plugged("{G}", "Stick"));
    assert_eq!(facts.times("plugged"), 2);
}

/// The program's own snapshot, owned by the build (`Engine::build_facts`).
#[test]
fn an_owned_snapshot_is_asked_once_per_question() {
    let facts = Counting {
        snapshots: true,
        ..Counting::default()
    };
    facts.plugged_now.set(true);
    let Some(own) = facts.snapshot_for_build() else {
        panic!("the counting facts hand a snapshot out");
    };
    let once = AskOnce::owning(own);
    for _ in 0..3 {
        assert!(once.plugged("{G}", "Stick"));
        assert_eq!(once.device_ids("{G}"), Some((1, 2)));
    }
    assert_eq!(facts.times("snapshot.plugged"), 1);
    assert_eq!(facts.times("device_ids"), 1);
}
