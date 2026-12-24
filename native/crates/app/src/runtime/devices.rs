// SPDX-License-Identifier: GPL-3.0-only

//! The device list owner: the device list, twin names, the vJoy checks and their notice,
//! forgetting unplugged devices, and the hot-plug handling of the event listener (start-up steps
//! 37-39).
//!
//! Golden: `test/golden_files/device_init_expected.json` (saved answers,
//! kept by hand); `runtime/tests.rs` replays it.
//!
//! The drivers and every other owner are reached through [`DeviceDriver`], [`VJoySetup`]
//! and [`DeviceEnv`]; notices go through the notice hub; settings and folder work run on
//! the main thread. No lock of this module is held while any of
//! them is called.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use gremlin_core::error::GremlinError;
use gremlin_core::modules::guid_key;
use gremlin_core::notices::{MainThread, Notice, NoticeHub, Origin};
use gremlin_core::py_repr::str_repr;
use gremlin_core::sync::lock;
use gremlin_core::threads::{self, TimerHandle};
use gremlin_core::Result;
use log::Level;

/// `SCAN_WAIT_S`: how long a scan waits for one still running.
pub(crate) const SCAN_WAIT: Duration = Duration::from_secs(10);
/// The hot-plug timer (`threads.timer("device list update", 0.2, ...)`).
pub(crate) const HOT_PLUG_DELAY: Duration = Duration::from_millis(200);
/// `NOTE_LEFT_OUT`: Device Information's note on a vJoy device left out (02 Q6).
#[cfg_attr(
    not(feature = "qt"),
    allow(
        dead_code,
        reason = "the Device Information screen reads it (feature qt)"
    )
)]
pub(crate) const NOTE_LEFT_OUT: &str = "left out (see message)";
/// `NOTE_OWN_PAD`: Device Information's note on one of the program's Xbox pads.
#[cfg_attr(
    not(feature = "qt"),
    allow(
        dead_code,
        reason = "the Device Information screen reads it (feature qt)"
    )
)]
pub(crate) const NOTE_OWN_PAD: &str = "this program's Xbox pad";
/// vJoy's hardware ID (`dill.DeviceSummary.is_virtual`).
const VJOY_VID: u32 = 0x1234;
const VJOY_PID: u32 = 0xBEAD;

/// One device as the driver lists it (`dill.DeviceSummary`), with the name Gremlin gives it
/// (a twin's number) and, for a vJoy device, its vJoy number (-1 until matched).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DeviceInfo {
    /// `str(dill.GUID)`: upper case with dashes, no braces (also `str(uuid).upper()`).
    pub guid: String,
    pub name: String,
    pub vendor_id: u32,
    pub product_id: u32,
    /// The axis ids of the driver's axis map, in order (`axis_map[i].axis_index`).
    pub axes: Vec<u32>,
    /// `axis_lookup`: DirectInput axis index to linear index, one entry for each distinct
    /// axis index of the driver's whole axis map (all 8 slots, also those past the axis
    /// count; a repeated index keeps its first place and its last value, as a dict does).
    pub axis_lookup: Vec<(u32, u32)>,
    pub button_count: u32,
    pub hat_count: u32,
    pub vjoy_id: i32,
}

impl DeviceInfo {
    /// What a driver's axis map of `axes` (linear index 1, 2, ... in order, the unused slots
    /// zero) gives `axis_lookup`.
    #[cfg(test)]
    pub(crate) fn lookup_of_listed(axes: &[u32]) -> Vec<(u32, u32)> {
        let mut found: Vec<(u32, u32)> = Vec::new();
        for slot in 0..8 {
            let (axis, linear) = match axes.get(slot) {
                Some(a) => (*a, count(slot + 1)),
                None => (0, 0),
            };
            match found.iter_mut().find(|(k, _)| *k == axis) {
                Some(entry) => entry.1 = linear,
                None => found.push((axis, linear)),
            }
        }
        found
    }

    /// `DeviceSummary.is_virtual`.
    pub(crate) fn is_virtual(&self) -> bool {
        self.vendor_id == VJOY_VID && self.product_id == VJOY_PID
    }

    /// `(axis_count, button_count, hat_count)`: the vJoy match key.
    fn counts(&self) -> (u32, u32, u32) {
        (count(self.axes.len()), self.button_count, self.hat_count)
    }

    /// `input_cache.layout_of`.
    fn layout(&self) -> (&[u32], u32, u32) {
        (&self.axes, self.button_count, self.hat_count)
    }
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// The joystick driver's list (`dill.DILL.get_device_count` / `get_device_information_by_index`).
pub(crate) trait DeviceDriver: Send + Sync {
    fn devices(&self) -> Vec<DeviceInfo>;

    /// `dill.DILL.get_device_name(guid)`: the driver's own name of a device, also one that is
    /// not in the list; "" when it can't tell.
    fn device_name(&self, _guid: &str) -> String {
        String::new()
    }
}

/// The vJoy driver as the output module answers for it (`output.vjoy_ids`, `vjoy_layout`,
/// `vjoy_hats_continuous`, `reset_vjoy`).
pub(crate) trait VJoySetup: Send + Sync {
    /// The vJoy devices set up in the driver (1-16).
    fn ids(&self) -> Vec<u32>;
    /// (axes, buttons, hats) of a vJoy device.
    fn layout(&self, vjoy_id: u32) -> (u32, u32, u32);
    /// Whether its hats are continuous.
    fn hats_continuous(&self, vjoy_id: u32) -> bool;
    /// Releases every vJoy device Gremlin holds.
    fn reset_vjoy(&self);
}

/// What the device list asks of the other owners. Each call is made with no lock of this
/// module held. The calls marked "main thread" are made there.
pub(crate) trait DeviceEnv: Send + Sync {
    /// `vigem.ids.is_vigem_xbox_summary`: one of Gremlin's own Xbox pads.
    fn is_own_pad(&self, device: &DeviceInfo) -> bool;
    /// The saved twin names, {id key: name} (`Configuration().value(*TWIN_SETTING)`; empty
    /// when it can't be read).
    fn saved_twins(&self) -> BTreeMap<String, String>;
    /// Saves the twin names (main thread).
    fn save_twins(&self, twins: &BTreeMap<String, String>);
    /// The id (`ids.guid_key` form) the folder named `name` holds; "".
    fn file_bound_guid(&self, name: &str) -> String;
    /// The name a stick takes from its own folder (02 S13, 03 S132): "<name> (N)" when its
    /// folder, found by its id, is numbered because another device's folder has the plain
    /// name; `name` is the driver's name. None otherwise.
    fn numbered_name(&self, _name: &str, _guid: &str) -> Option<String> {
        None
    }
    /// Whether the module file exists (true when it can't be told).
    fn has_module_file(&self, name: &str, guid: &str) -> bool;
    /// Device id (upper case) -> name, of the open profile.
    fn profile_names(&self) -> BTreeMap<String, String>;
    /// `device_aliases.forget(device_gone)` (main thread).
    fn forget_aliases(&self, device_gone: &dyn Fn(&str) -> bool);
    /// `hidhide_setup.forget_devices(label_gone)` (main thread).
    fn forget_hidhide(&self, label_gone: &dyn Fn(&str) -> bool);
    /// `input_cache.Joystick().follow_layouts`.
    fn follow_layouts(&self, devices: &[DeviceInfo]);
    /// `store.sync_dir_name(name, guid)` (main thread).
    fn sync_dir_name(&self, name: &str, guid: &str);
    /// `trace.event`.
    fn trace_event(&self, text: &str);
    /// A `system` log line.
    fn log(&self, level: Level, text: &str);
}

#[derive(Default)]
struct State {
    /// The joystick devices, in their order.
    devices: Vec<DeviceInfo>,
    /// Ids (`guid`) of vJoy devices left out.
    left_out: BTreeSet<String>,
    /// The vJoy problems found by the last scan: (device number, text).
    problems: Vec<(u32, String)>,
    /// The vJoy problems already told to the user, so each change is told once.
    told: Vec<(u32, String)>,
    /// Whether the main window is up (notices wait for it).
    window_up: bool,
    /// The program's own virtual pads, listed beside the plugged-in sticks.
    own_pads: Vec<DeviceInfo>,
    /// Ids the last scan found with another layout (02 S143).
    layout_changed: BTreeSet<String>,
    /// Each stick's own name from its driver, before a twin's number, by upper-case id (the
    /// Input Tester's Windows name, 02 TW-TWIN-NAME).
    driver_names: BTreeMap<String, String>,
}

/// The device list (`device_initialization`'s module state), one per program.
pub(crate) struct DeviceList {
    driver: Arc<dyn DeviceDriver>,
    vjoy: Arc<dyn VJoySetup>,
    env: Arc<dyn DeviceEnv>,
    notices: Arc<dyn NoticeHub>,
    main: Arc<dyn MainThread>,
    state: Mutex<State>,
    /// The twins not saved yet, behind their lock.
    twins_unsaved: Arc<Mutex<Option<BTreeMap<String, String>>>>,
    /// A scan is running.
    scanning: Mutex<bool>,
    scan_done: Condvar,
    scan_wait: Duration,
}

impl DeviceList {
    pub(crate) fn new(
        driver: Arc<dyn DeviceDriver>,
        vjoy: Arc<dyn VJoySetup>,
        env: Arc<dyn DeviceEnv>,
        notices: Arc<dyn NoticeHub>,
        main: Arc<dyn MainThread>,
    ) -> Arc<Self> {
        Arc::new(Self {
            driver,
            vjoy,
            env,
            notices,
            main,
            state: Mutex::default(),
            twins_unsaved: Arc::default(),
            scanning: Mutex::new(false),
            scan_done: Condvar::new(),
            scan_wait: SCAN_WAIT,
        })
    }

    #[cfg(test)]
    pub(crate) fn with_scan_wait(mut self: Arc<Self>, wait: Duration) -> Arc<Self> {
        if let Some(me) = Arc::get_mut(&mut self) {
            me.scan_wait = wait;
        }
        self
    }

    // ---- Queries ----------------------------------------------------------------------

    /// `joystick_devices`: the list without the vJoy devices left out.
    pub(crate) fn joystick_devices(&self) -> Vec<DeviceInfo> {
        let state = lock(&self.state);
        state
            .devices
            .iter()
            .filter(|d| !state.left_out.contains(&d.guid))
            .cloned()
            .collect()
    }

    /// `vjoy_devices`.
    #[cfg_attr(
        not(feature = "qt"),
        allow(
            dead_code,
            reason = "the Qt program's device screens read it (feature qt)"
        )
    )]
    pub(crate) fn vjoy_devices(&self) -> Vec<DeviceInfo> {
        let state = lock(&self.state);
        state
            .devices
            .iter()
            .filter(|d| d.is_virtual() && !state.left_out.contains(&d.guid))
            .cloned()
            .collect()
    }

    /// `physical_devices`.
    pub(crate) fn physical_devices(&self) -> Vec<DeviceInfo> {
        lock(&self.state)
            .devices
            .iter()
            .filter(|d| !d.is_virtual())
            .cloned()
            .collect()
    }

    /// The name the stick's driver gives it, before Gremlin numbered a twin ("Pilot" for
    /// "Pilot (2)"); None for a device the last scan didn't see.
    #[cfg_attr(
        not(feature = "qt"),
        allow(
            dead_code,
            reason = "the Qt program's Input Tester link reads it (feature qt)"
        )
    )]
    pub(crate) fn driver_name(&self, guid: &str) -> Option<String> {
        lock(&self.state)
            .driver_names
            .get(&guid.to_uppercase())
            .cloned()
    }

    /// `information_devices`: the list (left-out vJoy devices noted), then the own pads.
    #[cfg_attr(
        not(feature = "qt"),
        allow(
            dead_code,
            reason = "the Qt program's device screens read it (feature qt)"
        )
    )]
    pub(crate) fn information_devices(&self) -> Vec<(DeviceInfo, &'static str)> {
        let state = lock(&self.state);
        let mut rows: Vec<(DeviceInfo, &'static str)> = state
            .devices
            .iter()
            .map(|d| {
                let note = if state.left_out.contains(&d.guid) {
                    NOTE_LEFT_OUT
                } else {
                    ""
                };
                (d.clone(), note)
            })
            .collect();
        rows.extend(state.own_pads.iter().map(|p| (p.clone(), NOTE_OWN_PAD)));
        rows
    }

    /// `layout_changed`: ids the last scan found with another layout (02 S143).
    pub(crate) fn layout_changed(&self) -> BTreeSet<String> {
        lock(&self.state).layout_changed.clone()
    }

    /// The vJoy problems (the tests compare it with a golden file).
    #[cfg(test)]
    pub(crate) fn vjoy_problems(&self) -> Vec<(u32, String)> {
        lock(&self.state).problems.clone()
    }

    /// `_joystick_devices.get(uuid)`: a device of the list by its id, a vJoy device left
    /// out too (`guid`: upper case with dashes).
    pub(crate) fn device_by_guid(&self, guid: &str) -> Option<DeviceInfo> {
        lock(&self.state)
            .devices
            .iter()
            .find(|d| d.guid == guid)
            .cloned()
    }

    /// `device_name`: a device's name as Gremlin shows it (a twin's number), the driver's
    /// name for a device not in the list, "" when there is none.
    pub(crate) fn device_name(&self, guid: &str) -> String {
        match self.device_by_guid(guid) {
            Some(device) => device.name,
            None => self.driver.device_name(guid),
        }
    }

    /// `shown_name`: the one name a screen shows before any alias: the device name (a
    /// twin's number) and, for a vJoy device, its number; for an unplugged device the
    /// driver's name, else the one the open profile stored (05 S146).
    pub(crate) fn shown_name(&self, guid: &str) -> String {
        let device = self.device_by_guid(guid).or_else(|| {
            lock(&self.state)
                .own_pads
                .iter()
                .find(|d| d.guid == guid)
                .cloned()
        });
        match device {
            Some(d) if d.is_virtual() && d.vjoy_id > 0 => format!("{} {}", d.name, d.vjoy_id),
            Some(d) => d.name,
            None => {
                let name = self.device_name(guid);
                if name.is_empty() {
                    self.env
                        .profile_names()
                        .get(&guid.to_uppercase())
                        .cloned()
                        .unwrap_or_default()
                } else {
                    name
                }
            }
        }
    }

    /// `stored_twins`: the twin names, the unsaved ones first.
    pub(crate) fn stored_twins(&self) -> BTreeMap<String, String> {
        let unsaved = lock(&self.twins_unsaved).clone();
        if let Some(unsaved) = unsaved {
            return unsaved;
        }
        self.env.saved_twins()
    }

    // ---- The scan ---------------------------------------------------------------------

    /// `joystick_devices_initialization`: one scan, waiting at most [`SCAN_WAIT`] for a scan
    /// still running; then the stored layouts follow and the folder names are synced.
    pub(crate) fn initialize(&self) -> Result<()> {
        gremlin_core::trace_response::timed("dev.scan", || self.initialize_steps())
    }

    fn initialize_steps(&self) -> Result<()> {
        {
            let mut busy = lock(&self.scanning);
            if *busy {
                let (guard, waited) = self
                    .scan_done
                    .wait_timeout_while(busy, self.scan_wait, |busy| *busy)
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                busy = guard;
                if waited.timed_out() && *busy {
                    let text = format!(
                        "The device scan is still busy after {:.0} s.",
                        self.scan_wait.as_secs_f64()
                    );
                    // The old program raised an error here;
                    // making it logs the text (once).
                    return Err(GremlinError::gremlin(text));
                }
            }
            *busy = true;
        }
        // Always released, also when a step panics.
        struct Release<'a>(&'a DeviceList);
        impl Drop for Release<'_> {
            fn drop(&mut self) {
                *lock(&self.0.scanning) = false;
                self.0.scan_done.notify_all();
            }
        }
        {
            let _release = Release(self);
            self.initialize_devices();
            let devices = lock(&self.state).devices.clone();
            self.env.follow_layouts(&devices);
        }
        self.sync_folder_names();
        Ok(())
    }

    fn initialize_devices(&self) {
        let env = &self.env;
        env.log(Level::Info, "Initializing joystick devices");
        let listed = self.driver.devices();
        env.log(
            Level::Debug,
            &format!("{} joysticks detected", listed.len()),
        );
        let mut devices = Vec::new();
        let mut own_pads = Vec::new();
        for info in listed {
            if env.is_own_pad(&info) {
                env.log(
                    Level::Debug,
                    &format!(
                        "Ignored ViGEm Xbox pad: name={} guid={}",
                        info.name, info.guid
                    ),
                );
                own_pads.push(info);
                continue;
            }
            devices.push(info);
        }
        {
            let mut state = lock(&self.state);
            state.own_pads.clone_from(&own_pads);
            state.driver_names = devices
                .iter()
                .map(|d| (d.guid.to_uppercase(), d.name.clone()))
                .collect();
        }
        self.name_twins(&mut devices);

        let old = lock(&self.state).devices.clone();
        let old_ids: BTreeSet<&str> = old.iter().map(|d| d.guid.as_str()).collect();
        let seen: BTreeSet<&str> = devices.iter().map(|d| d.guid.as_str()).collect();
        let mut added = false;
        let mut removed = false;
        for dev in &devices {
            if !old_ids.contains(dev.guid.as_str()) {
                added = true;
                env.log(
                    Level::Debug,
                    &format!("Added: name={} guid={}", dev.name, dev.guid),
                );
            }
        }
        for dev in &old {
            if !seen.contains(dev.guid.as_str()) {
                removed = true;
                env.log(
                    Level::Debug,
                    &format!("Removed: name={} guid={}", dev.name, dev.guid),
                );
            }
        }
        let relaid = self.note_layout_changes(&old, &devices);
        let changed = !relaid.is_empty();
        lock(&self.state).layout_changed = relaid;
        if !added && !removed && !changed {
            return;
        }
        let vjoy_before: BTreeSet<String> = old
            .iter()
            .filter(|d| d.is_virtual())
            .map(|d| d.guid.clone())
            .collect();

        let (problems, left_out) = self.match_vjoy(&mut devices);
        self.note_vjoy_problems(problems, left_out);

        let vjoy_after: BTreeSet<String> = devices
            .iter()
            .filter(|d| d.is_virtual())
            .map(|d| d.guid.clone())
            .collect();
        if vjoy_after != vjoy_before {
            self.vjoy.reset_vjoy();
        }
        let mut sorted: Vec<DeviceInfo> = devices
            .iter()
            .filter(|d| !d.is_virtual())
            .cloned()
            .collect();
        sorted.sort_by(|a, b| a.name.cmp(&b.name));
        let mut virtual_devices: Vec<DeviceInfo> =
            devices.iter().filter(|d| d.is_virtual()).cloned().collect();
        virtual_devices.sort_by_key(|d| d.vjoy_id);
        sorted.extend(virtual_devices);
        // Swapped in one step: readers never see a half-filled list.
        lock(&self.state).devices = sorted;
        let mut seen_all = devices;
        seen_all.extend(own_pads);
        self.forget_unplugged(&seen_all);
    }

    /// Notes the layout changes.
    fn note_layout_changes(&self, old: &[DeviceInfo], devices: &[DeviceInfo]) -> BTreeSet<String> {
        let mut changed = BTreeSet::new();
        for dev in devices {
            let Some(before) = old.iter().find(|d| d.guid == dev.guid) else {
                continue;
            };
            if before.layout() == dev.layout() {
                continue;
            }
            changed.insert(dev.guid.clone());
            let list = |axes: &[u32]| {
                axes.iter()
                    .map(u32::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let text = format!(
                "{} changed layout: {} \u{2192} {}, axes {} \u{2192} {}, buttons {} \u{2192} {}",
                dev.name,
                describe(before),
                describe(dev),
                list(&before.axes),
                list(&dev.axes),
                before.button_count,
                dev.button_count
            );
            self.env.log(Level::Info, &text);
            self.env.trace_event(&text);
        }
        changed
    }

    /// The vJoy checks: each vJoy device set up in the driver is matched to a listed one by
    /// its counts; what can't be matched is a problem and its device is left out.
    fn match_vjoy(&self, devices: &mut [DeviceInfo]) -> (Vec<(u32, String)>, BTreeSet<String>) {
        type Counts = (u32, u32, u32);
        // Index of the listed vJoy device per unique counts.
        let mut lookup: BTreeMap<Counts, usize> = BTreeMap::new();
        let mut same: BTreeSet<Counts> = BTreeSet::new();
        for (index, dev) in devices.iter().enumerate() {
            if !dev.is_virtual() {
                continue;
            }
            let counts = dev.counts();
            self.env.log(
                Level::Debug,
                &format!("vJoy guid={}: {}", dev.guid, tuple(counts)),
            );
            if lookup.contains_key(&counts) || same.contains(&counts) {
                same.insert(counts);
                lookup.remove(&counts);
                continue;
            }
            lookup.insert(counts, index);
        }
        let mut problems: Vec<(u32, String)> = Vec::new();
        // In first-seen order, as a map would.
        let mut alike: Vec<(Counts, Vec<u32>)> = Vec::new();
        let mut alike_add = |counts: Counts, ids: &[u32]| {
            if let Some((_, list)) = alike.iter_mut().find(|(c, _)| *c == counts) {
                list.extend_from_slice(ids);
            } else {
                alike.push((counts, ids.to_vec()));
            }
        };
        let mut linked: BTreeMap<Counts, u32> = BTreeMap::new();
        for id in self.vjoy.ids() {
            let counts = self.vjoy.layout(id);
            if same.contains(&counts) {
                alike_add(counts, &[id]);
                continue;
            }
            if let Some(first) = linked.remove(&counts) {
                if let Some(index) = lookup.remove(&counts) {
                    devices[index].vjoy_id = -1;
                }
                same.insert(counts);
                alike_add(counts, &[first, id]);
                continue;
            }
            if !self.vjoy.hats_continuous(id) {
                problems.push((
                    id,
                    format!(
                        "vJoy {id}: its hats are set to discrete; Gremlin-Platforms needs \
                         continuous hats. Change them in Configure vJoy."
                    ),
                ));
                continue;
            }
            if let Some(&index) = lookup.get(&counts) {
                devices[index].vjoy_id = i32::try_from(id).unwrap_or(-1);
                linked.insert(counts, id);
                self.env.log(
                    Level::Debug,
                    &format!("vjoy id {id}: {} - MATCH", tuple(counts)),
                );
            } else {
                problems.push((
                    id,
                    format!(
                        "vJoy {id} is set up, but Windows doesn't list it as a game \
                         controller. Turn it off and on in Configure vJoy, or restart the PC."
                    ),
                ));
            }
        }
        for (_, ids) in &alike {
            let names = ids
                .iter()
                .map(|i| format!("vJoy {i}"))
                .collect::<Vec<_>>()
                .join(" and ");
            for &id in ids {
                problems.push((
                    id,
                    format!(
                        "{names} have the same number of axes, buttons and hats, so they \
                         can't be told apart. Give one of them a different number in \
                         Configure vJoy."
                    ),
                ));
            }
        }
        let left_out = devices
            .iter()
            .filter(|d| d.is_virtual() && d.vjoy_id < 1)
            .map(|d| d.guid.clone())
            .collect();
        (problems, left_out)
    }

    /// Notes the vJoy problems.
    fn note_vjoy_problems(&self, problems: Vec<(u32, String)>, left_out: BTreeSet<String>) {
        for (_, text) in &problems {
            self.env
                .log(Level::Error, &format!("vJoy left out: {text}"));
        }
        let window_up = {
            let mut state = lock(&self.state);
            state.problems = problems;
            state.left_out = left_out;
            state.window_up
        };
        if window_up {
            self.tell_vjoy_problems();
        }
    }

    /// `announce_vjoy_problems`: the main window is up; say which vJoy devices were left out
    /// (and from now on whenever that changes).
    pub(crate) fn announce_vjoy_problems(&self) {
        lock(&self.state).window_up = true;
        self.tell_vjoy_problems();
    }

    /// Once per change, never for none.
    fn tell_vjoy_problems(&self) {
        let key = {
            let mut state = lock(&self.state);
            if state.problems == state.told {
                return;
            }
            state.told = state.problems.clone();
            state.told.clone()
        };
        if key.is_empty() {
            return;
        }
        let ids: BTreeSet<u32> = key.iter().map(|(id, _)| *id).collect();
        let names = ids
            .iter()
            .map(|i| format!("vJoy {i}"))
            .collect::<Vec<_>>()
            .join(", ");
        let mut texts: Vec<&str> = Vec::new();
        for (_, text) in &key {
            if !texts.contains(&text.as_str()) {
                texts.push(text);
            }
        }
        self.notices.send(
            Notice::ShowError {
                message: format!("Gremlin-Platforms is running without {names}."),
                details: format!(
                    "{}\n\nRestart the program after you fix this.",
                    texts.join("\n\n")
                ),
            },
            Origin::Rust,
        );
    }

    // ---- Twin names (02 S16, 03 S132) ------------------------------------------------

    /// Names the twins.
    fn name_twins(&self, devices: &mut [DeviceInfo]) {
        let mut stored = self.stored_twins();
        let mut changed = false;
        for dev in devices.iter_mut().filter(|d| !d.is_virtual()) {
            let key = dev.guid.to_uppercase();
            if let Some(name) = stored.get(&key).cloned() {
                if base_name(&name) == dev.name {
                    dev.name = name;
                    continue;
                }
                stored.remove(&key);
                changed = true;
            }
            // A stick whose folder is "<name> (N)" because another device has the plain
            // name takes that name, also alone and before the sticks are grouped (02 S13).
            if let Some(numbered) = self.env.numbered_name(&dev.name, &dev.guid) {
                stored.insert(key, numbered.clone());
                dev.name = numbered;
                changed = true;
            }
        }
        // Groups by name, in first-seen order.
        let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
        for (index, dev) in devices.iter().enumerate() {
            if dev.is_virtual() {
                continue;
            }
            match groups.iter_mut().find(|(n, _)| *n == dev.name) {
                Some((_, members)) => members.push(index),
                None => groups.push((dev.name.clone(), vec![index])),
            }
        }
        let mut taken: BTreeSet<String> = devices
            .iter()
            .filter(|d| !d.is_virtual())
            .map(|d| d.name.clone())
            .collect();
        taken.extend(stored.values().cloned());
        for (name, mut group) in groups {
            if group.len() < 2 {
                continue;
            }
            let bound = self.env.file_bound_guid(&name);
            group.sort_by_key(|&i| {
                let dev = &devices[i];
                (guid_key(&dev.guid) != bound, dev.guid.to_uppercase())
            });
            for &index in &group[1..] {
                let mut number = 2;
                while taken.contains(&format!("{name} ({number})")) {
                    number += 1;
                }
                let twin = format!("{name} ({number})");
                taken.insert(twin.clone());
                stored.insert(devices[index].guid.to_uppercase(), twin.clone());
                devices[index].name = twin;
                changed = true;
            }
        }
        if changed {
            self.save_twins(stored);
        }
    }

    /// A device's folder was made (02 S13): a stick, plugged in or not, whose folder is
    /// "<name> (N)" because another device has the plain name takes that name now, stored
    /// by its id like any twin. True when a name changed.
    pub(crate) fn note_folder_made(&self, name: &str, guid: &str) -> bool {
        let plain = guid_key(guid);
        if plain.len() != 32 || !plain.bytes().all(|b| b.is_ascii_hexdigit()) {
            return false;
        }
        let mut stored = self.stored_twins();
        if stored.keys().any(|k| guid_key(k) == plain) {
            return false;
        }
        // A stick plugged in has no stored twin name, so its shown name is the driver's.
        let plugged = lock(&self.state)
            .devices
            .iter()
            .find(|d| !d.is_virtual() && guid_key(&d.guid) == plain)
            .map(|d| (d.guid.to_uppercase(), d.name.clone()));
        let driver_name = plugged.as_ref().map_or(name, |(_, n)| n.as_str());
        let Some(numbered) = self.env.numbered_name(driver_name, guid) else {
            return false;
        };
        let key = plugged
            .as_ref()
            .map_or_else(|| list_id(&plain), |(k, _)| k.clone());
        stored.insert(key.clone(), numbered.clone());
        if plugged.is_some() {
            self.rename_plugged(&key, &numbered);
        }
        self.save_twins(stored);
        true
    }

    /// The folder an undone import made is gone (02 S13): the stick's numbered name goes
    /// with it. True when a name changed.
    pub(crate) fn note_folder_gone(&self, id_key: &str) -> bool {
        let plain = guid_key(id_key);
        let mut stored = self.stored_twins();
        let Some((key, twin)) = stored
            .iter()
            .find(|(k, _)| guid_key(k) == plain)
            .map(|(k, v)| (k.clone(), v.clone()))
        else {
            return false;
        };
        // Two sticks plugged in together stay named apart, with or without a folder.
        let base = base_name(&twin);
        let needed = lock(&self.state)
            .devices
            .iter()
            .any(|d| !d.is_virtual() && guid_key(&d.guid) != plain && d.name == base);
        if needed && self.is_plugged(&plain) {
            return false;
        }
        stored.remove(&key);
        self.rename_plugged(&key, base);
        self.save_twins(stored);
        true
    }

    /// An imported setup changed from the id `old` to the plugged-in stick `new` (03 S153): the
    /// name stored for the old id is the stick's now. With none, the number the stick had only
    /// because the setup's folder was there goes.
    pub(crate) fn note_id_moved(&self, old: &str, new: &str) {
        let (old, new) = (guid_key(old), guid_key(new));
        let mut stored = self.stored_twins();
        let held = stored.keys().find(|k| guid_key(k) == old).cloned();
        let Some(name) = held.and_then(|key| stored.remove(&key)) else {
            self.note_folder_gone(&new);
            return;
        };
        stored.retain(|k, _| guid_key(k) != new);
        let key = list_id(&new);
        stored.insert(key.clone(), name.clone());
        self.rename_plugged(&key, &name);
        self.save_twins(stored);
    }

    fn is_plugged(&self, plain: &str) -> bool {
        lock(&self.state)
            .devices
            .iter()
            .any(|d| !d.is_virtual() && guid_key(&d.guid) == plain)
    }

    /// A plugged-in stick's shown name changes without a scan; the list keeps its order
    /// (by name, the vJoy devices last).
    fn rename_plugged(&self, key: &str, name: &str) {
        {
            let mut state = lock(&self.state);
            let (mut physical, virtual_devices): (Vec<DeviceInfo>, Vec<DeviceInfo>) =
                state.devices.iter().cloned().partition(|d| !d.is_virtual());
            for dev in physical.iter_mut().filter(|d| d.guid.to_uppercase() == key) {
                dev.name = name.to_owned();
            }
            physical.sort_by(|a, b| a.name.cmp(&b.name));
            physical.extend(virtual_devices);
            state.devices = physical;
        }
        self.sync_folder_names();
    }

    /// Kept as unsaved until the main thread writes them.
    fn save_twins(&self, stored: BTreeMap<String, String>) {
        *lock(&self.twins_unsaved) = Some(stored);
        let (unsaved, env) = (Arc::clone(&self.twins_unsaved), Arc::clone(&self.env));
        self.on_main_thread(Box::new(move || {
            let latest = lock(&unsaved).take();
            if let Some(latest) = latest {
                env.save_twins(&latest);
            }
        }));
    }

    fn on_main_thread(&self, job: Box<dyn FnOnce() + Send>) {
        if self.main.is_main() {
            job();
        } else {
            self.main.post(job);
        }
    }

    // ---- After a scan -----------------------------------------------------------------

    /// Each plugged-in stick's folder follows its shown name.
    fn sync_folder_names(&self) {
        let devices: Vec<(String, String)> = self
            .physical_devices()
            .into_iter()
            .filter(|d| !d.name.is_empty())
            .map(|d| (d.name, d.guid))
            .collect();
        let env = Arc::clone(&self.env);
        self.on_main_thread(Box::new(move || {
            for (name, guid) in &devices {
                env.sync_dir_name(name, guid);
            }
        }));
    }

    /// Forgets the unplugged (02 S13, S15; D-02-GL243-FORGET).
    fn forget_unplugged(&self, seen: &[DeviceInfo]) {
        let present: BTreeSet<String> = seen.iter().map(|d| d.guid.to_uppercase()).collect();
        let mut labels: BTreeSet<String> = BTreeSet::new();
        for dev in seen {
            if dev.is_virtual() {
                if dev.vjoy_id > 0 {
                    labels.insert(format!("vJoy {}", dev.vjoy_id));
                }
            } else if !dev.name.is_empty() {
                labels.insert(dev.name.clone());
            }
        }
        let stored = self.stored_twins();
        let mut names = self.env.profile_names();
        names.extend(stored.clone());
        let kept: BTreeMap<String, String> = stored
            .iter()
            .filter(|(key, name)| present.contains(*key) || self.env.has_module_file(name, key))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        if kept != stored {
            for (key, name) in &stored {
                if !kept.contains_key(key) {
                    self.env
                        .log(Level::Info, &format!("Forgot twin name {name}"));
                }
            }
            self.save_twins(kept);
        }
        let env = Arc::clone(&self.env);
        self.on_main_thread(Box::new(move || {
            let device_gone = |uid: &str| {
                let key = uid.to_uppercase();
                !present.contains(&key)
                    && !env.has_module_file(names.get(&key).map_or("", String::as_str), &key)
            };
            env.forget_aliases(&device_gone);
            let label_gone =
                |label: &str| !labels.contains(label) && !env.has_module_file(label, "");
            env.forget_hidhide(&label_gone);
        }));
    }
}

/// An id (32 hex digits) as the list has it: upper case with dashes.
fn list_id(plain: &str) -> String {
    let up = plain.to_uppercase();
    format!(
        "{}-{}-{}-{}-{}",
        &up[..8],
        &up[8..12],
        &up[12..16],
        &up[16..20],
        &up[20..]
    )
}

/// A device described as text.
fn describe(dev: &DeviceInfo) -> String {
    format!(
        "{} axes, {} buttons, {} hats",
        dev.axes.len(),
        dev.button_count,
        dev.hat_count
    )
}

/// A tuple of three ints: `(8, 32, 4)`.
fn tuple((a, b, c): (u32, u32, u32)) -> String {
    format!("({a}, {b}, {c})")
}

/// Base name: "T.16000M (2)" -> "T.16000M" (` (n)` at the end only).
fn base_name(twin: &str) -> &str {
    if let Some(head) = twin.strip_suffix(')') {
        if let Some(open) = head.rfind(" (") {
            let digits = &head[open + 2..];
            if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
                return &head[..open];
            }
        }
    }
    twin
}

// ---- Hot-plug ---------------------------------------------------------

/// What a device list update tells the rest of the program (the listener's side).
pub(crate) trait HotPlugSink: Send + Sync {
    /// What an unplugged (or re-laid) stick held is released.
    fn let_go(&self, guid: &str);
    /// `_joystick.reconnected`: a stick that came back (or was re-laid).
    fn reconnected(&self, guid: &str);
    /// The calibrations follow the new list.
    fn devices_read(&self);
    /// Told just before `device_change`: what changed, "Name was unplugged." or "Name was
    /// plugged in." ("" when only a layout changed).
    fn changed_by(&self, what: &str);
    /// `device_change_event.emit()`: the list changed.
    fn device_change(&self);
}

/// What [`HotPlug::rescan_now`] found: the list before and after, and the ids whose layout
/// changed.
#[cfg_attr(
    not(feature = "qt"),
    allow(dead_code, reason = "the control API's devices.rescan (feature qt)")
)]
pub(crate) struct Rescan {
    pub before: Vec<(String, String)>,
    pub after: Vec<(String, String)>,
    pub layout_changed: BTreeSet<String>,
}

/// The listener's hot-plug: a driver event starts (or restarts) a short timer; when it
/// fires the list is read again and the listeners are told.
pub(crate) struct HotPlug {
    list: Arc<DeviceList>,
    sink: Arc<dyn HotPlugSink>,
    timer: Mutex<Option<TimerHandle>>,
    /// The driver events told so far and how many of them a finished update has followed.
    events: Mutex<Followed>,
    /// Woken when an update has finished.
    followed: Condvar,
    /// `terminate` was called: no more updates.
    closed: AtomicBool,
    delay: Duration,
    me: std::sync::Weak<HotPlug>,
}

/// [`HotPlug`]'s count of driver events: the list is current when `followed` has caught up
/// with `told` and no update is half done.
#[derive(Default)]
struct Followed {
    told: u64,
    followed: u64,
    /// Updates under way (a timer's and a `devices.rescan`'s can overlap).
    running: u32,
}

/// The end of a [`HotPlug::run_update`], a panic included: the update no longer runs, it has
/// followed the events told before it started, and the waiters are woken.
struct UpdateEnd<'a> {
    hot_plug: &'a HotPlug,
    told: u64,
}

impl Drop for UpdateEnd<'_> {
    fn drop(&mut self) {
        let mut events = lock(&self.hot_plug.events);
        events.running = events.running.saturating_sub(1);
        events.followed = events.followed.max(self.told);
        self.hot_plug.followed.notify_all();
    }
}

impl HotPlug {
    pub(crate) fn new(list: Arc<DeviceList>, sink: Arc<dyn HotPlugSink>) -> Arc<Self> {
        Self::with_delay(list, sink, HOT_PLUG_DELAY)
    }

    pub(crate) fn with_delay(
        list: Arc<DeviceList>,
        sink: Arc<dyn HotPlugSink>,
        delay: Duration,
    ) -> Arc<Self> {
        Arc::new_cyclic(|me| Self {
            list,
            sink,
            timer: Mutex::new(None),
            events: Mutex::default(),
            followed: Condvar::new(),
            closed: AtomicBool::new(false),
            delay,
            me: me.clone(),
        })
    }

    /// On the driver's thread. The caller has already updated the driver's list (what
    /// `DeviceList::initialize` reads) for this event, as `Engine::device_changed` does: the
    /// next update counts the event as followed (`wait_listed`) because it reads that list.
    pub(crate) fn device_event(&self, device: &DeviceInfo, connected: bool) {
        if self.closed.load(Ordering::SeqCst) {
            return;
        }
        // Gremlin's own pads: a reload on their arrival would unplug them.
        if self.list.env.is_own_pad(device) {
            return;
        }
        self.list.env.trace_event(&format!(
            "{} {}",
            device.name,
            if connected { "plugged in" } else { "unplugged" }
        ));
        let weak = self.me.clone();
        let mut slot = lock(&self.timer);
        if let Some(old) = slot.take() {
            old.cancel();
        }
        if self.closed.load(Ordering::SeqCst) {
            return;
        }
        lock(&self.events).told += 1;
        match threads::timer("device list update", self.delay, move || {
            if let Some(me) = weak.upgrade() {
                me.run_update();
            }
        }) {
            Ok(timer) => *slot = Some(timer),
            Err(error) => {
                self.list
                    .env
                    .log(Level::Error, &format!("Device update not started: {error}"));
                // No update is coming for the events told so far (the old timer was
                // cancelled): a wait reads the list as it is instead of running out.
                let mut events = lock(&self.events);
                events.followed = events.told;
                self.followed.notify_all();
            }
        }
    }

    /// The list read again at once, without the 0.2 s wait (the control API's `devices.rescan`):
    /// a pending timer is dropped and the update runs here, on the caller's thread. Reads the
    /// driver's list only. What the list held before and after, as (id, name) rows.
    #[cfg_attr(
        not(feature = "qt"),
        allow(dead_code, reason = "the control API's devices.rescan (feature qt)")
    )]
    pub(crate) fn rescan_now(&self) -> Rescan {
        let pending = lock(&self.timer).take();
        if let Some(timer) = pending {
            timer.cancel();
        }
        let rows = |list: Vec<DeviceInfo>| -> Vec<(String, String)> {
            list.into_iter().map(|d| (d.guid, d.name)).collect()
        };
        let before = rows(self.list.joystick_devices());
        self.run_update();
        Rescan {
            before,
            after: rows(self.list.joystick_devices()),
            layout_changed: self.list.layout_changed(),
        }
    }

    /// Waits (real time, at most `limit`) until a finished update has followed every driver
    /// event told so far, no update is half done (its listeners all told) and the device list
    /// has (`present`) or hasn't the device (`guid` in any spelling): what `test.plug` and
    /// `test.unplug` wait for (13 S47). False if that took longer (logged) or `terminate` came
    /// first.
    pub(crate) fn wait_listed(&self, guid: &str, present: bool, limit: Duration) -> bool {
        let wanted = guid_key(guid);
        let listed = || {
            lock(&self.list.state)
                .devices
                .iter()
                .any(|d| guid_key(&d.guid) == wanted)
        };
        let behind = |events: &Followed| {
            events.running > 0 || events.followed < events.told || listed() != present
        };
        let (events, waited) = self
            .followed
            .wait_timeout_while(lock(&self.events), limit, |events| {
                !self.closed.load(Ordering::SeqCst) && behind(events)
            })
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let caught_up = !behind(&events);
        drop(events);
        if waited.timed_out() {
            self.list.env.log(
                Level::Warn,
                &format!(
                    "Device list wait ran out after {} ms: {guid} {}",
                    limit.as_millis(),
                    if present {
                        "not listed yet"
                    } else {
                        "still listed"
                    }
                ),
            );
        }
        caught_up
    }

    /// Runs the device list update; it follows every driver event told before it starts (the
    /// driver's list it reads already has them).
    pub(crate) fn run_update(&self) {
        if self.closed.load(Ordering::SeqCst) {
            return;
        }
        let told = {
            let mut events = lock(&self.events);
            events.running += 1;
            events.told
        };
        let _end = UpdateEnd {
            hot_plug: self,
            told,
        };
        self.update();
    }

    /// The update's steps: the list read again, then the listeners told what changed.
    fn update(&self) {
        let ids = |list: &[DeviceInfo]| -> BTreeSet<String> {
            list.iter().map(|d| d.guid.clone()).collect()
        };
        let names = |list: &[DeviceInfo]| -> BTreeMap<String, String> {
            list.iter()
                .map(|d| (d.guid.clone(), d.name.clone()))
                .collect()
        };
        let before_names = names(&self.list.joystick_devices());
        let before = ids(&self.list.joystick_devices());
        if let Err(error) = self.list.initialize() {
            let text = str_repr(&error.to_string());
            self.list
                .env
                .log(Level::Error, &format!("Device update failed: {text}"));
            self.list.notices.send(
                Notice::ShowError {
                    message: "The program couldn't update the device list.".to_owned(),
                    details: text,
                },
                Origin::Rust,
            );
            return;
        }
        self.sink.devices_read();
        let after = ids(&self.list.joystick_devices());
        let relaid = self.list.layout_changed();
        let gone: BTreeSet<&String> = before.difference(&after).chain(relaid.iter()).collect();
        for guid in gone {
            self.sink.let_go(guid);
        }
        let back: BTreeSet<&String> = after
            .difference(&before)
            .chain(relaid.intersection(&after))
            .collect();
        for guid in back {
            self.sink.reconnected(guid);
        }
        let new = after.difference(&before).count();
        let lost = before.difference(&after).count();
        let mut text = format!(
            "Devices re-read: {} connected, {new} new, {lost} gone",
            after.len()
        );
        if !relaid.is_empty() {
            text.push_str(&format!(", {} changed layout", relaid.len()));
        }
        self.list.env.trace_event(&text);
        if before != after || !relaid.is_empty() {
            let after_names = names(&self.list.joystick_devices());
            let what = match (
                before.difference(&after).next(),
                after.difference(&before).next(),
            ) {
                (Some(guid), _) => format!("{} was unplugged.", before_names[guid]),
                (None, Some(guid)) => format!("{} was plugged in.", after_names[guid]),
                (None, None) => String::new(),
            };
            self.sink.changed_by(&what);
            self.sink.device_change();
        }
    }

    /// A device's folder was made (02 S13): the stick takes its numbered name now and the
    /// listeners are told.
    pub(crate) fn folder_made(&self, name: &str, guid: &str) {
        if !self.closed.load(Ordering::SeqCst) && self.list.note_folder_made(name, guid) {
            self.sink.device_change();
        }
    }

    /// The folder an undone import made is gone (02 S13): its numbered name goes.
    pub(crate) fn folder_gone(&self, id_key: &str) {
        if !self.closed.load(Ordering::SeqCst) && self.list.note_folder_gone(id_key) {
            self.sink.device_change();
        }
    }

    /// An imported setup is the stick's now (03 S153): its name goes with it and the listeners
    /// read everything about the devices again.
    pub(crate) fn id_moved(&self, old: &str, new: &str) {
        if !self.closed.load(Ordering::SeqCst) {
            self.list.note_id_moved(old, new);
            self.sink.device_change();
        }
    }

    /// `terminate`'s hot-plug part: the timer is cancelled, later events are ignored and a
    /// `wait_listed` under way ends now (no update is coming).
    pub(crate) fn terminate(&self) {
        self.closed.store(true, Ordering::SeqCst);
        let timer = lock(&self.timer).take();
        if let Some(timer) = timer {
            timer.cancel();
        }
        // Under the lock, so a waiter between its check and its wait is not missed.
        let _events = lock(&self.events);
        self.followed.notify_all();
    }
}
