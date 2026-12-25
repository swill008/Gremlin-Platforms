// SPDX-License-Identifier: GPL-3.0-only

//! The wiring itself: its tables and the entry points the app calls.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use super::actions::{Request, Requests};
use super::callbacks::{Callback, CallbackKind, MonitorBinding, MonitorTap, NoticeFn, StartRun};
use super::context::{same_binding, BoxIndex, ModeWatchKey, ModeWatcher};
use super::dispatch::AxisWindows;
use super::factory::ActionFactory;
use super::graph::build::{self, Shared};
use super::graph::{LeftOut, Reentry, RunBox};
use super::logical::LogicalDevice;
use super::modes::ModeStack;
use super::observe::{observers, BindingId, Observers};
use super::path_record::{PathRecord, RecordBoxes};
use super::state::{InputState, Inputs, NoInputState};
use super::virtual_buttons::VirtualButton;
use crate::error::Result;
use crate::event::{normalize_guid, Event, InputId, InputKey, InputType, InputValue, UUID_VIRTUAL};
use crate::flow::{BoxId, FlowGraph};
use crate::mode_notice::{self, ModeCause};
use crate::modules::TraceTap;
use crate::output::Outputs;
use crate::profile_xml::Profile;
use crate::run_scope::RunScope;
use crate::trace::{self, Tracer};

/// The Logical Device controls a send has come through, in order.
pub(super) type LdPath = Vec<(InputType, u32)>;

pub(super) type Table = HashMap<String, HashMap<InputKey, usize>>;

/// How many rounds of fire-at-Stop timers Stop runs. A timer one of them sets is fired in
/// the next round (a pulse release that reaches a release-activated Tempo starts a pulse of
/// its own); a profile chains a few at most. What is still set after the last round is
/// cancelled, not run (logged).
pub(super) const STOP_FIRE_ROUNDS: usize = 16;

/// Whose observers a wiring reports to: the Run's program-wide registry ([`observers`]), or
/// one of its own (a test; Preview in stage 3), so an observer added to one never hears the
/// other (06 S201).
pub enum ObserverSet {
    Run,
    Own(Arc<Observers>),
}

impl ObserverSet {
    pub fn get(&self) -> &Observers {
        match self {
            Self::Run => observers(),
            Self::Own(own) => own,
        }
    }
}

/// A profile's bindings at run time and the dispatch of input events to them.
pub struct Wiring {
    pub(super) dispatch: Dispatch,
    pub(super) outputs: Outputs,
}

/// Everything but the outputs, so an action's context can hold both at once.
pub(super) struct Dispatch {
    /// The binding starts and the axes and hats used as buttons.
    pub(super) callbacks: Vec<Callback>,
    /// One run object for each box (16 S10, 06 S198), by [`BoxIndex`].
    pub(super) boxes: Vec<RunBox>,
    pub(super) box_index: HashMap<BoxId, BoxIndex>,
    /// The profile's boxes and connections (the way to a box, 16 S39).
    pub(super) graph: FlowGraph,
    /// The boxes left out of the Run (16 S26, 05 S99).
    pub(super) left_out: Vec<LeftOut>,
    /// What the reason record names of the boxes and starts (06 S196), built with the Run.
    pub(super) record_boxes: RecordBoxes,
    pub(super) observers: ObserverSet,
    /// A start's release that reaches these boxes while paused: a Hold loop's (16 S39).
    pub(super) held_releases: HashMap<usize, HashSet<BoxIndex>>,
    /// A reason record is being built: the boxes' runs are noted (06 S196).
    pub(super) recording: bool,
    /// While a record is built: the first value the box running now sent on, as its step's
    /// value out (an axis value, or None for a button or hat; 16 S110). None while it sent
    /// nothing.
    pub(super) sent: Option<Option<f64>>,
    /// Each path observer's axis rate window (06 S203).
    pub(super) axis_windows: AxisWindows,
    /// Callback lists; a mode that inherits an input shares its parent's list.
    pub(super) lists: Vec<Vec<usize>>,
    /// Mode -> input -> list, after inheritance (`EventHandler.callbacks`).
    pub(super) lookup: Table,
    pub(super) modes: ModeStack,
    pub(super) active: bool,
    /// Per input, the bindings waiting for the ending event, with their mode (06 S38).
    pub(super) pending: HashMap<InputKey, Vec<(String, usize)>>,
    pub(super) requests: Requests,
    /// The mode changes not yet drained, in order (04 S101).
    pub(super) mode_changes: Vec<mode_notice::ModeChange>,
    /// The cause the next mode request carries ([`Request::Cause`]).
    pub(super) pending_cause: Option<ModeCause>,
    pub(super) run_scope: RunScope,
    /// Logical Device sends under way, one inside another (the loop guard's hops).
    pub(super) ld_path: LdPath,
    /// The controls whose loop has been reported this Run (`log_once`'s keys).
    pub(super) ld_loop_told: HashSet<(InputType, u32)>,
    /// The loop notice was shown this Run (`logical_loop._told`; reset at Run start and Stop).
    pub(super) ld_notified: bool,
    /// Where the app wants the "Logical Device Loop" notice (title, text).
    pub(super) notice: Option<NoticeFn>,
    /// Where the app wants an error box (title, details).
    pub(super) error: Option<NoticeFn>,
    pub(super) reentered: Vec<Reentry>,
    pub(super) inputs: Inputs,
    pub(super) logical: LogicalDevice,
    /// `ModeChangeActions`: called at each mode change, in the order they were made.
    pub(super) mode_watchers: Vec<(ModeWatchKey, ModeWatcher)>,
    /// Load Profile requests the app has not taken yet.
    pub(super) profile_loads: Vec<String>,
    /// The Input Monitor's tap (the app sets it).
    pub(super) monitor: Option<Arc<dyn MonitorTap>>,
    /// The tracer the Timing probes use (none: the program's own).
    pub(super) tracer: Option<Tracer>,
    /// The tracer and control names for the WIRING line and the current input (the app sets
    /// the module layer's; none: the program's own tracer).
    pub(super) trace_tap: TraceTap,
    /// Each callback's binding (an axis or hat used as a button: both its callbacks).
    pub(super) binding_ids: Vec<BindingId>,
    /// Device id -> the profile's name for it.
    pub(super) device_names: HashMap<String, String>,
    /// The Path row's last line per axis (the axis rate limit, 01 S148).
    pub(super) path_axis_last: HashMap<(trace::DeviceKey, u32), Duration>,
}

impl Wiring {
    #[cfg(any(test, feature = "test-rules"))]
    /// TEST-RULES: what is still held (keys, mouse buttons) and the temporary modes still on
    /// the mode stack.
    pub fn rules_state(&self) -> (Vec<String>, Vec<String>, Vec<String>) {
        let (keys, buttons) = self.outputs.rules_held();
        let temporary = self
            .dispatch
            .modes
            .stack()
            .iter()
            .filter(|m| m.is_temporary)
            .map(|m| m.name.clone())
            .collect();
        (keys, buttons, temporary)
    }

    /// Builds every box and binding start of `profile` (`CodeRunner._setup_profile`) and the
    /// lookup with mode inheritance (`EventHandler.build_event_lookup`), for the Run's observers.
    pub fn build(profile: &Profile, factory: &ActionFactory) -> Result<Self> {
        Self::build_with_logical_device(profile, factory, LogicalDevice::default())
    }

    /// [`Wiring::build`] with the Logical Device's controls (the app's module file).
    pub fn build_with_logical_device(
        profile: &Profile,
        factory: &ActionFactory,
        logical: LogicalDevice,
    ) -> Result<Self> {
        Self::build_with_observers(profile, factory, logical, ObserverSet::Run)
    }

    /// [`Wiring::build_with_logical_device`] reporting to `observers` (06 S201).
    pub fn build_with_observers(
        profile: &Profile,
        factory: &ActionFactory,
        logical: LogicalDevice,
        observers: ObserverSet,
    ) -> Result<Self> {
        let requests = Requests::default();
        let mut callbacks: Vec<Callback> = Vec::new();
        let mut binding_ids: Vec<BindingId> = Vec::new();
        let mut lists: Vec<Vec<usize>> = Vec::new();
        let mut own: Table = HashMap::new();
        let next_virtual = Cell::new(1u32);
        let slots = RefCell::new(HashMap::new());
        let shared = Shared {
            profile,
            factory,
            requests: requests.clone(),
            logical: &logical,
            next_virtual: &next_virtual,
            slots: &slots,
        };
        if !factory.build_hooks.is_empty() {
            let ctx = shared.context(String::new(), None, InputType::Keyboard);
            for hook in &factory.build_hooks {
                hook(&ctx);
            }
        }
        let built = build::build(&shared)?;
        let mut add = |callbacks: &mut Vec<Callback>,
                       ids: &mut Vec<BindingId>,
                       id: &BindingId,
                       mode: &str,
                       key: InputKey,
                       cb: Callback| {
            callbacks.push(cb);
            ids.push(id.clone());
            let index = callbacks.len() - 1;
            let modes = own.entry(mode.to_owned()).or_default();
            match modes.get(&key) {
                Some(&list) => lists[list].push(index),
                None => {
                    lists.push(vec![index]);
                    modes.insert(key, lists.len() - 1);
                }
            }
            index
        };
        for start in built.starts {
            let run = Callback {
                kind: CallbackKind::Start(StartRun {
                    start: start.start,
                    links: start.links,
                    reach: start.reach,
                    cut: start.cut,
                }),
                paused_path: Arc::clone(&start.paused_path),
                monitor: MonitorBinding::Actions(start.monitor),
            };
            let Some(element) = &start.virtual_button else {
                add(
                    &mut callbacks,
                    &mut binding_ids,
                    &start.id,
                    &start.mode,
                    start.key,
                    run,
                );
                continue;
            };
            let button = VirtualButton::from_element(start.input_type, element)?;
            let identifier = InputId::Index(next_virtual.get());
            next_virtual.set(next_virtual.get() + 1);
            let mut template = Event::new(
                InputType::VirtualButton,
                identifier,
                UUID_VIRTUAL,
                InputValue::Button(false),
            );
            template.mode = start.mode.clone();
            let virtual_key = template.key();
            let started = add(
                &mut callbacks,
                &mut binding_ids,
                &start.id,
                &start.mode,
                virtual_key,
                run,
            );
            add(
                &mut callbacks,
                &mut binding_ids,
                &start.id,
                &start.mode,
                start.key,
                Callback {
                    kind: CallbackKind::Virtual {
                        button,
                        template,
                        start: started,
                    },
                    paused_path: start.paused_path,
                    monitor: MonitorBinding::Script,
                },
            );
        }

        let mut lookup = own.clone();
        for mode in &profile.modes {
            let chain = profile.mode_chain(&mode.name);
            let entry = lookup.entry(mode.name.clone()).or_default();
            for ancestor in chain.iter().skip(1) {
                if let Some(inherited) = own.get(*ancestor) {
                    for (key, list) in inherited {
                        entry.entry(key.clone()).or_insert(*list);
                    }
                }
            }
        }
        let known = profile.modes.iter().map(|m| m.name.clone()).collect();
        let device_names = run_device_names(profile, factory);
        let record_boxes = RecordBoxes::of(profile, &built.left_out);
        Ok(Self {
            dispatch: Dispatch {
                callbacks,
                boxes: built.boxes,
                box_index: built.index,
                graph: built.graph,
                left_out: built.left_out,
                record_boxes,
                observers,
                held_releases: HashMap::new(),
                recording: false,
                sent: None,
                axis_windows: HashMap::new(),
                lists,
                lookup,
                modes: ModeStack::new(known),
                active: true,
                pending: HashMap::new(),
                requests,
                mode_changes: Vec::new(),
                pending_cause: None,
                run_scope: RunScope::new(),
                ld_path: Vec::new(),
                ld_loop_told: HashSet::new(),
                ld_notified: false,
                notice: None,
                error: None,
                reentered: Vec::new(),
                inputs: Inputs {
                    app: Box::new(NoInputState),
                    logical: logical.clone(),
                },
                logical,
                mode_watchers: Vec::new(),
                profile_loads: Vec::new(),
                monitor: None,
                tracer: None,
                trace_tap: TraceTap::default(),
                binding_ids,
                device_names,
                path_axis_last: HashMap::new(),
            },
            outputs: Outputs::default(),
        })
    }

    /// Run start in `mode`: a fresh mode stack, nothing pending.
    pub fn start(&mut self, mode: &str) {
        let d = &mut self.dispatch;
        d.pending.clear();
        d.reentered.clear();
        d.requests.take();
        d.pending_cause = None;
        d.profile_loads.clear();
        d.ld_loop_told.clear();
        d.ld_notified = false;
        d.mode_watchers.clear();
        d.path_axis_last.clear();
        d.held_releases.clear();
        d.axis_windows.clear();
        d.run_scope.begin();
        self.outputs.set_running(true);
        if d.modes.start_run(mode) {
            // Run start: no previous mode and no cause, so no pill (04 S102).
            d.note_mode_change(String::new(), None);
        }
    }

    /// Stop (`run_scope.stop` stages): nothing pending, Run timers cancelled and the
    /// fire-at-Stop ones run, every action reset, held keys and buttons released, temporary
    /// modes end. What the fired timers send on reaches the outputs (a pulse's release lets
    /// go); what they request or send to the Logical Device is dropped (input is already cut).
    /// A timer set while they run is cancelled, or fired in the next round, before the boxes
    /// are reset: none outlives the Run ([`STOP_FIRE_ROUNDS`]).
    pub fn stop(&mut self) {
        let d = &mut self.dispatch;
        d.pending.clear();
        d.ld_notified = false;
        // The listener goes before Stop's own mode change (`ModeChangeActions().reset()`).
        d.mode_watchers.clear();
        let mut round = 0;
        loop {
            let fire = d.run_scope.stop();
            if fire.is_empty() {
                break;
            }
            round += 1;
            if round > STOP_FIRE_ROUNDS {
                // `stop` has cancelled them; dropping them here means they never run.
                log::warn!(
                    target: "system",
                    "Stop: {} timers still set after {STOP_FIRE_ROUNDS} rounds were cancelled",
                    fire.len()
                );
                break;
            }
            for f in fire {
                d.run_timer(&mut self.outputs, f, false);
            }
        }
        d.requests.take();
        d.pending_cause = None;
        d.reentered.clear();
        d.held_releases.clear();
        // Every box at rest; no Wait loop goes on (16 S36).
        d.reset_boxes();
        self.outputs.release_held();
        self.outputs.set_running(false);
        d.profile_loads.clear();
        d.logical.reset_values();
        let before = d.modes.current().to_owned();
        if d.modes.end_run() {
            d.note_mode_change(before, None);
        }
        d.path_axis_last.clear();
        d.axis_windows.clear();
        d.observers.get().each(|o| o.run_stopped());
    }

    /// The observers this wiring reports to (06 S201).
    pub fn observers(&self) -> &Observers {
        self.dispatch.observers.get()
    }

    /// The boxes the Run leaves out, and why (16 S26, 05 S99).
    pub fn left_out(&self) -> &[LeftOut] {
        &self.dispatch.left_out
    }

    /// `binding.explain` (13 S147): whether `control` ("button 3") of `device` (its id or the
    /// profile's name for it) would run each binding now at `value`, and what stops the
    /// others; runs nothing (the record the Path row writes, 06 S196). An unknown device or
    /// control is an error.
    pub fn explain(
        &self,
        device: &str,
        control: &str,
        value: Option<f64>,
    ) -> std::result::Result<PathRecord, String> {
        self.dispatch.explain(device, control, value)
    }

    /// Every binding of the profile once, in the profile's order (`bindings.stats`'s list of
    /// the bindings that never ran, 06 S197).
    pub fn binding_ids(&self) -> Vec<BindingId> {
        let mut seen = HashSet::new();
        self.dispatch
            .binding_ids
            .iter()
            .filter(|id| seen.insert(*id))
            .cloned()
            .collect()
    }

    /// The outputs actions write to (the app sets the real ones before the Run).
    pub fn set_outputs(&mut self, outputs: Outputs) {
        self.outputs = outputs;
    }

    pub fn outputs(&self) -> &Outputs {
        &self.outputs
    }

    /// Lets go of every key and mouse button the Run still holds down, last pressed first
    /// (`Outputs::release_held`, what Stop does); returns how many keys and buttons there were.
    /// vJoy buttons and axes are not held state: Stop puts them at rest.
    pub fn release_held(&mut self) -> (usize, usize) {
        let held = (
            self.outputs.held_keys().len(),
            self.outputs.held_mouse().len(),
        );
        self.outputs.release_held();
        held
    }

    /// Where the "Logical Device Loop" notice goes (a title
    /// and a text), once per Run. Without one it is only logged.
    pub fn set_notice_sink(&mut self, sink: NoticeFn) {
        self.dispatch.notice = Some(sink);
    }

    /// Where an error box's title and details go (a failing vJoy driver).
    pub fn set_error_sink(&mut self, sink: NoticeFn) {
        self.dispatch.error = Some(sink);
    }

    /// Where each processed event and its matching bindings go while the Input Monitor is on.
    pub fn set_monitor(&mut self, tap: Arc<dyn MonitorTap>) {
        self.dispatch.monitor = Some(tap);
    }

    /// The tracer whose Timing probes this wiring feeds (tests; the program's own by default).
    pub fn set_tracer(&mut self, tracer: Tracer) {
        self.dispatch.tracer = Some(tracer);
    }

    /// Where the Trace tab's WIRING line and current input come from (the module layer's
    /// tracer and control names; 02 S95).
    pub fn set_trace_tap(&mut self, tap: TraceTap) {
        self.dispatch.trace_tap = tap;
    }

    /// What actions read of other inputs and outputs (the app sets the real one).
    pub fn set_input_state(&mut self, inputs: Box<dyn InputState>) {
        self.dispatch.inputs.app = inputs;
    }

    pub fn logical_device(&self) -> &LogicalDevice {
        &self.dispatch.logical
    }

    /// The profile files Load Profile asked for since the last call, in order. The app
    /// hands the first to the main thread (Stop, open, Run: `profile_switch.run_profile`);
    /// that Stop ends this Run, so the rest is dropped.
    pub fn take_profile_loads(&mut self) -> Vec<String> {
        std::mem::take(&mut self.dispatch.profile_loads)
    }

    /// The Run's timers; the app sets its host and runner.
    pub fn run_scope(&self) -> &RunScope {
        &self.dispatch.run_scope
    }

    /// Runs the Run timers that are due, in the order they fell due; each one's requests
    /// follow it, as a binding's do, and its Logical Device sends run inside it. Call on the
    /// input thread.
    pub fn run_due_timers(&mut self) {
        let d = &mut self.dispatch;
        for f in d.run_scope.take_due() {
            d.run_timer(&mut self.outputs, f, true);
            d.apply_requests(&mut self.outputs);
        }
    }

    pub fn modes(&self) -> &ModeStack {
        &self.dispatch.modes
    }

    pub fn current_mode(&self) -> &str {
        self.dispatch.modes.current()
    }

    /// The handle actions push requests into.
    pub fn requests(&self) -> Requests {
        self.dispatch.requests.clone()
    }

    /// The modes changed to since the last call, in order.
    /// How many mode changes wait for `drain_mode_changes`.
    pub fn pending_mode_changes(&self) -> usize {
        self.dispatch.mode_changes.len()
    }

    pub fn drain_mode_changes(&mut self) -> Vec<mode_notice::ModeChange> {
        std::mem::take(&mut self.dispatch.mode_changes)
    }

    pub fn is_active(&self) -> bool {
        self.dispatch.active
    }

    /// Pause (false) or resume (true): while paused a press runs only the way to a box that
    /// keeps running (16 S40).
    pub fn set_active(&mut self, active: bool) {
        self.dispatch.set_active(&mut self.outputs, active);
    }

    /// Whether both modes route `key` to the same binding (06 S88, `is_same_binding`).
    pub fn is_same_binding(&self, key: &InputKey, old_mode: &str, new_mode: &str) -> bool {
        same_binding(&self.dispatch.lookup, key, old_mode, new_mode)
    }

    /// Applies one request now (as an action's request is after its binding runs). A mode
    /// change it makes has no cause unless a [`Request::Cause`] came first.
    pub fn apply(&mut self, request: Request) {
        self.dispatch.apply(&mut self.outputs, request);
    }

    /// Applies one mode request with its cause (the Mode box during a Run gives
    /// [`ModeCause::ModeList`], 04 S102).
    pub fn apply_with_cause(&mut self, request: Request, cause: ModeCause) {
        self.dispatch
            .apply(&mut self.outputs, Request::Cause(cause));
        self.dispatch.apply(&mut self.outputs, request);
    }

    /// A stick was unplugged (05 S105): every binding of the current mode with a Merge Axis or
    /// Dual Axis Deadzone box that reads it works its output out again, as the event of the
    /// binding's own axis (the input state already reads the stick's axes centred); only the
    /// reading boxes run, nothing else the binding reaches. An axis used as a button that is
    /// pressed on this stick has its vJoy button holds forgotten (02 S28).
    pub fn centre_readers(&mut self, device_guid: &str) {
        self.dispatch.centre_readers(&mut self.outputs, device_guid);
    }

    /// Dispatches one event (`EventHandler.process_event`): the pending bindings of an
    /// earlier mode get it first as Foreign, then the current mode's bindings as Native.
    pub fn process_event(&mut self, event: Event) {
        // Timing probes (01 S179): dispatch start (t2), wiring start (t3), actions done (t4);
        // one atomic load when off.
        let timing = {
            let tracer = self
                .dispatch
                .tracer
                .as_ref()
                .unwrap_or_else(|| trace::global());
            tracer.timing_fast().then(|| tracer.clone())
        };
        if let Some(tracer) = &timing {
            tracer.timing_dispatch(&event);
            tracer.timing_begin(&event);
        }
        // Run observers (06 S196): one check while none is added.
        if self.dispatch.observers.get().active() {
            if let Some(seen) = self.dispatch.seen(&event) {
                self.dispatch.observers.get().each(|o| o.event(&seen));
            }
        }
        self.dispatch.process_event(&mut self.outputs, event);
        if let Some(tracer) = &timing {
            tracer.timing_end();
        }
    }
}

/// The device names the Run is given when it is built (06 S196): each device the profile lists
/// or binds, named by the factory's namer (the program's one naming rule; the profile's stored
/// name when the app set none), so PATH lines and `binding.explain` know a device by the name
/// the screens show. A device the profile only binds, with no name, keeps its id as its label.
fn run_device_names(profile: &Profile, factory: &ActionFactory) -> HashMap<String, String> {
    let listed = profile.devices.iter().map(|d| (&d.device_id, true));
    let bound = profile.inputs.iter().map(|i| (&i.device_id, false));
    let mut names = HashMap::new();
    for (id, is_listed) in listed.chain(bound) {
        let guid = normalize_guid(id);
        if names.contains_key(&guid) {
            continue;
        }
        let held = profile
            .devices
            .iter()
            .find(|d| normalize_guid(&d.device_id) == guid)
            .map_or("", |d| d.device_name.as_str());
        let name = factory.device_name(&guid, held);
        if is_listed || !name.trim().is_empty() {
            names.insert(guid, name);
        }
    }
    names
}
