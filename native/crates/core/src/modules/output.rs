// SPDX-License-Identifier: GPL-3.0-only

//! The output module: vJoy claims, opening and holding devices, the keep-alive timer, Xbox pads.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::claims::{guid_key, Claim, Kind};
use super::files::{read_modules, Module};
use super::names::{
    is_gremlin_xbox_name, vjoy_id_from_name, xbox_output_enabled, xbox_pad_name, xbox_pad_of,
};
use super::notices::{Notice, NoticeSink, TraceTap};
use crate::clock::Clock;
use crate::event::{HatDirection, InputValue};
use crate::output::{ButtonHolds, VJoyWrite, ValueHolds, XboxTarget, XboxValue};
use crate::run_scope::{ActionTimer, RunScope};
use crate::sync::lock;

// ---- The output module ---------------------------------------------------------------------

/// Why a vJoy device didn't open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpenError {
    /// Another program holds it.
    Busy(String),
    Failed(String),
}

/// vJoy devices as the output module drives them (the app implements it over
/// `drivers::vjoy_output::VJoyOutput`).
pub trait VJoyDevices: Send + Sync {
    /// The driver lists (has set up) device `vjoy_id` now (`vjoy.device_exists`).
    fn listed(&self, vjoy_id: u32) -> bool;
    /// The program's device list has this vJoy as an output
    /// (`device_initialization.output_vjoy_devices`, what `registry.resolve_vjoy_id`
    /// reads); the driver can have turned it off since (`listed`). Default: `listed`.
    fn in_device_list(&self, vjoy_id: u32) -> bool {
        self.listed(vjoy_id)
    }
    /// The vJoy number of the device with this id, when it is a vJoy device.
    fn vjoy_of_guid(&self, guid: &str) -> Option<u32>;
    /// The driver's device list, read once (`vjoy.ids`). A claims refresh reads it once and
    /// resolves every module over that list with `vjoy_of_guid_in` and `in_device_list_among`.
    fn listed_ids(&self) -> Vec<u32>;
    /// `vjoy_of_guid` over a list read already by `listed_ids`: no driver read.
    fn vjoy_of_guid_in(&self, ids: &[u32], guid: &str) -> Option<u32>;
    /// `in_device_list` over a list read already by `listed_ids`. Default: the list has it.
    fn in_device_list_among(&self, ids: &[u32], vjoy_id: u32) -> bool {
        ids.contains(&vjoy_id)
    }
    /// Takes the device for the program, at rest.
    fn acquire(&self, vjoy_id: u32) -> Result<(), OpenError>;
    /// Puts the device at rest and gives it back.
    fn relinquish(&self, vjoy_id: u32);
    /// The held device has this control (`output._has`).
    fn has(&self, vjoy_id: u32, kind: Kind, id: u32) -> bool;
    fn write(&self, vjoy_id: u32, write: VJoyWrite) -> Result<(), String>;
    /// What the held device's control holds now.
    fn value(&self, vjoy_id: u32, kind: Kind, id: u32) -> Option<InputValue>;
    /// Another program holds the device: its status is busy and the owner isn't this
    /// process (`vjoy.held_by_another_program`).
    fn held_elsewhere(&self, _vjoy_id: u32) -> bool {
        false
    }
    /// Sends what the device holds again (the keep-alive, `VJoy.reset`).
    fn refresh(&self, vjoy_id: u32) -> Result<(), String>;
    /// The vJoy driver is installed and running (`output.vjoy_driver_found`). A vJoy the
    /// driver doesn't list is called "not available" only while it is (`output._open_vjoy`);
    /// without the driver the open is tried and its failure said.
    fn driver_found(&self) -> bool {
        true
    }
    /// The id of the axis at this place in the device's axis list (1 = the first axis),
    /// `None` when it has none (`dev.is_axis_valid(linear_index=)`, `dev.axis_id`): axes
    /// can be sparse (1, 2, 6). Asked only for a held device.
    fn axis_at(&self, _vjoy_id: u32, _linear_index: u32) -> Option<u32> {
        None
    }
    /// The program still owns the device it holds (`VJoy.is_owned`); false when another
    /// program took it.
    fn owned(&self, _vjoy_id: u32) -> bool {
        true
    }
}

/// Xbox 360 pads (the app implements it over `drivers::xbox_output::XboxOutput` and
/// `drivers::xbox_pad`). No claims: every control passes.
pub trait XboxPads: Send + Sync {
    /// Sets one control of the pad, plugging it in first when needed (`XboxPad.apply`).
    fn apply(&self, pad_id: u32, target: XboxTarget, value: XboxValue) -> Result<(), String>;
    /// The pads plugged in now.
    fn plugged(&self) -> Vec<u32>;
    /// The 0-based XInput user index the bus gave a plugged pad; `None` when the pad is not
    /// plugged in or the bus has none for it (`XboxPad.user_index`). Never plugs a pad in.
    fn user_index(&self, pad_id: u32) -> Option<u32>;
    /// Unplugs every pad.
    fn remove_all(&self);
    /// Unplugs one pad; nothing when it isn't plugged in.
    fn remove(&self, pad: u8);
}

/// What a vJoy write came to (the trace's words, `output._write_vjoy`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WriteOutcome {
    Written,
    NotRunning,
    NotClaimed,
    /// The device is turned off, or has no such control.
    Missing(String),
    Failed(String),
}

#[derive(Default)]
pub(super) struct OutputState {
    claims_at: Option<Duration>,
    vjoy_claims: BTreeMap<u32, Claim>,
    pub(super) vjoy_names: BTreeMap<u32, String>,
    /// The output module that drives each vJoy device (`output._vjoy_modules`).
    vjoy_modules: BTreeMap<u32, Module>,
    /// Each pad with its own Xbox output module, and that module's name (the first one
    /// read for the pad, `output._xbox_modules`).
    xbox_pads: BTreeMap<u32, String>,
    /// Xbox Setup's Xbox output switch is off (03 S161): nothing is sent to any pad.
    xbox_off: bool,
    pub(super) sending: bool,
    pub(super) keep_alive_on: bool,
    pub(super) scope: Option<RunScope>,
    pub(super) held: BTreeSet<u32>,
    pub(super) last_active: BTreeMap<u32, Duration>,
    pub(super) failed_at: BTreeMap<u32, Duration>,
    pub(super) vjoy_off: BTreeSet<u32>,
    pub(super) told_busy: BTreeSet<u32>,
    pub(super) blocked: HashSet<String>,
    pub(super) next_token: u64,
    pub(super) keep_alive: BTreeMap<u32, (u64, ActionTimer)>,
    last_write_at: Option<Duration>,
    /// Who holds each vJoy button through Map to vJoy.
    pub(super) holds: ButtonHolds,
    /// Who holds each vJoy hat direction and axis end through Map to vJoy from a button
    /// (05 S185, S186).
    pub(super) values: ValueHolds,
    /// Why a vJoy device couldn't be opened; not for one another program uses or one the
    /// driver doesn't list. Empty while the driver works.
    pub(super) open_failed: BTreeMap<u32, String>,
    /// Buttons and hats pressed since the viewer last read, per vJoy (`vjoy_taps`).
    pub(super) taps: BTreeMap<u32, Taps>,
}

/// "Pressed since last read" marks of one vJoy: a fixed bitmap, no allocation per write
/// (D-02-VIEWER-QUICK-TAP). Bit n-1 is button n (1..=128) or hat n (1..=32).
#[derive(Default, Clone, Copy)]
pub(super) struct Taps {
    pub(super) buttons: u128,
    pub(super) hats: u32,
}

impl Taps {
    pub(super) fn mark(&mut self, write: VJoyWrite) {
        match write {
            VJoyWrite::Button(n @ 1..=128, true) => self.buttons |= 1u128 << (n - 1),
            VJoyWrite::Hat(n @ 1..=32, d) if d != HatDirection::Center => {
                self.hats |= 1u32 << (n - 1);
            }
            _ => {}
        }
    }
}

/// The output module: actions write through it (it is the
/// [`VJoyWriter`] and [`XboxWriter`] the app hands to `Outputs`), it reaches the drivers.
/// Clones share it.
#[derive(Clone)]
pub struct OutputModule {
    pub(super) vjoy: Arc<dyn VJoyDevices>,
    pub(super) xbox: Arc<dyn XboxPads>,
    pub(super) clock: Arc<dyn Clock>,
    pub(super) folder: PathBuf,
    pub(super) state: Arc<Mutex<OutputState>>,
    pub(super) notices: Arc<Mutex<Option<NoticeSink>>>,
    pub(super) tap: TraceTap,
}

impl OutputModule {
    /// The module files are read from `modules_folder`.
    pub fn new(
        vjoy: Arc<dyn VJoyDevices>,
        xbox: Arc<dyn XboxPads>,
        clock: Arc<dyn Clock>,
        modules_folder: &Path,
    ) -> Self {
        Self {
            vjoy,
            xbox,
            clock,
            folder: modules_folder.to_path_buf(),
            state: Arc::default(),
            notices: Arc::default(),
            tap: TraceTap::default(),
        }
    }

    /// Where the busy-vJoy and can't-send notices go (none: they are dropped).
    pub fn set_notice_sink(&self, sink: NoticeSink) {
        *lock(&self.notices) = Some(sink);
    }

    /// The tracer and control names for the OUTPUT and keep-alive lines.
    pub fn trace_tap(&self) -> &TraceTap {
        &self.tap
    }

    pub(super) fn notify(&self, notice: &Notice) {
        let sink = lock(&self.notices).clone();
        if let Some(sink) = sink {
            sink(notice);
        }
    }

    /// `output.notify_cant_send`: what can't be sent may have changed. The claim cache is
    /// dropped (readers see the new claims) and [`Notice::CantSendChanged`] goes out.
    pub fn notify_cant_send(&self) {
        lock(&self.state).claims_at = None;
        self.notify(&Notice::CantSendChanged);
    }

    /// The Keep vJoy devices awake option (`global/vjoy/keep-alive`, off by default); read
    /// when a device is opened, so a change applies at the next Run start.
    pub fn set_keep_alive(&self, on: bool) {
        lock(&self.state).keep_alive_on = on;
    }

    pub(super) fn now(&self) -> Duration {
        self.clock.monotonic()
    }

    pub(super) fn log_once(state: &mut OutputState, key: String, message: &str) {
        if state.blocked.insert(key) {
            log::warn!(target: "system", "{message}");
        }
    }

    /// Reads every output module again now (`output.refresh`): on activation and after a
    /// save; a module file saved or deleted may change what can't be sent, so the notice
    /// goes out too.
    pub fn refresh(&self) {
        self.refresh_claims();
        self.notify_cant_send();
    }

    /// `output._refresh_claims(force=True)`.
    fn refresh_claims(&self) {
        let modules = read_modules(&self.folder);
        let mut claims = BTreeMap::new();
        let mut names = BTreeMap::new();
        let mut vjoy_modules = BTreeMap::new();
        let mut pads = BTreeMap::new();
        // The vJoy list is read at most once for this refresh (when a module needs it) and
        // every module resolves over it; it is dropped with the refresh.
        let listed = std::cell::OnceCell::new();
        for module in modules.iter().filter(|m| m.is_output()) {
            if is_gremlin_xbox_name(&module.name) {
                pads.entry(xbox_pad_of(&module.name))
                    .or_insert_with(|| module.name.clone());
                continue;
            }
            let vjoy_id = self.resolve_vjoy_id(&module.name, &module.bound_guid, &listed);
            if vjoy_id != 0 && !claims.contains_key(&vjoy_id) {
                claims.insert(vjoy_id, module.claim.clone());
                names.insert(vjoy_id, module.name.clone());
                vjoy_modules.insert(vjoy_id, module.clone());
            }
        }
        let xbox_off = !xbox_output_enabled(&self.folder);
        let pad_count = pad_count(&pads);
        let now = self.now();
        {
            let mut state = lock(&self.state);
            state.vjoy_claims = claims;
            state.vjoy_names = names;
            state.vjoy_modules = vjoy_modules;
            state.xbox_pads = pads;
            state.xbox_off = xbox_off;
            state.claims_at = Some(now);
        }
        self.unplug_pads_not_on(xbox_off, pad_count);
    }

    /// Unplugs at once, also during a Run, every pad no longer sent to: all of them while
    /// Xbox output is off (03 S161), else those above the number of pads (S142). Unplugging
    /// counts as a write (12 S42), as at Stop.
    fn unplug_pads_not_on(&self, xbox_off: bool, pad_count: u32) {
        let gone: Vec<u32> = self
            .xbox
            .plugged()
            .into_iter()
            .filter(|&pad| xbox_off || pad > pad_count)
            .collect();
        if gone.is_empty() {
            return;
        }
        if xbox_off {
            self.xbox.remove_all();
        } else {
            for pad in gone.iter().filter_map(|&pad| u8::try_from(pad).ok()) {
                self.xbox.remove(pad);
            }
        }
        self.note_write(&mut lock(&self.state));
    }

    fn refresh_if_old(&self) {
        let at = lock(&self.state).claims_at;
        if at.is_none_or(|at| self.now().saturating_sub(at) >= CLAIM_TTL) {
            self.refresh_claims();
        }
    }

    /// `registry.resolve_vjoy_id`: the bound vJoy device, else the number in the name when
    /// that vJoy exists; 0 when neither. Over the driver list in `listed`, read at the first
    /// need and shared by the whole refresh.
    fn resolve_vjoy_id(
        &self,
        name: &str,
        bound_guid: &str,
        listed: &std::cell::OnceCell<Vec<u32>>,
    ) -> u32 {
        let ids = || listed.get_or_init(|| self.vjoy.listed_ids());
        if !guid_key(bound_guid).is_empty() {
            if let Some(id) = self.vjoy.vjoy_of_guid_in(ids(), bound_guid) {
                return id;
            }
        }
        let guess = vjoy_id_from_name(name);
        if guess != 0 && self.vjoy.in_device_list_among(ids(), guess) {
            guess
        } else {
            0
        }
    }

    /// The claim of the output module that drives this vJoy (`output.vjoy_claim`).
    pub fn vjoy_claim(&self, vjoy_id: u32) -> Claim {
        self.refresh_if_old();
        lock(&self.state)
            .vjoy_claims
            .get(&vjoy_id)
            .cloned()
            .unwrap_or_default()
    }

    /// The vJoy output modules, one per vJoy device, by vJoy number, read fresh: (vJoy
    /// number, module name, claim) (`output.vjoy_modules`).
    pub fn vjoy_module_claims(&self) -> Vec<(u32, String, Claim)> {
        self.refresh_claims();
        let state = lock(&self.state);
        state
            .vjoy_claims
            .iter()
            .map(|(id, claim)| {
                let name = state.vjoy_names.get(id).cloned().unwrap_or_default();
                (*id, name, claim.clone())
            })
            .collect()
    }

    /// Name of the output module that drives this vJoy ("" when none).
    pub fn vjoy_module_name(&self, vjoy_id: u32) -> String {
        self.refresh_if_old();
        lock(&self.state)
            .vjoy_names
            .get(&vjoy_id)
            .cloned()
            .unwrap_or_default()
    }

    pub fn vjoy_allows(&self, vjoy_id: u32, kind: Kind, id: u32) -> bool {
        self.vjoy_claim(vjoy_id).allows(kind, id)
    }

    /// The vJoy output modules themselves, one per vJoy device, by vJoy number, read fresh
    /// (`output.vjoy_modules`; [`Self::vjoy_modules`] gives their names and claims).
    pub fn vjoy_module_objects(&self) -> Vec<(u32, Module)> {
        self.refresh_claims();
        lock(&self.state)
            .vjoy_modules
            .iter()
            .map(|(id, module)| (*id, module.clone()))
            .collect()
    }

    /// The pads that are sent to: 1 to the highest pad with its own Xbox output module;
    /// pad 1 is always on (`output.xbox_pads_on`, D-XBOX-PADS).
    pub fn xbox_pads_on(&self) -> Vec<u32> {
        self.refresh_if_old();
        let count = pad_count(&lock(&self.state).xbox_pads);
        (1..=count).collect()
    }

    /// Xbox Setup's Xbox output switch is on (03 S161): the program sends to the pads that
    /// are on. Read with the pad modules.
    pub fn xbox_output_on(&self) -> bool {
        self.refresh_if_old();
        !lock(&self.state).xbox_off
    }

    /// A pad as the Map to Xbox editor names it: its Xbox output module's name, else its
    /// name to be (`output.xbox_pad_label`).
    pub fn xbox_pad_label(&self, pad: u32) -> String {
        self.refresh_if_old();
        let name = lock(&self.state).xbox_pads.get(&pad).cloned();
        name.unwrap_or_else(|| xbox_pad_name(pad))
    }

    /// Gremlin holds this vJoy now (`output.vjoy_held`).
    pub fn vjoy_held(&self, vjoy_id: u32) -> bool {
        lock(&self.state).held.contains(&vjoy_id)
    }

    /// The vJoy devices Gremlin holds now, in order (`output.held_vjoy_ids`, for Screen Saver
    /// Mode's wake line).
    pub fn held_vjoy_ids(&self) -> Vec<u32> {
        lock(&self.state).held.iter().copied().collect()
    }

    /// The Xbox pads Gremlin has plugged in now, in order (`output.plugged_xbox_pads`).
    pub fn plugged_xbox_pads(&self) -> Vec<u32> {
        let mut pads = self.xbox.plugged();
        pads.sort_unstable();
        pads
    }

    /// The XInput slot (1 to 4) the bus gave Xbox pad `pad`, or `None` when the pad is not
    /// plugged in or has no slot yet. Never plugs a pad in (`output.xbox_slot`, 02 S105, S106).
    pub fn xbox_slot(&self, pad: u32) -> Option<u32> {
        // ViGEm's user index is XInput's 0-based dwUserIndex; slots are 1 to 4.
        self.xbox.user_index(pad).filter(|&i| i <= 3).map(|i| i + 1)
    }

    /// True when the program opened this vJoy device and no longer owns it (another program
    /// took it). A device not opened yet is not lost: the next write opens it
    /// (`output.vjoy_lost`, 05 S83).
    pub fn vjoy_lost(&self, vjoy_id: u32) -> bool {
        self.vjoy_held(vjoy_id) && !self.vjoy.owned(vjoy_id)
    }

    /// Seconds since the program last wrote to vJoy or an Xbox pad (`last_write_age_s`).
    pub fn last_write_age(&self) -> Option<Duration> {
        let at = lock(&self.state).last_write_at?;
        Some(self.now().saturating_sub(at))
    }

    pub(super) fn note_write(&self, state: &mut OutputState) {
        state.last_write_at = Some(self.now());
    }

    /// Run start (`CodeRunner._start`: `output.refresh`, then `open_claimed_vjoy`, 06 S106):
    /// sending is on, the keep-alive timers go on `scope`. Returns the vJoy devices opened.
    pub fn run_started(&self, scope: RunScope) -> Vec<u32> {
        {
            let mut state = lock(&self.state);
            state.sending = true;
            state.scope = Some(scope);
        }
        self.refresh();
        let claimed: Vec<u32> = lock(&self.state)
            .vjoy_claims
            .iter()
            .filter(|(_, c)| !(c.axes.is_empty() && c.buttons.is_empty() && c.hats.is_empty()))
            .map(|(id, _)| *id)
            .collect();
        claimed
            .into_iter()
            .filter(|&id| self.open_vjoy(id))
            .collect()
    }

    /// `output.reset_vjoy`: every vJoy device Gremlin holds is released at rest (the device
    /// list does it when the vJoy devices themselves changed); keep-alives end. Xbox pads stay.
    pub fn reset_vjoy(&self) {
        let (timers, held) = {
            let mut state = lock(&self.state);
            let timers: Vec<ActionTimer> = std::mem::take(&mut state.keep_alive)
                .into_values()
                .map(|(_, t)| t)
                .collect();
            let held: Vec<u32> = std::mem::take(&mut state.held).into_iter().collect();
            state.holds.clear();
            state.values.clear();
            state.taps.clear();
            (timers, held)
        };
        for timer in timers {
            timer.cancel();
        }
        for &id in &held {
            self.vjoy.relinquish(id);
        }
        if !held.is_empty() {
            // Releasing a device counts as a write (12 S42).
            self.note_write(&mut lock(&self.state));
        }
        // Released at rest (06 S17): the rest counts as written (S86-S87).
        self.tap.with(|tracer, _| tracer.rested(&held));
    }

    /// After Stop's steps (`output.reset_drivers`): keep-alives end, every held vJoy is
    /// released at rest, every Xbox pad unplugged, the blocked log cleared; nothing more is
    /// sent (06 S4, S17).
    pub fn run_stopped(&self) {
        let (timers, held) = {
            let mut state = lock(&self.state);
            let timers: Vec<ActionTimer> = std::mem::take(&mut state.keep_alive)
                .into_values()
                .map(|(_, t)| t)
                .collect();
            let held: Vec<u32> = std::mem::take(&mut state.held).into_iter().collect();
            state.taps.clear();
            (timers, held)
        };
        for timer in timers {
            timer.cancel();
        }
        for &id in &held {
            self.vjoy.relinquish(id);
        }
        if !held.is_empty() {
            // Released at rest (06 S17): the rest counts as written for the out-of-step
            // watch (S86-S87), else Stop reads as OUT OF STEP (`output.reset_vjoy`).
            self.tap.with(|tracer, _| tracer.rested(&held));
        }
        let plugged = !self.xbox.plugged().is_empty();
        self.xbox.remove_all();
        let was_off = {
            let mut state = lock(&self.state);
            if !held.is_empty() || plugged {
                // Releasing a device and removing a pad count as writes (12 S42).
                self.note_write(&mut state);
            }
            state.last_active.clear();
            state.blocked.clear();
            state.failed_at.clear();
            state.open_failed.clear();
            state.told_busy.clear();
            let was_off = !state.vjoy_off.is_empty();
            state.vjoy_off.clear();
            state.sending = false;
            state.scope = None;
            was_off
        };
        if was_off {
            self.notify_cant_send();
        }
    }
}

/// How many Xbox pads are on: the highest pad with its own Xbox output module; pad 1 is
/// always on (D-XBOX-PADS).
fn pad_count(pads: &BTreeMap<u32, String>) -> u32 {
    pads.keys().max().copied().unwrap_or(1).max(1)
}

/// Output claims are re-read at most this often (`output._CLAIM_TTL`).
pub(super) const CLAIM_TTL: Duration = Duration::from_secs(1);

/// A held vJoy with no write for this long is reset (`output._KEEP_ALIVE_S`, 06 S54).
pub const KEEP_ALIVE: Duration = Duration::from_secs(60);
