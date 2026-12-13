// SPDX-License-Identifier: GPL-3.0-only

//! The Xbox 360 output edge: [`XboxOutput`] and its ViGEmClient.dll implementation
//! (Python `vigem/xbox.py`). Xbox output has no claims: it passes reports to ViGEm.

use core::ffi::c_void;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use gremlin_core::error::ErrorText;
use gremlin_core::sync::lock;
use gremlin_core::{GremlinError, Result};

use crate::abi::XusbReport;
use crate::vigem::{ViGEm, VigemError};
use crate::xbox_own_pads::OwnPads;

/// Pads run 1..=`MAX_PADS`.
pub const MAX_PADS: u32 = 4;
/// `VIGEM_ERROR_NONE`; 0 is not success.
pub const VIGEM_OK: VigemError = 0x2000_0000;

/// Virtual Xbox 360 pads (ViGEmClient.dll, or a fake in tests).
pub trait XboxOutput: Send + Sync {
    /// True when the ViGEm bus answers.
    fn available(&self) -> bool;
    /// Plugs in pad `pad_id` with an empty report; nothing when it is in already.
    fn add_pad(&self, pad_id: u32) -> Result<()>;
    /// Unplugs the pad; nothing when it is not in.
    fn remove_pad(&self, pad_id: u32);
    /// Sends `report` to the pad, plugging it in first when needed.
    fn update(&self, pad_id: u32, report: XusbReport) -> Result<()>;
    /// The last report sent to the pad; `None` when it is not plugged in.
    fn report(&self, pad_id: u32) -> Option<XusbReport>;
    /// The 0-based XInput user index ViGEm gave the pad, if it has one.
    fn user_index(&self, pad_id: u32) -> Option<u32>;
}

/// Python `XboxProxy.__getitem__`'s range check.
pub(crate) fn check_pad_id(pad_id: u32) -> Result<()> {
    if (1..=MAX_PADS).contains(&pad_id) {
        Ok(())
    } else {
        Err(GremlinError::gremlin(format!(
            "Xbox pad id must be 1-{MAX_PADS}, got {pad_id}"
        )))
    }
}

/// Plugs a target in: the devices present now are noted first, so the device it becomes is
/// the next one with the Xbox ID (Python `XboxPad.__init__`). `add` is the real
/// `vigem_target_add` call, kept behind this seam so tests never reach the driver.
pub(crate) fn add_target(
    own_pads: Option<&OwnPads>,
    add: impl FnOnce() -> VigemError,
) -> VigemError {
    if let Some(own_pads) = own_pads {
        own_pads.before_plug();
    }
    add()
}

/// A ViGEm client or target handle.
#[derive(Clone, Copy, Debug)]
struct Handle(*mut c_void);

// SAFETY: ViGEm handles are opaque heap pointers the client library accepts from any
// thread; this module only passes them back to ViGEm, under `DllXbox::state`'s lock.
unsafe impl Send for Handle {}

#[derive(Debug)]
struct Pad {
    target: Handle,
    report: XusbReport,
}

#[derive(Debug, Default)]
struct XboxState {
    bus: Option<Handle>,
    available: bool,
    pads: BTreeMap<u32, Pad>,
}

/// ViGEmClient.dll as the [`XboxOutput`].
pub struct DllXbox {
    vigem: ViGEm,
    state: Mutex<XboxState>,
    own_pads: Option<Arc<OwnPads>>,
}

impl DllXbox {
    pub fn new(vigem: ViGEm) -> Self {
        Self {
            vigem,
            state: Mutex::new(XboxState::default()),
            own_pads: None,
        }
    }

    /// Notes the devices present before each plug-in, so the pad that appears is known as
    /// Gremlin's own (Python `XboxPad.__init__` calling `own_pads.before_plug`).
    #[must_use]
    pub fn with_own_pads(mut self, own_pads: Arc<OwnPads>) -> Self {
        self.own_pads = Some(own_pads);
        self
    }

    /// Allocates and connects a bus, or `None` (Python `_probe`).
    fn probe(&self) -> bool {
        if gremlin_core::real_mode::refused() {
            return false;
        }
        let f = self.vigem.functions();
        // SAFETY: functions of the loaded `self.vigem`; the client is freed before return.
        unsafe {
            let bus = (f.vigem_alloc)();
            if bus.is_null() {
                return false;
            }
            let ok = (f.vigem_connect)(bus) == VIGEM_OK;
            (f.vigem_disconnect)(bus);
            (f.vigem_free)(bus);
            ok
        }
    }

    fn ensure_bus(&self, state: &mut XboxState) -> Result<Handle> {
        if let Some(bus) = state.bus {
            return Ok(bus);
        }
        if gremlin_core::real_mode::refused() {
            // UNLOGGED: Rust-only safety refusal (SAFETY-REAL-MODE); Python has no such error.
            return Err(GremlinError::Gremlin(ErrorText::unlogged(
                gremlin_core::real_mode::REFUSED_TEXT,
            )));
        }
        let f = self.vigem.functions();
        // SAFETY: functions of the loaded `self.vigem`; a client that fails to connect
        // is freed.
        let bus = unsafe {
            let bus = (f.vigem_alloc)();
            if bus.is_null() {
                return Err(GremlinError::gremlin("vigem_alloc failed"));
            }
            let err = (f.vigem_connect)(bus);
            if err != VIGEM_OK {
                (f.vigem_free)(bus);
                return Err(GremlinError::gremlin(format!(
                    "ViGEmBus isn't installed or isn't running (error {err:#x}), so Xbox \
                     outputs can't work. Install ViGEmBus 1.22 \
                     (github.com/nefarius/ViGEmBus/releases), then restart Gremlin-Platforms."
                )));
            }
            Handle(bus)
        };
        state.bus = Some(bus);
        state.available = true;
        Ok(bus)
    }

    fn plug(&self, state: &mut XboxState, pad_id: u32) -> Result<()> {
        check_pad_id(pad_id)?;
        if state.pads.contains_key(&pad_id) {
            return Ok(());
        }
        let bus = self.ensure_bus(state)?;
        let f = self.vigem.functions();
        // SAFETY: `bus` is this value's connected client; a target that fails to plug in
        // is freed.
        let target = unsafe {
            let target = (f.vigem_target_x360_alloc)();
            if target.is_null() {
                return Err(GremlinError::gremlin(format!(
                    "Xbox pad {pad_id}: target alloc failed"
                )));
            }
            let err = add_target(self.own_pads.as_deref(), || {
                (f.vigem_target_add)(bus.0, target)
            });
            if err != VIGEM_OK {
                (f.vigem_target_free)(target);
                return Err(GremlinError::gremlin(format!(
                    "Xbox pad {pad_id}: plug-in failed ({err:#x})"
                )));
            }
            Handle(target)
        };
        let pad = Pad {
            target,
            report: XusbReport::default(),
        };
        self.send(bus, pad_id, &pad);
        state.pads.insert(pad_id, pad);
        Ok(())
    }

    /// Sends the pad's report; a refusal is logged, not raised (Python `XboxPad.update`).
    fn send(&self, bus: Handle, pad_id: u32, pad: &Pad) {
        // SAFETY: `bus` and `pad.target` are this value's live handles; the report is
        // passed by value.
        let err = unsafe {
            (self.vigem.functions().vigem_target_x360_update)(bus.0, pad.target.0, pad.report)
        };
        if err != VIGEM_OK {
            ::log::warn!(target: "system", "Xbox pad {pad_id} update failed ({err:#x})");
        }
    }

    fn unplug(&self, bus: Option<Handle>, pad: &Pad) {
        let f = self.vigem.functions();
        // SAFETY: `pad.target` is a live target of client `bus`; it is not used after this.
        unsafe {
            if let Some(bus) = bus {
                (f.vigem_target_remove)(bus.0, pad.target.0);
            }
            (f.vigem_target_free)(pad.target.0);
        }
    }
}

impl XboxOutput for DllXbox {
    fn available(&self) -> bool {
        let mut state = lock(&self.state);
        // Only success is remembered, so installing ViGEmBus later is picked up.
        if !state.available {
            state.available = self.probe();
        }
        state.available
    }

    fn add_pad(&self, pad_id: u32) -> Result<()> {
        let mut state = lock(&self.state);
        self.plug(&mut state, pad_id)
    }

    fn remove_pad(&self, pad_id: u32) {
        let mut state = lock(&self.state);
        if let Some(pad) = state.pads.remove(&pad_id) {
            self.unplug(state.bus, &pad);
        }
    }

    fn update(&self, pad_id: u32, report: XusbReport) -> Result<()> {
        let mut state = lock(&self.state);
        self.plug(&mut state, pad_id)?;
        let bus = self.ensure_bus(&mut state)?;
        if let Some(pad) = state.pads.get_mut(&pad_id) {
            pad.report = report;
            self.send(bus, pad_id, pad);
        }
        Ok(())
    }

    fn report(&self, pad_id: u32) -> Option<XusbReport> {
        lock(&self.state).pads.get(&pad_id).map(|pad| pad.report)
    }

    fn user_index(&self, pad_id: u32) -> Option<u32> {
        let state = lock(&self.state);
        let (bus, pad) = (state.bus?, state.pads.get(&pad_id)?);
        let mut index = 0u32;
        // SAFETY: live handles of this value; `index` is a live local.
        let err = unsafe {
            (self.vigem.functions().vigem_target_x360_get_user_index)(
                bus.0,
                pad.target.0,
                &mut index,
            )
        };
        (err == VIGEM_OK).then_some(index)
    }
}

impl Drop for DllXbox {
    fn drop(&mut self) {
        let mut state = lock(&self.state);
        let pads = std::mem::take(&mut state.pads);
        for pad in pads.values() {
            self.unplug(state.bus, pad);
        }
        if let Some(bus) = state.bus.take() {
            let f = self.vigem.functions();
            // SAFETY: the client this value connected; no pad uses it any more.
            unsafe {
                (f.vigem_disconnect)(bus.0);
                (f.vigem_free)(bus.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pad_ids_run_one_to_four() {
        assert!(check_pad_id(1).is_ok());
        assert!(check_pad_id(MAX_PADS).is_ok());
        assert!(check_pad_id(0).is_err());
        assert!(check_pad_id(MAX_PADS + 1).is_err());
    }

    #[test]
    fn the_plug_in_notes_present_devices_first() {
        use gremlin_core::clock::VirtualClock;
        use std::collections::BTreeSet;
        let clock = Arc::new(VirtualClock::starting_now());
        let own = Arc::new(OwnPads::new(
            clock,
            [],
            Box::new(|| BTreeSet::from(["REAL".to_owned()])),
            Box::new(|_| {}),
        ));
        let seen = std::cell::Cell::new(None);
        let err = add_target(Some(&own), || {
            // before_plug has run: a new device is ours, the one already there is not.
            seen.set(Some((
                own.note_device(0x045E, 0x028E, "NEW"),
                own.note_device(0x045E, 0x028E, "REAL"),
            )));
            VIGEM_OK
        });
        assert_eq!(err, VIGEM_OK);
        assert_eq!(seen.get(), Some((true, false)));
        assert_eq!(add_target(None, || 7), 7);
    }
}
