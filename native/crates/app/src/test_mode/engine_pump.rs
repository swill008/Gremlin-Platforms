// SPDX-License-Identifier: GPL-3.0-only

//! The driver pump thread, the hooks' drain, and the test calls that plug, unplug, send input, step the clock and reset.

use super::calls::{outputs_since, raw_value};
use super::*;

impl Engine {
    /// The pump thread (the callback path of `dill`): hands what the driver queued to the
    /// input thread, in order, while the control call that sent it waits (13 S36).
    ///
    /// It waits on the driver queue itself, so each event dill queues wakes it at once, as
    /// Python handles each dill callback when it comes (`event_handler.py`, PUMP-WAKE); dill's
    /// thread still only enqueues. The engine's own wakes ([`Engine::wake_pump`]) go through
    /// the same queue. The wait is bounded by [`PUMP_IDLE`].
    pub(super) fn start_pump(&self) -> Result<(), String> {
        let weak = self.me.clone();
        let receiver = Arc::clone(&self.receiver);
        let (stop_flag, stop_wake) = (Arc::clone(&self.pump_stop), self.pump_wake.clone());
        let handle = threads::start(
            "test driver pump",
            move || {
                // The event that ended the last wait: the next pass hands it on first.
                let mut first = None;
                loop {
                    let Some(engine) = weak.upgrade() else {
                        return;
                    };
                    // Taken before the queue is read: whatever was queued for these calls
                    // is already in it (or is `first`).
                    let requested = engine.pump_requested.load(Ordering::SeqCst);
                    engine.pump(first.take());
                    // The main thread's turn: the can't-send notice for the asks of this pass.
                    engine.told.turn();
                    engine.pump_done.store(requested, Ordering::SeqCst);
                    engine.pump_done_signal.set();
                    let stopping = engine.pump_stop.load(Ordering::SeqCst);
                    drop(engine);
                    if stopping {
                        return;
                    }
                    // The engine is not held while waiting; the engine's own sender keeps the
                    // queue open while it lives, so this never returns at once in a loop.
                    first = lock(&receiver).recv_timeout(PUMP_IDLE);
                }
            },
            Some(Box::new(move || {
                stop_flag.store(true, Ordering::SeqCst);
                stop_wake.wake();
            })),
        )
        .map_err(|e| e.to_string())?;
        *lock(&self.pump_thread) = Some(handle);
        Ok(())
    }

    /// Wakes the pump thread for a pass now (test-mode input, a device wait, the can't-send
    /// turn, shutdown). Never blocks: on a full queue the queued events wake it.
    pub(super) fn wake_pump(&self) {
        self.pump_wake.wake();
    }

    /// Ends the pump thread (bounded); true when it ended within the bound.
    pub(super) fn stop_pump(&self) -> bool {
        self.pump_stop.store(true, Ordering::SeqCst);
        self.wake_pump();
        lock(&self.pump_thread)
            .take()
            .is_none_or(|pump| pump.wait(PUMP_STOP_WAIT))
    }

    /// The Trace tab's RAW line: the value as the driver sent it, before the claim gate; one
    /// check while Tracing is off (`EventListener._trace_raw`, D-01-TRACE). It is also what
    /// the out-of-step watch compares the stick's poll with.
    pub(super) fn trace_raw(&self, event: &Event, raw: i32) {
        use gremlin_core::trace::{Kind, Value as TraceValue};
        let tracer = self.tracer();
        if !tracer.enabled() {
            return;
        }
        let (Some(device), InputId::Index(index)) = (
            gremlin_core::trace::parse_uuid(&event.device_guid),
            &event.identifier,
        ) else {
            return;
        };
        let (kind, value, raw_text) = match &event.value {
            InputValue::Axis(v) => (Kind::Axis, TraceValue::Axis(*v), Some(raw.to_string())),
            InputValue::Button(on) => (Kind::Button, TraceValue::Button(*on), None),
            InputValue::Hat(direction) => {
                (Kind::Hat, TraceValue::Text(format!("{direction:?}")), None)
            }
        };
        tracer.raw(device, kind, *index, &value, raw_text.as_deref(), || {
            self.sources.control_label(device, kind, *index)
        });
    }

    /// Hands what the driver queued to the input thread, keeping the input state current:
    /// calibrated, cached, then to the input thread's claim check (06 S100).
    /// `first`: the event that ended the pump thread's wait, handed on before the queue.
    pub(super) fn pump(&self, mut first: Option<DriverEvent>) {
        let receiver = lock(&self.receiver);
        while let Some(item) = first.take().or_else(|| receiver.try_recv()) {
            let data = match item {
                DriverEvent::Input(data) => data,
                DriverEvent::Wake => continue,
                DriverEvent::DeviceChange(device, action) => {
                    self.device_changed(*device, action);
                    continue;
                }
            };
            self.feed_input(&data);
        }
    }

    /// One joystick input from the driver queue (the driver's, or the control API's
    /// `input.simulate`, which queues the same data without a driver), on the pump thread:
    /// calibrated, cached, then handed to the input thread, where its input module's claim
    /// check runs (06 S100).
    pub(super) fn feed_input(&self, data: &JoystickInputData) {
        // Timing probes (01 S179): the driver's call is t0, the emitted event t1.
        let t0 = gremlin_core::trace_timing::counter();
        self.feed_calibration(data);
        let Some(mut event) = to_event(data, &self.modules) else {
            return;
        };
        self.tracer().timing_stamp(&mut event, t0);
        self.trace_raw(&event, data.value);
        self.table.set(&event);
        // `joystick_event.emit` reaches Screen Saver Mode's controller tracker (DirectConnection)
        // before any input module's gate.
        self.screen_saver.joystick_event(&event);
        // Likewise the input listener (Record Inputs, Search's Listen).
        self.listen.emit_joystick(&event);
        self.queue_joystick(event);
    }

    /// Hands a joystick event to the input thread, behind what is queued there, for
    /// [`Engine::joystick_heard`]: every stick input (the driver's, `input.simulate`'s and an
    /// unplugged stick's releases) is checked and dispatched there in arrival order (06 S100).
    /// Refused only when the input thread doesn't run (the program is closing).
    pub(super) fn queue_joystick(&self, event: Event) {
        let weak = self.me.clone();
        let _ = self.input.call(move || {
            if let Some(engine) = weak.upgrade() {
                engine.joystick_heard(event);
            }
        });
    }

    /// On the input thread (`InputModuleRuntime._on_hid`): only what the stick's input module
    /// claims goes on, to the module feed's screens and, while a Run is on, the wiring
    /// (06 S100).
    pub(super) fn joystick_heard(&self, event: Event) {
        if !self
            .modules
            .forward_joystick(&event.device_guid, event.event_type, &event.identifier)
        {
            return;
        }
        self.tell_module_listeners(&event);
        // No Run on: dropped, as in Python (as a key is, `key_heard`).
        if lock(&self.state).running {
            self.handle_event(event);
        }
    }

    /// OSC's inputs, from where they are made, to the listeners that asked for them (Home's
    /// OSC card). The module feed's screens never get them: `InputModuleRuntime().event` carries
    /// the driver's events only, as in Python.
    pub(super) fn tell_osc_listeners(&self, event: &Event) {
        let listeners: Vec<ModuleEventListener> = lock(&self.osc_listeners).clone();
        for listener in listeners {
            listener(event);
        }
    }

    /// `InputModuleRuntime().event`: the screens that show live input, for the driver's events,
    /// on the input thread after the claim check; the models queue it to their own thread.
    pub(super) fn tell_module_listeners(&self, event: &Event) {
        let listeners: Vec<ModuleEventListener> = lock(&self.module_listeners).clone();
        for listener in listeners {
            listener(event);
        }
    }

    /// `signal.profileChanged`: the profile's vJoy read-back settings, then the input modules
    /// read again and what can't be sent may have changed.
    pub(super) fn profile_changed(&self, profile: &Profile) {
        let as_input = Settings::from_element(&profile.settings)
            .vjoy_inputs()
            .into_iter()
            .filter_map(|id| u32::try_from(id).ok())
            .collect::<BTreeSet<u32>>();
        self.sources.set_vjoy_as_input(as_input);
        self.modules.on_profile_changed();
        self.output.notify_cant_send();
    }

    /// `EventListener().device_change_event`: the device list follows the driver's event,
    /// the input modules read again and what can't be sent may have changed.
    pub(super) fn device_changed(&self, device: DeviceSummary, action: u8) {
        let info = device_info(&device);
        // The driver's own list (`dill`) follows at once; the device list, the input modules
        // and what can't be sent follow the event listener's hot-plug update, once per burst
        // (`device_change_event`), as Python's do.
        self.sources.device_changed(device, action);
        let hot_plug = lock(&self.hot_plug).clone();
        if let Some(hot_plug) = hot_plug {
            hot_plug.device_event(&info, action == gremlin_drivers::events::DEVICE_CONNECTED);
        }
    }

    /// `signal.configChanged` on the input thread (`InputModuleRuntime.reload`, the Run's
    /// `_listen_to_config`): the input modules read again, the keep-alive option followed and
    /// what can't be sent may have changed (the output claims are read again at their next
    /// use). The settings are the program's one `Config`, already current: nothing is read
    /// from disk.
    pub(super) fn config_changed(&self) {
        self.modules.on_config_changed();
        self.output
            .set_keep_alive(keep_alive_on(self.sources.config()));
        self.output.notify_cant_send();
    }

    /// Waits (real time, bounded) until the pump has handed on the first `count` inputs.
    pub(super) fn wait_pump(&self, count: u64, limit: Duration) -> bool {
        let mut left = limit;
        loop {
            self.pump_done_signal.clear();
            if self.pump_done.load(Ordering::SeqCst) >= count {
                return true;
            }
            if left.is_zero() {
                return false;
            }
            let step = left.min(PUMP_POLL);
            self.pump_done_signal.wait_timeout(step);
            left = left.saturating_sub(step);
        }
    }

    /// The input thread's side of a hook wake (`EventHandler._keyboard_handler`,
    /// `_mouse_handler`): the keys of test mode's fake hook, the real hooks' keys and the mouse
    /// events (to the program bus).
    pub(super) fn drain_hooks(&self) {
        let run_on = || lock(&self.state).running;
        {
            let queue = lock(&self.hook_rx);
            drain_key_events(&queue, run_on, |event| self.key_heard(&event));
        }
        self.hooks
            .drain_keys(run_on, |event| self.key_heard(&event));
        self.hooks.drain_mouse();
    }

    /// A key heard by the keyboard hook: a press of a key already down within the repeat
    /// gap is Windows repeating it and is dropped; the program's own keys reach here only
    /// while no Run is on (`drain_key_events`) and are marked synthetic.
    pub(super) fn key_heard(&self, key: &KeyEvent) {
        let (scan_code, extended, down) = (key.scan_code & 0xFF, key.is_extended, key.is_pressed);
        let now = self.time.monotonic();
        let was_down = self.table.key_pressed(scan_code, extended);
        let last = lock(&self.key_times).insert((scan_code, extended), now);
        // A lost release (no repeat within the gap) means a new press; the fake has no
        // Windows key state to ask.
        let repeat = was_down && down && last.is_some_and(|t| now.saturating_sub(t) <= REPEAT_GAP);
        if repeat {
            return;
        }
        let mut event = Event::new(
            InputType::Keyboard,
            InputId::Key {
                scan_code,
                extended,
            },
            UUID_KEYBOARD,
            InputValue::Button(down),
        );
        event.synthetic = key.is_own;
        self.table.set(&event);
        // `keyboard_event.emit`: the input listener hears every key, before the module gate.
        self.listen.emit_keyboard(&event);
        // Only what the keyboard's module passes enters the wiring (`_on_key`).
        if !self
            .modules
            .allows(&event.device_guid, event.event_type, &event.identifier)
        {
            return;
        }
        // `InputModuleRuntime().key_event`: the Keyboard page's live tint (each listener
        // queues it to the main thread, none merged).
        let listeners: Vec<KeyEventListener> = lock(&self.key_listeners).clone();
        for listener in listeners {
            listener(
                gremlin_core::modules::key_id(scan_code, extended).into(),
                down,
                event.synthetic,
            );
        }
        // No Run on: dropped, as for any input (the handler is set only while one is).
        if lock(&self.state).running {
            self.handle_event(event);
        }
    }

    /// One input through the driver's queue and the pump thread, then the input thread;
    /// false if either didn't answer in time.
    pub(crate) fn deliver(&self, guid: Guid, input_type: u8, index: u8, raw: i32) -> bool {
        let rest = match input_type {
            INPUT_HAT => -1,
            _ => 0,
        };
        {
            let mut moved = lock(&self.moved);
            let key = (input_type, index, guid_text(&guid));
            if raw == rest {
                moved.remove(&key);
            } else {
                moved.insert(key, guid);
            }
        }
        if let Some(fakes) = &self.fakes {
            fakes.source.deliver(guid, input_type, index, raw);
        }
        let count = self.pump_requested.fetch_add(1, Ordering::SeqCst) + 1;
        self.wake_pump();
        let handled =
            self.wait_pump(count, INPUT_WAIT) && self.input.call_wait(|| (), INPUT_WAIT).is_ok();
        self.settle_keys();
        handled
    }

    /// Waits (real time, bounded by [`INPUT_WAIT`]) until the module layer's device list
    /// has (`present`) or hasn't the device: the pump has handed the driver's event on.
    pub(super) fn wait_listed(&self, guid: Guid, present: bool) -> bool {
        let step = Duration::from_millis(10);
        let mut left = INPUT_WAIT;
        loop {
            self.pump_done_signal.clear();
            let listed = self.sources.devices().iter().any(|d| d.device_guid == guid);
            if listed == present {
                return true;
            }
            if left.is_zero() {
                return false;
            }
            self.wake_pump();
            self.pump_done_signal.wait_timeout(step);
            left = left.saturating_sub(step);
        }
    }

    /// `test.plug` {name, axes, buttons, hats} (13 S47): a new fake stick, as a hot plug.
    pub(super) fn plug(&self, args: &Map<String, Value>) -> Result<Value, CallError> {
        let name = args.get("name").and_then(Value::as_str).unwrap_or_default();
        let count = |key: &str| {
            args.get(key)
                .and_then(Value::as_u64)
                .and_then(|n| u32::try_from(n).ok())
                .unwrap_or(0)
        };
        let seed = match args.get("device").and_then(Value::as_str) {
            Some(text) => stick_seed(text)
                .ok_or_else(|| CallError::new("test.plug: bad device id.", Code::BadArgs))?,
            None => NEXT_PLUG_SEED.fetch_add(1, Ordering::SeqCst),
        };
        let Some(fakes) = &self.fakes else {
            return Err(CallError::new("test.plug: test mode only.", Code::Failed));
        };
        let guid = fakes
            .source
            .plug(name, seed, count("axes"), count("buttons"), count("hats"));
        let listed = self.wait_listed(guid, true);
        Ok(self.with_settled(json!({"device": guid_text(&guid), "listed": listed}), args))
    }

    /// `wait.idle`'s input step (control API batch 1): true once the input thread has run
    /// everything queued before this call and the keys it sent are out, within `limit` (real
    /// time); false if it didn't answer in time.
    pub(crate) fn settle_input(&self, limit: Duration) -> bool {
        let done = self.input.call_wait(|| (), limit).is_ok();
        self.settle_keys();
        done
    }

    /// `settle: true` on `test.plug` / `test.unplug` (13 S62, the approved device.fake_add /
    /// fake_remove): `settled` is true once the main thread has run what the plug queued
    /// before the answer (the device list, Library and windows follow it there); false if
    /// that took longer than the input wait (real time).
    pub(super) fn with_settled(&self, mut answer: Value, args: &Map<String, Value>) -> Value {
        if args.get("settle").and_then(Value::as_bool) != Some(true) {
            return answer;
        }
        let done = Arc::new(gremlin_core::sync::Event::new());
        let mark = Arc::clone(&done);
        self.main.post(Box::new(move || mark.set()));
        answer["settled"] = json!(done.wait_timeout(INPUT_WAIT));
        answer
    }

    /// `test.unplug` {device} (13 S47): the device goes, as unplugging it.
    pub(super) fn unplug(&self, args: &Map<String, Value>) -> Result<Value, CallError> {
        let device = args
            .get("device")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let guid = self.find_device(device)?;
        if let Some(fakes) = &self.fakes {
            fakes.source.unplug(guid);
        }
        let listed = !self.wait_listed(guid, false);
        Ok(self.with_settled(json!({"device": guid_text(&guid), "listed": listed}), args))
    }

    pub(super) fn send_input(&self, args: &Map<String, Value>) -> Result<Value, CallError> {
        let kind = args.get("kind").and_then(Value::as_str).unwrap_or_default();
        if kind == "key" || kind == "mouse" {
            return self.send_heard(kind, args);
        }
        let Some(device) = args.get("device").and_then(Value::as_str) else {
            return Err(CallError::new(
                "test.send_input: an axis, button or hat needs its device.",
                Code::BadArgs,
            ));
        };
        let guid = self.find_device(device)?;
        let index = args
            .get("id")
            .and_then(Value::as_u64)
            .and_then(|n| u8::try_from(n).ok())
            .ok_or_else(|| CallError::new("test.send_input: bad id.", Code::BadArgs))?;
        let value = args.get("value").unwrap_or(&Value::Null);
        let (input_type, raw) = raw_value(kind, value)?;
        let handled = self.deliver(guid, input_type, index, raw);
        // A macro the input started has played up to its first wait (or ended) before the
        // answer; settled is false if one was still playing at the limit (`_send_input`).
        let settled = handled && gremlin_actions::macro_action::wait_settled(SETTLE_LIMIT);
        Ok(json!({
            "device": guid_text(&guid),
            "raw": raw,
            "handled": handled,
            "settled": settled,
        }))
    }

    /// `test.send_input` `kind: key | mouse` (13 S60, the approved input.inject): a key or a
    /// mouse button as the program's keyboard and mouse hooks hear it, on the input thread:
    /// the input listener ("Press a control", Record Inputs, Add Key) hears it, and a key
    /// the keyboard's module passes reaches the bindings while a Run is on. Nothing reaches
    /// the PC.
    pub(super) fn send_heard(
        &self,
        kind: &str,
        args: &Map<String, Value>,
    ) -> Result<Value, CallError> {
        let bad = |text: &str| CallError::new(format!("test.send_input: {text}"), Code::BadArgs);
        let id = args
            .get("id")
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
            .ok_or_else(|| bad("bad id."))?;
        let down = match args.get("value") {
            Some(Value::Bool(b)) => *b,
            Some(Value::Number(n)) if n.is_i64() || n.is_u64() => n.as_i64() != Some(0),
            _ => return Err(bad("a key or mouse button value is true or false.")),
        };
        let extended = args.get("extended").and_then(Value::as_bool) == Some(true);
        if kind == "key" {
            let key = KeyEvent {
                scan_code: id,
                is_extended: extended,
                is_pressed: down,
                is_injected: false,
                is_own: false,
            };
            self.on_input(move |engine| engine.key_heard(&key), INPUT_WAIT)?;
            self.settle_keys();
        } else {
            // `program_bus::mouse_event`'s buttons: 1 left, 2 right, 3 middle, 4 forward,
            // 5 back.
            if !(1..=5).contains(&id) {
                return Err(bad(
                    "a mouse button is 1-5 (left, right, middle, forward, back).",
                ));
            }
            let event = Event::new(
                InputType::Mouse,
                InputId::Index(id),
                UUID_KEYBOARD,
                InputValue::Button(down),
            );
            self.on_input(move |engine| engine.listen.emit_mouse(&event), INPUT_WAIT)?;
        }
        let settled = gremlin_actions::macro_action::wait_settled(SETTLE_LIMIT);
        Ok(json!({
            "kind": kind,
            "id": id,
            "extended": extended,
            "handled": true,
            "settled": settled,
        }))
    }

    /// `test.read_outputs {since?}` (13 S34, S61: the test half of outputs.recent): the
    /// fakes' state; `next` is a marker, and with `since` (an earlier `next`) the keyboard,
    /// mouse and each vJoy device's `changes` hold only what came after it (a list shorter
    /// than its marker was cleared by `test.reset`: all of it).
    pub(super) fn read_outputs(&self, args: &Map<String, Value>) -> Value {
        self.settle_keys();
        let mut answer = json!({
            "vjoy": self.vjoy_out.read(),
            "xbox": XboxOut::new(Arc::clone(&self.xbox)).read(),
            "keyboard": self.sent.keys(),
            "mouse": self.sent.mouse(),
        });
        outputs_since(&mut answer, args.get("since"));
        answer
    }

    pub(super) fn step_clock(&self, args: &Map<String, Value>) -> Value {
        let Some(fakes) = &self.fakes else {
            return Value::Null;
        };
        let clock = &fakes.clock;
        let ms = args.get("ms").and_then(Value::as_u64).unwrap_or(0);
        let step = clock.step(Duration::from_millis(ms));
        self.settle_keys();
        let fired = self.fired.fetch_add(step.fired, Ordering::SeqCst) + step.fired;
        json!({
            "elapsed_ms": clock.elapsed().as_millis(),
            "woken": step.woken,
            "sleeping": clock.sleeping(),
            "fired": fired,
            "timers": clock.timers(),
            "real_time_timers": [],
            "real_time_kinds": [],
        })
    }

    /// `test.osc_loopback` (13 S55): the real OSC listener on 127.0.0.1, an OS-picked port.
    pub(super) fn osc_loopback(&self, on: bool) -> Result<Value, CallError> {
        if !on {
            self.osc_manager.close_loopback();
            return Ok(json!({}));
        }
        match self.osc_manager.open_loopback() {
            Some(port) => Ok(json!({ "port": port })),
            None => Err(CallError::new(
                "test.osc_loopback: the port could not open.",
                Code::Failed,
            )),
        }
    }

    pub(super) fn reset(&self) -> Value {
        // The stick's inputs at rest through the driver path first, so what that writes is
        // cleared with the rest.
        let moved: Vec<((u8, u8, String), Guid)> = lock(&self.moved)
            .iter()
            .map(|(k, g)| (k.clone(), *g))
            .collect();
        for ((input_type, index, _), guid) in moved {
            let rest = if input_type == INPUT_HAT { -1 } else { 0 };
            self.deliver(guid, input_type, index, rest);
        }
        self.sent.clear();
        if let Some(fakes) = &self.fakes {
            fakes.vjoy.reset();
            fakes.xbox.reset();
        }
        self.vjoy_out.clear();
        json!({"reset": true})
    }
}
