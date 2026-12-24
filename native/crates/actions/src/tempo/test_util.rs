//! Test support shared by the timed containers' tests (Tempo, Double Tap, Smart Toggle).

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use gremlin_core::clock::VirtualClock;
use gremlin_core::error::Result;
use gremlin_core::event::{Event, InputId, InputType, InputValue, ModeType, Value};
use gremlin_core::input_thread::InputThread;
use gremlin_core::output::{Outputs, Recorder, VJoyWrite, Write};
use gremlin_core::profile_xml::{read, Element, Profile};
use gremlin_core::sync::lock;
use gremlin_core::wiring::{
    property_text, Action, ActionContext, ActionFactory, BuildContext, Wiring,
};

pub const STICK: &str = "11111111-1111-4111-8111-111111111111";
const LONG: Duration = Duration::from_secs(5);
/// The step of the timed runs, in ms.
const EVERY_MS: u64 = 10;
/// A Foreign value reaches the stand-in vJoy action as button + this.
pub const FOREIGN: u32 = 100;

pub fn prop(name: &str, value: &str) -> String {
    format!("<property type=\"string\"><name>{name}</name><value>{value}</value></property>")
}

/// A library action; activation "disallowed" (as containers are saved) unless given.
pub fn action(id: &str, kind: &str, props: &[(&str, &str)], body: &str) -> String {
    let mut p: String = props.iter().map(|(n, v)| prop(n, v)).collect();
    if !props.iter().any(|(n, _)| *n == "activation-mode") {
        p.push_str(&prop("activation-mode", "disallowed"));
    }
    format!("<action id=\"{id}\" type=\"{kind}\">{body}{p}</action>")
}

/// `<tag><action-id>..</action-id>..</tag>`.
pub fn ids(tag: &str, ids: &[&str]) -> String {
    let inner: String = ids
        .iter()
        .map(|i| format!("<action-id>{i}</action-id>"))
        .collect();
    format!("<{tag}>{inner}</{tag}>")
}

pub fn root(id: &str, children: &[&str]) -> String {
    action(id, "root", &[], &ids("actions", children))
}

/// The stand-in for Map to vJoy (activation Both): vJoy 1 `button` follows the value.
pub fn vjoy(id: &str, button: u32) -> String {
    action(
        id,
        "vjoy",
        &[("button", &button.to_string()), ("activation-mode", "both")],
        "",
    )
}

pub const ONE_MODE: &str = "<mode>Default</mode>";

/// A profile: each (button, mode, root id) is a binding of a stick button.
pub fn profile(inputs: &[(u32, &str, &str)], library: &[String], modes: &str) -> Profile {
    let mut xml = String::from("<profile version=\"16\"><inputs>");
    for (button, mode, r) in inputs {
        xml.push_str(&format!(
            "<input><device-id>{STICK}</device-id><input-type>button</input-type>\
             <mode>{mode}</mode><input-id>{button}</input-id><action-configuration>\
             <root-action>{r}</root-action><behavior>button</behavior>\
             </action-configuration></input>"
        ));
    }
    xml.push_str("</inputs><library>");
    for a in library {
        xml.push_str(a);
    }
    xml.push_str(&format!("</library><modes>{modes}</modes></profile>"));
    read(&xml).unwrap()
}

struct VJoyButton(u32);

impl Action for VJoyButton {
    fn process(&mut self, _: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        let InputValue::Button(pressed) = value.current else {
            return false;
        };
        let offset = if value.mode_type() == ModeType::Foreign {
            FOREIGN
        } else {
            0
        };
        ctx.outputs
            .write_vjoy(1, VJoyWrite::Button(self.0 + offset, pressed))
    }
}

fn build_vjoy(e: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    let n = property_text(e, "button")
        .and_then(|t| t.parse().ok())
        .unwrap_or(0);
    Ok(Some(Box::new(VJoyButton(n))))
}

pub fn factory() -> ActionFactory {
    let mut f = ActionFactory::new();
    super::register(&mut f);
    crate::double_tap::register(&mut f);
    crate::smart_toggle::register(&mut f);
    crate::chain::register(&mut f);
    crate::change_mode::register(&mut f);
    f.register("vjoy", build_vjoy);
    f
}

pub fn build(p: &Profile) -> Result<Wiring> {
    Wiring::build(p, &factory())
}

/// A Run of `profile` on a started input thread under a virtual clock (the contract's
/// section 4), with vJoy writes recorded.
pub struct Run {
    pub w: Arc<Mutex<Wiring>>,
    pub clock: VirtualClock,
    thread: InputThread<u32>,
    rec: Recorder,
    down: BTreeSet<u32>,
    log: Vec<(u32, bool)>,
}

impl Run {
    pub fn new(p: &Profile) -> Self {
        let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::from_secs(100));
        let thread: InputThread<u32> = InputThread::new(Arc::new(clock.clone()));
        thread.start().unwrap();
        let mut w = build(p).unwrap();
        let (outputs, rec) = Outputs::recording();
        w.set_outputs(outputs);
        w.start("Default");
        let scope = w.run_scope().clone();
        let w = Arc::new(Mutex::new(w));
        scope.set_host(Arc::new(thread.clone()));
        let weak = Arc::downgrade(&w);
        scope.set_runner(Arc::new(move || {
            if let Some(w) = weak.upgrade() {
                lock(&w).run_due_timers();
            }
        }));
        let run = Self {
            w,
            clock,
            thread,
            rec,
            down: BTreeSet::new(),
            log: Vec::new(),
        };
        run.until_sleeping();
        run
    }

    fn until_sleeping(&self) {
        assert!(
            self.thread.wait_idle(LONG),
            "the input thread never went idle"
        );
    }

    fn event(button: u32, pressed: bool) -> Event {
        Event::new(
            InputType::JoystickButton,
            InputId::Index(button),
            STICK,
            InputValue::Button(pressed),
        )
    }

    pub fn press(&mut self, button: u32) {
        lock(&self.w).process_event(Self::event(button, true));
    }

    pub fn release(&mut self, button: u32) {
        lock(&self.w).process_event(Self::event(button, false));
    }

    pub fn tap(&mut self, button: u32) {
        self.press(button);
        self.release(button);
    }

    /// Program time moves on `ms`; due timers run on the input thread meanwhile.
    pub fn step(&mut self, ms: u64) {
        self.until_sleeping();
        self.clock.step(Duration::from_millis(ms));
    }

    fn pull(&mut self) {
        for write in self.rec.take() {
            let Write::VJoy(1, VJoyWrite::Button(b, p)) = write else {
                panic!("unexpected write {write:?}");
            };
            if p {
                self.down.insert(b);
            } else {
                self.down.remove(&b);
            }
            self.log.push((b, p));
        }
    }

    /// vJoy 1's pressed buttons.
    pub fn buttons(&mut self) -> Vec<u32> {
        self.pull();
        self.down.iter().copied().collect()
    }

    /// Every write since the last call, in order.
    pub fn writes(&mut self) -> Vec<(u32, bool)> {
        self.pull();
        std::mem::take(&mut self.log)
    }

    /// `timed.watch`: the buttons now and after each 10 ms step for `ms`, repeats left out.
    pub fn watch(&mut self, ms: u64) -> Vec<Vec<u32>> {
        let mut seen = vec![self.buttons()];
        for _ in 0..ms / EVERY_MS {
            self.step(EVERY_MS);
            let now = self.buttons();
            if seen.last() != Some(&now) {
                seen.push(now);
            }
        }
        seen
    }

    pub fn mode(&self) -> String {
        lock(&self.w).current_mode().to_owned()
    }

    pub fn pending_timers(&self) -> usize {
        lock(&self.w).run_scope().pending()
    }

    pub fn stop(&mut self) {
        lock(&self.w).stop();
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        lock(&self.w).stop();
        let _ = self.thread.stop(LONG);
    }
}

/// The wiring alone (no input thread: timers are not started), for the Foreign checks
/// the old unit tests made with the timer start patched out.
pub struct Plain {
    pub w: Wiring,
    rec: Recorder,
}

impl Plain {
    pub fn new(p: &Profile) -> Self {
        let mut w = build(p).unwrap();
        let (outputs, rec) = Outputs::recording();
        w.set_outputs(outputs);
        w.start("Default");
        Self { w, rec }
    }

    pub fn send(&mut self, button: u32, pressed: bool) {
        self.w.process_event(Run::event(button, pressed));
    }

    pub fn writes(&mut self) -> Vec<(u32, bool)> {
        self.rec
            .take()
            .into_iter()
            .map(|w| match w {
                Write::VJoy(1, VJoyWrite::Button(b, p)) => (b, p),
                other => panic!("unexpected write {other:?}"),
            })
            .collect()
    }
}

/// Modes for the Foreign checks: Default and the unrelated Other.
pub const TWO_MODES: &str = "<mode>Default</mode><mode>Other</mode>";

/// Button 9 switches to Other, button 8 back to Default (Change Mode, on press).
pub fn switchers() -> Vec<String> {
    let switch = |id: &str, target: &str| {
        action(
            id,
            "change-mode",
            &[("change-type", "Switch"), ("activation-mode", "press")],
            &format!("<target-mode>{}</target-mode>", prop("name", target)),
        )
    };
    vec![
        switch("to-other", "Other"),
        switch("to-default", "Default"),
        root("r-to-other", &["to-other"]),
        root("r-to-default", &["to-default"]),
    ]
}

/// The switcher bindings: 9 in Default, 8 in Other.
pub const SWITCH_INPUTS: [(u32, &str, &str); 2] =
    [(9, "Default", "r-to-other"), (8, "Other", "r-to-default")];
