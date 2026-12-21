// SPDX-License-Identifier: GPL-3.0-only

//! `DeviceLiveState`: the live values of one device.

use super::*;

// ---- DeviceLiveState ----

/// Rust state behind `DeviceLiveState`.
#[derive(Default)]
pub struct DeviceLiveStateRust {
    live: Arc<Mutex<live_state::LiveState>>,
    /// Which start of the output poll a queued tick belongs to.
    poll_gen: u64,
    /// The poll that rests while the window can't be seen (01 S207).
    resting: Option<u64>,
    /// Which start of the axis repaint step a queued flush belongs to.
    flush_gen: u64,
}

/// The 33 ms of the axis repaint step and of the output poll.
fn live_step() -> Duration {
    Duration::from_millis(33)
}

impl cxx_qt::Initialize for qobject::DeviceLiveState {
    fn initialize(self: Pin<&mut Self>) {
        qobject::viewer_register_state(&self);
        if let Some(be) = backend() {
            live_state::start(&self.live, be.as_ref());
        }
    }
}

fn live_with<R>(
    live: &Mutex<live_state::LiveState>,
    f: impl FnOnce(&live_state::LiveState) -> R,
) -> R {
    f(&live.lock().unwrap_or_else(|e| e.into_inner()))
}

impl qobject::DeviceLiveState {
    pub(super) fn get_guid(&self) -> QString {
        live_with(&self.live, |s| QString::from(s.guid()))
    }

    pub(super) fn get_locked(&self) -> bool {
        backend().is_some_and(|be| live_state::locked(&self.live, be.as_ref()))
    }

    pub(super) fn get_live_while_active(&self) -> bool {
        live_with(&self.live, live_state::LiveState::live_while_active)
    }

    pub(super) fn get_device_name(&self) -> QString {
        live_with(&self.live, |s| QString::from(s.device_name()))
    }

    pub(super) fn get_driven(&self) -> bool {
        live_with(&self.live, live_state::LiveState::driven)
    }

    pub(super) fn get_stamp(&self) -> i32 {
        live_with(&self.live, live_state::LiveState::stamp)
    }

    pub(super) fn kind_at(&self, index: i32) -> QString {
        live_with(&self.live, |s| QString::from(s.kind_at(i64::from(index))))
    }

    pub(super) fn value_at(&self, index: i32) -> f64 {
        live_with(&self.live, |s| s.value_at(i64::from(index)))
    }

    pub(super) fn hat_x_at(&self, index: i32) -> i32 {
        live_with(&self.live, |s| s.hat_x_at(i64::from(index)) as i32)
    }

    pub(super) fn hat_y_at(&self, index: i32) -> i32 {
        live_with(&self.live, |s| s.hat_y_at(i64::from(index)) as i32)
    }

    /// One thing happened in a step: the timer or signal, at the point Python did it.
    fn note(mut self: Pin<&mut Self>, note: live_state::Note) {
        use live_state::Note;
        match note {
            Note::StartFlush => {
                let generation = {
                    let mut state = self.as_mut().rust_mut();
                    state.flush_gen += 1;
                    state.flush_gen
                };
                let handle = self.qt_thread();
                clock::program().call_after(
                    "Live state repaint",
                    live_step(),
                    Box::new(move || {
                        // The page may have closed and the model gone: nothing then.
                        let _ = handle.queue(move |model| model.flush_for(generation));
                    }),
                );
            }
            Note::PollStart => {
                let generation = {
                    let mut state = self.as_mut().rust_mut();
                    state.poll_gen += 1;
                    state.poll_gen
                };
                self.as_mut().schedule_poll(generation);
            }
            Note::PollStop => self.as_mut().rust_mut().poll_gen += 1,
            Note::Guid => self.as_mut().guid_changed(),
            Note::DeviceName => self.as_mut().device_name_changed(),
            Note::LiveWhileActive => self.as_mut().live_while_active_changed(),
            Note::Stamp => self.as_mut().stamp_changed(),
            Note::Locked => self.as_mut().locked_changed(),
            Note::Driven => self.as_mut().driven_changed(),
        }
    }

    pub(super) fn set_guid(self: Pin<&mut Self>, guid: &QString) {
        let Some(be) = backend() else { return };
        let live = self.live.clone();
        let mut me = self;
        live_state::set_guid(&live, be.as_ref(), &guid.to_string(), &mut |n| {
            me.as_mut().note(n)
        });
    }

    pub(super) fn set_locked(self: Pin<&mut Self>, value: bool) {
        let Some(be) = backend() else { return };
        let live = self.live.clone();
        let mut me = self;
        live_state::set_locked(&live, be.as_ref(), value, &mut |n| me.as_mut().note(n));
    }

    pub(super) fn set_live_while_active(self: Pin<&mut Self>, value: bool) {
        let Some(be) = backend() else { return };
        let live = self.live.clone();
        let mut me = self;
        live_state::set_live_while_active(&live, be.as_ref(), value, &mut |n| me.as_mut().note(n));
    }

    pub(super) fn set_device_name(self: Pin<&mut Self>, name: &QString) {
        let Some(be) = backend() else { return };
        let live = self.live.clone();
        let mut me = self;
        live_state::set_device_name(&live, be.as_ref(), &name.to_string(), &mut |n| {
            me.as_mut().note(n)
        });
    }

    pub(super) fn device_list_changed(self: Pin<&mut Self>) {
        let Some(be) = backend() else { return };
        let live = self.live.clone();
        let mut me = self;
        live_state::device_list_changed(&live, be.as_ref(), &mut |n| me.as_mut().note(n));
    }

    pub(super) fn notify_locked(self: Pin<&mut Self>) {
        let Some(be) = backend() else { return };
        let live = self.live.clone();
        let mut me = self;
        live_state::notify_locked(&live, be.as_ref(), &mut |n| me.as_mut().note(n));
    }

    pub(super) fn poll_output(self: Pin<&mut Self>) {
        let Some(be) = backend() else { return };
        let live = self.live.clone();
        let mut me = self;
        live_state::poll_output(&live, be.as_ref(), &mut |n| me.as_mut().note(n));
    }

    fn schedule_poll(self: Pin<&mut Self>, generation: u64) {
        let handle = self.qt_thread();
        clock::program().call_after(
            "Live state poll",
            live_step(),
            Box::new(move || {
                // The page may have closed and the model gone: the timer ends then.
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
        if !qobject::viewer_state_seen(&self) {
            self.as_mut().rust_mut().resting = Some(generation);
            return;
        }
        self.as_mut().poll_output();
        if self.poll_gen == generation {
            self.schedule_poll(generation);
        }
    }

    fn flush_for(self: Pin<&mut Self>, generation: u64) {
        if self.flush_gen != generation {
            return;
        }
        self.flush_axes();
    }

    pub(super) fn flush_axes(self: Pin<&mut Self>) {
        let Some(be) = backend() else { return };
        let live = self.live.clone();
        let mut me = self;
        live_state::flush_axes(&live, be.as_ref(), &mut |n| me.as_mut().note(n));
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn on_event(
        self: Pin<&mut Self>,
        device_key: &QString,
        device_uuid: &QString,
        kind: &QString,
        identifier: &QString,
        number_kind: &QString,
        number: f64,
        number_error: &QString,
        value: f64,
        has_value: bool,
        pressed: bool,
        hat_x: i32,
        hat_y: i32,
    ) {
        let Some(be) = backend() else { return };
        // Python's slot started with `threads.assert_main`; a raise ends the slot.
        if let Some(error) = be.assert_main("LiveInput._on_event") {
            log::error!("_onEvent raised: {error}");
            return;
        }
        let kind = match kind.to_string().as_str() {
            "axis" => live_state::Kind::Axis,
            "button" => live_state::Kind::Button,
            "hat" => live_state::Kind::Hat,
            _ => live_state::Kind::Other,
        };
        let identifier = identifier.to_string().parse().ok();
        let number = match number_kind.to_string().as_str() {
            "float" => live_state::Number::Float(number),
            "error" => live_state::Number::Error(number_error.to_string()),
            _ => live_state::Number::Int(identifier.unwrap_or(0)),
        };
        let ev = live_state::LiveEvent {
            device_key: device_key.to_string(),
            device_uuid: device_uuid.to_string(),
            kind,
            identifier,
            number,
            value: has_value.then_some(value),
            pressed,
            hat: (i64::from(hat_x), i64::from(hat_y)),
        };
        let live = self.live.clone();
        let mut me = self;
        // What the Python slot raised: PySide printed it and the program went on.
        if let Err(error) =
            live_state::on_event(&live, be.as_ref(), &ev, &mut |n| me.as_mut().note(n))
        {
            log::error!("_onEvent raised: {error}");
        }
    }
}
