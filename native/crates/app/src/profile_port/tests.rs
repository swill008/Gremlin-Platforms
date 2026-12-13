// SPDX-License-Identifier: GPL-3.0-only

//! The profile port over the test-mode runtime's engine (fake vJoy driver, behaviour suite's
//! vJoy 1 module) and the profile tests' owner (no real files).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::sync::Mutex;

use gremlin_core::notices::{Delivery, Notice, NoticeHub, Topic};
use gremlin_core::profile_model::InputKey;
use gremlin_ui::profile_qml::{with_open, ProfilePort};

use super::*;
use crate::editor_worlds::testkit::kit;
use crate::profile_host::tests::world;

fn key() -> InputKey {
    InputKey::new(
        "11111111-1111-4111-8111-111111111111",
        gremlin_core::event::InputType::JoystickButton,
        3,
        "Default",
    )
}

#[test]
fn the_port_reads_and_edits_the_one_open_profile() {
    let kit = kit("port-profile", |_| {});
    let w = world("port-profile", 0);
    let port = AppProfileQmlPort::new(
        Arc::clone(&w.host),
        Arc::clone(&kit.config),
        kit.engine(),
        crate::mode_manager::tests::manager("port"),
    );
    let made = with_open(&port, |model| {
        model.get_or_create_input(&key());
        model.input(&key()).is_some()
    });
    assert_eq!(made, Some(true));
    // The owner's own view is the same profile.
    assert!(w.host.with_open(|m| m.input(&key()).is_some()));
    kit.finish();
}

#[test]
fn the_lock_the_delay_and_the_run_are_the_programs() {
    let kit = kit("port-facts", |_| {});
    let w = world("port-facts", 0);
    let port = AppProfileQmlPort::new(
        Arc::clone(&w.host),
        Arc::clone(&kit.config),
        kit.engine(),
        crate::mode_manager::tests::manager("port"),
    );
    assert!(!port.editing_locked());
    assert!(!port.run_active());
    // The setting's default (Options > Action > Macro > Default delay).
    assert!((port.options_macro_delay() - 0.05).abs() < 1e-9);
    kit.config
        .set(
            "action",
            "macro",
            "default-delay",
            gremlin_core::config::Value::Float(0.25),
        )
        .unwrap();
    assert!((port.options_macro_delay() - 0.25).abs() < 1e-9);
    kit.finish();
}

#[test]
fn the_vjoy_axes_are_the_drivers_for_each_output_vjoy() {
    let kit = kit("port-axes", |_| {});
    let w = world("port-axes", 0);
    let port = AppProfileQmlPort::new(
        Arc::clone(&w.host),
        Arc::clone(&kit.config),
        kit.engine(),
        crate::mode_manager::tests::manager("port"),
    );
    let axes = port.vjoy_axes();
    assert_eq!(axes.len(), kit.engine().output_vjoy_ids().len());
    let (id, ids) = axes.first().expect("the fake driver lists vJoy 1");
    assert_eq!(*id, 1);
    assert_eq!(*ids, (1..=8).collect::<Vec<i64>>());
    kit.finish();
}

#[test]
fn notices_reach_the_owners_hub() {
    let kit = kit("port-notice", |_| {});
    let w = world("port-notice", 0);
    let port = AppProfileQmlPort::new(
        Arc::clone(&w.host),
        Arc::clone(&kit.config),
        kit.engine(),
        crate::mode_manager::tests::manager("port"),
    );
    let heard: Arc<Mutex<Vec<Topic>>> = Arc::default();
    let sink = Arc::clone(&heard);
    w.hub.subscribe(
        Topic::ActionsChanged,
        Delivery::Direct,
        Arc::new(move |notice| sink.lock().unwrap().push(notice.topic())),
    );
    port.send(Notice::Plain(Topic::ActionsChanged));
    assert_eq!(*heard.lock().unwrap(), [Topic::ActionsChanged]);
    kit.finish();
}

#[test]
fn a_rename_and_a_delete_reach_the_stored_last_mode_and_the_window_follow() {
    let kit = kit("port-modes", |_| {});
    let w = world("port-modes", 0);
    let modes = crate::mode_manager::tests::manager("port-modes");
    let path = w.dir.0.join("p.xml");
    w.host.set_profile_path(Some(path.clone()));
    let key = path.display().to_string();
    modes.note_mode(&key, "Default");
    modes.flush();
    let port = AppProfileQmlPort::new(
        Arc::clone(&w.host),
        Arc::clone(&kit.config),
        kit.engine(),
        Arc::clone(&modes),
    );
    let followed = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&followed);
    modes.set_follow(Arc::new(move |old, new| {
        sink.lock().unwrap().push(format!("{old}>{new}"));
    }));
    port.rename_running_mode("Default", "Main");
    assert_eq!(modes.last_mode_of(&key).as_deref(), Some("Main"));
    port.follow_editor("Default", "Main");
    port.drop_running_mode("Main");
    assert_eq!(modes.last_mode_of(&key), None);
    assert_eq!(*followed.lock().unwrap(), ["Default>Main"]);
    kit.finish();
}
