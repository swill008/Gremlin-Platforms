// SPDX-License-Identifier: GPL-3.0-only

//! The program's input feed for the editors that listen to input while open: the Macro
//! recorder (`EventListener.joystick_event`) and Response Curve's live dot
//! (`InputModuleRuntime().event`). One subscription on the engine's input path
//! ([`Engine::follow_module_events`]: each joystick event its input module lets through, on
//! the pump thread) fans out to the editors' sinks; an editor's listener is added and taken
//! out here (the engine's list only grows).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use gremlin_core::event::Event;

use crate::test_mode::Engine;

/// Takes each event (any thread).
pub(crate) type EventSink = Arc<dyn Fn(&Event) + Send + Sync>;

/// The fan-out.
#[derive(Default)]
pub(crate) struct EventFeed {
    sinks: Mutex<Vec<(u64, EventSink)>>,
    next: AtomicU64,
}

impl EventFeed {
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Follows the engine's input path: one subscription, kept for the program's life.
    pub(crate) fn follow(self: &Arc<Self>, engine: &Engine) {
        let feed = Arc::downgrade(self);
        engine.follow_module_events(Arc::new(move |event| {
            if let Some(feed) = feed.upgrade() {
                feed.publish(event);
            }
        }));
    }

    /// Adds a listener; its id.
    pub(crate) fn subscribe(&self, sink: EventSink) -> u64 {
        let id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        self.sinks
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((id, sink));
        id
    }

    /// Takes a listener out (an unknown id is ignored: the disconnect Python ignores).
    pub(crate) fn unsubscribe(&self, id: u64) {
        self.sinks
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|(i, _)| *i != id);
    }

    /// Hands an event to every listener, none of the feed's locks held.
    pub(crate) fn publish(&self, event: &Event) {
        let sinks: Vec<EventSink> = self
            .sinks
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .map(|(_, sink)| Arc::clone(sink))
            .collect();
        for sink in sinks {
            sink(event);
        }
    }
}

#[cfg(test)]
mod tests;
