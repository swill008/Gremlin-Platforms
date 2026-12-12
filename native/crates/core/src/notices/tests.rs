// SPDX-License-Identifier: GPL-3.0-only

//! J1 group B: the hub's rules, with the golden order taken from what the program's PySide 6
//! did for `gremlin.signal`'s Qt signals (a `Signal` object on the main thread, slots
//! connected with Qt's default `AutoConnection`). Checked 2026-12-12 with the Poetry
//! environment's PySide 6 (probe kept in `test/unit/test_notice_hub.py`, which also pins it
//! in Python):
//! - every kind of slot the program connects (a QObject's method, a plain function, a
//!   lambda, a signal) ran on the main thread: at once when emitted there, queued in
//!   connection order when emitted from another thread;
//! - a slot connected during an emit was not called for that emit; a later slot
//!   disconnected during an emit was not called;
//! - a slot that emitted the same signal again ran that emit through first (depth first);
//! - a slot's exception was printed and the slots after it still ran.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, ThreadId};
use std::time::Duration;

use super::hub::Hub;
use super::{Delivery, Handler, MainThread, Notice, NoticeHub, Origin, SubscriptionId, Topic};
use crate::sync::lock;

type Job = Box<dyn FnOnce() + Send>;

/// The main thread in a test: the test's own thread; posted jobs wait until `run_pending`.
struct FakeMain {
    main: ThreadId,
    jobs: Mutex<VecDeque<Job>>,
}

impl FakeMain {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            main: thread::current().id(),
            jobs: Mutex::new(VecDeque::new()),
        })
    }

    /// Runs queued jobs in order (and jobs they queue), as the Qt event loop does.
    fn run_pending(&self) -> usize {
        let mut ran = 0;
        while ran < 100_000 {
            let Some(job) = lock(&self.jobs).pop_front() else {
                break;
            };
            job();
            ran += 1;
        }
        ran
    }

    fn waiting(&self) -> usize {
        lock(&self.jobs).len()
    }
}

impl MainThread for FakeMain {
    fn is_main(&self) -> bool {
        thread::current().id() == self.main
    }

    fn post(&self, job: Job) {
        lock(&self.jobs).push_back(job);
    }
}

/// What handlers saw: (label, on the main thread, notice).
#[derive(Default)]
struct Seen {
    rows: Mutex<Vec<(String, bool, Notice)>>,
}

impl Seen {
    fn labels(&self) -> Vec<String> {
        lock(&self.rows).iter().map(|r| r.0.clone()).collect()
    }

    fn rows(&self) -> Vec<(String, bool, Notice)> {
        lock(&self.rows).clone()
    }

    fn clear(&self) {
        lock(&self.rows).clear();
    }
}

fn setup() -> (Arc<FakeMain>, Arc<Hub>, Arc<Seen>) {
    let main = FakeMain::new();
    let hub = Arc::new(Hub::new(Arc::clone(&main) as Arc<dyn MainThread>));
    (main, hub, Arc::new(Seen::default()))
}

fn recorder(seen: &Arc<Seen>, main: &Arc<FakeMain>, label: &str) -> Handler {
    let seen = Arc::clone(seen);
    let main = Arc::clone(main);
    let label = label.to_string();
    Arc::new(move |notice: &Notice| {
        lock(&seen.rows).push((label.clone(), main.is_main(), notice.clone()));
    })
}

fn plain(topic: Topic) -> Notice {
    Notice::Plain(topic)
}

/// Sends on a program thread and waits for it (bounded).
fn send_from_worker(hub: &Arc<Hub>, notice: Notice) {
    let hub = Arc::clone(hub);
    let handle = crate::threads::start(
        "notice-test-sender",
        move || hub.send(notice, Origin::Rust),
        None,
    )
    .expect("thread starts");
    assert!(handle.wait(Duration::from_secs(10)), "sender ended");
}

const ALL_KINDS: [Delivery; 3] = [Delivery::Auto, Delivery::Direct, Delivery::Queued];

#[test]
fn on_the_main_thread_auto_and_direct_run_at_once_in_subscription_order() {
    let (main, hub, seen) = setup();
    for label in ["method", "function", "lambda", "signal"] {
        hub.subscribe(
            Topic::ProfileChanged,
            Delivery::Auto,
            recorder(&seen, &main, label),
        );
    }
    hub.subscribe(
        Topic::ProfileChanged,
        Delivery::Direct,
        recorder(&seen, &main, "direct"),
    );
    hub.send(plain(Topic::ProfileChanged), Origin::Rust);
    // Golden (PySide, emit on the main thread): every slot at once, in connection order.
    assert_eq!(
        seen.labels(),
        ["method", "function", "lambda", "signal", "direct"]
    );
    assert!(seen.rows().iter().all(|r| r.1), "all on the main thread");
    assert_eq!(main.waiting(), 0);
}

#[test]
fn from_another_thread_auto_is_queued_to_main_in_order_and_direct_runs_on_the_sender() {
    let (main, hub, seen) = setup();
    hub.subscribe(
        Topic::ConfigChanged,
        Delivery::Auto,
        recorder(&seen, &main, "a1"),
    );
    hub.subscribe(
        Topic::ConfigChanged,
        Delivery::Direct,
        recorder(&seen, &main, "direct"),
    );
    hub.subscribe(
        Topic::ConfigChanged,
        Delivery::Auto,
        recorder(&seen, &main, "a2"),
    );
    send_from_worker(&hub, plain(Topic::ConfigChanged));
    // Golden (PySide, emit from a worker): nothing on the main thread until its loop runs.
    assert_eq!(seen.labels(), ["direct"]);
    assert!(!seen.rows()[0].1, "direct ran on the sender");
    assert_eq!(main.waiting(), 2);
    seen.clear();
    assert_eq!(main.run_pending(), 2);
    assert_eq!(seen.labels(), ["a1", "a2"]);
    assert!(seen.rows().iter().all(|r| r.1));
}

#[test]
fn queued_waits_for_the_main_loop_even_when_sent_on_the_main_thread() {
    let (main, hub, seen) = setup();
    hub.subscribe(
        Topic::ModuleFilesChanged,
        Delivery::Auto,
        recorder(&seen, &main, "a"),
    );
    hub.subscribe(
        Topic::ModuleFilesChanged,
        Delivery::Queued,
        recorder(&seen, &main, "q"),
    );
    hub.subscribe(
        Topic::ModuleFilesChanged,
        Delivery::Auto,
        recorder(&seen, &main, "b"),
    );
    hub.send(plain(Topic::ModuleFilesChanged), Origin::Rust);
    assert_eq!(seen.labels(), ["a", "b"]);
    main.run_pending();
    assert_eq!(seen.labels(), ["a", "b", "q"]);
}

#[test]
fn notices_sent_in_a_row_from_a_worker_arrive_in_send_order() {
    let (main, hub, seen) = setup();
    hub.subscribe(
        Topic::InputItemChanged,
        Delivery::Auto,
        recorder(&seen, &main, "s"),
    );
    let sender = Arc::clone(&hub);
    let handle = crate::threads::start(
        "notice-test-sender",
        move || {
            for index in 0..50 {
                sender.send(Notice::InputItemChanged(index), Origin::Rust);
            }
        },
        None,
    )
    .expect("thread starts");
    assert!(handle.wait(Duration::from_secs(10)));
    main.run_pending();
    let got: Vec<Notice> = seen.rows().into_iter().map(|r| r.2).collect();
    let want: Vec<Notice> = (0..50).map(Notice::InputItemChanged).collect();
    assert_eq!(got, want);
}

#[test]
fn a_subscriber_added_during_a_send_is_not_called_for_that_send() {
    let (main, hub, seen) = setup();
    hub.subscribe(
        Topic::ModesChanged,
        Delivery::Auto,
        recorder(&seen, &main, "method"),
    );
    let inner_hub = Arc::clone(&hub);
    let inner_seen = Arc::clone(&seen);
    let inner_main = Arc::clone(&main);
    hub.subscribe(
        Topic::ModesChanged,
        Delivery::Auto,
        Arc::new(move |_| {
            lock(&inner_seen.rows).push(("adder".into(), true, plain(Topic::ModesChanged)));
            inner_hub.subscribe(
                Topic::ModesChanged,
                Delivery::Auto,
                recorder(&inner_seen, &inner_main, "added-late"),
            );
        }),
    );
    hub.send(plain(Topic::ModesChanged), Origin::Rust);
    // Golden (PySide): ['method', 'adder'].
    assert_eq!(seen.labels(), ["method", "adder"]);
    seen.clear();
    hub.send(plain(Topic::ModesChanged), Origin::Rust);
    assert_eq!(seen.labels(), ["method", "adder", "added-late"]);
}

#[test]
fn a_later_subscriber_removed_during_a_send_is_not_called() {
    let (main, hub, seen) = setup();
    let later: Arc<Mutex<Option<SubscriptionId>>> = Arc::default();
    let first_hub = Arc::clone(&hub);
    let first_seen = Arc::clone(&seen);
    let first_later = Arc::clone(&later);
    hub.subscribe(
        Topic::ActionsChanged,
        Delivery::Auto,
        Arc::new(move |_| {
            lock(&first_seen.rows).push(("first".into(), true, plain(Topic::ActionsChanged)));
            if let Some(id) = *lock(&first_later) {
                first_hub.unsubscribe(id);
            }
        }),
    );
    *lock(&later) = Some(hub.subscribe(
        Topic::ActionsChanged,
        Delivery::Auto,
        recorder(&seen, &main, "g"),
    ));
    hub.send(plain(Topic::ActionsChanged), Origin::Rust);
    // Golden (PySide): ['first'].
    assert_eq!(seen.labels(), ["first"]);
}

#[test]
fn a_handler_that_sends_again_runs_that_notice_through_first() {
    let (main, hub, seen) = setup();
    let depth = Arc::new(AtomicUsize::new(0));
    let n1_hub = Arc::clone(&hub);
    let n1_seen = Arc::clone(&seen);
    hub.subscribe(
        Topic::ReloadCurrentInputItem,
        Delivery::Auto,
        Arc::new(move |notice| {
            lock(&n1_seen.rows).push(("n1-start".into(), true, notice.clone()));
            if depth.fetch_add(1, Ordering::SeqCst) == 0 {
                n1_hub.send(plain(Topic::ReloadCurrentInputItem), Origin::Rust);
            }
            lock(&n1_seen.rows).push(("n1-end".into(), true, notice.clone()));
        }),
    );
    hub.subscribe(
        Topic::ReloadCurrentInputItem,
        Delivery::Auto,
        recorder(&seen, &main, "n2"),
    );
    hub.send(plain(Topic::ReloadCurrentInputItem), Origin::Rust);
    // Golden (PySide nested emit).
    assert_eq!(
        seen.labels(),
        ["n1-start", "n1-start", "n1-end", "n2", "n1-end", "n2"]
    );
}

#[test]
fn a_handler_that_sends_another_topic_from_a_worker_keeps_main_thread_order() {
    let (main, hub, seen) = setup();
    let relay_hub = Arc::clone(&hub);
    hub.subscribe(
        Topic::ProfileChanged,
        Delivery::Auto,
        Arc::new(move |_| relay_hub.send(plain(Topic::BindingsChanged), Origin::Rust)),
    );
    hub.subscribe(
        Topic::ProfileChanged,
        Delivery::Auto,
        recorder(&seen, &main, "profile"),
    );
    hub.subscribe(
        Topic::BindingsChanged,
        Delivery::Auto,
        recorder(&seen, &main, "bindings"),
    );
    send_from_worker(&hub, plain(Topic::ProfileChanged));
    main.run_pending();
    // The relay runs on the main thread, so its send is at once: bindings before profile.
    assert_eq!(seen.labels(), ["bindings", "profile"]);
}

#[test]
fn a_panicking_handler_is_logged_and_the_others_still_run() {
    let (main, hub, seen) = setup();
    hub.subscribe(
        Topic::ShowError,
        Delivery::Auto,
        recorder(&seen, &main, "before"),
    );
    hub.subscribe(
        Topic::ShowError,
        Delivery::Auto,
        Arc::new(|_| panic!("boom")),
    );
    hub.subscribe(
        Topic::ShowError,
        Delivery::Queued,
        Arc::new(|_| panic!("queued boom")),
    );
    hub.subscribe(
        Topic::ShowError,
        Delivery::Auto,
        recorder(&seen, &main, "after"),
    );
    let notice = Notice::ShowError {
        message: "m".into(),
        details: "d".into(),
    };
    hub.send(notice.clone(), Origin::Rust);
    main.run_pending();
    assert_eq!(seen.labels(), ["before", "after"]);
    assert!(seen.rows().iter().all(|r| r.2 == notice));
    seen.clear();
    hub.send(notice, Origin::Rust);
    assert_eq!(seen.labels(), ["before", "after"], "the hub still works");
}

#[test]
fn queued_notices_posted_before_a_subscriber_is_removed_still_arrive() {
    // Golden (PySide 6): a queued slot call posted before `disconnect()` was still made.
    let (main, hub, seen) = setup();
    let gone = hub.subscribe(
        Topic::ConfigChanged,
        Delivery::Queued,
        recorder(&seen, &main, "gone"),
    );
    let gone_auto = hub.subscribe(
        Topic::ConfigChanged,
        Delivery::Auto,
        recorder(&seen, &main, "gone-auto"),
    );
    hub.subscribe(
        Topic::ConfigChanged,
        Delivery::Queued,
        recorder(&seen, &main, "kept"),
    );
    hub.send(plain(Topic::ConfigChanged), Origin::Rust); // gone-auto: at once
    send_from_worker(&hub, plain(Topic::ConfigChanged)); // all three posted
    hub.unsubscribe(gone);
    hub.unsubscribe(gone_auto);
    hub.unsubscribe(SubscriptionId(999_999)); // unknown: ignored
    main.run_pending();
    assert_eq!(
        seen.labels(),
        ["gone-auto", "gone", "kept", "gone", "gone-auto", "kept"]
    );
    seen.clear();
    // Sent after the removal: not posted to it at all.
    hub.send(plain(Topic::ConfigChanged), Origin::Rust);
    main.run_pending();
    assert_eq!(seen.labels(), ["kept"]);
}

#[test]
fn the_bridge_hears_rust_notices_only_and_keeps_its_place_in_the_order() {
    let (main, hub, seen) = setup();
    hub.subscribe(
        Topic::ModeRenamed,
        Delivery::Auto,
        recorder(&seen, &main, "rust-1"),
    );
    hub.subscribe_bridge(Topic::ModeRenamed, recorder(&seen, &main, "bridge"));
    hub.subscribe(
        Topic::ModeRenamed,
        Delivery::Auto,
        recorder(&seen, &main, "rust-2"),
    );
    let renamed = Notice::ModeRenamed {
        old: "Default".into(),
        new: "Flight".into(),
    };
    hub.send(renamed.clone(), Origin::Rust);
    assert_eq!(seen.labels(), ["rust-1", "bridge", "rust-2"]);
    assert!(seen.rows().iter().all(|r| r.2 == renamed));
    seen.clear();
    hub.send(renamed, Origin::Python);
    assert_eq!(
        seen.labels(),
        ["rust-1", "rust-2"],
        "never echoed to Python"
    );
    assert_eq!(hub.subscriber_count(Topic::ModeRenamed), 3);
}

#[test]
fn the_bridge_is_auto_queued_from_a_worker() {
    let (main, hub, seen) = setup();
    hub.subscribe_bridge(Topic::ShowNotification, recorder(&seen, &main, "bridge"));
    send_from_worker(
        &hub,
        Notice::ShowNotification {
            title: "t".into(),
            text: "x".into(),
        },
    );
    assert!(seen.labels().is_empty());
    main.run_pending();
    assert_eq!(seen.labels(), ["bridge"]);
    assert!(seen.rows()[0].1, "on the main thread");
}

#[test]
fn close_drops_queued_notices_and_later_sends() {
    let (main, hub, seen) = setup();
    for kind in ALL_KINDS {
        hub.subscribe(Topic::OscDeviceModified, kind, recorder(&seen, &main, "s"));
    }
    send_from_worker(&hub, plain(Topic::OscDeviceModified));
    assert_eq!(seen.labels(), ["s"], "the direct one ran on the sender");
    seen.clear();
    hub.close();
    assert_eq!(main.run_pending(), 2, "the queued jobs run and do nothing");
    hub.send(plain(Topic::OscDeviceModified), Origin::Rust);
    hub.subscribe(
        Topic::OscDeviceModified,
        Delivery::Direct,
        recorder(&seen, &main, "late"),
    );
    hub.send(plain(Topic::OscDeviceModified), Origin::Rust);
    main.run_pending();
    assert!(seen.labels().is_empty());
    assert_eq!(hub.subscriber_count(Topic::OscDeviceModified), 0);
}

#[test]
fn queued_notices_outliving_the_hub_do_nothing() {
    let (main, hub, seen) = setup();
    hub.subscribe(
        Topic::UiScaleChanged,
        Delivery::Queued,
        recorder(&seen, &main, "s"),
    );
    hub.send(plain(Topic::UiScaleChanged), Origin::Rust);
    drop(hub);
    assert_eq!(main.run_pending(), 1);
    assert!(seen.labels().is_empty());
}

#[test]
fn a_handler_may_subscribe_and_unsubscribe_itself_without_a_deadlock() {
    let (main, hub, seen) = setup();
    let own: Arc<Mutex<Option<SubscriptionId>>> = Arc::default();
    let self_hub = Arc::clone(&hub);
    let self_own = Arc::clone(&own);
    let self_seen = Arc::clone(&seen);
    let self_main = Arc::clone(&main);
    let id = hub.subscribe(
        Topic::DeviceNamesChanged,
        Delivery::Auto,
        Arc::new(move |_| {
            lock(&self_seen.rows).push(("once".into(), true, plain(Topic::DeviceNamesChanged)));
            if let Some(id) = lock(&self_own).take() {
                self_hub.unsubscribe(id);
            }
            self_hub.subscribe(
                Topic::XboxPadsChanged,
                Delivery::Queued,
                recorder(&self_seen, &self_main, "pads"),
            );
        }),
    );
    *lock(&own) = Some(id);
    hub.send(plain(Topic::DeviceNamesChanged), Origin::Rust);
    hub.send(plain(Topic::DeviceNamesChanged), Origin::Rust);
    hub.send(plain(Topic::XboxPadsChanged), Origin::Rust);
    main.run_pending();
    assert_eq!(seen.labels(), ["once", "pads"]);
}

#[test]
fn race_a_worker_sends_while_the_main_thread_unsubscribes() {
    const SENDS: i32 = 2_000;
    for kind in ALL_KINDS {
        let (main, hub, _seen) = setup();
        let removed_heard: Arc<Mutex<Vec<i32>>> = Arc::default();
        let kept_calls = Arc::new(AtomicUsize::new(0));
        let heard = Arc::clone(&removed_heard);
        let removed = hub.subscribe(
            Topic::SetInputIndex,
            kind,
            Arc::new(move |notice| {
                if let Notice::SetInputIndex(index) = notice {
                    lock(&heard).push(*index);
                }
            }),
        );
        let counter = Arc::clone(&kept_calls);
        hub.subscribe(
            Topic::SetInputIndex,
            kind,
            Arc::new(move |_| {
                counter.fetch_add(1, Ordering::SeqCst);
            }),
        );
        let started = Arc::new(crate::sync::Event::new());
        let sent = Arc::new(AtomicUsize::new(0));
        let sender = Arc::clone(&hub);
        let sender_started = Arc::clone(&started);
        let sender_sent = Arc::clone(&sent);
        let handle = crate::threads::start(
            "notice-test-race",
            move || {
                for index in 0..SENDS {
                    if index == 10 {
                        sender_started.set();
                    }
                    sender.send(Notice::SetInputIndex(index), Origin::Rust);
                    sender_sent.fetch_add(1, Ordering::SeqCst);
                }
            },
            None,
        )
        .expect("thread starts");
        assert!(started.wait_timeout(Duration::from_secs(10)));
        hub.unsubscribe(removed);
        let sent_at_unsubscribe = sent.load(Ordering::SeqCst);
        let heard_at_unsubscribe = lock(&removed_heard).len();
        assert!(
            handle.wait(Duration::from_secs(30)),
            "{kind:?}: sender ended"
        );
        main.run_pending();
        let heard = lock(&removed_heard).clone();
        // What it heard is every notice from the first on, in order, up to the removal.
        let prefix: Vec<i32> = (0..heard.len() as i32).collect();
        assert_eq!(heard, prefix, "{kind:?}");
        match kind {
            // At most the one call already past its check when the removal landed.
            Delivery::Direct => assert!(heard.len() <= heard_at_unsubscribe + 1),
            // Every notice posted before the removal arrives (as PySide's posted calls
            // did); at most the one send in progress at the removal after it.
            Delivery::Auto | Delivery::Queued => {
                assert!(heard.len() >= 10, "{kind:?}: {}", heard.len());
                assert!(heard.len() <= sent_at_unsubscribe + 1, "{kind:?}");
            }
        }
        assert_eq!(
            kept_calls.load(Ordering::SeqCst),
            SENDS as usize,
            "{kind:?}"
        );
    }
}

#[test]
fn race_many_senders_lose_nothing_and_keep_each_senders_order() {
    let (main, hub, seen) = setup();
    hub.subscribe(
        Topic::SetInputIndex,
        Delivery::Auto,
        recorder(&seen, &main, "s"),
    );
    let mut handles = Vec::new();
    for sender_index in 0..4 {
        let sender = Arc::clone(&hub);
        handles.push(
            crate::threads::start(
                "notice-test-many",
                move || {
                    for step in 0..200 {
                        sender.send(
                            Notice::SetInputIndex(sender_index * 1000 + step),
                            Origin::Rust,
                        );
                    }
                },
                None,
            )
            .expect("thread starts"),
        );
    }
    for handle in handles {
        assert!(handle.wait(Duration::from_secs(30)));
    }
    main.run_pending();
    let values: Vec<i32> = seen
        .rows()
        .into_iter()
        .filter_map(|r| match r.2 {
            Notice::SetInputIndex(v) => Some(v),
            _ => None,
        })
        .collect();
    assert_eq!(values.len(), 800);
    for sender_index in 0..4 {
        let mine: Vec<i32> = values
            .iter()
            .copied()
            .filter(|v| v / 1000 == sender_index)
            .collect();
        assert_eq!(
            mine,
            (0..200)
                .map(|s| sender_index * 1000 + s)
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn race_a_handler_sending_while_another_thread_sends_does_not_deadlock() {
    let (main, hub, seen) = setup();
    let relay_hub = Arc::clone(&hub);
    hub.subscribe(
        Topic::LogicalDeviceModified,
        Delivery::Direct,
        Arc::new(move |_| relay_hub.send(plain(Topic::ActionsChanged), Origin::Rust)),
    );
    hub.subscribe(
        Topic::ActionsChanged,
        Delivery::Auto,
        recorder(&seen, &main, "actions"),
    );
    let mut handles = Vec::new();
    for _ in 0..3 {
        let sender = Arc::clone(&hub);
        handles.push(
            crate::threads::start(
                "notice-test-relay",
                move || {
                    for _ in 0..100 {
                        sender.send(plain(Topic::LogicalDeviceModified), Origin::Rust);
                    }
                },
                None,
            )
            .expect("thread starts"),
        );
    }
    for _ in 0..100 {
        hub.send(plain(Topic::LogicalDeviceModified), Origin::Rust);
    }
    for handle in handles {
        assert!(handle.wait(Duration::from_secs(30)));
    }
    main.run_pending();
    assert_eq!(seen.labels().len(), 400);
}

#[test]
fn every_topic_reaches_its_own_subscribers_only() {
    let (main, hub, seen) = setup();
    for topic in Topic::ALL {
        hub.subscribe(
            topic,
            Delivery::Auto,
            recorder(&seen, &main, topic.python_name()),
        );
    }
    for topic in Topic::ALL {
        seen.clear();
        let notice = match topic {
            Topic::InputItemChanged => Notice::InputItemChanged(3),
            Topic::SetInputIndex => Notice::SetInputIndex(4),
            Topic::ModeRenamed => Notice::ModeRenamed {
                old: "a".into(),
                new: "b".into(),
            },
            Topic::ModeDeleted => Notice::ModeDeleted("a".into()),
            Topic::OpenOscModuleSetupAt => Notice::OpenOscModuleSetupAt("Feedback".into()),
            Topic::ShowError => Notice::ShowError {
                message: "m".into(),
                details: String::new(),
            },
            Topic::ShowNotification => Notice::ShowNotification {
                title: "t".into(),
                text: "x".into(),
            },
            other => plain(other),
        };
        hub.send(notice.clone(), Origin::Rust);
        assert_eq!(seen.labels(), [topic.python_name()]);
        assert_eq!(seen.rows()[0].2, notice);
    }
}
