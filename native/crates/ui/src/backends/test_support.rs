// SPDX-License-Identifier: GPL-3.0-only

//! Fakes the J2-W1B backend tests share: a settings owner over a map, a main thread that
//! is the test's own thread.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread::{self, ThreadId};

use gremlin_core::config::{PropertyType, Value};
use gremlin_core::error::{GremlinError, Result};
use gremlin_core::health::Facts;
use gremlin_core::modules::{Claim, Kind};
use gremlin_core::notices::hub::Hub;
use gremlin_core::notices::MainThread;
use gremlin_core::owners::{ConfigOwner, FileOwner};
use gremlin_core::sync::lock;
use gremlin_core::usages::UsageFacts;
use gremlin_core::wiring::LogicalDevice;

pub type Key = (String, String, String);

/// A settings owner over a map; only registered keys can be set, as `Configuration.set`.
#[derive(Default)]
pub struct FakeConfig {
    pub data: Mutex<BTreeMap<Key, (PropertyType, Value)>>,
    /// Every successful `set`, in order.
    pub sets: Mutex<Vec<(Key, Value)>>,
}

pub fn key(s: &str, g: &str, n: &str) -> Key {
    (s.to_owned(), g.to_owned(), n.to_owned())
}

impl FakeConfig {
    pub fn with(entries: &[((&str, &str, &str), PropertyType, Value)]) -> Arc<Self> {
        let config = Self::default();
        for ((s, g, n), data_type, value) in entries {
            lock(&config.data).insert(key(s, g, n), (*data_type, value.clone()));
        }
        Arc::new(config)
    }

    pub fn get(&self, s: &str, g: &str, n: &str) -> Option<Value> {
        lock(&self.data).get(&key(s, g, n)).map(|e| e.1.clone())
    }

    pub fn set_count(&self) -> usize {
        lock(&self.sets).len()
    }
}

impl FileOwner for FakeConfig {
    fn owner_name(&self) -> &'static str {
        "config"
    }
    fn owned_paths(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn flush(&self) {}
}

impl ConfigOwner for FakeConfig {
    fn value(&self, s: &str, g: &str, n: &str) -> Result<Value> {
        self.get(s, g, n).ok_or_else(|| {
            GremlinError::Gremlin(format!(
                "No parameter with key ('{s}', '{g}', '{n}') exists."
            ))
        })
    }

    fn set(&self, s: &str, g: &str, n: &str, value: Value) -> Result<()> {
        let mut data = lock(&self.data);
        let Some(entry) = data.get_mut(&key(s, g, n)) else {
            return Err(GremlinError::Gremlin(format!(
                "No parameter with key ('{s}', '{g}', '{n}') exists."
            )));
        };
        entry.1 = value.clone();
        lock(&self.sets).push((key(s, g, n), value));
        Ok(())
    }

    fn exists(&self, s: &str, g: &str, n: &str) -> bool {
        lock(&self.data).contains_key(&key(s, g, n))
    }

    fn sections(&self) -> Vec<String> {
        let mut names: Vec<String> = lock(&self.data).keys().map(|k| k.0.clone()).collect();
        names.dedup();
        names
    }

    fn groups(&self, s: &str) -> Vec<String> {
        let mut names: Vec<String> = lock(&self.data)
            .keys()
            .filter(|k| k.0 == s)
            .map(|k| k.1.clone())
            .collect();
        names.dedup();
        names
    }

    fn entries(&self, s: &str, g: &str) -> Vec<String> {
        lock(&self.data)
            .keys()
            .filter(|k| k.0 == s && k.1 == g)
            .map(|k| k.2.clone())
            .collect()
    }

    fn description(&self, _s: &str, _g: &str, _n: &str) -> Result<String> {
        Ok(String::new())
    }

    fn properties(&self, _s: &str, _g: &str, _n: &str) -> Result<gremlin_core::owners::Doc> {
        Ok(gremlin_core::owners::Doc::new())
    }

    fn data_type(&self, s: &str, g: &str, n: &str) -> Result<PropertyType> {
        lock(&self.data)
            .get(&key(s, g, n))
            .map(|e| e.0)
            .ok_or_else(|| GremlinError::Gremlin("no such key".to_owned()))
    }
}

/// The main thread of a test: the test's own thread; posted jobs run when asked.
pub struct TestMain {
    main: ThreadId,
    jobs: Mutex<Vec<Box<dyn FnOnce() + Send>>>,
}

impl TestMain {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            main: thread::current().id(),
            jobs: Mutex::new(Vec::new()),
        })
    }

    pub fn run_pending(&self) {
        loop {
            let jobs: Vec<_> = std::mem::take(&mut *lock(&self.jobs));
            if jobs.is_empty() {
                return;
            }
            for job in jobs {
                job();
            }
        }
    }
}

impl MainThread for TestMain {
    fn is_main(&self) -> bool {
        thread::current().id() == self.main
    }
    fn post(&self, job: Box<dyn FnOnce() + Send>) {
        lock(&self.jobs).push(job);
    }
}

/// A real hub over a test main thread.
pub fn hub() -> (Arc<Hub>, Arc<TestMain>) {
    let main = TestMain::new();
    (Arc::new(Hub::new(main.clone())), main)
}

/// The program's facts with nothing in them (two Xbox pads, no vJoy, no OSC): for tests that
/// read a profile's uses and look at what they send, not at whether it works.
pub struct NoFacts;

impl Facts for NoFacts {
    fn plugged(&self, _: &str, _: &str) -> bool {
        true
    }
    fn device_name(&self, _: &str) -> String {
        String::new()
    }
    fn vjoy_off(&self, _: u32) -> bool {
        true
    }
    fn vjoy_claim(&self, _: u32) -> Claim {
        Claim::default()
    }
    fn vjoy_driver_ids(&self, _: u32, _: Kind) -> BTreeSet<u32> {
        BTreeSet::new()
    }
    fn xbox_pad_count(&self) -> u32 {
        2
    }
    fn xbox_pad_label(&self, pad: u32) -> String {
        format!("Xbox 360 {pad}")
    }
    fn xbox_available(&self) -> bool {
        true
    }
    fn osc_target_ids(&self) -> Vec<String> {
        Vec::new()
    }
    fn osc_output_enabled(&self) -> bool {
        false
    }
    fn osc_input(&self, _: &str) -> Option<(gremlin_core::event::InputType, i64)> {
        None
    }
    fn file_accessible(&self, _: &str) -> bool {
        false
    }
    fn logical(&self) -> LogicalDevice {
        LogicalDevice::new(Vec::new())
    }
    fn key_name(&self, _: u32, _: bool) -> String {
        String::new()
    }
}

impl UsageFacts for NoFacts {}
