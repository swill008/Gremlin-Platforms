// SPDX-License-Identifier: GPL-3.0-only

//! 09 S194: per-sender counts for the OSC checks. They need `OscTraffic::senders`, which does
//! not exist on today's code (these tests do not compile there).

use super::*;

#[test]
fn each_sender_counts_good_bad_and_blocked_apart() {
    let traffic = OscTraffic::new();
    traffic.note(
        Direction::In,
        "/a",
        &[],
        "10.0.0.5:9000",
        &["Input".to_owned()],
    );
    traffic.note(Direction::In, "/a", &[], "10.0.0.5:9001", &[]);
    traffic.note(
        Direction::In,
        "/a",
        &[],
        "10.0.0.7:9000",
        &[BLOCKED.to_owned()],
    );
    traffic.note_bad("10.0.0.5:9000");
    traffic.note_bad("10.0.0.9:1");
    let seen = traffic.senders();
    let of = |address: &str| {
        seen.iter()
            .find(|s| s.address == address)
            .map(|s| (s.good, s.bad, s.blocked))
    };
    assert_eq!(
        of("10.0.0.5"),
        Some((2, 1, 0)),
        "the port is not part of the sender"
    );
    assert_eq!(of("10.0.0.7"), Some((0, 0, 1)));
    assert_eq!(of("10.0.0.9"), Some((0, 1, 0)));
    assert_eq!(seen.len(), 3);
}

#[test]
fn out_messages_and_unknown_peers_are_not_senders() {
    let traffic = OscTraffic::new();
    traffic.note(Direction::Out, "/a", &[], "10.0.0.5:9000", &[]);
    traffic.note(Direction::In, "/a", &[], "", &[]);
    assert!(traffic.senders().is_empty());
}

#[test]
fn the_newest_sender_is_first_and_clearing_the_monitor_keeps_the_counts() {
    let traffic = OscTraffic::new();
    traffic.note(Direction::In, "/a", &[], "10.0.0.1:1", &[]);
    traffic.note(Direction::In, "/a", &[], "10.0.0.2:1", &[]);
    traffic.note(Direction::In, "/a", &[], "10.0.0.1:1", &[]);
    let seen = traffic.senders();
    assert_eq!(seen[0].address, "10.0.0.1");
    assert!(seen[0].last >= seen[1].last);
    traffic.clear();
    assert!(traffic.recent().is_empty());
    assert_eq!(traffic.senders().len(), 2);
}

#[test]
fn only_the_last_64_senders_are_kept() {
    let traffic = OscTraffic::new();
    for n in 0..(SENDERS_KEPT + 10) {
        traffic.note(Direction::In, "/a", &[], &format!("10.1.0.{n}:1"), &[]);
    }
    assert_eq!(traffic.senders().len(), SENDERS_KEPT);
}
