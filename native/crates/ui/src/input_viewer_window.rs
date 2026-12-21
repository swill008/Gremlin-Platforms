// SPDX-License-Identifier: GPL-3.0-only

//! The vJoy Viewer window's rules (02 S122, D-01-OWNER-NOTICES; moved from
//! `gremlin/ui/module_pairing.py` and `gremlin/ui/pair_live.py`): the list of source modules
//! that have vJoy wires, each card's mapped axis and button rows, and the live values a card
//! draws (the 50 ms axis repaint step, the vJoy output poll, the hat rule).
//!
//! No Qt. What a row says (the shown names, claims, labels) and which wires exist stay with
//! Python's pairing and module store; the window reaches them through [`ViewerBackend`].

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use gremlin_core::module_pairing::NOT_CONNECTED_SUFFIX;

/// Qt's `UserRole`.
pub const USER_ROLE: i32 = 0x0100;

/// The roles of `ModulePairDeviceModel`, in the order of their ids (`UserRole + 1 + index`).
pub const DEVICE_ROLES: [&str; 6] = [
    "guid",
    "name",
    "pairLabel",
    "mapped",
    "deviceName",
    "destEmpty",
];

/// The roles of `ModulePairAxisModel` and `ModulePairButtonModel`. `section` is "axis" or
/// "hat" in the axis model (the card's Mapped axes and Mapped hats rows, 03 S156) and
/// "button" in the button model; `outKind` the kind of vJoy output the row reads (S157).
pub const MAPPED_ROLES: [&str; 14] = [
    "identifier",
    "label",
    "vjoyId",
    "vjoyInput",
    "vjoyLabel",
    "vjoyGuid",
    "destClaimed",
    "section",
    "inType",
    "outKind",
    "outVjoy",
    "partner",
    "otherVjoy",
    "dimmed",
];

/// The 50 ms of the axis repaint step and of the vJoy output poll.
pub const STEP_MS: u64 = 50;

/// One cell as the model hands it out.
#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    Text(String),
    Bool(bool),
    Int(i64),
}

/// A source module with vJoy wires. `name` is the shown title, `device_name` the raw one used
/// for lookups.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceRow {
    pub guid: String,
    pub name: String,
    pub device_name: String,
    pub pair_label: String,
    pub dest_empty: bool,
}

/// One wired input of a source module: its vJoy output in the active mode (03 S154) and the
/// names shown for both.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MappedRow {
    pub identifier: i64,
    pub label: String,
    pub vjoy_id: i64,
    pub vjoy_input: i64,
    pub vjoy_label: String,
    pub vjoy_guid: String,
    pub dest_claimed: bool,
    /// "axis", "hat" (both in the axis model) or "button".
    pub section: String,
    /// The source input's type (2 axis, 3 button, 4 hat): which live value its left half reads.
    pub in_type: i64,
    /// The vJoy output's kind ("axis", "button", "hat", "mode"; "" when dimmed).
    pub out_kind: String,
    /// The vJoy the output is on (0 for a Change Mode or a dimmed row).
    pub out_vjoy: i64,
    /// A chip's right half: "30", "S2", "v2 30", "Extra"; "—" when dimmed.
    pub partner: String,
    /// The output is on another vJoy than the card's usual one ("v2 30", S157).
    pub other_vjoy: bool,
    /// Sends nothing in the active mode: dimmed, `vjoy_label` "— in <mode>" (S154).
    pub dimmed: bool,
}

/// The order of a card's sections.
fn section_rank(section: &str) -> u8 {
    match section {
        "axis" => 0,
        "hat" => 1,
        _ => 2,
    }
}

/// Which wires a mapped list shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Axis,
    Button,
}

/// The value of a hat event, as the program's side reads it.
#[derive(Debug, Clone, PartialEq)]
pub enum HatValue {
    /// A list or tuple of at least two entries: the first two as numbers (`None` when one is
    /// not a number).
    Pair(Option<(f64, f64)>),
    /// Anything else; `neutral` when it is None, 0, 0.0, "center", "Center" or "neutral".
    Single { neutral: bool },
}

/// What kind of input an event came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventKind {
    Axis,
    Button,
    Hat,
    Other,
}

/// One input module event, read by the program's side: a field Python could not read (a number
/// that is not one) is `None`.
#[derive(Debug, Clone, PartialEq)]
pub struct LiveEvent {
    /// `guid_key` of the event's device.
    pub device_key: String,
    pub kind: EventKind,
    pub identifier: Option<i64>,
    pub value: Option<f64>,
    pub pressed: Option<bool>,
    pub hat: Option<HatValue>,
}

/// What the window needs from Python's pairing, module store and output module.
pub trait ViewerBackend: Send + Sync {
    /// Every source module that has vJoy wires, in Python's order (unsorted).
    fn device_rows(&self) -> Vec<DeviceRow>;
    /// The wired inputs of one kind of a source module (unsorted, one row per input).
    fn mapped_rows(&self, guid: &str, device_name: &str, kind: Kind) -> Vec<MappedRow>;
    /// `guid_key` of the hardware id the text names, or `None` when it names none
    /// (`pairing._guid`).
    fn hardware_key(&self, guid: &str) -> Option<String>;
    /// The vJoy devices the source's wires send to, as (`guid_key` of the device, vJoy
    /// number), in Python's order.
    fn watched_vjoy(&self, guid: &str) -> Vec<(String, i64)>;
    /// Whether the program is running (`event_handler...gremlin_active`).
    fn gremlin_running(&self) -> bool;
    /// The claimed outputs of one vJoy device: ("axis" or "button", number, value).
    fn vjoy_state(&self, vjoy_id: i64) -> Vec<(String, i64, f64)>;
    /// The buttons ("button", n) and hats ("hat", n) of one vJoy device pressed since the
    /// last call, cleared by it (the output module's quick taps, 03 S153).
    fn vjoy_taps(&self, vjoy_id: i64) -> Vec<(String, i64)>;
    /// Every device the Device Mapping Editor lists, in the order found (unsorted).
    fn viewer_device_rows(&self) -> Vec<ViewerRow>;
    /// Whether a device map can show now (`hardware.plugged_in`).
    fn plugged_in(&self, guid: &str, name: &str) -> bool;
    /// The last known position (-1..1) of each axis of a hardware device (its id as the card
    /// has it): what a card's bars show before the stick moves (empty when none is known).
    fn axis_positions(&self, guid: &str) -> Vec<(i64, f64)>;
    /// The shape of a device for the claimed list of model `owner` (`hardware.device_info`),
    /// kept for that model's later calls; `None` when it cannot be read (unplugged).
    fn read_device(&self, owner: u64, guid: &str) -> Option<claimed::DeviceShape>;
    /// The claimed inputs of a module file with their shown names, in the order axes,
    /// buttons, hats: (kind, number, name); `None` when the module file has no content.
    fn claim_rows(
        &self,
        owner: u64,
        device_name: &str,
        guid: &str,
    ) -> Option<Vec<(String, i64, String)>>;
    /// The description of one claimed input in a mode ("" when it has none).
    fn description(&self, owner: u64, guid: &str, kind: &str, hw_id: i64, mode: &str) -> String;
    /// The device a live state follows (`guid` as given, `incoming` its UUID text), `None`
    /// when it cannot be read.
    fn live_device(&self, guid: &str, incoming: &str) -> Option<live_state::LiveDevice>;
    /// The vJoy number of the device named so (0 when none).
    fn resolve_vjoy(&self, device_name: &str, guid: &str) -> i64;
    /// Whether Gremlin holds the vJoy device.
    fn vjoy_held(&self, vjoy_id: i64) -> bool;
    /// What the vJoy output module sent, hats included.
    fn vjoy_hat_state(&self, vjoy_id: i64) -> Vec<live_state::StateEntry>;
    /// Whether a profile is running (`shared_state.runtime_active`).
    fn runtime_active(&self) -> bool;
    /// `threads.assert_main(what)`: `Some("Type: message")` when it raised (a test's guard).
    fn assert_main(&self, what: &str) -> Option<String>;
    /// 03 S158: the outputs of this vJoy (its number) that bindings send to and the output
    /// module does not claim (`bound_unclaimed`; none for 0, a vJoy that isn't listed).
    fn not_claimed(&self, _vjoy_id: i64) -> Vec<gremlin_core::bound_unclaimed::Unclaimed> {
        Vec::new()
    }
    /// 03 S158, S159: **Claim**, the one step the Output View's button and the Home card's link
    /// share: the vJoy's output module claims every unclaimed output (the module made first
    /// when there is none), one History entry. False when nothing was written.
    fn claim_not_claimed(&self, _vjoy_id: i64) -> bool {
        false
    }
}

pub mod claimed;
pub mod live_state;

/// Owners (claimed lists) that were dropped: Python forgets what it kept for them at its
/// next call, which already holds the GIL (no Python call in `Drop`).
static DROPPED: Mutex<Vec<u64>> = Mutex::new(Vec::new());

/// A claimed list was dropped.
pub fn owner_dropped(owner: u64) {
    lock(&DROPPED).push(owner);
}

/// The dropped owners not yet told to the program.
pub fn take_dropped() -> Vec<u64> {
    std::mem::take(&mut *lock(&DROPPED))
}

/// The roles of `ViewerDeviceModel`.
/// `label` is the name as the list shows it: a device that isn't plugged in ends in
/// " (Not connected)" (07 S5).
pub const VIEWER_ROLES: [&str; 6] = ["guid", "name", "pairLabel", "mapped", "connected", "label"];

/// A device of the Device Mapping Editor's list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewerRow {
    pub guid: String,
    pub name: String,
    pub pair_label: String,
    pub mapped: bool,
    /// Plugged in now; false: only its module is here (03 S150).
    pub connected: bool,
}

/// The Device Mapping Editor's device list (`ViewerDeviceModel`).
#[derive(Debug, Clone, Default)]
pub struct ViewerList {
    rows: Vec<ViewerRow>,
}

impl ViewerList {
    /// The rows of a read: the devices that are there first, then the others; in each group
    /// the wired devices first, each by lower-case name (stable).
    pub fn read(be: &dyn ViewerBackend) -> Vec<ViewerRow> {
        let mut rows = be.viewer_device_rows();
        rows.sort_by_cached_key(|row| (!row.connected, !row.mapped, row.name.to_lowercase()));
        rows
    }

    pub fn set(&mut self, rows: Vec<ViewerRow>) {
        self.rows = rows;
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    pub fn rows(&self) -> &[ViewerRow] {
        &self.rows
    }

    pub fn data(&self, row: usize, role: i32) -> Option<Cell> {
        let r = self.rows.get(row)?;
        let index = usize::try_from(role - USER_ROLE - 1).ok()?;
        Some(match VIEWER_ROLES.get(index).copied()? {
            "guid" => Cell::Text(r.guid.clone()),
            "name" => Cell::Text(r.name.clone()),
            "pairLabel" => Cell::Text(r.pair_label.clone()),
            "connected" => Cell::Bool(r.connected),
            "label" => Cell::Text(r.label()),
            _ => Cell::Bool(r.mapped),
        })
    }
}

impl ViewerRow {
    /// The name as the list shows it (07 S5).
    pub fn label(&self) -> String {
        if self.connected {
            self.name.clone()
        } else {
            format!("{}{}", self.name, NOT_CONNECTED_SUFFIX)
        }
    }
}

static BACKEND: Mutex<Option<Arc<dyn ViewerBackend>>> = Mutex::new(None);

/// Installs the backend (replaces an earlier one).
pub fn set_backend(backend: Arc<dyn ViewerBackend>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// The installed backend, if any.
pub fn backend() -> Option<Arc<dyn ViewerBackend>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// `gremlin.modules.ids.guid_key`: lower case with no braces or dashes.
pub fn guid_key(text: &str) -> String {
    text.trim()
        .trim_matches(|c| c == '{' || c == '}')
        .replace('-', "")
        .to_lowercase()
}

/// A role id of a list of role names.
pub fn role_id(roles: &[&str], name: &str) -> Option<i32> {
    roles
        .iter()
        .position(|r| *r == name)
        .map(|i| USER_ROLE + 1 + i as i32)
}

/// The list of source modules (`ModulePairDeviceModel`).
#[derive(Debug, Clone, Default)]
pub struct DeviceList {
    rows: Vec<DeviceRow>,
}

impl DeviceList {
    /// The rows of a read: only the connected devices (03 S122; Keyboard, OSC and the Logical
    /// Device always are), by shown name, lower case (the sort is stable). A stick that goes
    /// and comes back is in the same place: the place follows the name.
    pub fn read(be: &dyn ViewerBackend) -> Vec<DeviceRow> {
        let mut rows = be.device_rows();
        rows.retain(|row| be.plugged_in(&row.guid, &row.device_name));
        rows.sort_by_cached_key(|row| row.name.to_lowercase());
        rows
    }

    pub fn set(&mut self, rows: Vec<DeviceRow>) {
        self.rows = rows;
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// `data`: `None` for a row or role that does not exist.
    pub fn data(&self, row: usize, role: i32) -> Option<Cell> {
        let r = self.rows.get(row)?;
        let index = usize::try_from(role - USER_ROLE - 1).ok()?;
        Some(match DEVICE_ROLES.get(index).copied()? {
            "guid" => Cell::Text(r.guid.clone()),
            "name" => Cell::Text(r.name.clone()),
            "pairLabel" => Cell::Text(r.pair_label.clone()),
            "mapped" => Cell::Bool(true),
            "deviceName" => Cell::Text(r.device_name.clone()),
            _ => Cell::Bool(r.dest_empty),
        })
    }
}

/// One card's mapped list (`ModulePairAxisModel`, `ModulePairButtonModel`).
#[derive(Debug, Clone)]
pub struct MappedList {
    kind: Kind,
    guid: String,
    device_name: String,
    rows: Vec<MappedRow>,
}

impl MappedList {
    pub fn new(kind: Kind) -> MappedList {
        MappedList {
            kind,
            guid: String::new(),
            device_name: String::new(),
            rows: Vec::new(),
        }
    }

    pub fn guid(&self) -> &str {
        &self.guid
    }

    pub fn device_name(&self) -> &str {
        &self.device_name
    }

    /// Sets the guid; false (nothing changes) when it is the same.
    pub fn set_guid(&mut self, text: &str) -> bool {
        if text == self.guid {
            return false;
        }
        self.guid = text.to_string();
        true
    }

    /// Sets the module name; false when it is the same.
    pub fn set_device_name(&mut self, text: &str) -> bool {
        if text == self.device_name {
            return false;
        }
        self.device_name = text.to_string();
        true
    }

    /// The rows a read brings: nothing without both a guid and a name; ordered by section
    /// (axes, hats, buttons), the input's type (a stick's own axes before the buttons that
    /// send to an axis), input, then vJoy device, then vJoy input.
    pub fn read(&self, be: &dyn ViewerBackend) -> Vec<MappedRow> {
        if self.guid.is_empty() || self.device_name.is_empty() {
            return Vec::new();
        }
        let mut rows = gremlin_core::trace_response::timed("dev.mapped_rows", || {
            be.mapped_rows(&self.guid, &self.device_name, self.kind)
        });
        rows.sort_by(|a, b| {
            (
                section_rank(&a.section),
                a.in_type,
                a.identifier,
                a.vjoy_id,
                a.vjoy_input,
            )
                .cmp(&(
                    section_rank(&b.section),
                    b.in_type,
                    b.identifier,
                    b.vjoy_id,
                    b.vjoy_input,
                ))
        });
        rows
    }

    pub fn set(&mut self, rows: Vec<MappedRow>) {
        self.rows = rows;
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    pub fn data(&self, row: usize, role: i32) -> Option<Cell> {
        let r = self.rows.get(row)?;
        let index = usize::try_from(role - USER_ROLE - 1).ok()?;
        Some(match MAPPED_ROLES.get(index).copied()? {
            "identifier" => Cell::Int(r.identifier),
            "label" => Cell::Text(r.label.clone()),
            "vjoyId" => Cell::Int(r.vjoy_id),
            "vjoyInput" => Cell::Int(r.vjoy_input),
            "vjoyLabel" => Cell::Text(r.vjoy_label.clone()),
            "vjoyGuid" => Cell::Text(r.vjoy_guid.clone()),
            "section" => Cell::Text(r.section.clone()),
            "inType" => Cell::Int(r.in_type),
            "outKind" => Cell::Text(r.out_kind.clone()),
            "outVjoy" => Cell::Int(r.out_vjoy),
            "partner" => Cell::Text(r.partner.clone()),
            "otherVjoy" => Cell::Bool(r.other_vjoy),
            "dimmed" => Cell::Bool(r.dimmed),
            _ => Cell::Bool(r.dest_claimed),
        })
    }
}

/// A hat's direction as one number for QML (03 S156): 0 centre, else `1 + (y + 1) * 3 +
/// (x + 1)` (x, y each -1, 0 or 1; y 1 is up); [`HAT_ON`] is a hat that is off centre in a
/// direction not known (a quick tap, or a value that can't be read).
pub fn hat_code(x: i64, y: i64) -> f64 {
    if x == 0 && y == 0 {
        return 0.0;
    }
    let cell = 1 + (y.signum() + 1) * 3 + (x.signum() + 1);
    cell as f64
}

/// -1, 0 or 1 by the sign of a hat event's number (`f64::signum` reads 0.0 as 1).
fn sign(value: f64) -> i64 {
    if value > 0.0 {
        1
    } else if value < 0.0 {
        -1
    } else {
        0
    }
}

/// Off centre, direction not known: the middle cell's code.
pub const HAT_ON: f64 = 5.0;

/// What happens in a step, in the order Python did it: the signal or timer action at the
/// point it came (a reader of the model sees the state of that point).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Note {
    Stamp,
    Axis,
    Button,
    Hat,
    /// Start the single-shot 50 ms axis repaint step.
    StartFlush,
    /// Start the vJoy poll timer.
    PollStart,
    /// Stop the vJoy poll timer.
    PollStop,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// One card's live values (`PairLiveThrottle`). Steps are free functions over the shared
/// state so that no lock is held while a signal is sent or Python is called.
#[derive(Debug, Clone, Default)]
pub struct PairLive {
    guid: String,
    hardware: Option<String>,
    watch: Option<String>,
    hw_axis: HashMap<i64, f64>,
    hw_button: HashMap<i64, f64>,
    hw_hat: HashMap<i64, f64>,
    vj_axis: HashMap<(String, i64), f64>,
    vj_button: HashMap<(String, i64), f64>,
    /// Each source hat's direction ([`hat_code`]).
    hw_hat_dir: HashMap<i64, f64>,
    /// Each vJoy hat's direction ([`hat_code`]), by (vJoy key, hat).
    vj_hat: HashMap<(String, i64), f64>,
    stamp: i32,
    axis_stamp: i32,
    button_stamp: i32,
    hat_stamp: i32,
    axis_dirty: bool,
    flush_active: bool,
    vjoy_ids: Vec<(String, i64)>,
    poll_active: bool,
}

impl PairLive {
    pub fn guid(&self) -> &str {
        &self.guid
    }

    pub fn stamp(&self) -> i32 {
        self.stamp
    }

    pub fn axis_stamp(&self) -> i32 {
        self.axis_stamp
    }

    pub fn button_stamp(&self) -> i32 {
        self.button_stamp
    }

    pub fn hat_stamp(&self) -> i32 {
        self.hat_stamp
    }

    pub fn axis_value(&self, identifier: i64) -> f64 {
        self.hw_axis.get(&identifier).copied().unwrap_or(0.0)
    }

    pub fn button_value(&self, identifier: i64) -> f64 {
        self.hw_button.get(&identifier).copied().unwrap_or(0.0)
    }

    pub fn hat_value(&self, identifier: i64) -> f64 {
        self.hw_hat.get(&identifier).copied().unwrap_or(0.0)
    }

    pub fn vjoy_axis_value(&self, vjoy_guid: &str, identifier: i64) -> f64 {
        self.vj_axis
            .get(&(guid_key(vjoy_guid), identifier))
            .copied()
            .unwrap_or(0.0)
    }

    pub fn vjoy_button_value(&self, vjoy_guid: &str, identifier: i64) -> f64 {
        self.vj_button
            .get(&(guid_key(vjoy_guid), identifier))
            .copied()
            .unwrap_or(0.0)
    }

    /// A source hat's direction ([`hat_code`]; 0 centre).
    pub fn hat_direction(&self, identifier: i64) -> f64 {
        self.hw_hat_dir.get(&identifier).copied().unwrap_or(0.0)
    }

    /// A vJoy hat's direction ([`hat_code`]; 0 centre).
    pub fn vjoy_hat_direction(&self, vjoy_guid: &str, identifier: i64) -> f64 {
        self.vj_hat
            .get(&(guid_key(vjoy_guid), identifier))
            .copied()
            .unwrap_or(0.0)
    }
}

/// The guid is set (always, even to the same text): values are forgotten, the vJoy devices
/// looked up again and the stamp bumped.
pub fn pair_set_guid(
    st: &Mutex<PairLive>,
    be: &dyn ViewerBackend,
    text: &str,
    emit: &mut dyn FnMut(Note),
) {
    let hardware =
        gremlin_core::trace_response::timed("dev.hardware_key", || be.hardware_key(text));
    // The stick's own position, not centre, until its next event (21).
    let known = if hardware.is_some() {
        gremlin_core::trace_response::timed("dev.axis_positions", || be.axis_positions(text))
    } else {
        Vec::new()
    };
    {
        let mut s = lock(st);
        s.guid = text.to_string();
        s.hardware = hardware;
        s.hw_axis.clear();
        s.hw_axis.extend(known);
        s.hw_button.clear();
        s.hw_hat.clear();
        s.hw_hat_dir.clear();
        s.vj_axis.clear();
        s.vj_button.clear();
        s.vj_hat.clear();
        s.watch = if text.is_empty() {
            None
        } else {
            Some(guid_key(text))
        };
    }
    pair_refresh_vjoy_ids(st, be, emit);
    lock(st).stamp += 1;
    emit(Note::Stamp);
}

/// The vJoy devices this source's wires send to, polled while there are any.
pub fn pair_refresh_vjoy_ids(
    st: &Mutex<PairLive>,
    be: &dyn ViewerBackend,
    emit: &mut dyn FnMut(Note),
) {
    let guid = lock(st).guid.clone();
    let ids = if guid.is_empty() {
        Vec::new()
    } else {
        gremlin_core::trace_response::timed("dev.watched_vjoy", || be.watched_vjoy(&guid))
    };
    let note = {
        let mut s = lock(st);
        s.vjoy_ids = ids;
        if s.vjoy_ids.is_empty() {
            s.poll_active = false;
            Some(Note::PollStop)
        } else if !s.poll_active {
            s.poll_active = true;
            Some(Note::PollStart)
        } else {
            None
        }
    };
    if let Some(n) = note {
        emit(n);
    }
}

/// One tick of the vJoy poll. A button or hat the output module pressed and let go since
/// the last tick (a quick tap, 03 S153) reads as on for this tick, so its chip lights for the
/// card's 100 ms hold.
pub fn pair_poll_vjoy(st: &Mutex<PairLive>, be: &dyn ViewerBackend, emit: &mut dyn FnMut(Note)) {
    let ids = lock(st).vjoy_ids.clone();
    let mut axes: HashMap<(String, i64), f64> = HashMap::new();
    let mut buttons: HashMap<(String, i64), f64> = HashMap::new();
    let mut hats: HashMap<(String, i64), f64> = HashMap::new();
    if be.gremlin_running() {
        for (key, vid) in ids {
            // One step for the three reads: the values, the hats and the quick taps.
            let (state, hat_state, taps) =
                gremlin_core::trace_response::timed("dev.vjoy_state", || {
                    (
                        be.vjoy_state(vid),
                        be.vjoy_hat_state(vid),
                        be.vjoy_taps(vid),
                    )
                });
            for (kind, ident, value) in state {
                let target = if kind == "axis" {
                    &mut axes
                } else {
                    &mut buttons
                };
                target.insert((key.clone(), ident), value);
            }
            for entry in hat_state {
                if entry.kind == "hat" {
                    hats.insert((key.clone(), entry.id), hat_code(entry.hat.0, entry.hat.1));
                }
            }
            for (kind, ident) in taps {
                if kind == "hat" {
                    let code = hats.entry((key.clone(), ident)).or_insert(0.0);
                    if *code == 0.0 {
                        *code = HAT_ON;
                    }
                } else {
                    buttons.insert((key.clone(), ident), 1.0);
                }
            }
        }
    }
    let hat_changed = {
        let mut s = lock(st);
        if hats != s.vj_hat {
            s.vj_hat = hats;
            s.hat_stamp += 1;
            true
        } else {
            false
        }
    };
    if hat_changed {
        emit(Note::Hat);
    }
    let axis_changed = {
        let mut s = lock(st);
        if axes != s.vj_axis {
            s.vj_axis = axes;
            s.axis_stamp += 1;
            true
        } else {
            false
        }
    };
    if axis_changed {
        emit(Note::Axis);
    }
    let button_changed = {
        let mut s = lock(st);
        if buttons != s.vj_button {
            s.vj_button = buttons;
            s.button_stamp += 1;
            true
        } else {
            false
        }
    };
    if button_changed {
        emit(Note::Button);
    }
}

/// The repaint step ran: one repaint for the axis values that came meanwhile.
pub fn pair_flush(st: &Mutex<PairLive>, emit: &mut dyn FnMut(Note)) {
    let dirty = {
        let mut s = lock(st);
        s.flush_active = false;
        if s.axis_dirty {
            s.axis_dirty = false;
            s.axis_stamp += 1;
            true
        } else {
            false
        }
    };
    if dirty {
        emit(Note::Axis);
    }
}

/// One input module event.
pub fn pair_on_event(st: &Mutex<PairLive>, ev: &LiveEvent, emit: &mut dyn FnMut(Note)) {
    let note = {
        let mut s = lock(st);
        if s.watch.as_deref() != Some(ev.device_key.as_str())
            || s.hardware.as_deref() != Some(ev.device_key.as_str())
        {
            return;
        }
        match ev.kind {
            EventKind::Axis => {
                let (Some(value), Some(ident)) = (ev.value, ev.identifier) else {
                    return;
                };
                s.hw_axis.insert(ident, value);
                s.axis_dirty = true;
                if s.flush_active {
                    None
                } else {
                    s.flush_active = true;
                    Some(Note::StartFlush)
                }
            }
            EventKind::Button => {
                let (Some(ident), Some(pressed)) = (ev.identifier, ev.pressed) else {
                    return;
                };
                s.hw_button.insert(ident, if pressed { 1.0 } else { 0.0 });
                s.button_stamp += 1;
                Some(Note::Button)
            }
            EventKind::Hat => {
                let Some(ident) = ev.identifier else {
                    return;
                };
                let on = match &ev.hat {
                    Some(HatValue::Pair(Some((a, b)))) => *a != 0.0 || *b != 0.0,
                    Some(HatValue::Pair(None)) => true,
                    Some(HatValue::Single { neutral }) => !*neutral,
                    // `getattr(event, "value", None)`: no value at all is None, which is
                    // neutral.
                    None => false,
                };
                s.hw_hat.insert(ident, if on { 1.0 } else { 0.0 });
                // The direction for the hats row (03 S156).
                let direction = match &ev.hat {
                    Some(HatValue::Pair(Some((a, b)))) => hat_code(sign(*a), sign(*b)),
                    _ if on => HAT_ON,
                    _ => 0.0,
                };
                s.hw_hat_dir.insert(ident, direction);
                s.hat_stamp += 1;
                Some(Note::Hat)
            }
            EventKind::Other => None,
        }
    };
    if let Some(n) = note {
        emit(n);
    }
}

#[cfg(test)]
mod tests;
