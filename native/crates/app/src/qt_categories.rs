// SPDX-License-Identifier: GPL-3.0-only

//! The Trace tab's Qt categories row (01 S219): Qt's own memory and speed lines, written to
//! qt.log. A ticked set turns on Qt's logging categories with `QLoggingCategory::setFilterRules`
//! (`gremlin_ui_shim::app_ffi::app_shim::qt_logging_rules`, window thread); unticked, the rules go
//! back to the program's own. The program's own rule is always the first line. A
//! `QT_LOGGING_RULES` set outside the program applies after these rules and wins; the tracer is
//! told so, and the row's tip says it.
//!
//! The category names are the ones listed in `claude/plans/2026-12-22-qml-tooling/QT-KNOBS.md`
//! (Qt's documentation and the shipped Qt DLLs' strings); none was dropped.

use std::sync::{Arc, Mutex};

use gremlin_core::sync::lock;
use gremlin_core::trace::Tracer;
use gremlin_core::trace_memory::QtCategory;

/// The program's own Qt rule (set at start by `app_setup`; the bindings it removes are logged).
pub(crate) const PROGRAM_RULE: &str = "qt.qml.binding.removal.info=true";

/// The Memory set: heap size at each collection, leaked scene-graph nodes and textures, the
/// graphics allocator, the disk cache, list-view and delegate recycling, the glyph cache.
const MEMORY_RULES: &[&str] = &[
    "qt.qml.gc.statistics=true",
    "qt.qml.gc.allocator=true",
    "qt.scenegraph.leaks=true",
    "qt.rhi.vma=true",
    "qt.qml.diskcache=true",
    "qt.quick.itemview.lifecycle=true",
    "qt.qml.delegatemodel.recycling=true",
    "qt.scenegraph.text.glyphcache=true",
];

/// The Speed set: the scene graph's stage timings and the binding evaluation.
const SPEED_RULES: &[&str] = &["qt.scenegraph.time.*=true", "qt.qml.propertybinding=true"];

/// The program's own switch that adds the glyph-cache rule at start (`--qt-env`).
pub(crate) const GLYPH_CACHE_SWITCH: &str = "GREMLIN_QT_GLYPH_CACHE_LOG";
const GLYPH_CACHE_RULE: &str = "qt.scenegraph.text.glyphcache*=true";

/// The outside variable Qt reads its own rules from.
const OUTSIDE_VARIABLE: &str = "QT_LOGGING_RULES";

/// The rules text for Qt: the program's rule first, then each ticked set, then the rules asked
/// for at start; one rule per line.
pub(crate) fn rules_text(memory: bool, speed: bool, start_rules: &[String]) -> String {
    let mut lines: Vec<&str> = vec![PROGRAM_RULE];
    if memory {
        lines.extend(MEMORY_RULES);
    }
    if speed {
        lines.extend(SPEED_RULES);
    }
    lines.extend(start_rules.iter().map(String::as_str));
    lines.join("\n")
}

/// The rules the start switches ask for: `GREMLIN_QT_GLYPH_CACHE_LOG=1` adds the glyph-cache
/// rule. Other `--qt-env` names are environment variables for Qt (the shell sets them), not
/// rules.
pub(crate) fn start_rules_from_env(qt_env: &[(String, String)]) -> Vec<String> {
    qt_env
        .iter()
        .filter(|(name, value)| name == GLYPH_CACHE_SWITCH && value == "1")
        .map(|_| GLYPH_CACHE_RULE.to_owned())
        .collect()
}

static START_RULES: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The rules asked for at start (before the application is made); [`wire`] applies them with
/// the program's rule once the application exists.
pub(crate) fn set_start_rules(rules: Vec<String>) {
    *lock(&START_RULES) = rules;
}

/// What the rules are applied through: Qt's, a fake in tests.
type Apply = Arc<dyn Fn(String) + Send + Sync>;

/// Qt's `setFilterRules` on the window thread (the call is posted when made from another).
#[cfg(feature = "qt")]
fn qt_apply() -> Apply {
    use gremlin_core::notices::MainThread;
    Arc::new(|text: String| {
        let main = gremlin_ui::main_thread_qt::QtMainThread;
        if main.is_main() {
            gremlin_ui_shim::app_ffi::app_shim::qt_logging_rules(&text);
        } else {
            main.post(Box::new(move || {
                gremlin_ui_shim::app_ffi::app_shim::qt_logging_rules(&text);
            }));
        }
    })
}

#[cfg(not(feature = "qt"))]
fn qt_apply() -> Apply {
    Arc::new(|_text: String| {})
}

/// Tells the tracer whether `QT_LOGGING_RULES` is set outside the program, applies the rules
/// asked for at start, and follows the tracer's ticks. Once, after the application exists.
pub(crate) fn wire(tracer: &Tracer) {
    let outside = std::env::var_os(OUTSIDE_VARIABLE).is_some_and(|value| !value.is_empty());
    wire_with(tracer, outside, qt_apply());
}

fn wire_with(tracer: &Tracer, outside: bool, apply: Apply) {
    tracer.set_qt_rules_outside(outside);
    // `app_setup` set the program's rule only.
    let applied = Arc::new(Mutex::new(PROGRAM_RULE.to_owned()));
    let follow: Arc<dyn Fn() + Send + Sync> = {
        let tracer = tracer.clone();
        Arc::new(move || {
            let start = lock(&START_RULES).clone();
            let text = rules_text(
                tracer.qt_category_on(QtCategory::Memory),
                tracer.qt_category_on(QtCategory::Speed),
                &start,
            );
            let changed = {
                let mut last = lock(&applied);
                let changed = *last != text;
                if changed {
                    last.clone_from(&text);
                }
                changed
            };
            if changed {
                apply(text);
            }
        })
    };
    let hook = Arc::clone(&follow);
    tracer.on_change(move || hook());
    // The rules asked for at start (nothing when there are none) apply now; the ticks follow
    // through the hook.
    follow();
}

#[cfg(test)]
mod tests;
