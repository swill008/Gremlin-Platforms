// SPDX-License-Identifier: GPL-3.0-only

//! Gremlin's own virtual Xbox 360 pads, remembered by the devices they are (Python
//! `vigem/own_pads.py`).
//!
//! A pad Gremlin plugs in shows up as a device with the Xbox 360 hardware ID (VID 045E,
//! PID 028E), the same ID a genuine wired pad has. [`OwnPads::before_plug`] notes the
//! devices with that ID that are present just before a plug-in; a device with the ID that
//! appears within [`WINDOW`] after that is Gremlin's own and is remembered (through the
//! `save` hook, so a pad left behind by a crash is still known). Every other device, real
//! Xbox pads included, is a normal input device.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::clock::Clock;
use gremlin_core::sync::lock;

/// The Xbox 360 hardware ID (Python `vigem.ids.XBOX_HID_VID`, `XBOX_HID_PID`).
pub const XBOX_HID_VID: u32 = 0x045E;
pub const XBOX_HID_PID: u32 = 0x028E;
/// How long after plugging a pad its device may take to appear.
pub const WINDOW: Duration = Duration::from_secs(5);

/// The Xbox 360 hardware ID: Gremlin's pads and genuine wired 360 pads.
pub fn has_xbox_id(vendor_id: u32, product_id: u32) -> bool {
    vendor_id == XBOX_HID_VID && product_id == XBOX_HID_PID
}

/// A device GUID as the settings keep it: no braces, upper case.
pub fn key(guid: &str) -> String {
    guid.trim_matches(|c| c == '{' || c == '}').to_uppercase()
}

/// Keys of the devices with the Xbox ID present right now (Python `_present_with_xbox_id`;
/// nothing when the device driver can't be asked).
pub type PresentFn = Box<dyn Fn() -> BTreeSet<String> + Send + Sync>;
/// Stores the sorted known keys (Python `_save`).
pub type SaveFn = Box<dyn Fn(&[String]) + Send + Sync>;

#[derive(Debug, Default)]
struct State {
    known: BTreeSet<String>,
    before: BTreeSet<String>,
    expect_until: Duration,
}

/// The pads Gremlin plugged in, now or in an earlier session.
pub struct OwnPads {
    clock: Arc<dyn Clock>,
    present: PresentFn,
    save: SaveFn,
    state: Mutex<State>,
}

impl OwnPads {
    /// `known` is what the settings held (Python `_load`).
    pub fn new(
        clock: Arc<dyn Clock>,
        known: impl IntoIterator<Item = String>,
        present: PresentFn,
        save: SaveFn,
    ) -> Self {
        let known = known.into_iter().map(|g| key(&g)).collect();
        Self {
            clock,
            present,
            save,
            state: Mutex::new(State {
                known,
                ..State::default()
            }),
        }
    }

    /// Called just before Gremlin plugs in a pad: what is there already.
    pub fn before_plug(&self) {
        let present = (self.present)();
        let mut state = lock(&self.state);
        state.before = present;
        state.expect_until = self.clock.monotonic() + WINDOW;
    }

    /// A device appeared (or is listed): true when it is one of Gremlin's own pads,
    /// remembering it if it is the pad Gremlin just plugged in.
    pub fn note_device(&self, vendor_id: u32, product_id: u32, guid: &str) -> bool {
        if !has_xbox_id(vendor_id, product_id) {
            return false;
        }
        let key = key(guid);
        let known: Vec<String> = {
            let mut state = lock(&self.state);
            if state.known.contains(&key) {
                return true;
            }
            if self.clock.monotonic() > state.expect_until || state.before.contains(&key) {
                return false;
            }
            state.known.insert(key);
            state.known.iter().cloned().collect()
        };
        // The save runs config.set and its change notices: never under the state lock.
        (self.save)(&known);
        true
    }

    /// Nothing remembered, nothing expected (Python `forget_all`).
    pub fn forget_all(&self) {
        *lock(&self.state) = State::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gremlin_core::clock::VirtualClock;

    const GUID: &str = "{8f1a2b3c-0000-1111-2222-333344445555}";

    struct Rig {
        clock: Arc<VirtualClock>,
        pads: OwnPads,
        present: Arc<Mutex<BTreeSet<String>>>,
        saved: Arc<Mutex<Vec<Vec<String>>>>,
    }

    fn rig(known: &[&str]) -> Rig {
        let clock = Arc::new(VirtualClock::starting_now());
        let present = Arc::new(Mutex::new(BTreeSet::new()));
        let saved = Arc::new(Mutex::new(Vec::new()));
        let (p, s) = (present.clone(), saved.clone());
        let pads = OwnPads::new(
            clock.clone(),
            known.iter().map(|k| (*k).to_owned()),
            Box::new(move || lock(&p).clone()),
            Box::new(move |keys| lock(&s).push(keys.to_vec())),
        );
        Rig {
            clock,
            pads,
            present,
            saved,
        }
    }

    #[test]
    fn a_device_before_any_plug_in_is_not_ours() {
        let r = rig(&[]);
        assert!(!r.pads.note_device(0x045E, 0x028E, GUID));
        assert!(lock(&r.saved).is_empty());
    }

    #[test]
    fn only_the_xbox_id_can_be_ours() {
        let r = rig(&[]);
        r.pads.before_plug();
        assert!(!r.pads.note_device(0x045E, 0x02FF, GUID));
        assert!(!r.pads.note_device(0x1234, 0x028E, GUID));
        assert!(lock(&r.saved).is_empty());
    }

    #[test]
    fn the_device_that_appears_after_before_plug_is_remembered() {
        let r = rig(&[]);
        r.pads.before_plug();
        r.clock.step(Duration::from_secs(2));
        assert!(r.pads.note_device(0x045E, 0x028E, GUID));
        assert_eq!(
            *lock(&r.saved),
            vec![vec!["8F1A2B3C-0000-1111-2222-333344445555".to_owned()]]
        );
        // Remembered: still ours after the window, and with other braces or case.
        r.clock.step(Duration::from_secs(60));
        assert!(r
            .pads
            .note_device(0x045E, 0x028E, &GUID.to_lowercase().replace(['{', '}'], "")));
        assert_eq!(lock(&r.saved).len(), 1, "saved once");
    }

    #[test]
    fn a_real_pad_present_before_the_plug_in_is_not_ours() {
        let r = rig(&[]);
        lock(&r.present).insert(key(GUID));
        r.pads.before_plug();
        assert!(!r.pads.note_device(0x045E, 0x028E, GUID));
        assert!(lock(&r.saved).is_empty());
    }

    #[test]
    fn the_window_is_five_seconds() {
        let r = rig(&[]);
        r.pads.before_plug();
        r.clock.step(WINDOW);
        assert!(r.pads.note_device(0x045E, 0x028E, "{A}"), "at the edge");
        r.pads.before_plug();
        r.clock.step(WINDOW + Duration::from_millis(1));
        assert!(!r.pads.note_device(0x045E, 0x028E, "{B}"), "after it");
    }

    #[test]
    fn pads_from_an_earlier_session_are_known() {
        let r = rig(&["{abc}"]);
        assert!(r.pads.note_device(0x045E, 0x028E, "ABC"));
        r.pads.forget_all();
        assert!(!r.pads.note_device(0x045E, 0x028E, "ABC"));
    }

    /// LOCK-FIX2: the save runs config.set and its notices, so it must run with the state lock
    /// free: a save that reads the owner again would hang (the bounded wait fails) on the old
    /// code, which saved under the lock.
    #[test]
    fn the_save_runs_after_the_state_lock_is_released() {
        use std::sync::OnceLock;
        let clock = Arc::new(VirtualClock::starting_now());
        let cell: Arc<OnceLock<Arc<OwnPads>>> = Arc::new(OnceLock::new());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let (c, s) = (cell.clone(), seen.clone());
        let pads = Arc::new(OwnPads::new(
            clock.clone(),
            std::iter::empty(),
            Box::new(BTreeSet::new),
            Box::new(move |keys| {
                // Reads the owner, as an on_change listener might.
                let again = c.get().is_some_and(|p| p.note_device(0x045E, 0x028E, GUID));
                lock(&s).push((keys.len(), again));
            }),
        ));
        cell.set(pads.clone()).ok();
        pads.before_plug();
        let p = pads.clone();
        let handle = gremlin_core::threads::start(
            "own-pads-save-test",
            move || assert!(p.note_device(0x045E, 0x028E, GUID)),
            None,
        )
        .unwrap();
        assert!(
            handle.wait(Duration::from_secs(5)),
            "the save ran under the lock"
        );
        assert_eq!(*lock(&seen), vec![(1, true)]);
    }
}
