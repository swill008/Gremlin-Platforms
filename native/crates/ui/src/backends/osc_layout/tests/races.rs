// SPDX-License-Identifier: GPL-3.0-only

//! Races: OSC's traffic and live state arriving on the network thread while the page edits its
//! rows, and OSC's file read again while the page edits. The owners serialize each call, so a
//! read is whole; the page converges when its notice comes.

use std::sync::atomic::AtomicBool;
use std::time::Duration;

use super::*;
use crate::binding_pages::control_layout::ControlLayout;
use crate::binding_pages::osc_layout::OscPage;

/// Waits for `done`: a bounded number of turns (no clock in a test's own spin).
fn wait_for(done: impl Fn() -> bool) -> bool {
    for _ in 0..20_000_000 {
        if done() {
            return true;
        }
        std::thread::yield_now();
    }
    false
}

fn unique(rows: &[Value]) -> bool {
    let mut uids: Vec<&str> = rows.iter().filter_map(|r| r["uid"].as_str()).collect();
    let count = uids.len();
    uids.sort_unstable();
    uids.dedup();
    uids.len() == count
}

/// The traffic and the live values come in on the network thread; the page reads the seen
/// addresses, the live state and takes the press marks while it renames, moves and edits.
#[test]
fn race_traffic_on_the_network_thread_against_the_page_s_edits() {
    let rig = Rig::walking();
    let (ports, runtime, device) = (
        Arc::clone(&rig.ports),
        Arc::clone(&rig.runtime),
        Arc::clone(&rig.device),
    );
    let stop = Arc::new(AtomicBool::new(false));
    let sent = Arc::new(AtomicU64::new(0));
    let net = {
        let (stop, sent) = (Arc::clone(&stop), Arc::clone(&sent));
        gremlin_core::threads::start(
            "osc-page-race-network",
            move || {
                let mut n: u64 = 0;
                while !stop.load(Ordering::SeqCst) {
                    n += 1;
                    {
                        let mut traffic = lock(&ports.traffic);
                        traffic.push(("in".to_owned(), format!("/btn/{}", n % 17)));
                        traffic.push(("out".to_owned(), "/out".to_owned()));
                        if traffic.len() > 100 {
                            traffic.drain(..50);
                        }
                    }
                    lock(&runtime.live).insert(
                        "u1".to_owned(),
                        LiveState {
                            value: Some(n.to_string()),
                            axis: None,
                            pressed: Some(n.is_multiple_of(2)),
                            last_seen: n as f64,
                            synthetic: false,
                        },
                    );
                    if n.is_multiple_of(3) {
                        lock(&runtime.pressed).push("u1".to_owned());
                    }
                    // Every message also changes a row's own settings, as a learned address.
                    let _ = device.by_uid("u2");
                    sent.fetch_add(1, Ordering::SeqCst);
                    std::thread::yield_now();
                }
            },
            None,
        )
        .expect("a thread")
    };
    let mut m = ControlLayout::new(OscPage::new(rig.backend));
    m.rebuild();
    let key = m.key_at(0);
    for round in 0..120 {
        m.on_live("u1");
        m.on_live("u2");
        let seen = m.page.b.seen_addresses();
        let mut folded: Vec<String> = seen.iter().map(|a| a.to_lowercase()).collect();
        let count = folded.len();
        folded.sort_unstable();
        folded.dedup();
        assert_eq!(folded.len(), count, "round {round}: each address once");
        let _ = m.page.b.seen_matching("/btn/*", None);
        let _ = m.page.b.live("u1");
        let _ = m.set_user_name(&key, &format!("Name {round}"));
        let _ = m
            .page
            .b
            .update_settings("u2", &json!({"delay_ms": round % 50}));
        if round % 10 == 9 {
            let _ = m.undo();
        }
        m.page.b.emit_modified();
        m.on_osc_modified();
    }
    assert!(
        wait_for(|| sent.load(Ordering::SeqCst) >= 50),
        "the network thread sent"
    );
    stop.store(true, Ordering::SeqCst);
    assert!(
        net.wait(Duration::from_secs(20)),
        "the network thread stopped"
    );
    assert!(unique(
        &m.page.b.device().to_dict()["inputs"]
            .as_array()
            .unwrap()
            .clone()
    ));
}

/// OSC's file is read again (the rows replaced, the layout and names read) from another thread
/// while the page edits its rows: no torn read, no stuck lock, and the page shows what the
/// owner holds once its notice has come.
#[test]
fn race_a_file_read_again_during_the_page_s_edits() {
    let rig = Rig::walking();
    let device = Arc::clone(&rig.device);
    let docs: Vec<Doc> = [3, 6]
        .into_iter()
        .map(|n| {
            let inputs: Vec<Value> = (1..=n)
                .map(|i| json!({"uid": format!("f{i}"), "type": "button", "label": format!("/f{i}")}))
                .chain([json!({"uid": "bad", "label": "bad address"})])
                .collect();
            json!({
                "inputs": inputs,
                "layout": {"groups": ["G"], "order": ["osc:f1"], "group_of": {"osc:f1": "G"}},
                "claim": {"friendly": {"osc:f1": "One"}},
            })
            .as_object()
            .unwrap()
            .clone()
        })
        .collect();
    let store = Arc::clone(&rig.store);
    let stop = Arc::new(AtomicBool::new(false));
    let reads = Arc::new(AtomicU64::new(0));
    let reader = {
        let (stop, reads, device) = (Arc::clone(&stop), Arc::clone(&reads), Arc::clone(&device));
        gremlin_core::threads::start(
            "osc-page-race-reload",
            move || {
                let mut n = 0usize;
                while !stop.load(Ordering::SeqCst) {
                    *lock(&store.doc) = Some(docs[n % docs.len()].clone());
                    device.file_replaced(Path::new("osc-page-test/OSC/module.json"));
                    n += 1;
                    reads.fetch_add(1, Ordering::SeqCst);
                    std::thread::yield_now();
                }
            },
            None,
        )
        .expect("a thread")
    };
    let mut m = ControlLayout::new(OscPage::new(rig.backend));
    m.rebuild();
    for round in 0..80 {
        // Whole reads: unique uids, a layout whose groups exist.
        let rows = m.page.b.rows_dict();
        assert!(
            unique(rows.as_array().unwrap()),
            "round {round}: a torn read"
        );
        let (layout, _names) = m.page.b.layout();
        for (_, group) in &layout.group_of {
            assert!(layout.groups.contains(group), "round {round}: {layout:?}");
        }
        // Edits that may find their row gone: they say so, they do not panic.
        let _ = m.page.b.update_settings("f1", &json!({"delay_ms": 10}));
        m.page.b.delete_row("f2");
        let (layout, names) = m.page.b.layout();
        m.page.b.set_layout(&layout, &names);
        let _ = m.add_group(&format!("G{}", round % 3));
        m.on_file_read();
        let _ = m.set_user_name(&m.key_at(0), "Mine");
        if round % 7 == 6 {
            let _ = m.undo();
        }
        m.on_osc_modified();
    }
    assert!(
        wait_for(|| reads.load(Ordering::SeqCst) >= 10),
        "the reading thread read"
    );
    stop.store(true, Ordering::SeqCst);
    assert!(
        reader.wait(Duration::from_secs(20)),
        "the reading thread stopped"
    );
    // The page shows what the owner holds, once its notice has come.
    m.on_file_read();
    let mut shown: Vec<String> = m
        .rows()
        .iter()
        .filter(|r| r.row_kind == "parent")
        .filter_map(|r| r.get("uid").and_then(|v| v.as_str().map(str::to_owned)))
        .collect();
    let mut held: Vec<String> = m
        .page
        .b
        .device()
        .rows()
        .iter()
        .filter_map(|r| r.uid_text().map(str::to_owned))
        .collect();
    shown.sort_unstable();
    held.sort_unstable();
    assert_eq!(shown, held);
}
