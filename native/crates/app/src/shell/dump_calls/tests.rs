// SPDX-License-Identifier: GPL-3.0-only

//! `program.stacks` and `program.dump` (13 S154, S156) over a fake [`Source`]. Every case
//! fails on the old code (and does not compile on it): neither call was registered
//! (`unknown_call`) and `dump_calls` did not exist. The frame-naming cases (S154, symbol files)
//! also fail on the code before it, where they do not compile (`Source` had no `frame_names`),
//! no frame was named and `named` meant only that the thread had a name.

use std::path::Path;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Mutex;
use std::time::Duration;

use gremlin_core::clock::SystemClock;

use super::*;

/// A source with fixed threads; `gate` makes `threads()` announce itself and wait to be let go.
struct Fake {
    threads: Vec<ThreadStack>,
    written: Mutex<Vec<std::path::PathBuf>>,
    fail: bool,
    entered: Mutex<Option<Sender<()>>>,
    release: Mutex<Option<Receiver<()>>>,
    /// What a test build's lock records say (01 S243); empty like a release build's.
    lock_waits: Vec<String>,
    /// Frame -> its name from the symbol files (S154); empty like a folder with no .pdb.
    names: HashMap<String, String>,
    /// Each `frame_names` call's frames, in order.
    asked: Mutex<Vec<Vec<String>>>,
}

impl Fake {
    fn new(threads: Vec<ThreadStack>) -> Fake {
        Fake {
            threads,
            written: Mutex::new(Vec::new()),
            fail: false,
            entered: Mutex::new(None),
            release: Mutex::new(None),
            lock_waits: Vec::new(),
            names: HashMap::new(),
            asked: Mutex::new(Vec::new()),
        }
    }
}

impl Source for Fake {
    fn build_id(&self) -> String {
        "ABCD1234".to_owned()
    }

    fn threads(&self) -> Vec<ThreadStack> {
        let entered = self.entered.lock().unwrap().take();
        if let Some(entered) = entered {
            entered.send(()).unwrap();
            let release = self.release.lock().unwrap().take().unwrap();
            release.recv_timeout(Duration::from_secs(10)).unwrap();
        }
        self.threads.clone()
    }

    fn wait_chain(&self, threads: &[ThreadStack]) -> Vec<String> {
        threads
            .iter()
            .filter(|t| t.name.as_deref() == Some("window"))
            .map(|t| {
                format!(
                    "window (0x{:08x}): Mutex, Blocked -> Thread, Running",
                    t.os_id
                )
            })
            .collect()
    }

    fn lock_waits(&self) -> Vec<String> {
        self.lock_waits.clone()
    }

    fn frame_names(&self, frames: &[&str]) -> Vec<Option<String>> {
        self.asked
            .lock()
            .unwrap()
            .push(frames.iter().map(|f| (*f).to_owned()).collect());
        frames.iter().map(|f| self.names.get(*f).cloned()).collect()
    }

    fn stamp(&self) -> Stamp {
        Stamp {
            year: 2026,
            month: 12,
            day: 22,
            hour: 16,
            minute: 5,
            second: 9,
        }
    }

    fn write_dump(&self, path: &Path) -> Result<u64, String> {
        if self.fail {
            return Err("MiniDumpWriteDump failed (error 0x80070005)".to_owned());
        }
        std::fs::write(path, b"MDMP fake").unwrap();
        self.written.lock().unwrap().push(path.to_path_buf());
        Ok(9)
    }
}

fn thread(name: Option<&str>, os_id: u32, frames: &[&str]) -> ThreadStack {
    ThreadStack {
        name: name.map(str::to_owned),
        os_id,
        frames: frames.iter().map(|f| (*f).to_owned()).collect(),
    }
}

fn folder(tag: &str) -> std::path::PathBuf {
    let path =
        std::env::temp_dir().join(format!("gremlin_dump_calls_{}_{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
    path
}

fn api(source: &Arc<Fake>, diagnostics: &Path) -> Arc<ControlApi> {
    let api = ControlApi::new(Arc::new(SystemClock), || true, "test");
    register(
        &api,
        diagnostics.to_path_buf(),
        Arc::clone(source) as Arc<dyn Source>,
    );
    api
}

#[test]
fn the_stacks_name_every_thread_the_wait_chain_and_the_build() {
    let source = Arc::new(Fake::new(vec![
        thread(
            Some("window"),
            11,
            &["user32!GetMessageW+0x4", "gremlin.exe+0x1a2b"],
        ),
        thread(None, 12, &["ntdll!NtWaitForSingleObject+0x14"]),
    ]));
    let api = api(&source, &folder("stacks"));
    let got = api.dispatch("program.stacks", None);
    let result = &got["result"];
    assert_eq!(result["build_id"], "ABCD1234");
    assert_eq!(result["threads"][0]["name"], "window");
    assert_eq!(result["threads"][0]["os_id"], 11);
    assert_eq!(result["threads"][0]["frames"][1], "gremlin.exe+0x1a2b");
    // `named` is about the frames: no .pdb named the offset, so this thread's frames are not
    // all named; the other thread's only frame carries its export's name.
    assert_eq!(result["threads"][0]["named"], false);
    assert_eq!(result["threads"][1]["name"], "(unnamed)");
    assert_eq!(result["threads"][1]["named"], true);
    assert_eq!(result["wait_chain"].as_array().unwrap().len(), 1);
    assert!(result["wait_chain"][0]
        .as_str()
        .unwrap()
        .starts_with("window"));
    // One frame is only a module offset, so the answer says how to name it.
    assert!(result["how_to_name"]
        .as_str()
        .unwrap()
        .contains("resolve_freeze.py"));
}

#[test]
fn the_how_to_name_text_is_left_out_when_every_frame_has_a_name() {
    let source = Arc::new(Fake::new(vec![thread(
        Some("input"),
        5,
        &["a!f+0x1", "b!g+0x2"],
    )]));
    let got = api(&source, &folder("named")).dispatch("program.stacks", None);
    assert!(got["result"].get("how_to_name").is_none(), "{got}");
}

/// 01 S243. Fails on the old code, where it does not compile (`Source` had no `lock_waits`)
/// and the answer had no `lock_waits`.
#[test]
fn a_test_build_answer_names_the_lock_waits_and_a_release_build_answer_has_none() {
    let release = Arc::new(Fake::new(vec![thread(Some("window"), 1, &["a!f+0x1"])]));
    let got = api(&release, &folder("no_lock_waits")).dispatch("program.stacks", None);
    assert!(got["result"].get("lock_waits").is_none(), "{got}");
    let mut fake = Fake::new(vec![thread(Some("window"), 1, &["a!f+0x1"])]);
    fake.lock_waits = vec![
        "thread main (ThreadId(1)) waits at crates/app/src/x.rs:10:5 for the lock on u32 \
         (0x10), held by thread input (ThreadId(4)), which took it at crates/app/src/y.rs:20:9"
            .to_owned(),
    ];
    let test_build = Arc::new(fake);
    let got = api(&test_build, &folder("lock_waits")).dispatch("program.stacks", None);
    assert_eq!(
        got["result"]["lock_waits"],
        json!(test_build.lock_waits),
        "{got}"
    );
}

/// S154: frames the program's symbol files name are answered with their names; a thread whose
/// frames all have names is `named`, and no `how_to_name` is given.
#[test]
fn frames_the_symbol_files_name_are_answered_named_and_need_no_how_to_name() {
    let named = "gremlin.exe+0x1a2b  gremlin_app::run+0x2b (src\\run.rs:12)";
    let mut fake = Fake::new(vec![
        thread(
            Some("window"),
            11,
            &["user32!GetMessageW+0x4", "gremlin.exe+0x1a2b"],
        ),
        thread(Some("input"), 12, &["gremlin.exe+0x1a2b"]),
    ]);
    fake.names
        .insert("gremlin.exe+0x1a2b".to_owned(), named.to_owned());
    let source = Arc::new(fake);
    let got = api(&source, &folder("pdb_named")).dispatch("program.stacks", None);
    let result = &got["result"];
    assert_eq!(result["threads"][0]["frames"][0], "user32!GetMessageW+0x4");
    assert_eq!(result["threads"][0]["frames"][1], named);
    assert_eq!(result["threads"][1]["frames"][0], named);
    assert_eq!(result["threads"][0]["named"], true, "{got}");
    assert_eq!(result["threads"][1]["named"], true, "{got}");
    assert!(result.get("how_to_name").is_none(), "{got}");
    // One question for the whole sample: each offset once, never a frame named already.
    assert_eq!(
        *source.asked.lock().unwrap(),
        vec![vec!["gremlin.exe+0x1a2b".to_owned()]]
    );
}

/// S154: an offset no symbol file names stays as it was sampled, its thread is not `named`, and
/// the answer says how to name it.
#[test]
fn an_offset_no_symbol_file_names_stays_and_the_answer_says_how_to_name_it() {
    let mut fake = Fake::new(vec![thread(
        Some("window"),
        11,
        &["gremlin.exe+0x10", "Qt6Core.dll+0x20"],
    )]);
    fake.names.insert(
        "gremlin.exe+0x10".to_owned(),
        "gremlin.exe+0x10  gremlin_app::main+0x10".to_owned(),
    );
    let source = Arc::new(fake);
    let got = api(&source, &folder("pdb_partly")).dispatch("program.stacks", None);
    let result = &got["result"];
    assert_eq!(
        result["threads"][0]["frames"],
        json!([
            "gremlin.exe+0x10  gremlin_app::main+0x10",
            "Qt6Core.dll+0x20"
        ])
    );
    assert_eq!(result["threads"][0]["named"], false, "{got}");
    assert!(result["how_to_name"]
        .as_str()
        .unwrap()
        .contains("resolve_freeze.py"));
}

/// S154: a thread whose stack could not be read, or whose frame is a bare address, is not
/// `named`; neither frame is a module offset the script could name, so no `how_to_name` is
/// given and the symbol files are not asked.
#[test]
fn a_thread_without_frames_or_with_a_bare_address_is_not_named_and_nothing_is_asked() {
    let source = Arc::new(Fake::new(vec![
        thread(Some("window"), 11, &[]),
        thread(Some("jit"), 12, &["0x7ff612340000"]),
    ]));
    let got = api(&source, &folder("no_offsets")).dispatch("program.stacks", None);
    let result = &got["result"];
    assert_eq!(result["threads"][0]["named"], false, "{got}");
    assert_eq!(result["threads"][1]["named"], false, "{got}");
    assert!(result.get("how_to_name").is_none(), "{got}");
    assert!(source.asked.lock().unwrap().is_empty());
}

/// 01 S254: Save Diagnostics' Running now takes the same sample as `program.stacks` (threads,
/// wait chain, build id) without opening the symbol files, so its frames stay as sampled and
/// the answer says how to name them. Fails on the old code: there was no `sample_now`.
#[test]
fn the_running_now_sample_is_the_calls_answer_without_asking_the_symbol_files() {
    let mut fake = Fake::new(vec![
        thread(Some("window"), 11, &["gremlin.exe+0x10"]),
        thread(Some("input"), 12, &["kernel32.dll!Sleep+0x4"]),
    ]);
    fake.names.insert(
        "gremlin.exe+0x10".to_owned(),
        "gremlin.exe+0x10  gremlin_app::main+0x10".to_owned(),
    );
    let source = Arc::new(fake);
    let got = sample_now(&*source);
    assert_eq!(got["build_id"], "ABCD1234", "{got}");
    assert_eq!(
        got["threads"][0]["frames"],
        json!(["gremlin.exe+0x10"]),
        "{got}"
    );
    assert_eq!(got["threads"][1]["named"], true, "{got}");
    assert_eq!(got["wait_chain"].as_array().map(Vec::len), Some(1), "{got}");
    assert!(got["how_to_name"]
        .as_str()
        .is_some_and(|t| t.contains("resolve_freeze.py")));
    assert!(
        source.asked.lock().unwrap().is_empty(),
        "the symbol files were asked"
    );
}

#[test]
fn the_stacks_call_reads_and_waits_so_the_one_call_lock_is_not_held() {
    let source = Arc::new(Fake::new(Vec::new()));
    let api = api(&source, &folder("flags"));
    assert!(api.is_read("program.stacks"));
    assert!(api.is_waiting_call("program.stacks"));
    assert!(!api.is_read("program.dump"));
}

#[test]
fn a_second_stacks_call_while_one_runs_is_busy_and_the_next_one_works() {
    let source = Arc::new(Fake::new(vec![thread(Some("window"), 1, &["a!f+0x1"])]));
    let (entered_tx, entered_rx) = channel();
    let (release_tx, release_rx) = channel();
    *source.entered.lock().unwrap() = Some(entered_tx);
    *source.release.lock().unwrap() = Some(release_rx);
    let api = api(&source, &folder("busy"));
    let first = {
        let api = Arc::clone(&api);
        std::thread::spawn(move || api.dispatch("program.stacks", None))
    };
    entered_rx.recv_timeout(Duration::from_secs(10)).unwrap();
    let second = api.dispatch("program.stacks", None);
    assert_eq!(second["code"], "busy", "{second}");
    release_tx.send(()).unwrap();
    let first = first.join().unwrap();
    assert_eq!(first["result"]["threads"][0]["name"], "window");
    let third = api.dispatch("program.stacks", None);
    assert!(third.get("result").is_some(), "{third}");
}

#[test]
fn a_wait_chain_entry_names_the_thread_and_skips_threads_that_wait_on_nothing() {
    let t = thread(Some("input"), 0x2a, &[]);
    let block = "Main thread wait chain (Windows):\n  Mutex, Blocked\n  Thread, Running, this process, thread 7";
    assert_eq!(
        chain_entry(&t, block).unwrap(),
        "input (0x0000002a): Mutex, Blocked -> Thread, Running, this process, thread 7"
    );
    assert_eq!(
        chain_entry(&t, "Main thread wait chain (Windows):\n  Thread, Running"),
        None
    );
    assert_eq!(
        chain_entry(&t, "Main thread wait chain: not available (denied)"),
        None
    );
}

#[test]
fn the_dump_is_refused_without_confirm_and_writes_nothing() {
    let diagnostics = folder("refused");
    let source = Arc::new(Fake::new(Vec::new()));
    let api = api(&source, &diagnostics);
    let got = api.dispatch("program.dump", None);
    assert_eq!(got["code"], "refused", "{got}");
    assert!(got["error"].as_str().unwrap().contains("confirm"), "{got}");
    let got = api.dispatch("program.dump", Some(&json!({"confirm": false})));
    assert_eq!(got["code"], "refused");
    assert!(source.written.lock().unwrap().is_empty());
}

#[test]
fn the_dump_goes_into_the_diagnostics_folder_and_the_answer_says_what_it_holds() {
    let diagnostics = folder("written");
    let source = Arc::new(Fake::new(Vec::new()));
    let api = api(&source, &diagnostics);
    let got = api.dispatch("program.dump", Some(&json!({"confirm": true})));
    let result = &got["result"];
    let path = Path::new(result["path"].as_str().unwrap());
    assert_eq!(path.parent().unwrap(), diagnostics);
    assert_eq!(path.file_name().unwrap(), "program-20261222-160509.dmp");
    assert!(path.exists());
    assert_eq!(result["bytes"], 9);
    let note = result["note"].as_str().unwrap();
    assert!(note.contains("file names and profile data"), "{note}");
    assert!(note.contains("never added to Save Diagnostics"), "{note}");
    // The same second again: the next name, the first dump stays.
    let again = api.dispatch("program.dump", Some(&json!({"confirm": true})));
    let second = Path::new(again["result"]["path"].as_str().unwrap()).to_path_buf();
    assert_eq!(second.file_name().unwrap(), "program-20261222-160509-2.dmp");
    assert!(path.exists() && second.exists());
}

#[test]
fn a_dump_that_cannot_be_written_answers_failed_with_the_reason() {
    let mut fake = Fake::new(Vec::new());
    fake.fail = true;
    let source = Arc::new(fake);
    let got =
        api(&source, &folder("failed")).dispatch("program.dump", Some(&json!({"confirm": true})));
    assert_eq!(got["code"], "failed", "{got}");
    assert!(
        got["error"].as_str().unwrap().contains("0x80070005"),
        "{got}"
    );
}
