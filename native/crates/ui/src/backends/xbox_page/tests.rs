// SPDX-License-Identifier: GPL-3.0-only

//! The Xbox page backend against the old xbox backend
//! (saved answers, kept by hand): `devices()` and `bound()` over
//! profile files under two naming scenarios, the pad snapshot over reports, no profile, the
//! driver line, the two places the page opens and the notices.

use std::path::PathBuf;
use std::sync::Mutex;

use gremlin_core::modules::guid_key;
use gremlin_core::notices::hub::Hub;
use gremlin_core::notices::MainThread;
use gremlin_core::notices::Origin;
use gremlin_core::profile_model::normalize_uuid;
use gremlin_core::sync::lock;
use serde_json::Value;

use super::*;
use crate::backends::test_support::{NoFacts, TestMain};

const GOLDEN: &str =
    include_str!("../../../../../../test/golden_files/xbox_page_backend_expected.json");

#[derive(Default)]
struct World {
    profile: Option<Profile>,
    names: Vec<(String, String)>,
    /// (input type name, id, label)
    logical: Vec<(String, i64, String)>,
    pads: Vec<i64>,
    report: Option<PadReport>,
    installed: bool,
    /// Xbox output is switched off (03 S147).
    output_off: bool,
    version: String,
    problem: (String, String),
    opened: Mutex<Vec<String>>,
    joy: Mutex<Option<Result<(), String>>>,
    windows: bool,
    joy_calls: Mutex<u32>,
}

impl XboxPageWorld for World {
    fn with_profile(&self, read: &mut dyn FnMut(Option<&Profile>)) {
        read(self.profile.as_ref());
    }
    fn facts(&self) -> Arc<dyn UsageFacts> {
        Arc::new(NoFacts)
    }
    fn device_label(&self, guid: &str) -> String {
        let key = guid_key(guid);
        self.names
            .iter()
            .find(|(k, _)| *k == key)
            .map_or_else(|| normalize_uuid(guid), |(_, v)| v.clone())
    }
    fn logical_label(&self, input_type: &str, number: i64) -> Option<String> {
        self.logical
            .iter()
            .find(|(t, n, _)| t == input_type && *n == number)
            .map(|(_, _, l)| l.clone())
    }
    fn pads_on(&self) -> Vec<i64> {
        self.pads.clone()
    }
    fn pad_label(&self, pad: i64) -> String {
        format!("pad {pad}")
    }
    fn report(&self, _pad: i64) -> Option<PadReport> {
        self.report
    }
    fn driver_installed(&self) -> bool {
        self.installed
    }
    fn driver_version(&self) -> String {
        self.version.clone()
    }
    fn driver_problem(&self) -> (String, String) {
        self.problem.clone()
    }
    fn output_on(&self) -> bool {
        !self.output_off
    }
    fn open_url(&self, url: &str) {
        lock(&self.opened).push(url.to_owned());
    }
    fn open_joy_cpl(&self) -> Result<(), String> {
        *lock(&self.joy_calls) += 1;
        lock(&self.joy).clone().unwrap_or(Ok(()))
    }
    fn is_windows(&self) -> bool {
        self.windows
    }
}

fn repo_file(relative: &str) -> String {
    let path: PathBuf = [env!("CARGO_MANIFEST_DIR"), "..", "..", "..", relative]
        .iter()
        .collect();
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn world_of(spec: &Value, profile: &str) -> World {
    let names = spec["names"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned()))
        .collect();
    let logical = spec["logical"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            (
                c["type"].as_str().unwrap().to_owned(),
                c["id"].as_i64().unwrap(),
                c["label"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    World {
        profile: Some(gremlin_core::profile_xml::read(&repo_file(profile)).unwrap()),
        names,
        logical,
        windows: true,
        ..World::default()
    }
}

fn device_json(d: &Device) -> Value {
    let kind = |k: InputKind| match k {
        InputKind::Axis => "axis",
        InputKind::Button => "button",
        InputKind::Hat => "hat",
        InputKind::Other => "other",
    };
    serde_json::json!([
        d.guid,
        d.name,
        d.items
            .iter()
            .map(|i| serde_json::json!([kind(i.kind), i.id, i.text, i.maps]))
            .collect::<Vec<_>>()
    ])
}

#[test]
fn devices_and_bound_match_the_python_backend_over_every_profile_and_naming() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let mut devices = 0;
    let mut bound = 0;
    for run in golden["runs"].as_array().unwrap() {
        let profile = run["profile"].as_str().unwrap();
        let spec = &golden["scenarios"][run["scenario"].as_str().unwrap()];
        let backend = RustXboxBackend::new(Arc::new(world_of(spec, profile)));
        let got: Vec<Value> = backend.devices().iter().map(device_json).collect();
        assert_eq!(
            Value::Array(got.clone()),
            run["devices"],
            "{profile} / {}: devices",
            run["scenario"]
        );
        let got_bound: Vec<Value> = backend
            .bound()
            .iter()
            .map(|b| serde_json::json!([b.0, b.1, b.2, b.3]))
            .collect();
        assert_eq!(
            Value::Array(got_bound.clone()),
            run["bound"],
            "{profile} / {}: bound",
            run["scenario"]
        );
        devices += got.len();
        bound += got_bound.len();
    }
    assert!(
        devices >= 4 && bound >= 8,
        "{devices} devices, {bound} bound"
    );
}

#[test]
fn no_open_profile_has_no_devices_and_nothing_bound() {
    assert_eq!(golden_no_profile(), (0, 0));
    let backend = RustXboxBackend::new(Arc::new(World::default()));
    assert!(backend.devices().is_empty() && backend.bound().is_empty());
}

fn golden_no_profile() -> (usize, usize) {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    (
        golden["no_profile"]["devices"].as_array().unwrap().len(),
        golden["no_profile"]["bound"].as_array().unwrap().len(),
    )
}

#[test]
fn the_pad_snapshot_is_the_one_the_python_proxy_gives() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    for (name, report) in golden["reports"].as_object().unwrap() {
        let n: Vec<i64> = report
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_i64().unwrap())
            .collect();
        let pad = PadReport {
            buttons: n[0] as u16,
            left_trigger: n[1] as u8,
            right_trigger: n[2] as u8,
            left_x: n[3] as i16,
            left_y: n[4] as i16,
            right_x: n[5] as i16,
            right_y: n[6] as i16,
        };
        let want: HashMap<String, f64> = golden["snapshots"][name]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.as_f64().unwrap()))
            .collect();
        assert_eq!(RustXboxBackend::snapshot_of(&pad), want, "{name}");
        let backend = RustXboxBackend::new(Arc::new(World {
            report: Some(pad),
            ..World::default()
        }));
        assert_eq!(backend.state(1), want, "{name} through the world");
    }
    // A pad that is not plugged in has no state (the proxy never plugs one in).
    let backend = RustXboxBackend::new(Arc::new(World::default()));
    assert!(backend.state(3).is_empty());
}

#[test]
fn the_driver_line_reads_the_version_only_when_installed() {
    let installed = RustXboxBackend::new(Arc::new(World {
        installed: true,
        version: "1.22.0.0".into(),
        ..World::default()
    }));
    let s = installed.driver();
    assert!(s.installed && s.ready && s.version == "1.22.0.0");
    let missing = RustXboxBackend::new(Arc::new(World {
        installed: false,
        version: "9.9".into(),
        problem: ("ViGEmBus is not installed".into(), "Install it.".into()),
        ..World::default()
    }));
    let s = missing.driver();
    assert!(!s.installed && !s.ready && s.version.is_empty());
}

/// 03 S139: while Xbox output is off the page reads "off", and shows its muted line with the
/// Open Xbox Setup link instead of the red driver line. Fails on the old code: `output_on`,
/// `DriverStatus::output_off` and the page's `outputOff` did not exist, so the page could only
/// show the driver line.
#[test]
fn the_page_says_xbox_output_is_off_instead_of_the_driver_line() {
    let on = RustXboxBackend::new(Arc::new(World {
        installed: true,
        ..World::default()
    }));
    assert!(!on.driver().output_off);
    let off = RustXboxBackend::new(Arc::new(World {
        installed: true,
        output_off: true,
        ..World::default()
    }));
    assert!(off.driver().output_off);

    let qml = repo_file("qml/XboxDevice.qml");
    assert!(qml.contains("visible: _driver.outputOff || !_driver.ready"));
    assert!(qml.contains("Xbox output is off, so nothing is sent to the Xbox pads."));
    assert!(qml.contains("_driver.outputOff ? Style.fgMuted : Style.danger"));
    let model = repo_file("native/crates/ui/src/xbox_device_model.rs");
    assert!(model.contains("#[qproperty(bool, output_off, READ, NOTIFY = changed)]"));
}

#[test]
fn the_pads_and_their_names_come_from_the_output_module() {
    let backend = RustXboxBackend::new(Arc::new(World {
        pads: vec![1, 2, 3],
        ..World::default()
    }));
    assert_eq!(backend.pads_on(), vec![1, 2, 3]);
    assert_eq!(backend.pad_label(2), "pad 2");
}

#[test]
fn the_page_opens_the_driver_download_and_the_game_controllers_panel() {
    crate::test_log::capture_logs();
    let world = Arc::new(World {
        windows: true,
        ..World::default()
    });
    let backend = RustXboxBackend::new(world.clone());
    backend.open_download();
    assert_eq!(*lock(&world.opened), [VIGEM_DOWNLOAD]);
    backend.open_game_controllers();
    assert_eq!(*lock(&world.joy_calls), 1);
    *lock(&world.joy) = Some(Err("[WinError 2] gone".into()));
    backend.open_game_controllers();
    assert!(crate::test_log::logged(
        "WARN: joy.cpl failed: [WinError 2] gone"
    ));
    // Not Windows: nothing is started.
    let other = Arc::new(World::default());
    RustXboxBackend::new(other.clone()).open_game_controllers();
    assert_eq!(*lock(&other.joy_calls), 0);
}

#[test]
fn the_notices_tell_the_page_what_changed_on_the_main_thread() {
    let main = TestMain::new();
    let hub: Arc<dyn NoticeHub> = Arc::new(Hub::new(main.clone()));
    let told: Arc<Mutex<Vec<(String, bool)>>> = Arc::default();
    let (sink, probe) = (told.clone(), main.clone());
    let ids = RustXboxBackend::subscribe(
        &hub,
        Arc::new(move |kind| lock(&sink).push((kind.to_owned(), probe.is_main()))),
    );
    assert_eq!(ids.len(), 5);
    // 47: a loaded profile (`ProfileChanged`) reads like changed bindings; the old code did
    // not hear it at all, so the open Xbox Output View kept the old profile's rows.
    for topic in [
        Topic::BindingsChanged,
        Topic::ProfileChanged,
        Topic::DeviceNamesChanged,
        Topic::LogicalDeviceModified,
        Topic::XboxPadsChanged,
    ] {
        hub.send(Notice::Plain(topic), Origin::Rust);
    }
    main.run_pending();
    let kinds: Vec<String> = lock(&told).iter().map(|t| t.0.clone()).collect();
    assert_eq!(kinds, ["bindings", "bindings", "names", "logical", "pads"]);
}

#[test]
fn notices_from_worker_threads_all_arrive_on_the_main_thread() {
    let main = TestMain::new();
    let hub: Arc<dyn NoticeHub> = Arc::new(Hub::new(main.clone()));
    let told: Arc<Mutex<Vec<(String, bool)>>> = Arc::default();
    let (sink, probe) = (told.clone(), main.clone());
    RustXboxBackend::subscribe(
        &hub,
        Arc::new(move |kind| lock(&sink).push((kind.to_owned(), probe.is_main()))),
    );
    let workers: Vec<_> = (0..4)
        .map(|n| {
            let hub = hub.clone();
            gremlin_core::threads::start(
                &format!("j2w6 xbox notices {n}"),
                move || {
                    for _ in 0..50 {
                        hub.send(Notice::Plain(Topic::BindingsChanged), Origin::Rust);
                        hub.send(Notice::Plain(Topic::XboxPadsChanged), Origin::Rust);
                    }
                },
                None,
            )
            .expect("thread")
        })
        .collect();
    for w in &workers {
        assert!(w.wait(std::time::Duration::from_secs(5)));
    }
    main.run_pending();
    let told = lock(&told);
    assert_eq!(told.len(), 400);
    assert!(told.iter().all(|(_, on_main)| *on_main));
    assert_eq!(told.iter().filter(|(k, _)| k == "pads").count(), 200);
}

#[test]
fn installing_replaces_the_page_backend() {
    let first = Arc::new(RustXboxBackend::new(Arc::new(World {
        pads: vec![1],
        ..World::default()
    })));
    install(first);
    assert_eq!(
        crate::xbox_device_window::backend().unwrap().pads_on(),
        vec![1]
    );
    install(Arc::new(RustXboxBackend::new(Arc::new(World {
        pads: vec![1, 2],
        ..World::default()
    }))));
    assert_eq!(
        crate::xbox_device_window::backend().unwrap().pads_on(),
        vec![1, 2]
    );
}
