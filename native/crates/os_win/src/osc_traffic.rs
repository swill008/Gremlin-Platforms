// SPDX-License-Identifier: GPL-3.0-only

//! OSC traffic for the OSC Monitor (D-09-OSC-MONITOR): the
//! last [`LIMIT`] messages in and out.
//!
//! [`OscTraffic::note`] is called from the dispatching thread (in), the listener (a blocked
//! sender) and the sender (out); it never panics. Clones share one log: it is held in
//! [`crate::osc_net::OscShared`], so the listener, the manager and the sender all note into
//! the same place.
//!
//! There is no Qt relay to the main thread; listeners are called on
//! the noting thread. A listener that panics is
//! logged (bounded) and the rest still hear the entry.

use std::collections::VecDeque;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex};
use std::time::UNIX_EPOCH;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::osc::Value;
use gremlin_core::sync::lock;
use gremlin_core::trace::{self, OscArea, OscOpts};

/// Messages kept (`LIMIT`).
pub const LIMIT: usize = 200;
/// The Monitor's matched text for a message from a sender not on Allowed senders
/// (`osc.BLOCKED`).
pub const BLOCKED: &str = "blocked";
/// The Monitor's matched text for a message on Feedback's sync address.
pub const SYNC: &str = "Sync";

/// "in" or "out".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    In,
    Out,
}

impl Direction {
    pub fn name(self) -> &'static str {
        match self {
            Self::In => "in",
            Self::Out => "out",
        }
    }
}

/// One message (`Entry`).
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub seq: u64,
    /// Seconds since 1970 (`time.time()`).
    pub time: f64,
    pub direction: Direction,
    pub address: String,
    pub args: Vec<Value>,
    /// "host:port", or "" when there is none.
    pub peer: String,
    /// The inputs it matched (in), [`BLOCKED`] or [`SYNC`]; empty for out.
    pub matched: Vec<String>,
}

pub type Listener = Arc<dyn Fn(&Entry) + Send + Sync>;

/// Senders kept in [`OscTraffic::senders`]; past it the one quiet longest is dropped.
pub const SENDERS_KEPT: usize = 64;

/// What one sender (an address, without its port) has sent since the program started
/// (09 S194, the OSC checks). Not cleared by [`OscTraffic::clear`].
#[derive(Clone, Debug, PartialEq)]
pub struct SenderCount {
    pub address: String,
    /// Seconds since 1970 of its last message.
    pub last: f64,
    /// Messages that were read and let through.
    pub good: u64,
    /// Packets that were not OSC.
    pub bad: u64,
    /// Messages refused because the sender is not on Allowed senders.
    pub blocked: u64,
}

#[derive(Default)]
struct Log {
    seq: u64,
    buffer: VecDeque<Entry>,
    senders: Vec<SenderCount>,
    listeners: Vec<(u64, Listener)>,
    next_listener: u64,
}

/// The traffic log; clones share it.
#[derive(Clone, Default)]
pub struct OscTraffic {
    log: Arc<Mutex<Log>>,
}

impl std::fmt::Debug for OscTraffic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("OscTraffic")
    }
}

impl OscTraffic {
    pub fn new() -> Self {
        Self::default()
    }

    /// Records one message (`note`): its direction, address and values, the peer
    /// ("host:port" or "") and the inputs it matched.
    pub fn note(
        &self,
        direction: Direction,
        address: &str,
        args: &[Value],
        peer: &str,
        matched: &[String],
    ) {
        let time = now_seconds();
        let (entry, listeners) = {
            let mut log = lock(&self.log);
            log.seq += 1;
            let entry = Entry {
                seq: log.seq,
                time,
                direction,
                address: address.to_owned(),
                args: args.to_vec(),
                peer: peer.to_owned(),
                matched: matched.to_vec(),
            };
            if log.buffer.len() >= LIMIT {
                log.buffer.pop_front();
            }
            log.buffer.push_back(entry.clone());
            if direction == Direction::In {
                let blocked = matched.iter().any(|m| m == BLOCKED);
                count_sender(&mut log.senders, peer, time, |c| {
                    if blocked {
                        c.blocked += 1;
                    } else {
                        c.good += 1;
                    }
                });
            }
            let listeners: Vec<Listener> =
                log.listeners.iter().map(|(_, l)| Arc::clone(l)).collect();
            (entry, listeners)
        };
        for listener in listeners {
            if let Err(payload) = catch_unwind(AssertUnwindSafe(|| listener(&entry))) {
                failed("Monitor listener failed", &panic_text(payload.as_ref()));
            }
        }
    }

    /// A packet from `peer` ("host:port") that was not OSC.
    pub fn note_bad(&self, peer: &str) {
        let time = now_seconds();
        count_sender(&mut lock(&self.log).senders, peer, time, |c| c.bad += 1);
    }

    /// Who has sent, newest first (09 S194).
    pub fn senders(&self) -> Vec<SenderCount> {
        let mut list = lock(&self.log).senders.clone();
        list.sort_by(|a, b| b.last.total_cmp(&a.last));
        list
    }

    /// `add_listener`; the id is for [`remove_listener`](Self::remove_listener).
    pub fn add_listener(&self, listener: Listener) -> u64 {
        let mut log = lock(&self.log);
        log.next_listener += 1;
        let id = log.next_listener;
        log.listeners.push((id, listener));
        id
    }

    pub fn remove_listener(&self, id: u64) {
        lock(&self.log).listeners.retain(|(i, _)| *i != id);
    }

    /// The kept messages, oldest first (`recent`).
    pub fn recent(&self) -> Vec<Entry> {
        lock(&self.log).buffer.iter().cloned().collect()
    }

    pub fn clear(&self) {
        lock(&self.log).buffer.clear();
    }
}

fn now_seconds() -> f64 {
    SystemClock
        .now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

/// Adds to `peer`'s count ("host:port" or "": nobody is counted for ""), keeping at most
/// [`SENDERS_KEPT`] senders.
fn count_sender(
    senders: &mut Vec<SenderCount>,
    peer: &str,
    time: f64,
    add: impl Fn(&mut SenderCount),
) {
    let host = peer.rsplit_once(':').map_or(peer, |(host, _port)| host);
    if host.is_empty() {
        return;
    }
    let at = match senders.iter().position(|c| c.address == host) {
        Some(at) => at,
        None => {
            if senders.len() >= SENDERS_KEPT {
                let quietest = senders
                    .iter()
                    .enumerate()
                    .min_by(|a, b| a.1.last.total_cmp(&b.1.last))
                    .map_or(0, |(i, _)| i);
                senders.swap_remove(quietest);
            }
            senders.push(SenderCount {
                address: host.to_owned(),
                last: time,
                good: 0,
                bad: 0,
                blocked: 0,
            });
            senders.len() - 1
        }
    };
    senders[at].last = time;
    add(&mut senders[at]);
}

/// What a panicking listener said, as the `err` of the failure line.
fn panic_text(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_default()
}

/// The log text and the trace text of `_failed(what, err)`: `OSC {what}: {kind}: {err}` and
/// `{what}: {kind}: {err}`. A Rust panic has no exception class: it reads as `Exception`.
fn failed_texts(what: &str, err: &str) -> (String, String) {
    (
        format!("OSC {what}: Exception: {err}"),
        format!("{what}: Exception: {err}"),
    )
}

/// A swallowed failure: a bounded debug line and a Setup trace line (E10).
fn failed(what: &str, err: &str) {
    let (log_text, trace_text) = failed_texts(what, err);
    let tracer = trace::global();
    if let Some(text) = tracer.log_limited("system", &format!("osc-traffic {what}"), &log_text) {
        log::debug!(target: "system", "{text}");
    }
    if tracer.osc_on(OscArea::Setup) {
        tracer.osc(
            OscArea::Setup,
            &trace_text,
            OscOpts {
                warning: true,
                key: Some("traffic"),
                ..OscOpts::default()
            },
        );
    }
}

#[cfg(test)]
mod sender_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_last_200_in_order_and_tells_listeners() {
        let traffic = OscTraffic::new();
        let heard: Arc<Mutex<Vec<u64>>> = Arc::default();
        let sink = Arc::clone(&heard);
        let id = traffic.add_listener(Arc::new(move |e: &Entry| lock(&sink).push(e.seq)));
        for n in 0..205 {
            traffic.note(Direction::In, &format!("/a/{n}"), &[], "1.2.3.4:5", &[]);
        }
        let recent = traffic.recent();
        assert_eq!(recent.len(), LIMIT);
        assert_eq!(recent[0].address, "/a/5");
        assert_eq!(recent[LIMIT - 1].seq, 205);
        assert_eq!(lock(&heard).len(), 205);
        traffic.remove_listener(id);
        traffic.note(Direction::Out, "/b", &[Value::Int(1)], "", &[]);
        assert_eq!(lock(&heard).len(), 205, "removed: not told");
        traffic.clear();
        assert!(traffic.recent().is_empty());
    }

    #[test]
    fn a_swallowed_failure_names_its_kind_and_error_as_python_does() {
        assert_eq!(
            failed_texts("Monitor listener failed", "bad listener"),
            (
                "OSC Monitor listener failed: Exception: bad listener".to_owned(),
                "Monitor listener failed: Exception: bad listener".to_owned()
            )
        );
        let payload = std::panic::catch_unwind(|| panic!("bad listener")).expect_err("panics");
        assert_eq!(panic_text(payload.as_ref()), "bad listener");
    }

    #[test]
    fn a_panicking_listener_does_not_stop_the_rest() {
        let traffic = OscTraffic::new();
        traffic.add_listener(Arc::new(|_: &Entry| panic!("bad listener")));
        let heard: Arc<Mutex<usize>> = Arc::default();
        let sink = Arc::clone(&heard);
        traffic.add_listener(Arc::new(move |_: &Entry| *lock(&sink) += 1));
        traffic.note(Direction::In, "/x", &[], "", &[BLOCKED.to_owned()]);
        assert_eq!(*lock(&heard), 1);
        assert_eq!(traffic.recent()[0].matched, vec!["blocked".to_owned()]);
    }
}
