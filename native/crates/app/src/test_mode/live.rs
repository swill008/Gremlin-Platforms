// SPDX-License-Identifier: GPL-3.0-only

//! The engine's side of the control API's live calls (13 S66-S71, `shell::live_calls`): what
//! the vJoy devices hold, what the input table holds of a device, the recent outputs, the
//! keys, mouse buttons and vJoy buttons a Run holds down, a simulated input and the Run's Pause.
//!
//! Layer rule: every read is of a state the owner already keeps (the vJoy driver's
//! read-back, the input table every driver event fills, the output ring, the Run's `Outputs`);
//! the one write that reaches the Run, `input.simulate`, enters the driver's queue (the same
//! steps the driver's events take, [`Engine::feed_input`]) and so goes through the
//! bindings; nothing here touches the joystick driver, vJoy or the keyboard directly. State
//! of the input thread (what is held, the Pause) is only read or changed by a job on the
//! input thread ([`Engine::on_input`], bounded).
#![cfg_attr(
    not(feature = "qt"),
    allow(
        dead_code,
        reason = "registered by the shell's live calls (feature qt)"
    )
)]

use gremlin_core::wiring::Request;
use gremlin_drivers::abi::{JoystickInputData, XusbReport};
use gremlin_drivers::xbox_output::MAX_PADS;
use gremlin_drivers::xbox_pad::{DPAD_DOWN, DPAD_LEFT, DPAD_RIGHT, DPAD_UP};

use super::calls::raw_value;
use super::*;

/// How many entries one `outputs.recent` answer holds, most.
const RECENT_PAGE: usize = 500;

/// Whether `outputs.release_all` needs `confirm: true` here: always outside test mode (it
/// lets go of keys the user's own program may be waiting on).
pub(crate) fn release_needs_confirm(test_mode: bool, confirm: bool) -> bool {
    !test_mode && !confirm
}

/// An input value as the live reads show it.
fn input_value_json(value: &InputValue) -> Value {
    match value {
        InputValue::Axis(v) => json!(v),
        InputValue::Button(b) => json!(b),
        InputValue::Hat(d) => {
            let (x, y) = d.xy();
            json!([x, y])
        }
    }
}

/// The buttons of an Xbox report other than the D-pad, by bit.
const XBOX_BUTTONS: [(&str, u16); 11] = [
    ("Start", 0x0010),
    ("Back", 0x0020),
    ("LeftThumb", 0x0040),
    ("RightThumb", 0x0080),
    ("LeftShoulder", 0x0100),
    ("RightShoulder", 0x0200),
    ("Guide", 0x0400),
    ("A", 0x1000),
    ("B", 0x2000),
    ("X", 0x4000),
    ("Y", 0x8000),
];

/// One pad's report decoded (`xbox.read`): the buttons down, the D-pad as `[x, y]`, the
/// sticks -1 to 1 (up is +1) and the triggers 0 to 1, with the raw fields beside them.
fn xbox_report_json(pad: u32, report: &XusbReport) -> Value {
    let bit = |mask: u16| report.w_buttons & mask != 0;
    let axis = |v: i16| (f64::from(v) / 32767.0).clamp(-1.0, 1.0);
    let dpad_x = i8::from(bit(DPAD_RIGHT)) - i8::from(bit(DPAD_LEFT));
    let dpad_y = i8::from(bit(DPAD_UP)) - i8::from(bit(DPAD_DOWN));
    let buttons: Vec<&str> = XBOX_BUTTONS
        .iter()
        .filter(|(_, mask)| bit(*mask))
        .map(|(name, _)| *name)
        .collect();
    json!({
        "pad": pad,
        "plugged": true,
        "buttons": buttons,
        "dpad": [dpad_x, dpad_y],
        "left_stick": [axis(report.s_thumb_lx), axis(report.s_thumb_ly)],
        "right_stick": [axis(report.s_thumb_rx), axis(report.s_thumb_ry)],
        "left_trigger": f64::from(report.b_left_trigger) / 255.0,
        "right_trigger": f64::from(report.b_right_trigger) / 255.0,
        "raw": {
            "wButtons": report.w_buttons,
            "bLeftTrigger": report.b_left_trigger,
            "bRightTrigger": report.b_right_trigger,
            "sThumbLX": report.s_thumb_lx,
            "sThumbLY": report.s_thumb_ly,
            "sThumbRX": report.s_thumb_rx,
            "sThumbRY": report.s_thumb_ry,
        },
    })
}

impl Engine {
    /// Whether this is the test mode (the fakes are the drivers).
    fn is_test_mode(&self) -> bool {
        self.fakes.is_some()
    }

    /// `vjoy.read`: what each vJoy device holds as the program set it (the driver's
    /// read-back, not another program's writes). A device this program has not acquired
    /// (no Run holds it) reports `owned: false` and no values. `only` is one device.
    pub(crate) fn live_vjoy_read(&self, only: Option<u32>) -> Result<Value, CallError> {
        let ids = self.vjoy.ids();
        let wanted: Vec<u32> = match only {
            Some(id) if ids.contains(&id) => vec![id],
            Some(id) => {
                return Err(CallError::new(
                    format!("No vJoy device {id} (vjoy.read without vjoy lists them)."),
                    Code::NotFound,
                ))
            }
            None => ids,
        };
        let mut devices = Map::new();
        for id in wanted {
            let state = self.vjoy.state(id).filter(|s| s.owned);
            let (axes, buttons, hats): (Map<String, Value>, Vec<u32>, Map<String, Value>) =
                match &state {
                    Some(s) => (
                        s.axes
                            .iter()
                            .map(|(n, v)| (n.to_string(), json!(v)))
                            .collect(),
                        s.buttons.iter().copied().collect(),
                        s.hats
                            .iter()
                            .map(|(n, d)| {
                                let (x, y) = d.xy();
                                (n.to_string(), json!([x, y]))
                            })
                            .collect(),
                    ),
                    None => (Map::new(), Vec::new(), Map::new()),
                };
            let layout = self.vjoy.layout(id).unwrap_or_else(|| {
                let held = self.vjoy.state(id).unwrap_or_default();
                (
                    u32::try_from(held.axes.len()).unwrap_or(0),
                    self.vjoy.button_count(id),
                    u32::try_from(held.hats.len()).unwrap_or(0),
                )
            });
            devices.insert(
                id.to_string(),
                json!({
                    "owned": state.is_some(),
                    "axes": axes,
                    "buttons": buttons,
                    "hats": hats,
                    "layout": {"axes": layout.0, "buttons": layout.1, "hats": layout.2},
                }),
            );
        }
        Ok(json!({ "devices": devices }))
    }

    /// `inputs.read`: one device's current input values from the input table the driver's
    /// events fill, as the actions read them (an input its input module does not claim reads
    /// neutral, so it is left out). A control no event has reached yet is not listed.
    pub(crate) fn live_inputs_read(&self, device: &str) -> Result<Value, CallError> {
        let guid = guid_text(&self.find_device(device)?);
        let seen = self.table.snapshot(&guid);
        let allowed = |input_type, index: u32| {
            self.modules
                .allows(&guid, input_type, &InputId::Index(index))
        };
        let axes: Map<String, Value> = seen
            .axes
            .iter()
            .filter(|(n, _)| allowed(InputType::JoystickAxis, *n))
            .map(|(n, v)| (n.to_string(), json!(v)))
            .collect();
        let buttons: Vec<u32> = seen
            .buttons
            .iter()
            .copied()
            .filter(|n| allowed(InputType::JoystickButton, *n))
            .collect();
        let hats: Map<String, Value> = seen
            .hats
            .iter()
            .filter(|(n, _)| allowed(InputType::JoystickHat, *n))
            .map(|(n, d)| {
                let (x, y) = d.xy();
                (n.to_string(), json!([x, y]))
            })
            .collect();
        let switched: Vec<u32> = seen
            .switched
            .iter()
            .copied()
            .filter(|n| allowed(InputType::JoystickButton, *n))
            .collect();
        Ok(json!({
            "device": guid,
            "name": self.device_name(&guid, ""),
            "plugged": true,
            "axes": axes,
            "buttons": buttons,
            "hats": hats,
            "switched": switched,
        }))
    }

    /// `logical.read`: the Logical Device's controls with their values now (one control by
    /// uid or label with `control`). Values read as `inputs.read` shows them: an axis a
    /// number, a button true or false, a hat `[x, y]`. Read only; the rows' owner keeps the
    /// values (before the program's rows stand, the file's controls at rest).
    pub(crate) fn live_logical_read(&self, control: Option<&str>) -> Result<Value, CallError> {
        let mut controls: Vec<Value> = match self.logical_rows.get() {
            Some(rows) => rows
                .ordered()
                .into_iter()
                .map(|row| {
                    let mut item = row.to_json();
                    item["name"] = json!(row.row_title());
                    item["value"] = rows
                        .value(gremlin_core::logical_rows::Ref::Ident(row.ident()))
                        .map_or(Value::Null, |v| input_value_json(&v));
                    item
                })
                .collect(),
            None => self
                .logical
                .controls()
                .iter()
                .map(|c| {
                    json!({
                        "uid": c.uid,
                        "type": c.input_type.name(),
                        "id": c.id,
                        "label": self.logical.choice_label(c.input_type, c.id),
                        "value": self
                            .logical
                            .value(c.input_type, c.id)
                            .map_or(Value::Null, |v| input_value_json(&v)),
                    })
                })
                .collect(),
        };
        if let Some(key) = control {
            controls.retain(|c| c["uid"] == json!(key) || c["label"] == json!(key));
            if controls.is_empty() {
                return Err(CallError::new(
                    format!(
                        "No Logical Device control {key:?} (logical.read without control lists them)."
                    ),
                    Code::NotFound,
                ));
            }
        }
        Ok(json!({"count": controls.len(), "controls": controls}))
    }

    /// `xbox.pads`: the pads the output module sends to (1 to the highest with its own Xbox
    /// output module; pad 1 always), each with its name, whether it is plugged in now and
    /// the XInput slot the bus gave it, and whether Xbox output is on (03 S161). Never probes
    /// the bus and never plugs a pad.
    pub(crate) fn live_xbox_pads(&self) -> Value {
        let plugged = self.output.plugged_xbox_pads();
        let pads: Vec<Value> = self
            .output
            .xbox_pads_on()
            .into_iter()
            .map(|pad| {
                json!({
                    "pad": pad,
                    "label": self.output.xbox_pad_label(pad),
                    "plugged": plugged.contains(&pad),
                    "slot": self.output.xbox_slot(pad),
                })
            })
            .collect();
        json!({
            "count": pads.len(),
            "pads": pads,
            "output": self.output.xbox_output_on(),
        })
    }

    /// `xbox.read`: a pad's last report as the program sent it. A pad not plugged in
    /// reports `plugged: false` and no values (asking does not plug it in). Reads the bus's
    /// kept report only.
    pub(crate) fn live_xbox_read(&self, pad: u32) -> Result<Value, CallError> {
        if !(1..=MAX_PADS).contains(&pad) {
            return Err(CallError::new(
                format!("pad is 1 to {MAX_PADS}, got {pad}."),
                Code::BadArgs,
            ));
        }
        let Some(report) = self.xbox.report(pad) else {
            return Ok(json!({"pad": pad, "plugged": false}));
        };
        Ok(xbox_report_json(pad, &report))
    }

    /// `outputs.recent`: the ring of recent outputs (13 S68). The first call switches the
    /// ring on and says so (`enabled_now`), so an empty answer is not read as "nothing was
    /// sent".
    pub(crate) fn live_recent_outputs(
        &self,
        after: Option<u64>,
        limit: usize,
        kinds: &[String],
        clear: bool,
    ) -> Value {
        let ring = self.vjoy_out.recent();
        let enabled_now = ring.enable();
        if clear {
            ring.clear();
        }
        let mut answer = ring.read(after, limit.clamp(1, RECENT_PAGE), kinds);
        answer["enabled_now"] = json!(enabled_now);
        answer
    }

    /// `outputs.held` (13 S77): the keys, mouse buttons and vJoy buttons the Run holds down.
    /// Keys and mouse from the input thread; vJoy buttons from the vJoy read-back `vjoy.read`
    /// gives, of the devices the Run owns, by device number (only devices with a button down).
    /// No Run: nothing.
    pub(crate) fn live_held(&self) -> Result<Value, CallError> {
        let held = self.on_input(
            |e: &Engine| {
                lock(&e.wiring)
                    .as_ref()
                    .map(|w| (w.outputs().held_keys(), w.outputs().held_mouse()))
            },
            INPUT_WAIT,
        )?;
        let vjoy: Map<String, Value> = if held.is_some() {
            self.vjoy
                .ids()
                .into_iter()
                .filter_map(|id| {
                    let state = self.vjoy.state(id).filter(|s| s.owned)?;
                    let buttons: Vec<u32> = state.buttons.iter().copied().collect();
                    (!buttons.is_empty()).then(|| (id.to_string(), json!(buttons)))
                })
                .collect()
        } else {
            Map::new()
        };
        let (keys, mouse) = held.unwrap_or_default();
        Ok(json!({
            "vjoy": vjoy,
            "keys": keys.iter().map(|k| json!({
                "scan_code": k.scan_code, "extended": k.extended, "virtual_key": k.virtual_code,
            })).collect::<Vec<_>>(),
            "mouse": mouse.iter().map(|b| format!("{b:?}").to_lowercase()).collect::<Vec<_>>(),
        }))
    }

    /// `binding.explain` (13 S147): the Run's wiring's record for one input, read on the input
    /// thread; runs nothing. No Run: `not_ready`; an unknown device or control: `not_found`.
    pub(crate) fn live_explain(
        &self,
        device: &str,
        control: &str,
        value: Option<f64>,
    ) -> Result<gremlin_core::wiring::PathRecord, CallError> {
        let not_ready = || {
            CallError::new(
                "The profile isn't running. Start the profile, then try again.",
                Code::NotReady,
            )
        };
        if !self.run_active() {
            return Err(not_ready());
        }
        let (device, control) = (device.to_owned(), control.to_owned());
        self.on_input(
            move |e: &Engine| {
                lock(&e.wiring)
                    .as_ref()
                    .map(|w| w.explain(&device, &control, value))
            },
            INPUT_WAIT,
        )?
        .ok_or_else(not_ready)?
        .map_err(|text| CallError::new(text, Code::NotFound))
    }

    /// `bindings.stats` (06 S197): every binding of the running profile, read on the input
    /// thread; `None` when no profile runs (or the input thread did not answer).
    pub(crate) fn live_binding_ids(&self) -> Option<Vec<gremlin_core::wiring::BindingId>> {
        if !self.run_active() {
            return None;
        }
        self.on_input(
            |e: &Engine| lock(&e.wiring).as_ref().map(Wiring::binding_ids),
            INPUT_WAIT,
        )
        .ok()
        .flatten()
    }

    /// `outputs.release_all`: lets go of every key and mouse button the Run holds, last
    /// pressed first, as Stop does (vJoy is not held state; Stop puts it at rest). One job on
    /// the input thread, so it is not in the middle of an action. No Run: nothing to release.
    pub(crate) fn live_release_all(&self, confirm: bool) -> Result<Value, CallError> {
        if release_needs_confirm(self.is_test_mode(), confirm) {
            return Err(CallError::new(
                "This lets go of the keys and mouse buttons the running profile holds down. \
                 Call again with confirm: true.",
                Code::Refused,
            ));
        }
        let (keys, mouse) = self
            .on_input(
                |e: &Engine| lock(&e.wiring).as_mut().map(Wiring::release_held),
                INPUT_WAIT,
            )?
            .unwrap_or_default();
        if keys + mouse > 0 {
            log::warn!(
                target: "system",
                "API: outputs.release_all let go of {keys} key(s) and {mouse} mouse button(s)."
            );
        }
        self.settle_keys();
        Ok(json!({"released": {"keys": keys, "mouse": mouse}}))
    }

    /// `input.simulate`: a made-up input from a plugged-in device, queued where the driver's
    /// events are, so it is calibrated, cached, gated by the device's input module and then
    /// runs the bindings, in order with the driver's input (06 S100); `handled` is false if
    /// the queue was full or it wasn't handled in time. Only while a Run is on. It
    /// never reaches the joystick driver or the device; a press stays pressed until a
    /// release is simulated (or the Run stops).
    pub(crate) fn live_simulate(&self, args: &Map<String, Value>) -> Result<Value, CallError> {
        if !self.run_active() {
            return Err(CallError::new(
                "The profile isn't running. Start the profile, then try again.",
                Code::NotReady,
            ));
        }
        let device = args
            .get("device")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let guid = self.find_device(device)?;
        let kind = args.get("kind").and_then(Value::as_str).unwrap_or_default();
        let index = args
            .get("id")
            .and_then(Value::as_u64)
            .and_then(|n| u8::try_from(n).ok())
            .ok_or_else(|| CallError::new("input.simulate: bad id.", Code::BadArgs))?;
        let value = args.get("value").unwrap_or(&Value::Null);
        let (input_type, raw) = raw_value(kind, value).map_err(|mut e| {
            e.text = e.text.replace("test.send_input", "input.simulate");
            e
        })?;
        // Into the driver's own queue, behind what the driver queued before it: the pump
        // thread, then the input thread, take it in arrival order (06 S100).
        let queued = self.pump_wake.push(DriverEvent::Input(JoystickInputData {
            device_guid: guid,
            input_type,
            input_index: index,
            value: raw,
        }));
        let handled = queued && {
            let count = self.pump_requested.fetch_add(1, Ordering::SeqCst) + 1;
            self.wake_pump();
            self.wait_pump(count, INPUT_WAIT) && self.input.call_wait(|| (), INPUT_WAIT).is_ok()
        };
        self.settle_keys();
        Ok(json!({"device": guid_text(&guid), "raw": raw, "handled": handled}))
    }

    /// `run.pause` / `run.resume`: the Run's Pause, the one the Pause and Resume action asks
    /// for (`Request::Pause` on the wiring; the window has no button for it, so there is no
    /// `Backend` rule). While paused only always-execute bindings run. Answered after the
    /// input thread has applied it.
    pub(crate) fn live_set_paused(&self, pause: bool) -> Result<Value, CallError> {
        if !self.run_active() {
            return Err(CallError::new(
                "The profile isn't running. Start the profile, then try again.",
                Code::NotReady,
            ));
        }
        self.on_input(move |e: &Engine| e.set_paused_here(pause), INPUT_WAIT)?;
        Ok(json!({"run": "running", "paused": self.run_paused()}))
    }

    /// Test only: how often `run_state_changed` ran on the input thread (its own count; a Pause
    /// in another test's engine can't change it).
    #[cfg(test)]
    pub(crate) fn run_state_calls_on_input(&self) -> usize {
        self.on_input(
            |_: &Engine| crate::flow_editor_host::live::run_state_changed_calls_here(),
            INPUT_WAIT,
        )
        .unwrap()
    }

    /// On the input thread: applies a Pause or Resume to the Run's wiring, as an action's
    /// request is, then tells the window (`after`).
    fn set_paused_here(&self, pause: bool) {
        let loads = {
            let mut slot = lock(&self.wiring);
            let Some(wiring) = slot.as_mut() else {
                return;
            };
            wiring.apply(if pause {
                Request::Pause
            } else {
                Request::Resume
            });
            self.after_input(wiring)
        };
        self.load_requested(loads);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{behaviour_engine, KEY_LOOPBACK};
    use super::*;

    use gremlin_drivers::fakes::stick_guid;

    fn start(engine: &Engine) {
        engine
            .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
            .unwrap()
            .unwrap();
    }

    fn simulate(engine: &Engine, kind: &str, id: u64, value: Value) -> Result<Value, CallError> {
        let mut args = Map::new();
        args.insert("device".into(), json!("Test Stick"));
        args.insert("kind".into(), json!(kind));
        args.insert("id".into(), json!(id));
        args.insert("value".into(), value);
        engine.live_simulate(&args)
    }

    /// vjoy.read: vJoy 1 holds button 2 while the key loopback binding has it pressed, and is
    /// not owned (no values) once the Run stops. Fails on the old code: no `live_vjoy_read`.
    #[test]
    fn vjoy_read_shows_what_the_run_holds_and_nothing_after_stop() {
        let (engine, dir) = behaviour_engine("live-vjoy", KEY_LOOPBACK);
        start(&engine);
        assert!(engine.deliver(stick_guid(), INPUT_BUTTON, 1, 1));
        let read = engine.live_vjoy_read(None).unwrap();
        assert_eq!(read["devices"]["1"]["owned"], json!(true));
        assert_eq!(read["devices"]["1"]["buttons"], json!([2]));
        assert!(read["devices"]["1"]["layout"]["buttons"].as_u64().unwrap() >= 2);
        let one = engine.live_vjoy_read(Some(1)).unwrap();
        assert_eq!(one["devices"].as_object().unwrap().len(), 1);
        assert_eq!(
            engine.live_vjoy_read(Some(99)).unwrap_err().code,
            Code::NotFound
        );
        engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
        let after = engine.live_vjoy_read(Some(1)).unwrap();
        assert_eq!(after["devices"]["1"]["owned"], json!(false));
        assert_eq!(after["devices"]["1"]["buttons"], json!([]));
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// inputs.read: the stick's pressed button and axis as the table kept them, a name that
    /// is no device is `not_found`. Fails on the old code: no `live_inputs_read`.
    #[test]
    fn inputs_read_gives_the_devices_current_values() {
        let (engine, dir) = behaviour_engine("live-inputs", KEY_LOOPBACK);
        start(&engine);
        assert!(engine.deliver(stick_guid(), INPUT_BUTTON, 1, 1));
        assert!(engine.deliver(stick_guid(), INPUT_AXIS, 1, 16384));
        assert!(engine.deliver(stick_guid(), INPUT_HAT, 1, 0));
        let read = engine.live_inputs_read("Test Stick").unwrap();
        assert_eq!(read["plugged"], json!(true));
        assert!(read["buttons"].as_array().unwrap().contains(&json!(1)));
        let axis = read["axes"]["1"].as_f64().unwrap();
        assert!((axis - 0.5).abs() < 0.05, "axis 1 reads {axis}");
        assert_eq!(read["hats"]["1"], json!([0, 1]));
        assert!(engine.deliver(stick_guid(), INPUT_BUTTON, 1, 0));
        let released = engine.live_inputs_read("Test Stick").unwrap();
        assert!(!released["buttons"].as_array().unwrap().contains(&json!(1)));
        assert_eq!(
            engine.live_inputs_read("No Such Stick").unwrap_err().code,
            Code::NotFound
        );
        engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// outputs.recent: off until the first call (nothing kept before it, and the first answer
    /// says it just switched on), then the vJoy write and the key the press made, in order,
    /// read on from `next`. Fails on the old code: no ring.
    #[test]
    fn recent_outputs_are_off_until_asked_then_kept_in_order() {
        let (engine, dir) = behaviour_engine("live-recent", KEY_LOOPBACK);
        start(&engine);
        assert!(!engine.vjoy_out.recent().is_on());
        assert!(engine.deliver(stick_guid(), INPUT_BUTTON, 1, 1));
        assert!(engine.deliver(stick_guid(), INPUT_BUTTON, 1, 0));
        let first = engine.live_recent_outputs(None, 200, &[], false);
        assert_eq!(first["enabled_now"], json!(true));
        assert_eq!(first["entries"], json!([]), "what came before was not kept");
        assert!(engine.deliver(stick_guid(), INPUT_BUTTON, 1, 1));
        let next = first["next"].as_u64().unwrap();
        let read = engine.live_recent_outputs(Some(next), 200, &[], false);
        assert_eq!(read["enabled_now"], json!(false));
        let entries = read["entries"].as_array().unwrap();
        let kinds: Vec<&str> = entries
            .iter()
            .map(|e| e["kind"].as_str().unwrap())
            .collect();
        assert!(kinds.contains(&"keyboard"), "{kinds:?}");
        assert!(kinds.contains(&"vjoy"), "{kinds:?}");
        let key = entries.iter().find(|e| e["kind"] == "keyboard").unwrap();
        assert_eq!(key["scan_code"], json!(37));
        assert_eq!(key["pressed"], json!(true));
        assert!(key.get("text").is_none(), "keys are never kept as text");
        let seqs: Vec<u64> = entries.iter().map(|e| e["seq"].as_u64().unwrap()).collect();
        assert!(seqs.windows(2).all(|w| w[0] < w[1]) && seqs[0] > next);
        // Read on from the end: nothing new; the kind filter narrows.
        let end = read["next"].as_u64().unwrap();
        let more = engine.live_recent_outputs(Some(end), 200, &[], false);
        assert_eq!(more["entries"], json!([]));
        let only = engine.live_recent_outputs(Some(next), 200, &["vjoy".to_owned()], false);
        assert!(only["entries"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["kind"] == "vjoy"));
        engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// outputs.held / outputs.release_all: the key a pressed button holds down is listed, one
    /// release lets it go (the sender is told), nothing is held after, and with no Run there
    /// is nothing to release. Fails on the old code: no such methods.
    #[test]
    fn held_keys_are_listed_and_released_through_the_input_thread() {
        let (engine, dir) = behaviour_engine("live-held", KEY_LOOPBACK);
        assert_eq!(engine.live_held().unwrap()["keys"], json!([]));
        assert_eq!(
            engine.live_release_all(false).unwrap()["released"],
            json!({"keys": 0, "mouse": 0})
        );
        start(&engine);
        assert!(engine.deliver(stick_guid(), INPUT_BUTTON, 1, 1));
        let held = engine.live_held().unwrap();
        let keys = held["keys"].as_array().unwrap();
        assert_eq!(keys.len(), 1, "{held}");
        assert_eq!(keys[0]["scan_code"], json!(37));
        let before = engine.sent.keys().as_array().map_or(0, Vec::len);
        let released = engine.live_release_all(false).unwrap();
        assert_eq!(released["released"], json!({"keys": 1, "mouse": 0}));
        assert_eq!(engine.live_held().unwrap()["keys"], json!([]));
        let sent = engine.sent.keys();
        let sent = sent.as_array().unwrap();
        assert_eq!(sent.len(), before + 1, "the key-up went out");
        assert_eq!(sent.last().unwrap()["pressed"], json!(false));
        engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// 13 S77: `outputs.held` answers the keys, mouse buttons AND vJoy buttons the Run holds
    /// down. Button 1 holds key 37, whose loopback holds vJoy 1 Button 2: both are listed
    /// (vJoy by device, as `vjoy.read` numbers them); with no Run, and once the key is let go,
    /// no vJoy button is. Fails on the old code: the answer had only `keys` and `mouse`.
    #[test]
    fn held_lists_the_vjoy_buttons_the_run_holds_down() {
        let (engine, dir) = behaviour_engine("live-held-vjoy", KEY_LOOPBACK);
        assert_eq!(engine.live_held().unwrap()["vjoy"], json!({}), "no Run");
        start(&engine);
        assert!(engine.deliver(stick_guid(), INPUT_BUTTON, 1, 1));
        engine.settle_keys();
        let held = engine.live_held().unwrap();
        assert_eq!(held["keys"].as_array().map(Vec::len), Some(1), "{held}");
        assert_eq!(held["vjoy"], json!({"1": [2]}), "{held}");
        assert!(engine.deliver(stick_guid(), INPUT_BUTTON, 1, 0));
        engine.settle_keys();
        let after = engine.live_held().unwrap();
        assert_eq!(after["keys"], json!([]), "{after}");
        assert_eq!(after["vjoy"], json!({}), "{after}");
        engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// The confirm rule: outside test mode `release_all` needs the flag; test mode does not.
    #[test]
    fn release_all_needs_confirm_outside_test_mode_only() {
        assert!(release_needs_confirm(false, false));
        assert!(!release_needs_confirm(false, true));
        assert!(!release_needs_confirm(true, false));
    }

    /// input.simulate: refused with no Run; with one, a simulated press runs the bindings (the
    /// key loopback sets vJoy button 2) without reaching the fake driver; a bad
    /// value or device is refused. Fails on the old code: no `live_simulate`.
    #[test]
    fn a_simulated_input_runs_the_bindings_without_the_driver() {
        let (engine, dir) = behaviour_engine("live-simulate", KEY_LOOPBACK);
        assert_eq!(
            simulate(&engine, "button", 1, json!(true))
                .unwrap_err()
                .code,
            Code::NotReady
        );
        start(&engine);
        let answer = simulate(&engine, "button", 1, json!(true)).unwrap();
        assert_eq!(answer["handled"], json!(true));
        assert_eq!(engine.vjoy_out.read()["1"]["buttons"], json!([2]));
        assert!(
            lock(&engine.moved).is_empty(),
            "it never reached the fake driver"
        );
        simulate(&engine, "button", 1, json!(false)).unwrap();
        assert_eq!(engine.vjoy_out.read()["1"]["buttons"], json!([]));
        let bad = simulate(&engine, "button", 1, json!(0.5)).unwrap_err();
        assert_eq!(bad.code, Code::BadArgs);
        assert!(bad.text.starts_with("input.simulate:"), "{}", bad.text);
        let mut args = Map::new();
        args.insert("device".into(), json!("Nobody"));
        args.insert("kind".into(), json!("button"));
        args.insert("id".into(), json!(1));
        args.insert("value".into(), json!(true));
        assert_eq!(
            engine.live_simulate(&args).unwrap_err().code,
            Code::NotFound
        );
        engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// run.pause / run.resume: while paused a press runs nothing; after the resume it does;
    /// with no Run both are refused. Fails on the old code: no `live_set_paused`.
    #[test]
    fn pause_stops_the_bindings_and_resume_brings_them_back() {
        let (engine, dir) = behaviour_engine("live-pause", KEY_LOOPBACK);
        assert_eq!(
            engine.live_set_paused(true).unwrap_err().code,
            Code::NotReady
        );
        start(&engine);
        assert_eq!(engine.live_set_paused(true).unwrap()["paused"], json!(true));
        assert!(engine.run_paused());
        assert!(engine.deliver(stick_guid(), INPUT_BUTTON, 1, 1));
        assert_eq!(engine.vjoy_out.read()["1"]["buttons"], json!([]));
        assert!(engine.deliver(stick_guid(), INPUT_BUTTON, 1, 0));
        assert_eq!(
            engine.live_set_paused(false).unwrap()["paused"],
            json!(false)
        );
        assert!(!engine.run_paused());
        assert!(engine.deliver(stick_guid(), INPUT_BUTTON, 1, 1));
        assert_eq!(engine.vjoy_out.read()["1"]["buttons"], json!([2]));
        engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }
}
