// SPDX-License-Identifier: GPL-3.0-only

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use gremlin_core::config::{PropertyType, Value};
use gremlin_core::notices::{Delivery, NoticeHub, Origin, Topic};

use super::*;
use crate::backends::test_support::{hub, FakeConfig};

#[derive(Default)]
struct Levels {
    applied: Mutex<Vec<String>>,
    /// The saved level as it stood at each `apply` (gripe 44).
    saved_at_apply: Mutex<Vec<Option<Value>>>,
    config: Mutex<Option<Arc<FakeConfig>>>,
}

impl LogLevelApplier for Levels {
    fn apply(&self, level: &str) {
        self.applied.lock().unwrap().push(level.to_owned());
        let seen = self
            .config
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|c| c.get("global", "general", "log-level"));
        self.saved_at_apply.lock().unwrap().push(seen);
    }
}

struct Rig {
    backend: RustOptionBackend,
    config: Arc<FakeConfig>,
    levels: Arc<Levels>,
    refreshes: Arc<AtomicUsize>,
    notices: Arc<gremlin_core::notices::hub::Hub>,
    main: Arc<crate::backends::test_support::TestMain>,
}

fn rig(entries: &[((&str, &str, &str), PropertyType, Value)]) -> Rig {
    let config = FakeConfig::with(entries);
    let (notices, main) = hub();
    let levels = Arc::new(Levels::default());
    *levels.config.lock().unwrap() = Some(config.clone());
    let refreshes = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&refreshes);
    let backend = RustOptionBackend::new(
        config.clone(),
        notices.clone(),
        levels.clone(),
        Arc::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        }),
    );
    Rig {
        backend,
        config,
        levels,
        refreshes,
        notices,
        main,
    }
}

fn registered() -> Vec<(
    (&'static str, &'static str, &'static str),
    PropertyType,
    Value,
)> {
    vec![
        (SCALE_KEY, PropertyType::Int, Value::Int(100)),
        (WINDOWS_KEY, PropertyType::Bool, Value::Bool(false)),
        (SPEED_KEY, PropertyType::String, Value::Text("Slow".into())),
        (
            LEVEL_KEY,
            PropertyType::String,
            Value::Text("Warning".into()),
        ),
    ]
}

#[test]
fn ui_scale_reads_what_python_read() {
    let r = rig(&[]);
    assert_eq!(r.backend.ui_scale(), 100, "nothing saved");
    for (stored, shown) in [
        (Value::Int(50), 70),
        (Value::Int(250), 200),
        (Value::Int(130), 130),
        (Value::Text("150".into()), 150),
        (Value::Text(" 2e2 ".into()), 200),
        (Value::Text("121.5".into()), 122),
        (Value::Float(120.5), 120),
        (Value::Float(121.5), 122),
        (Value::Text("junk".into()), 100),
        (Value::Text("nan".into()), 100),
    ] {
        let r = rig(&[(SCALE_KEY, PropertyType::Int, stored.clone())]);
        assert_eq!(r.backend.ui_scale(), shown, "{stored:?}");
    }
}

#[test]
fn set_ui_scale_saves_only_a_change_and_always_tells_the_hub() {
    let r = rig(&registered());
    let seen = Arc::new(AtomicUsize::new(0));
    r.backend.subscribe();
    let counter = Arc::clone(&seen);
    r.notices.subscribe(
        Topic::UiScaleChanged,
        Delivery::Auto,
        Arc::new(move |_| {
            counter.fetch_add(1, Ordering::SeqCst);
        }),
    );
    r.backend.set_ui_scale(120);
    assert_eq!(
        r.config.get("ui", "general", "ui-scale"),
        Some(Value::Int(120))
    );
    assert_eq!(r.config.set_count(), 1);
    assert_eq!(seen.load(Ordering::SeqCst), 1);
    assert_eq!(
        r.refreshes.load(Ordering::SeqCst),
        1,
        "the models read again"
    );
    r.backend.set_ui_scale(120);
    assert_eq!(r.config.set_count(), 1, "same value: not written");
    assert_eq!(seen.load(Ordering::SeqCst), 2, "but the notice goes out");
    r.backend.set_ui_scale(900);
    assert_eq!(
        r.config.get("ui", "general", "ui-scale"),
        Some(Value::Int(200))
    );
}

#[test]
fn a_refused_write_sends_no_notice() {
    let r = rig(&[]);
    r.backend.subscribe();
    r.backend.set_ui_scale(150);
    r.main.run_pending();
    assert_eq!(r.refreshes.load(Ordering::SeqCst), 0);
}

#[test]
fn the_ui_scale_notice_makes_the_models_read_again_on_the_main_thread() {
    let r = rig(&registered());
    r.backend.subscribe();
    r.notices
        .send(Notice::Plain(Topic::UiScaleChanged), Origin::Rust);
    assert_eq!(r.refreshes.load(Ordering::SeqCst), 1);
}

#[test]
fn windows_scaling_follows_the_start_up_variable() {
    let r = rig(&[]);
    let on = RustOptionBackend::new(
        r.config.clone(),
        r.notices.clone(),
        r.levels.clone(),
        Arc::new(|| {}),
    )
    .with_env(Box::new(|_| None));
    assert!(on.windows_scaling_active());
    let off = RustOptionBackend::new(
        r.config.clone(),
        r.notices.clone(),
        r.levels.clone(),
        Arc::new(|| {}),
    )
    .with_env(Box::new(|name| {
        assert_eq!(name, "QT_ENABLE_HIGHDPI_SCALING");
        Some("0".into())
    }));
    assert!(!off.windows_scaling_active());
    let other = RustOptionBackend::new(r.config, r.notices, r.levels, Arc::new(|| {}))
        .with_env(Box::new(|_| Some("1".into())));
    assert!(other.windows_scaling_active());
}

#[test]
fn windows_scale_disabled_reads_python_truthy_texts() {
    for (stored, expected) in [
        (Value::Bool(true), true),
        (Value::Bool(false), false),
        (Value::Text(" Yes ".into()), true),
        (Value::Text("TRUE".into()), true),
        (Value::Text("1".into()), true),
        (Value::Text("on".into()), false),
        (Value::Int(1), true),
        (Value::Int(0), false),
    ] {
        let r = rig(&[(WINDOWS_KEY, PropertyType::Bool, stored.clone())]);
        assert_eq!(r.backend.windows_scale_disabled(), expected, "{stored:?}");
    }
    assert!(!rig(&[]).backend.windows_scale_disabled());
}

#[test]
fn set_windows_scale_disabled_writes_only_a_change() {
    let r = rig(&registered());
    r.backend.set_windows_scale_disabled(false);
    assert_eq!(r.config.set_count(), 0);
    r.backend.set_windows_scale_disabled(true);
    assert_eq!(
        r.config.get("ui", "general", "disable-windows-scaling"),
        Some(Value::Bool(true))
    );
    r.backend.set_windows_scale_disabled(true);
    assert_eq!(r.config.set_count(), 1);
    assert_eq!(
        r.refreshes.load(Ordering::SeqCst),
        0,
        "no notice of its own"
    );
}

#[test]
fn highlight_speed_is_normalised_and_written_only_when_different() {
    for (stored, shown) in [
        (Value::Text("fast".into()), "Fast"),
        (Value::Text(" MEDIUM ".into()), "Medium"),
        (Value::Text("Warp".into()), "Slow"),
        (Value::Text(String::new()), "Slow"),
        (Value::Int(3), "Slow"),
    ] {
        let r = rig(&[(SPEED_KEY, PropertyType::String, stored.clone())]);
        assert_eq!(r.backend.highlight_speed(), shown, "{stored:?}");
    }
    assert_eq!(rig(&[]).backend.highlight_speed(), "Slow");
    let r = rig(&registered());
    r.backend.set_highlight_speed("Slow");
    assert_eq!(r.config.set_count(), 0);
    r.backend.set_highlight_speed("Fast");
    assert_eq!(
        r.config.get("ui", "general", "input-highlight-speed"),
        Some(Value::Text("Fast".into()))
    );
    assert_eq!(r.config.set_count(), 1);
}

#[test]
fn log_level_reads_the_names_python_normalised() {
    for (stored, shown) in [
        ("debug", "ALL"),
        ("all", "ALL"),
        ("warn", "Warning"),
        ("ERROR", "Error"),
        ("off", "Off"),
        ("loud", "Warning"),
        ("", "Warning"),
    ] {
        let r = rig(&[(LEVEL_KEY, PropertyType::String, Value::Text(stored.into()))]);
        assert_eq!(r.backend.log_level(), shown, "{stored:?}");
    }
    assert_eq!(rig(&[]).backend.log_level(), "Warning");
}

#[test]
fn set_log_level_saves_then_applies_then_tells_the_models() {
    let r = rig(&registered());
    r.backend.set_log_level("debug");
    assert_eq!(*r.levels.applied.lock().unwrap(), ["ALL"]);
    assert_eq!(
        r.config.get("global", "general", "log-level"),
        Some(Value::Text("ALL".into()))
    );
    assert_eq!(r.refreshes.load(Ordering::SeqCst), 1);
    r.backend.set_log_level("ALL");
    assert_eq!(
        *r.levels.applied.lock().unwrap(),
        ["ALL", "ALL"],
        "applied again"
    );
    assert_eq!(r.config.set_count(), 1, "saved only a change");
    assert_eq!(r.refreshes.load(Ordering::SeqCst), 2);
}

/// 44: the red debug frame reads the saved level when it is told; the level must be saved
/// by then. Old code applied (and told the frame) first, so the frame lagged one change.
#[test]
fn set_log_level_is_saved_before_the_loggers_and_the_frame_are_told() {
    let r = rig(&registered());
    r.backend.set_log_level("ALL");
    assert_eq!(
        *r.levels.saved_at_apply.lock().unwrap(),
        [Some(Value::Text("ALL".into()))]
    );
}

#[test]
fn set_log_level_with_nothing_saved_is_refused_after_applying() {
    let r = rig(&[]);
    r.backend.set_log_level("Error");
    assert_eq!(*r.levels.applied.lock().unwrap(), ["Error"]);
    assert_eq!(r.config.set_count(), 0);
    assert_eq!(r.refreshes.load(Ordering::SeqCst), 0, "the raise ended it");
}

#[test]
fn history_restore_puts_the_values_back_as_options_does() {
    let r = rig(&registered());
    assert!(!r.backend.put_back_ui_scale("wide"));
    assert_eq!(r.config.set_count(), 0);
    assert!(r.backend.put_back_ui_scale(" 140 "));
    assert_eq!(
        r.config.get("ui", "general", "ui-scale"),
        Some(Value::Int(140))
    );
    assert!(r.backend.put_back_log_level("Info"));
    assert_eq!(
        r.config.get("global", "general", "log-level"),
        Some(Value::Text("Info".into()))
    );
}

#[test]
fn a_scale_set_on_a_worker_thread_refreshes_the_models_on_the_main_thread() {
    use std::time::Duration;

    let r = rig(&registered());
    r.backend.subscribe();
    let backend = Arc::new(r.backend);
    let worker = Arc::clone(&backend);
    let handle = gremlin_core::threads::start(
        "options-test-worker",
        move || worker.set_ui_scale(150),
        None,
    )
    .expect("thread starts");
    assert!(handle.wait(Duration::from_secs(30)), "the worker ended");
    // The notice was sent from the worker: the refresh waits for the main thread.
    assert_eq!(r.refreshes.load(Ordering::SeqCst), 0);
    assert_eq!(
        r.config.get("ui", "general", "ui-scale"),
        Some(Value::Int(150))
    );
    r.main.run_pending();
    assert_eq!(r.refreshes.load(Ordering::SeqCst), 1);
}

/// `str(value)` of a hat setting is the old program's enum text, the member's name
/// (`str(HatDirection.NorthEast)` is "HatDirection.NorthEast"), not the stored name.
#[test]
fn a_hat_value_reads_as_pythons_enum_text() {
    use gremlin_core::config::HatDirection;
    assert_eq!(
        text_of(&Value::Hat(HatDirection::North)),
        "HatDirection.North"
    );
    assert_eq!(
        text_of(&Value::Hat(HatDirection::NorthEast)),
        "HatDirection.NorthEast"
    );
    assert_eq!(
        text_of(&Value::Hat(HatDirection::Center)),
        "HatDirection.Center"
    );
}
