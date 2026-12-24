// SPDX-License-Identifier: GPL-3.0-only

//! A stick plugged or unplugged while the Trace tab is open (01 S146 (3), found by the helper
//! box 2026-12-23): the program's device change reaches every live tab through `reload_all`
//! (what `trace_model::devices_changed` calls), and the tab lists the devices again.

use std::sync::{Arc, Mutex};

use super::super::*;
use super::Fake;

fn stick(uid: &str, name: &str, connected: bool) -> Device {
    Device {
        uid: uid.into(),
        name: name.into(),
        axes: vec![(1, "X Axis".into())],
        buttons: 2,
        hats: 0,
        connected,
        last_seen: None,
    }
}

type Tab = Arc<Mutex<TraceView>>;

/// What the program's device change does: every live tab lists the devices again.
fn device_change(live: &mut Vec<Tab>) {
    reload_all(live, |tab| {
        tab.lock().unwrap().reload_tree();
        true
    });
}

fn has(tab: &Tab, key: &str) -> bool {
    tab.lock().unwrap().tree().row(key).is_some()
}

/// Fails on the old code: `reload_all` and the device-change path did not exist, and the tab
/// kept the list it built when it opened (a refresh never rebuilds it).
#[test]
fn a_stick_plugged_in_while_the_tab_is_open_is_listed_with_its_out_of_step_row() {
    let fake = Arc::new(Fake::new());
    fake.state.lock().unwrap().devices = vec![stick("dev-a", "First Stick", true)];
    let tab: Tab = Arc::new(Mutex::new(TraceView::new(fake.clone())));
    let mut live = vec![tab.clone()];
    assert!(has(&tab, "device:dev-a"));
    assert!(!has(&tab, "device:dev-b"));
    // Plugged in: the tab's own refresh leaves the list alone.
    fake.state
        .lock()
        .unwrap()
        .devices
        .push(stick("dev-b", "Second Stick", true));
    tab.lock().unwrap().refresh();
    assert!(
        !has(&tab, "device:dev-b"),
        "a refresh does not rebuild the list"
    );
    device_change(&mut live);
    assert!(has(&tab, "device:dev-b"));
    assert!(has(&tab, "oos:dev-b"), "its Out-of-step row too");
    assert!(has(&tab, "device:dev-a"));
}

/// Fails on the old code like the plug case: the list stayed as it was built.
#[test]
fn a_stick_unplugged_while_the_tab_is_open_goes_from_the_list() {
    let fake = Arc::new(Fake::new());
    fake.state.lock().unwrap().devices = vec![
        stick("dev-a", "First Stick", true),
        stick("dev-b", "Second Stick", true),
    ];
    let tab: Tab = Arc::new(Mutex::new(TraceView::new(fake.clone())));
    let mut live = vec![tab.clone()];
    assert!(has(&tab, "device:dev-b") && has(&tab, "oos:dev-b"));
    fake.state.lock().unwrap().devices[1].connected = false;
    device_change(&mut live);
    assert!(!has(&tab, "device:dev-b"), "no trace settings: not listed");
    assert!(!has(&tab, "oos:dev-b"));
    assert!(has(&tab, "device:dev-a"));
}

#[test]
fn a_tab_that_is_gone_is_dropped_and_the_others_still_hear() {
    let fake = Arc::new(Fake::new());
    let tab: Tab = Arc::new(Mutex::new(TraceView::new(fake)));
    let mut handles = vec![0, 1, 2];
    let told = Mutex::new(Vec::new());
    reload_all(&mut handles, |h| {
        told.lock().unwrap().push(*h);
        *h != 1
    });
    assert_eq!(*told.lock().unwrap(), vec![0, 1, 2]);
    assert_eq!(handles, vec![0, 2]);
    drop(tab);
}
