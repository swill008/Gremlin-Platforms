// SPDX-License-Identifier: GPL-3.0-only

//! The tray calls through the control API over a fake tray. Every test fails on the old code: the
//! calls did not exist (`unknown_call`), and these tests do not compile there (no `tray_calls`
//! module, no `TrayControl`).

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use super::*;

/// A tray whose request moves the window at once (`settles`) or never.
struct Fake {
    shown: bool,
    trayed: AtomicBool,
    settles: bool,
    requests: AtomicU32,
}

impl Fake {
    fn new(shown: bool, settles: bool) -> Arc<Self> {
        Arc::new(Self {
            shown,
            trayed: AtomicBool::new(false),
            settles,
            requests: AtomicU32::new(0),
        })
    }
}

impl TrayControl for Fake {
    fn shown(&self) -> Result<bool, TrayBusy> {
        Ok(self.shown)
    }
    fn trayed(&self) -> Result<bool, TrayBusy> {
        Ok(self.trayed.load(Ordering::SeqCst))
    }
    fn tooltip(&self) -> Result<String, TrayBusy> {
        Ok((if self.shown { "Gremlin-Platforms" } else { "" }).to_owned())
    }
    fn request(&self, in_tray: bool) -> bool {
        self.requests.fetch_add(1, Ordering::SeqCst);
        if self.settles {
            self.trayed.store(in_tray, Ordering::SeqCst);
        }
        true
    }
}

fn make(test_mode: bool, control: &Arc<Fake>) -> Arc<ControlApi> {
    let api = ControlApi::new(Arc::new(SystemClock), || true, "test");
    register_with(
        &api,
        test_mode,
        Arc::clone(control) as Arc<dyn TrayControl>,
        Duration::from_millis(100),
    );
    api
}

#[test]
fn set_in_with_confirm_then_state_answers_trayed_outside_test_mode() {
    let tray = Fake::new(true, true);
    let api = make(false, &tray);
    let reply = api.dispatch("tray.set", Some(&json!({"state": "in", "confirm": true})));
    assert_eq!(reply["ok"], true, "{reply}");
    assert_eq!(reply["result"], json!({"trayed": true}));
    let reply = api.dispatch("tray.state", None);
    assert_eq!(
        reply["result"],
        json!({"shown": true, "trayed": true, "tooltip": "Gremlin-Platforms"})
    );
    let reply = api.dispatch("tray.set", Some(&json!({"state": "out", "confirm": true})));
    assert_eq!(reply["result"], json!({"trayed": false}));
    assert_eq!(tray.requests.load(Ordering::SeqCst), 2);
}

#[test]
fn set_outside_test_mode_without_confirm_is_refused_and_asks_nothing() {
    let tray = Fake::new(true, true);
    let api = make(false, &tray);
    let reply = api.dispatch("tray.set", Some(&json!({"state": "in"})));
    assert_eq!(reply["code"], "refused");
    assert!(reply["error"].as_str().unwrap().contains("confirm: true"));
    assert_eq!(tray.requests.load(Ordering::SeqCst), 0);
    assert!(!tray.trayed().unwrap());
    // In test mode no confirm is needed.
    let api = make(true, &tray);
    let reply = api.dispatch("tray.set", Some(&json!({"state": "in"})));
    assert_eq!(reply["ok"], true, "{reply}");
}

#[test]
fn set_in_with_no_tray_icon_is_refused_with_the_reason() {
    let tray = Fake::new(false, true);
    let api = make(true, &tray);
    let reply = api.dispatch("tray.set", Some(&json!({"state": "in"})));
    assert_eq!(reply["code"], "refused");
    assert_eq!(reply["error"], NO_ICON_REFUSAL);
    assert_eq!(tray.requests.load(Ordering::SeqCst), 0);
    let reply = api.dispatch("tray.state", None);
    assert_eq!(
        reply["result"],
        json!({"shown": false, "trayed": false, "tooltip": ""})
    );
}

#[test]
fn set_to_the_state_it_is_in_asks_nothing() {
    let tray = Fake::new(true, true);
    let api = make(true, &tray);
    let reply = api.dispatch("tray.set", Some(&json!({"state": "out"})));
    assert_eq!(reply["result"], json!({"trayed": false}));
    assert_eq!(tray.requests.load(Ordering::SeqCst), 0);
}

#[test]
fn a_window_that_does_not_settle_is_a_failure_not_a_false_answer() {
    let tray = Fake::new(true, false);
    let api = make(true, &tray);
    let reply = api.dispatch("tray.set", Some(&json!({"state": "in"})));
    assert_eq!(reply["ok"], false, "{reply}");
    assert_eq!(reply["code"], "failed");
    assert!(reply["error"]
        .as_str()
        .unwrap()
        .contains("did not go to the tray"));
}

#[test]
fn state_is_a_read_and_a_bad_state_is_bad_args() {
    let tray = Fake::new(true, true);
    let api = make(true, &tray);
    assert!(api.is_read("tray.state"));
    assert!(!api.is_read("tray.set"));
    let reply = api.dispatch("tray.set", Some(&json!({"state": "sideways"})));
    assert_eq!(reply["code"], "bad_args");
}

/// A tray whose lock a stuck call holds: every read says busy.
struct Stuck;

impl TrayControl for Stuck {
    fn shown(&self) -> Result<bool, TrayBusy> {
        Err(TrayBusy)
    }
    fn trayed(&self) -> Result<bool, TrayBusy> {
        Err(TrayBusy)
    }
    fn tooltip(&self) -> Result<String, TrayBusy> {
        Err(TrayBusy)
    }
    fn request(&self, _in_tray: bool) -> bool {
        true
    }
}

// XTHREAD-2: a busy tray answers `busy` from both calls, never a hang. Fails on the old
// code: the trait had no busy answer (these do not compile there).
#[test]
fn a_busy_tray_answers_busy_from_state_and_set() {
    let api = ControlApi::new(Arc::new(SystemClock), || true, "test");
    register_with(&api, true, Arc::new(Stuck), Duration::from_millis(100));
    for reply in [
        api.dispatch("tray.state", None),
        api.dispatch("tray.set", Some(&json!({"state": "in"}))),
        api.dispatch("tray.set", Some(&json!({"state": "out"}))),
    ] {
        assert_eq!(reply["code"], "busy", "{reply}");
        assert_eq!(reply["error"], "The tray is busy; try again.");
    }
}

/// A tray that reads fine until the request, then answers busy to every read.
struct BusyAfterRequest {
    asked: AtomicBool,
}

impl TrayControl for BusyAfterRequest {
    fn shown(&self) -> Result<bool, TrayBusy> {
        Ok(true)
    }
    fn trayed(&self) -> Result<bool, TrayBusy> {
        if self.asked.load(Ordering::SeqCst) {
            Err(TrayBusy)
        } else {
            Ok(false)
        }
    }
    fn tooltip(&self) -> Result<String, TrayBusy> {
        Ok(String::new())
    }
    fn request(&self, _in_tray: bool) -> bool {
        self.asked.store(true, Ordering::SeqCst);
        true
    }
}

// XTHREAD-3 (CHECK-XTHREAD-2 nit): a busy read after the request is "not settled yet", so the
// poll runs to its limit and answers the limit's failure, not an early busy while the request
// is still on its way. Fails on 81f5de73e: the first busy read ended the call at once.
#[test]
fn a_busy_read_after_the_request_waits_for_the_settle_limit() {
    let api = ControlApi::new(Arc::new(SystemClock), || true, "test");
    let tray = Arc::new(BusyAfterRequest {
        asked: AtomicBool::new(false),
    });
    register_with(&api, true, tray, Duration::from_millis(100));
    let reply = api.dispatch("tray.set", Some(&json!({"state": "in"})));
    assert_eq!(reply["code"], "failed", "{reply}");
}
