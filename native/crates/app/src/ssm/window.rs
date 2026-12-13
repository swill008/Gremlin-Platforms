// SPDX-License-Identifier: GPL-3.0-only

//! Screen Saver Mode's window and program calls in the Qt program (feature `qt`): the J2-W5
//! window backend (`gremlin_ui::backends::screen_saver`) over the one mode, its disabler and the
//! settings, installed before any QML loads; its program calls become the runtime's Screen
//! Saver Mode part ([`super::SsmProgram`]): `start` after the window (step 85), `shutdown` at S9.
//! An open window's models follow `configChanged` and the device list's changes as Python's
//! model did (`screen_saver_model::config_changed`, `devices_changed`).

use std::sync::Arc;

use gremlin_core::clock::Clock;
use gremlin_core::config::Config;
use gremlin_core::notices::{Delivery, NoticeHub, Topic};
use gremlin_core::trace;
use gremlin_os_win::hid_report_scan::PresentDevice;
use gremlin_os_win::power_requests::{self, ProgramRequest, RequestsResult, REFUSED_TEXT};
use gremlin_ui::backends::screen_saver::program::{ArrivalSource, ProgramPorts};
use gremlin_ui::backends::screen_saver::{
    self as backend, OptionRegistrar, RealScans, RustScreenSaverBackend, Scans, SsmParts, WakeSink,
};
use gremlin_ui::screen_saver_model;

use super::fakes::FakeScans;
use super::{Ssm, SsmProgram};

/// The device list's changes, from the runtime's hot-plug.
struct Arrivals(Arc<Ssm>);

impl ArrivalSource for Arrivals {
    fn connect(&self, slot: Arc<dyn Fn() + Send + Sync>) -> u64 {
        self.0.connect_device_change(slot)
    }
    fn disconnect(&self, id: u64) {
        self.0.disconnect_device_change(id);
    }
}

/// The window's scans in test mode: the rows `test.set_scans` set, no Windows read and no
/// elevated `powercfg`.
impl Scans for FakeScans {
    fn scan(
        &self,
        _seconds: f64,
        _stop: &dyn Fn() -> bool,
    ) -> Result<Vec<(String, String, f64)>, String> {
        Ok(self.devices())
    }
    fn list_requests(&self) -> Result<RequestsResult, String> {
        Ok(RequestsResult {
            ok: true,
            error: String::new(),
            programs: self.requests(),
        })
    }
    fn split(&self, programs: &[ProgramRequest]) -> (Vec<ProgramRequest>, Vec<ProgramRequest>) {
        power_requests::split(programs, &|_| {})
    }
    fn set_ignored(
        &self,
        _name: &str,
        _ignored: bool,
        _kind: &str,
    ) -> Result<(bool, String), String> {
        Ok(if self.set_ignored_accepted() {
            (true, String::new())
        } else {
            (false, REFUSED_TEXT.to_owned())
        })
    }
    fn present(&self) -> Result<Vec<PresentDevice>, String> {
        Ok(FakeScans::present(self))
    }
    fn device_name(&self, device: &PresentDevice) -> String {
        device.description.clone()
    }
}

/// The scans the window runs: the real ones in normal mode, the fakes on the fakes layer
/// (test mode, every cargo test), so a Refresh button never reaches Windows there.
fn scans_for(ssm: &Ssm, clock: &Arc<dyn Clock>) -> Arc<dyn Scans> {
    match ssm.fakes() {
        Some(fakes) => Arc::clone(&fakes.scans) as Arc<dyn Scans>,
        None => Arc::new(RealScans::new(Arc::clone(clock))),
    }
}

/// The backend's program calls as the runtime's part sees them.
struct Program {
    backend: Arc<RustScreenSaverBackend>,
    ports: ProgramPorts,
    ssm: Arc<Ssm>,
}

impl SsmProgram for Program {
    fn start(&self) {
        // The mode is given the settings first (`apply_saved`, its own config subscription),
        // then the window's models follow the config and the device list, as Python's model
        // connected when the window opened (D51).
        self.backend.start(&self.ports);
        self.ports.hub.subscribe(
            Topic::ConfigChanged,
            Delivery::Auto,
            Arc::new(|_| screen_saver_model::config_changed()),
        );
        self.ssm
            .connect_device_change(Arc::new(screen_saver_model::devices_changed));
    }
    fn shutdown(&self) {
        self.backend.shutdown();
    }
}

/// The window's backend over the one mode, its disabler, the settings and the scans of its
/// layer ([`scans_for`]).
pub(crate) fn make_backend(
    ssm: &Arc<Ssm>,
    config: &Arc<Config>,
    clock: &Arc<dyn Clock>,
) -> Arc<RustScreenSaverBackend> {
    let tracer = trace::global().clone();
    Arc::new(RustScreenSaverBackend::new(SsmParts {
        config: Arc::clone(config) as Arc<dyn gremlin_core::owners::ConfigOwner>,
        registrar: Arc::clone(config) as Arc<dyn OptionRegistrar>,
        manager: Arc::clone(ssm.mode()) as Arc<dyn backend::SsmManager>,
        disabler: Arc::new(ssm.disabler().clone()),
        windows: Arc::clone(ssm.windows()),
        scans: scans_for(ssm, clock),
        tracer,
        trace_line: Arc::new(|text: &str| trace::global().screen_saver(text, true, None)),
        wake: WakeSink {
            press: Arc::new(screen_saver_model::press),
            activity: Arc::new(screen_saver_model::activity),
        },
        clock: Arc::clone(clock),
    }))
}

/// Installs the window's backend and hands the program calls to `ssm`.
pub(crate) fn install(
    ssm: &Arc<Ssm>,
    config: &Arc<Config>,
    notices: &Arc<dyn NoticeHub>,
    clock: &Arc<dyn Clock>,
) {
    let backend = make_backend(ssm, config, clock);
    backend::install(Arc::clone(&backend));
    // An open window reads again after History's Restore or the tray's switch, and its Wake PC
    // tab after a device change: connected in `Program::start`, after the mode has its settings.
    ssm.set_program(Arc::new(Program {
        backend,
        ports: ProgramPorts {
            hub: Arc::clone(notices),
            arrival: Arc::new(Arrivals(Arc::clone(ssm))),
        },
        ssm: Arc::clone(ssm),
    }));
}
