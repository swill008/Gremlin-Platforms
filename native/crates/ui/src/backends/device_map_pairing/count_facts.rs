// SPDX-License-Identifier: GPL-3.0-only

//! Test facts that count each question asked of them (the window-speed tests): the program's
//! answers are those of `NoFacts`, except the vJoy off switch, which a test can flip between
//! two builds to see that the second build asks afresh.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

use gremlin_core::event::InputType;
use gremlin_core::health::Facts;
use gremlin_core::modules::{Claim, Kind};
use gremlin_core::sync::lock;
use gremlin_core::usages::UsageFacts;
use gremlin_core::wiring::LogicalDevice;

use crate::backends::test_support::NoFacts;

#[derive(Default)]
pub(crate) struct CountingFacts {
    asked: Mutex<BTreeMap<String, usize>>,
    /// vJoy devices read as turned off while this is set.
    vjoy_is_off: AtomicBool,
    /// How many times an `AskOnce` asked these facts for its snapshot of the program.
    snapshots: AtomicUsize,
    /// For each snapshot, whether the Device Bindings rows' step was running when it was taken.
    snapshot_in_rows_step: Mutex<Vec<bool>>,
}

impl CountingFacts {
    pub(crate) fn new() -> Self {
        let facts = Self::default();
        facts.vjoy_is_off.store(true, Ordering::SeqCst);
        facts
    }

    /// The vJoy devices are turned off (true, as `NoFacts` has them) or on.
    pub(crate) fn set_vjoy_off(&self, off: bool) {
        self.vjoy_is_off.store(off, Ordering::SeqCst);
    }

    /// Forgets what was asked so far, and the snapshots.
    pub(crate) fn reset(&self) {
        lock(&self.asked).clear();
        self.snapshots.store(0, Ordering::SeqCst);
        lock(&self.snapshot_in_rows_step).clear();
    }

    /// For each snapshot taken, whether the "Build the Device Bindings rows" step was running.
    pub(crate) fn snapshots_in_rows_step(&self) -> Vec<bool> {
        lock(&self.snapshot_in_rows_step).clone()
    }

    /// How many snapshots of the program were taken from these facts (one per
    /// [`gremlin_core::usages::AskOnce`] made over them).
    pub(crate) fn snapshots(&self) -> usize {
        self.snapshots.load(Ordering::SeqCst)
    }

    /// How many questions were asked in all.
    pub(crate) fn total(&self) -> usize {
        lock(&self.asked).values().sum()
    }

    /// The most times any one question was asked.
    pub(crate) fn most_asked(&self) -> usize {
        lock(&self.asked).values().copied().max().unwrap_or(0)
    }

    /// The questions asked more than once, for a failure message.
    pub(crate) fn repeated(&self) -> Vec<String> {
        lock(&self.asked)
            .iter()
            .filter(|(_, n)| **n > 1)
            .map(|(q, n)| format!("{q} x{n}"))
            .collect()
    }

    fn note(&self, question: String) {
        *lock(&self.asked).entry(question).or_default() += 1;
    }
}

impl Facts for CountingFacts {
    fn plugged(&self, guid: &str, name: &str) -> bool {
        self.note(format!("plugged {guid}"));
        NoFacts.plugged(guid, name)
    }
    fn device_name(&self, guid: &str, held: &str) -> String {
        self.note(format!("name {guid} {held}"));
        NoFacts.device_name(guid, held)
    }
    fn vjoy_off(&self, vjoy_id: u32) -> bool {
        self.note(format!("off {vjoy_id}"));
        self.vjoy_is_off.load(Ordering::SeqCst)
    }
    fn vjoy_claim(&self, vjoy_id: u32) -> Claim {
        self.note(format!("claim {vjoy_id}"));
        NoFacts.vjoy_claim(vjoy_id)
    }
    fn vjoy_driver_ids(&self, vjoy_id: u32, kind: Kind) -> BTreeSet<u32> {
        self.note(format!("driver {vjoy_id} {}", kind.name()));
        NoFacts.vjoy_driver_ids(vjoy_id, kind)
    }
    fn xbox_pad_count(&self) -> u32 {
        self.note("pad count".to_owned());
        NoFacts.xbox_pad_count()
    }
    fn xbox_pad_label(&self, pad: u32) -> String {
        self.note(format!("pad label {pad}"));
        NoFacts.xbox_pad_label(pad)
    }
    fn xbox_available(&self) -> bool {
        self.note("xbox available".to_owned());
        NoFacts.xbox_available()
    }
    fn osc_target_ids(&self) -> Vec<String> {
        self.note("osc targets".to_owned());
        NoFacts.osc_target_ids()
    }
    fn osc_output_enabled(&self) -> bool {
        self.note("osc enabled".to_owned());
        NoFacts.osc_output_enabled()
    }
    fn osc_input(&self, uid: &str) -> Option<(InputType, i64)> {
        self.note(format!("osc input {uid}"));
        NoFacts.osc_input(uid)
    }
    fn file_accessible(&self, path: &str) -> bool {
        self.note(format!("file {path}"));
        NoFacts.file_accessible(path)
    }
    fn logical(&self) -> LogicalDevice {
        self.note("logical".to_owned());
        NoFacts.logical()
    }
    fn key_name(&self, scan_code: u32, extended: bool) -> String {
        self.note(format!("key {scan_code} {extended}"));
        NoFacts.key_name(scan_code, extended)
    }
}

impl UsageFacts for CountingFacts {
    fn snapshot_for_build(&self) -> Option<Box<dyn UsageFacts + '_>> {
        self.snapshots.fetch_add(1, Ordering::SeqCst);
        lock(&self.snapshot_in_rows_step)
            .push(gremlin_core::trace_response::is_open("list.bindings_rows"));
        None
    }
    fn vjoy_module_name(&self, vjoy_id: u32) -> String {
        self.note(format!("module name {vjoy_id}"));
        String::new()
    }
}
