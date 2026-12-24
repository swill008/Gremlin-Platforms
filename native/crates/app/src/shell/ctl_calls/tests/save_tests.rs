// SPDX-License-Identifier: GPL-3.0-only

//! The save's question over the control API (13 S20, S61; 04 S11).

use super::*;

// --- the save's question (13 S61; 04 S11) ------------------------------------------------

/// The main window's `api_save` over the real open profile (`ProfileHost`): the Backend call's
/// own rules (`gremlin_ui::main_window::backend::api_save`) over the host's path, unfinished
/// boxes and save. `asked` records every call the API made of the window.
struct ProfileWindow {
    host: Arc<crate::profile_host::ProfileHost>,
    asked: std::sync::Mutex<Vec<String>>,
}

impl ProfileWindow {
    fn over(host: &Arc<crate::profile_host::ProfileHost>) -> Arc<Self> {
        Arc::new(Self {
            host: Arc::clone(host),
            asked: std::sync::Mutex::new(Vec::new()),
        })
    }
}

/// The save's steps on the profile host.
struct HostSteps<'a>(&'a crate::profile_host::ProfileHost);

impl gremlin_ui::main_window::backend::api_save::SaveSteps for HostSteps<'_> {
    fn path(&mut self) -> String {
        self.0
            .profile_path()
            .map(|p| p.display().to_string())
            .unwrap_or_default()
    }
    fn unfinished(&mut self) -> Result<Vec<String>, gremlin_ui::main_window::MainError> {
        Ok(self.0.unfinished_boxes())
    }
    fn characters_replaced(&mut self) -> bool {
        self.0.characters_replaced()
    }
    fn write(&mut self, path: &str) -> gremlin_ui::main_window::backend::api_save::Written {
        use gremlin_ui::main_window::backend::api_save::Written;
        match self.0.save(Path::new(path)) {
            Ok(()) => Written::Whole,
            Err(crate::profile_host::SaveIssue::Incomplete { message, .. }) => {
                Written::Partial(message)
            }
            Err(crate::profile_host::SaveIssue::Failed { text, .. }) => Written::Failed(text),
        }
    }
}

impl MainWindowCalls for ProfileWindow {
    fn call(&self, name: &str, args: &Value) -> Result<Value, CallError> {
        self.asked.lock().unwrap().push(name.to_owned());
        match name {
            "api_save" => gremlin_ui::main_window::backend::api_save::api_save(
                &mut HostSteps(&self.host),
                args.get(0),
            )
            .map_err(|e| CallError::failed(e.detail().to_owned())),
            "contains_unsaved" => Ok(json!(true)),
            other => panic!("unexpected call {other}"),
        }
    }
}

/// The profile host scenarios' ops.xml opened from its file: four unfinished boxes (a Play
/// Sound, two Text to Speech, one of them only its lane holds, and a Run Command).
fn ops_profile(tag: &str) -> (crate::profile_host::tests::World, PathBuf) {
    // As the program starts: the registry names each kind of box (16 S47).
    gremlin_actions::registry::install();
    let expected: Value = serde_json::from_slice(
        &std::fs::read(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("src/profile_host/testdata/expected.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let text = expected["scenarios"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|s| s["files"]["ops.xml"].as_str())
        .unwrap()
        .to_owned();
    let world = crate::profile_host::tests::world(tag, 0);
    let path = world.dir.0.join("ops.xml");
    std::fs::write(&path, text).unwrap();
    world.host.load(&path).unwrap();
    world.host.set_profile_path(Some(path.clone()));
    (world, path)
}

/// The window's own list and the API's name the same boxes with the same first errors, in the
/// same order (one rule, `ProfileModel::unfinished_in_scope`).
fn same_boxes_as_the_window(world: &crate::profile_host::tests::World, left_out: &[String]) {
    let window = world.host.unfinished_actions();
    assert_eq!(window.len(), 4, "{window:?}");
    assert_eq!(left_out.len(), window.len(), "{left_out:?}");
    for (api, shown) in left_out.iter().zip(&window) {
        let (_, error) = shown.split_once(": ").unwrap();
        assert!(api.ends_with(&format!(": {error}")), "{api} / {shown}");
    }
    assert!(
        left_out.contains(
            &"Text to Speech in Button 2 (Default): The text field is empty. Type some text."
                .to_owned()
        ),
        "{left_out:?}"
    );
    assert!(
        left_out.contains(
            &"Text to Speech (Default): The text field is empty. Type some text.".to_owned()
        ),
        "a box only its lane holds is named by its mode: {left_out:?}"
    );
}

fn texts(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect()
}

// 13 S61 (changed 2026-12-24; 04 S11): profile.save of a profile with unfinished boxes is busy,
// naming each "<box name> in <control> (<mode>): <first error>", and nothing is saved or
// changed; with without_unfinished: true it saves without them, as the window's "Save without
// them" does, and lists them. Fails on the old code: profile.save saved at once and dropped the
// four boxes without a word (the GI report's gap).
#[test]
fn profile_save_names_the_unfinished_boxes_and_saves_without_them_only_when_told() {
    let dir = temp_dir("save-unfinished");
    let (world, path) = ops_profile("ctl-save-unfinished");
    let before = std::fs::read(&path).unwrap();
    let (api, _) = batch_api_over(
        &dir,
        None,
        Vec::new(),
        true,
        ProfileWindow::over(&world.host),
    );
    let got = api.dispatch("profile.save", Some(&json!({})));
    assert_eq!(got["code"], "busy", "{got}");
    let text = got["error"].as_str().unwrap();
    assert!(
        text.starts_with(
            "The profile wasn't saved: 4 boxes aren't finished and would be left out: "
        ),
        "{text}"
    );
    assert!(
        text.contains(
            "Text to Speech in Button 2 (Default): The text field is empty. Type some text;"
        ),
        "{text}"
    );
    assert!(
        text.ends_with("Finish them first, or give without_unfinished: true to save without them."),
        "{text}"
    );
    assert_eq!(std::fs::read(&path).unwrap(), before, "nothing was saved");
    assert_eq!(world.host.unfinished_actions().len(), 4, "nothing changed");
    // "Save without them".
    let got = api.dispatch("profile.save", Some(&json!({"without_unfinished": true})));
    assert_eq!(got["result"]["saved"], true, "{got}");
    assert_eq!(got["result"]["profile"], json!(path.display().to_string()));
    let left_out = texts(&got["result"]["left_out"]);
    // The open profile no longer has them; the window's list is read from the file's copy.
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(
        !saved.contains("aaaaaaaa-0000-4000-8000-000000000007"),
        "left out of the file"
    );
    assert!(world.host.unfinished_actions().is_empty());
    let (again, _) = ops_profile("ctl-save-unfinished-list");
    same_boxes_as_the_window(&again, &left_out);
    // A profile with nothing unfinished saves at once, leaving nothing out.
    let got = api.dispatch("profile.save", Some(&json!({})));
    assert_eq!(got["result"]["left_out"], json!([]), "{got}");
    let _ = std::fs::remove_dir_all(dir);
}

// 13 S61 (changed 2026-12-24; 04 S11): program.exit {save: true} asks the save's question first:
// busy naming the unfinished boxes, nothing saved and the program not ended, unless
// without_unfinished: true (then it saves without them, lists them and ends) or discard: true.
// Fails on the old code: the save dropped the boxes without a word and the program ended.
#[test]
fn program_exit_with_save_names_the_unfinished_boxes_first() {
    let dir = temp_dir("exit-unfinished");
    let (world, path) = ops_profile("ctl-exit-unfinished");
    let before = std::fs::read(&path).unwrap();
    let quits = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let unsaved = Arc::new(std::sync::Mutex::new(Unsaved {
        profile: true,
        windows: Vec::new(),
        busy: Vec::new(),
    }));
    let (api, _) = batch_api_over(
        &dir,
        Some(facts(&dir, Arc::clone(&quits), Arc::clone(&unsaved))),
        Vec::new(),
        true,
        ProfileWindow::over(&world.host),
    );
    let got = api.dispatch("program.exit", Some(&json!({"save": true})));
    assert_eq!(got["code"], "busy", "{got}");
    let text = got["error"].as_str().unwrap();
    assert!(
        text.starts_with(
            "The program is not ended and the profile wasn't saved: 4 boxes aren't finished"
        ),
        "{text}"
    );
    assert!(
        text.ends_with(
            "or give without_unfinished: true to save without them, or discard: true to end \
             without saving."
        ),
        "{text}"
    );
    assert_eq!(quits.load(Ordering::SeqCst), 0, "the program was not ended");
    assert_eq!(std::fs::read(&path).unwrap(), before, "nothing was saved");
    let got = api.dispatch(
        "program.exit",
        Some(&json!({"save": true, "without_unfinished": true})),
    );
    assert_eq!(got["result"]["exiting"], true, "{got}");
    assert_eq!(got["result"]["saved"], true, "{got}");
    let left_out = texts(&got["result"]["left_out"]);
    assert_eq!(quits.load(Ordering::SeqCst), 1);
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(
        !saved.contains("aaaaaaaa-0000-4000-8000-000000000007"),
        "left out of the file"
    );
    let (again, _) = ops_profile("ctl-exit-unfinished-list");
    same_boxes_as_the_window(&again, &left_out);
    let _ = std::fs::remove_dir_all(dir);
}

// 13 S61 (04 S11): the exit's busy answer leaves the four unfinished boxes in the open profile
// (nothing is saved, nothing is pruned). A guard, not an old-code proof: it passes on the old code
// too (which saved at once and pruned nothing it hadn't been asked to); it holds the one
// `api_save` call's order: ask, then save.
#[test]
fn program_exit_busy_on_unfinished_boxes_keeps_all_four_in_the_open_profile() {
    let dir = temp_dir("exit-busy-keeps");
    let (world, _) = ops_profile("ctl-exit-busy-keeps");
    let quits = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let unsaved = Arc::new(std::sync::Mutex::new(Unsaved {
        profile: true,
        windows: Vec::new(),
        busy: Vec::new(),
    }));
    let (api, _) = batch_api_over(
        &dir,
        Some(facts(&dir, Arc::clone(&quits), unsaved)),
        Vec::new(),
        true,
        ProfileWindow::over(&world.host),
    );
    let got = api.dispatch("program.exit", Some(&json!({"save": true})));
    assert_eq!(got["code"], "busy", "{got}");
    assert_eq!(quits.load(Ordering::SeqCst), 0);
    assert_eq!(
        world.host.unfinished_actions().len(),
        4,
        "the four boxes are still in the open profile"
    );
    let _ = std::fs::remove_dir_all(dir);
}

// 13 S61: without_unfinished changes how a save goes, so it needs save: true; with discard or
// without save it is bad_args and nothing happens. Fails on the old code: the flag was ignored.
#[test]
fn without_unfinished_without_save_or_with_discard_is_bad_args() {
    let dir = temp_dir("exit-flag-args");
    let (world, _) = ops_profile("ctl-exit-flag-args");
    let quits = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let unsaved = Arc::new(std::sync::Mutex::new(Unsaved::default()));
    let window = ProfileWindow::over(&world.host);
    let (api, _) = batch_api_over(
        &dir,
        Some(facts(&dir, Arc::clone(&quits), unsaved)),
        Vec::new(),
        true,
        Arc::clone(&window) as _,
    );
    for args in [
        json!({"without_unfinished": true}),
        json!({"discard": true, "without_unfinished": true}),
    ] {
        let got = api.dispatch("program.exit", Some(&args));
        assert_eq!(got["code"], "bad_args", "program.exit {args}: {got}");
        assert!(
            got["error"]
                .as_str()
                .unwrap()
                .contains("without_unfinished"),
            "{got}"
        );
    }
    assert_eq!(quits.load(Ordering::SeqCst), 0, "the program did not end");
    assert!(
        window.asked.lock().unwrap().is_empty(),
        "the window was not asked"
    );
    // profile.save takes the flag alone.
    let got = api.dispatch("profile.save", Some(&json!({"without_unfinished": true})));
    assert_eq!(got["result"]["saved"], true, "{got}");
    let _ = std::fs::remove_dir_all(dir);
}

// 13 S61: program.restart and qml.debug.start are the exit with a next start, so the same flag
// rules hold in the restart form (not in test mode, with confirm). The `now` form ends nothing and
// saves nothing, so it takes none of save, discard, without_unfinished (bad_args, before any
// other refusal). In the restart form without confirm, or in test mode, the refusal comes first:
// that order is recorded in the fragment (section 10), not tested here.
#[test]
fn restart_and_qml_debug_start_refuse_the_stray_save_flags_as_bad_args() {
    let dir = temp_dir("qml-flag-args");
    let (world, _) = ops_profile("ctl-qml-flag-args");
    let quits = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let unsaved = Arc::new(std::sync::Mutex::new(Unsaved::default()));
    let (api, _) = batch_api_over(
        &dir,
        Some(facts(&dir, Arc::clone(&quits), unsaved)),
        Vec::new(),
        false,
        ProfileWindow::over(&world.host),
    );
    // program.restart (not in test mode, where it is refused first).
    for args in [
        json!({"without_unfinished": true}),
        json!({"discard": true, "without_unfinished": true}),
    ] {
        let got = api.dispatch("program.restart", Some(&args));
        assert_eq!(got["code"], "bad_args", "program.restart {args}: {got}");
    }
    for args in [
        json!({"confirm": true, "without_unfinished": true}),
        json!({"confirm": true, "discard": true, "without_unfinished": true}),
        json!({"now": true, "save": true, "without_unfinished": true}),
        json!({"now": true, "discard": true}),
        json!({"now": true, "without_unfinished": true}),
    ] {
        let got = api.dispatch("qml.debug.start", Some(&args));
        assert_eq!(got["code"], "bad_args", "{args}: {got}");
    }
    assert_eq!(quits.load(Ordering::SeqCst), 0, "the program did not end");
    let _ = std::fs::remove_dir_all(dir);
}

// 13 S20, S61: a save that fails still answers what it took out of the open profile, because the
// save prunes before it writes. Fails on the old code: the failed answer named no boxes and the
// profile was left pruned without a word.
#[test]
fn a_failed_save_says_which_boxes_it_took_out_of_the_open_profile() {
    let dir = temp_dir("save-fails");
    let (world, path) = ops_profile("ctl-save-fails");
    let (api, _) = batch_api_over(
        &dir,
        None,
        Vec::new(),
        true,
        ProfileWindow::over(&world.host),
    );
    // The profile's file can't be written: its name is a folder.
    let before = world.host.unfinished_boxes();
    let folder = path.with_file_name("a-folder.xml");
    std::fs::create_dir_all(&folder).unwrap();
    world.host.set_profile_path(Some(folder));
    let got = api.dispatch("profile.save", Some(&json!({"without_unfinished": true})));
    assert_eq!(got["ok"], false, "{got}");
    assert_eq!(got["code"], "failed", "{got}");
    let text = got["error"].as_str().unwrap();
    assert!(text.starts_with("The profile wasn't saved"), "{got}");
    assert!(!text.contains("saved: The profile wasn't saved"), "{got}");
    // The boxes named are exactly those the save took out of the open profile.
    let after = world.host.unfinished_boxes();
    let taken: Vec<String> = before
        .iter()
        .filter(|b| !after.contains(b))
        .cloned()
        .collect();
    assert!(!taken.is_empty(), "the save pruned before it failed: {got}");
    assert_eq!(texts(&got["left_out"]), taken, "{got}");
    assert!(
        text.contains("already taken out of the open profile"),
        "{got}"
    );
    for name in &taken {
        assert!(text.contains(name.trim_end_matches('.')), "{name}: {got}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

// 13 S20, S61 (one source of the window): the exit's unsaved question and the save's question
// go to the same window object.
#[test]
fn the_exit_and_the_save_ask_the_one_main_window() {
    let dir = temp_dir("one-window");
    let (world, _) = ops_profile("ctl-one-window");
    let window = ProfileWindow::over(&world.host);
    let quits = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let mut program = facts(
        &dir,
        Arc::clone(&quits),
        Arc::new(std::sync::Mutex::new(Unsaved::default())),
    );
    program.unsaved = Arc::new(|window: &dyn MainWindowCalls| {
        let profile = window.call("contains_unsaved", &json!([]))?.as_bool() == Some(true);
        Ok(Unsaved {
            profile,
            ..Unsaved::default()
        })
    });
    let (api, _) = batch_api_over(
        &dir,
        Some(program),
        Vec::new(),
        true,
        Arc::clone(&window) as _,
    );
    let got = api.dispatch(
        "program.exit",
        Some(&json!({"save": true, "without_unfinished": true})),
    );
    assert_eq!(got["result"]["saved"], true, "{got}");
    assert_eq!(
        *window.asked.lock().unwrap(),
        ["contains_unsaved", "api_save"]
    );
    let _ = std::fs::remove_dir_all(dir);
}

// 04 S110 (changed 2026-12-24, D-04-ENCODING-SAVE): a profile opened from a file with a byte that
// isn't UTF-8 (replaced on reading) is not written by profile.save until confirm: true: the call
// is refused with the question and the file stays byte for byte; one confirmed save writes it
// (the placeholder) and the next save asks nothing. Fails on the old code: profile.save wrote the
// placeholder at once (CP-18: Temp\xe9 became Temp\xef\xbf\xbd).
#[test]
fn profile_save_of_a_file_with_replaced_characters_asks_until_confirmed() {
    let dir = temp_dir("save-replaced");
    let (world, path) = ops_profile("ctl-save-replaced");
    // The same profile with a stray byte in a comment after the root element.
    let mut bytes = std::fs::read(&path).unwrap();
    bytes.extend_from_slice(b"\n<!-- Temp\\\xe9 -->\n");
    std::fs::write(&path, &bytes).unwrap();
    world.host.load(&path).unwrap();
    world.host.set_profile_path(Some(path.clone()));
    assert!(world.host.characters_replaced());
    let (api, _) = batch_api_over(
        &dir,
        None,
        Vec::new(),
        true,
        ProfileWindow::over(&world.host),
    );
    let question = "This file had characters that couldn't be read; saving replaces them with a placeholder. Save anyway?";
    for args in [json!({}), json!({"confirm": false})] {
        let got = api.dispatch("profile.save", Some(&args));
        assert_eq!(got["code"], "refused", "{got}");
        assert_eq!(got["error"], question, "{got}");
        assert_eq!(std::fs::read(&path).unwrap(), bytes, "nothing was written");
    }
    // Confirmed: unfinished boxes still ask their own question, so leave them out.
    let got = api.dispatch(
        "profile.save",
        Some(&json!({"confirm": true, "without_unfinished": true})),
    );
    assert_eq!(got["result"]["saved"], true, "{got}");
    let saved = std::fs::read(&path).unwrap();
    assert!(!saved.contains(&0xE9), "the stray byte is not written back");
    assert!(!world.host.characters_replaced(), "the flag cleared");
    let got = api.dispatch("profile.save", Some(&json!({})));
    assert_eq!(
        got["result"]["saved"], true,
        "a second save asks nothing: {got}"
    );
    let _ = std::fs::remove_dir_all(dir);
}
