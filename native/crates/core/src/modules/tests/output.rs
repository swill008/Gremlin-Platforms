// SPDX-License-Identifier: GPL-3.0-only

//! The output module: what is sent, claimed and reported for a vJoy.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use serde_json::json;

use super::{temp_folder, write_module};
use crate::clock::{Clock, VirtualClock};
use crate::event::{HatDirection, InputType, InputValue};
use crate::modules::{
    dest_last_change, xbox_output_enabled, Claim, Kind, OpenError, OutputModule, VJoyDevices,
    WriteOutcome, XboxPads, KEEP_ALIVE,
};
use crate::output::{VJoyWrite, VJoyWriter, XboxTarget, XboxValue, XboxWriter};
use crate::run_scope::{HostTimer, RunScope, TimerHost};
use crate::sync::lock;

// ---- Output module ----

#[derive(Default)]
pub(super) struct FakeDevices {
    held: Mutex<BTreeSet<u32>>,
    pub(super) busy: Mutex<BTreeSet<u32>>,
    pub(super) writes: Mutex<Vec<(u32, VJoyWrite)>>,
    refreshed: Mutex<Vec<u32>>,
    pub(super) acquired: Mutex<u32>,
    /// Turned off in the vJoy configuration tool: the device list still has them.
    pub(super) driver_off: Mutex<BTreeSet<u32>>,
    taken: Mutex<BTreeSet<u32>>,
    /// The driver fails: opening and writing give this error.
    pub(super) failing: Mutex<Option<String>>,
    /// How many times the driver's device list was read (`listed_ids`).
    pub(super) lists: Mutex<u32>,
    /// vJoy devices the driver lists besides 1 and 2.
    pub(super) added: Mutex<BTreeSet<u32>>,
    /// Device id (as a module stores it) -> its vJoy number, when the driver lists that vJoy.
    pub(super) guids: Mutex<BTreeMap<String, u32>>,
}

impl VJoyDevices for FakeDevices {
    fn owned(&self, vjoy_id: u32) -> bool {
        !lock(&self.taken).contains(&vjoy_id)
    }
    fn listed(&self, vjoy_id: u32) -> bool {
        vjoy_id <= 2 && !lock(&self.driver_off).contains(&vjoy_id)
    }
    fn in_device_list(&self, vjoy_id: u32) -> bool {
        vjoy_id <= 2
    }
    fn listed_ids(&self) -> Vec<u32> {
        *lock(&self.lists) += 1;
        let off = lock(&self.driver_off).clone();
        let mut ids: BTreeSet<u32> = [1, 2].into();
        ids.extend(lock(&self.added).iter().copied());
        ids.into_iter().filter(|id| !off.contains(id)).collect()
    }
    fn vjoy_of_guid_in(&self, ids: &[u32], guid: &str) -> Option<u32> {
        let id = *lock(&self.guids).get(guid)?;
        ids.contains(&id).then_some(id)
    }
    fn in_device_list_among(&self, ids: &[u32], vjoy_id: u32) -> bool {
        vjoy_id <= 2 || ids.contains(&vjoy_id)
    }
    /// Axes 1, 2 and 6 (sparse).
    fn axis_at(&self, _: u32, linear_index: u32) -> Option<u32> {
        [1, 2, 6]
            .get(usize::try_from(linear_index).ok()?.checked_sub(1)?)
            .copied()
    }
    fn vjoy_of_guid(&self, _: &str) -> Option<u32> {
        None
    }
    fn acquire(&self, vjoy_id: u32) -> Result<(), OpenError> {
        if lock(&self.busy).contains(&vjoy_id) {
            return Err(OpenError::Busy("busy".into()));
        }
        let failing = lock(&self.failing).clone();
        if let Some(text) = failing {
            return Err(OpenError::Failed(text));
        }
        *lock(&self.acquired) += 1;
        lock(&self.held).insert(vjoy_id);
        Ok(())
    }
    fn relinquish(&self, vjoy_id: u32) {
        lock(&self.held).remove(&vjoy_id);
    }
    fn has(&self, _: u32, kind: Kind, id: u32) -> bool {
        kind != Kind::Hat || id <= 2
    }
    fn write(&self, vjoy_id: u32, write: VJoyWrite) -> Result<(), String> {
        let failing = lock(&self.failing).clone();
        if let Some(text) = failing {
            return Err(text);
        }
        lock(&self.writes).push((vjoy_id, write));
        Ok(())
    }
    fn value(&self, vjoy_id: u32, _: Kind, id: u32) -> Option<InputValue> {
        lock(&self.writes).iter().rev().find_map(|(v, w)| match w {
            VJoyWrite::Button(n, p) if *v == vjoy_id && *n == id => Some(InputValue::Button(*p)),
            _ => None,
        })
    }
    fn held_elsewhere(&self, vjoy_id: u32) -> bool {
        lock(&self.busy).contains(&vjoy_id) && !lock(&self.held).contains(&vjoy_id)
    }
    fn refresh(&self, vjoy_id: u32) -> Result<(), String> {
        lock(&self.refreshed).push(vjoy_id);
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct FakePads {
    sent: Mutex<Vec<(u32, XboxTarget)>>,
    pub(super) plugged: Mutex<BTreeSet<u32>>,
    /// The index the bus answers for a plugged pad (`None`: the n-th plugged pad's n).
    index: Mutex<Option<u32>>,
    /// The pads unplugged one by one, in order.
    removed: Mutex<Vec<u32>>,
}

impl XboxPads for FakePads {
    fn apply(&self, pad_id: u32, target: XboxTarget, _: XboxValue) -> Result<(), String> {
        lock(&self.plugged).insert(pad_id);
        lock(&self.sent).push((pad_id, target));
        Ok(())
    }
    fn plugged(&self) -> Vec<u32> {
        lock(&self.plugged).iter().copied().collect()
    }
    fn user_index(&self, pad_id: u32) -> Option<u32> {
        let plugged = lock(&self.plugged);
        let at = plugged.iter().position(|&p| p == pad_id)?;
        Some((*lock(&self.index)).unwrap_or(at as u32))
    }
    fn remove_all(&self) {
        lock(&self.plugged).clear();
    }
    fn remove(&self, pad: u8) {
        lock(&self.plugged).remove(&u32::from(pad));
        lock(&self.removed).push(u32::from(pad));
    }
}

/// Run timers that only remember their delays (the keep-alive's checks are called by
/// hand).
#[derive(Default)]
pub(super) struct Host {
    pub(super) delays: Mutex<Vec<Duration>>,
    pub(super) clock: Option<Arc<dyn Clock>>,
}

pub(super) struct NoTimer;

impl HostTimer for NoTimer {
    fn cancel(&self) {}
}

impl TimerHost for Host {
    fn schedule(
        &self,
        _: &str,
        delay: Duration,
        _: Box<dyn FnOnce() + Send>,
    ) -> Box<dyn HostTimer> {
        lock(&self.delays).push(delay);
        Box::new(NoTimer)
    }
    fn clock(&self) -> Arc<dyn Clock> {
        self.clock.clone().unwrap()
    }
}

pub(super) struct Rig {
    pub(super) module: OutputModule,
    pub(super) devices: Arc<FakeDevices>,
    pads: Arc<FakePads>,
    pub(super) clock: VirtualClock,
    pub(super) host: Arc<Host>,
    pub(super) scope: RunScope,
    pub(super) folder: PathBuf,
}

pub(super) fn rig(tag: &str) -> Rig {
    let folder = temp_folder(tag);
    write_module(
        &folder,
        "vJoy 1",
        json!({"device": "vJoy 1", "direction": "dest",
               "claim": {"buttons": [1, 2], "axes": [1], "hats": [1, 5]}}),
        Some("name:vjoy_1"),
    );
    write_module(
        &folder,
        "vJoy 2",
        json!({"device": "vJoy 2", "direction": "dest", "claim": {}}),
        Some("name:vjoy_2"),
    );
    let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::from_secs(1000));
    let devices = Arc::new(FakeDevices::default());
    let pads = Arc::new(FakePads::default());
    let module = OutputModule::new(
        devices.clone(),
        pads.clone(),
        Arc::new(clock.clone()),
        &folder,
    );
    let host = Arc::new(Host {
        delays: Mutex::default(),
        clock: Some(Arc::new(clock.clone())),
    });
    let scope = RunScope::new();
    scope.set_host(host.clone());
    Rig {
        module,
        devices,
        pads,
        clock,
        host,
        scope,
        folder,
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

// A vJoy write after Stop sends nothing; during a Run it is
// sent; an Xbox write after Stop plugs no pad, during a Run reaches it.
#[test]
fn nothing_is_sent_while_stopped() {
    let mut r = rig("stopped");
    assert!(!r.module.write_vjoy(1, VJoyWrite::Button(1, true)));
    assert!(!r
        .module
        .write_xbox(1, XboxTarget::A, XboxValue::Button(true)));
    assert!(lock(&r.devices.writes).is_empty());
    assert!(r.pads.plugged().is_empty());
    assert_eq!(r.module.run_started(r.scope.clone()), vec![1]);
    assert!(r.module.write_vjoy(1, VJoyWrite::Button(1, true)));
    assert!(r
        .module
        .write_xbox(1, XboxTarget::A, XboxValue::Button(true)));
    assert_eq!(lock(&r.devices.writes).len(), 1);
    assert_eq!(r.pads.plugged(), vec![1]);
    r.module.run_stopped();
    assert!(!r.module.vjoy_held(1));
    assert!(lock(&r.devices.held).is_empty());
    assert!(r.pads.plugged().is_empty());
    assert!(!r.module.write_vjoy(1, VJoyWrite::Button(1, true)));
}

// G6 (03 S41): Home's card says "vJoy in use by another program" from the driver's answer
// and only for a device the program does not hold itself. Fails on old code: the world
// answered false for every id (`vjoy_in_use_elsewhere` had no owner here).
#[test]
fn a_vjoy_another_program_holds_is_told_by_the_output_module() {
    let r = rig("elsewhere");
    assert!(!r.module.vjoy_in_use_elsewhere(1));
    lock(&r.devices.busy).insert(1);
    assert!(r.module.vjoy_in_use_elsewhere(1));
    assert!(!r.module.vjoy_in_use_elsewhere(2));
}

// G6: the claimed controls of a held vJoy, axes then buttons, as `output.vjoy_state`
// reads them; nothing for a device the program does not hold. Fails on old code: the
// world's `vjoy_state` answered null for every device.
#[test]
fn the_claimed_values_of_a_held_vjoy_are_read_axes_then_buttons() {
    let mut r = rig("state");
    let claim = Claim {
        buttons: [1, 2].into(),
        axes: [1].into(),
        ..Claim::default()
    };
    assert!(r.module.vjoy_state(1, &claim).is_empty());
    assert_eq!(r.module.run_started(r.scope.clone()), vec![1]);
    assert!(r.module.write_vjoy(1, VJoyWrite::Button(2, true)));
    assert_eq!(
        r.module.vjoy_state(1, &claim),
        vec![
            (Kind::Axis, 1, 0.0),
            (Kind::Button, 1, 0.0),
            (Kind::Button, 2, 1.0)
        ]
    );
    r.module.run_stopped();
    assert!(r.module.vjoy_state(1, &claim).is_empty());
}

// S153: a press and release between two reads is reported once, then cleared; a hat is
// reported by number; nothing for a vJoy not held. Fails on old code: `vjoy_taps` did
// not exist (and nothing marked presses), so the viewer saw only the value at the poll.
#[test]
fn a_quick_tap_between_two_reads_is_reported_once_then_cleared() {
    let mut r = rig("taps");
    assert!(r.module.vjoy_taps(1).is_empty());
    assert_eq!(r.module.run_started(r.scope.clone()), vec![1]);
    assert!(r.module.write_vjoy(1, VJoyWrite::Button(2, true)));
    assert!(r.module.write_vjoy(1, VJoyWrite::Button(2, false)));
    assert_eq!(r.module.vjoy_taps(1), vec![(Kind::Button, 2)]);
    assert!(r.module.vjoy_taps(1).is_empty());
    // A release alone marks nothing.
    assert!(r.module.write_vjoy(1, VJoyWrite::Button(1, false)));
    assert!(r.module.vjoy_taps(1).is_empty());
}

#[test]
fn a_hat_tap_is_reported_by_hat_number_and_a_vjoy_not_held_has_none() {
    let mut r = rig("taps_hat");
    assert_eq!(r.module.run_started(r.scope.clone()), vec![1]);
    r.module
        .write_vjoy(1, VJoyWrite::Hat(1, HatDirection::North));
    r.module
        .write_vjoy(1, VJoyWrite::Hat(1, HatDirection::Center));
    assert!(r.module.write_vjoy(1, VJoyWrite::Button(1, true)));
    assert_eq!(
        r.module.vjoy_taps(1),
        vec![(Kind::Button, 1), (Kind::Hat, 1)]
    );
    assert!(r.module.vjoy_taps(2).is_empty());
    r.module.write_vjoy(1, VJoyWrite::Button(1, true));
    r.module.run_stopped();
    assert!(r.module.vjoy_taps(1).is_empty());
}

// G6: `gate.dest_last_change`: a button that went on first, then an axis that moved more
// than 0.04; nothing while either state is empty (the first poll). Fails on old code: the
// world answered None always, so a card's last line never named an output change.
#[test]
fn the_last_change_of_an_output_is_the_first_button_on_else_the_first_axis_moved() {
    let before = [(Kind::Axis, 1, 0.0), (Kind::Button, 1, 0.0)];
    assert_eq!(dest_last_change(&[], &before), None);
    assert_eq!(dest_last_change(&before, &[]), None);
    let both = [(Kind::Axis, 1, 0.5), (Kind::Button, 1, 1.0)];
    assert_eq!(dest_last_change(&before, &both), Some((Kind::Button, 1)));
    let axis = [(Kind::Axis, 1, 0.5), (Kind::Button, 1, 0.0)];
    assert_eq!(dest_last_change(&before, &axis), Some((Kind::Axis, 1)));
    // Within the 0.04 step, or a button already on: no change.
    let small = [(Kind::Axis, 1, 0.04), (Kind::Button, 1, 0.0)];
    assert_eq!(dest_last_change(&before, &small), None);
    let held = [(Kind::Axis, 1, 0.0), (Kind::Button, 1, 1.0)];
    assert_eq!(dest_last_change(&held, &held), None);
    // A button missing from the old state counts as off; an axis missing is skipped.
    assert_eq!(
        dest_last_change(
            &[(Kind::Axis, 1, 0.0)],
            &[(Kind::Axis, 1, 0.0), (Kind::Button, 3, 1.0)]
        ),
        Some((Kind::Button, 3))
    );
    assert_eq!(
        dest_last_change(&[(Kind::Button, 1, 0.0)], &[(Kind::Axis, 1, 0.9)]),
        None
    );
}

// output.xbox_slot (02 S105, S106): the bus's 0-based user index plus 1; nothing for a pad
// that is not plugged in, and nothing for an index outside 0 to 3; asking never plugs.
#[test]
fn xbox_slot_is_the_bus_index_plus_one() {
    let mut r = rig("xbox-slot");
    assert_eq!(r.module.xbox_slot(1), None);
    assert!(r.pads.plugged().is_empty());
    assert_eq!(r.module.run_started(r.scope.clone()), vec![1]);
    assert!(r
        .module
        .write_xbox(1, XboxTarget::A, XboxValue::Button(true)));
    assert_eq!(r.module.xbox_slot(1), Some(1));
    assert_eq!(r.module.xbox_slot(2), None);
    *lock(&r.pads.index) = Some(3);
    assert_eq!(r.module.xbox_slot(1), Some(4));
    *lock(&r.pads.index) = Some(4);
    assert_eq!(r.module.xbox_slot(1), None);
    assert_eq!(r.pads.plugged(), vec![1]);
}

// output.reset_vjoy (the device list, when the vJoy devices changed): every held vJoy
// is released; the Xbox pads stay plugged in.
#[test]
fn reset_vjoy_releases_vjoy_only() {
    let mut r = rig("reset-vjoy");
    assert_eq!(r.module.run_started(r.scope.clone()), vec![1]);
    assert!(r
        .module
        .write_xbox(1, XboxTarget::A, XboxValue::Button(true)));
    r.module.reset_vjoy();
    assert!(!r.module.vjoy_held(1));
    assert!(lock(&r.devices.held).is_empty());
    assert_eq!(r.pads.plugged(), vec![1]);
    assert!(r.module.keep_alive_armed().is_empty());
}

// output._passes / S106: unclaimed outputs are blocked; a device with no claim is not
// opened at Run start; a control the device lacks is missing.
#[test]
fn only_claimed_outputs_are_written() {
    let r = rig("claims");
    r.module.run_started(r.scope.clone());
    assert!(!r.module.vjoy_held(2), "vJoy 2 claims nothing: not opened");
    assert_eq!(
        r.module.write_vjoy_outcome(1, VJoyWrite::Button(3, true)),
        WriteOutcome::NotClaimed
    );
    assert_eq!(
        r.module.write_vjoy_outcome(1, VJoyWrite::Axis(1, 0.5)),
        WriteOutcome::Written
    );
    assert!(matches!(
        r.module
            .write_vjoy_outcome(1, VJoyWrite::Hat(5, HatDirection::North)),
        WriteOutcome::Missing(_)
    ));
    assert!(matches!(
        r.module.write_vjoy_outcome(3, VJoyWrite::Button(1, true)),
        WriteOutcome::NotClaimed
    ));
    assert_eq!(r.module.vjoy_module_name(1), "vJoy 1");
}

// output.vjoy_value: neutral when unclaimed or not held; a read never opens a device.
#[test]
fn reads_never_open_a_device() {
    let mut r = rig("reads");
    assert_eq!(
        r.module.vjoy_value(1, InputType::JoystickButton, 1),
        InputValue::Button(false)
    );
    assert_eq!(*lock(&r.devices.acquired), 0);
    r.module.run_started(r.scope.clone());
    r.module.write_vjoy(1, VJoyWrite::Button(1, true));
    assert_eq!(
        r.module.vjoy_value(1, InputType::JoystickButton, 1),
        InputValue::Button(true)
    );
    assert_eq!(
        r.module.vjoy_value(1, InputType::JoystickAxis, 4),
        InputValue::Axis(0.0)
    );
}

// output.vjoy_lost: only a device the program opened and no longer owns; one not
// opened yet is not lost (05 S83).
#[test]
fn a_vjoy_is_lost_only_after_it_was_opened_and_taken() {
    let mut r = rig("lost");
    lock(&r.devices.taken).insert(1);
    assert!(!r.module.vjoy_lost(1));
    r.module.run_started(r.scope.clone());
    r.module.write_vjoy(1, VJoyWrite::Button(1, true));
    assert!(r.module.vjoy_lost(1));
    lock(&r.devices.taken).clear();
    assert!(!r.module.vjoy_lost(1));
}

// output._open_vjoy: a busy device is retried every 3 s, not on every write.
#[test]
fn a_busy_vjoy_is_tried_again_after_a_few_seconds() {
    let mut r = rig("busy");
    lock(&r.devices.busy).insert(1);
    assert!(r.module.run_started(r.scope.clone()).is_empty());
    assert!(r.module.vjoy_busy_told(1));
    lock(&r.devices.busy).clear();
    assert!(!r.module.write_vjoy(1, VJoyWrite::Button(1, true)));
    r.clock.step(Duration::from_secs(3));
    assert!(r.module.write_vjoy(1, VJoyWrite::Button(1, true)));
}

#[test]
fn only_pads_that_are_on_are_sent_to() {
    let mut r = rig("pads");
    r.module.run_started(r.scope.clone());
    assert_eq!(r.module.xbox_pads_on(), vec![1]);
    assert!(!r
        .module
        .write_xbox(2, XboxTarget::A, XboxValue::Button(true)));
    write_module(
        &r.folder,
        "Xbox 360 2",
        json!({"device": "Xbox 360 2", "direction": "dest"}),
        None,
    );
    r.module.refresh();
    assert_eq!(r.module.xbox_pads_on(), vec![1, 2]);
    assert!(r
        .module
        .write_xbox(2, XboxTarget::A, XboxValue::Button(true)));
}

// output.xbox_pad_label (the "Not sent: <pad> is off in Xbox Setup" line names the pad
// so): the pad's Xbox output module's name, else its name to be.
#[test]
fn a_pad_is_named_by_its_module_else_by_its_name_to_be() {
    let r = rig("pad-label");
    assert_eq!(r.module.xbox_pad_label(1), "Xbox 360 Controller");
    assert_eq!(r.module.xbox_pad_label(3), "Xbox 360 3");
    write_module(
        &r.folder,
        "Xbox Pad 2",
        json!({"device": "Xbox Pad 2", "direction": "dest"}),
        None,
    );
    r.module.refresh();
    assert_eq!(r.module.xbox_pad_label(2), "Xbox Pad 2");
    assert_eq!(r.module.xbox_pads_on(), vec![1, 2]);
}

// Off arms nothing and never resets; on, an idle held
// vJoy is reset after 60 s; the option applies when the profile starts.
#[test]
fn the_keep_alive_follows_the_option() {
    let r = rig("keep-off");
    r.module.run_started(r.scope.clone());
    assert!(r.module.keep_alive_armed().is_empty());
    assert!(lock(&r.host.delays).is_empty());
    r.module.set_keep_alive(true);
    assert!(
        r.module.keep_alive_armed().is_empty(),
        "applies when the profile starts"
    );
    r.module.run_stopped();
    r.scope.stop();
    r.scope.begin();
    r.module.run_started(r.scope.clone());
    assert_eq!(r.module.keep_alive_armed(), vec![1]);
    assert_eq!(*lock(&r.host.delays), vec![KEEP_ALIVE]);
}

#[test]
fn an_idle_held_vjoy_is_reset_after_60_s() {
    let mut r = rig("keep-on");
    r.module.set_keep_alive(true);
    r.module.run_started(r.scope.clone());
    let token = lock(&r.module.state).keep_alive[&1].0;
    // Written 20 s in: the check at 60 s waits until 60 s after that write.
    r.clock.step(Duration::from_secs(20));
    r.module.write_vjoy(1, VJoyWrite::Button(1, true));
    r.clock.step(Duration::from_secs(40));
    r.module.keep_alive_check(1, token);
    assert!(lock(&r.devices.refreshed).is_empty());
    assert_eq!(lock(&r.host.delays)[1], Duration::from_secs(20));
    let token = lock(&r.module.state).keep_alive[&1].0;
    r.clock.step(Duration::from_secs(20));
    r.module.keep_alive_check(1, token);
    assert_eq!(*lock(&r.devices.refreshed), vec![1]);
    assert_eq!(lock(&r.host.delays)[2], KEEP_ALIVE);
    assert_eq!(r.module.last_write_age(), Some(Duration::ZERO));
    // Released: the check arms nothing more.
    let token = lock(&r.module.state).keep_alive[&1].0;
    r.module.run_stopped();
    r.module.keep_alive_check(1, token);
    assert_eq!(lock(&r.host.delays).len(), 3);
    assert!(r.module.keep_alive_armed().is_empty());
}

/// Pad 1's Xbox output module ("Xbox 360 Controller") with Xbox Setup's switch.
fn write_xbox_output(folder: &Path, on: bool) {
    write_module(
        folder,
        "Xbox 360 Controller",
        json!({"device": "Xbox 360 Controller", "direction": "dest", "output_enabled": on}),
        None,
    );
}

// 03 S161, 06 S99: turning Xbox output off during a Run unplugs the plugged pads at once,
// counts as a write, and the next Xbox write sends nothing. Fails on old code: the switch
// wasn't read, so pad 1 stayed plugged in and the write after it reached the pad.
#[test]
fn xbox_output_off_sends_nothing_and_unplugs_the_pads() {
    let mut r = rig("xbox-output-off");
    r.module.run_started(r.scope.clone());
    assert!(r.module.xbox_output_on());
    assert!(r
        .module
        .write_xbox(1, XboxTarget::A, XboxValue::Button(true)));
    assert_eq!(r.pads.plugged(), vec![1]);
    r.clock.step(Duration::from_secs(5));
    write_xbox_output(&r.folder, false);
    r.module.refresh();
    assert!(!r.module.xbox_output_on());
    assert!(r.pads.plugged().is_empty(), "unplugged at once");
    assert_eq!(
        r.module.last_write_age(),
        Some(Duration::ZERO),
        "unplugging is a write"
    );
    let sent = lock(&r.pads.sent).len();
    assert!(!r
        .module
        .write_xbox(1, XboxTarget::A, XboxValue::Button(false)));
    assert!(r.pads.plugged().is_empty());
    assert_eq!(lock(&r.pads.sent).len(), sent, "nothing sent");
    // The count is kept while off.
    assert_eq!(r.module.xbox_pads_on(), vec![1]);
}

// 03 S142 Fix 1: lowering the number of pads unplugs the pads above it at once, during a
// Run too; the pads still on stay plugged in. Fails on old code: refresh only re-read the
// modules, so pad 2 stayed plugged in with its last report until Stop.
#[test]
fn lowering_the_pad_count_unplugs_the_pads_above_it() {
    let mut r = rig("pad-count-down");
    write_module(
        &r.folder,
        "Xbox 360 2",
        json!({"device": "Xbox 360 2", "direction": "dest"}),
        None,
    );
    r.module.run_started(r.scope.clone());
    assert_eq!(r.module.xbox_pads_on(), vec![1, 2]);
    assert!(r
        .module
        .write_xbox(1, XboxTarget::A, XboxValue::Button(true)));
    assert!(r
        .module
        .write_xbox(2, XboxTarget::A, XboxValue::Button(true)));
    assert_eq!(r.pads.plugged(), vec![1, 2]);
    fs::remove_dir_all(r.folder.join("Xbox 360 2")).unwrap();
    r.module.refresh();
    assert_eq!(r.module.xbox_pads_on(), vec![1]);
    assert_eq!(*lock(&r.pads.removed), vec![2]);
    assert_eq!(r.pads.plugged(), vec![1], "pad 1 stays plugged in");
}

// 03 S161: on again, a pad is plugged in at its next write, as at a Run start; the
// "Xbox output is off" line is said once per Run. Fails on old code: the switch wasn't
// read (it never went off, and `xbox_output_on` didn't exist).
#[test]
fn turning_xbox_output_on_again_plugs_a_pad_at_its_next_write() {
    let mut r = rig("xbox-output-on-again");
    write_xbox_output(&r.folder, false);
    r.module.run_started(r.scope.clone());
    assert!(!r.module.xbox_output_on());
    assert!(!r
        .module
        .write_xbox(1, XboxTarget::A, XboxValue::Button(true)));
    assert!(!r
        .module
        .write_xbox(1, XboxTarget::B, XboxValue::Button(true)));
    assert!(r.pads.plugged().is_empty());
    assert!(lock(&r.module.state).blocked.contains("xbox-output-off"));
    write_xbox_output(&r.folder, true);
    r.module.refresh();
    assert!(r.module.xbox_output_on());
    assert!(r.pads.plugged().is_empty(), "not plugged in until a write");
    assert!(r
        .module
        .write_xbox(1, XboxTarget::A, XboxValue::Button(true)));
    assert_eq!(r.pads.plugged(), vec![1]);
}

// 03 S161: the switch is on when pad 1's module file or its key is missing, or the file
// can't be read; off only for `false`. Fails on old code: `xbox_output_enabled` didn't
// exist.
#[test]
fn xbox_output_enabled_is_on_when_the_file_or_key_is_missing() {
    let folder = temp_folder("xbox-output-enabled");
    assert!(xbox_output_enabled(&folder), "no file");
    write_module(
        &folder,
        "Xbox 360 Controller",
        json!({"device": "Xbox 360 Controller", "direction": "dest"}),
        None,
    );
    assert!(xbox_output_enabled(&folder), "no key");
    write_xbox_output(&folder, false);
    assert!(!xbox_output_enabled(&folder));
    write_xbox_output(&folder, true);
    assert!(xbox_output_enabled(&folder));
    fs::write(
        folder.join("Xbox 360 Controller").join("module.json"),
        "{damaged",
    )
    .unwrap();
    assert!(xbox_output_enabled(&folder), "can't be read");
    // Another pad's module doesn't hold the switch.
    fs::remove_dir_all(folder.join("Xbox 360 Controller")).unwrap();
    write_module(
        &folder,
        "Xbox 360 2",
        json!({"device": "Xbox 360 2", "direction": "dest", "output_enabled": false}),
        None,
    );
    assert!(xbox_output_enabled(&folder));
    let _ = fs::remove_dir_all(&folder);
}

// A claims refresh lists the vJoy driver once for all its modules (two by name, two bound to
// a device), not once per module; the next refresh lists again and sees a device added.
// Fails on old code: `resolve_vjoy_id` asked the driver per module (4 modules: 4 or more
// lists per refresh), and the count below would be 4, not 1.
#[test]
fn a_claims_refresh_lists_the_vjoy_driver_once() {
    let folder = temp_folder("one-list");
    let claim = |button: u32| json!({"buttons": [button]});
    for (name, bound, button) in [
        ("vJoy 1", "", 1),
        ("vJoy 2", "", 2),
        ("Seat A", "aaaa0000-0000-0000-0000-000000000003", 3),
        ("Seat B", "bbbb0000-0000-0000-0000-000000000004", 4),
    ] {
        write_module(
            &folder,
            name,
            json!({"device": name, "direction": "dest", "boundGuidLocal": bound,
                   "claim": claim(button)}),
            Some(&format!("name:{}", name.to_lowercase().replace(' ', "_"))),
        );
    }
    let devices = Arc::new(FakeDevices::default());
    lock(&devices.added).insert(3);
    lock(&devices.guids).insert("aaaa0000-0000-0000-0000-000000000003".into(), 3);
    lock(&devices.guids).insert("bbbb0000-0000-0000-0000-000000000004".into(), 4);
    let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::from_secs(1000));
    let module = OutputModule::new(
        devices.clone(),
        Arc::new(FakePads::default()),
        Arc::new(clock),
        &folder,
    );
    let ids = |claims: &[(u32, String, Claim)]| claims.iter().map(|c| c.0).collect::<Vec<_>>();

    let first = module.vjoy_module_claims();
    assert_eq!(
        ids(&first),
        vec![1, 2, 3],
        "Seat B's vJoy 4 is not listed yet"
    );
    assert_eq!(*lock(&devices.lists), 1, "one list for the whole refresh");

    lock(&devices.added).insert(4);
    let second = module.vjoy_module_claims();
    assert_eq!(
        ids(&second),
        vec![1, 2, 3, 4],
        "the next refresh sees the added device"
    );
    assert_eq!(
        *lock(&devices.lists),
        2,
        "one more list, not one per module"
    );
    assert_eq!(second[3].1, "Seat B");
    assert!(second[3].2.buttons.contains(&4));
    let _ = fs::remove_dir_all(&folder);
}
