// SPDX-License-Identifier: GPL-3.0-only

//! The audit fixes (2026-12-20): enable and disable, stuck copies, remove, quit, cancel.

use super::*;

/// H1: Enable after Disable waits for the old copy to stop before the new one loads, so two
/// copies never run at once. Fails on the old code: the new copy loaded at once, while the
/// old one was still inside `sleep` (not shut down yet at the second load).
#[test]
fn re_enabling_waits_for_the_old_copy_to_stop() {
    let rig = rig_with("reenable", |user| {
        put_plugin(user, "again", 2000);
    });
    assert!(rig.host.turn_on("again").is_ok());
    call_unread(&rig.host, "again", 1, "sleep");
    wait_calls(&rig.loader.calls, "the sleep", |c| {
        c.iter().any(|(m, _)| m == "sleep")
    });
    rig.host.turn_off("again");
    set_later(&rig.loader.release, Duration::from_millis(200));
    assert_eq!(rig.host.turn_on("again").map(|_| ()), Ok(()));
    // The new copy loads on its own thread, after turn_on has answered.
    wait_until("the second load", || {
        lock(&rig.loader.shut_at_load).len() == 2
    });
    assert_eq!(*lock(&rig.loader.shut_at_load), vec![false, true]);
}

/// H1: while the old copy is stuck inside the plugin, Enable is refused (nothing loads, the
/// state stays); once it has ended, Enable works. Not answering is told to the hub. Fails on
/// the old code: Enable started a second copy beside the stuck one.
#[test]
fn enable_is_refused_while_the_old_copy_is_stuck() {
    // The limit also covers the plugin's load and start, which a loaded machine can stall for
    // 150 ms: a limit that short made the sleep answer "not_answering" instead of "timeout".
    let rig = rig_with("stuck", |user| {
        put_plugin(user, "stuck", 1000);
    });
    assert!(rig.host.turn_on("stuck").is_ok());
    let slept = call(&rig.host, "stuck", 1, "sleep");
    assert_eq!(slept["error"]["code"], "timeout");
    assert!(topics(&rig.world).contains(&"pluginNotAnswering".to_owned()));
    let refused = rig.host.turn_on("stuck").unwrap_err();
    assert_eq!(
        refused,
        "Plugin stuck is still busy from before. Restart Gremlin to enable it again."
    );
    assert_eq!(rig.loader.loads.load(Ordering::SeqCst), 1);
    assert_eq!(state_of(&rig.host, "stuck"), "notAnswering");
    rig.loader.release.set();
    wait_until("the old copy ended", || {
        rig.host.stopping_worker("stuck").is_none()
    });
    assert!(rig.host.turn_on("stuck").is_ok());
    // The new copy loads on its own thread, after turn_on has answered.
    wait_until("the second load", || {
        rig.loader.loads.load(Ordering::SeqCst) == 2
    });
}

/// M5: a plugin's window can't send the program's own methods. Fails on the old code: `start`
/// went through (only its characters were checked) and the plugin started a second time.
#[test]
fn a_window_cannot_send_the_programs_own_methods() {
    let rig = rig_with("own-methods", |user| {
        put_plugin(user, "own", 2000);
    });
    assert!(rig.host.turn_on("own").is_ok());
    for (request, method) in (10_u64..).zip(["start", "stop", "tick", "files_changed", "event"]) {
        let reply = call(&rig.host, "own", request, method);
        assert_eq!(reply["error"]["code"], "refused", "{method}: {reply}");
    }
    flush(&rig, "own", "after");
    assert_eq!(methods(&rig.loader.calls, "start").len(), 1);
    assert!(methods(&rig.loader.calls, "stop").is_empty());
}

/// M9: Remove waits for the plugin's thread to end before it moves the folder. Fails on the
/// old code: the folder was moved right after the stop was queued, while the plugin was still
/// inside `sleep` (not shut down).
#[test]
fn remove_waits_for_the_plugin_to_stop() {
    let rig = rig_with("remove-wait", |user| {
        put_plugin(user, "busy", 2000);
    });
    assert!(rig.host.turn_on("busy").is_ok());
    call_unread(&rig.host, "busy", 1, "sleep");
    wait_calls(&rig.loader.calls, "the sleep", |c| {
        c.iter().any(|(m, _)| m == "sleep")
    });
    *lock(&rig.world.shut) = Some(Arc::clone(&rig.loader.shut));
    set_later(&rig.loader.release, Duration::from_millis(200));
    assert!(rig.host.remove("busy").is_ok());
    assert_eq!(*lock(&rig.world.shut_at_bin), vec![true]);
}

/// M9: a folder Windows still holds is removed at the next start: the plugin leaves the list
/// now and its folder goes to the Recycle Bin when the host starts again. Fails on the old
/// code: Remove failed with the Recycle Bin's error and the plugin stayed.
#[test]
fn a_held_folder_goes_at_the_next_start() {
    let rig = rig_with("remove-held", |user| {
        put_plugin(user, "held", 2000);
    });
    rig.world.bin_refuses.store(true, Ordering::SeqCst);
    let text = rig
        .host
        .remove("held")
        .expect("Remove is put off, not refused");
    assert!(text.contains("when Gremlin next starts"), "{text}");
    assert!(rig.host.rows().iter().all(|r| r.id != "held"));
    assert!(user(&rig.dir).join("held.remove").is_file());

    rig.world.bin_refuses.store(false, Ordering::SeqCst);
    let next = PluginHost::new(HostSetup {
        shipped: rig.dir.0.join("shipped"),
        user: user(&rig.dir),
        test_mode: true,
        program_version: "2.0.2".to_owned(),
        loader: Arc::clone(&rig.loader) as Arc<dyn Loader>,
        clock: Arc::new(SystemClock),
        world: Arc::clone(&rig.world) as Arc<dyn HostWorld>,
    });
    next.start();
    assert_eq!(
        *lock(&rig.world.recycled),
        vec![user(&rig.dir).join("held")]
    );
    assert!(!user(&rig.dir).join("held.remove").exists());
    assert!(next.rows().iter().all(|r| r.id != "held"));
}

/// S62: turning on and off and a plugin's new notices are told to the notice hub with the
/// plugin's id and name (and the text). Fails on the old code: the host told the hub nothing
/// (`HostWorld` had no `event`).
#[test]
fn plugin_events_reach_the_notice_hub() {
    let rig = rig_with("hub-events", |user| {
        put_plugin(user, "told", 2000);
    });
    assert!(rig.host.turn_on("told").is_ok());
    assert_eq!(call(&rig.host, "told", 1, "noticed")["ok"], true);
    wait_until("the notices", || {
        topics(&rig.world)
            .iter()
            .filter(|t| *t == "pluginNotice")
            .count()
            == 2
    });
    rig.host.turn_off("told");
    assert_eq!(
        topics(&rig.world),
        vec![
            "pluginEnabled",
            "pluginNotice",
            "pluginNotice",
            "pluginDisabled"
        ]
    );
    let events = lock(&rig.world.events).clone();
    assert_eq!(events[0].1, json!({"id": "told", "name": "Plugin told"}));
    assert_eq!(
        events[1].1,
        json!({"id": "told", "name": "Plugin told", "text": "Elite saved a file"})
    );
}

/// M8: a plugin's file Apply runs off the caller's (window) thread and answers when done.
/// Fails on the old code: there was no `apply_files_later`; Apply ran on the window thread.
#[test]
fn file_apply_answers_from_another_thread() {
    let rig = rig_with("files-later", |user| {
        put_plugin(user, "writer", 2000);
    });
    let (tx, rx) = mpsc::channel();
    super::super::files::apply_files_later(
        &rig.host,
        "writer",
        "not json",
        Box::new(move |reply| {
            let _ = tx.send((std::thread::current().id(), reply));
        }),
    );
    let (thread, reply) = rx.recv_timeout(WAIT).expect("an answer");
    assert_ne!(thread, std::thread::current().id());
    assert!(reply.contains("\"ok\":false"), "{reply}");
}

/// M6: at a normal quit the calls still queued are dropped (answered, never sent), the quit
/// note is written and the plugin gets `stop` after the call it is in. Fails on the old code:
/// there was no `quit` (the thread list's stop ran every queued call first and wrote no note,
/// so a call cut short by the quit counted as a crash at the next start).
#[test]
fn a_quit_drops_queued_calls_and_notes_a_clean_quit() {
    let lone = lone("quit", 2000, None);
    lone.worker
        .call(Request::new(1, "sleep", json!({})), Box::new(|_| {}));
    wait_calls(&lone.loader.calls, "the sleep", |c| {
        c.iter().any(|(m, _)| m == "sleep")
    });
    let (tx, rx) = mpsc::channel::<String>();
    lone.worker.call(
        Request::new(2, "echo", json!({})),
        Box::new(move |reply| {
            let _ = tx.send(reply);
        }),
    );
    lone.worker.quit();
    let reply: Value = serde_json::from_str(&rx.recv_timeout(WAIT).unwrap()).unwrap();
    assert_eq!(reply["error"]["code"], "not_answering", "{reply}");
    assert!(lone._dir.0.join("lone.quit").is_file());
    lone.loader.release.set();
    wait_until("the thread ended", || lone.worker.ended());
    assert!(methods(&lone.loader.calls, "echo").is_empty());
    assert_eq!(methods(&lone.loader.calls, "stop").len(), 1);
}

/// `plugins.call` gave up: a queued call is taken out unsent; one that started runs on.
/// Fails on the old code: there was no `cancel`, so the call ran after the caller had gone.
#[test]
fn a_queued_call_can_be_cancelled_before_it_starts() {
    let lone = lone("cancel", 2000, None);
    lone.worker
        .call(Request::new(1, "sleep", json!({})), Box::new(|_| {}));
    wait_calls(&lone.loader.calls, "the sleep", |c| {
        c.iter().any(|(m, _)| m == "sleep")
    });
    let (tx, rx) = mpsc::channel::<String>();
    lone.worker.call(
        Request::new(2, "echo", json!({})),
        Box::new(move |reply| {
            let _ = tx.send(reply);
        }),
    );
    assert!(lone.worker.cancel(2));
    assert!(!lone.worker.cancel(1), "a started call runs on");
    let reply: Value = serde_json::from_str(&rx.recv_timeout(WAIT).unwrap()).unwrap();
    assert_eq!(reply["error"]["code"], "cancelled");
    lone.loader.release.set();
    assert!(lone.worker.push("marker", json!({})));
    wait_calls(&lone.loader.calls, "the marker", |c| {
        c.iter().any(|(m, _)| m == "marker")
    });
    assert!(methods(&lone.loader.calls, "echo").is_empty());
}
