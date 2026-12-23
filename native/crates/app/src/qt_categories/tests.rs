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
    // Cleared: the program's rule only.
    tracer.set_qt_categories_all(false);
    assert_eq!(lock(&seen).last().unwrap(), PROGRAM_RULE);
    // Tracing off with a category selected: off means off.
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
        [format!(
            "{PROGRAM_RULE}\nqt.scenegraph.text.glyphcache*=true"
        )]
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

// Fails on the old code: the memory set named `qt.qml.gc.allocator`, which Qt 6.11.2 does not
// have (its category is `qt.qml.gc.allocatorStats`), so the allocator lines never appeared.
#[test]
fn the_memory_set_names_qts_real_garbage_collector_categories() {
    assert!(MEMORY_RULES.contains(&"qt.qml.gc.allocatorStats=true"));
    assert!(!MEMORY_RULES.contains(&"qt.qml.gc.allocator=true"));
    assert!(MEMORY_RULES.contains(&"qt.qml.gc.statistics=true"));
}

/// The category a rule line names: no value, no level suffix, no trailing wildcard.
fn category_of(rule: &str) -> &str {
    let name = rule.split('=').next().unwrap_or(rule);
    let name = name.strip_suffix(".*").unwrap_or(name);
    for level in [".debug", ".info", ".warning", ".critical"] {
        if let Some(stem) = name.strip_suffix(level) {
            return stem;
        }
    }
    name
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && haystack.windows(needle.len()).any(|w| w == needle)
}

// Every name in the lists exists in Qt's own DLL strings (a name Qt does not have never logs).
// Skipped when the Qt folder is not on this PC.
#[test]
#[allow(clippy::print_stderr, reason = "a skipped test says why on stderr")]
fn every_rule_names_a_category_in_the_qt_dll_strings() {
    let bin = std::env::var_os("QMAKE")
        .and_then(|q| {
            std::path::PathBuf::from(q)
                .parent()
                .map(std::path::Path::to_path_buf)
        })
        .filter(|dir| dir.is_dir())
        .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Qt\6.11.2\msvc2022_64\bin"));
    let Ok(entries) = std::fs::read_dir(&bin) else {
        eprintln!("skipped: Qt bin folder not found at {}", bin.display());
        return;
    };
    let mut dlls: Vec<Vec<u8>> = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        // Every category lives in one of these five (reading all 74 DLLs is slow in a debug build).
        let holds_categories = ["qt6qml", "qt6qmlmeta", "qt6qmlmodels", "qt6quick", "qt6gui"]
            .iter()
            .any(|stem| name == format!("{stem}.dll"));
        if holds_categories {
            if let Ok(bytes) = std::fs::read(entry.path()) {
                dlls.push(bytes);
            }
        }
    }
    if dlls.is_empty() {
        eprintln!("skipped: no Qt6 DLLs in {}", bin.display());
        return;
    }
    let all = std::iter::once(&PROGRAM_RULE)
        .chain(MEMORY_RULES)
        .chain(SPEED_RULES);
    for rule in all {
        let category = category_of(rule);
        // A wildcard stem ("qt.scenegraph.time") must start a name; a full name must end
        // at the string's end.
        let wildcard = rule.split('=').next().is_some_and(|n| n.ends_with(".*"));
        let mut needle = category.as_bytes().to_vec();
        needle.push(if wildcard { b'.' } else { 0 });
        assert!(
            dlls.iter().any(|dll| contains(dll, &needle)),
            "{rule}: category {category} is not in any Qt6 DLL under {}",
            bin.display()
        );
    }
}
