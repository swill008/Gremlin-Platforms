// SPDX-License-Identifier: GPL-3.0-only

//! The Input Tester's link and the HidHide watch over the program's fakes.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::path::Path;

use super::*;
use crate::program_screens::tests::world;

/// Nothing is asked of the program: the seams answer "none".
struct Inert;

impl Sources for Inert {
    fn hidhide_managed(&self) -> Result<bool, String> {
        Ok(false)
    }
    fn driver_state(&self) -> Result<Option<HidhideRead>, String> {
        Ok(None)
    }
    fn watch_state(&self) -> Option<HidhideRead> {
        None
    }
    fn saved_cloak(&self) -> Result<Option<bool>, String> {
        Ok(None)
    }
    fn saved_block_list(&self) -> Result<Option<bool>, String> {
        Ok(None)
    }
    fn saved_hidden(&self) -> Result<Option<Vec<String>>, String> {
        Ok(None)
    }
    fn game_paths(&self) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }
    fn hid_rows(&self) -> Result<Vec<HidRow>, String> {
        Ok(Vec::new())
    }
    fn stick_rows(&self, _stick: &Stick, _rows: &[HidRow]) -> Result<Vec<HidRow>, String> {
        Ok(Vec::new())
    }
    fn physical_devices(&self) -> Result<Vec<Option<Stick>>, String> {
        Ok(Vec::new())
    }
    fn vjoy_devices(&self) -> Result<Vec<Option<Vjoy>>, String> {
        Ok(Vec::new())
    }
    fn device_name(&self, _uuid: &str) -> Result<String, String> {
        Ok(String::new())
    }
    fn target_texts(&self, _uuid: &str) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }
    fn plugged_xbox_pads(&self) -> Result<Vec<i64>, String> {
        Ok(Vec::new())
    }
    fn xbox_module_pads(&self) -> Vec<i64> {
        Vec::new()
    }
    fn xbox_slot(&self, _pad: i64) -> Result<Option<i64>, String> {
        Ok(None)
    }
}

/// The program's wiring with no device list: for the tests of the windows that talk to it.
pub(crate) fn inert(dir: &Path, config: &Arc<Config>, clock: &Arc<dyn Clock>) -> TesterWiring {
    let fake = Arc::new(FakeHidHide::default());
    let driver: Arc<dyn HidHide> = fake.clone();
    let around = ProgramAroundInert;
    let watch = HidHideWatch::new(
        fake,
        Arc::new(trace::global().clone()),
        Arc::new(ProgramSaved {
            config: Arc::clone(config),
            driver: Arc::clone(&driver),
        }),
        Arc::new(around),
        Arc::clone(clock),
    );
    let ports = HostPorts {
        setup_fingerprint: Box::new(String::new),
        device_change: Box::new(|_| Ok(())),
        result_traced: Box::new(|_| {}),
    };
    let link = tester_link(
        AppHost::new(dir, dir, Arc::clone(clock), ports),
        Arc::new(Inert),
        Arc::clone(clock),
    );
    TesterWiring {
        link,
        watch,
        driver,
        processes: Arc::new(crate::tool_hosts::NoProcesses),
    }
}

struct ProgramAroundInert;

impl Around for ProgramAroundInert {
    fn game_path_problems(&self, _games: &[String]) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }
    fn change_known(&self) -> bool {
        false
    }
    fn stale_programs(&self, _listed: &[String]) -> Result<Vec<Stale>, String> {
        Ok(Vec::new())
    }
    fn tester_changed(&self, _what: &str) -> Result<(), String> {
        Ok(())
    }
    fn result_text(&self, result: &Value) -> (String, bool) {
        tester::result_text(Some(result))
    }
    fn physical_sticks(&self) -> Result<Vec<WatchStick>, String> {
        Ok(Vec::new())
    }
    fn hid_path(&self, _uuid: trace::DeviceKey) -> Result<String, String> {
        Ok(String::new())
    }
    fn connect_device_change(&self, _on: bool) -> Result<(), String> {
        Ok(())
    }
}

fn wiring_of(w: &crate::program_screens::tests::World) -> TesterWiring {
    let engine = w.runtime.engine().unwrap();
    build(TesterInputs {
        engine,
        devices: Arc::clone(w.runtime.devices().unwrap()),
        config: Arc::clone(&w.config),
        clock: Arc::clone(&w.clock),
        program_dir: &w.dir,
        data_folder: &w.dir,
        modules: &w.dir.join("modules"),
        test_mode: true,
    })
}

#[test]
fn the_link_builds_expected_json_from_the_programs_devices() {
    let w = world("tester-expected");
    let wiring = wiring_of(&w);
    let data = wiring.link.build_expected().expect("the facts are read");
    assert!(data.as_object().is_some_and(|o| !o.is_empty()), "{data}");
    w.finish();
}

#[test]
fn the_watch_reads_the_one_driver_and_the_link_is_shared() {
    let w = world("tester-watch");
    let wiring = wiring_of(&w);
    // Nothing is saved: a check of the fake driver says nothing and does not fail.
    wiring.watch.check();
    // A change the setup tells the link of is the one the watch's `Around` sees.
    wiring.link.hidhide_changed("test change");
    assert!(wiring.link.last_hidhide_change().is_some());
    set_program(wiring);
    assert!(program().is_some());
    stop();
    w.finish();
}
