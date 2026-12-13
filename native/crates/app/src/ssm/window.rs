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
use gremlin_ui::backends::screen_saver::program::{ArrivalSource, ProgramPorts};
use gremlin_ui::backends::screen_saver::{
    self as backend, OptionRegistrar, RealScans, RustScreenSaverBackend, SsmParts, WakeSink,
};
use gremlin_ui::screen_saver_model;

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

/// The backend's program calls as the runtime's part sees them.
struct Program {
    backend: Arc<RustScreenSaverBackend>,
    ports: ProgramPorts,
}

impl SsmProgram for Program {
    fn start(&self) {
        self.backend.start(&self.ports);
    }
    fn shutdown(&self) {
        self.backend.shutdown();
    }
}

/// Installs the window's backend and hands the program calls to `ssm`.
pub(crate) fn install(
    ssm: &Arc<Ssm>,
    config: &Arc<Config>,
    notices: &Arc<dyn NoticeHub>,
    clock: &Arc<dyn Clock>,
) {
    let tracer = trace::global().clone();
    let backend = Arc::new(RustScreenSaverBackend::new(SsmParts {
        config: Arc::clone(config) as Arc<dyn gremlin_core::owners::ConfigOwner>,
        registrar: Arc::clone(config) as Arc<dyn OptionRegistrar>,
        manager: Arc::clone(ssm.mode()) as Arc<dyn backend::SsmManager>,
        disabler: Arc::new(ssm.disabler().clone()),
        windows: Arc::clone(ssm.windows()),
        scans: Arc::new(RealScans::new(Arc::clone(clock))),
        tracer,
        trace_line: Arc::new(|text: &str| trace::global().screen_saver(text, true, None)),
        wake: WakeSink {
            press: Arc::new(screen_saver_model::press),
            activity: Arc::new(screen_saver_model::activity),
        },
        clock: Arc::clone(clock),
    }));
    backend::install(Arc::clone(&backend));
    // An open window reads again after History's Restore or the tray's switch, and its Wake PC
    // tab after a device change.
    notices.subscribe(
        Topic::ConfigChanged,
        Delivery::Auto,
        Arc::new(|_| screen_saver_model::config_changed()),
    );
    ssm.connect_device_change(Arc::new(screen_saver_model::devices_changed));
    ssm.set_program(Arc::new(Program {
        backend,
        ports: ProgramPorts {
            hub: Arc::clone(notices),
            arrival: Arc::new(Arrivals(Arc::clone(ssm))),
        },
    }));
}
