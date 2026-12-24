// SPDX-License-Identifier: GPL-3.0-only

//! The Running now sections (01 S254) over a real engine, with the call parts' reads given.

use std::sync::mpsc;

use gremlin_core::clock::{Clock, SystemClock};
use gremlin_os_win::diagnostics::RUNNING_SECTIONS;

use super::*;
use crate::program_screens::tests::world;

fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("diag_running_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn answer(value: Value) -> CallRead {
    Arc::new(move || Ok(value.clone()))
}

fn script(name: &str, path: &str, error: &str) -> ScriptView {
    ScriptView {
        path: path.to_owned(),
        name: name.to_owned(),
        load_error: error.to_owned(),
        starting: false,
        variables: Vec::new(),
    }
}

/// The call parts' answers as the calls give them, with a program path, a hidden device, an
/// address and a script file in them.
fn reads() -> CallReads {
    CallReads {
        state: answer(json!({
            "run": "stopped",
            "profile": "C:\\Profiles\\one.xml",
            "previous_exit": {"clean": true},
        })),
        stacks: answer(json!({
            "build_id": "ABCD1234",
            "threads": [
                {"name": "window", "os_id": 11, "frames": ["gremlin.exe+0x10"], "named": false},
                {"name": "input", "os_id": 12, "frames": [], "named": false},
            ],
            "wait_chain": ["window (0x0000000b): Mutex, Blocked -> Thread, Running"],
            "how_to_name": "Frames shown as module+0xoffset are not named.",
        })),
        hidhide: answer(json!({
            "installed": true,
            "cloak": {"driver": true, "saved": true},
            "programs": {"driver": ["C:\\Games\\DCS\\bin\\DCS.exe"], "saved": []},
            "hidden": {"driver": ["HID\\VID_044F&PID_B10A\\7&1234"], "saved": null},
        })),
        screens: answer(json!({"screens": [
            {"name": "DISPLAY1", "width": 5120, "height": 2160, "primary": true},
            {"name": "DISPLAY2", "width": 1920, "height": 1080, "primary": false},
        ]})),
        osc: answer(json!({
            "on": true,
            "listening": true,
            "addresses": ["192.168.1.5"],
            "senders_seen": [{"address": "192.168.1.9", "good": 3}],
            "send_targets": [],
        })),
        scripts: Arc::new(|| {
            Some(vec![
                script("Trim", "C:\\Scripts\\trim.py", ""),
                script("Broken", "C:\\Scripts\\broken.py", "SyntaxError: line 3"),
            ])
        }),
    }
}

/// 01 S254: with the program running, every section of the zip owner's list is read, each
/// once, so none says "Not read.": the threads from the engine, the state, the stack sample,
/// HidHide, the screens and the OSC check from the call parts' owners, and the scripts with
/// the plugins. Fails on the old code: the stack sample, HidHide, the screens and the OSC
/// check were never read (the file said "Not read." for each), no script was listed, and
/// there was no `RunningNow` or `CallReads` to give them (it doesn't compile there).
#[test]
fn the_diag_running_now_sections_are_the_zip_owners_and_each_comes_once() {
    let dir = folder("all");
    let engine = Engine::new(&dir).unwrap();
    let running = RunningNow {
        diagnostics: dir.join("diagnostics"),
        reads: reads(),
    };
    let got = running.sections(Some(&engine), &dir.join("logs"));
    let mut ids: Vec<&str> = got.iter().map(|s| s.id).collect();
    ids.sort_unstable();
    let mut known: Vec<&str> = RUNNING_SECTIONS.iter().map(|(id, _, _)| *id).collect();
    known.sort_unstable();
    assert_eq!(ids, known, "every section, each once");
    let of = |id: &str| got.iter().find(|s| s.id == id).expect(id);
    let full = |id: &str| {
        of(id)
            .full
            .clone()
            .unwrap_or_else(|why| panic!("{id}: {why}"))
    };
    assert!(full("state").contains("previous_exit"), "{}", full("state"));
    assert_eq!(of("state").short, "A profile is open; it isn't running.");
    assert!(full("threads").contains("input_queue"));
    assert!(of("threads").short.contains("input queue"));
    assert!(full("stacks").contains("ABCD1234") && full("stacks").contains("gremlin.exe+0x10"));
    assert_eq!(of("stacks").short, "2 threads sampled, 1 waiting");
    assert!(full("hidhide").contains("DCS.exe"));
    assert!(full("screens").contains("DISPLAY2"));
    assert_eq!(of("screens").short, "2 screens");
    assert!(full("osc").contains("192.168.1.9"));
    let plugins = full("plugins");
    assert!(
        plugins.contains("Trim (C:\\Scripts\\trim.py): loaded"),
        "{plugins}"
    );
    assert!(
        plugins.contains("Broken (C:\\Scripts\\broken.py): didn't load: SyntaxError: line 3"),
        "{plugins}"
    );
    assert!(
        of("plugins").short.contains("2 scripts, 1 didn't load"),
        "{}",
        of("plugins").short
    );
    drop(engine);
    let _ = std::fs::remove_dir_all(&dir);
}

/// 01 S236, S254: the short text, written when the part a section needs isn't selected, holds
/// counts only: no program path or hidden device (Settings), no address (Settings), no script
/// and no open profile's name or path (The open profile: the State section says only that a
/// profile is open and whether it is running, the user's answer 2 a). A call part that can't
/// answer gives why and no short text. Fails on the old code: these sections and their short
/// texts didn't exist, and the State section's short text was its Run only.
#[test]
fn the_short_texts_count_and_never_name_the_details() {
    let dir = folder("short");
    let mut reads = reads();
    reads.screens = Arc::new(|| Err("The screens aren't read yet.".to_owned()));
    let running = RunningNow {
        diagnostics: dir.join("diagnostics"),
        reads,
    };
    let engine = Engine::new(&dir).unwrap();
    let got = running.sections(Some(&engine), &dir);
    let of = |id: &str| got.iter().find(|s| s.id == id).expect(id);
    assert_eq!(
        of("hidhide").short,
        "installed, cloak on, 1 program, 1 hidden device"
    );
    assert_eq!(
        of("osc").short,
        "OSC on, listening, 1 sender seen, 0 send targets"
    );
    for id in ["state", "hidhide", "osc", "plugins"] {
        let short = &of(id).short;
        for detail in [
            "DCS", "VID_044F", "192.168", "trim.py", "Broken", "one.xml", "Profiles",
        ] {
            assert!(!short.contains(detail), "{id}: {short}");
        }
    }
    let run = |state: Value| {
        let running = RunningNow {
            diagnostics: dir.join("diagnostics"),
            reads: CallReads {
                state: answer(state),
                ..self::reads()
            },
        };
        let got = running.sections(Some(&engine), &dir);
        got.into_iter().find(|s| s.id == "state").unwrap().short
    };
    assert_eq!(
        run(json!({"run": "running", "profile": "C:\\Profiles\\one.xml"})),
        "A profile is open; it is running."
    );
    assert_eq!(
        run(json!({"run": "starting", "profile": ""})),
        "A profile is open; it is starting."
    );
    assert_eq!(
        run(json!({"run": null, "profile": ""})),
        "A profile is open; whether it is running isn't known."
    );
    assert_eq!(
        of("screens").full,
        Err("The screens aren't read yet.".to_owned())
    );
    assert!(of("screens").short.is_empty());
    drop(engine);
    let _ = std::fs::remove_dir_all(&dir);
}

fn parsed(section: &RunningSection) -> Value {
    let text = section
        .full
        .as_ref()
        .unwrap_or_else(|why| panic!("{}: {why}", section.id));
    serde_json::from_str(text).unwrap()
}

/// 01 S254 (REVIEW-DIAG2 7): the program's own reads over a test-mode program, whose HidHide
/// driver is the test-mode fake inside the real watch's lock: the `state` answer with the
/// engine's part (no main window in a test, so `window_error` says why the window's fields
/// are missing and the engine's own stay),
/// a stack sample of this process, `hidhide.state` over that driver, and the screens and the
/// OSC check from their owners or why not. Fails on the old code: `CallReads::program` had no
/// state read and no HidHide wiring (it doesn't compile there); a closure that reads the wrong
/// owner fails an assertion here.
#[test]
fn the_programs_own_reads_answer_each_section_in_test_mode() {
    let w = world("diag-running-program");
    // The OSC check reads the source `osc.diagnose` registers, as the program registers it.
    let api = gremlin_core::control::ControlApi::new(Arc::new(SystemClock), || true, "test");
    crate::shell::osc_diag_calls::register(&api, Arc::new(QuietOsc), true);
    let engine = Arc::clone(w.runtime.engine().unwrap());
    let wiring = crate::tester_wiring::tests::inert(&w.dir, &w.config, &w.clock);
    let reads = CallReads::program(
        Arc::downgrade(&engine),
        Arc::clone(&w.config) as _,
        true,
        Some(wiring),
    );
    let running = RunningNow {
        diagnostics: w.dir.join("diagnostics"),
        reads,
    };
    let got = running.sections(Some(&engine), &w.dir.join("logs"));
    let of = |id: &str| got.iter().find(|s| s.id == id).expect(id);
    let state = parsed(of("state"));
    assert_eq!(
        state["api_version"],
        engine.state()["api_version"],
        "{state}"
    );
    assert!(state.get("previous_exit").is_some(), "{state}");
    // No main window in a test (no test stores a main window's address, REVIEW-DIAG4 5): the
    // engine's own profile and Run stay (REVIEW-DIAG3 3), and `unsaved` is not known.
    assert_eq!(
        state["window_error"], "The main window isn't built yet.",
        "{state}"
    );
    assert!(state["unsaved"].is_null(), "{state}");
    assert_eq!(state["profile"], engine.state()["profile"], "{state}");
    assert_eq!(state["run"], "stopped", "{state}");
    assert_eq!(of("state").short, "A profile is open; it isn't running.");
    let stacks = parsed(of("stacks"));
    assert!(stacks["build_id"].is_string(), "{stacks}");
    assert!(count(&stacks["threads"]) > 0, "{stacks}");
    let hidhide = parsed(of("hidhide"));
    assert_eq!(hidhide["test_mode_fake"], true, "{hidhide}");
    assert_eq!(hidhide["installed"], true, "{hidhide}");
    assert!(of("hidhide").short.starts_with("installed, cloak "));
    // Nothing registers the facts `screens` section in a test.
    assert_eq!(
        of("screens").full,
        Err("The screens aren't read yet.".to_owned())
    );
    // `osc.diagnose` was registered above, so the OSC check is read (another test may register
    // its own source after; every source answers the call's fields).
    let osc = parsed(of("osc"));
    for field in ["on", "port", "listening", "senders_seen", "send_targets"] {
        assert!(osc.get(field).is_some(), "{field}: {osc}");
    }
    assert!(of("osc").short.starts_with("OSC "), "{}", of("osc").short);
    drop(running);
    w.finish();
}

/// An OSC listener on this PC's loopback with nobody sending (`osc.diagnose`'s source).
struct QuietOsc;

impl crate::osc_diagnose::OscDiagSource for QuietOsc {
    fn settings(&self) -> gremlin_os_win::osc_net::OscServerSettings {
        gremlin_os_win::osc_net::OscServerSettings {
            enabled: true,
            port: 8000,
            ..Default::default()
        }
    }
    fn info(&self) -> gremlin_os_win::osc_manager::ListenInfo {
        gremlin_os_win::osc_manager::ListenInfo {
            state: gremlin_os_win::osc_manager::ListenState::Listening,
            host: "127.0.0.1".to_owned(),
            port: 8000,
            reason: String::new(),
        }
    }
    fn senders(&self) -> Vec<gremlin_os_win::osc_traffic::SenderCount> {
        Vec::new()
    }
    fn targets(&self) -> Vec<gremlin_os_win::osc_net::OscTarget> {
        Vec::new()
    }
    fn port_owner(&self, _port: u16) -> Option<String> {
        None
    }
    fn addresses(&self) -> Vec<String> {
        vec!["127.0.0.1".to_owned()]
    }
    fn firewall_rule(&self) -> Option<bool> {
        Some(true)
    }
    fn probe(&self, _target: std::net::SocketAddr) -> crate::osc_diagnose::Probe {
        crate::osc_diagnose::Probe {
            replied: false,
            ms: 0,
        }
    }
}

/// 01 S254 (TC-7): what the sections that need no call part say, read from their owners: the
/// Memory section is `perf.memory`'s read under its heading; the previous run's section counts
/// the crash dumps in the logs folder and the panic lines of system.log and lists them; Health,
/// which no test installs (a test's count is never the process's), says why it wasn't read.
/// Before this test these sections were only required to be there.
#[test]
fn the_running_now_sections_say_what_they_read() {
    let dir = folder("say");
    let logs = dir.join("logs");
    std::fs::create_dir_all(&logs).unwrap();
    for dump in ["crash-20261223-101500.dmp", "crash-20261223-101500-2.dmp"] {
        std::fs::write(logs.join(dump), b"MDMP").unwrap();
    }
    std::fs::write(
        logs.join("system.log"),
        "2026-12-23 10:14:00.001 INFO system: Started\n\
         2026-12-23 10:15:00.120 ERROR system: Panic on thread 'input': first\n\
         2026-12-23 10:15:01.450 ERROR system: Panic on thread 'window': second\n",
    )
    .unwrap();
    let running = RunningNow {
        diagnostics: dir.join("diagnostics"),
        reads: reads(),
    };
    let got = running.sections(None, &logs);
    let of = |id: &str| got.iter().find(|s| s.id == id).expect(id);

    let memory = of("memory").full.clone().unwrap();
    assert!(
        memory.starts_with("Memory (read when the zip was saved, as perf.memory answers it):"),
        "{memory}"
    );
    assert!(memory.contains("\"process\""), "{memory}");
    let lines: usize = of("memory")
        .short
        .strip_suffix(" lines")
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("{}", of("memory").short));
    assert!(lines > 1, "{}", of("memory").short);

    assert_eq!(of("last-run").short, "2 crash dumps, 2 panics");
    let last = parsed(of("last-run"));
    let dumps: Vec<&str> = last["crashes"]["dumps"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|d| d["file"].as_str())
        .collect();
    assert!(
        dumps.contains(&"crash-20261223-101500.dmp")
            && dumps.contains(&"crash-20261223-101500-2.dmp"),
        "{last}"
    );
    let panics = last["crashes"]["panics"].as_array().unwrap();
    assert_eq!(panics.len(), 2, "{last}");
    assert!(
        panics[0].as_str().unwrap().ends_with("second"),
        "newest first: {last}"
    );
    assert!(last.get("previous_exit").is_some(), "{last}");

    assert_eq!(
        of("health").full,
        Err("Health isn't installed yet.".to_owned())
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// 01 S254 (REVIEW-DIAG2 5): the Running now file may be read on any thread, so HidHide waits
/// for the program's own HidHide check only a moment: while a check of the watch holds the
/// driver the section says "HidHide was busy, so it wasn't read." well inside the call's 2 s
/// wait, and reads the driver once the check is done. Fails on the old code: the read waited
/// the call's full 2 s and gave the call's busy text.
#[test]
fn a_held_hidhide_check_gives_busy_without_the_calls_wait() {
    let w = world("diag-running-hidhide");
    let engine = Arc::clone(w.runtime.engine().unwrap());
    let wiring = crate::tester_wiring::tests::inert(&w.dir, &w.config, &w.clock);
    let watch = wiring.watch.clone();
    let reads = CallReads::program(
        Arc::downgrade(&engine),
        Arc::clone(&w.config) as _,
        true,
        Some(wiring),
    );
    let (held, is_held) = mpsc::channel();
    let (free, freed) = mpsc::channel::<()>();
    let holder = std::thread::spawn(move || {
        watch.while_idle(std::time::Duration::from_secs(10), || {
            held.send(()).unwrap();
            let _ = freed.recv_timeout(std::time::Duration::from_secs(10));
        })
    });
    is_held
        .recv_timeout(std::time::Duration::from_secs(5))
        .unwrap();
    let clock = SystemClock;
    let began = clock.monotonic();
    let busy = (reads.hidhide)();
    let took = clock.monotonic().saturating_sub(began);
    free.send(()).unwrap();
    assert!(holder.join().unwrap().is_some());
    assert_eq!(busy, Err(device_calls::RUNNING_NOW_BUSY.to_owned()));
    assert!(took < std::time::Duration::from_secs(1), "{took:?}");
    let read = (reads.hidhide)().unwrap();
    assert_eq!(read["installed"], true, "{read}");
    w.finish();
}

/// 01 S254 (REVIEW-DIAG2 12): the screens section gives the facts reader's own reason when it
/// fails (its hop to the window's thread timed out), says the screens aren't read yet while
/// nobody registered the section, and leaves out the window titles. (The old code gave the
/// same; this pins it now that the read is named.)
#[test]
fn the_screens_section_keeps_the_readers_reason() {
    let facts = Facts::default();
    assert_eq!(
        screens_read(&facts),
        Err("The screens aren't read yet.".to_owned())
    );
    facts.register(
        "screens",
        Arc::new(|| Err("screens: Qt's main thread did not answer in time".to_owned())),
    );
    assert_eq!(
        screens_read(&facts),
        Err("screens: Qt's main thread did not answer in time".to_owned())
    );
    let facts = Facts::default();
    facts.register(
        "screens",
        Arc::new(|| Ok(json!([{"name": "DISPLAY1", "windows": ["Private title"]}]))),
    );
    assert_eq!(screens_read(&facts), Ok(json!([{"name": "DISPLAY1"}])));
}

/// 01 S254: the Memory section keeps the memory read's lines, one line each, as state.txt
/// writes them. Fails on the old code: the lines were joined with no line end, so the section
/// was one long line.
#[test]
fn the_memory_section_keeps_its_lines() {
    let tracer = gremlin_core::trace::global();
    let section = memory(tracer);
    let full = section.full.expect("the memory read");
    let lines: Vec<&str> = full.lines().collect();
    assert!(lines.len() > 1, "{full}");
    assert_eq!(
        lines[0],
        "Memory (read when the zip was saved, as perf.memory answers it):"
    );
    assert!(full.ends_with('\n'), "{full}");
    assert_eq!(section.short, format!("{} lines", lines.len()));
}

/// 01 S254 (TC-7): the Health section over findings that were read: the count, then one line
/// per binding with each finding's check and why; none read is "0 bindings", and a failed read
/// keeps its reason. Fails on the old code: the section was made only from the program's own
/// Health, which no test installs, so the path with findings had no test (`health_section` did
/// not exist).
#[test]
fn the_health_section_lists_each_binding_with_its_findings() {
    let finding = |check: &'static str, why: &str| Finding {
        check,
        why: why.to_owned(),
        fix: "",
    };
    let found = health_section(Ok(vec![(
        "Stick / Default / Button 1 (Remap)".to_owned(),
        vec![
            finding("missing-target", "vJoy 2 isn't there"),
            finding("unbound", "no output"),
        ],
    )]));
    assert_eq!(found.id, "health");
    assert_eq!(
        found.full,
        Ok(
            "1 binding\nStick / Default / Button 1 (Remap): missing-target: vJoy 2 isn't there; \
             unbound: no output\n"
                .to_owned()
        )
    );
    assert_eq!(found.short, "1 binding with findings");
    let none = health_section(Ok(Vec::new()));
    assert_eq!(none.full, Ok("0 bindings\n".to_owned()));
    assert_eq!(none.short, "0 bindings with findings");
    let failed = health_section(Err("Health isn't installed yet.".to_owned()));
    assert_eq!(failed.full, Err("Health isn't installed yet.".to_owned()));
    assert_eq!(failed.short, "0 bindings with findings");
}
