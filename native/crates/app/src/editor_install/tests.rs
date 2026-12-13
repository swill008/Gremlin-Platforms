// SPDX-License-Identifier: GPL-3.0-only

//! `install_program` over the test-mode runtime (fake vJoy and joystick drivers, no window, no
//! hook, no network) and the profile tests' owner (no real files). The Qt objects are the real
//! `QtEditorObjects` (a QObject needs no application); the recorder hooks are the program's
//! (none offered).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use gremlin_core::event::InputType;
use gremlin_ui::action_editor_backend::rest_world::IdFields;

use super::*;
use crate::editor_worlds::condition_world::InputNamesPort;
use crate::editor_worlds::objects::EditorObjects;
use crate::editor_worlds::testkit::kit;
use crate::profile_host::tests::world;

struct Names;

impl InputNamesPort for Names {
    fn has_mapping(&self, _: &str) -> bool {
        false
    }
    fn input_name(&self, _: &str, _: InputType, _: i64) -> Option<String> {
        None
    }
}

#[test]
fn the_program_installs_the_editors_over_its_one_profile_and_its_owners() {
    let kit = kit("install-program", |_| {});
    let w = world("install-program", 0);
    let owners = Arc::new(ProgramOwners {
        logical: Arc::clone(&kit.owners.logical),
        osc: Arc::clone(&kit.owners.osc),
        keys: Arc::clone(&kit.owners.keys),
        key_layout: Arc::clone(&kit.owners.key_layout),
    });
    // Before the install a new action takes nothing from the owners.
    assert!(kit.runtime.creation().get().is_none());
    let port = install_program(EditorInstallParts {
        runtime: &kit.runtime,
        profile: Arc::clone(&w.host),
        config: Arc::clone(&kit.config),
        notices: Arc::clone(&kit.notices),
        clock: Arc::clone(&kit.clock),
        owners,
        names: Arc::new(Names),
        plugins_dir: kit.dir.join("action_plugins"),
    })
    .expect("the test-mode runtime has an engine and OSC's file owner");
    // The profile port is the one open profile.
    assert!(!gremlin_ui::profile_qml::ProfilePort::editing_locked(
        &*port
    ));
    // The editors' backend is there, and what a new action takes is read from the owners:
    // the first vJoy output (vJoy 1 of the behaviour suite) with its first axis.
    assert!(gremlin_ui::action_editor_host::backend().is_some());
    let creation = kit.runtime.creation().get().expect("the slot is filled");
    assert_eq!(creation.vjoy_first(), Some((1, Some(1))));
    assert!(INSTALLED.lock().unwrap().is_some());
    // The program's end.
    close();
    assert!(INSTALLED.lock().unwrap().is_none());
    close();
    kit.finish();
}

#[test]
fn the_editors_ask_for_the_input_item_notice_at_the_next_turn() {
    assert_eq!(
        later_notice("inputItemChanged", 4),
        Some(Notice::InputItemChanged(4))
    );
    assert_eq!(later_notice("inputItemChanged", i64::MAX), None);
    assert_eq!(later_notice("somethingElse", 1), None);
}

#[test]
fn no_hook_feed_is_offered_until_the_hook_host_lands() {
    let hooks = NoRecorderHooks;
    for kind in ["keyboard", "mouse", "virtual"] {
        assert_eq!(hooks.listen(kind, Arc::new(|_| {})), None);
    }
    hooks.mouse_hook(true);
    hooks.highlight(true, "macro");
}

// The Qt objects the editors make are real QObjects: an identifier written is the identifier
// read back. No application is made, so nothing is shown, copied or written.
#[test]
fn the_real_qt_objects_hold_an_identifier_the_editors_wrote() {
    let kit = kit("qt-objects", |_| {});
    let objects = QtEditorObjects::new(kit.engine().main_thread());
    let address = objects.identifier_new(0);
    assert_ne!(address, 0);
    let fields = IdFields {
        guid: Some("11111111-1111-4111-8111-111111111111".to_owned()),
        kind: Some(InputType::JoystickButton),
        id: serde_json::json!(3),
    };
    objects.identifier_set(address, &fields);
    let read = objects
        .identifier_get(address)
        .expect("the object is there");
    assert_eq!(read.kind, Some(InputType::JoystickButton));
    assert_eq!(read.id, serde_json::json!(3));
    assert_eq!(objects.identifier_get(0), None);
    kit.finish();
}
