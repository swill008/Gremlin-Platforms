// SPDX-License-Identifier: GPL-3.0-only

//! The start steps (HYBRID-AUDIT G2-G6) over the real owners: the command line against a
//! recording window and hub, the start notices from a really damaged settings file and a really
//! unreachable folder, the trace restored through the settings file, HidHide over a fake
//! driver. The last test is a guard on the program's call sites (the owners existed for a long
//! time with no caller).

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::config::{Config, Value};
use gremlin_core::data_folder::DataFolders;
use gremlin_core::notices::{Delivery, Handler, Notice, NoticeHub, Origin, SubscriptionId, Topic};
use gremlin_core::trace::Tracer;
use gremlin_drivers::hidhide::FakeHidHide;

use super::*;

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("start-steps-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

/// Every notice sent, in order.
#[derive(Default)]
struct Sent(Mutex<Vec<Notice>>);

impl NoticeHub for Sent {
    fn subscribe(&self, _: Topic, _: Delivery, _: Handler) -> SubscriptionId {
        SubscriptionId(0)
    }
    fn unsubscribe(&self, _: SubscriptionId) {}
    fn send(&self, notice: Notice, _: Origin) {
        self.0.lock().unwrap().push(notice);
    }
}

impl Sent {
    fn all(&self) -> Vec<Notice> {
        self.0.lock().unwrap().clone()
    }
}

/// The calls the command line made on the main window, in order.
#[derive(Default)]
struct Calls(Vec<String>);

impl StartWindow for Calls {
    fn load_profile(&mut self, path: &str) {
        self.0.push(format!("load {path}"));
    }
    fn open_last_profile(&mut self, path: &str) {
        self.0.push(format!("last {path}"));
    }
    fn activate_gremlin(&mut self, activate: bool) {
        self.0.push(format!("activate {activate}"));
    }
    fn minimize(&mut self) {
        self.0.push("minimize".to_owned());
    }
}

fn registered(dir: &std::path::Path) -> (Arc<Config>, DataFolders) {
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let config = Arc::new(Config::open(dir.join("configuration.json"), clock));
    let folders = DataFolders::new(dir.join("home"), Some(Arc::clone(&config)));
    register_settings(&config, &folders).expect("registered");
    (config, folders)
}

#[test]
fn the_command_line_is_read_the_way_argparse_reads_it() {
    let parsed = StartArgs::parse(&strings(&[
        "gremlin.exe",
        "-platform",
        "offscreen",
        "--profile",
        "a.xml",
        "--enable",
        "--start-minimized",
        "--test-api",
    ]));
    assert_eq!(
        parsed,
        StartArgs {
            profile: Some("a.xml".to_owned()),
            enable: true,
            start_minimized: true,
        }
    );
    // `--profile=PATH`, and an abbreviation that names one option only.
    let parsed = StartArgs::parse(&strings(&["gremlin.exe", "--profile=b.xml", "--start-min"]));
    assert_eq!(parsed.profile.as_deref(), Some("b.xml"));
    assert!(parsed.start_minimized && !parsed.enable);
    // Nothing given: nothing asked.
    assert_eq!(
        StartArgs::parse(&strings(&["gremlin.exe"])),
        StartArgs::default()
    );
}

#[test]
fn normpath_folds_dots_and_one_separator() {
    assert_eq!(
        normpath(&PathBuf::from(r"C:\launch\sub\..\.\a.xml")),
        PathBuf::from(r"C:\launch\a.xml")
    );
    assert_eq!(normpath(&PathBuf::from("a/b/../c")), PathBuf::from(r"a\c"));
    assert_eq!(normpath(&PathBuf::from("..")), PathBuf::from(".."));
}

#[test]
fn with_no_profile_given_the_last_profile_opens_and_enable_and_minimize_follow() {
    let dir = temp("last");
    let (config, _) = registered(&dir);
    config
        .set("global", "internal", "last-profile", Value::Text("L.xml".to_owned()))
        .unwrap();
    let hub = Sent::default();
    let mut window = Calls::default();
    let args = StartArgs {
        profile: None,
        enable: true,
        start_minimized: true,
    };
    process_cmd_args(&args, &dir, &config, &hub, &mut window);
    // Python's order: the profile, then Run, then minimize.
    assert_eq!(window.0, ["last L.xml", "activate true", "minimize"]);
    assert!(hub.all().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn with_no_last_profile_nothing_opens() {
    let dir = temp("none");
    let (config, _) = registered(&dir);
    let hub = Sent::default();
    let mut window = Calls::default();
    process_cmd_args(&StartArgs::default(), &dir, &config, &hub, &mut window);
    assert!(window.0.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_profile_path_is_read_from_the_launch_folder_and_opens_in_place_of_the_last_one() {
    let dir = temp("profile");
    let (config, _) = registered(&dir);
    config
        .set("global", "internal", "last-profile", Value::Text("L.xml".to_owned()))
        .unwrap();
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::write(dir.join("p.xml"), "<profile/>").unwrap();
    let hub = Sent::default();
    let mut window = Calls::default();
    let args = StartArgs {
        profile: Some("sub/../p.xml".to_owned()),
        ..StartArgs::default()
    };
    process_cmd_args(&args, &dir, &config, &hub, &mut window);
    assert_eq!(window.0, [format!("load {}", dir.join("p.xml").display())]);
    assert!(hub.all().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_profile_that_is_not_there_says_so_and_the_last_profile_opens_instead() {
    let dir = temp("missing");
    let (config, _) = registered(&dir);
    config
        .set("global", "internal", "last-profile", Value::Text("L.xml".to_owned()))
        .unwrap();
    let hub = Sent::default();
    let mut window = Calls::default();
    let args = StartArgs {
        profile: Some("gone.xml".to_owned()),
        ..StartArgs::default()
    };
    process_cmd_args(&args, &dir, &config, &hub, &mut window);
    assert_eq!(window.0, ["last L.xml"]);
    let path = dir.join("gone.xml").display().to_string();
    assert_eq!(
        hub.all(),
        vec![Notice::ShowError {
            message: "Profile not found.".to_owned(),
            details: format!("{path}\n\nThe last profile used was opened instead."),
        }]
    );
    // With no last profile the new one stays open (04 Q16).
    config
        .set("global", "internal", "last-profile", Value::Text(String::new()))
        .unwrap();
    let hub = Sent::default();
    let mut window = Calls::default();
    process_cmd_args(&args, &dir, &config, &hub, &mut window);
    assert!(window.0.is_empty());
    assert_eq!(
        hub.all(),
        vec![Notice::ShowError {
            message: "Profile not found.".to_owned(),
            details: format!("{path}\n\nA new profile is open."),
        }]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_damaged_settings_file_and_an_unreachable_folder_are_told_once_at_start() {
    let dir = temp("notices");
    // The settings file is not JSON: the settings owner keeps it aside and holds the notice.
    std::fs::write(dir.join("configuration.json"), "not json").unwrap();
    let (config, folders) = registered(&dir);
    // A folder chosen in Options that cannot be made (below a file).
    let blocker = dir.join("a file");
    std::fs::write(&blocker, "x").unwrap();
    let wanted = blocker.join("data");
    config
        .set(
            "global",
            "files",
            "data-folder",
            Value::Text(wanted.display().to_string()),
        )
        .unwrap();
    let _ = folders.data_folder();
    let hub = Sent::default();
    announce_start_notices(&config, &folders, &hub);
    let sent = hub.all();
    assert_eq!(sent.len(), 2, "{sent:?}");
    match (&sent[0], &sent[1]) {
        (
            Notice::ShowNotification { title: first, text },
            Notice::ShowNotification { title: second, .. },
        ) => {
            assert_eq!(first, "Settings Reset");
            assert!(text.starts_with("Your settings file could not be read"));
            assert_eq!(second, "Folder Not Found");
        }
        other => panic!("{other:?}"),
    }
    // Once: a second call has nothing to say.
    let again = Sent::default();
    announce_start_notices(&config, &folders, &again);
    assert!(again.all().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn keep_tracing_on_survives_the_purge_and_turns_tracing_back_on() {
    let dir = temp("trace");
    let logs = dir.join("logs");
    std::fs::create_dir_all(&logs).unwrap();
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    // One session: Keep tracing on is ticked and saved.
    {
        let (config, _) = registered(&dir);
        let tracer = Tracer::new(Arc::clone(&clock), Some(logs.clone()));
        tidy_settings(&config, &tracer, "1.0.0").expect("tidied");
        tracer.set_keep_on(true);
        config.save_if_dirty().expect("saved");
    }
    // The next start: the setting is read back through the real order, then tracing is on.
    let (config, _) = registered(&dir);
    let tracer = Tracer::new(Arc::clone(&clock), Some(logs));
    tidy_settings(&config, &tracer, "1.0.0").expect("tidied");
    assert!(tracer.keep_on(), "the purge must not take the setting");
    assert!(!tracer.enabled());
    restore_trace(&tracer);
    assert!(tracer.enabled());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_saved_hidhide_setup_applies_at_start_but_not_off_screen() {
    let dir = temp("hidhide");
    let (config, _) = registered(&dir);
    config
        .set("global", "general", "hidhide-on-start", Value::Bool(true))
        .unwrap();
    let cloak = || config.value("display", "hidhide", "cloak").unwrap();
    let driver = FakeHidHide::new();
    apply_hidhide_on_start(&config, &driver, true);
    assert_ne!(cloak(), Value::Text("on".to_owned()), "skipped off-screen");
    apply_hidhide_on_start(&config, &driver, false);
    assert_eq!(cloak(), Value::Text("on".to_owned()));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The owners above had no caller for a long time (HYBRID-AUDIT): the program's start must call
/// each one, and the Update model's `startup`.
#[test]
fn the_programs_start_calls_each_step() {
    let program = include_str!("../program.rs");
    for call in [
        "start_steps::register_settings(",
        "start_steps::tidy_settings(",
        "start_steps::restore_trace(",
        "start_steps::apply_hidhide_on_start(",
        "start_steps::process_cmd_args(",
        "start_steps::announce_start_notices(",
        "invoke_json(updater, \"startup\"",
        "trace::init_global(",
    ] {
        assert!(program.contains(call), "{call}");
    }
    // Python's order in the start: settings, trace, HidHide; then the command line, the
    // update check and the notices.
    let at = |text: &str| program.find(text).unwrap_or_else(|| panic!("{text}"));
    assert!(at("start_steps::tidy_settings(") < at("start_steps::restore_trace("));
    assert!(at("start_steps::restore_trace(") < at("start_steps::apply_hidhide_on_start("));
    assert!(at("start_steps::process_cmd_args(") < at("invoke_json(updater, \"startup\""));
    assert!(at("invoke_json(updater, \"startup\"") < at("start_steps::announce_start_notices("));
}
