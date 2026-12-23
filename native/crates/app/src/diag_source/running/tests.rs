// SPDX-License-Identifier: GPL-3.0-only

//! The Running now sections (01 S254) over a real engine, with the call parts' reads given.

use super::*;
use gremlin_os_win::diagnostics::RUNNING_SECTIONS;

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
/// once, so none says "Not read.": the state and threads from the engine, the stack sample,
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
    assert!(
        of("state").short.starts_with("Run: "),
        "{}",
        of("state").short
    );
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
/// (The open profile). A call part that can't answer gives why and no short text. Fails on the
/// old code: these sections and their short texts didn't exist.
#[test]
fn the_short_texts_count_and_never_name_the_details() {
    let dir = folder("short");
    let mut reads = reads();
    reads.screens = Arc::new(|| Err("The screens aren't read yet.".to_owned()));
    let running = RunningNow {
        diagnostics: dir.join("diagnostics"),
        reads,
    };
    let got = running.sections(None, &dir);
    let of = |id: &str| got.iter().find(|s| s.id == id).expect(id);
    assert_eq!(
        of("hidhide").short,
        "installed, cloak on, 1 program, 1 hidden device"
    );
    assert_eq!(
        of("osc").short,
        "OSC on, listening, 1 sender seen, 0 send targets"
    );
    for id in ["hidhide", "osc", "plugins"] {
        let short = &of(id).short;
        for detail in ["DCS", "VID_044F", "192.168", "trim.py", "Broken"] {
            assert!(!short.contains(detail), "{id}: {short}");
        }
    }
    assert_eq!(
        of("screens").full,
        Err("The screens aren't read yet.".to_owned())
    );
    assert!(of("screens").short.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}
