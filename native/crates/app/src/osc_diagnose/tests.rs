// SPDX-License-Identifier: GPL-3.0-only

//! 09 S194 (the OSC checks) and 01 S236 (the Doctor's `osc` area). None of this exists on
//! today's code, so none of these tests compile there.

#![allow(clippy::disallowed_methods, reason = "tests wait in real time")]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use super::*;

struct Fake {
    settings: OscServerSettings,
    info: ListenInfo,
    senders: Vec<SenderCount>,
    targets: Vec<OscTarget>,
    owner: Option<String>,
    addresses: Vec<String>,
    firewall: Option<bool>,
    owner_asked: AtomicUsize,
}

impl Fake {
    fn listening(host: &str, port: u16) -> Self {
        Self {
            settings: OscServerSettings {
                enabled: true,
                port,
                ..OscServerSettings::default()
            },
            info: ListenInfo {
                state: ListenState::Listening,
                host: host.to_owned(),
                port,
                reason: String::new(),
            },
            senders: Vec::new(),
            targets: Vec::new(),
            owner: None,
            addresses: vec!["192.168.1.20".to_owned()],
            firewall: Some(true),
            owner_asked: AtomicUsize::new(0),
        }
    }

    fn failed(port: u16, owner: Option<&str>) -> Self {
        let mut fake = Self::listening("0.0.0.0", port);
        fake.info.state = ListenState::Failed;
        fake.info.reason = format!("port {port} is in use");
        fake.owner = owner.map(str::to_owned);
        fake
    }
}

impl OscDiagSource for Fake {
    fn settings(&self) -> OscServerSettings {
        self.settings.clone()
    }
    fn info(&self) -> ListenInfo {
        self.info.clone()
    }
    fn senders(&self) -> Vec<SenderCount> {
        self.senders.clone()
    }
    fn targets(&self) -> Vec<OscTarget> {
        self.targets.clone()
    }
    fn port_owner(&self, _port: u16) -> Option<String> {
        self.owner_asked.fetch_add(1, Ordering::Relaxed);
        self.owner.clone()
    }
    fn addresses(&self) -> Vec<String> {
        self.addresses.clone()
    }
    fn firewall_rule(&self) -> Option<bool> {
        self.firewall
    }
    fn probe(&self, target: SocketAddr) -> Probe {
        probe_udp(target, Duration::from_millis(200))
    }
}

fn target(id: &str, name: &str, host: &str, port: u16) -> OscTarget {
    OscTarget {
        id: id.to_owned(),
        name: name.to_owned(),
        host: host.to_owned(),
        port,
    }
}

fn sender(address: &str, good: u64, bad: u64, blocked: u64) -> SenderCount {
    SenderCount {
        address: address.to_owned(),
        last: 1.0,
        good,
        bad,
        blocked,
    }
}

#[test]
fn a_port_held_by_another_program_names_it() {
    let fake = Fake::failed(8001, Some("othergame.exe"));
    let facts = read(&fake);
    assert!(facts.on && !facts.listening);
    assert_eq!(facts.port, 8001);
    assert_eq!(facts.held_by.as_deref(), Some("othergame.exe"));
    let rows = results(&facts);
    assert_eq!(rows[0].result, Outcome::Problem);
    assert!(
        rows[0].detail.contains("othergame.exe"),
        "{}",
        rows[0].detail
    );
}

#[test]
fn an_open_port_or_an_off_osc_asks_nobody_who_holds_it() {
    let open = Fake::listening("0.0.0.0", 8001);
    assert_eq!(read(&open).held_by, None);
    assert_eq!(open.owner_asked.load(Ordering::Relaxed), 0);
    let mut off = Fake::failed(8001, Some("x.exe"));
    off.settings.enabled = false;
    let facts = read(&off);
    assert!(!facts.on);
    assert_eq!(facts.held_by, None);
    assert_eq!(off.owner_asked.load(Ordering::Relaxed), 0);
    assert_eq!(results(&facts)[0].result, Outcome::Ok);
}

#[test]
fn the_facts_carry_the_listener_address_the_allowed_senders_and_the_targets() {
    let mut fake = Fake::listening("192.168.1.20", 9000);
    fake.settings.allow_senders = vec!["192.168.1.0/24".to_owned()];
    fake.senders = vec![sender("192.168.1.7", 3, 1, 0)];
    fake.targets = vec![target("t1", "Game", "127.0.0.1", 8000)];
    let facts = read(&fake);
    assert_eq!(facts.listener_address, "192.168.1.20:9000");
    assert_eq!(facts.allowed_senders, vec!["192.168.1.0/24".to_owned()]);
    assert_eq!(facts.addresses, vec!["192.168.1.20".to_owned()]);
    assert_eq!(facts.senders_seen.len(), 1);
    assert_eq!(facts.send_targets.len(), 1);
    assert_eq!(facts.firewall_rule, Some(true));
}

#[test]
fn a_test_send_to_a_loopback_echo_is_answered_within_two_seconds() {
    let echo = UdpSocket::bind("127.0.0.1:0").expect("a local socket");
    let at = echo.local_addr().expect("its address");
    echo.set_read_timeout(Some(Duration::from_secs(5)))
        .expect("a read limit");
    let thread = std::thread::spawn(move || {
        let mut buffer = [0_u8; 2048];
        if let Ok((len, from)) = echo.recv_from(&mut buffer) {
            let _ = echo.send_to(&buffer[..len], from);
        }
    });
    let probe = probe_udp(at, REPLY_WAIT);
    thread.join().expect("the echo ended");
    assert!(probe.replied);
    assert!(probe.ms < 2000, "{} ms", probe.ms);
}

#[test]
fn a_test_send_nobody_answers_says_so_within_the_wait() {
    let silent = UdpSocket::bind("127.0.0.1:0").expect("a local socket");
    let at = silent.local_addr().expect("its address");
    let started = Instant::now();
    let probe = probe_udp(at, Duration::from_millis(300));
    assert!(!probe.replied);
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn the_test_send_only_goes_to_this_pc() {
    let here = vec!["192.168.1.20".to_owned()];
    let targets = vec![
        target("far", "Far PC", "192.168.1.99", 8000),
        target("near", "Game", "127.0.0.1", 8010),
    ];
    assert_eq!(
        resolve_target(None, &targets, &here),
        Ok("127.0.0.1:8010".parse().expect("addr")),
        "the first target on this PC"
    );
    assert_eq!(
        resolve_target(Some("game"), &targets, &here),
        Ok("127.0.0.1:8010".parse().expect("addr")),
        "by name"
    );
    assert_eq!(
        resolve_target(Some("localhost:9001"), &targets, &here),
        Ok("127.0.0.1:9001".parse().expect("addr"))
    );
    assert_eq!(
        resolve_target(Some("192.168.1.20:9001"), &targets, &here),
        Ok("192.168.1.20:9001".parse().expect("addr")),
        "this PC's own address"
    );
    assert!(resolve_target(Some("Far PC"), &targets, &here).is_err());
    assert!(resolve_target(Some("8.8.8.8:53"), &targets, &here).is_err());
    assert!(resolve_target(Some("nonsense"), &targets, &here).is_err());
    assert!(resolve_target(None, &targets[..1], &here).is_err());
}

#[test]
fn the_doctor_warns_about_blocked_senders_and_a_missing_firewall_rule() {
    let mut fake = Fake::listening("0.0.0.0", 8001);
    fake.firewall = Some(false);
    fake.senders = vec![sender("10.0.0.7", 0, 0, 4), sender("10.0.0.8", 5, 0, 0)];
    let rows = results(&read(&fake));
    assert_eq!(rows[0].result, Outcome::Ok, "the port is open");
    let warnings: Vec<&CheckResult> = rows
        .iter()
        .filter(|r| r.result == Outcome::Warning)
        .collect();
    assert_eq!(warnings.len(), 2);
    assert!(warnings
        .iter()
        .any(|r| r.detail.contains("10.0.0.7") && r.fix.contains("Allowed senders")));
    assert!(warnings.iter().any(|r| r.check == "Windows Firewall"));
    assert!(rows.iter().all(|r| !r.detail.contains("10.0.0.8")));
}

#[test]
fn a_loopback_listener_needs_no_firewall_rule() {
    let mut fake = Fake::listening("127.0.0.1", 8001);
    fake.firewall = Some(false);
    let rows = results(&read(&fake));
    assert!(rows.iter().all(|r| r.check != "Windows Firewall"));
}

#[test]
fn the_doctor_check_is_on_page_09_area_osc_and_reads_the_wired_source() {
    let all = checks();
    assert_eq!(all.len(), 1);
    assert_eq!((all[0].page, all[0].area), ("09", "osc"));
    wire(Arc::new(Fake::failed(8001, Some("othergame.exe"))));
    let rows = (all[0].run)(&Scope {
        profile: true,
        settings: true,
    });
    assert!(rows.iter().any(|r| r.result == Outcome::Problem));
}
