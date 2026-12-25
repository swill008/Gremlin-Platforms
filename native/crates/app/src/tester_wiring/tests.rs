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
        AppHost::new(dir, dir, dir, Arc::clone(clock), ports),
        Arc::new(Inert),
        Arc::clone(clock),
        false,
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
    wiring_with(w, Vec::new())
}

fn wiring_with(w: &crate::program_screens::tests::World, tester_args: Vec<String>) -> TesterWiring {
    wiring_over(w, &w.dir, tester_args)
}

/// The wiring with the user folder `w.dir` and the data folder `data`.
fn wiring_over(
    w: &crate::program_screens::tests::World,
    data: &Path,
    tester_args: Vec<String>,
) -> TesterWiring {
    let engine = w.runtime.engine().unwrap();
    build(TesterInputs {
        engine,
        devices: Arc::clone(w.runtime.devices().unwrap()),
        config: Arc::clone(&w.config),
        clock: Arc::clone(&w.clock),
        program_dir: &w.dir,
        user_folder: &w.dir,
        data_folder: data,
        modules: &w.dir.join("modules"),
        test_mode: true,
        tester_args,
    })
}

// 02 S155: the program's start flags reach every tester the link starts, after its two
// folders. Fails on the old code: TesterInputs had no `tester_args` and the link no
// `launch_args` (does not compile; the tester got `--gremlin-dir` only).
#[test]
fn the_link_passes_the_start_flags_on_to_the_tester() {
    let w = world("tester-pass-on");
    let flags = crate::start_flags::StartFlags::read(
        &[
            "--qml-census".to_owned(),
            "--profile".to_owned(),
            "a.xml".to_owned(),
        ],
        true,
    );
    let wiring = wiring_with(&w, flags.tester_args());
    assert_eq!(
        wiring.link.launch_args(),
        [
            "--gremlin-dir".to_owned(),
            w.dir.display().to_string(),
            "--tester-root".to_owned(),
            w.dir.display().to_string(),
            "--qml-census".to_owned(),
        ]
    );
    w.finish();
}

// 02 S116, S106, S107 (question 14 a, D-TESTERLOG): with a moved data folder the tester gets
// the user folder after `--gremlin-dir` (configuration.json, logs) and the data folder after
// `--tester-root`, and expected.json is written in `<data folder>\tester`, where the Log Files
// window and Save Diagnostics read the tester's files; nothing goes to the user folder's
// `tester\`. Fails on the old code: TesterInputs had one folder, the user folder, which held
// `tester\` (no `user_folder`, does not compile; the tester got no `--tester-root`).
#[test]
fn a_moved_data_folder_gets_the_testers_files_there() {
    let w = world("tester-moved-data");
    let moved = w.dir.join("moved data");
    std::fs::create_dir_all(&moved).unwrap();
    let wiring = wiring_over(&w, &moved, Vec::new());
    assert_eq!(
        wiring.link.launch_args(),
        [
            "--gremlin-dir".to_owned(),
            w.dir.display().to_string(),
            "--tester-root".to_owned(),
            moved.display().to_string(),
        ]
    );
    assert_eq!(
        wiring.link.expected_file(),
        moved.join("tester").join("expected.json")
    );
    assert!(wiring.link.write_expected(), "expected.json written");
    assert!(moved.join("tester").join("expected.json").is_file());
    assert!(
        !w.dir.join("tester").exists(),
        "nothing in the user folder's tester folder"
    );
    w.finish();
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

fn around_of(w: &crate::program_screens::tests::World, reader: Option<HidReader>) -> ProgramAround {
    ProgramAround {
        link: Arc::default(),
        devices: Arc::clone(w.runtime.devices().unwrap()),
        processes: Arc::new(crate::tool_hosts::NoProcesses),
        hooked: Arc::default(),
        hid_reader: reader,
    }
}

// TMP-318: a stick's HID path is the device paths' owner's answer, asked by the stick's id as
// a GUID; with no reader (test mode, fake ids) nothing is asked and the answer is "".
#[test]
fn hid_path_is_the_device_paths_owners_answer() {
    fn fake_reader(guid: Guid) -> String {
        assert_eq!(
            (guid.data1, guid.data2, guid.data3, guid.data4[0]),
            (0xBF79_8031, 0x483A, 0x4DA2, 0xAA)
        );
        "HID\\VID_045E&PID_02FF&IG_00\\8&325ECAAB&0&0000".to_owned()
    }
    let w = world("tester-hid-path");
    let key = parse_uuid("{BF798031-483A-4DA2-AA99-5D64ED369700}").unwrap();
    let with = around_of(&w, Some(fake_reader));
    assert_eq!(
        with.hid_path(key).unwrap(),
        "HID\\VID_045E&PID_02FF&IG_00\\8&325ECAAB&0&0000"
    );
    let without = around_of(&w, None);
    assert_eq!(without.hid_path(key).unwrap(), "");
    // The built wiring in test mode has no reader.
    let _ = wiring_of(&w);
    w.finish();
}

// TMP-318: the Xbox pad's XInput slot is what the Xbox bus gave it, plus one; none for a pad
// that is not plugged in. Asking never plugs a pad in.
#[test]
fn xbox_slot_is_asked_of_the_xbox_bus() {
    let w = world("tester-xbox-slot");
    let engine = w.runtime.engine().unwrap();
    let wiring = wiring_of(&w);
    let sources = ProgramSources {
        engine: Arc::downgrade(engine),
        devices: Arc::clone(w.runtime.devices().unwrap()),
        saved: ProgramSaved {
            config: Arc::clone(&w.config),
            driver: Arc::clone(&wiring.driver),
        },
        watch_driver: Arc::new(FakeHidHide::default()),
        watch: Arc::default(),
        targets: ProgramTraceTargets::new(
            Arc::clone(w.runtime.devices().unwrap()),
            engine,
            gremlin_core::trace::Tracer::new(Arc::clone(&w.clock), None),
        ),
        modules: w.dir.join("modules"),
    };
    assert_eq!(sources.xbox_slot(1).unwrap(), None);
    engine.xbox_bus().add_pad(1).unwrap();
    assert_eq!(sources.xbox_slot(1).unwrap(), Some(1));
    assert_eq!(sources.xbox_slot(2).unwrap(), None);
    assert_eq!(sources.xbox_slot(-3).unwrap(), None);
    assert_eq!(engine.xbox_bus().report(2), None, "asking plugged nothing");
    w.finish();
}

/// Gripe 91: the profile's sticks that are not plugged in, each once; the Keyboard, OSC, the
/// Logical Device and what is plugged in are none of them.
#[test]
fn the_unplugged_sticks_of_a_profile_are_found() {
    use gremlin_core::profile_xml::{Element, Input, Profile};
    const AWAY: &str = "11111111-0000-0000-0000-000000000001";
    const HERE: &str = "22222222-0000-0000-0000-000000000002";
    let input = |device: &str| Input {
        device_id: device.to_owned(),
        input_type: "button".to_owned(),
        mode: "Default".to_owned(),
        input_id: "1".to_owned(),
        osc_uid: None,
        bindings: Vec::new(),
        action_name: String::new(),
    };
    let profile = Profile {
        version: 0,
        inputs: [
            AWAY,
            AWAY,
            HERE,
            gremlin_core::event::UUID_KEYBOARD,
            gremlin_core::event::UUID_LOGICAL_DEVICE,
            gremlin_core::modules::UUID_OSC,
        ]
        .map(input)
        .to_vec(),
        settings: Element::new("settings"),
        library: Vec::new(),
        modes: Vec::new(),
        lane_places: std::collections::BTreeMap::new(),
        free_controls: Vec::new(),
        frames: Vec::new(),
        leaders: Vec::new(),
        views: Default::default(),
        guides: Default::default(),
        scripts: Element::new("scripts"),
        devices: Vec::new(),
        flow_layout: None,
    };
    assert_eq!(unplugged_sticks(&profile, &[parse_uuid(HERE)]), [AWAY]);
}
