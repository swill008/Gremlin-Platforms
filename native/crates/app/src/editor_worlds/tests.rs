// SPDX-License-Identifier: GPL-3.0-only

//! `install_editors` over the test-mode runtime: every family's calls registered, the backend
//! installed, Macro's recorder bound to its tag and the Condition's notices following the
//! device names. The profile host is the profile tests' (no real files); the Qt objects,
//! hooks and OSC recorders are fakes.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::sync::Mutex;

use gremlin_core::event::InputType;
use gremlin_core::notices::{Handler, Notice, Origin};
use gremlin_core::owners::OscFilesOwner;
use gremlin_core::profile_model::VjoyInput;
use gremlin_core::wiring::KeyService;
use gremlin_ui::action_editor_host::backend as installed_backend;
use gremlin_ui::profile_qml::bindings::BindingAt;

use super::claims::{AppOutputClaims, EngineClaims};
use super::feed::{EventFeed, EventSink};
use super::macro_world::{OscRecording, OscSink, RecorderHooks};
use super::testkit::{kit, FakePort};
use super::*;
use crate::editor_world::{EditorSources, EditorUi};

struct NoUi;

impl EditorUi for NoUi {
    fn later(&self, _: &str, _: i64) {}
    fn binding_redrawn(&self, _: &BindingAt) {}
    fn editor_objects(&self, _: &BindingAt, _: &[usize]) -> Vec<u64> {
        Vec::new()
    }
}

struct NoHooks;

impl RecorderHooks for NoHooks {
    fn listen(&self, _: &str, _: EventSink) -> Option<u64> {
        None
    }
    fn stop(&self, _: &str, _: u64) {}
    fn mouse_hook(&self, _: bool) {}
    fn highlight(&self, _: bool, _: &str) {}
}

struct NoOsc;

impl OscRecording for NoOsc {
    fn add(&self, _: OscSink) -> u64 {
        1
    }
    fn remove(&self, _: u64) {}
}

struct Names;

impl InputNamesPort for Names {
    fn has_mapping(&self, _: &str) -> bool {
        false
    }
    fn input_name(&self, _: &str, _: InputType, _: i64) -> Option<String> {
        None
    }
}

/// A hub that remembers who subscribed and sends to them on `send`.
#[derive(Default)]
struct Hub {
    subscribers: Mutex<Vec<(u64, Topic, Handler)>>,
    removed: Mutex<Vec<u64>>,
}

impl NoticeHub for Hub {
    fn subscribe(&self, topic: Topic, _: Delivery, handler: Handler) -> SubscriptionId {
        let mut subscribers = self.subscribers.lock().unwrap();
        let id = subscribers.len() as u64 + 1;
        subscribers.push((id, topic, handler));
        SubscriptionId(id)
    }

    fn unsubscribe(&self, id: SubscriptionId) {
        self.removed.lock().unwrap().push(id.0);
        self.subscribers
            .lock()
            .unwrap()
            .retain(|(i, _, _)| *i != id.0);
    }

    fn send(&self, notice: Notice, _: Origin) {
        let handlers: Vec<Handler> = self
            .subscribers
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, topic, _)| matches!(&notice, Notice::Plain(t) if t == topic))
            .map(|(_, _, h)| Arc::clone(h))
            .collect();
        for handler in handlers {
            handler(&notice);
        }
    }
}

#[test]
fn the_installed_editors_have_their_recorder_bound_and_their_notices_wired() {
    let kit = kit("install", |_| {});
    let engine = kit.engine();
    let host_world = crate::profile_host::tests::world("worlds-install", 0);
    let osc_files = Arc::clone(kit.runtime.osc_files().unwrap());
    let src = Arc::new(EditorSources {
        host: Arc::clone(&host_world.host),
        config: Arc::clone(&kit.config) as _,
        osc_files: osc_files as Arc<dyn OscFilesOwner>,
        facts: engine.program_facts(),
        keys: Arc::new(KeyService::new(Arc::clone(&kit.owners.key_layout))),
        logical: Arc::clone(&kit.owners.logical),
        ui: Arc::new(NoUi),
        claims: Arc::new(AppOutputClaims::new(Arc::new(EngineClaims::new(engine)))),
        speech: Arc::new(|| false),
        plugins_dir: kit.dir.join("action_plugins"),
    });
    let feed = EventFeed::new();
    feed.follow(engine);
    let hub = Arc::new(Hub::default());
    let notices: Arc<dyn NoticeHub> = Arc::clone(&hub) as _;
    let installed = install_editors(
        src,
        WorldInputs {
            profile: FakePort::new(),
            osc: Arc::clone(&kit.owners.osc),
            names: Arc::new(Names),
            shown_name: Arc::new(|g| g.to_owned()),
            vjoy_module_name: Arc::new(|_| String::new()),
            keys: Arc::clone(&kit.owners.keys),
            layout: Arc::clone(&kit.owners.key_layout),
            clock: Arc::clone(&kit.clock),
            objects: Arc::clone(&kit.objects) as _,
            feed,
            osc_recording: Arc::new(NoOsc),
            hooks: Arc::new(NoHooks),
        },
        &notices,
    );
    // The backend is installed for the editor models.
    assert!(installed_backend().is_some());
    // The Condition's notice follows the device names: sent, it reaches the editors (none is
    // open, so nothing to follow) and a different topic does not.
    let subscribed = hub.subscribers.lock().unwrap().len();
    assert_eq!(
        subscribed, 3,
        "device names, the Logical Device's controls, can't send"
    );
    hub.send(Notice::Plain(Topic::DeviceNamesChanged), Origin::Rust);
    installed.notices.device_names_changed();
    installed.notices.condition_changed(99, 1, "comparator");
    assert!(kit.objects.invoked().is_empty(), "no editor is open");
    // Map to Logical Device's control pickers follow the controls and what can't be sent.
    assert_eq!(kit.objects.picker_refreshes(), 0);
    hub.send(Notice::Plain(Topic::LogicalDeviceModified), Origin::Rust);
    assert_eq!(kit.objects.picker_refreshes(), 1);
    hub.send(Notice::Plain(Topic::CantSendChanged), Origin::Rust);
    assert_eq!(kit.objects.picker_refreshes(), 2);
    // The program's end: the notices stop.
    installed.close();
    assert_eq!(*hub.removed.lock().unwrap(), [1, 2, 3]);
    assert!(hub.subscribers.lock().unwrap().is_empty());
    // Python's rule is kept on the same world: nothing claimed outside the output module.
    let claims = AppOutputClaims::new(Arc::new(EngineClaims::new(engine)));
    let used: Vec<VjoyInput> = Vec::new();
    assert!(crate::editor_world::OutputClaims::first_claimed_output(
        &claims,
        &[InputType::JoystickButton],
        &used
    )
    .is_some());
    kit.finish();
}

// The keyboard layout of Map to Keyboard is the program's one layout.
#[test]
fn the_keyboard_editor_reads_the_programs_one_layout() {
    let kit = kit("layout", |_| {});
    let layout = ProgramKeyLayout(Arc::clone(&kit.owners.key_layout));
    // The test-mode layout has no key beyond the built-in table.
    assert_eq!(layout.scan_to_virtual(0x1E), 0xFF);
    assert_eq!(layout.vk_key_scan('a'), -1);
    assert_eq!(
        layout.virtual_to_scan(0x41),
        kit.owners.key_layout.virtual_to_scan(0x41)
    );
    assert_eq!(layout.to_unicode(0x41), None);
    kit.finish();
}
