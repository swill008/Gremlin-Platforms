// SPDX-License-Identifier: GPL-3.0-only

//! The save over the control API (13 S20, S61, S69; 04 S11): unfinished boxes are saved as they
//! are (to-do 271, 2026-12-25).

use super::*;

// --- the save (13 S61; 04 S11) -----------------------------------------------------------

/// The main window's `api_save` over the real open profile (`ProfileHost`): the Backend call's
/// own rules (`gremlin_ui::main_window::backend::api_save`) over the host's path and save.
/// `asked` records every call the API made of the window.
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
            "api_save" => Ok(gremlin_ui::main_window::backend::api_save::api_save(
                &mut HostSteps(&self.host),
                args.get(0),
            )),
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

/// The file at `path` read back over the program's rules: its unfinished boxes, named.
fn unfinished_in_file(world: &crate::profile_host::tests::World, path: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(path).unwrap();
    let model = gremlin_core::profile_model::ProfileModel::load(
        text.trim_start_matches('\u{feff}'),
        None,
        &world.host.load_context(),
    )
    .unwrap();
    model.unfinished_boxes()
}

// 13 S20 (changed 2026-12-25, to-do 271; 04 S11): profile.save saves the profile as it is, the
// unfinished boxes kept in the file and in the open profile, with no question and no left_out.
// Fails on the old code: the call was busy naming the four boxes and saved nothing.
#[test]
fn profile_save_keeps_the_unfinished_boxes_in_the_file_and_the_open_profile() {
    let dir = temp_dir("save-unfinished");
    let (world, path) = ops_profile("ctl-save-unfinished");
    let open_before = world.host.with_open(|m| m.unfinished_boxes());
    assert_eq!(open_before.len(), 4, "{open_before:?}");
    let (api, _) = batch_api_over(
        &dir,
        None,
        Vec::new(),
        true,
        ProfileWindow::over(&world.host),
    );
    let got = api.dispatch("profile.save", Some(&json!({})));
    assert_eq!(
        got["result"],
        json!({"profile": path.display().to_string(), "saved": true}),
        "{got}"
    );
    let saved = std::fs::read_to_string(&path).unwrap();
    let ids: Vec<String> = world.host.with_open(|m| {
        m.library()
            .iter()
            .filter_map(|a| a.attribute("id").map(str::to_owned))
            .collect()
    });
    for id in &ids {
        assert!(saved.contains(id.as_str()), "{id} is in the file");
    }
    assert_eq!(world.host.with_open(|m| m.unfinished_boxes()), open_before);
    assert_eq!(unfinished_in_file(&world, &path), open_before);
    // The flag that used to leave them out is no argument of the call.
    let got = api.dispatch("profile.save", Some(&json!({"without_unfinished": true})));
    assert_eq!(got["code"], "bad_args", "{got}");
    let _ = std::fs::remove_dir_all(dir);
}

// 13 S61 (changed 2026-12-25, to-do 271; 04 S11): program.exit {save: true} saves the profile as
// it is, unfinished boxes included, and ends. Fails on the old code: busy naming the four
// boxes, nothing saved and the program not ended.
#[test]
fn program_exit_with_save_saves_the_unfinished_boxes_and_ends() {
    let dir = temp_dir("exit-unfinished");
    let (world, path) = ops_profile("ctl-exit-unfinished");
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
    assert_eq!(
        got["result"],
        json!({"exiting": true, "restart": false, "saved": true, "discarded": false}),
        "{got}"
    );
    assert_eq!(quits.load(Ordering::SeqCst), 1);
    assert_eq!(unfinished_in_file(&world, &path).len(), 4);
    let _ = std::fs::remove_dir_all(dir);
}

// 13 S61, S134: the exits take no without_unfinished; qml.debug.start {now: true} still takes
// neither save nor discard. Fails on the old code: without_unfinished was an argument.
#[test]
fn the_exits_take_no_without_unfinished_and_now_takes_no_save() {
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
    for (call, args) in [
        (
            "program.exit",
            json!({"save": true, "without_unfinished": true}),
        ),
        (
            "program.restart",
            json!({"save": true, "without_unfinished": true}),
        ),
        (
            "qml.debug.start",
            json!({"confirm": true, "save": true, "without_unfinished": true}),
        ),
        ("qml.debug.start", json!({"now": true, "save": true})),
        ("qml.debug.start", json!({"now": true, "discard": true})),
    ] {
        let got = api.dispatch(call, Some(&args));
        assert_eq!(got["code"], "bad_args", "{call} {args}: {got}");
    }
    assert_eq!(quits.load(Ordering::SeqCst), 0, "the program did not end");
    let _ = std::fs::remove_dir_all(dir);
}

// 13 S20: a save that fails says why and changes nothing in the open profile. Fails on the old
// code: the save took the unfinished boxes out of the open profile before it failed.
#[test]
fn a_failed_save_says_why_and_keeps_the_open_profile() {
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
    let before = world.host.with_open(|m| m.unfinished_boxes());
    let folder = path.with_file_name("a-folder.xml");
    std::fs::create_dir_all(&folder).unwrap();
    world.host.set_profile_path(Some(folder));
    let got = api.dispatch("profile.save", Some(&json!({})));
    assert_eq!(got["ok"], false, "{got}");
    assert_eq!(got["code"], "failed", "{got}");
    let text = got["error"].as_str().unwrap();
    assert!(text.starts_with("The profile wasn't saved"), "{got}");
    assert!(!text.contains("saved: The profile wasn't saved"), "{got}");
    assert!(got.get("left_out").is_none(), "{got}");
    assert_eq!(world.host.with_open(|m| m.unfinished_boxes()), before);
    let _ = std::fs::remove_dir_all(dir);
}

// 13 S20, S61 (one source of the window): the exit's unsaved question and the save go to the
// same window object.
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
    let got = api.dispatch("program.exit", Some(&json!({"save": true})));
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
    // Confirmed: written, unfinished boxes and all.
    let got = api.dispatch("profile.save", Some(&json!({"confirm": true})));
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
