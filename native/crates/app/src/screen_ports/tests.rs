// SPDX-License-Identifier: GPL-3.0-only

//! The screens' ports over fakes: the fake drivers' engine, a hub on the test main thread, a
//! network that records. Nothing reaches the network, a device or the clipboard.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::notices::hub::Hub;
use serde_json::json;

use super::*;
use crate::runtime::main_jobs::MainJobs;
use crate::runtime::{Options, TestInputs};

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gremlin-wire6-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn doc(value: Value) -> Doc {
    value.as_object().cloned().unwrap()
}

fn hub_over(main: &Arc<MainJobs>) -> Arc<dyn NoticeHub> {
    Arc::new(Hub::new(
        Arc::clone(main) as Arc<dyn gremlin_core::notices::MainThread>
    ))
}

/// A network that counts what it is asked and records the announcements.
#[derive(Default)]
struct Spy {
    opened: AtomicUsize,
    registered: Mutex<Vec<(String, u16)>>,
}

struct SpySession(Arc<Spy>);

struct SpyNet(Arc<Spy>);

impl Transport for SpyNet {
    fn open(&self) -> Result<Box<dyn Session>, String> {
        self.0.opened.fetch_add(1, Ordering::SeqCst);
        Ok(Box::new(SpySession(Arc::clone(&self.0))))
    }
}

impl Session for SpySession {
    fn register(&mut self, a: &Announcement) -> Result<String, String> {
        lock(&self.0.registered).push((a.name.clone(), a.port));
        Ok(a.name.clone())
    }
    fn unregister(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn browse(&mut self, _: &str, _: Sink) -> Result<Box<dyn Browser>, String> {
        Ok(Box::new(OffBrowser))
    }
    fn close(&mut self) -> Result<(), String> {
        Ok(())
    }
}

#[test]
fn the_server_settings_read_as_pythons_apply_settings_reads_them() {
    let s = settings_of(&doc(json!({
        "announce": true, "port": 9000, "host": "10.0.0.5", "find_devices": 1
    })));
    assert_eq!(
        s,
        Settings {
            announce: true,
            port: 9000,
            host: "10.0.0.5".into(),
            find_devices: true
        }
    );
    // `int(server.get("port") or 0)`, `bool(...)`, `str(... or "")`.
    let s = settings_of(&doc(json!({
        "announce": 0, "port": "8000", "host": null, "find_devices": ""
    })));
    assert_eq!(
        s,
        Settings {
            announce: false,
            port: 8000,
            host: String::new(),
            find_devices: false
        }
    );
    assert_eq!(settings_of(&Doc::new()).port, 0);
}

#[test]
fn the_test_mode_network_opens_sessions_and_nothing_leaves_the_pc() {
    let mut session = OffTransport.open().unwrap();
    let announcement = Announcement {
        service_type: "_osc._udp.local.".into(),
        name: "Gremlin-Platforms on PC._osc._udp.local.".into(),
        addresses: vec![],
        port: 9000,
        server: "PC.local.".into(),
    };
    assert_eq!(session.register(&announcement).unwrap(), announcement.name);
    let mut browser = session
        .browse("_osc._udp.local.", Arc::new(|_| {}))
        .unwrap();
    assert!(browser.cancel().is_ok());
    assert!(session.unregister(&announcement.name).is_ok());
    assert!(session.close().is_ok());
}

/// A part over discovery that reads its settings from `read`.
fn part_over(
    spy: &Arc<Spy>,
    hub: &Arc<dyn NoticeHub>,
    test_mode: bool,
    reads: &Arc<AtomicUsize>,
) -> DiscoveryPart {
    let count = Arc::clone(reads);
    let discovery = Discovery::new(
        Arc::new(SpyNet(Arc::clone(spy))),
        Arc::new(SystemHost),
        Arc::new(move || {
            count.fetch_add(1, Ordering::SeqCst);
            Ok(Settings {
                announce: true,
                port: 9000,
                host: "10.0.0.5".into(),
                find_devices: false,
            })
        }),
        Arc::new(|| {}),
    );
    DiscoveryPart::new(discovery, Arc::clone(hub), test_mode)
}

#[test]
fn discovery_starts_off_in_test_mode_and_follows_the_settings_notice_otherwise() {
    let main = Arc::new(MainJobs::default());
    let hub = hub_over(&main);

    // Test mode: nothing is read, announced or followed.
    let (spy, reads) = (Arc::new(Spy::default()), Arc::new(AtomicUsize::new(0)));
    let part = part_over(&spy, &hub, true, &reads);
    part.start().unwrap();
    hub.send(Notice::Plain(Topic::OscServerSettingsChanged), Origin::Rust);
    main.run_pending();
    assert_eq!(reads.load(Ordering::SeqCst), 0);
    assert_eq!(spy.opened.load(Ordering::SeqCst), 0);
    part.stop(Duration::from_secs(2)).unwrap();

    // Normal mode: the settings apply at start and again on each notice; at stop it lets go.
    let (spy, reads) = (Arc::new(Spy::default()), Arc::new(AtomicUsize::new(0)));
    let part = part_over(&spy, &hub, false, &reads);
    part.start().unwrap();
    assert_eq!(reads.load(Ordering::SeqCst), 1);
    hub.send(Notice::Plain(Topic::OscServerSettingsChanged), Origin::Rust);
    main.run_pending();
    assert_eq!(reads.load(Ordering::SeqCst), 2);
    part.discovery.wait_idle(Duration::from_secs(2));
    assert_eq!(
        lock(&spy.registered).first().map(|(_, port)| *port),
        Some(9000)
    );
    part.stop(Duration::from_secs(2)).unwrap();
    hub.send(Notice::Plain(Topic::OscServerSettingsChanged), Origin::Rust);
    main.run_pending();
    assert_eq!(
        reads.load(Ordering::SeqCst),
        2,
        "stopped: no longer followed"
    );
}

#[test]
fn the_clipboard_adapter_refuses_without_a_gui_application_and_touches_nothing() {
    // No QGuiApplication in this thread's process state: the shim answers false before it
    // reaches any clipboard. (The set itself is tested in `gremlin_ui_shim` over the
    // off-screen platform, after asserting it.)
    if app_shim::app_platform_name().is_empty() {
        assert!(!QtClipboard.set_text("wire6 must not reach a clipboard"));
    }
}

/// A runtime over the fake drivers in a temporary user folder.
fn runtime_in(
    dir: &Path,
    hub: &Arc<dyn NoticeHub>,
    main: &Arc<MainJobs>,
) -> (Runtime, Arc<Config>) {
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let config = Arc::new(Config::open(
        dir.join("configuration.json"),
        Arc::clone(&clock),
    ));
    let runtime = Runtime::build_test_mode(
        TestInputs {
            clock,
            config: Arc::clone(&config),
            notices: Arc::clone(hub),
            main: Arc::clone(main),
        },
        &Options {
            no_hooks: true,
            user_folder: dir.to_path_buf(),
            folders: None,
        },
    )
    .unwrap();
    (runtime, config)
}

#[test]
fn the_install_adds_discovery_and_the_world_and_ports_answer_over_the_fake_drivers() {
    let dir = temp_dir("install");
    let main = Arc::new(MainJobs::default());
    let hub = hub_over(&main);
    let (runtime, config) = runtime_in(&dir, &hub, &main);
    install(&runtime, &config, &hub, true);
    // Discovery's step now exists (off in test mode) and its stop works.
    runtime.start_step(Step::OscDiscovery).unwrap();

    let engine = Arc::clone(runtime.engine().unwrap());
    let world = EngineCalibrationWorld::new(Arc::clone(&engine));
    assert_eq!(world.modules_dir(), dir.join("modules"));
    let sources = world.sources();
    assert_eq!(sources.sticks.len(), 1, "the fake Test Stick");
    let stick = sources.sticks[0].guid.clone();
    assert!(!world.axes(&stick).unwrap().is_empty());
    assert_eq!(world.axes("11111111-2222-3333-4444-555555555555"), None);
    world.reload_calibration(&stick, 1);

    let ports = EngineFeedbackPorts::new(Arc::clone(&engine));
    assert_eq!(ports.ids().unwrap(), vec![1], "the fake vJoy 1");
    assert_eq!(ports.actions(), None, "no profile is open");
    assert!(ports.controls().is_empty(), "no Logical Device file");

    runtime.shutdown(Duration::from_secs(2));
    let _ = std::fs::remove_dir_all(&dir);
}
