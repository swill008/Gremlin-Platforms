// SPDX-License-Identifier: GPL-3.0-only

use std::sync::Mutex;

use gremlin_core::clock::SystemClock;
use gremlin_core::trace_memory::QtCategory;

use super::*;

fn tracer() -> Tracer {
    Tracer::new(Arc::new(SystemClock), None)
}

fn applied() -> (Apply, Arc<Mutex<Vec<String>>>) {
    let seen: Arc<Mutex<Vec<String>>> = Arc::default();
    let sink = Arc::clone(&seen);
    (Arc::new(move |text| lock(&sink).push(text)), seen)
}

// Fails on the old code: there was no rules text; Qt got the program's rule only.
#[test]
fn the_program_rule_is_always_first_and_each_set_adds_its_rules() {
    assert_eq!(rules_text(false, false, &[]), PROGRAM_RULE);
    let memory = rules_text(true, false, &[]);
    let lines: Vec<&str> = memory.lines().collect();
    assert_eq!(lines[0], PROGRAM_RULE);
    assert_eq!(lines.len(), 1 + MEMORY_RULES.len());
    assert!(lines.contains(&"qt.qml.gc.statistics=true"));
    assert!(lines.contains(&"qt.scenegraph.text.glyphcache=true"));
    assert!(!lines.contains(&"qt.qml.propertybinding=true"));
    let speed = rules_text(false, true, &["x.y=true".to_owned()]);
    assert_eq!(
        speed,
        format!("{PROGRAM_RULE}\nqt.scenegraph.time.*=true\nqt.qml.propertybinding=true\nx.y=true")
    );
}

// Fails on the old code: no start switch named the glyph-cache rule.
#[test]
fn the_glyph_cache_switch_adds_one_rule_and_other_names_add_none() {
    let env = |n: &str, v: &str| (n.to_owned(), v.to_owned());
    assert_eq!(
        start_rules_from_env(&[env(GLYPH_CACHE_SWITCH, "1")]),
        ["qt.scenegraph.text.glyphcache*=true"]
    );
    assert!(start_rules_from_env(&[env(GLYPH_CACHE_SWITCH, "0")]).is_empty());
    assert!(start_rules_from_env(&[env("QSG_RENDER_LOOP", "basic")]).is_empty());
}

// The tracer is global-free here: the start rules are a process-wide static, so the tests that
// touch it run as one.
#[test]
fn ticks_turn_the_rules_on_and_unticking_restores_the_program_rule() {
    set_start_rules(Vec::new());
    let tracer = tracer();
    let (apply, seen) = applied();
    wire_with(&tracer, false, apply);
    assert!(lock(&seen).is_empty(), "nothing to apply at start");
    assert!(!tracer.qt_rules_outside());

    tracer.set_enabled(true);
    tracer.set_qt_category(QtCategory::Memory, true);
    assert_eq!(lock(&seen).last().unwrap(), &rules_text(true, false, &[]));
    tracer.set_qt_category(QtCategory::Speed, true);
    assert_eq!(lock(&seen).last().unwrap(), &rules_text(true, true, &[]));
    // An unrelated change (the same text) applies nothing.
    let count = lock(&seen).len();
    tracer.set_qt_category(QtCategory::Speed, true);
    assert_eq!(lock(&seen).len(), count);
    // Unticked: the program's rule only.
    tracer.set_qt_categories_all(false);
    assert_eq!(lock(&seen).last().unwrap(), PROGRAM_RULE);
    // Tracing off with a tick set: off means off.
    tracer.set_qt_category(QtCategory::Memory, true);
    tracer.set_enabled(false);
    assert_eq!(lock(&seen).last().unwrap(), PROGRAM_RULE);

    // Start rules apply at wiring and stay under every text.
    set_start_rules(vec!["qt.scenegraph.text.glyphcache*=true".to_owned()]);
    let tracer = self::tracer();
    let (apply, seen) = applied();
    wire_with(&tracer, false, apply);
    assert_eq!(
        *lock(&seen),
        [format!("{PROGRAM_RULE}\nqt.scenegraph.text.glyphcache*=true")]
    );
    set_start_rules(Vec::new());
}

// Fails on the old code: the tracer had no way to be told the rules came from outside.
#[test]
fn rules_set_outside_the_program_are_flagged_on_the_tracer() {
    let tracer = tracer();
    let (apply, _seen) = applied();
    wire_with(&tracer, true, apply);
    assert!(tracer.qt_rules_outside());
}
