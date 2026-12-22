// SPDX-License-Identifier: GPL-3.0-only

//! The facts owner (13 S132). Every test fails on the old code: there was no facts owner.

use std::sync::atomic::{AtomicU64, Ordering};

use super::*;

/// Facts with a `memory` section whose private bytes come from `bytes` (read each time).
fn facts_over(bytes: &Arc<AtomicU64>) -> Facts {
    let facts = Facts::default();
    let source = Arc::clone(bytes);
    facts.register(
        "memory",
        Arc::new(move || {
            Ok(json!({
                "private_bytes": source.load(Ordering::SeqCst),
                "drivers": ["NVIDIA"],
                "processor_percent": 1.5,
            }))
        }),
    );
    facts
}

#[test]
fn read_answers_each_section_now_and_one_section_by_name() {
    let bytes = Arc::new(AtomicU64::new(100));
    let facts = facts_over(&bytes);
    facts.register("other", Arc::new(|| Err("not wired".to_owned())));
    assert_eq!(facts.names(), vec!["memory", "other"]);
    let all = facts.read(None).unwrap();
    assert_eq!(all["memory"]["private_bytes"], json!(100));
    assert_eq!(all["other"], json!({"error": "not wired"}));
    bytes.store(250, Ordering::SeqCst);
    let one = facts.read(Some("memory")).unwrap();
    assert_eq!(one.len(), 1);
    assert_eq!(one["memory"]["private_bytes"], json!(250));
    let missing = facts.read(Some("disk")).unwrap_err();
    assert!(matches!(&missing, FactsError::NotFound(t) if t.contains("memory, other")));
}

#[test]
fn a_section_registered_again_replaces_its_reader_and_keeps_its_place() {
    let facts = Facts::default();
    facts.register("memory", Arc::new(|| Ok(json!(1))));
    facts.register("other", Arc::new(|| Ok(json!(2))));
    facts.register("memory", Arc::new(|| Ok(json!(3))));
    assert_eq!(facts.names(), vec!["memory", "other"]);
    assert_eq!(facts.read(Some("memory")).unwrap()["memory"], json!(3));
}

#[test]
fn keep_takes_a_few_sets_and_a_fifth_drops_the_oldest() {
    let bytes = Arc::new(AtomicU64::new(1));
    let facts = facts_over(&bytes);
    for name in ["a", "b", "c", "d"] {
        let kept = facts.keep(name).unwrap();
        assert_eq!(kept.sections, vec!["memory"]);
        assert_eq!(kept.dropped, None, "{name}");
    }
    let fifth = facts.keep("e").unwrap();
    assert_eq!(fifth.dropped.as_deref(), Some("a"));
    assert_eq!(facts.kept_names(), vec!["b", "c", "d", "e"]);
    // Kept again: replaced, now the newest, nothing dropped.
    assert_eq!(facts.keep("b").unwrap().dropped, None);
    assert_eq!(facts.kept_names(), vec!["c", "d", "e", "b"]);
}

#[test]
fn keep_refuses_bad_names_and_now() {
    let facts = facts_over(&Arc::new(AtomicU64::new(1)));
    let too_long = "x".repeat(NAME_MAX + 1);
    for bad in ["", "now", "a/b", "tray:in", too_long.as_str()] {
        assert!(
            matches!(facts.keep(bad), Err(FactsError::BadName(_))),
            "{bad:?}"
        );
    }
    assert!(facts.keep("before tray-in_1.2").is_ok());
    assert!(facts.keep(&"y".repeat(NAME_MAX)).is_ok());
}

#[test]
fn compare_answers_the_differences_field_by_field_with_the_change() {
    let bytes = Arc::new(AtomicU64::new(1_000));
    let facts = facts_over(&bytes);
    facts.keep("before").unwrap();
    bytes.store(400, Ordering::SeqCst);
    let against_now = facts.compare("before", NOW).unwrap();
    assert_eq!(
        against_now.differences,
        vec![Difference {
            path: "memory.private_bytes".to_owned(),
            a: json!(1_000),
            b: json!(400),
            change: Some(json!(-600)),
        }]
    );
    // drivers.0 and processor_percent are the same.
    assert_eq!(against_now.same, 2);
    facts.keep("after").unwrap();
    let kept = facts.compare("before", "after").unwrap();
    assert_eq!(kept.differences, against_now.differences);
    let missing = facts.compare("before", "later").unwrap_err();
    assert!(matches!(&missing, FactsError::NotFound(t) if t.contains("before, after")));
}

#[test]
fn compare_marks_a_field_missing_on_one_side_with_null_and_no_change() {
    let facts = Facts::default();
    let step = Arc::new(AtomicU64::new(0));
    let reader = Arc::clone(&step);
    facts.register(
        "memory",
        Arc::new(move || {
            Ok(if reader.load(Ordering::SeqCst) == 0 {
                json!({"drivers": ["NVIDIA"], "cpu_seconds": 1.25})
            } else {
                json!({"drivers": ["NVIDIA", "AMD"], "cpu_seconds": 2.0})
            })
        }),
    );
    facts.keep("one").unwrap();
    step.store(1, Ordering::SeqCst);
    let got = facts.compare("one", NOW).unwrap();
    let by_path: BTreeMap<&str, &Difference> = got
        .differences
        .iter()
        .map(|d| (d.path.as_str(), d))
        .collect();
    assert_eq!(by_path["memory.drivers.1"].a, Value::Null);
    assert_eq!(by_path["memory.drivers.1"].b, json!("AMD"));
    assert_eq!(by_path["memory.drivers.1"].change, None);
    assert_eq!(by_path["memory.cpu_seconds"].change, Some(json!(0.75)));
    assert_eq!(got.same, 1);
}

#[test]
fn a_reader_is_called_with_the_lock_free() {
    // The reader registers a section itself: with the lock held it would deadlock.
    let facts: &'static Facts = Box::leak(Box::default());
    facts.register(
        "memory",
        Arc::new(move || {
            facts.register("late", Arc::new(|| Ok(json!(0))));
            Ok(json!({"private_bytes": 1}))
        }),
    );
    assert!(facts.read(None).unwrap().contains_key("memory"));
    assert!(facts.names().contains(&"late".to_owned()));
}

#[test]
fn compare_sets_names_a_changed_driver_version_and_counts_the_rest_as_same() {
    // 01 S238: two start environments, the graphics driver version changed. Fails on the old
    // code: `compare_sets` did not exist (it does not compile there).
    let set = |driver: &str| {
        let mut map = Map::new();
        map.insert(
            "environment".to_owned(),
            json!({
                "administrator": false,
                "graphics": [{"name": "NVIDIA", "driver_version": driver}],
            }),
        );
        map
    };
    let got = compare_sets(&set("32.0.1"), &set("32.0.2"));
    assert_eq!(got.differences.len(), 1);
    assert_eq!(
        got.differences[0].path,
        "environment.graphics.0.driver_version"
    );
    assert_eq!(got.differences[0].a, json!("32.0.1"));
    assert_eq!(got.differences[0].b, json!("32.0.2"));
    assert_eq!(got.same, 2);
}
