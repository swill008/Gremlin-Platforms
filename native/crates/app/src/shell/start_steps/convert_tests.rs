// SPDX-License-Identifier: GPL-3.0-only

//! The update gate of the start (16 S277, S280-S282, S305; 01 S263-S268) and the Add Action list's
//! names (05 S7), over a fake converter, a recording window and a recording hub. Every test fails
//! on the old code: there is no gate (`convert_gate`, `Closed`, `process_cmd_args_after` are new).

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_core::config::{Config, Value};
use gremlin_core::data_folder::DataFolders;
use gremlin_core::error::OLD_LAYOUT_SENTENCE;
use gremlin_core::notices::{Delivery, Handler, Notice, NoticeHub, Origin, SubscriptionId, Topic};
use gremlin_core::trace::Tracer;

use super::*;

type Log = Arc<Mutex<Vec<String>>>;

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("start-convert-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Every notice sent.
#[derive(Default)]
struct Hub(Mutex<Vec<Notice>>);

impl NoticeHub for Hub {
    fn subscribe(&self, _: Topic, _: Delivery, _: Handler) -> SubscriptionId {
        SubscriptionId(0)
    }
    fn unsubscribe(&self, _: SubscriptionId) {}
    fn send(&self, notice: Notice, _: Origin) {
        self.0.lock().unwrap().push(notice);
    }
}

/// The main window's calls, into the shared log; `old_file` names the path whose load answers
/// with the old-layout sentence.
struct Window {
    log: Log,
    old_file: Option<String>,
}

impl StartWindow for Window {
    fn load_profile(&mut self, path: &str) -> Result<(), CallFailed> {
        self.log.lock().unwrap().push(format!("load {path}"));
        if self.old_file.as_deref() == Some(path) {
            return Err(CallFailed {
                call: "load_profile".to_owned(),
                what: "failed".to_owned(),
                message: OLD_LAYOUT_SENTENCE.to_owned(),
            });
        }
        Ok(())
    }
    fn open_last_profile(&mut self, path: &str) -> Result<(), CallFailed> {
        self.log.lock().unwrap().push(format!("last {path}"));
        Ok(())
    }
    fn activate_gremlin(&mut self, activate: bool) -> Result<(), CallFailed> {
        self.log
            .lock()
            .unwrap()
            .push(format!("activate {activate}"));
        Ok(())
    }
}

/// The converter: whether files wait, what the gate asked, and the start it holds.
struct Converter {
    files: bool,
    log: Log,
    held: Arc<Mutex<Option<Box<dyn FnOnce(Closed) + Send>>>>,
}

impl StartConvert for Converter {
    fn files_to_update(&mut self) -> bool {
        self.log.lock().unwrap().push("scan".to_owned());
        self.files
    }
    fn open_window(&mut self, then: Box<dyn FnOnce(Closed) + Send>) {
        self.log.lock().unwrap().push("open window".to_owned());
        *self.held.lock().unwrap() = Some(then);
    }
    fn wait_for_main_window(&mut self, then: Box<dyn FnOnce(Closed) + Send>) {
        self.log
            .lock()
            .unwrap()
            .push("wait, tip: Your files need updating.".to_owned());
        *self.held.lock().unwrap() = Some(then);
    }
}

struct Start {
    dir: PathBuf,
    config: Arc<Config>,
    log: Log,
    hub: Arc<Hub>,
    held: Arc<Mutex<Option<Box<dyn FnOnce(Closed) + Send>>>>,
    late: Arc<Mutex<Vec<String>>>,
}

fn start(tag: &str, last: &str) -> Start {
    let dir = temp(tag);
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let config = Arc::new(Config::open(dir.join("configuration.json"), clock));
    let folders = DataFolders::new(dir.join("home"), Some(Arc::clone(&config)));
    register_settings(&config, &folders).expect("registered");
    config
        .set(
            "global",
            "internal",
            "last-profile",
            Value::Text(last.to_owned()),
        )
        .unwrap();
    Start {
        dir,
        config,
        log: Log::default(),
        hub: Arc::new(Hub::default()),
        held: Arc::default(),
        late: Arc::default(),
    }
}

impl Start {
    /// The program's start: the gate, with the command line as what follows it.
    fn go(&self, args: &StartArgs, files: bool, old_file: Option<&str>) {
        let mut converter = Converter {
            files,
            log: Arc::clone(&self.log),
            held: Arc::clone(&self.held),
        };
        let then: Then = {
            let (args, dir) = (args.clone(), self.dir.clone());
            let (config, hub, log) = (
                Arc::clone(&self.config),
                Arc::clone(&self.hub),
                Arc::clone(&self.log),
            );
            let old_file = old_file.map(str::to_owned);
            Box::new(move |closed| {
                let mut window = Window { log, old_file };
                process_cmd_args_after(
                    &Tracer::new(Arc::new(SystemClock) as Arc<dyn Clock>, None),
                    &args,
                    &dir,
                    &config,
                    None,
                    hub.as_ref(),
                    &mut window,
                    closed,
                )
            })
        };
        let late = Arc::clone(&self.late);
        convert_gate(args, &mut converter, then, move |e| {
            late.lock().unwrap().push(e.summary);
        })
        .expect("the gate");
    }

    /// The window closes.
    fn close(&self, closed: Closed) {
        let held = self.held.lock().unwrap().take().expect("a held start");
        held(closed);
    }

    fn log(&self) -> Vec<String> {
        self.log.lock().unwrap().clone()
    }

    fn last_profile(&self) -> Value {
        self.config
            .value("global", "internal", "last-profile")
            .unwrap()
    }
}

/// 16 S277, 01 S263: with a file in the old layout the window opens first; the last profile opens
/// only when the window has closed after a conversion.
#[test]
fn old_profile_in_the_test_home_shows_the_window_before_the_last_profile_opens() {
    let s = start("order", "L.xml");
    s.go(&StartArgs::default(), true, None);
    assert_eq!(
        s.log(),
        ["scan", "open window"],
        "no profile opens while the window is up"
    );
    s.close(Closed::Done);
    assert_eq!(s.log(), ["scan", "open window", "last L.xml"]);
    let _ = std::fs::remove_dir_all(&s.dir);
}

/// 16 S277: nothing to update: no window, and the command line runs at once as before.
#[test]
fn no_old_file_means_no_window_and_the_start_goes_on_at_once() {
    let s = start("clear", "L.xml");
    s.go(&StartArgs::default(), false, None);
    assert_eq!(s.log(), ["scan", "last L.xml"]);
    assert!(s.held.lock().unwrap().is_none());
    let _ = std::fs::remove_dir_all(&s.dir);
}

/// 01 S266, 16 S282: Not Now starts with a new empty profile: the last profile is not opened, no
/// Forget It question or error follows, the last-profile setting stays, and the window comes back
/// at the next start. `--enable` still runs (the empty profile).
#[test]
fn not_now_starts_with_a_new_empty_profile_and_no_forget_it() {
    let s = start("notnow", "L.xml");
    let args = StartArgs {
        enable: true,
        ..StartArgs::default()
    };
    s.go(&args, true, None);
    s.close(Closed::NotNow);
    assert_eq!(s.log(), ["scan", "open window", "activate true"]);
    assert!(
        s.hub.0.lock().unwrap().is_empty(),
        "no Forget It, no notice"
    );
    assert_eq!(s.last_profile(), Value::Text("L.xml".to_owned()));
    assert!(s.late.lock().unwrap().is_empty());
    // The next start: the files are still there, so the window is asked for again.
    s.go(&StartArgs::default(), true, None);
    assert_eq!(s.log().iter().filter(|l| *l == "open window").count(), 2);
    let _ = std::fs::remove_dir_all(&s.dir);
}

/// 01 S264, 16 S281: a start in the tray or minimized does not open the window: the tip says the
/// files need updating, no profile opens, and when the window has been opened and closed the
/// start goes on.
#[test]
fn a_tray_start_waits_and_sets_the_tooltip() {
    let s = start("tray", "L.xml");
    let args = StartArgs {
        start_minimized: true,
        ..StartArgs::default()
    };
    s.go(&args, true, None);
    assert_eq!(s.log(), ["scan", "wait, tip: Your files need updating."]);
    assert!(!s.log().contains(&"open window".to_owned()));
    s.close(Closed::Done);
    assert_eq!(s.log().last().unwrap(), "last L.xml");
    let _ = std::fs::remove_dir_all(&s.dir);
}

/// 16 S305, 01 S267: `--profile` with a file in the old layout never opens the window; the
/// program starts with a new empty profile (the last profile is not opened instead) and `--enable`
/// still runs. Fails on the old code: the failed load ended the start.
#[test]
fn a_profile_flag_with_an_old_file_starts_with_an_empty_profile() {
    let s = start("flag", "L.xml");
    let file = s.dir.join("old.xml");
    std::fs::write(&file, "<profile/>").unwrap();
    let path = file.display().to_string();
    let args = StartArgs {
        profile: Some(path.clone()),
        enable: true,
        ..StartArgs::default()
    };
    s.go(&args, false, Some(&path));
    assert_eq!(
        s.log(),
        [
            "scan".to_owned(),
            format!("load {path}"),
            "activate true".to_owned()
        ]
    );
    assert!(!s.log().iter().any(|l| l == "open window"));
    let _ = std::fs::remove_dir_all(&s.dir);
}

/// A failure of the held start (it can't end the start any more) goes to the late-error handler.
#[test]
fn a_late_failure_of_the_held_start_is_reported() {
    struct Failing;
    impl StartWindow for Failing {
        fn load_profile(&mut self, _: &str) -> Result<(), CallFailed> {
            Ok(())
        }
        fn open_last_profile(&mut self, _: &str) -> Result<(), CallFailed> {
            Err(CallFailed {
                call: "open_last_profile".to_owned(),
                what: "internal".to_owned(),
                message: "boom".to_owned(),
            })
        }
        fn activate_gremlin(&mut self, _: bool) -> Result<(), CallFailed> {
            Ok(())
        }
    }
    let s = start("late", "L.xml");
    let mut converter = Converter {
        files: true,
        log: Arc::clone(&s.log),
        held: Arc::clone(&s.held),
    };
    let (config, dir, hub) = (Arc::clone(&s.config), s.dir.clone(), Arc::clone(&s.hub));
    let then: Then = Box::new(move |closed| {
        process_cmd_args_after(
            &Tracer::new(Arc::new(SystemClock) as Arc<dyn Clock>, None),
            &StartArgs::default(),
            &dir,
            &config,
            None,
            hub.as_ref(),
            &mut Failing,
            closed,
        )
    });
    let late = Arc::clone(&s.late);
    convert_gate(&StartArgs::default(), &mut converter, then, move |e| {
        late.lock().unwrap().push(e.summary);
    })
    .unwrap();
    s.close(Closed::Done);
    assert_eq!(s.late.lock().unwrap().clone(), ["boom"]);
    let _ = std::fs::remove_dir_all(&s.dir);
}

/// 05 S7: the option `action-priorities` keeps the SHOWN names ("Map to vJoy"), never the tags
/// the registry's `offered_order()` lists; a list from before Wait gets "Wait" added at its end,
/// and every stored row keeps its place and choice. Fails on the old code: it read
/// `plugin_table`, which the registry replaces.
#[test]
fn update_action_priorities_keeps_shown_names_and_adds_wait_at_the_end() {
    gremlin_actions::registry::install();
    let dir = temp("priorities");
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let config = Arc::new(Config::open(dir.join("configuration.json"), clock));
    let folders = DataFolders::new(dir.join("home"), Some(Arc::clone(&config)));
    register_settings(&config, &folders).expect("registered");
    let shown: Vec<String> = gremlin_core::action_registry::all()
        .iter()
        .map(|d| d.name.to_owned())
        .collect();
    let before: Vec<serde_json::Value> = shown
        .iter()
        .filter(|n| *n != "Wait")
        .enumerate()
        .map(|(i, n)| serde_json::json!([n, i % 2 == 0]))
        .collect();
    config
        .set(
            "action",
            "general",
            "action-priorities",
            Value::Json(serde_json::Value::Array(before.clone())),
        )
        .unwrap();
    update_action_priorities(&config);
    let Ok(Value::Json(serde_json::Value::Array(rows))) =
        config.value("action", "general", "action-priorities")
    else {
        panic!("not a list");
    };
    assert_eq!(rows[..before.len()], before[..], "the stored rows are kept");
    assert_eq!(rows.last().unwrap(), &serde_json::json!(["Wait", true]));
    assert_eq!(rows.len(), shown.len());
    assert!(
        rows.iter()
            .all(|r| shown.contains(&r[0].as_str().unwrap().to_owned())),
        "every row is a shown name"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The start's call sites: the gate is called, and the command line, the update check and the
/// once-only messages are what it holds (01 S268), in that order; the ungated `process_cmd_args`
/// is not called from the program's start.
#[test]
fn the_programs_start_runs_everything_after_the_gate() {
    let install = include_str!("../program/install.rs");
    let at = |text: &str| install.find(text).unwrap_or_else(|| panic!("{text}"));
    assert!(!install.contains("start_steps::process_cmd_args("));
    assert!(at("start_steps::process_cmd_args_after(") < at("invoke_json(updater, \"startup\""));
    assert!(at("invoke_json(updater, \"startup\"") < at("start_steps::announce_start_notices("));
    assert!(at("start_steps::announce_start_notices(") < at("start_steps::convert_gate("));
    assert_eq!(install.matches("start_steps::convert_gate(").count(), 1);
}
