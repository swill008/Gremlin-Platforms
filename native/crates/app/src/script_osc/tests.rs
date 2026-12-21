// SPDX-License-Identifier: GPL-3.0-only

use super::*;
use crate::osc_host::OscRows;
use std::net::UdpSocket;
use std::time::Duration;

use gremlin_core::output::{HostCall, HostRecorder};
use gremlin_os_win::osc_net::{OscRoutes, OscShared, OscTarget, UdpOscSender};

fn targets() -> Targets {
    Arc::new(|| {
        vec![
            ("t-main".to_owned(), "Lights".to_owned()),
            ("t-two".to_owned(), "  Second Target ".to_owned()),
            (String::new(), "No Id".to_owned()),
        ]
    })
}

/// A script's sender over the test mode recorder: nothing goes on the network.
fn over_recorder() -> (AppScriptOsc, HostRecorder) {
    let recorder = HostRecorder::new();
    let osc = AppScriptOsc::new(
        targets(),
        Box::new(recorder.clone()),
        Tracer::new(Arc::new(gremlin_core::clock::SystemClock), None),
    );
    (osc, recorder)
}

fn sent(recorder: &HostRecorder) -> Vec<OscRequest> {
    recorder
        .take()
        .into_iter()
        .filter_map(|call| match call {
            HostCall::Osc(request) => Some(request),
            _ => None,
        })
        .collect()
}

fn number(value: f64, kind: OscType) -> CoreArg {
    CoreArg {
        value: OscValue::Number(value),
        kind,
    }
}

#[test]
fn a_send_reaches_the_sender_with_the_targets_id_and_the_scripts_values() {
    let (osc, recorder) = over_recorder();
    let types = vec!["int".to_owned(), "text".to_owned()];
    assert!(osc.send(
        "  lIGHTs ",
        "/a",
        &[
            OscArg::Int(1),
            OscArg::Float(2.5),
            OscArg::Bool(true),
            OscArg::Text("t".into()),
        ],
        Some(&types),
    ));
    assert_eq!(
        sent(&recorder),
        vec![OscRequest {
            target: "t-main".into(),
            address: "/a".into(),
            args: vec![
                number(1.0, OscType::Int),
                CoreArg {
                    value: OscValue::Number(2.5),
                    kind: OscType::Text
                },
                number(1.0, OscType::Auto),
                CoreArg {
                    value: OscValue::Text("t".into()),
                    kind: OscType::Auto
                },
            ],
            source: "script".into(),
        }]
    );
}

#[test]
fn a_bool_or_int_sent_as_text_is_written_as_python_str_does() {
    let (osc, recorder) = over_recorder();
    let types = vec!["text".to_owned(), "text".to_owned(), "float".to_owned()];
    assert!(osc.send(
        "Second Target",
        "/t",
        &[OscArg::Bool(false), OscArg::Int(7), OscArg::Int(3)],
        Some(&types),
    ));
    let request = sent(&recorder).remove(0);
    assert_eq!(request.target, "t-two");
    assert_eq!(
        request.args,
        vec![
            CoreArg {
                value: OscValue::Text("False".into()),
                kind: OscType::Text
            },
            CoreArg {
                value: OscValue::Text("7".into()),
                kind: OscType::Text
            },
            number(3.0, OscType::Float),
        ]
    );
}

#[test]
fn a_bad_address_or_an_unknown_target_sends_nothing() {
    let (osc, recorder) = over_recorder();
    for address in ["", "x", "/has space", "/a#b", "/pat*", "/a?"] {
        assert!(!osc.send("Lights", address, &[], None), "{address:?}");
    }
    // A name no target has, an empty name, and a target with no id.
    assert!(!osc.send("Nobody", "/ok", &[], None));
    assert!(!osc.send("  ", "/ok", &[], None));
    assert!(!osc.send("No Id", "/ok", &[], None));
    assert_eq!(sent(&recorder), Vec::new());
}

#[test]
fn a_refusal_is_logged_once_for_the_run() {
    let (osc, _) = over_recorder();
    assert!(!osc.send("Nobody", "/ok", &[], None));
    assert!(!osc.send("Nobody", "/other", &[], None));
    assert!(!osc.send("Somebody", "/ok", &[], None));
    assert!(!osc.send("Lights", "/pat*", &[], None));
    assert!(!osc.send("Lights", "/pat*", &[], None));
    assert_eq!(
        lock(&osc.logged)
            .iter()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>(),
        [
            "script-osc-address /pat*",
            "script-osc-target Nobody",
            "script-osc-target Somebody",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect()
    );
}

#[test]
fn a_refusal_is_a_blocked_inputs_line_in_trace() {
    let tracer = Tracer::new(Arc::new(gremlin_core::clock::SystemClock), None);
    tracer.set_osc(OscArea::Inputs, true);
    tracer.set_enabled(true);
    let osc = AppScriptOsc::new(targets(), Box::new(HostRecorder::new()), tracer.clone());
    assert!(!osc.send("Nobody", "/ok", &[], None));
    assert!(!osc.send("Lights", "/pat*", &[], None));
    let lines: Vec<String> = tracer.lines().into_iter().map(|line| line.detail).collect();
    assert!(
        lines
            .iter()
            .any(|l| l.contains("script send to /ok refused: no target named Nobody")),
        "{lines:?}"
    );
    assert!(
        lines.iter().any(|l| l.contains(
            "script send to /pat* refused: An OSC address you send to can't contain pattern characters (* ? [ ] { })."
        )),
        "{lines:?}"
    );
}

/// The real sender, to a socket of this test on the loopback address with a port the OS
/// picked: what goes on the wire is the sender's own message (`UdpOscSender`).
#[test]
fn a_send_over_the_real_sender_reaches_a_loopback_socket() {
    let sink = UdpSocket::bind("127.0.0.1:0").expect("bind loopback");
    sink.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    let port = sink.local_addr().unwrap().port();
    let routes = OscRoutes {
        output_enabled: true,
        reply_to_sender: false,
        targets: vec![OscTarget {
            id: "t-main".into(),
            name: "Lights".into(),
            host: "127.0.0.1".into(),
            port,
        }],
    };
    let mut sender = UdpOscSender::new(OscShared::new(), routes);
    sender.set_running(true);
    let osc = AppScriptOsc::new(
        targets(),
        Box::new(sender),
        Tracer::new(Arc::new(gremlin_core::clock::SystemClock), None),
    );
    let types = vec!["int".to_owned()];
    assert!(osc.send("lights", "/mix", &[OscArg::Float(2.4)], Some(&types)));
    let mut buffer = [0_u8; 512];
    let (len, _) = sink.recv_from(&mut buffer).expect("the message");
    let message = gremlin_core::osc::decode_message(&buffer[..len]).expect("decode");
    assert_eq!(message.address, "/mix");
    assert_eq!(message.args, vec![gremlin_core::osc::Value::Int(2)]);
}

#[test]
fn oscs_inputs_are_listed_for_a_script() {
    let doc = serde_json::json!({
        "inputs": [
            {"uid": "u-1", "type": "button", "label": "/Fire", "mode": "button",
             "cmd_mode": "data", "data": ["1", "go"], "source": 2},
            {"uid": "u-2", "label": "/throttle", "mode": "axis", "range_max": 1,
             "range_min": -1.0, "deadzone": [-0.2, 0.2], "invert": true},
        ]
    });
    let rows = inputs_of(&OscRows::load(&doc));
    assert_eq!(rows.len(), 2);
    let (fire, throttle) = (&rows[0], &rows[1]);
    assert_eq!(
        (
            fire.uid.as_str(),
            fire.input_type.as_str(),
            fire.label.as_str(),
            fire.cmd_mode.as_str(),
            fire.data.clone(),
            fire.source
        ),
        (
            "u-1",
            "JoystickButton",
            "/Fire",
            "data",
            vec!["1".to_owned(), "go".to_owned()],
            2
        )
    );
    assert_eq!(
        (
            throttle.input_type.as_str(),
            throttle.range_min,
            throttle.deadzone,
            throttle.invert
        ),
        ("JoystickAxis", -1.0, (-0.2, 0.2), true)
    );
    // Numbered per type, from 1.
    assert_eq!((fire.input_id, throttle.input_id), (1, 1));
}
