// SPDX-License-Identifier: GPL-3.0-only

//! Tests of test mode (the engine on the fakes) and the helpers the behaviour tests of other modules share.

use super::*;
use gremlin_core::modules::default_calibration;
use gremlin_core::output::Key;
use gremlin_core::wiring::ControlId;
use gremlin_drivers::fakes::{stick_guid, vjoy_guid};

mod encoding;
mod input_thread;
mod osc_and_options;
mod runtime_and_pump;
mod seed_and_hooks;

/// Held by every test that switches the process-wide tracer on or off, so two of them never
/// overlap (the tray test in `tray_host` takes it too).
pub(crate) static GLOBAL_TRACER_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The action kinds a profile's boxes are read against (shown names, `has_feedback_state`,
/// `runs_while_paused`). The program installs them in its start's first step; the registry
/// stays empty in a test process until a test does, so every engine the `test_mode` tests
/// build calls this first (idempotent: the first table stays).
pub(crate) fn install_actions() {
    gremlin_actions::registry::install();
}

pub(super) fn engine(tag: &str) -> (Arc<Engine>, PathBuf) {
    install_actions();
    let dir = std::env::temp_dir().join(format!("gremlin-app-engine-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    (Engine::new(&dir).unwrap(), dir)
}

const TEST_STICK: &str = include_str!(
    "../../../../../test/behaviour/user/Gremlin Platforms/modules/Test Stick/module.json"
);
const TEST_STICK_DEVICE: &str = include_str!(
    "../../../../../test/behaviour/user/Gremlin Platforms/modules/Test Stick/device.json"
);
const VJOY_1: &str =
    include_str!("../../../../../test/behaviour/user/Gremlin Platforms/modules/vJoy 1/module.json");
const VJOY_1_DEVICE: &str =
    include_str!("../../../../../test/behaviour/user/Gremlin Platforms/modules/vJoy 1/device.json");
const LOGICAL: &str = include_str!(
    "../../../../../test/behaviour/user/Gremlin Platforms/modules/Logical Device/module.json"
);
const LOGICAL_DEVICE: &str = include_str!(
    "../../../../../test/behaviour/user/Gremlin Platforms/modules/Logical Device/device.json"
);
pub(crate) const KEY_LOOPBACK: &str =
    include_str!("../../../../../test/behaviour/profiles/key_loopback.xml");

/// The behaviour suite's user folder (the Test Stick's and vJoy 1's modules) under a
/// fresh engine, a profile file in it opened.
pub(crate) fn behaviour_engine(tag: &str, profile: &str) -> (Arc<Engine>, PathBuf) {
    install_actions();
    let dir = std::env::temp_dir().join(format!(
        "gremlin-app-behaviour-{tag}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    for (name, module, device) in [
        ("Test Stick", TEST_STICK, TEST_STICK_DEVICE),
        ("vJoy 1", VJOY_1, VJOY_1_DEVICE),
        ("Logical Device", LOGICAL, LOGICAL_DEVICE),
    ] {
        let folder = dir.join("modules").join(name);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("module.json"), module).unwrap();
        fs::write(folder.join("device.json"), device).unwrap();
    }
    let engine = Engine::new(&dir).unwrap();
    let path = dir.join("profile.xml");
    fs::write(&path, profile).unwrap();
    engine.open_here(path.to_str().unwrap()).unwrap();
    (engine, dir)
}

/// Polls (real time, bounded) until `check` holds.
pub(super) fn eventually(engine: &Engine, check: impl Fn() -> bool) -> bool {
    for _ in 0..200 {
        if check() {
            return true;
        }
        engine.pump_done_signal.clear();
        engine.wake_pump();
        engine
            .pump_done_signal
            .wait_timeout(Duration::from_millis(25));
    }
    check()
}
