// SPDX-License-Identifier: GPL-3.0-only

//! The host over fake plugins: call limits, crash markers, turning on and off, Remove, the shown folder.

use super::*;

// ---- the host -----------------------------------------------------------------------------

/// 15 S7: a call over the manifest's limit answers the window with the timeout reply, the
/// plugin shows Not answering, nothing more is sent to it and it is off at the next start.
/// Fails on the old code: there was no plugin host, so no call had a limit.
#[test]
fn a_call_over_its_limit_answers_timeout_and_the_plugin_stops_answering() {
    let rig = rig_with("timeout", |user| {
        put_plugin(user, "slow", 150);
    });
    assert_eq!(rig.host.turn_on("slow").map(|_| ()), Ok(()));
    let echo = call(&rig.host, "slow", 1, "echo");
    assert_eq!(echo["ok"], true, "{echo}");

    let slept = call(&rig.host, "slow", 2, "sleep");
    assert_eq!(slept["ok"], false);
    assert_eq!(slept["error"]["code"], "timeout");
    assert_eq!(slept["id"], 2);
    assert_eq!(state_of(&rig.host, "slow"), "notAnswering");

    let after = call(&rig.host, "slow", 3, "echo");
    assert_eq!(after["error"]["code"], "not_answering", "{after}");
    // Off at the next start.
    let state = StateFile::load(&StateFile::in_folder(&user(&rig.dir)));
    let sha = file_sha256(&user(&rig.dir).join("slow").join("slow.dll")).unwrap();
    assert!(!state.is_on("slow", &sha));
}

/// 15 S7: a plugin whose in-call marker was left (Gremlin ended inside a call) is off at the
/// next start, never loaded, and the program says so once. Fails on the old code: nothing
/// read the markers.
#[test]
fn a_marker_left_by_a_crash_turns_the_plugin_off_with_a_notice() {
    let rig = rig_with("crash", |user| {
        let folder = put_plugin(user, "crashy", 2000);
        let sha = file_sha256(&folder.join("crashy.dll")).unwrap();
        let mut state = StateFile::load(&StateFile::in_folder(user));
        state.turn_on("crashy", &sha).unwrap();
        std::fs::write(user.join("crashy.in-call"), b"in call\n").unwrap();
    });
    assert_eq!(state_of(&rig.host, "crashy"), "off");
    assert_eq!(rig.loader.loads.load(Ordering::SeqCst), 0);
    assert!(
        rig.host.notice().contains("Plugin crashy"),
        "{}",
        rig.host.notice()
    );
    assert_eq!(lock(&rig.world.said).len(), 1);
    assert!(!user(&rig.dir).join("crashy.in-call").exists());
}

/// 15 S5: a changed DLL is off again and turning it on asks again; on and off go to History
/// titled with the plugin's name. Fails on the old code: no host turned plugins on.
#[test]
fn a_changed_dll_is_off_again_and_on_off_are_recorded() {
    let rig = rig_with("hash", |user| {
        put_plugin(user, "game", 2000);
    });
    assert_eq!(state_of(&rig.host, "game"), "off");
    assert!(rig.host.turn_on("game").is_ok());
    assert_eq!(state_of(&rig.host, "game"), "on");
    assert_eq!(call(&rig.host, "game", 7, "echo")["ok"], true);

    std::fs::write(
        user(&rig.dir).join("game").join("game.dll"),
        b"another build",
    )
    .unwrap();
    rig.host.refresh();
    assert_eq!(state_of(&rig.host, "game"), "off");
    let question = rig.host.turn_on_question("game");
    assert_eq!(question["name"], "Plugin game");
    assert!(question["dllPath"].as_str().unwrap().ends_with("game.dll"));

    assert!(rig.host.turn_on("game").is_ok());
    rig.host.turn_off("game");
    let switched = lock(&rig.world.switched).clone();
    assert_eq!(
        switched,
        vec![
            ("game".to_owned(), "Plugin game".to_owned(), true),
            ("game".to_owned(), "Plugin game".to_owned(), true),
            ("game".to_owned(), "Plugin game".to_owned(), false),
        ]
    );
}

/// 15 S4: Remove sends the user's plugin folder to the Recycle Bin and forgets it.
#[test]
fn remove_sends_the_folder_to_the_recycle_bin() {
    let rig = rig_with("remove", |user| {
        put_plugin(user, "gone", 2000);
    });
    assert!(rig.host.remove("gone").is_ok());
    assert_eq!(lock(&rig.world.recycled).len(), 1);
    assert!(rig.host.rows().iter().all(|r| r.id != "gone"));
}

/// The Plugins window's "Where it is" shows the folder with `\\` only, also when the plugins
/// folder was given with `/` (GREMLIN_RESOURCE_DIR=E:/...). Fails on the old code: the row
/// kept the given `/` next to the `\\` the program adds.
#[test]
fn the_folder_is_shown_with_backslashes_only() {
    let dir = TempDir::new("slashes");
    let user = user(&dir);
    put_plugin(&user, "slashed", 2000);
    let given = PathBuf::from(user.display().to_string().replace('\\', "/"));
    let loader = Arc::new(FakeLoader::default());
    let host = PluginHost::new(HostSetup {
        shipped: dir.0.join("shipped"),
        user: given,
        test_mode: true,
        program_version: "2.0.2".to_owned(),
        loader: Arc::clone(&loader) as Arc<dyn Loader>,
        clock: Arc::new(SystemClock),
        world: Arc::new(FakeWorld::default()) as Arc<dyn HostWorld>,
    });
    host.start();
    let row = host
        .rows()
        .into_iter()
        .find(|r| r.id == "slashed")
        .expect("the plugin is listed");
    assert!(!row.folder.contains('/'), "{}", row.folder);
    assert!(row.folder.ends_with("\\slashed"), "{}", row.folder);
}
