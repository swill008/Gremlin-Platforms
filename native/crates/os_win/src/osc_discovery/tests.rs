// SPDX-License-Identifier: GPL-3.0-only

//! Discovery over a fake transport: golden against the old program's OSC discovery over its
//! stand-in zeroconf library (saved answers, kept by hand), plus
//! races and the `mdns-sd` conversions. Nothing here opens a socket.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::sync::{lock, Event};
use serde_json::Value;

use super::*;

const WAIT: Duration = Duration::from_secs(10);
type Log = Arc<Mutex<Vec<Vec<String>>>>;

fn cases() -> Value {
    serde_json::from_str(include_str!("testdata/cases.json")).expect("cases.json")
}

struct FakeHost {
    locals: Mutex<Vec<String>>,
    pc: Mutex<String>,
}

impl HostInfo for FakeHost {
    fn pc_name(&self) -> String {
        lock(&self.pc).clone()
    }
    fn local_ipv4_addresses(&self) -> Vec<String> {
        lock(&self.locals).clone()
    }
}

#[derive(Default)]
struct FakeNet {
    log: Log,
    sink: Arc<Mutex<Option<Sink>>>,
    opened: Arc<AtomicUsize>,
    /// `open` fails while set.
    refuse: Arc<AtomicBool>,
}

impl Transport for FakeNet {
    fn open(&self) -> Result<Box<dyn Session>, String> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err("no network".into());
        }
        self.opened.fetch_add(1, Ordering::SeqCst);
        lock(&self.log).push(vec!["open".into()]);
        Ok(Box::new(FakeSession {
            log: Arc::clone(&self.log),
            sink: Arc::clone(&self.sink),
            registered: None,
        }))
    }
}

struct FakeSession {
    log: Log,
    sink: Arc<Mutex<Option<Sink>>>,
    registered: Option<(String, u16)>,
}

impl Session for FakeSession {
    fn register(&mut self, a: &Announcement) -> Result<String, String> {
        lock(&self.log).push(vec!["register".into(), a.name.clone(), a.port.to_string()]);
        self.registered = Some((a.name.clone(), a.port));
        Ok(a.name.clone())
    }
    fn unregister(&mut self, _name: &str) -> Result<(), String> {
        let (name, port) = self.registered.take().expect("registered");
        lock(&self.log).push(vec!["unregister".into(), name, port.to_string()]);
        Ok(())
    }
    fn browse(&mut self, service_type: &str, sink: Sink) -> Result<Box<dyn Browser>, String> {
        lock(&self.log).push(vec!["browse".into(), service_type.into()]);
        *lock(&self.sink) = Some(sink);
        Ok(Box::new(FakeBrowser {
            log: Arc::clone(&self.log),
        }))
    }
    fn close(&mut self) -> Result<(), String> {
        lock(&self.log).push(vec!["close".into()]);
        Ok(())
    }
}

struct FakeBrowser {
    log: Log,
}

impl Browser for FakeBrowser {
    fn cancel(&mut self) -> Result<(), String> {
        lock(&self.log).push(vec!["cancel".into()]);
        Ok(())
    }
}

struct Rig {
    d: Discovery,
    net: Arc<FakeNet>,
    host: Arc<FakeHost>,
    settings: Arc<Mutex<Settings>>,
}

fn rig() -> Rig {
    let net = Arc::new(FakeNet::default());
    let host = Arc::new(FakeHost {
        locals: Mutex::new(vec!["192.168.1.5".into()]),
        pc: Mutex::new("TESTPC".into()),
    });
    let settings = Arc::new(Mutex::new(Settings::default()));
    let log = Arc::clone(&net.log);
    let read = Arc::clone(&settings);
    let d = Discovery::new(
        net.clone(),
        host.clone(),
        Arc::new(move || Ok(lock(&read).clone())),
        Arc::new(move || lock(&log).push(vec!["emit".into()])),
    );
    Rig {
        d,
        net,
        host,
        settings,
    }
}

fn texts(row: &Value) -> Vec<String> {
    row.as_array()
        .expect("log row")
        .iter()
        .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned))
        .collect()
}

fn rows_of(v: &Value) -> Vec<Row> {
    v.as_array()
        .expect("rows")
        .iter()
        .map(|r| Row {
            name: r["name"].as_str().unwrap().to_owned(),
            host: r["host"].as_str().unwrap().to_owned(),
            port: u16::try_from(r["port"].as_u64().unwrap()).unwrap(),
        })
        .collect()
}

fn settle(d: &Discovery) {
    assert!(d.wait_idle(WAIT), "discovery worker did not finish");
}

#[test]
fn addresses_equal_python() {
    let doc = cases();
    for case in doc["addresses"].as_array().unwrap() {
        let r = rig();
        *lock(&r.host.locals) = case["local"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect();
        let got: Vec<String> =
            r.d.addresses(case["host"].as_str().unwrap())
                .iter()
                .map(Ipv4Addr::to_string)
                .collect();
        let want: Vec<String> = case["addresses"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_owned())
            .collect();
        assert_eq!(
            got, want,
            "host {:?} local {:?}",
            case["host"], case["local"]
        );
    }
}

#[test]
fn lookups_equal_python() {
    for case in cases()["lookups"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let addresses: Vec<IpAddr> = case["addresses"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().parse().unwrap())
            .collect();
        let port = u16::try_from(case["port"].as_u64().unwrap()).unwrap();
        let got = lookup(SERVICE_TYPE, name, port, &addresses);
        let want = case["row"]
            .as_object()
            .map(|_| rows_of(&Value::Array(vec![case["row"].clone()])).remove(0));
        assert_eq!(got, want, "lookup {name}");
    }
}

/// Runs one scenario of the golden file and compares every step.
fn run_scenario(sc: &Value) {
    let name = sc["name"].as_str().unwrap();
    let r = rig();
    let mut remote: HashMap<String, (u16, Vec<IpAddr>)> = HashMap::new();
    for step in sc["steps"].as_array().unwrap() {
        let op = &step["op"];
        let before = lock(&r.net.log).len();
        match op["op"].as_str().unwrap() {
            "announce" => {
                r.d.set_announce(
                    op["on"].as_bool().unwrap(),
                    op["port"].as_i64().unwrap(),
                    op["host"].as_str().unwrap_or(""),
                );
                settle(&r.d);
            }
            "find" => {
                r.d.set_find(op["on"].as_bool().unwrap());
                settle(&r.d);
            }
            "settings" => {
                let s = &op["server"];
                *lock(&r.settings) = Settings {
                    announce: s["announce"].as_bool().unwrap(),
                    port: s["port"].as_i64().unwrap(),
                    host: s["host"].as_str().unwrap().to_owned(),
                    find_devices: s["find_devices"].as_bool().unwrap(),
                };
                r.d.apply_settings();
                settle(&r.d);
            }
            "fire" => {
                for item in op["remote"].as_array().into_iter().flatten() {
                    let addrs = item["addresses"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|a| a.as_str().unwrap().parse().unwrap())
                        .collect();
                    remote.insert(
                        item["name"].as_str().unwrap().to_owned(),
                        (
                            u16::try_from(item["port"].as_u64().unwrap()).unwrap(),
                            addrs,
                        ),
                    );
                }
                let fire = op["name"].as_str().unwrap().to_owned();
                let sink = lock(&r.net.sink).clone().expect("a browse was started");
                if op["state"] == "Removed" {
                    sink(Change::Removed { name: fire });
                } else if let Some((port, addresses)) = remote.get(&fire) {
                    sink(Change::Resolved {
                        name: fire,
                        service_type: SERVICE_TYPE.into(),
                        port: *port,
                        addresses: addresses.clone(),
                    });
                }
            }
            "shutdown" => r.d.shutdown(SHUTDOWN_WAIT),
            other => panic!("unknown op {other}"),
        }
        let log: Vec<Vec<String>> = lock(&r.net.log)[before..].to_vec();
        let want: Vec<Vec<String>> = step["log"].as_array().unwrap().iter().map(texts).collect();
        assert_eq!(log, want, "{name}: calls after {op}");
        assert_eq!(
            r.d.found(),
            rows_of(&step["found"]),
            "{name}: found after {op}"
        );
    }
}

#[test]
fn scenarios_equal_python() {
    let doc = cases();
    let scenarios = doc["scenarios"].as_array().unwrap();
    assert_eq!(scenarios.len(), 9);
    for sc in scenarios {
        run_scenario(sc);
    }
}

#[test]
fn service_name_is_the_pc_name() {
    let r = rig();
    assert_eq!(r.d.service_name(), "Gremlin-Platforms on TESTPC");
    assert_eq!(cases()["pc"], "TESTPC");
}

#[test]
fn nothing_opens_while_both_switches_are_off() {
    let r = rig();
    r.d.set_announce(false, 8001, "");
    r.d.set_find(false);
    assert!(!r.d.is_busy());
    r.d.shutdown(SHUTDOWN_WAIT);
    assert_eq!(r.net.opened.load(Ordering::SeqCst), 0);
}

#[test]
fn test_mode_applies_nothing() {
    let r = rig();
    *lock(&r.settings) = Settings {
        announce: true,
        port: 9,
        host: String::new(),
        find_devices: true,
    };
    r.d.start(true);
    assert!(!r.d.is_busy());
    assert_eq!(r.net.opened.load(Ordering::SeqCst), 0);
    r.d.start(false);
    settle(&r.d);
    assert_eq!(r.net.opened.load(Ordering::SeqCst), 1);
}

#[test]
fn a_transport_that_cannot_open_is_retried_on_the_next_change_and_logged_once() {
    let r = rig();
    r.net.refuse.store(true, Ordering::SeqCst);
    r.d.set_find(true);
    settle(&r.d);
    assert_eq!(r.net.opened.load(Ordering::SeqCst), 0);
    assert!(!r.d.is_busy(), "the worker ended; the program goes on");
    r.net.refuse.store(false, Ordering::SeqCst);
    r.d.set_announce(true, 7000, "");
    settle(&r.d);
    assert_eq!(r.net.opened.load(Ordering::SeqCst), 1);
    assert!(
        lock(&r.net.log).iter().any(|l| l[0] == "browse"),
        "find was still wanted"
    );
    let state = lock(&r.d.inner.state);
    assert_eq!(state.logged, vec!["osc-discovery-apply"]);
}

#[test]
fn a_port_that_is_not_a_port_is_an_apply_error_not_a_crash() {
    let r = rig();
    r.d.set_announce(true, 70_000, "");
    settle(&r.d);
    assert!(lock(&r.net.log).iter().all(|l| l[0] != "register"));
    assert!(r.d.announcement(70_000, "").is_err());
}

/// python-zeroconf's `ServiceInfo` refuses an instance name over 63 UTF-8 bytes or with an ASCII
/// control character (`BadTypeInNameException`, an apply error in the old program); a dot is fine. The
/// cases were run through `zeroconf.ServiceInfo` (0.147.0) with the same names.
#[test]
fn a_pc_name_zeroconf_refuses_is_an_apply_error() {
    let r = rig();
    for (pc, refused) in [
        ("A".repeat(42), false),
        ("A".repeat(43), true),
        ("\u{e9}".repeat(21), false),
        ("\u{e9}".repeat(22), true),
        ("AB\u{1f}C".to_owned(), true),
        ("AB\u{7f}C".to_owned(), true),
        ("A\tB".to_owned(), true),
        ("A.B".to_owned(), false),
    ] {
        *lock(&r.host.pc) = pc.clone();
        assert_eq!(r.d.announcement(7000, "").is_err(), refused, "{pc:?}");
    }
}

/// Race: switches changed while the worker is applying are all applied (the worker
/// re-reads what is wanted before it ends), and no call leaves two workers.
#[test]
fn switches_changed_while_the_worker_runs_end_in_the_last_state() {
    for _ in 0..50 {
        let r = rig();
        let d1 = r.d.clone();
        let flipper = gremlin_core::threads::start(
            "test flipper",
            move || {
                for i in 0..20 {
                    d1.set_find(i % 2 == 0);
                    d1.set_announce(i % 3 == 0, 8000 + i, "");
                }
                d1.set_find(true);
                d1.set_announce(true, 9100, "");
            },
            None,
        )
        .unwrap();
        assert!(flipper.wait(WAIT));
        settle(&r.d);
        let log = lock(&r.net.log).clone();
        let opens = log.iter().filter(|l| l[0] == "open").count();
        let closes = log.iter().filter(|l| l[0] == "close").count();
        assert_eq!(opens, closes + 1, "one session open at the end: {log:?}");
        let registers = log.iter().filter(|l| l[0] == "register").count();
        let unregisters = log.iter().filter(|l| l[0] == "unregister").count();
        assert_eq!(registers, unregisters + 1);
        assert_eq!(log.iter().rfind(|l| l[0] == "register").unwrap()[2], "9100");
        let browses = log.iter().filter(|l| l[0] == "browse").count();
        let cancels = log.iter().filter(|l| l[0] == "cancel").count();
        assert_eq!(browses, cancels + 1);
        r.d.shutdown(SHUTDOWN_WAIT);
        assert!(!r.d.is_busy());
    }
}

/// Race: a browser change that arrives while find is being turned off never leaves a row.
#[test]
fn a_change_after_find_is_off_is_dropped() {
    let r = rig();
    r.d.set_find(true);
    settle(&r.d);
    let sink = lock(&r.net.sink).clone().unwrap();
    r.d.set_find(false);
    settle(&r.d);
    sink(Change::Resolved {
        name: "Late._osc._udp.local.".into(),
        service_type: SERVICE_TYPE.into(),
        port: 1,
        addresses: vec!["10.0.0.1".parse().unwrap()],
    });
    assert!(r.d.found().is_empty());
}

/// A browse that reports before `browse` returns is kept (the old program drops it: gap G-OSC-DISC-RACE).
#[test]
fn a_change_during_browse_is_kept() {
    struct Eager(FakeNet);
    struct EagerSession(FakeSession);
    impl Transport for Eager {
        fn open(&self) -> Result<Box<dyn Session>, String> {
            Ok(Box::new(EagerSession(FakeSession {
                log: Arc::clone(&self.0.log),
                sink: Arc::clone(&self.0.sink),
                registered: None,
            })))
        }
    }
    impl Session for EagerSession {
        fn register(&mut self, a: &Announcement) -> Result<String, String> {
            self.0.register(a)
        }
        fn unregister(&mut self, name: &str) -> Result<(), String> {
            self.0.unregister(name)
        }
        fn browse(&mut self, t: &str, sink: Sink) -> Result<Box<dyn Browser>, String> {
            sink(Change::Resolved {
                name: "Early._osc._udp.local.".into(),
                service_type: SERVICE_TYPE.into(),
                port: 7,
                addresses: vec!["10.0.0.7".parse().unwrap()],
            });
            self.0.browse(t, sink)
        }
        fn close(&mut self) -> Result<(), String> {
            self.0.close()
        }
    }
    let d = Discovery::new(
        Arc::new(Eager(FakeNet::default())),
        Arc::new(FakeHost {
            locals: Mutex::new(vec![]),
            pc: Mutex::new("TESTPC".into()),
        }),
        Arc::new(|| Ok(Settings::default())),
        Arc::new(|| {}),
    );
    d.set_find(true);
    settle(&d);
    assert_eq!(d.found().len(), 1);
    d.shutdown(SHUTDOWN_WAIT);
}

/// Shutdown is bounded: a transport that hangs in `close` does not hold quit past the wait.
#[test]
fn shutdown_gives_up_after_its_wait_and_logs_once() {
    struct Stuck(Arc<Event>);
    struct StuckSession(Arc<Event>);
    impl Transport for Stuck {
        fn open(&self) -> Result<Box<dyn Session>, String> {
            Ok(Box::new(StuckSession(Arc::clone(&self.0))))
        }
    }
    impl Session for StuckSession {
        fn register(&mut self, a: &Announcement) -> Result<String, String> {
            Ok(a.name.clone())
        }
        fn unregister(&mut self, _: &str) -> Result<(), String> {
            Ok(())
        }
        fn browse(&mut self, _: &str, _: Sink) -> Result<Box<dyn Browser>, String> {
            Err("unused".into())
        }
        fn close(&mut self) -> Result<(), String> {
            // The test releases it in the end; the wait is bounded either way.
            self.0.wait_timeout(Duration::from_secs(5));
            Ok(())
        }
    }
    let release = Arc::new(Event::new());
    let d = Discovery::new(
        Arc::new(Stuck(Arc::clone(&release))),
        Arc::new(FakeHost {
            locals: Mutex::new(vec![]),
            pc: Mutex::new("TESTPC".into()),
        }),
        Arc::new(|| Ok(Settings::default())),
        Arc::new(|| {}),
    );
    d.set_announce(true, 5000, "");
    settle(&d);
    d.shutdown(Duration::from_millis(100));
    assert!(d.is_busy(), "the stuck close still runs");
    assert_eq!(lock(&d.inner.state).logged, vec!["osc-discovery-quit"]);
    release.set();
    settle(&d);
}

mod mdns_conversions {
    use mdns_sd::{ServiceEvent, ServiceInfo};

    use super::super::mdns::{change_from_event, service_info};
    use super::*;

    fn resolved(fullname: &str, port: u16, ips: &[&str]) -> ServiceEvent {
        let addresses: Vec<IpAddr> = ips.iter().map(|ip| ip.parse().unwrap()).collect();
        let label = fullname.strip_suffix(&format!(".{SERVICE_TYPE}")).unwrap();
        let unescaped = label.replace("\\", "");
        let info = ServiceInfo::new(
            SERVICE_TYPE,
            &unescaped,
            "pad.local.",
            &addresses[..],
            port,
            None::<HashMap<String, String>>,
        )
        .unwrap();
        ServiceEvent::ServiceResolved(Box::new(info.as_resolved_service()))
    }

    #[test]
    fn a_resolved_service_keeps_dots_in_its_name_and_lists_addresses_ascending() {
        let change = change_from_event(&resolved(
            r"a\.b._osc._udp.local.",
            9000,
            &["10.0.0.9", "10.0.0.2", "9.9.9.9"],
        ))
        .unwrap();
        assert_eq!(
            change,
            Change::Resolved {
                name: "a.b._osc._udp.local.".into(),
                service_type: SERVICE_TYPE.into(),
                port: 9000,
                addresses: ["9.9.9.9", "10.0.0.2", "10.0.0.9"]
                    .iter()
                    .map(|a| a.parse().unwrap())
                    .collect(),
            }
        );
    }

    #[test]
    fn removed_and_found_events() {
        let removed = ServiceEvent::ServiceRemoved(
            SERVICE_TYPE.into(),
            r"TouchOSC on iPad._osc._udp.local.".into(),
        );
        assert_eq!(
            change_from_event(&removed),
            Some(Change::Removed {
                name: "TouchOSC on iPad._osc._udp.local.".into()
            })
        );
        let found = ServiceEvent::ServiceFound(SERVICE_TYPE.into(), "x._osc._udp.local.".into());
        assert_eq!(change_from_event(&found), None);
        assert_eq!(
            change_from_event(&ServiceEvent::SearchStarted("t".into())),
            None
        );
    }

    #[test]
    fn the_announcement_is_the_services_python_makes() {
        let a = Announcement {
            service_type: SERVICE_TYPE.into(),
            name: "Gremlin-Platforms on TESTPC._osc._udp.local.".into(),
            addresses: vec![Ipv4Addr::new(192, 168, 1, 5)],
            port: 8001,
            server: "TESTPC.local.".into(),
        };
        let info = service_info(&a).unwrap();
        assert_eq!(
            info.get_fullname(),
            "Gremlin-Platforms on TESTPC._osc._udp.local."
        );
        assert_eq!(info.get_type(), SERVICE_TYPE);
        assert_eq!(info.get_hostname(), "TESTPC.local.");
        assert_eq!(info.get_port(), 8001);
        assert!(info
            .get_addresses_v4()
            .contains(&Ipv4Addr::new(192, 168, 1, 5)));
        assert!(
            !info.is_addr_auto(),
            "no automatic addresses: the list given is the list"
        );
        // Empty TXT properties, as `properties={}` in the old program.
        assert!(info.get_properties().is_empty());
        // No addresses: announced without any (python-zeroconf does the same).
        let none = service_info(&Announcement {
            addresses: vec![],
            ..a
        })
        .unwrap();
        assert!(none.get_addresses().is_empty());
    }
}
