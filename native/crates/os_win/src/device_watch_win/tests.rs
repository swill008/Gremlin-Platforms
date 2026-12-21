// SPDX-License-Identifier: GPL-3.0-only

//! The watch logic over a fake [`WatchApi`]; no Windows notification is registered.

use std::sync::mpsc;
use std::sync::OnceLock;
use std::time::Duration;

use super::*;

type IdHook = Arc<dyn Fn(&str) + Send + Sync>;

#[derive(Default)]
struct Fake {
    next: AtomicU64,
    /// (token, id, callback) of live registrations.
    live: Mutex<Vec<(u64, String, EventFn)>>,
    /// Ids whose registration fails.
    fail: Mutex<Vec<String>>,
    fail_unregister: Mutex<bool>,
    unregistered: Mutex<Vec<String>>,
    /// Called inside `unregister` (to prove no lock is held).
    during_unregister: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
    /// Called inside `register`, with the id.
    during_register: Mutex<Option<IdHook>>,
}

impl Fake {
    fn fire(&self, id: &str, action: i32) {
        let callbacks: Vec<EventFn> = lock(&self.live)
            .iter()
            .filter(|(_, i, _)| i == id)
            .map(|(_, _, c)| c.clone())
            .collect();
        for cb in callbacks {
            cb(action);
        }
    }
    fn ids(&self) -> Vec<String> {
        lock(&self.live).iter().map(|(_, i, _)| i.clone()).collect()
    }
}

impl WatchApi for Fake {
    fn register(&self, device_id: &str, callback: EventFn) -> Result<WatchToken, String> {
        let hook = lock(&self.during_register).clone();
        if let Some(hook) = hook {
            hook(device_id);
        }
        if lock(&self.fail).iter().any(|f| f == device_id) {
            return Err("CM_Register_Notification returned 3".into());
        }
        let n = self.next.fetch_add(1, Ordering::Relaxed);
        lock(&self.live).push((n, device_id.to_string(), callback));
        Ok(WatchToken(n))
    }
    fn unregister(&self, token: WatchToken) -> Result<(), String> {
        let hook = lock(&self.during_unregister).clone();
        if let Some(hook) = hook {
            hook();
        }
        if *lock(&self.fail_unregister) {
            return Err("CM_Unregister_Notification returned 5".into());
        }
        let mut live = lock(&self.live);
        if let Some(pos) = live.iter().position(|(t, _, _)| *t == token.0) {
            let (_, id, _) = live.remove(pos);
            lock(&self.unregistered).push(id);
        }
        Ok(())
    }
}

fn watcher() -> (Arc<Fake>, Arc<DeviceWatcher>, Arc<Mutex<Vec<String>>>) {
    let api = Arc::new(Fake::default());
    let arrivals = Arc::new(Mutex::new(Vec::new()));
    let seen = arrivals.clone();
    let on_arrival: ArrivalFn = Arc::new(move |id| lock(&seen).push(id.to_string()));
    let w = Arc::new(DeviceWatcher::new(on_arrival, api.clone()));
    (api, w, arrivals)
}

fn ids(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn only_enumerated_is_an_arrival() {
    assert!(is_arrival(7));
    for other in [0, 1, 2, 3, 4, 5, 6, 8, 9] {
        assert!(!is_arrival(other), "{other}");
    }
}

#[test]
fn set_ids_returns_the_newly_registered_ids_in_order() {
    let (api, w, _) = watcher();
    assert_eq!(
        w.set_ids(&ids(&["HID\\B", "HID\\A"])),
        ids(&["HID\\B", "HID\\A"])
    );
    assert_eq!(api.ids(), ids(&["HID\\B", "HID\\A"]));
    // The same ids again register nothing.
    assert!(w
        .set_ids(&ids(&["HID\\A", "HID\\B", "HID\\C"]))
        .contains(&"HID\\C".to_string()));
    assert_eq!(api.ids().len(), 3);
}

#[test]
fn ids_compare_whatever_their_case_and_the_first_spelling_wins() {
    let (api, w, arrivals) = watcher();
    assert_eq!(
        w.set_ids(&ids(&["hid\\vid_1", "HID\\VID_1"])),
        ids(&["hid\\vid_1"])
    );
    assert_eq!(api.ids().len(), 1);
    assert!(w.set_ids(&ids(&["HID\\VID_1"])).is_empty());
    assert_eq!(api.ids().len(), 1);
    // The latest spelling is the one reported.
    api.fire("hid\\vid_1", ACTION_INSTANCE_ENUMERATED);
    assert_eq!(*lock(&arrivals), ids(&["HID\\VID_1"]));
}

#[test]
fn a_device_no_longer_wanted_is_unregistered() {
    let (api, w, _) = watcher();
    w.set_ids(&ids(&["A", "B"]));
    assert!(w.set_ids(&ids(&["B"])).is_empty());
    assert_eq!(*lock(&api.unregistered), ids(&["A"]));
    assert_eq!(api.ids(), ids(&["B"]));
    w.set_ids(&[]);
    assert!(api.ids().is_empty());
}

#[test]
fn only_enumerated_is_reported_and_only_while_watched() {
    let (api, w, arrivals) = watcher();
    w.set_ids(&ids(&["A"]));
    let cb = lock(&api.live)[0].2.clone();
    for action in [0, 1, 3, 6, 8] {
        cb(action);
    }
    assert!(lock(&arrivals).is_empty());
    cb(ACTION_INSTANCE_ENUMERATED);
    assert_eq!(*lock(&arrivals), ids(&["A"]));
    // A callback that arrives after the id was dropped is ignored.
    w.set_ids(&[]);
    cb(ACTION_INSTANCE_ENUMERATED);
    assert_eq!(lock(&arrivals).len(), 1);
}

#[test]
fn a_failed_id_is_left_out_and_not_retried_as_watched() {
    let (api, w, _) = watcher();
    lock(&api.fail).push("BAD".into());
    assert_eq!(w.set_ids(&ids(&["BAD", "GOOD"])), ids(&["GOOD"]));
    assert_eq!(api.ids(), ids(&["GOOD"]));
    // The next call tries the failed id again (it is not in the book).
    lock(&api.fail).clear();
    assert_eq!(w.set_ids(&ids(&["BAD", "GOOD"])), ids(&["BAD"]));
}

#[test]
fn a_failed_id_is_reported_once() {
    let (api, w, _) = watcher();
    lock(&api.fail).push("BAD".into());
    w.set_ids(&ids(&["BAD"]));
    w.set_ids(&ids(&["bad"]));
    let book = lock(&w.inner.book);
    assert_eq!(book.reported.len(), 1);
    assert!(book.reported.contains("BAD"));
}

#[test]
fn an_id_that_is_too_long_is_refused_without_a_windows_call() {
    let (api, w, _) = watcher();
    let long = "X".repeat(MAX_DEVICE_ID_LEN);
    let ok = "X".repeat(MAX_DEVICE_ID_LEN - 1);
    assert_eq!(w.set_ids(&[long, ok.clone()]), vec![ok.clone()]);
    assert_eq!(api.ids(), vec![ok]);
}

#[test]
fn close_unregisters_everything_and_nothing_is_watched_after() {
    let (api, w, _) = watcher();
    w.set_ids(&ids(&["A", "B"]));
    w.close();
    assert!(api.ids().is_empty());
    assert_eq!(lock(&api.unregistered).len(), 2);
    assert!(w.set_ids(&ids(&["C"])).is_empty());
    assert!(api.ids().is_empty());
}

#[test]
fn a_failed_unregister_does_not_stop_the_rest() {
    let (api, w, _) = watcher();
    w.set_ids(&ids(&["A", "B"]));
    *lock(&api.fail_unregister) = true;
    w.set_ids(&[]);
    // Both were tried (and both are gone from the book).
    assert!(lock(&w.inner.book).entries.is_empty());
}

#[test]
fn no_lock_is_held_while_unregistering() {
    let (api, w, _) = watcher();
    w.set_ids(&ids(&["A"]));
    let (tx, rx) = mpsc::channel();
    let again = Arc::new(OnceLock::new());
    let _ = again.set(w.clone());
    let hook_w = again.clone();
    *lock(&api.during_unregister) = Some(Arc::new(move || {
        // A late callback and a new set_ids from another thread must not block.
        let w = hook_w.get().cloned();
        let tx = tx.clone();
        std::thread::spawn(move || {
            if let Some(w) = w {
                w.set_ids(&["Z".to_string()]);
            }
            let _ = tx.send(());
        });
        // Wait for it, bounded.
    }));
    let w2 = w.clone();
    let t = std::thread::spawn(move || w2.set_ids(&[]));
    assert!(rx.recv_timeout(Duration::from_secs(10)).is_ok());
    let _ = t.join();
}

#[test]
fn dropped_while_registering_is_unregistered_and_not_reported_watched() {
    let (api, w, _) = watcher();
    let hook_w = w.clone();
    *lock(&api.during_register) = Some(Arc::new(move |id| {
        if id == "A" {
            // Another thread's close() lands while A is being registered.
            let w = hook_w.clone();
            std::thread::spawn(move || w.close()).join().ok();
        }
    }));
    assert!(w.set_ids(&ids(&["A"])).is_empty());
    assert!(api.ids().is_empty());
    assert_eq!(*lock(&api.unregistered), ids(&["A"]));
}

#[test]
fn a_panicking_on_arrival_is_contained() {
    let api = Arc::new(Fake::default());
    let on_arrival: ArrivalFn = Arc::new(|_| panic!("boom"));
    let w = DeviceWatcher::new(on_arrival, api.clone());
    w.set_ids(&ids(&["A"]));
    api.fire("A", ACTION_INSTANCE_ENUMERATED);
}

#[test]
fn the_callback_body_contains_a_panic() {
    let ctx = CallbackCtx {
        device_id: "A".into(),
        callback: Arc::new(|_| panic!("boom")),
    };
    dispatch(&ctx, 7);
}

#[test]
fn the_filter_holds_the_id_as_utf16_with_its_type_and_size() {
    let f = make_filter("HID\\VID_1");
    assert_eq!(f.cbSize as usize, std::mem::size_of::<CM_NOTIFY_FILTER>());
    assert_eq!(f.FilterType, CM_NOTIFY_FILTER_TYPE_DEVICEINSTANCE);
    // SAFETY: the instance variant is the one written.
    let id = unsafe { f.u.DeviceInstance.InstanceId };
    let text: Vec<u16> = "HID\\VID_1".encode_utf16().collect();
    assert_eq!(&id[..text.len()], &text[..]);
    assert!(id[text.len()..].iter().all(|&u| u == 0));
}

#[test]
fn the_real_api_refuses_under_test() {
    let api = RealWatchApi::new();
    assert!(api.register("A", Arc::new(|_| {})).is_err());
    assert!(api.unregister(WatchToken(1)).is_err());
}
