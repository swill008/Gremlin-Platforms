// SPDX-License-Identifier: GPL-3.0-only

//! `osc.diagnose` (13 S151; 09 S194). Every case fails on the old code: the call was not
//! registered (`unknown_call`), and `crate::osc_diagnose` did not exist.

use std::net::{SocketAddr, UdpSocket};
use std::time::Duration;

use gremlin_core::clock::SystemClock;
use gremlin_os_win::osc_manager::{ListenInfo, ListenState};
use gremlin_os_win::osc_net::{OscServerSettings, OscTarget};
use gremlin_os_win::osc_traffic::SenderCount;

use super::*;
use crate::osc_diagnose::{probe_udp, Probe};

struct Fake {
    targets: Vec<OscTarget>,
}

impl OscDiagSource for Fake {
    fn settings(&self) -> OscServerSettings {
        OscServerSettings {
            enabled: true,
            port: 8001,
            allow_senders: vec!["10.0.0.0/8".to_owned()],
            ..OscServerSettings::default()
        }
    }
    fn info(&self) -> ListenInfo {
        ListenInfo {
            state: ListenState::Failed,
            host: "0.0.0.0".to_owned(),
            port: 8001,
            reason: "port 8001 is in use".to_owned(),
        }
    }
    fn senders(&self) -> Vec<SenderCount> {
        vec![SenderCount {
            address: "10.0.0.7".to_owned(),
            last: 12.5,
            good: 3,
            bad: 1,
            blocked: 2,
        }]
    }
    fn targets(&self) -> Vec<OscTarget> {
        self.targets.clone()
    }
    fn port_owner(&self, _port: u16) -> Option<String> {
        Some("othergame.exe".to_owned())
    }
    fn addresses(&self) -> Vec<String> {
        vec!["192.168.1.20".to_owned()]
    }
    fn firewall_rule(&self) -> Option<bool> {
        None
    }
    fn probe(&self, target: SocketAddr) -> Probe {
        probe_udp(target, Duration::from_secs(2))
    }
}

fn api(test_mode: bool, targets: Vec<OscTarget>) -> Arc<ControlApi> {
    let api = ControlApi::new(Arc::new(SystemClock), || true, "test");
    register(&api, Arc::new(Fake { targets }), test_mode);
    api
}

fn echo() -> (u16, std::thread::JoinHandle<()>) {
    let socket = UdpSocket::bind("127.0.0.1:0").expect("a local socket");
    let port = socket.local_addr().expect("its address").port();
    socket
        .set_read_timeout(Some(Duration::from_secs(5)))
        .expect("a read limit");
    let thread = std::thread::spawn(move || {
        let mut buffer = [0_u8; 2048];
        if let Ok((len, from)) = socket.recv_from(&mut buffer) {
            let _ = socket.send_to(&buffer[..len], from);
        }
    });
    (port, thread)
}

fn target(name: &str, host: &str, port: u16) -> OscTarget {
    OscTarget {
        id: format!("id-{name}"),
        name: name.to_owned(),
        host: host.to_owned(),
        port,
    }
}

#[test]
fn the_answer_has_every_field_of_the_contract() {
    let api = api(false, vec![target("Game", "127.0.0.1", 8000)]);
    let got = api.dispatch("osc.diagnose", None);
    let result = &got["result"];
    assert_eq!(result["on"], true);
    assert_eq!(result["port"], 8001);
    assert_eq!(result["listening"], false);
    assert_eq!(result["held_by"], "othergame.exe");
    assert_eq!(result["addresses"], json!(["192.168.1.20"]));
    assert_eq!(result["listener_address"], "0.0.0.0:8001");
    assert_eq!(result["firewall_rule"], Value::Null);
    assert_eq!(result["allowed_senders"], json!(["10.0.0.0/8"]));
    assert_eq!(
        result["senders_seen"],
        json!([{"address": "10.0.0.7", "last": 12.5, "good": 3, "bad": 1, "blocked": 2}])
    );
    assert_eq!(result["send_targets"][0]["name"], "Game");
    assert!(result.get("send_test").is_none(), "no test send unasked");
}

#[test]
fn a_test_send_outside_test_mode_is_refused() {
    let api = api(false, Vec::new());
    let got = api.dispatch("osc.diagnose", Some(&json!({"send_test": true})));
    assert_eq!(got["code"], "refused");
}

#[test]
fn in_test_mode_a_loopback_echo_replies_within_two_seconds() {
    let (port, thread) = echo();
    let api = api(true, vec![target("Echo", "127.0.0.1", port)]);
    let got = api.dispatch("osc.diagnose", Some(&json!({"send_test": true})));
    thread.join().expect("the echo ended");
    let test = &got["result"]["send_test"];
    assert_eq!(test["replied"], true, "{got}");
    assert_eq!(test["target"], format!("127.0.0.1:{port}"));
    assert!(test["ms"].as_u64().expect("ms") < 2000);
}

#[test]
fn a_target_that_is_not_on_this_pc_is_bad_args() {
    let api = api(true, Vec::new());
    let got = api.dispatch(
        "osc.diagnose",
        Some(&json!({"send_test": true, "target": "8.8.8.8:53"})),
    );
    assert_eq!(got["code"], "bad_args");
    let got = api.dispatch("osc.diagnose", Some(&json!({"target": "127.0.0.1:9"})));
    assert_eq!(got["code"], "bad_args", "a target needs send_test");
}
