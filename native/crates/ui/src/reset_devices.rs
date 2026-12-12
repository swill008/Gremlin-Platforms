// SPDX-License-Identifier: GPL-3.0-only

//! Reset Devices (D-02-RESET-DEVICES, page 02 S124-S133, S144-S145): the window's rules.
//! Moved from `gremlin/ui/device_reset_model.py`. Here: the rows (ticked when hidden, except
//! Xbox pads), the live list that follows plug and unplug, rows that wait for a result or
//! for the device to come back (S144 RW2a/RW3), the footer counts and the per-row results.
//! The device work itself (listing the USB game controllers, the elevated `pnputil`
//! restart, the running games, system.log, Trace and `expected.json`) is Python's
//! `gremlin.device_reset` and `gremlin.device_reset_log`, which come through a
//! [`ResetBackend`] that Python installs once (`set_reset_devices_backend` in `python.rs`).
//! No Qt.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Shown above the rows while nothing has been reset (S125).
pub const WARNING: &str = "The ticked USB devices will be reset. Center your sticks before you \
press Reset: while a device restarts, the program keeps its axes where they were and releases \
its buttons.";
/// The permission line under the warning.
pub const PERMISSION: &str = "Windows may ask for administrator permission.";
/// Xbox pads' vendor id (Microsoft); they cannot be restarted live (S145).
pub const XBOX_VID: u32 = 0x045E;
/// The note on an Xbox pad's row.
pub const XBOX_NOTE: &str = "Xbox pads can't be restarted live: unplug and plug back in";
/// A device not back after its reset that was plugged back in (S144 RW3;
/// `device_reset_log.BACK`).
pub const BACK_TEXT: &str = "back ✓ (plugged back in)";
/// The result text while a row's reset runs.
pub const RESETTING: &str = "resetting…";

/// The line for a running listed game (`game_line`).
pub fn game_line(exe: &str) -> String {
    format!("{exe} is running and will lose these devices for a moment.")
}

/// One USB game controller as `gremlin.device_reset.list_devices` lists it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Device {
    pub usb_id: String,
    /// The HID instance ids under it (watched for the device coming back).
    pub hid_ids: Vec<String>,
    pub name: String,
    pub windows_name: String,
    pub vid: u32,
    pub pid: u32,
    pub hidden: bool,
    pub in_profile: bool,
}

/// One device's result as `gremlin.device_reset.reset` reports it.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub usb_id: String,
    /// The text the window shows (`ResetResult.text`).
    pub text: String,
    /// `ok`, `restart`, `not_found`, `declined` or `failed`.
    pub outcome: String,
    /// Seconds until the device was back; `None` when it was not back in time.
    pub back_after: Option<f64>,
}

/// What Reset Devices needs from Python's device work.
pub trait ResetBackend: Send + Sync {
    /// The plugged-in USB game controllers (`device_reset.list_devices`, with the open
    /// profile's device names); `None` when they cannot be read (logged by the backend).
    fn list_devices(
        &self,
        hidden: &[String],
        names: &HashMap<String, String>,
    ) -> Option<Vec<Device>>;
    /// Exe names of the listed games running now; `None` when they cannot be read.
    fn running_games(&self, games: &[String]) -> Option<Vec<String>>;
    /// Restarts the devices (`device_reset.reset`, then `device_reset_log.report`).
    /// Blocks: up to 60 s for Windows and 10 s a device. `Err` is the failure's text.
    fn reset(&self, devices: &[Device]) -> Result<Vec<Entry>, String>;
    /// A device that was not back came back: one system.log line (`report_back`).
    fn report_back(&self, device: &Device);
}

static BACKEND: Mutex<Option<Arc<dyn ResetBackend>>> = Mutex::new(None);

/// Installs Python's side (at start-up); replaces an earlier one.
pub fn set_backend(backend: Arc<dyn ResetBackend>) {
    *BACKEND.lock().unwrap_or_else(|e| e.into_inner()) = Some(backend);
}

/// The installed backend, `None` before Python installs one.
pub fn backend() -> Option<Arc<dyn ResetBackend>> {
    BACKEND.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// A row as the window shows it, with the state that is not shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub usb_id: String,
    pub name: String,
    pub windows_name: String,
    pub vid_pid: String,
    pub hidden: bool,
    pub in_profile: bool,
    pub ticked: bool,
    pub note: &'static str,
    pub result: String,
    /// `ok`, `warn`, `bad` or "" (the result's colour).
    pub result_kind: String,
    // Not shown: plugged in now; its reset running; what its result waits for
    // ("notback" or "restart", S144 RW3); seen gone since.
    pub present: bool,
    pub busy: bool,
    pub await_back: &'static str,
    pub away: bool,
}

impl Row {
    /// A row as listed: ticked when hidden, except Xbox pads (S145).
    fn new(d: &Device) -> Self {
        let xbox = d.vid == XBOX_VID;
        Self {
            usb_id: d.usb_id.clone(),
            name: d.name.clone(),
            windows_name: d.windows_name.clone(),
            vid_pid: format!("{:04X} · {:04X}", d.vid, d.pid),
            hidden: d.hidden,
            in_profile: d.in_profile,
            ticked: d.hidden && !xbox,
            note: if xbox { XBOX_NOTE } else { "" },
            result: String::new(),
            result_kind: String::new(),
            present: true,
            busy: false,
            await_back: "",
            away: false,
        }
    }
}

/// A finished reset of one device, as the rows take it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub usb_id: String,
    pub text: String,
    pub kind: &'static str,
    pub await_back: &'static str,
}

/// The result colour of an outcome (`_kind`).
fn kind_of(outcome: &str) -> &'static str {
    match outcome {
        "ok" => "ok",
        "restart" | "not_found" | "declined" => "warn",
        _ => "bad",
    }
}

/// What a result's row waits for (`_await_back`): a restart waits for the device to go and
/// come back; a reset that was not back in time waits for it to be plugged in again.
fn await_of(outcome: &str, back_after: Option<f64>) -> &'static str {
    if outcome == "restart" {
        "restart"
    } else if outcome == "ok" && back_after.is_none() {
        "notback"
    } else {
        ""
    }
}

impl From<&Entry> for Outcome {
    fn from(e: &Entry) -> Self {
        Self {
            usb_id: e.usb_id.clone(),
            text: e.text.clone(),
            kind: kind_of(&e.outcome),
            await_back: await_of(&e.outcome, e.back_after),
        }
    }
}

/// The worker's job: resets the devices through the backend. A failure shows on every
/// device as `failed: <text>` (Python `startReset`'s `work`).
pub fn run_reset(backend: &dyn ResetBackend, devices: &[Device]) -> Vec<Outcome> {
    match backend.reset(devices) {
        Ok(done) => done.iter().map(Outcome::from).collect(),
        Err(text) => {
            log::error!("Reset Devices failed: {text}");
            failed(devices, &text)
        }
    }
}

/// Every device failed with this text.
pub fn failed(devices: &[Device], text: &str) -> Vec<Outcome> {
    devices
        .iter()
        .map(|d| Outcome {
            usb_id: d.usb_id.clone(),
            text: format!("failed: {text}"),
            kind: "bad",
            await_back: "",
        })
        .collect()
}

/// Python's `str.casefold` for the sort (the one owner is `gremlin_core::pytext`).
fn casefold(s: &str) -> String {
    gremlin_core::pytext::casefold(s)
}

/// One Reset Devices window's state.
#[derive(Debug, Default)]
pub struct ResetWindow {
    devices: Vec<Device>,
    rows: Vec<Row>,
    games: Vec<String>,
    hidden: Vec<String>,
    names: HashMap<String, String>,
    running: bool,
    done: bool,
    generation: i32,
    following: bool,
}

impl ResetWindow {
    pub fn new() -> Self {
        Self::default()
    }

    fn bump(&mut self) {
        self.generation += 1;
    }

    fn list(&self, backend: &dyn ResetBackend) -> Option<Vec<Device>> {
        backend.list_devices(&self.hidden, &self.names)
    }

    /// The window opened. `hidden`: HidHide's hidden ids; `games`: the listed programs'
    /// paths; `names`: instance id to Gremlin name (`HidHideModel.resetContext`).
    pub fn load(
        &mut self,
        backend: &dyn ResetBackend,
        hidden: Vec<String>,
        games: &[String],
        names: HashMap<String, String>,
    ) {
        self.hidden = hidden;
        self.names = names;
        self.devices = self.list(backend).unwrap_or_default();
        self.rows = self.devices.iter().map(Row::new).collect();
        self.games = backend.running_games(games).unwrap_or_default();
        self.running = false;
        self.done = false;
        self.following = true;
        self.bump();
    }

    /// The window closed: stop following device changes.
    pub fn detach(&mut self) {
        self.following = false;
    }

    /// Whether device changes are followed (the window is shown).
    pub fn following(&self) -> bool {
        self.following
    }

    /// A device came or went: unplugged rows go (unless a reset or its result waits on
    /// them), new ones come in (S144). Nothing when the list cannot be read.
    pub fn device_change(&mut self, backend: &dyn ResetBackend) {
        let Some(devices) = self.list(backend) else {
            return;
        };
        // Keyed by upper-case usb id, in listing order; a repeated id keeps its first
        // place and the last device (a Python dict).
        let mut fresh: Vec<(String, Device)> = Vec::new();
        for d in devices {
            let key = d.usb_id.to_uppercase();
            match fresh.iter_mut().find(|(k, _)| *k == key) {
                Some(slot) => slot.1 = d,
                None => fresh.push((key, d)),
            }
        }
        let mut pairs: Vec<(Device, Row)> = Vec::new();
        for (dev, mut row) in std::mem::take(&mut self.devices)
            .into_iter()
            .zip(std::mem::take(&mut self.rows))
        {
            let key = dev.usb_id.to_uppercase();
            let now = fresh
                .iter()
                .position(|(k, _)| *k == key)
                .map(|i| fresh.remove(i).1);
            let Some(now) = now else {
                if row.busy || !row.await_back.is_empty() {
                    row.present = false;
                    row.away = true;
                    pairs.push((dev, row));
                }
                continue;
            };
            row.present = true;
            row.hidden = now.hidden;
            if row.await_back == "notback" || (!row.await_back.is_empty() && row.away) {
                Self::back(backend, &now, &mut row);
            }
            pairs.push((now, row));
        }
        pairs.extend(fresh.into_iter().map(|(_, d)| {
            let row = Row::new(&d);
            (d, row)
        }));
        pairs.sort_by_cached_key(|(d, _)| {
            casefold(if d.name.is_empty() {
                &d.usb_id
            } else {
                &d.name
            })
        });
        (self.devices, self.rows) = pairs.into_iter().unzip();
        self.bump();
    }

    /// S144 RW3: a device not back after its reset was plugged back in.
    fn back(backend: &dyn ResetBackend, dev: &Device, row: &mut Row) {
        row.result = BACK_TEXT.to_string();
        row.result_kind = "ok".to_string();
        row.await_back = "";
        row.away = false;
        backend.report_back(dev);
    }

    /// The tick of row `index`; nothing while a reset runs or after it.
    pub fn set_ticked(&mut self, index: i32, on: bool) {
        if self.running || self.done {
            return;
        }
        let Some(row) = usize::try_from(index)
            .ok()
            .and_then(|i| self.rows.get_mut(i))
        else {
            return;
        };
        row.ticked = on;
        self.bump();
    }

    /// Reset pressed: the ticked, plugged-in devices to reset, `None` when there is nothing
    /// to do (already running or done, or nothing ticked). Their rows show "resetting…".
    pub fn start_reset(&mut self) -> Option<Vec<Device>> {
        if self.running || self.done {
            return None;
        }
        let chosen: Vec<Device> = self
            .devices
            .iter()
            .zip(&self.rows)
            .filter(|(_, r)| r.present && r.ticked)
            .map(|(d, _)| d.clone())
            .collect();
        if chosen.is_empty() {
            return None;
        }
        self.running = true;
        for row in self.rows.iter_mut().filter(|r| r.present && r.ticked) {
            row.result = RESETTING.to_string();
            row.result_kind.clear();
            row.busy = true;
        }
        self.bump();
        Some(chosen)
    }

    /// The worker finished. A gone row stays to show its result; the next device change
    /// drops it unless the result waits for it (S144 RW2a/RW3).
    pub fn take_results(&mut self, results: &[Outcome]) {
        let by_id: HashMap<String, &Outcome> = results
            .iter()
            .map(|r| (r.usb_id.to_uppercase(), r))
            .collect();
        for row in &mut self.rows {
            if let Some(hit) = by_id.get(&row.usb_id.to_uppercase()) {
                row.result = hit.text.clone();
                row.result_kind = hit.kind.to_string();
                row.await_back = hit.await_back;
                row.away = false;
            }
            row.busy = false;
        }
        self.running = false;
        self.done = true;
        self.bump();
    }

    pub fn generation(&self) -> i32 {
        self.generation
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    pub fn row(&self, index: i32) -> Option<&Row> {
        usize::try_from(index).ok().and_then(|i| self.rows.get(i))
    }

    pub fn game_lines(&self) -> Vec<String> {
        self.games.iter().map(|g| game_line(g)).collect()
    }

    pub fn ticked_count(&self) -> i32 {
        self.rows.iter().filter(|r| r.present && r.ticked).count() as i32
    }

    pub fn plugged_count(&self) -> i32 {
        self.rows.iter().filter(|r| r.present).count() as i32
    }

    pub fn summary(&self) -> String {
        format!(
            "{} of {} plugged-in devices ticked",
            self.ticked_count(),
            self.plugged_count()
        )
    }

    pub fn running(&self) -> bool {
        self.running
    }

    pub fn done(&self) -> bool {
        self.done
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    const STICK_HID: &str = "HID\\VID_231D&PID_3201\\A&1&0000";
    const STICK_USB: &str = "USB\\VID_231D&PID_3201\\9&1D65FFE4&0&3";
    const PEDAL_HID: &str = "HID\\VID_06A3&PID_0763\\B&2&0000";
    const PEDAL_USB: &str = "USB\\VID_06A3&PID_0763\\5&ABC&0&1";
    const THR_HID: &str = "HID\\VID_044F&PID_0404\\C&3&0000";
    const THR_USB: &str = "USB\\VID_044F&PID_0404\\6&DEF&0&2";
    const PAD_HID: &str = "HID\\VID_045E&PID_0B12&IG_00\\D&4&0000";
    const PAD_USB: &str = "USB\\VID_045E&PID_0B12\\7&123&0&4";

    fn dev(usb: &str, hid: &str, name: &str, vid: u32, pid: u32) -> Device {
        Device {
            usb_id: usb.into(),
            hid_ids: vec![hid.into()],
            name: name.into(),
            windows_name: "USB Input Device".into(),
            vid,
            pid,
            ..Device::default()
        }
    }

    fn all() -> Vec<Device> {
        vec![
            dev(STICK_USB, STICK_HID, "B Stick", 0x231D, 0x3201),
            dev(PEDAL_USB, PEDAL_HID, "A Pedals", 0x06A3, 0x0763),
            dev(THR_USB, THR_HID, "C Throttle", 0x044F, 0x0404),
            dev(
                PAD_USB,
                PAD_HID,
                "D Xbox Wireless Controller",
                0x045E,
                0x0B12,
            ),
        ]
    }

    /// Fake `gremlin.device_reset`: a plugged list, the hidden ids it marks, canned reset
    /// results.
    struct Fake {
        plugged: Mutex<Vec<String>>,
        resets: Mutex<Vec<Vec<String>>>,
        answer: Mutex<Result<Vec<Entry>, String>>,
        backs: Mutex<Vec<String>>,
        unreadable: Mutex<bool>,
        listed: AtomicUsize,
    }

    impl Fake {
        fn new(plugged: &[&str]) -> Self {
            Self {
                plugged: Mutex::new(plugged.iter().map(|s| s.to_string()).collect()),
                resets: Mutex::default(),
                answer: Mutex::new(Ok(Vec::new())),
                backs: Mutex::default(),
                unreadable: Mutex::new(false),
                listed: AtomicUsize::new(0),
            }
        }
        fn plug(&self, plugged: &[&str]) {
            *self.plugged.lock().unwrap() = plugged.iter().map(|s| s.to_string()).collect();
        }
    }

    impl ResetBackend for Fake {
        fn list_devices(
            &self,
            hidden: &[String],
            _names: &HashMap<String, String>,
        ) -> Option<Vec<Device>> {
            self.listed.fetch_add(1, Ordering::SeqCst);
            if *self.unreadable.lock().unwrap() {
                return None;
            }
            let plugged = self.plugged.lock().unwrap();
            let mut out: Vec<Device> = all()
                .into_iter()
                .filter(|d| plugged.contains(&d.usb_id))
                .map(|mut d| {
                    d.hidden = d.hid_ids.iter().any(|h| hidden.contains(h));
                    d
                })
                .collect();
            // The real listing is sorted by name.
            out.sort_by_key(|d| casefold(&d.name));
            Some(out)
        }
        fn running_games(&self, games: &[String]) -> Option<Vec<String>> {
            Some(
                games
                    .iter()
                    .map(|g| g.rsplit('\\').next().unwrap().into())
                    .collect(),
            )
        }
        fn reset(&self, devices: &[Device]) -> Result<Vec<Entry>, String> {
            self.resets
                .lock()
                .unwrap()
                .push(devices.iter().map(|d| d.usb_id.clone()).collect());
            self.answer.lock().unwrap().clone()
        }
        fn report_back(&self, device: &Device) {
            self.backs.lock().unwrap().push(device.usb_id.clone());
        }
    }

    fn ok(usb: &str, back: Option<f64>) -> Entry {
        Entry {
            usb_id: usb.into(),
            text: match back {
                Some(s) => format!("reset ✓ · back after {s:.1} s"),
                None => "reset ✓ · not back after 10 s".into(),
            },
            outcome: "ok".into(),
            back_after: back,
        }
    }

    fn restart(usb: &str) -> Entry {
        Entry {
            usb_id: usb.into(),
            text: "needs a Windows restart, or unplug it and plug it back in".into(),
            outcome: "restart".into(),
            back_after: None,
        }
    }

    fn open(fake: &Fake, hidden: &[&str]) -> ResetWindow {
        let mut w = ResetWindow::new();
        w.load(
            fake,
            hidden.iter().map(|s| s.to_string()).collect(),
            &[],
            HashMap::new(),
        );
        w
    }

    fn usb_ids(w: &ResetWindow) -> Vec<&str> {
        w.rows().iter().map(|r| r.usb_id.as_str()).collect()
    }

    fn row<'a>(w: &'a ResetWindow, usb: &str) -> &'a Row {
        w.rows().iter().find(|r| r.usb_id == usb).unwrap()
    }

    #[test]
    fn unplugged_row_disappears_and_plugged_row_appears() {
        // S144: the list follows the device-change signal both ways.
        let fake = Fake::new(&[STICK_USB, PEDAL_USB]);
        let mut w = open(&fake, &[STICK_HID]);
        assert_eq!(usb_ids(&w), [PEDAL_USB, STICK_USB]);
        fake.plug(&[STICK_USB]);
        w.device_change(&fake);
        assert_eq!(usb_ids(&w), [STICK_USB]);
        assert_eq!(w.summary(), "1 of 1 plugged-in devices ticked");
        fake.plug(&[STICK_USB, THR_USB]);
        w.device_change(&fake);
        assert_eq!(usb_ids(&w), [STICK_USB, THR_USB]);
    }

    #[test]
    fn a_new_hidden_device_arrives_ticked_and_footer_follows() {
        let fake = Fake::new(&[STICK_USB, PEDAL_USB]);
        let mut w = open(&fake, &[STICK_HID, THR_HID]);
        assert_eq!(w.ticked_count(), 1);
        fake.plug(&[STICK_USB, PEDAL_USB, THR_USB]);
        w.device_change(&fake);
        assert!(row(&w, THR_USB).ticked);
        assert_eq!(w.ticked_count(), 2);
        assert_eq!(w.summary(), "2 of 3 plugged-in devices ticked");
    }

    #[test]
    fn a_tick_survives_a_device_change() {
        let fake = Fake::new(&[STICK_USB, PEDAL_USB]);
        let mut w = open(&fake, &[]);
        w.set_ticked(0, true);
        fake.plug(&[STICK_USB, PEDAL_USB, THR_USB]);
        w.device_change(&fake);
        assert!(row(&w, PEDAL_USB).ticked);
    }

    #[test]
    fn a_hidden_change_follows_the_device_not_the_row() {
        // The row keeps its tick; only its "hidden" tag is read again.
        let fake = Fake::new(&[STICK_USB, PEDAL_USB]);
        let mut w = open(&fake, &[STICK_HID]);
        assert!(row(&w, STICK_USB).hidden && row(&w, STICK_USB).ticked);
        w.hidden.clear();
        w.device_change(&fake);
        assert!(!row(&w, STICK_USB).hidden && row(&w, STICK_USB).ticked);
    }

    #[test]
    fn an_unreadable_list_changes_nothing() {
        let fake = Fake::new(&[STICK_USB, PEDAL_USB]);
        let mut w = open(&fake, &[]);
        let before = w.generation();
        *fake.unreadable.lock().unwrap() = true;
        w.device_change(&fake);
        assert_eq!(usb_ids(&w).len(), 2);
        assert_eq!(w.generation(), before);
        // Opening with an unreadable list shows no rows.
        let mut w2 = ResetWindow::new();
        w2.load(&fake, Vec::new(), &[], HashMap::new());
        assert!(w2.rows().is_empty());
    }

    #[test]
    fn only_present_ticked_rows_count_and_are_reset() {
        let fake = Fake::new(&[STICK_USB, PEDAL_USB]);
        let mut w = open(&fake, &[STICK_HID, PEDAL_HID]);
        assert_eq!(w.start_reset().unwrap().len(), 2);
        assert!(w.running());
        // Running or done: nothing starts again, nothing can be ticked.
        assert!(w.start_reset().is_none());
        w.set_ticked(0, false);
        assert!(row(&w, PEDAL_USB).ticked);
        // Nothing ticked: nothing to do.
        let mut none = open(&fake, &[]);
        assert!(none.start_reset().is_none());
        assert!(!none.running());
    }

    #[test]
    fn a_row_being_reset_stays_until_its_result_is_in() {
        // RW2a.
        let fake = Fake::new(&[STICK_USB, PEDAL_USB]);
        let mut w = open(&fake, &[STICK_HID]);
        assert_eq!(w.start_reset().unwrap()[0].usb_id, STICK_USB);
        assert_eq!(row(&w, STICK_USB).result, "resetting…");
        fake.plug(&[PEDAL_USB]); // the stick restarts: gone for a moment
        w.device_change(&fake);
        assert_eq!(usb_ids(&w), [PEDAL_USB, STICK_USB]);
        assert_eq!(row(&w, STICK_USB).result, "resetting…");
        // The footer counts only the plugged-in ones.
        assert_eq!(w.plugged_count(), 1);
        fake.plug(&[STICK_USB, PEDAL_USB]);
        w.device_change(&fake);
        w.take_results(&[Outcome::from(&ok(STICK_USB, Some(0.0)))]);
        let r = row(&w, STICK_USB);
        assert_eq!(r.result, "reset ✓ · back after 0.0 s");
        assert_eq!(r.result_kind, "ok");
        assert!(!r.busy);
        assert!(w.done() && !w.running());
        assert!(fake.backs.lock().unwrap().is_empty());
    }

    #[test]
    fn a_device_not_back_that_comes_back_says_so_and_logs_it() {
        // RW3, both ways a result can wait.
        for (entry, first) in [
            (ok(STICK_USB, None), "reset ✓ · not back after 10 s"),
            (
                restart(STICK_USB),
                "needs a Windows restart, or unplug it and plug it back in",
            ),
        ] {
            let restart_case = entry.outcome == "restart";
            let fake = Fake::new(&[STICK_USB, PEDAL_USB]);
            let mut w = open(&fake, &[STICK_HID]);
            let chosen = w.start_reset().unwrap();
            assert_eq!(chosen.len(), 1);
            if !restart_case {
                fake.plug(&[PEDAL_USB]); // not back within the wait
            }
            w.take_results(&[Outcome::from(&entry)]);
            assert_eq!(row(&w, STICK_USB).result, first);
            fake.plug(&[PEDAL_USB]); // still away (or unplugged by the user)
            w.device_change(&fake);
            assert_eq!(row(&w, STICK_USB).result, first);
            assert!(!row(&w, STICK_USB).present);
            fake.plug(&[STICK_USB, PEDAL_USB]);
            w.device_change(&fake);
            let r = row(&w, STICK_USB);
            assert_eq!(r.result, "back ✓ (plugged back in)");
            assert_eq!(r.result_kind, "ok");
            assert_eq!(*fake.backs.lock().unwrap(), [STICK_USB]);
            // Logged once: a later change adds no line.
            w.device_change(&fake);
            assert_eq!(fake.backs.lock().unwrap().len(), 1);
        }
    }

    #[test]
    fn a_not_back_result_for_a_device_still_there_waits_for_it_to_return() {
        // "ok" with no back time while the device is already listed again: the next change
        // reads it as back (Python: awaitBack == "notback").
        let fake = Fake::new(&[STICK_USB, PEDAL_USB]);
        let mut w = open(&fake, &[STICK_HID]);
        w.start_reset();
        w.take_results(&[Outcome::from(&ok(STICK_USB, None))]);
        w.device_change(&fake);
        assert_eq!(row(&w, STICK_USB).result, BACK_TEXT);
    }

    #[test]
    fn a_restart_result_needs_the_device_to_go_first() {
        let fake = Fake::new(&[STICK_USB, PEDAL_USB]);
        let mut w = open(&fake, &[STICK_HID]);
        w.start_reset();
        w.take_results(&[Outcome::from(&restart(STICK_USB))]);
        // Still plugged in: the text stays.
        w.device_change(&fake);
        assert_ne!(row(&w, STICK_USB).result, BACK_TEXT);
        assert!(fake.backs.lock().unwrap().is_empty());
    }

    #[test]
    fn results_map_to_colours_and_waits() {
        let mk = |outcome: &str, back: Option<f64>| {
            Outcome::from(&Entry {
                usb_id: "U".into(),
                text: "t".into(),
                outcome: outcome.into(),
                back_after: back,
            })
        };
        assert_eq!(
            (mk("ok", Some(1.0)).kind, mk("ok", Some(1.0)).await_back),
            ("ok", "")
        );
        assert_eq!(
            (mk("ok", None).kind, mk("ok", None).await_back),
            ("ok", "notback")
        );
        assert_eq!(
            (mk("restart", None).kind, mk("restart", None).await_back),
            ("warn", "restart")
        );
        assert_eq!(mk("not_found", None).kind, "warn");
        assert_eq!(mk("declined", None).kind, "warn");
        assert_eq!(mk("declined", None).await_back, "");
        assert_eq!(mk("failed", None).kind, "bad");
        assert_eq!(mk("anything else", None).kind, "bad");
    }

    #[test]
    fn a_failed_reset_shows_on_every_device() {
        let fake = Fake::new(&[STICK_USB, PEDAL_USB]);
        *fake.answer.lock().unwrap() = Err("boom".into());
        let mut w = open(&fake, &[STICK_HID, PEDAL_HID]);
        let chosen = w.start_reset().unwrap();
        let out = run_reset(&fake, &chosen);
        assert_eq!(*fake.resets.lock().unwrap(), [[PEDAL_USB, STICK_USB]]);
        w.take_results(&out);
        for usb in [STICK_USB, PEDAL_USB] {
            let r = row(&w, usb);
            assert_eq!(
                (r.result.as_str(), r.result_kind.as_str()),
                ("failed: boom", "bad")
            );
        }
    }

    #[test]
    fn a_result_for_an_id_matches_in_any_case() {
        let fake = Fake::new(&[STICK_USB]);
        let mut w = open(&fake, &[STICK_HID]);
        w.start_reset();
        w.take_results(&[Outcome::from(&ok(&STICK_USB.to_lowercase(), Some(1.0)))]);
        assert_eq!(row(&w, STICK_USB).result, "reset ✓ · back after 1.0 s");
    }

    #[test]
    fn xbox_pads_start_unticked_with_a_note() {
        // S145: hidden or not, an Xbox pad (VID 045E) is not ticked; it can be.
        let fake = Fake::new(&[STICK_USB, PAD_USB]);
        let mut w = open(&fake, &[STICK_HID, PAD_HID]);
        let pad = row(&w, PAD_USB);
        assert!(!pad.ticked && pad.hidden);
        assert_eq!(
            pad.note,
            "Xbox pads can't be restarted live: unplug and plug back in"
        );
        assert_eq!(row(&w, STICK_USB).note, "");
        let index = usb_ids(&w).iter().position(|u| *u == PAD_USB).unwrap();
        w.set_ticked(index as i32, true);
        assert!(row(&w, PAD_USB).ticked);
    }

    #[test]
    fn an_xbox_pad_plugged_in_later_is_unticked() {
        let fake = Fake::new(&[STICK_USB, PEDAL_USB]);
        let mut w = open(&fake, &[PAD_HID]);
        fake.plug(&[STICK_USB, PEDAL_USB, PAD_USB]);
        w.device_change(&fake);
        let pad = row(&w, PAD_USB);
        assert!(!pad.ticked && pad.note == XBOX_NOTE);
    }

    #[test]
    fn the_signal_is_let_go_when_the_window_closes() {
        let fake = Fake::new(&[STICK_USB]);
        let mut w = open(&fake, &[]);
        assert!(w.following());
        w.detach();
        assert!(!w.following());
        w.load(&fake, Vec::new(), &[], HashMap::new());
        assert!(w.following());
    }

    #[test]
    fn opening_again_starts_over() {
        let fake = Fake::new(&[STICK_USB, PEDAL_USB]);
        let mut w = open(&fake, &[STICK_HID]);
        w.start_reset();
        w.take_results(&[Outcome::from(&ok(STICK_USB, Some(1.0)))]);
        assert!(w.done());
        w.load(&fake, vec![STICK_HID.into()], &[], HashMap::new());
        assert!(!w.done() && !w.running());
        assert_eq!(row(&w, STICK_USB).result, "");
        assert!(row(&w, STICK_USB).ticked);
    }

    #[test]
    fn game_lines_name_the_running_games() {
        let fake = Fake::new(&[]);
        let mut w = ResetWindow::new();
        w.load(
            &fake,
            Vec::new(),
            &["D:\\StarCitizen\\LIVE\\Bin64\\StarCitizen.exe".to_string()],
            HashMap::new(),
        );
        assert_eq!(
            w.game_lines(),
            ["StarCitizen.exe is running and will lose these devices for a moment."]
        );
    }

    #[test]
    fn rows_sort_by_name_ignoring_case() {
        let fake = Fake::new(&[STICK_USB, PEDAL_USB, THR_USB]);
        let mut w = open(&fake, &[]);
        fake.plug(&[THR_USB, STICK_USB, PEDAL_USB]);
        w.device_change(&fake);
        assert_eq!(usb_ids(&w), [PEDAL_USB, STICK_USB, THR_USB]);
        assert_eq!(casefold("Straße"), "strasse");
    }

    #[test]
    fn the_vid_pid_text_is_four_digits_each() {
        let fake = Fake::new(&[STICK_USB]);
        let w = open(&fake, &[]);
        assert_eq!(w.rows()[0].vid_pid, "231D · 3201");
    }

    #[test]
    fn the_texts_are_the_approved_ones() {
        assert_eq!(
            WARNING,
            "The ticked USB devices will be reset. Center your sticks before you press Reset: \
while a device restarts, the program keeps its axes where they were and releases its buttons."
        );
        assert_eq!(PERMISSION, "Windows may ask for administrator permission.");
        assert_eq!(
            game_line("X.exe"),
            "X.exe is running and will lose these devices for a moment."
        );
    }

    #[test]
    fn a_tick_outside_the_list_does_nothing() {
        let fake = Fake::new(&[STICK_USB]);
        let mut w = open(&fake, &[]);
        let gen = w.generation();
        w.set_ticked(5, true);
        w.set_ticked(-1, true);
        assert_eq!(w.generation(), gen);
        assert!(w.row(0).is_some() && w.row(1).is_none() && w.row(-1).is_none());
    }
}
