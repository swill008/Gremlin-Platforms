// SPDX-License-Identifier: GPL-3.0-only

//! Red debug mode's backend over the real tracer and a settings owner over a map. Expected
//! values come from `rust_install._DebugModeBackend`
//! (`test/golden_files/make_debug_mode_expected.py`).

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

use gremlin_core::clock::VirtualClock;
use gremlin_core::config::{PropertyType, Value};
use serde_json::Value as Json;

use super::*;
use crate::backends::test_support::FakeConfig;
use crate::diagnostics_window::{debug_mode_active, normalize_level};

fn golden() -> Json {
    serde_json::from_str(include_str!(
        "../../../../../../test/golden_files/debug_mode_expected.json"
    ))
    .expect("valid JSON")
}

struct Feed(AtomicBool);

impl LogFeed for Feed {
    fn active(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
    fn last_seq(&self) -> u64 {
        0
    }
    fn start(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
    fn stop(&self) {
        self.0.store(false, Ordering::SeqCst);
    }
    fn entries_after(&self, _: u64) -> Vec<crate::live_log_window::FeedEntry> {
        Vec::new()
    }
    fn clear(&self) {}
    fn add_listener(&self, _: Box<dyn Fn() + Send + Sync>) {}
}

#[test]
fn the_saved_level_and_the_frame_follow_python() {
    let g = golden();
    let config = FakeConfig::with(&[]);
    let clock = Arc::new(VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::ZERO));
    let feed = Arc::new(Feed(AtomicBool::new(false)));
    let tracer = Tracer::new(clock, None);
    let b = RustDebugModeBackend::new(feed.clone(), tracer.clone(), config.clone());
    for row in g["rows"].as_array().expect("rows") {
        let step = row["step"].as_str().expect("step");
        match step {
            "unregistered" => {}
            "default" => {
                config.data.lock().expect("data").insert(
                    crate::backends::test_support::key("global", "general", "log-level"),
                    (PropertyType::String, Value::Text("Warning".into())),
                );
            }
            level => config
                .set("global", "general", "log-level", Value::Text(level.into()))
                .expect("set"),
        }
        assert_eq!(b.saved_level().as_deref(), row["saved"].as_str(), "{row}");
        if let Some(all) = row["all"].as_bool() {
            assert_eq!(debug_mode_active(&b), all, "{row}");
            assert_eq!(normalize_level(b.saved_level().as_deref()) == "ALL", all);
        }
    }
    // The frame also shows while the Live feed runs or tracing is on.
    config
        .set(
            "global",
            "general",
            "log-level",
            Value::Text("Warning".into()),
        )
        .expect("set");
    let s = &g["state"];
    assert_eq!(b.feed_active(), s["feed"] == Json::Bool(true));
    assert_eq!(b.tracing(), s["tracing"] == Json::Bool(true));
    assert!(!debug_mode_active(&b));
    feed.start();
    assert_eq!(b.feed_active(), s["feed_after_start"] == Json::Bool(true));
    assert!(debug_mode_active(&b));
    feed.stop();
    tracer.set_enabled(true);
    assert_eq!(b.tracing(), s["tracing_on"] == Json::Bool(true));
    assert!(debug_mode_active(&b));
    tracer.set_enabled(false);
    assert!(!debug_mode_active(&b));
}
