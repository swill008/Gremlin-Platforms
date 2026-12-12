// SPDX-License-Identifier: GPL-3.0-only

//! The Xbox Setup backend against fakes: the rules of `output.set_xbox_pad_count`,
//! `xbox_pad_count` and `xbox_bindings_on_pads` (`gremlin/modules/output.py`;
//! `test/unit/test_xbox_pads.py`, `test_xbox_setup.py`), and the hub subscription.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use gremlin_core::notices::{Handler, Notice, Topic};
use gremlin_core::references::IdKey;
use gremlin_core::references::Target;
use gremlin_core::sync::lock;

use super::*;
use crate::backends::test_support::{hub, Events, FakeHistory};

/// The output modules: a list of (name, guid), changed by make and delete.
struct FakeModules {
    list: Mutex<Vec<(String, String)>>,
    events: Events,
    fail_make: Option<String>,
    fail_delete: Option<String>,
}

impl FakeModules {
    fn new(names: &[&str], events: &Events) -> Arc<Self> {
        Arc::new(Self {
            list: Mutex::new(
                names
                    .iter()
                    .map(|n| ((*n).to_owned(), format!("guid of {n}")))
                    .collect(),
            ),
            events: events.clone(),
            fail_make: None,
            fail_delete: None,
        })
    }

    fn names(&self) -> Vec<String> {
        lock(&self.list).iter().map(|m| m.0.clone()).collect()
    }
}

impl XboxModules for FakeModules {
    fn xbox_outputs(&self) -> Vec<(String, String)> {
        lock(&self.list).clone()
    }

    fn refresh(&self) {
        self.events.push("refresh");
    }

    fn make_module(&self, name: &str, who: &str) -> Result<(), String> {
        if let Some(why) = &self.fail_make {
            return Err(why.clone());
        }
        self.events.push(format!("make {name} as {who}"));
        lock(&self.list).push((name.to_owned(), String::new()));
        Ok(())
    }

    fn delete_module(&self, name: &str, bound_guid: &str, who: &str) -> Option<String> {
        self.events
            .push(format!("delete {name} [{bound_guid}] as {who}"));
        if let Some(why) = &self.fail_delete {
            return Some(why.clone());
        }
        lock(&self.list).retain(|m| m.0 != name);
        None
    }
}

struct FakeUsages(Vec<Ref>);

impl PadUsages for FakeUsages {
    fn usages(&self) -> Vec<Ref> {
        self.0.clone()
    }

    fn device_name(&self, usage: &Usage) -> String {
        usage.device_name.clone()
    }
}

fn usage(role: &'static str, label: &str, mode: &str) -> Usage {
    Usage {
        device_guid: "{G}".into(),
        device_name: "VKBsim Gladiator EVO R".into(),
        mode: mode.into(),
        input_type: 3,
        input_id: IdKey::Num(1),
        input_label: label.into(),
        binding_index: 0,
        role,
        text: String::new(),
        path: Vec::new(),
        not_found: false,
        why: String::new(),
        action_tag: String::new(),
        own: true,
        texts: Vec::new(),
    }
}

fn xbox_ref(pad: i64, control: &str, role: &'static str) -> Ref {
    Ref {
        target: Target::Xbox(pad, control.into()),
        usage: usage(role, "Button 1", "Default"),
    }
}

struct Made {
    backend: RustPadBackend,
    modules: Arc<FakeModules>,
    events: Events,
    hub: Arc<gremlin_core::notices::hub::Hub>,
}

fn made_with(modules: Arc<FakeModules>, events: Events, usages: Vec<Ref>) -> Made {
    let (hub, _main) = hub();
    let backend = RustPadBackend::new(
        modules.clone(),
        Arc::new(FakeUsages(usages)),
        Arc::new(FakeHistory {
            events: events.clone(),
        }),
        hub.clone(),
    );
    Made {
        backend,
        modules,
        events,
        hub,
    }
}

fn made(names: &[&str]) -> Made {
    let events = Events::default();
    made_with(FakeModules::new(names, &events), events, Vec::new())
}

/// Counts the `xboxPadsChanged` notices the hub sends, logging each in the event list.
fn listen(m: &Made) {
    let events = m.events.clone();
    let handler: Handler = Arc::new(move |notice: &Notice| {
        assert_eq!(notice, &Notice::Plain(Topic::XboxPadsChanged));
        events.push("xboxPadsChanged");
    });
    m.hub
        .subscribe(Topic::XboxPadsChanged, Delivery::Auto, handler);
}

#[test]
fn the_count_is_the_highest_pad_with_a_module_and_one_when_none() {
    assert_eq!(made(&[]).backend.pad_count(), 1);
    assert_eq!(made(&["Xbox 360 Controller"]).backend.pad_count(), 1);
    // A gap does not lower it: pad 3's module makes the count 3.
    assert_eq!(
        made(&["Xbox 360 Controller", "Xbox 360 3"])
            .backend
            .pad_count(),
        3
    );
    // A name that is not Gremlin's Xbox module does not count.
    assert_eq!(made(&["Xbox 360 4 extra"]).backend.pad_count(), 1);
}

#[test]
fn pad_names_match_output_xbox_pad_name() {
    assert_eq!(pad_name(1), "Xbox 360 Controller");
    assert_eq!(pad_name(2), "Xbox 360 2");
    assert_eq!(pad_name(4), "Xbox 360 4");
    // xbox_pad_of reads each name back.
    for pad in 1..=4 {
        assert_eq!(xbox_pad_of(&pad_name(pad)), pad as u32);
    }
}

#[test]
fn turning_pads_on_makes_the_missing_modules_in_one_history_step() {
    let m = made(&["Xbox 360 Controller"]);
    listen(&m);
    m.backend.set_pad_count(3);
    assert_eq!(
        m.events.all(),
        [
            "refresh",
            "begin Xbox pads: 3 (modules)",
            "make Xbox 360 2 as Xbox Setup",
            "make Xbox 360 3 as Xbox Setup",
            "end token",
            "refresh",
            "xboxPadsChanged",
        ]
    );
    assert_eq!(m.backend.pad_count(), 3);
}

#[test]
fn a_pad_that_has_a_module_is_not_made_again() {
    let m = made(&["Xbox 360 Controller", "Xbox 360 3"]);
    m.backend.set_pad_count(3);
    // Only pad 2 was missing.
    let made: Vec<String> = m
        .events
        .all()
        .into_iter()
        .filter(|e| e.starts_with("make"))
        .collect();
    assert_eq!(made, ["make Xbox 360 2 as Xbox Setup"]);
}

#[test]
fn turning_pads_off_deletes_the_modules_above_with_their_guid() {
    let m = made(&[
        "Xbox 360 Controller",
        "Xbox 360 2",
        "Xbox 360 3",
        "Xbox 360 4",
    ]);
    listen(&m);
    m.backend.set_pad_count(2);
    assert_eq!(
        m.events.all(),
        [
            "refresh",
            "begin Xbox pads: 2 (modules)",
            "delete Xbox 360 3 [guid of Xbox 360 3] as Xbox Setup",
            "delete Xbox 360 4 [guid of Xbox 360 4] as Xbox Setup",
            "end token",
            "refresh",
            "xboxPadsChanged",
        ]
    );
    assert_eq!(m.modules.names(), ["Xbox 360 Controller", "Xbox 360 2"]);
}

#[test]
fn the_count_is_clamped_to_one_to_four() {
    let m = made(&["Xbox 360 Controller"]);
    m.backend.set_pad_count(9);
    assert_eq!(m.backend.pad_count(), 4);
    m.backend.set_pad_count(-3);
    assert_eq!(m.backend.pad_count(), 1);
    assert_eq!(m.modules.names(), ["Xbox 360 Controller"]);
}

#[test]
fn a_delete_that_fails_is_logged_and_the_rest_goes_on() {
    let events = Events::default();
    let modules = Arc::new(FakeModules {
        list: Mutex::new(vec![
            ("Xbox 360 Controller".into(), String::new()),
            ("Xbox 360 2".into(), String::new()),
        ]),
        events: events.clone(),
        fail_make: None,
        fail_delete: Some("in use".into()),
    });
    let m = made_with(modules, events, Vec::new());
    listen(&m);
    m.backend.set_pad_count(1);
    // The failure is a warning only: the step still ends, refreshes and tells the screens.
    let all = m.events.all();
    assert_eq!(
        &all[all.len() - 3..],
        ["end token", "refresh", "xboxPadsChanged"]
    );
}

#[test]
fn a_make_that_fails_ends_the_step_and_tells_no_one() {
    let events = Events::default();
    let modules = Arc::new(FakeModules {
        list: Mutex::new(vec![("Xbox 360 Controller".into(), String::new())]),
        events: events.clone(),
        fail_make: Some("disk full".into()),
        fail_delete: None,
    });
    let m = made_with(modules, events, Vec::new());
    listen(&m);
    m.backend.set_pad_count(3);
    // Python's exception left `finally: end_group` and skipped `refresh()` and the notice.
    assert_eq!(
        m.events.all(),
        ["refresh", "begin Xbox pads: 3 (modules)", "end token"]
    );
}

#[test]
fn the_question_lists_bindings_to_the_pads_that_would_go_off() {
    let events = Events::default();
    let usages = vec![
        xbox_ref(3, "a", "sends-output"),
        // Another role, another pad, another kind of target: not listed.
        xbox_ref(3, "b", "reads-input"),
        xbox_ref(1, "a", "sends-output"),
        Ref {
            target: Target::Vjoy(3, 3, 1),
            usage: usage("sends-output", "Button 2", "Default"),
        },
        // A control the program does not know shows as the stored text.
        xbox_ref(4, "no_such_control", "sends-output"),
    ];
    let m = made_with(
        FakeModules::new(&["Xbox 360 Controller", "Xbox 360 2"], &events),
        events,
        usages,
    );
    assert_eq!(
        m.backend.bindings_on_pads(&[2, 3, 4]),
        [
            // Pad 3 has no module yet: it shows its name to be.
            "VKBsim Gladiator EVO R · Button 1 → Xbox 360 3 · A (Default)",
            "VKBsim Gladiator EVO R · Button 1 → Xbox 360 4 · no_such_control (Default)",
        ]
    );
    assert!(m.backend.bindings_on_pads(&[]).is_empty());
}

#[test]
fn the_pad_label_is_the_modules_own_name() {
    let events = Events::default();
    let m = made_with(
        FakeModules::new(&["Xbox 360 Controller", "Xbox 360 2"], &events),
        events,
        vec![xbox_ref(2, "left_trigger", "sends-output")],
    );
    assert_eq!(
        m.backend.bindings_on_pads(&[2]),
        ["VKBsim Gladiator EVO R · Button 1 → Xbox 360 2 · Left Trigger (Default)"]
    );
}

struct CountSink(AtomicUsize);

impl PadSink for CountSink {
    fn pads_changed(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn the_model_hears_each_pads_notice_once_and_not_after_unsubscribing() {
    let m = made(&["Xbox 360 Controller"]);
    let sink = Arc::new(CountSink(AtomicUsize::new(0)));
    let id = follow(m.hub.as_ref(), sink.clone());
    m.backend.set_pad_count(2);
    assert_eq!(sink.0.load(Ordering::SeqCst), 1);
    // Python's own notice (the hybrid's other writer) reaches the model too.
    m.hub
        .send(Notice::Plain(Topic::XboxPadsChanged), Origin::Python);
    assert_eq!(sink.0.load(Ordering::SeqCst), 2);
    m.hub.unsubscribe(id);
    m.backend.set_pad_count(3);
    assert_eq!(sink.0.load(Ordering::SeqCst), 2);
}

#[test]
fn a_notice_from_another_thread_reaches_the_model_on_the_main_thread() {
    let events = Events::default();
    let (hub, main) = hub();
    let sink = Arc::new(CountSink(AtomicUsize::new(0)));
    follow(hub.as_ref(), sink.clone());
    let sender = hub.clone();
    std::thread::spawn(move || {
        sender.send(Notice::Plain(Topic::XboxPadsChanged), Origin::Rust);
    })
    .join()
    .expect("sender thread");
    // Queued to the main thread: not yet delivered, delivered once it runs.
    assert_eq!(sink.0.load(Ordering::SeqCst), 0);
    assert_eq!(main.run_pending(), 1);
    assert_eq!(sink.0.load(Ordering::SeqCst), 1);
    assert!(events.all().is_empty());
}
