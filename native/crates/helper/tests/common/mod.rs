// SPDX-License-Identifier: GPL-3.0-only

#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test helpers shared by the test files"
)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use gremlin_core::wire::Frame;
use serde_json::Value;

/// A fresh empty folder below the temp folder.
pub fn temp_dir(tag: &str) -> PathBuf {
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "gremlin-helper-test-{}-{n}-{tag}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

pub fn frame(v: Value) -> Frame {
    v.as_object().unwrap().clone()
}

/// The Python-made expected values (`test/golden_files/make_helper_vectors.py`).
pub fn vectors() -> Value {
    const TEXT: &str = include_str!("../../../../../test/golden_files/helper_vectors.json");
    serde_json::from_str(TEXT).unwrap()
}
