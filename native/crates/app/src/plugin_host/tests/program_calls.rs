// SPDX-License-Identifier: GPL-3.0-only

//! The program's own calls to a plugin: tick, push, coalescing, the folder watch, program events.

use super::*;

/// Item 9: `tick {}` comes every interval while nothing else waits; no `tickSeconds`, no
/// tick. Fails on the old code: the worker only ran the window's calls (no `tick` setup).
#[test]
fn a_tick_comes_every_interval_and_never_without_one() {
    let ticking = lone("tick", 2000, Some(Duration::from_millis(40)));
    wait_calls(&ticking.loader.calls, "three ticks", |c| {
        c.iter().filter(|(m, _)| m == "tick").count() >= 3
    });
    assert_eq!(methods(&ticking.loader.calls, "tick")[0], json!({}));

    let quiet = lone("no-tick", 2000, None);
    SystemClock.sleep(Duration::from_millis(150));
    assert!(quiet.worker.push("marker", json!({})));
    wait_calls(&quiet.loader.calls, "the marker", |c| {
        c.iter().any(|(m, _)| m == "marker")
    });
    assert!(methods(&quiet.loader.calls, "tick").is_empty());
}

/// Items 9, 15, 16: a push reaches the plugin, is not counted as busy, and a reply's
/// notices go to the store with the plugin's id (empty texts dropped, a missing level is
/// info); a method the plugin doesn't take is no failure. Fails on the old code: there was
/// no `push` and replies' notices went nowhere.
#[test]
fn a_push_is_not_busy_and_replies_hand_their_notices_on() {
    let lone = lone("push", 2000, None);
    assert!(lone.worker.push("noticed", json!({})));
    assert!(!lone.worker.busy());
    wait_until("the notices", || lock(&lone.notices).len() >= 2);
    assert_eq!(
        *lock(&lone.notices),
        vec![
            (
                "lone".to_owned(),
                "warning".to_owned(),
                "Elite saved a file".to_owned()
            ),
            ("lone".to_owned(), "info".to_owned(), "No level".to_owned()),
        ]
    );
    assert!(lone.worker.push("nope", json!({})));
    assert!(lone.worker.push("marker", json!({})));
    wait_calls(&lone.loader.calls, "the marker", |c| {
        c.iter().any(|(m, _)| m == "marker")
    });
    assert!(lone.worker.answering());
}

/// 15 S55: with the Plugin activity row selected, a pushed program call and a window's call each
/// write a PLUGIN line naming the plugin by its shown name ("Lone Plugin", not the id "lone");
/// cleared, none. Fails on the old code: the line's control column was the id "lone" (and `Row` did not exist, so it does not compile there).
#[test]
fn a_ticked_plugin_row_writes_a_line_for_a_call_and_a_push_only() {
    use gremlin_core::trace::{self, Row};
    let seen = |method: &str| {
        trace::global()
            .lines()
            .iter()
            .filter(|l| {
                l.point == "PLUGIN" && l.control == "Lone Plugin" && l.detail.contains(method)
            })
            .count()
    };
    let tracer = trace::global();
    let lone = lone("plugin-row", 2000, None);

    tracer.set_row(Row::PluginActivity, false);
    assert!(lone.worker.push("row_off_push", json!({})));
    lone_call(&lone, 91, "row_off_call");
    wait_calls(&lone.loader.calls, "the cleared push", |c| {
        c.iter().any(|(m, _)| m == "row_off_push")
    });
    assert_eq!(seen("row_off"), 0);

    let was_enabled = tracer.enabled();
    tracer.set_enabled(true);
    tracer.set_row(Row::PluginActivity, true);
    assert!(lone.worker.push("row_on_push", json!({})));
    lone_call(&lone, 92, "row_on_call");
    wait_until("the push's line", || seen("row_on_push") == 1);
    wait_until("the call's line", || seen("call row_on_call") == 1);
    tracer.set_row(Row::PluginActivity, false);
    tracer.set_enabled(was_enabled);
}

/// Sends one window call to a worker by itself and waits for its answer.
fn lone_call(lone: &Lone, id: u64, method: &str) {
    let (tx, rx) = mpsc::channel::<String>();
    lone.worker.call(
        Request::new(id, method, json!({})),
        Box::new(move |reply| {
            let _ = tx.send(reply);
        }),
    );
    rx.recv_timeout(WAIT).expect("an answer within the bound");
}

/// Items 9, 15, 16: a push has the manifest's time limit: over it, the plugin is not
/// answering and takes no more pushes. Fails on the old code: no `push`.
#[test]
fn a_push_over_its_limit_stops_the_plugin() {
    let lone = lone("push-limit", 150, None);
    assert!(lone.worker.push("sleep", json!({})));
    wait_until("not answering", || !lone.worker.answering());
    assert!(lock(&lone.events)
        .iter()
        .any(|e| matches!(e, WorkerEvent::NotAnswering { step } if step == "sleep")));
    assert!(!lone.worker.push("tick", json!({})));
}

/// Items 9, 15, 16: waiting pushes coalesce: one tick; `files_changed` paths merge (capped,
/// `truncated`); an event replaces a waiting one of its kind; past the cap the oldest go.
/// Fails on the old code: there was no queue of pushes.
#[test]
fn waiting_pushes_coalesce() {
    let mut q: VecDeque<Request> = VecDeque::new();
    let r = |m: &str, a: Value| Request::new(0, m, a);
    coalesce(&mut q, r("tick", json!({})));
    coalesce(&mut q, r("tick", json!({})));
    coalesce(&mut q, r("files_changed", json!({"paths": ["a", "b"]})));
    coalesce(
        &mut q,
        r("event", json!({"kind": "running", "running": true})),
    );
    coalesce(&mut q, r("event", json!({"kind": "profile"})));
    coalesce(&mut q, r("files_changed", json!({"paths": ["b", "c"]})));
    coalesce(
        &mut q,
        r("event", json!({"kind": "running", "running": false})),
    );
    let shown: Vec<(String, Value)> = q
        .iter()
        .map(|r| (r.method.clone(), r.args.clone()))
        .collect();
    assert_eq!(
        shown,
        vec![
            ("tick".to_owned(), json!({})),
            (
                "files_changed".to_owned(),
                json!({"paths": ["a", "b", "c"]})
            ),
            ("event".to_owned(), json!({"kind": "profile"})),
            (
                "event".to_owned(),
                json!({"kind": "running", "running": false})
            ),
        ]
    );

    let many: Vec<String> = (0..250).map(|n| format!("f{n}")).collect();
    coalesce(&mut q, r("files_changed", json!({ "paths": many })));
    let merged = &q[1].args;
    assert_eq!(merged["paths"].as_array().unwrap().len(), 200);
    assert_eq!(merged["truncated"], true);

    for n in 0..40 {
        coalesce(&mut q, r(&format!("other_{n}"), json!({})));
    }
    assert_eq!(q.len(), MAX_PUSHES);
    assert_eq!(q.back().unwrap().method, "other_39");
}

/// Item 15: a watched folder: the first look is silent; a file changed outside Gremlin is
/// told as `files_changed {paths}` once two looks agree; Gremlin's own write for the plugin
/// is not told; a folder made later is watched; a plugin without `watch` hears nothing;
/// turning off stops it and the timer. Fails on the old code: there was no folder watch
/// (`watch.rs` is new) and the manifest's `watch` was ignored.
#[test]
fn a_watched_folder_tells_the_plugin_of_outside_changes_only() {
    let base = TempDir::new("watch-folder");
    let folder = base.0.join("Bindings");
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("Custom.4.1.binds");
    std::fs::write(&file, b"one").unwrap();
    let later = base.0.join("Later");
    let watch_list = json!([folder.display().to_string(), later.display().to_string()]);
    let rig = rig_clocked("watch", Arc::new(VirtualClock::starting_now()), |user| {
        put_plugin_with(user, "watcher", 2000, json!({ "watch": watch_list }));
        put_plugin(user, "plain", 2000);
    });
    assert!(rig.host.turn_on("watcher").is_ok());
    assert!(rig.host.turn_on("plain").is_ok());
    assert!(lock(&rig.host.watch_timer).is_some());
    rig.host.poll_watches(); // the baseline
    rig.host.poll_watches();

    std::fs::write(&file, b"one two").unwrap();
    rig.host.poll_watches();
    flush(&rig, "watcher", "after one look");
    assert!(methods(&rig.loader.calls, "files_changed").is_empty());
    rig.host.poll_watches();
    flush(&rig, "watcher", "after two looks");
    let told = methods(&rig.loader.calls, "files_changed");
    assert_eq!(told.len(), 1, "{told:?}");
    assert_eq!(told[0]["paths"], json!([file.display().to_string()]));

    // Gremlin writes the file for the plugin: not news.
    let bytes = std::fs::read(&file).unwrap();
    let plan = json!({"files": [{
        "path": file.display().to_string(),
        "bytes_b64": base64::Engine::encode(
            &base64::engine::general_purpose::STANDARD,
            b"written by gremlin, longer",
        ),
        "expectHash": super::super::files::sha256_hex(&bytes),
    }], "label": "Test write"});
    let answer: Value = serde_json::from_str(&super::super::files::apply_files(
        &rig.host,
        "watcher",
        &plan.to_string(),
    ))
    .unwrap();
    assert_eq!(answer["ok"], true, "{answer}");
    rig.host.poll_watches();
    rig.host.poll_watches();
    flush(&rig, "watcher", "after our write");
    assert_eq!(methods(&rig.loader.calls, "files_changed").len(), 1);

    // A folder that arrives later is watched.
    std::fs::create_dir_all(&later).unwrap();
    std::fs::write(later.join("new.binds"), b"x").unwrap();
    rig.host.poll_watches();
    rig.host.poll_watches();
    flush(&rig, "watcher", "after the new folder");
    flush(&rig, "plain", "plain");
    // One log for both plugins: two in all means the plugin without `watch` heard nothing.
    let told = methods(&rig.loader.calls, "files_changed");
    assert_eq!(told.len(), 2, "{told:?}");
    assert_eq!(
        told[1]["paths"],
        json!([later.join("new.binds").display().to_string()])
    );

    rig.host.turn_off("watcher");
    rig.host.turn_off("plain");
    rig.host.poll_watches();
    assert!(lock(&rig.host.watches).is_empty());
    assert!(lock(&rig.host.watch_timer).is_none());
}

/// Item 15: test mode watches only under the test folder, never a real folder nor one the
/// manifest also writes (the `files.rs` rule). Fails on the old code: there was no rule.
#[test]
fn test_mode_watches_only_under_the_test_folder() {
    let base = TempDir::new("watch-rule");
    let inside = base.0.join("in");
    let written = base.0.join("written");
    std::fs::create_dir_all(&written).unwrap();
    let manifest = parse_manifest(
        &json!({
            "interface": 1, "id": "w", "name": "W", "version": "1", "dll": "w.dll",
            "qml": "ui/Main.qml",
            "watch": [
                inside.display().to_string(),
                written.display().to_string(),
                "%LOCALAPPDATA%\\Frontier Developments\\Elite Dangerous\\Options\\Bindings",
            ],
            "writes": [written.display().to_string()],
        })
        .to_string(),
    )
    .unwrap();
    let folders = watch::folders_for(true, &manifest).unwrap();
    assert_eq!(folders, vec![inside]);
}

/// Item 16: a plugin listing `running` hears it once at start and at each change; listing
/// `profile` it hears another profile open; listing `devices` it hears what came and went
/// (the world's list against the one before; nothing when equal); a plugin listing none
/// hears nothing. Fails on the old code: no program event reached a plugin.
#[test]
fn listed_program_events_reach_the_plugin() {
    let rig = rig_with("events", |user| {
        put_plugin_with(
            user,
            "hearer",
            2000,
            json!({"events": ["running", "profile", "devices"]}),
        );
        put_plugin(user, "deaf", 2000);
    });
    assert!(rig.host.turn_on("hearer").is_ok());
    assert!(rig.host.turn_on("deaf").is_ok());
    flush(&rig, "hearer", "started");
    flush(&rig, "deaf", "started");
    assert_eq!(
        methods(&rig.loader.calls, "event"),
        vec![json!({"kind": "running", "running": false})]
    );

    events::on_port_event(&rig.host, PortEvent::RunningChanged);
    events::on_port_event(&rig.host, PortEvent::ProfileChanged);
    flush(&rig, "hearer", "profile");
    let throttle = "22222222-2222-4222-8222-222222222222";
    lock(&rig.world.more_devices)
        .push(json!({"guid": throttle, "name": "Throttle", "vid": 1, "pid": 2, "plugged": true}));
    rig.world.stick_gone.store(true, Ordering::SeqCst);
    rig.host.devices_changed();
    flush(&rig, "hearer", "devices");
    rig.host.devices_changed(); // nothing changed: nothing told
    flush(&rig, "hearer", "devices again");
    flush(&rig, "deaf", "deaf");

    // At least: another test's port event may reach this host too (the port is global).
    let heard = methods(&rig.loader.calls, "event");
    assert!(
        heard.iter().filter(|e| e["kind"] == "running").count() >= 2,
        "{heard:?}"
    );
    assert!(heard.contains(&json!({"kind": "profile"})), "{heard:?}");
    let devices: Vec<&Value> = heard.iter().filter(|e| e["kind"] == "devices").collect();
    assert_eq!(devices.len(), 1, "{heard:?}");
    assert_eq!(
        devices[0]["plugged"],
        json!([{"guid": throttle, "name": "Throttle", "vid": 1, "pid": 2}])
    );
    assert_eq!(devices[0]["unplugged"][0]["guid"], STICK);
    assert_eq!(rig.host.workers_hearing("devices").len(), 1);
}
