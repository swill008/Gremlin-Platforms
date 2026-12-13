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
    let port = AppProfileQmlPort::new(Arc::clone(&w.host), Arc::clone(&kit.config), kit.engine());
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
    let port = AppProfileQmlPort::new(Arc::clone(&w.host), Arc::clone(&kit.config), kit.engine());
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
    let port = AppProfileQmlPort::new(Arc::clone(&w.host), Arc::clone(&kit.config), kit.engine());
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
    let port = AppProfileQmlPort::new(Arc::clone(&w.host), Arc::clone(&kit.config), kit.engine());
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
fn the_mode_follow_calls_have_no_owner_yet_and_say_so_without_failing() {
    let kit = kit("port-modes", |_| {});
    let w = world("port-modes", 0);
    let port = AppProfileQmlPort::new(Arc::clone(&w.host), Arc::clone(&kit.config), kit.engine());
    port.rename_running_mode("Default", "Main");
    port.drop_running_mode("Main");
    port.follow_editor("Default", "Main");
    kit.finish();
}
