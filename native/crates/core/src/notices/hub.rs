// SPDX-License-Identifier: GPL-3.0-only

//! J1 group B: [`Hub`], the program's [`NoticeHub`] (replaces the delivery of
//! `gremlin/signal.py`'s Qt signals). Delivery follows what Qt and PySide 6 did for the
//! `Signal` object on the main thread (checked against the program's PySide, see
//! `notices/tests.rs`):
//! - subscribers of a topic are called in subscription order; a [`Delivery::Direct`] or an
//!   on-the-main-thread [`Delivery::Auto`] subscriber runs at once, inside `send`, and a
//!   queued one gets its own main-thread job, posted in that same order (Qt posts one
//!   queued call per connection while it walks the connection list);
//! - a subscriber added while a notice is being sent is not called for that notice, and one
//!   removed during a send before its turn is not called (Qt checked each connection as it
//!   reached it); a queued call already posted is still made after the subscriber is
//!   removed, as PySide 6 delivered a queued slot call posted before `disconnect()` (lead
//!   decision 2026-12-12, "match Python"; `tests.rs`, `queued_..._still_arrive`);
//! - a handler that sends again runs that notice through before the rest of the first
//!   (depth first, as a nested emit);
//! - no hub lock is held while a handler runs, and a handler's panic is logged and the
//!   others still run (PySide printed a slot's exception and went on);
//! - after [`Hub::close`] nothing more is sent and queued notices still waiting are dropped
//!   (Qt dropped the posted calls when the application ended).
//!
//! While the hybrid lives, the Python bridge (`ui/src/facade/notices.rs`) is one subscriber
//! per topic made with [`Hub::subscribe_bridge`]: it hears only Rust-origin notices, so a
//! notice forwarded from Python is never sent back (D-RUST-J-HANDOVER).

use std::collections::HashMap;
use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};

use super::{Delivery, Handler, MainThread, Notice, NoticeHub, Origin, SubscriptionId, Topic};
use crate::sync::lock;

/// The notice hub: one per program.
pub struct Hub {
    shared: Arc<Shared>,
}

struct Shared {
    main: Arc<dyn MainThread>,
    next_id: AtomicU64,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    /// Per topic, in subscription order.
    topics: HashMap<Topic, Vec<Subscriber>>,
    closed: bool,
}

#[derive(Clone)]
struct Subscriber {
    id: u64,
    delivery: Delivery,
    /// The hybrid's Python bridge: hears Rust-origin notices only.
    rust_origin_only: bool,
    handler: Handler,
}

impl Hub {
    /// A hub that reaches the main thread through `main`.
    pub fn new(main: Arc<dyn MainThread>) -> Self {
        Self {
            shared: Arc::new(Shared {
                main,
                next_id: AtomicU64::new(1),
                state: Mutex::new(State::default()),
            }),
        }
    }

    /// The hybrid's bridge to Python's `signal`: a [`Delivery::Auto`] subscriber that hears
    /// only [`Origin::Rust`] notices (a notice from Python is not echoed back to it).
    pub fn subscribe_bridge(&self, topic: Topic, handler: Handler) -> SubscriptionId {
        self.shared.add(topic, Delivery::Auto, true, handler)
    }

    /// Stops the hub at program end: later sends do nothing and queued notices still
    /// waiting are dropped. Subscribers are let go.
    pub fn close(&self) {
        let mut state = lock(&self.shared.state);
        state.closed = true;
        state.topics.clear();
    }

    /// The number of subscribers of `topic` (tests and the bridge's checks).
    pub fn subscriber_count(&self, topic: Topic) -> usize {
        lock(&self.shared.state)
            .topics
            .get(&topic)
            .map_or(0, Vec::len)
    }
}

impl Shared {
    fn add(
        &self,
        topic: Topic,
        delivery: Delivery,
        rust_origin_only: bool,
        handler: Handler,
    ) -> SubscriptionId {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let mut state = lock(&self.state);
        if !state.closed {
            state.topics.entry(topic).or_default().push(Subscriber {
                id,
                delivery,
                rust_origin_only,
                handler,
            });
        }
        SubscriptionId(id)
    }

    /// Whether subscriber `id` of `topic` may be called now: a call at once needs it still
    /// subscribed; a posted call only needs the hub open (Qt delivered a posted call after
    /// a disconnect, and dropped it when the application ended).
    fn may_call(&self, topic: Topic, id: u64, posted: bool) -> bool {
        let state = lock(&self.state);
        !state.closed
            && (posted
                || state
                    .topics
                    .get(&topic)
                    .is_some_and(|list| list.iter().any(|s| s.id == id)))
    }

    /// Calls `subscriber` with `notice` if [`Self::may_call`]. No lock is held during the
    /// call; a panic is logged and goes no further.
    fn call(&self, subscriber: &Subscriber, notice: &Notice, posted: bool) {
        let topic = notice.topic();
        if !self.may_call(topic, subscriber.id, posted) {
            return;
        }
        let handler = &subscriber.handler;
        if let Err(payload) = panic::catch_unwind(AssertUnwindSafe(|| handler(notice))) {
            log::error!(
                "notice {} handler raised: panic: {}",
                topic.python_name(),
                crate::log::panic_text(payload.as_ref())
            );
        }
    }
}

impl NoticeHub for Hub {
    fn subscribe(&self, topic: Topic, delivery: Delivery, handler: Handler) -> SubscriptionId {
        self.shared.add(topic, delivery, false, handler)
    }

    fn unsubscribe(&self, id: SubscriptionId) {
        let mut state = lock(&self.shared.state);
        for list in state.topics.values_mut() {
            if let Some(at) = list.iter().position(|s| s.id == id.0) {
                list.remove(at);
                return;
            }
        }
    }

    fn send(&self, notice: Notice, origin: Origin) {
        // A copy of the list as it is now: one subscribed during this send is not called
        // for it (Qt's emit walked the connections that existed when it began).
        let targets: Vec<Subscriber> = {
            let state = lock(&self.shared.state);
            if state.closed {
                return;
            }
            match state.topics.get(&notice.topic()) {
                Some(list) => list
                    .iter()
                    .filter(|s| origin == Origin::Rust || !s.rust_origin_only)
                    .cloned()
                    .collect(),
                None => return,
            }
        };
        if targets.is_empty() {
            return;
        }
        let notice = Arc::new(notice);
        let mut on_main: Option<bool> = None;
        for subscriber in targets {
            let now = match subscriber.delivery {
                Delivery::Direct => true,
                Delivery::Queued => false,
                Delivery::Auto => *on_main.get_or_insert_with(|| self.shared.main.is_main()),
            };
            if now {
                self.shared.call(&subscriber, &notice, false);
            } else {
                let shared: Weak<Shared> = Arc::downgrade(&self.shared);
                let notice = Arc::clone(&notice);
                self.shared.main.post(Box::new(move || {
                    if let Some(shared) = shared.upgrade() {
                        shared.call(&subscriber, &notice, true);
                    }
                }));
            }
        }
    }

    fn close(&self) {
        Hub::close(self);
    }
}
