// SPDX-License-Identifier: GPL-3.0-only

//! The extra change hooks (`add_on_change`): each runs after every change, beside the one
//! `use_on_change` hook, and neither takes the other's place.

use super::*;
use crate::clock::SystemClock;
use std::sync::atomic::{AtomicU32, Ordering};

/// Fails to compile on the old code: there was one hook slot (the watchdog's), so a part that
/// followed one setting would have taken the watchdog's hook from it.
#[test]
fn an_added_hook_and_the_one_hook_both_run_after_a_change() {
    let path = std::env::temp_dir().join(format!("gremlin-listeners-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let cfg = Config::open(path.clone(), Arc::new(SystemClock));
    let (one, added) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicU32::new(0)));
    let seen = Arc::clone(&one);
    cfg.use_on_change(Some(Arc::new(move || {
        seen.fetch_add(1, Ordering::SeqCst);
    })));
    let seen = Arc::clone(&added);
    cfg.add_on_change(Arc::new(move || {
        seen.fetch_add(1, Ordering::SeqCst);
    }));
    cfg.register(
        "global",
        "general",
        "n",
        PropertyType::Int,
        Value::Int(1),
        "",
        Map::from_iter([("min".to_owned(), 0.into()), ("max".to_owned(), 100.into())]),
        true,
    )
    .unwrap_or_default();
    assert_eq!(
        (one.load(Ordering::SeqCst), added.load(Ordering::SeqCst)),
        (1, 1)
    );
    cfg.set("global", "general", "n", Value::Int(2))
        .unwrap_or_default();
    // The watchdog's quit takes its hook off; the added one stays.
    cfg.use_on_change(None);
    cfg.set("global", "general", "n", Value::Int(3))
        .unwrap_or_default();
    assert_eq!(
        (one.load(Ordering::SeqCst), added.load(Ordering::SeqCst)),
        (2, 3)
    );
    let _ = std::fs::remove_file(&path);
}
