// SPDX-License-Identifier: GPL-3.0-only

//! `PairLiveThrottle`: the live values of one vJoy Viewer card (the 50 ms axis repaint step
//! and the vJoy poll).

use super::*;

// ---- PairLiveThrottle ----

/// Rust state behind `PairLiveThrottle`.
#[derive(Default)]
pub struct PairLiveThrottleRust {
    live: Arc<Mutex<PairLive>>,
    /// Which start of the vJoy poll a queued tick belongs to.
    poll_gen: u64,
    /// The poll that rests while the window can't be seen (01 S207).
    resting: Option<u64>,
    /// Which start of the axis repaint step a queued flush belongs to.
    flush_gen: u64,
}

impl cxx_qt::Initialize for qobject::PairLiveThrottle {
    fn initialize(self: Pin<&mut Self>) {
        qobject::viewer_register_live(&self);
    }
}

fn pair<R>(live: &Mutex<PairLive>, f: impl FnOnce(&PairLive) -> R) -> R {
    f(&live.lock().unwrap_or_else(|e| e.into_inner()))
}

impl qobject::PairLiveThrottle {
    pub(super) fn get_guid(&self) -> QString {
        pair(&self.live, |s| QString::from(s.guid()))
    }

    pub(super) fn get_stamp(&self) -> i32 {
        pair(&self.live, PairLive::stamp)
    }

    pub(super) fn get_axis_stamp(&self) -> i32 {
        pair(&self.live, PairLive::axis_stamp)
    }

    pub(super) fn get_button_stamp(&self) -> i32 {
        pair(&self.live, PairLive::button_stamp)
    }

    pub(super) fn get_hat_stamp(&self) -> i32 {
        pair(&self.live, PairLive::hat_stamp)
    }

    pub(super) fn axis_value(&self, identifier: i32) -> f64 {
        gremlin_core::trace_response::timed("dev.live_value", || {
            pair(&self.live, |s| s.axis_value(i64::from(identifier)))
        })
    }

    pub(super) fn button_value(&self, identifier: i32) -> f64 {
        gremlin_core::trace_response::timed("dev.live_value", || {
            pair(&self.live, |s| s.button_value(i64::from(identifier)))
        })
    }

    pub(super) fn hat_value(&self, identifier: i32) -> f64 {
        gremlin_core::trace_response::timed("dev.live_value", || {
            pair(&self.live, |s| s.hat_value(i64::from(identifier)))
        })
    }

    pub(super) fn vjoy_axis_value(&self, vjoy_guid: &QString, identifier: i32) -> f64 {
        gremlin_core::trace_response::timed("dev.live_value", || {
            pair(&self.live, |s| {
                s.vjoy_axis_value(&vjoy_guid.to_string(), i64::from(identifier))
            })
        })
    }

    pub(super) fn vjoy_button_value(&self, vjoy_guid: &QString, identifier: i32) -> f64 {
        gremlin_core::trace_response::timed("dev.live_value", || {
            pair(&self.live, |s| {
                s.vjoy_button_value(&vjoy_guid.to_string(), i64::from(identifier))
            })
        })
    }

    pub(super) fn hat_direction(&self, identifier: i32) -> f64 {
        gremlin_core::trace_response::timed("dev.live_value", || {
            pair(&self.live, |s| s.hat_direction(i64::from(identifier)))
        })
    }

    pub(super) fn vjoy_hat_direction(&self, vjoy_guid: &QString, identifier: i32) -> f64 {
        gremlin_core::trace_response::timed("dev.live_value", || {
            pair(&self.live, |s| {
                s.vjoy_hat_direction(&vjoy_guid.to_string(), i64::from(identifier))
            })
        })
    }

    /// One thing happened in a step: the timer or signal, at the point Python did it.
    fn note(mut self: Pin<&mut Self>, note: win::Note) {
        use win::Note;
        match note {
            Note::PollStart => {
                let generation = {
                    let mut state = self.as_mut().rust_mut();
                    state.poll_gen += 1;
                    state.poll_gen
                };
                self.as_mut().schedule_poll(generation);
            }
            Note::PollStop => self.as_mut().rust_mut().poll_gen += 1,
            Note::StartFlush => {
                let generation = {
                    let mut state = self.as_mut().rust_mut();
                    state.flush_gen += 1;
                    state.flush_gen
                };
                let handle = self.qt_thread();
                clock::program().call_after(
                    "Viewer axis repaint",
                    step(),
                    Box::new(move || {
                        // The card may have closed and the model gone: nothing then.
                        let _ = handle.queue(move |model| model.flush_for(generation));
                    }),
                );
            }
            Note::Stamp => self.as_mut().stamp_changed(),
            Note::Axis => self.as_mut().axis_stamp_changed(),
            Note::Button => self.as_mut().button_stamp_changed(),
            Note::Hat => self.as_mut().hat_stamp_changed(),
        }
    }

    pub(super) fn set_guid(self: Pin<&mut Self>, guid: &QString) {
        let Some(be) = backend() else { return };
        let live = self.live.clone();
        let mut me = self;
        gremlin_core::trace_response::timed("dev.pair_guid", || {
            win::pair_set_guid(&live, be.as_ref(), &guid.to_string(), &mut |n| {
                me.as_mut().note(n)
            });
        });
    }

    pub(super) fn refresh_vjoy_ids(self: Pin<&mut Self>) {
        let Some(be) = backend() else { return };
        let live = self.live.clone();
        let mut me = self;
        win::pair_refresh_vjoy_ids(&live, be.as_ref(), &mut |n| me.as_mut().note(n));
    }

    fn schedule_poll(self: Pin<&mut Self>, generation: u64) {
        let handle = self.qt_thread();
        clock::program().call_after(
            "Viewer vJoy poll",
            step(),
            Box::new(move || {
                // The card may have closed and the model gone: the timer ends then.
                let _ = handle.queue(move |model| model.tick(generation));
            }),
        );
    }

    /// The window can be seen again (01 S207): the held values are on their way; the poll
    /// that rested goes on.
    pub(super) fn seen_again(mut self: Pin<&mut Self>) {
        if let Some(generation) = self.as_mut().rust_mut().resting.take() {
            self.tick(generation);
        }
    }

    fn tick(mut self: Pin<&mut Self>, generation: u64) {
        if self.poll_gen != generation {
            return;
        }
        if !qobject::viewer_live_seen(&self) {
            self.as_mut().rust_mut().resting = Some(generation);
            return;
        }
        self.as_mut().poll_vjoy();
        // The poll may have been stopped by what it did (nothing does today): look again.
        if self.poll_gen == generation {
            self.schedule_poll(generation);
        }
    }

    pub(super) fn poll_vjoy(self: Pin<&mut Self>) {
        let Some(be) = backend() else { return };
        let live = self.live.clone();
        let mut me = self;
        gremlin_core::trace_response::timed("dev.vjoy_poll", || {
            win::pair_poll_vjoy(&live, be.as_ref(), &mut |n| me.as_mut().note(n));
        });
    }

    fn flush_for(self: Pin<&mut Self>, generation: u64) {
        if self.flush_gen != generation {
            return;
        }
        self.flush_step();
    }

    pub(super) fn flush_step(self: Pin<&mut Self>) {
        let live = self.live.clone();
        let mut me = self;
        win::pair_flush(&live, &mut |n| me.as_mut().note(n));
    }

    pub(super) fn on_event(
        self: Pin<&mut Self>,
        device_key: &QString,
        kind: &QString,
        identifier: &QString,
        value: f64,
        has_value: bool,
        pressed: i32,
        hat: &QString,
        hat_a: f64,
        hat_b: f64,
    ) {
        // Python's slot started with `threads.assert_main`; a raise ends the slot.
        let Some(be) = backend() else { return };
        if let Some(error) = be.assert_main("PairLiveThrottle._on_event") {
            log::error!("_onEvent raised: {error}");
            return;
        }
        let kind = match kind.to_string().as_str() {
            "axis" => EventKind::Axis,
            "button" => EventKind::Button,
            "hat" => EventKind::Hat,
            _ => EventKind::Other,
        };
        let hat = (kind == EventKind::Hat).then(|| match hat.to_string().as_str() {
            "pair" => HatValue::Pair(Some((hat_a, hat_b))),
            "pair_bad" => HatValue::Pair(None),
            "neutral" => HatValue::Single { neutral: true },
            _ => HatValue::Single { neutral: false },
        });
        let ev = LiveEvent {
            device_key: device_key.to_string(),
            kind,
            identifier: identifier.to_string().parse().ok(),
            value: has_value.then_some(value),
            pressed: (pressed >= 0).then_some(pressed != 0),
            hat,
        };
        let live = self.live.clone();
        let mut me = self;
        win::pair_on_event(&live, &ev, &mut |n| me.as_mut().note(n));
    }
}
