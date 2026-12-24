// SPDX-License-Identifier: GPL-3.0-only

//! The start steps (HYBRID-AUDIT G2-G6) over the real owners: the command line against a
//! recording window and hub, the start notices from a really damaged settings file and a really
//! unreachable folder, the trace restored through the settings file, HidHide over a fake
//! driver. The last test is a guard on the program's call sites (the owners existed for a long
//! time with no caller).

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ::log::Level;
use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::config::{Config, Value};
use gremlin_core::data_folder::DataFolders;
use gremlin_core::notices::{Delivery, Handler, Notice, NoticeHub, Origin, SubscriptionId, Topic};
use gremlin_core::trace::Tracer;
use gremlin_core::trace_response::Part;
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

/// The calls the command line made on the main window, in order; `fail` names a call that
/// raises.
#[derive(Default)]
struct Calls {
    seen: Vec<String>,
    fail: Option<&'static str>,
}

impl Calls {
    fn make(&mut self, call: &'static str, text: String) -> Result<(), CallFailed> {
        self.seen.push(text);
        if self.fail == Some(call) {
            return Err(CallFailed {
                call: call.to_owned(),
                what: "internal".to_owned(),
                message: "boom".to_owned(),
            });
        }
        Ok(())
    }
}

impl StartWindow for Calls {
    fn load_profile(&mut self, path: &str) -> Result<(), CallFailed> {
        self.make("load_profile", format!("load {path}"))
    }
    fn open_last_profile(&mut self, path: &str) -> Result<(), CallFailed> {
        self.make("open_last_profile", format!("last {path}"))
    }
    fn activate_gremlin(&mut self, activate: bool) -> Result<(), CallFailed> {
        self.make("activate_gremlin", format!("activate {activate}"))
    }
}

/// A shell that records the exit code instead of ending the process.
#[derive(Default)]
struct Exits(Mutex<Vec<i32>>);

impl ShellOs for Exits {
    fn message_box(&self, _: &str, _: &str, _: u32) -> i32 {
        1
    }
    fn end_at_once(&self, _: u32) {}
    fn exit_process(&self, code: i32) {
        self.0.lock().unwrap().push(code);
    }
    fn log(&self, _: Level, _: &str) {}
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
    ]))
    .unwrap();
    assert_eq!(
        parsed,
        StartArgs {
            profile: Some("a.xml".to_owned()),
            enable: true,
            start_minimized: true,
        }
    );
    // `--profile=PATH`, and an abbreviation that names one option only.
    let parsed =
        StartArgs::parse(&strings(&["gremlin.exe", "--profile=b.xml", "--start-min"])).unwrap();
    assert_eq!(parsed.profile.as_deref(), Some("b.xml"));
    assert!(parsed.start_minimized && !parsed.enable);
    // Nothing given: nothing asked.
    assert_eq!(
        StartArgs::parse(&strings(&["gremlin.exe"])).unwrap(),
        StartArgs::default()
    );
    // A value that looks like a number or holds a space is a value, as argparse reads it.
    let parsed = StartArgs::parse(&strings(&["g.exe", "--profile", "-5"])).unwrap();
    assert_eq!(parsed.profile.as_deref(), Some("-5"));
    let parsed = StartArgs::parse(&strings(&["g.exe", "--profile", "-my file.xml"])).unwrap();
    assert_eq!(parsed.profile.as_deref(), Some("-my file.xml"));
    // `--` ends the options.
    assert_eq!(
        StartArgs::parse(&strings(&["g.exe", "--", "--enable"])).unwrap(),
        StartArgs::default()
    );
}

/// The command-line parser prints its usage and exits with code 2 for these (fails on the old parser,
/// which took no value and went on).
#[test]
fn a_command_line_argparse_refuses_is_an_error() {
    let error = |argv: &[&str]| StartArgs::parse(&strings(argv)).unwrap_err().0;
    let expected = "argument --profile: expected one argument";
    assert_eq!(error(&["g.exe", "--profile"]), expected);
    assert_eq!(error(&["g.exe", "--profile", "--enable"]), expected);
    assert_eq!(error(&["g.exe", "--prof", "-platform"]), expected);
    assert_eq!(
        error(&["g.exe", "--enable=1"]),
        "argument --enable: ignored explicit argument '1'"
    );
    assert_eq!(
        error(&["g.exe", "--start-min=yes"]),
        "argument --start-minimized: ignored explicit argument 'yes'"
    );
    assert_eq!(
        error(&["g.exe", "--test-api=x"]),
        "argument --test-api: ignored explicit argument 'x'"
    );
}

#[test]
fn the_usage_text_wraps_as_argparse_wraps_it() {
    assert_eq!(
        usage_text("joystick_gremlin.py"),
        format!(
            "usage: joystick_gremlin.py [-h] [--profile PROFILE] [--enable]\n{}[--start-minimized] [--test-api]\n",
            " ".repeat(27)
        )
    );
    // A one-letter name fits one line (78 columns); "g.exe" does not (indent 13).
    assert_eq!(
        usage_text("g"),
        "usage: g [-h] [--profile PROFILE] [--enable] [--start-minimized] [--test-api]\n"
    );
    assert_eq!(
        usage_text("g.exe"),
        format!(
            "usage: g.exe [-h] [--profile PROFILE] [--enable] [--start-minimized]\n{}[--test-api]\n",
            " ".repeat(13)
        )
    );
}

#[test]
fn a_refused_command_line_prints_usage_and_exits_with_code_2() {
    let os = Exits::default();
    let mut err: Vec<u8> = Vec::new();
    let got = read_command_line(
        &strings(&["C:\\apps\\g.exe", "--profile"]),
        &os,
        &mut Vec::new(),
        &mut err,
    );
    assert!(got.is_none());
    assert_eq!(*os.0.lock().unwrap(), [2]);
    assert_eq!(
        String::from_utf8(err).unwrap(),
        format!(
            "{}g.exe: error: argument --profile: expected one argument\n",
            usage_text("g.exe")
        )
    );
    // A good line exits nothing and prints nothing.
    let os = Exits::default();
    let mut err: Vec<u8> = Vec::new();
    let got = read_command_line(
        &strings(&["g.exe", "--enable"]),
        &os,
        &mut Vec::new(),
        &mut err,
    );
    assert!(got.is_some_and(|a| a.enable));
    assert!(os.0.lock().unwrap().is_empty() && err.is_empty());
}

/// What the earlier program's help text printed for these arguments (captured with
/// COLUMNS=80 for the program name the program's script name).
const CAPTURED_HELP: &str = "usage: joystick_gremlin.py [-h] [--profile PROFILE] [--enable]
                           [--start-minimized] [--test-api]

options:
  -h, --help         show this help message and exit
  --profile PROFILE  Path to the profile to load on startup
  --enable           Enable Gremlin-Platforms upon launch
  --start-minimized  Start Gremlin-Platforms minimized
  --test-api         Test mode: fake drivers and clock, test.* control calls
";

#[test]
fn help_prints_argparses_help_and_exits_zero_before_any_window() {
    // Fails on the old code: `-h` / `--help` were ignored, the program went on to open its window.
    for flag in ["-h", "--help", "--he", "--h"] {
        let os = Exits::default();
        let (mut out, mut err): (Vec<u8>, Vec<u8>) = (Vec::new(), Vec::new());
        let got = read_command_line(
            &strings(&["C:\\apps\\joystick_gremlin.py", "--enable", flag]),
            &os,
            &mut out,
            &mut err,
        );
        assert!(got.is_none(), "{flag}");
        assert_eq!(*os.0.lock().unwrap(), [0], "{flag}");
        assert_eq!(String::from_utf8(out).unwrap(), CAPTURED_HELP, "{flag}");
        assert!(err.is_empty(), "{flag}");
    }
    // A refused argument before `--help` is an error first (argparse reads left to right).
    let os = Exits::default();
    let (mut out, mut err): (Vec<u8>, Vec<u8>) = (Vec::new(), Vec::new());
    read_command_line(
        &strings(&["g.exe", "--profile", "--help"]),
        &os,
        &mut out,
        &mut err,
    );
    assert_eq!(*os.0.lock().unwrap(), [2]);
    assert!(out.is_empty());
    // After `--` nothing is an option.
    let os = Exits::default();
    let got = read_command_line(
        &strings(&["g.exe", "--", "--help"]),
        &os,
        &mut Vec::new(),
        &mut Vec::new(),
    );
    assert!(got.is_some() && os.0.lock().unwrap().is_empty());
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

/// The command line opens the profile and starts Run; it never shows or minimizes the window:
/// `--start-minimized` is the show step's (01 S194, START-FLASH). Fails on the old code, which
/// minimized the window here, while Main.qml had already shown it.
#[test]
fn with_no_profile_given_the_last_profile_opens_and_enable_follows() {
    let dir = temp("last");
    let (config, _) = registered(&dir);
    config
        .set(
            "global",
            "internal",
            "last-profile",
            Value::Text("L.xml".to_owned()),
        )
        .unwrap();
    let hub = Sent::default();
    let mut window = Calls::default();
    let args = StartArgs {
        profile: None,
        enable: true,
        start_minimized: true,
    };
    process_cmd_args_after(
        gremlin_core::trace::global(),
        &args,
        &dir,
        &config,
        None,
        &hub,
        &mut window,
        Closed::Clear,
    )
    .unwrap();
    // The order is: the profile, then Run; nothing of the window's.
    assert_eq!(window.seen, ["last L.xml", "activate true"]);
    assert!(hub.all().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// 13 S137: in test mode the last profile outside the test home is not opened (a copied
/// configuration names the user's own profile); one inside it is. Fails on the old code, which
/// opened whatever `last-profile` named.
#[test]
fn a_last_profile_outside_the_test_home_is_not_opened() {
    let dir = temp("fence");
    let (config, folders) = registered(&dir);
    let folders = folders.with_test_home(dir.join("home"));
    let outside = dir.join("elsewhere").join("mine.xml").display().to_string();
    let inside = dir.join("home").join("test.xml").display().to_string();
    let set = |path: &str| {
        config
            .set(
                "global",
                "internal",
                "last-profile",
                Value::Text(path.to_owned()),
            )
            .unwrap();
    };
    let hub = Sent::default();
    set(&outside);
    let mut window = Calls::default();
    process_cmd_args_after(
        gremlin_core::trace::global(),
        &StartArgs::default(),
        &dir,
        &config,
        Some(&folders),
        &hub,
        &mut window,
        Closed::Clear,
    )
    .unwrap();
    assert!(window.seen.is_empty(), "{:?}", window.seen);
    set(&inside);
    let mut window = Calls::default();
    process_cmd_args_after(
        gremlin_core::trace::global(),
        &StartArgs::default(),
        &dir,
        &config,
        Some(&folders),
        &hub,
        &mut window,
        Closed::Clear,
    )
    .unwrap();
    assert_eq!(window.seen, [format!("last {inside}")]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn with_no_last_profile_nothing_opens() {
    let dir = temp("none");
    let (config, _) = registered(&dir);
    let hub = Sent::default();
    let mut window = Calls::default();
    process_cmd_args_after(
        gremlin_core::trace::global(),
        &StartArgs::default(),
        &dir,
        &config,
        None,
        &hub,
        &mut window,
        Closed::Clear,
    )
    .unwrap();
    assert!(window.seen.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_profile_path_is_read_from_the_launch_folder_and_opens_in_place_of_the_last_one() {
    let dir = temp("profile");
    let (config, _) = registered(&dir);
    config
        .set(
            "global",
            "internal",
            "last-profile",
            Value::Text("L.xml".to_owned()),
        )
        .unwrap();
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::write(dir.join("p.xml"), "<profile/>").unwrap();
    let hub = Sent::default();
    let mut window = Calls::default();
    let args = StartArgs {
        profile: Some("sub/../p.xml".to_owned()),
        ..StartArgs::default()
    };
    process_cmd_args_after(
        gremlin_core::trace::global(),
        &args,
        &dir,
        &config,
        None,
        &hub,
        &mut window,
        Closed::Clear,
    )
    .unwrap();
    assert_eq!(
        window.seen,
        [format!("load {}", dir.join("p.xml").display())]
    );
    assert!(hub.all().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_profile_that_is_not_there_says_so_and_the_last_profile_opens_instead() {
    let dir = temp("missing");
    let (config, _) = registered(&dir);
    config
        .set(
            "global",
            "internal",
            "last-profile",
            Value::Text("L.xml".to_owned()),
        )
        .unwrap();
    let hub = Sent::default();
    let mut window = Calls::default();
    let args = StartArgs {
        profile: Some("gone.xml".to_owned()),
        ..StartArgs::default()
    };
    process_cmd_args_after(
        gremlin_core::trace::global(),
        &args,
        &dir,
        &config,
        None,
        &hub,
        &mut window,
        Closed::Clear,
    )
    .unwrap();
    assert_eq!(window.seen, ["last L.xml"]);
    let path = dir.join("gone.xml").display().to_string();
    assert_eq!(
        hub.all(),
        vec![Notice::ShowError {
            message: "That profile wasn't found. Check the path and try again.".to_owned(),
            details: format!("{path}\n\nThe program opened the last profile you used instead."),
        }]
    );
    // With no last profile the new one stays open (04 Q16).
    config
        .set(
            "global",
            "internal",
            "last-profile",
            Value::Text(String::new()),
        )
        .unwrap();
    let hub = Sent::default();
    let mut window = Calls::default();
    process_cmd_args_after(
        gremlin_core::trace::global(),
        &args,
        &dir,
        &config,
        None,
        &hub,
        &mut window,
        Closed::Clear,
    )
    .unwrap();
    assert!(window.seen.is_empty());
    assert_eq!(
        hub.all(),
        vec![Notice::ShowError {
            message: "That profile wasn't found. Check the path and try again.".to_owned(),
            details: format!("{path}\n\nA new profile is open."),
        }]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// An error out of a command-line call ends the start, so the start ended with the
/// "could not start" box (`Class: text`) and the later steps never ran (fails on the old code,
/// which logged the failure and went on).
#[test]
fn a_failed_call_ends_the_start_and_skips_the_rest() {
    let dir = temp("failed");
    let (config, _) = registered(&dir);
    config
        .set(
            "global",
            "internal",
            "last-profile",
            Value::Text("L.xml".to_owned()),
        )
        .unwrap();
    let hub = Sent::default();
    let mut window = Calls {
        fail: Some("open_last_profile"),
        ..Calls::default()
    };
    let args = StartArgs {
        enable: true,
        start_minimized: true,
        ..StartArgs::default()
    };
    let error = process_cmd_args_after(
        gremlin_core::trace::global(),
        &args,
        &dir,
        &config,
        None,
        &hub,
        &mut window,
        Closed::Clear,
    )
    .unwrap_err();
    // The box's summary is the message alone; the kind of error is in the details.
    assert_eq!(error.summary, "boom");
    assert_eq!(
        error.details,
        "Start: open_last_profile failed (program error): boom"
    );
    // Run was not started.
    assert_eq!(window.seen, ["last L.xml"]);
    // The same for a later call.
    let mut window = Calls {
        fail: Some("activate_gremlin"),
        ..Calls::default()
    };
    assert!(process_cmd_args_after(
        gremlin_core::trace::global(),
        &args,
        &dir,
        &config,
        None,
        &hub,
        &mut window,
        Closed::Clear
    )
    .is_err());
    assert_eq!(window.seen, ["last L.xml", "activate true"]);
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
            Value::path(&wanted.display().to_string()),
        )
        .unwrap();
    let _ = folders.data_folder();
    let hub = Arc::new(Sent::default());
    announce_start_notices(&config, &folders, &(Arc::clone(&hub) as Arc<dyn NoticeHub>));
    let sent = hub.all();
    assert_eq!(sent.len(), 2, "{sent:?}");
    match (&sent[0], &sent[1]) {
        (
            Notice::ShowNotification { title: first, text },
            Notice::ShowNotification { title: second, .. },
        ) => {
            assert_eq!(first, "Settings Reset");
            assert!(text.starts_with("Your settings file couldn't be read"));
            assert_eq!(second, "Folder Not Found");
        }
        other => panic!("{other:?}"),
    }
    // Once: a second call has nothing to say.
    let again = Arc::new(Sent::default());
    announce_start_notices(
        &config,
        &folders,
        &(Arc::clone(&again) as Arc<dyn NoticeHub>),
    );
    assert!(again.all().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// "Settings Not Saved" is told the moment a write failed (`_tell_write_failure` emitted
/// `showNotification`), once per session. After the start the notice goes through the hub at
/// once (fails on the old code: `take_notices` was read only at start, so a failure later in
/// the session was never shown); a failure before the start waits for the start's hand-over.
#[test]
fn a_failed_settings_write_after_the_start_is_told_at_once_and_once() {
    let dir = temp("write-failed");
    let (config, folders) = registered(&dir);
    config.use_writer(Some(Arc::new(|_: &std::path::Path, _: &str| {
        Err(std::io::Error::other("disk full"))
    })));
    let hub = Arc::new(Sent::default());
    let as_hub = || Arc::clone(&hub) as Arc<dyn NoticeHub>;
    announce_start_notices(&config, &folders, &as_hub());
    assert!(hub.all().is_empty());
    assert!(config.save_now().is_err());
    assert!(config.save_now().is_err());
    assert_eq!(
        hub.all(),
        vec![Notice::ShowNotification {
            title: "Settings Not Saved".to_owned(),
            text: "configuration.json wasn't saved: it couldn't be written.".to_owned(),
        }]
    );
    let _ = std::fs::remove_dir_all(&dir);

    // Failed before the start: told by the start's hand-over, not twice.
    let dir = temp("write-failed-early");
    let (config, folders) = registered(&dir);
    config.use_writer(Some(Arc::new(|_: &std::path::Path, _: &str| {
        Err(std::io::Error::other("disk full"))
    })));
    assert!(config.save_now().is_err());
    let hub = Arc::new(Sent::default());
    announce_start_notices(&config, &folders, &(Arc::clone(&hub) as Arc<dyn NoticeHub>));
    assert_eq!(hub.all().len(), 1);
    assert!(config.save_now().is_err());
    assert_eq!(hub.all().len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn keep_tracing_on_survives_the_purge_and_turns_tracing_back_on() {
    let dir = temp("trace");
    let logs = dir.join("logs");
    std::fs::create_dir_all(&logs).unwrap();
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    // One session: Keep tracing on is selected and saved.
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
    restore_trace(&tracer, SystemClock.now(), Duration::ZERO);
    assert!(tracer.enabled());
    let _ = std::fs::remove_dir_all(&dir);
}

/// The Device Mapping Editor opens on the device it was last on, also after a restart (gripe
/// 74): registered only when the window opened, the start's purge took the setting.
#[test]
fn the_mapping_editors_last_device_survives_the_purge() {
    let dir = temp("last-device");
    let key = ("global", "internal", "device-map-last-device");
    let device = Value::Json(serde_json::json!({"name": "Throttle", "guid": "{T}"}));
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    {
        let (config, _) = registered(&dir);
        config.set(key.0, key.1, key.2, device.clone()).unwrap();
        config.save_if_dirty().expect("saved");
    }
    let (config, _) = registered(&dir);
    tidy_settings(&config, &Tracer::new(clock, None), "1.0.0").expect("tidied");
    assert_eq!(config.value(key.0, key.1, key.2).unwrap(), device);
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
    // The start order lives in `program.rs`; `after_main_loaded` (the command line, the update
    // check and the notices) is in `program/install.rs`.
    let program = [
        include_str!("../program.rs"),
        include_str!("../program/install.rs"),
    ]
    .concat();
    for call in [
        "start_steps::register_settings(",
        "start_steps::tidy_settings(",
        "start_steps::restore_trace(",
        "start_steps::apply_hidhide_on_start(",
        "start_steps::process_cmd_args_after(",
        "start_steps::convert_gate(",
        "start_steps::announce_start_notices(",
        "start_steps::read_command_line(",
        "runtime.announce_vjoy()",
        "invoke_json(updater, \"startup\"",
        "trace::init_global(",
    ] {
        assert!(program.contains(call), "{call}");
    }
    // The order in the start: settings, trace, HidHide; then the command line, the
    // update check and the notices.
    let at = |text: &str| program.find(text).unwrap_or_else(|| panic!("{text}"));
    assert!(at("start_steps::tidy_settings(") < at("start_steps::restore_trace("));
    assert!(at("start_steps::restore_trace(") < at("start_steps::apply_hidhide_on_start("));
    assert!(at("start_steps::process_cmd_args_after(") < at("invoke_json(updater, \"startup\""));
    assert!(at("invoke_json(updater, \"startup\"") < at("start_steps::announce_start_notices("));
    // The command line is read before Qt starts (argparse runs first at the start), a failed
    // call ends the start, and the vJoy notice comes right after the start notices and before
    // the window trace, the debug frame and the tray (the vJoy notice, then the
    // window trace, the debug frame and the tray).
    assert!(at("start_steps::read_command_line(") < at("QtApplication::create("));
    assert!(program.contains("self.after_main_loaded(&config, &notices, &start_args)"));
    let vjoy = at("runtime.announce_vjoy()");
    assert!(at("self.after_main_loaded(") < vjoy);
    assert!(vjoy < at("window_trace_attach("));
    assert!(vjoy < at("debug_frame_install("));
    assert!(vjoy < at("tray_wiring::make("));
    assert_eq!(program.matches("announce_vjoy()").count(), 1);
}

fn priorities(config: &Config) -> serde_json::Value {
    match config
        .value("action", "general", "action-priorities")
        .unwrap()
    {
        Value::Json(list) => list,
        other => panic!("not a list: {other:?}"),
    }
}

/// 05 S7, 01 S53: a first start (the stored list is the empty default) fills the Add Action
/// list with every action type, Map to vJoy, Macro and Response Curve first, all offered.
/// The old code never filled it ("0 of 0 offered").
#[test]
fn a_first_start_fills_the_add_action_list() {
    // The kinds, as the program's `main` installs them first.
    gremlin_actions::registry::install();
    let dir = temp("priorities-first");
    let (config, _) = registered(&dir);
    assert_eq!(priorities(&config), serde_json::json!([]));
    update_action_priorities(&config);
    let list = priorities(&config);
    let rows = list.as_array().unwrap();
    let names: Vec<&str> = rows.iter().map(|r| r[0].as_str().unwrap()).collect();
    assert_eq!(
        names[..4],
        ["Map to vJoy", "Macro", "Response Curve", "Axis Delta"]
    );
    assert_eq!(
        names.len(),
        gremlin_ui::options_window::default_order().len()
    );
    assert!(rows.iter().all(|r| r[1] == serde_json::json!(true)));
    let _ = std::fs::remove_dir_all(&dir);
}

/// 05 S7: the user's order and hidden choice are kept, a missing action type is added shown at
/// the end, and a name no action type has is dropped.
#[test]
fn a_later_start_keeps_the_users_list_adds_new_types_and_drops_gone_ones() {
    // The kinds, as the program's `main` installs them first.
    gremlin_actions::registry::install();
    let dir = temp("priorities-later");
    let (config, _) = registered(&dir);
    config
        .set(
            "action",
            "general",
            "action-priorities",
            Value::Json(serde_json::json!([
                ["Tempo", false],
                ["Gone Action", true],
                ["Macro", true]
            ])),
        )
        .unwrap();
    update_action_priorities(&config);
    let list = priorities(&config);
    let rows = list.as_array().unwrap();
    assert_eq!(rows[0], serde_json::json!(["Tempo", false]));
    assert_eq!(rows[1], serde_json::json!(["Macro", true]));
    assert!(!rows.iter().any(|r| r[0] == "Gone Action"));
    assert_eq!(rows[2], serde_json::json!(["Map to vJoy", true]));
    assert_eq!(
        rows.len(),
        gremlin_ui::options_window::default_order().len()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The fill is part of the program's start: `tidy_settings` (after `purge_unused`, before
/// `update_action_priorities`) makes it.
#[test]
fn tidying_the_settings_at_start_fills_the_list() {
    // The kinds, as the program's `main` installs them first.
    gremlin_actions::registry::install();
    let dir = temp("priorities-tidy");
    let (config, _) = registered(&dir);
    let tracer = Tracer::new(
        Arc::new(SystemClock) as Arc<dyn Clock>,
        Some(dir.join("logs")),
    );
    tidy_settings(&config, &tracer, "1.0.0").expect("tidied");
    assert!(!priorities(&config).as_array().unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A tracer whose settings are attached, with Keep tracing on and Startup selected as asked: the
/// state a start finds after `tidy_settings`.
fn start_tracer(tag: &str, keep_on: bool, startup: bool) -> (Tracer, PathBuf) {
    let dir = temp(tag);
    let logs = dir.join("logs");
    std::fs::create_dir_all(&logs).unwrap();
    let (config, _) = registered(&dir);
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let tracer = Tracer::new(clock, Some(logs));
    tidy_settings(&config, &tracer, "1.0.0").expect("tidied");
    tracer.set_keep_on(keep_on);
    tracer.set_response(Part::Startup, startup);
    (tracer, dir)
}

/// The Response Times lines written so far.
fn response_lines(tracer: &Tracer) -> Vec<String> {
    tracer
        .lines()
        .into_iter()
        .filter(|l| l.point == "RESPONSE")
        .map(|l| l.detail)
        .collect()
}

/// 01 S230 (setting 1 a): Startup and Keep tracing on selected: the settings step and the one
/// figure (`startup.before_logs`) are written once the logs are open. Fails on the old code,
/// where `restore_trace` took no start time, wrote no step and no figure (it does not compile
/// there: the new signature and `Part::Startup`).
#[test]
fn startup_and_keep_tracing_on_write_the_settings_step_and_the_one_figure() {
    let (tracer, dir) = start_tracer("figure", true, true);
    let began = SystemClock.now() - Duration::from_secs(3);
    restore_trace(&tracer, began, Duration::from_millis(42));
    assert!(tracer.enabled());
    let lines = response_lines(&tracer);
    assert!(
        lines.iter().any(|l| l == "settings read: 42 ms"),
        "{lines:?}"
    );
    let figure = lines
        .iter()
        .position(|l| l.contains("process start until the logs opened"))
        .unwrap_or_else(|| panic!("{lines:?}"));
    let settings = lines
        .iter()
        .position(|l| l.starts_with("settings read"))
        .unwrap();
    assert!(settings < figure, "{lines:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// 01 S230: with Startup cleared, or Keep tracing on cleared (tracing stays off), nothing is
/// kept: no figure, no settings step, and the later steps run their work and write nothing.
/// Fails on the old code: it does not compile there (`Part::Startup`).
#[test]
fn startup_or_keep_tracing_on_unticked_keeps_nothing() {
    for (tag, keep_on, startup) in [("no-tick", true, false), ("no-keep", false, true)] {
        let (tracer, dir) = start_tracer(tag, keep_on, startup);
        restore_trace(&tracer, SystemClock.now(), Duration::from_millis(7));
        let ran = startup_step(&tracer, "startup.qt_app", || 5);
        assert_eq!(ran, 5, "the work still runs");
        let step = StartStep::begin(&tracer);
        step.end(&tracer, "startup.qml_engine");
        assert_eq!(response_lines(&tracer), Vec::<String>::new(), "{tag}");
        assert_eq!(tracer.enabled(), keep_on, "{tag}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// 01 S230: the start steps are written one line each, in the order they ran, with their times,
/// whatever their length (the Response Times lines of a window open write slow steps only).
/// Fails on the old code: `startup_step` and `StartStep` do not exist.
#[test]
fn start_steps_are_written_in_order_with_their_times() {
    let (tracer, dir) = start_tracer("order", true, true);
    restore_trace(&tracer, SystemClock.now(), Duration::ZERO);
    startup_step(&tracer, "startup.qt_app", || {});
    let window = StartStep::begin(&tracer);
    startup_step(&tracer, "startup.qml_engine", || {});
    window.end(&tracer, "startup.main_window");
    startup_step(&tracer, "startup.services", || {});
    let lines = response_lines(&tracer);
    let at = |what: &str| {
        lines
            .iter()
            .position(|l| l.starts_with(what) && l.ends_with(" ms"))
            .unwrap_or_else(|| panic!("{what}: {lines:?}"))
    };
    // The main window's step ends after the engine step that ran inside it.
    assert!(at("Qt application made") < at("QML engine made"));
    assert!(at("QML engine made") < at("main window loaded"));
    assert!(at("main window loaded") < at("control API, OSC and plugins started"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// 01 S230: the command line's profile load and `--enable` are the `startup.profile` and
/// `startup.run` steps, written only while Startup is selected. Fails on the old code: the
/// command line wrote no start steps.
#[test]
fn the_command_lines_profile_and_run_are_start_steps() {
    for (startup, expected) in [(true, 2), (false, 0)] {
        let (tracer, dir) = start_tracer("cmd", true, startup);
        restore_trace(&tracer, SystemClock.now(), Duration::ZERO);
        let before = response_lines(&tracer).len();
        let (config, _) = registered(&dir);
        config
            .set(
                "global",
                "internal",
                "last-profile",
                Value::Text("L.xml".to_owned()),
            )
            .unwrap();
        let args = StartArgs {
            profile: None,
            enable: true,
            start_minimized: false,
        };
        let mut window = Calls::default();
        process_cmd_args_after(
            &tracer,
            &args,
            &dir,
            &config,
            None,
            &Sent::default(),
            &mut window,
            Closed::Clear,
        )
        .unwrap();
        assert_eq!(window.seen, ["last L.xml", "activate true"]);
        let lines = response_lines(&tracer);
        let steps = &lines[before..];
        assert_eq!(steps.len(), expected, "{steps:?}");
        if startup {
            assert!(steps[0].starts_with("profile loaded: "), "{steps:?}");
            assert!(steps[1].starts_with("Profile started: "), "{steps:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// 01 S230: the program places every step (the table of Response Times knows each id) in the
/// order the start runs them, and takes the process start before anything else. Fails on the old
/// code: no `startup.*` id is in the program or in the table.
#[test]
fn the_programs_start_places_each_startup_step_in_order() {
    let program = include_str!("../program.rs");
    let startup = include_str!("../startup.rs");
    let at = |text: &str| program.find(text).unwrap_or_else(|| panic!("{text}"));
    let ids = [
        "startup.settings",
        "startup.qt_app",
        "startup.devices",
        "startup.drivers",
        "startup.qml_engine",
        "startup.main_window",
        "startup.first_frame",
        "startup.profile",
        "startup.services",
        "startup.run",
        "startup.before_logs",
    ];
    for id in ids {
        assert!(
            gremlin_core::trace_response::step_of(id).is_some(),
            "{id} is not a Response Times step"
        );
    }
    // Written by `restore_trace` (settings, the figure), `process_cmd_args_after` (profile, run),
    // `startup::run` (services) and `build_app` (the rest).
    for id in [
        "startup.qt_app",
        "startup.qml_engine",
        "startup.main_window",
        "startup.first_frame",
    ] {
        assert!(program.contains(id), "{id}");
    }
    assert!(startup.contains("startup.services"));
    assert!(include_str!("../start_steps.rs").contains("\"startup.profile\""));
    assert!(include_str!("../start_steps.rs").contains("\"startup.run\""));
    assert!(at("startup.qt_app") < at("startup.qml_engine"));
    assert!(at("startup.qml_engine") < at("startup.main_window"));
    assert!(at("startup.main_window") < at("startup.first_frame"));
    // The settings time is read before the logs open and handed to `restore_trace`.
    assert!(at("settings_began") < at("start_steps::restore_trace("));
    assert!(program.contains("startup::process_entered(), settings_took"));
    // The process start is taken first in `program::run`.
    assert!(at("startup::process_entered();") < at("std::env::args()"));
}
