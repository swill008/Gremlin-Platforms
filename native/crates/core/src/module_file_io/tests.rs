// SPDX-License-Identifier: GPL-3.0-only

//! `module_file_io` against the old program's own answers (`testdata/expected.json`, made by
//! a generator script from the old module file code): the encoded
//! bytes, the JSON and UTF-8 error texts, `damage_reason`, `load_for_update`, the refusal
//! texts, `_long` and what `write_bytes` leaves behind and raises.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use super::*;
use crate::pyjson::{json_error_text, utf8_error_text};
use crate::sync::Event;

fn expected() -> Value {
    serde_json::from_str(include_str!("testdata/expected.json")).unwrap()
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap()
}

/// A folder of its own under the system's temporary folder.
struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Temp {
        let path =
            std::env::temp_dir().join(format!("gremlin-modfileio-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Temp(path)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The text with the temporary folder as `<TMP>`, as the golden file has it (also as
/// the old program's `repr` doubles the backslashes).
fn masked(text: &str, root: &Path) -> String {
    let root = root.to_string_lossy().into_owned();
    text.replace(&root.replace('\\', "\\\\\\\\"), "<TMP>")
        .replace(&root.replace('\\', "\\\\"), "<TMP>")
        .replace(&root, "<TMP>")
}

/// A clock whose waits return at once, noting how long each was.
struct Waits(Mutex<Vec<Duration>>);

impl Clock for Waits {
    fn now(&self) -> SystemTime {
        UNIX_EPOCH
    }
    fn monotonic(&self) -> Duration {
        Duration::ZERO
    }
    fn sleep(&self, duration: Duration) {
        self.0.lock().unwrap().push(duration);
    }
    fn wait_timeout(&self, _: &Event, _: Duration) -> bool {
        false
    }
    fn call_after(
        &self,
        name: &str,
        _: Duration,
        _: crate::clock::TimerFn,
    ) -> crate::threads::TimerHandle {
        let handle = crate::threads::TimerHandle::new(name);
        handle.cancel();
        handle
    }
}

/// The golden file's `newline`: `null`, `""` or text.
fn newline_of(v: &Value) -> Newline<'_> {
    match v.as_str() {
        None => Newline::System,
        Some("") => Newline::Keep,
        Some(text) => Newline::Custom(text),
    }
}

#[test]
fn encode_is_python_byte_for_byte() {
    let doc = expected();
    let linesep_here = if cfg!(windows) { "\r\n" } else { "\n" };
    let mut wrong = Vec::new();
    for case in doc["encode"].as_array().unwrap() {
        if case["newline"].is_null() && text(&doc["linesep"]) != linesep_here {
            continue;
        }
        let encoding = match text(&case["encoding"]) {
            "utf-8" => Encoding::Utf8,
            _ => Encoding::Utf8Sig,
        };
        let got = hex::encode(encode(
            text(&case["text"]),
            encoding,
            newline_of(&case["newline"]),
        ));
        if got != text(&case["hex"]) {
            wrong.push(format!("{case}: got {got}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} differ:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

#[test]
fn json_errors_are_pythons_words() {
    let cases = expected()["json"].as_array().unwrap().clone();
    let mut wrong = Vec::new();
    for case in &cases {
        let got = json_error_text(text(&case["text"]));
        let want = case["error"].as_str().map(str::to_owned);
        if got != want {
            let shown: String = text(&case["text"]).chars().take(60).collect();
            wrong.push(format!("{shown:?}: Python {want:?}, Rust {got:?}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {} differ:\n{}",
        wrong.len(),
        cases.len(),
        wrong.join("\n")
    );
}

#[test]
fn utf8_errors_are_pythons_words() {
    let cases = expected()["utf8"].as_array().unwrap().clone();
    let mut wrong = Vec::new();
    for case in &cases {
        let bytes = hex::decode(text(&case["hex"])).unwrap();
        let got = utf8_error_text(&bytes);
        let want = case["error"].as_str().map(str::to_owned);
        if got != want {
            wrong.push(format!("{}: Python {want:?}, Rust {got:?}", case["hex"]));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {} differ:\n{}",
        wrong.len(),
        cases.len(),
        wrong.join("\n")
    );
}

#[test]
fn damaged_files_are_refused_with_pythons_texts() {
    let doc = expected();
    let temp = Temp::new("files");
    fs::create_dir(temp.0.join("files")).unwrap();
    let mut wrong = Vec::new();
    for case in doc["files"].as_array().unwrap() {
        let path = temp
            .0
            .join("files")
            .join(format!("{}.json", text(&case["name"])));
        let input = case_input(case);
        fs::write(&path, input).unwrap();
        let reason = damage_reason(&path);
        if reason != text(&case["reason"]) {
            wrong.push(format!(
                "{}: reason {reason:?}, Python {}",
                case["name"], case["reason"]
            ));
        }
        match (load_for_update(&path), &case["load"]) {
            (Ok(got), load) if load["ok"] == true => {
                if Value::Object(got.clone()) != load["doc"] {
                    wrong.push(format!("{}: doc {got:?} != {}", case["name"], load["doc"]));
                }
            }
            (Err(got), load) if load["ok"] == false => {
                if got.reason != text(&load["reason"]) {
                    wrong.push(format!("{}: load reason {:?}", case["name"], got.reason));
                }
                if masked(&got.to_string(), &temp.0) != text(&case["str"]) {
                    wrong.push(format!("{}: str {got}", case["name"]));
                }
                if masked(&refused_message(&got), &temp.0) != text(&case["message"]) {
                    wrong.push(format!(
                        "{}: message {}",
                        case["name"],
                        refused_message(&got)
                    ));
                }
            }
            (got, load) => wrong.push(format!("{}: {got:?} vs {load}", case["name"])),
        }
    }
    assert!(
        wrong.is_empty(),
        "{} differ:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The bytes of a value case: its hex, or rebuilt from its rule and checked against the
/// SHA-256 of the saved bytes.
fn case_input(case: &Value) -> Vec<u8> {
    if let Some(h) = case["hex"].as_str() {
        return hex::decode(h).unwrap();
    }
    let rule = case["rule"].as_array().unwrap();
    let n = rule[1].as_u64().unwrap() as usize;
    let bytes = match rule[0].as_str().unwrap() {
        "array" => format!("{{\"a\": {}NaN{}}}", "[".repeat(n), "]".repeat(n)),
        "objects" => format!("{}1{}", "{\"a\":".repeat(n), "}".repeat(n)),
        "digits" => format!("{{\"n\": {}}}", "7".repeat(n)),
        other => panic!("unknown rule {other}"),
    }
    .into_bytes();
    assert_eq!(
        sha256_hex(&bytes),
        text(&case["sha256"]),
        "{}: rebuilt input differs from Python's",
        case["name"]
    );
    bytes
}

/// Values the old program reads that `serde_json::Value` can't hold (NaN, Infinity, a number
/// too big for a float or for 64 bits, a lone surrogate, nesting deeper than 128 levels): read
/// as the old program reads them, and written back as `json.dumps(doc, indent=2) + "\n"`
/// writes them.
#[test]
fn values_serde_cannot_hold_read_and_write_back_as_python_does() {
    let doc = expected();
    let temp = Temp::new("values");
    fs::create_dir(temp.0.join("values")).unwrap();
    let mut wrong = Vec::new();
    for case in doc["values"].as_array().unwrap() {
        let path = temp
            .0
            .join("values")
            .join(format!("{}.json", text(&case["name"])));
        fs::write(&path, case_input(case)).unwrap();
        let reason = damage_reason(&path);
        if reason != text(&case["reason"]) {
            wrong.push(format!(
                "{}: reason {reason:?}, Python {}",
                case["name"], case["reason"]
            ));
            continue;
        }
        if !reason.is_empty() {
            assert!(load_for_update(&path).is_err());
            continue;
        }
        let loaded = load_for_update(&path).unwrap();
        let got = format!(
            "{}
",
            crate::device_zip::dumps_indent2(&Value::Object(loaded))
        );
        if let Some(dump) = case["dump"].as_str() {
            if got != dump {
                wrong.push(format!("{}: wrote {got:?}, Python {dump:?}", case["name"]));
            }
        } else if let Some(want) = case["dump_sha256"].as_str() {
            if got.len() as u64 != case["dump_len"].as_u64().unwrap()
                || sha256_hex(got.as_bytes()) != want
            {
                wrong.push(format!(
                    "{}: wrote {} bytes, differ from Python's",
                    case["name"],
                    got.len()
                ));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} differ:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

#[test]
fn missing_and_folder_are_not_damaged_and_load_empty() {
    let temp = Temp::new("special");
    let missing = temp.0.join("missing.json");
    let folder = temp.0.join("adir.json");
    fs::create_dir(&folder).unwrap();
    for path in [&missing, &folder] {
        assert_eq!(damage_reason(path), "");
        assert!(load_for_update(path).unwrap().is_empty());
    }
}

#[cfg(windows)]
#[test]
fn a_file_another_program_holds_is_damaged_with_the_os_words() {
    use std::os::windows::fs::OpenOptionsExt;
    let doc = expected();
    let temp = Temp::new("locked");
    fs::create_dir(temp.0.join("files")).unwrap();
    let path = temp.0.join("files").join("locked.json");
    fs::write(&path, b"{}").unwrap();
    let _held = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&path)
        .unwrap();
    let want = &doc["special"]["locked"];
    assert_eq!(
        masked(&damage_reason(&path), &temp.0),
        text(&want["reason"])
    );
    let err = load_for_update(&path).unwrap_err();
    assert_eq!(masked(&err.reason, &temp.0), text(&want["load"]["reason"]));
    assert_eq!(
        masked(&err.to_string(), &temp.0),
        text(&want["load"]["str"])
    );
}

#[test]
fn refusal_texts_are_pythons() {
    let doc = expected();
    let mut wrong = Vec::new();
    for case in doc["refused"].as_array().unwrap() {
        let error =
            ModuleFileDamaged::new(&PathBuf::from(text(&case["path"])), text(&case["reason"]));
        let (message, detail) = refused_report(&error);
        let report = &case["report"];
        for (what, got, want) in [
            ("str", error.to_string(), text(&case["str"]).to_owned()),
            (
                "message",
                refused_message(&error),
                text(&case["message"]).to_owned(),
            ),
            ("report message", message, text(&report[0]).to_owned()),
            ("report detail", detail, text(&report[1]).to_owned()),
        ] {
            if got != want {
                wrong.push(format!("{} {what}: {got:?} != {want:?}", case["path"]));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} differ:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

#[cfg(windows)]
#[test]
fn long_paths_get_the_extended_form_as_python_does() {
    let mut wrong = Vec::new();
    for case in expected()["long"].as_array().unwrap() {
        let got = long_path(Path::new(text(&case["in"])));
        if got.to_string_lossy() != text(&case["out"]) {
            wrong.push(format!("{}: {:?} != {}", case["in"], got, case["out"]));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} differ:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

#[test]
fn the_swap_waits_are_pythons() {
    let want: Vec<f64> = expected()["swap_waits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect();
    let got: Vec<f64> = SWAP_WAITS.iter().map(Duration::as_secs_f64).collect();
    assert_eq!(got, want);
}

/// What is in a folder: (path with `/`, a trailing `/` for a folder, bytes hex), sorted.
fn listing(root: &Path, folder: &Path, out: &mut Vec<(String, String)>) {
    let mut items: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    items.sort();
    for item in items {
        let rel = item
            .strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if item.is_dir() {
            out.push((format!("{rel}/"), String::new()));
            listing(root, &item, out);
        } else {
            out.push((rel, hex::encode(fs::read(&item).unwrap())));
        }
    }
}

#[test]
fn write_bytes_leaves_and_raises_what_python_does() {
    let doc = expected();
    let temp = Temp::new("writes");
    fs::create_dir(temp.0.join("writes")).unwrap();
    let mut wrong = Vec::new();
    for case in doc["writes"].as_array().unwrap() {
        let name = text(&case["name"]);
        let folder = temp.0.join("writes").join(name);
        fs::create_dir(&folder).unwrap();
        match name {
            "replace-existing" | "empty-data" => {
                fs::create_dir(folder.join("Stick A")).unwrap();
                fs::write(
                    folder.join("Stick A").join("module.json"),
                    b"{\"old\": true}\n",
                )
                .unwrap();
            }
            "parent-is-a-file" | "parent-is-a-file-direct" => {
                fs::write(folder.join("f"), b"x").unwrap()
            }
            "target-is-a-folder" => {
                fs::create_dir_all(folder.join("Stick A").join("module.json")).unwrap()
            }
            _ => {}
        }
        let clock = Waits(Mutex::new(Vec::new()));
        let data = hex::decode(text(&case["data_hex"])).unwrap();
        let target = folder.join(text(&case["target"]).replace('/', "\\"));
        let result = write_bytes_named(&target, &data, &clock, "deadbeef");
        let error = result.err().map(|e| masked(&e.text, &temp.0));
        let want_error = case["error"].as_str().map(str::to_owned);
        if error != want_error {
            wrong.push(format!("{name}: error {error:?}, Python {want_error:?}"));
        }
        let slept: Vec<f64> = clock
            .0
            .lock()
            .unwrap()
            .iter()
            .map(Duration::as_secs_f64)
            .collect();
        let want_slept: Vec<f64> = case["slept"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect();
        if slept != want_slept {
            wrong.push(format!("{name}: waits {slept:?}, Python {want_slept:?}"));
        }
        let mut after = Vec::new();
        listing(&folder, &folder, &mut after);
        let want_after: Vec<(String, String)> = case["after"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| (text(&p[0]).to_owned(), text(&p[1]).to_owned()))
            .collect();
        if after != want_after {
            wrong.push(format!("{name}: folder {after:?}, Python {want_after:?}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} differ:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

#[test]
fn write_bytes_with_a_real_clock_makes_a_unique_temporary_name() {
    let temp = Temp::new("real");
    let target = temp.0.join("Stick A").join("module.json");
    let clock = Arc::new(crate::clock::SystemClock);
    write_bytes(&target, b"one", clock.as_ref()).unwrap();
    write_bytes(&target, b"two", clock.as_ref()).unwrap();
    assert_eq!(fs::read(&target).unwrap(), b"two");
    let names: Vec<_> = fs::read_dir(target.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["module.json"]);
    assert_eq!(unique_suffix(clock.as_ref()).len(), 8);
    assert_ne!(unique_suffix(clock.as_ref()), unique_suffix(clock.as_ref()));
}

/// Gripe 93: a module file that could not be written leaves its path, class and text for the
/// window's "<file> wasn't saved" sentence, and a write that works clears it. Fails on the old
/// code: nothing was kept, the windows said "Not written. It is still only on this screen."
#[test]
fn a_failed_write_is_kept_for_the_save_notice_and_a_good_one_clears_it() {
    let temp = Temp::new("last-failure");
    // A folder where the file should go: the swap is refused.
    let target = temp.0.join("module.json");
    fs::create_dir_all(target.join("inner")).unwrap();
    let clock = Arc::new(crate::clock::SystemClock);
    assert!(write_bytes(&target, b"x", clock.as_ref()).is_err());
    let failure = last_write_failure().unwrap();
    assert!(failure.path.ends_with("module.json"));
    let notice = crate::stores::last_write_failure_notice();
    assert!(notice.starts_with("module.json wasn't saved: "), "{notice}");
    assert!(
        notice.ends_with(". Your changes are still open."),
        "{notice}"
    );
    assert!(!notice.contains("Errno") && !notice.contains("WinError"));
    let good = temp.0.join("other.json");
    write_bytes(&good, b"x", clock.as_ref()).unwrap();
    assert!(last_write_failure().is_none());
    assert_eq!(
        crate::stores::last_write_failure_notice(),
        "The file couldn't be written, so nothing was saved. Your changes are still open here."
    );
}

/// D-14-ERRORS-LOG-WHEN-MADE: a damaged module file logs once, with the old program's text
/// (`<path>: <reason>`), through `ErrorText::made`. On the step-0 code the line came from a
/// hand-written `log::error!` that `crate::error::LOGGED` doesn't see, so the capture was empty.
#[test]
fn a_damaged_module_file_logs_one_error_line_with_pythons_text() {
    let temp = Temp::new("damaged-logs-once");
    let path = temp.0.join("module.json");
    fs::write(&path, "[1, 2]").unwrap();
    crate::error::LOGGED.with(|l| l.borrow_mut().clear());
    let error = load_for_update(&path).unwrap_err();
    let lines = crate::error::LOGGED.with(|l| l.borrow().clone());
    assert_eq!(
        lines,
        vec![format!(
            "ERROR: {}: it is not a module file",
            py_path_text(&path)
        )]
    );
    assert_eq!(error.value(), lines[0].trim_start_matches("ERROR: "));
}

/// Whether a module file is "busy" (the disk's doing for now, not damaged: G14) comes from the
/// I/O error, never from the words of the reason (questions 13 a / 22 a: those words may be
/// made plain). Every read error with a Windows code is busy, as when the old program matched
/// "it can't be read ([Errno" / "([WinError": a drive that isn't ready (21), a dropped network
/// share (64), an offline cloud file (362), a missing drive or network path (15, 53, 67);
/// only "not found" (2, 3) is not. Fails on the old code, which called only 32, 33 and
/// PermissionDenied busy, so those read as damaged and offered Start Fresh.
#[test]
fn busy_is_decided_by_the_error_not_by_the_words() {
    for code in [5, 15, 21, 32, 33, 53, 64, 67, 362] {
        assert!(disk_busy(&io::Error::from_raw_os_error(code)), "{code}");
    }
    for code in [2, 3] {
        assert!(!disk_busy(&io::Error::from_raw_os_error(code)), "{code}");
    }
    // Only codes 2 and 3 are a missing file, not ErrorKind::NotFound's wider set.
    assert!(is_missing(2) && is_missing(3));
    for code in [15, 53, 67] {
        assert!(!is_missing(code), "{code}");
    }
    // An error with no Windows code is not the disk's.
    assert!(!disk_busy(&io::Error::from(
        io::ErrorKind::PermissionDenied
    )));
    assert!(!disk_busy(&io::Error::from(io::ErrorKind::InvalidData)));
    // A file that reads but is not JSON, or not UTF-8, is damaged, never busy, whatever the
    // words of its reason are.
    let temp = Temp::new("busy-by-error");
    let bad = temp.0.join("bad.json");
    fs::write(&bad, b"not json").unwrap();
    let state = damage_state(&bad);
    assert!(!state.reason.is_empty() && !state.busy, "{state:?}");
    fs::write(&bad, [0xffu8, 0xfe]).unwrap();
    let state = damage_state(&bad);
    assert!(
        state.reason.starts_with("it can't be read") && !state.busy,
        "{state:?}"
    );
}

/// A file another program holds open without sharing is busy, not damaged (Windows: sharing
/// violation, code 32). The same file read later is fine again.
#[cfg(windows)]
#[test]
fn a_held_open_module_file_is_busy_and_then_readable() {
    use std::os::windows::fs::OpenOptionsExt;
    let temp = Temp::new("held-open");
    let path = temp.0.join("module.json");
    fs::write(&path, b"{}").unwrap();
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&path)
        .unwrap();
    let state = damage_state(&path);
    assert!(!state.reason.is_empty() && state.busy, "{state:?}");
    drop(held);
    assert_eq!(damage_state(&path), DamageState::default());
}

/// A file that vanishes between the `is_file` check and the read (a Library Move or Delete)
/// reads as missing: not damaged, not busy, so no Start Fresh is offered. Fails on the old
/// code, which said "it can't be read ([Errno 2] ...)".
#[test]
fn a_file_that_vanished_before_the_read_is_missing_not_damaged() {
    let temp = Temp::new("vanished");
    let gone = temp.0.join("gone.json");
    assert_eq!(read_text(&gone).unwrap_err(), DamageState::default());
    assert_eq!(damage_state(&gone), DamageState::default());
}

/// 01 S242: History's append-only files go through the shared save's guarded append: the
/// folder made, the data added at the end, no wait while nothing refuses. Fails on the old
/// code: there was no `append_guarded` (History opened its files itself).
#[test]
fn a_guarded_append_makes_the_folder_and_adds_at_the_end() {
    let temp = Temp::new("append");
    let path = temp.0.join("history").join("settings.jsonl");
    let clock = Waits(Mutex::new(Vec::new()));
    append_guarded(&path, b"one\n", &clock).unwrap();
    append_guarded(&path, b"two\n", &clock).unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"one\ntwo\n");
    assert!(clock.0.lock().unwrap().is_empty());
}

/// 01 S242: an append Windows refuses is tried again after the swap's waits, then fails with
/// the old program's words; History is not the user's save, so the failure is not kept for
/// the save notice. Fails on the old code: there was no `append_guarded`.
#[test]
fn a_refused_append_waits_like_a_swap_and_is_not_the_saves_failure() {
    if !cfg!(windows) {
        return;
    }
    let temp = Temp::new("append-refused");
    // A folder where the file should be: Windows refuses to open it (access denied).
    let path = temp.0.join("settings.jsonl");
    fs::create_dir_all(&path).unwrap();
    let clock = Waits(Mutex::new(Vec::new()));
    begin_save();
    let error = append_guarded(&path, b"one\n", &clock).unwrap_err();
    assert_eq!(*clock.0.lock().unwrap(), SWAP_WAITS.to_vec());
    assert!(
        masked(&error.text, &temp.0).starts_with("[Errno 13] Permission denied: '<TMP>"),
        "{}",
        error.text
    );
    assert!(last_write_failure().is_none());
}

/// A clock whose first wait lets go of a file another program held (its waits are noted, not
/// slept).
struct LetsGo {
    held: Mutex<Option<fs::File>>,
    waits: Mutex<Vec<Duration>>,
}

impl Clock for LetsGo {
    fn now(&self) -> SystemTime {
        UNIX_EPOCH
    }
    fn monotonic(&self) -> Duration {
        Duration::ZERO
    }
    fn sleep(&self, duration: Duration) {
        self.waits.lock().unwrap().push(duration);
        self.held.lock().unwrap().take();
    }
    fn wait_timeout(&self, _: &Event, _: Duration) -> bool {
        false
    }
    fn call_after(
        &self,
        name: &str,
        _: Duration,
        _: crate::clock::TimerFn,
    ) -> crate::threads::TimerHandle {
        let handle = crate::threads::TimerHandle::new(name);
        handle.cancel();
        handle
    }
}

/// 01 S242, 16 S291: the guarded rename (the shared save's swap, which the converter's part files
/// now use) refused while another program holds the file is tried again after each wait; refused
/// every time it fails with the part file whole and nothing replaced; let go, it swaps the part
/// in after one wait. A pin: on the old code it was the private `swap`.
#[cfg(windows)]
#[test]
fn a_guarded_rename_waits_out_a_refusal() {
    use std::os::windows::fs::OpenOptionsExt;
    let temp = Temp::new("rename-refused");
    let part = temp.0.join("good.xml.part");
    let place = temp.0.join("good.xml");
    fs::write(&part, b"converted").unwrap();
    fs::write(&place, b"original").unwrap();
    let hold = || {
        fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&place)
            .unwrap()
    };
    let held = hold();
    let clock = Waits(Mutex::new(Vec::new()));
    assert!(rename_guarded(&part, &place, &clock).is_err());
    assert_eq!(*clock.0.lock().unwrap(), SWAP_WAITS.to_vec());
    drop(held);
    assert_eq!(fs::read(&part).unwrap(), b"converted");
    assert_eq!(fs::read(&place).unwrap(), b"original");
    let clock = LetsGo {
        held: Mutex::new(Some(hold())),
        waits: Mutex::new(Vec::new()),
    };
    rename_guarded(&part, &place, &clock).unwrap();
    assert_eq!(*clock.waits.lock().unwrap(), [SWAP_WAITS[0]]);
    assert_eq!(fs::read(&place).unwrap(), b"converted");
    assert!(!part.exists());
}

/// 16 S291: a part file is written whole and flushed: one written over an older, longer part
/// file holds only the new bytes, with no wait. A part another program holds for a moment is
/// waited out; one Windows refuses every time (a folder in its place) fails after every wait.
/// A pin: on the old code the converter wrote with `std::fs::write`.
#[test]
fn write_part_writes_the_whole_file_and_waits_out_a_refusal() {
    let temp = Temp::new("write-part");
    let part = temp.0.join("good.xml.part");
    fs::write(&part, b"an older, longer part file").unwrap();
    let clock = Waits(Mutex::new(Vec::new()));
    write_part(&part, b"short", &clock).unwrap();
    assert_eq!(fs::read(&part).unwrap(), b"short");
    assert!(clock.0.lock().unwrap().is_empty());
    if !cfg!(windows) {
        return;
    }
    let blocked = temp.0.join("blocked.part");
    fs::create_dir_all(&blocked).unwrap();
    assert!(write_part(&blocked, b"x", &clock).is_err());
    assert_eq!(*clock.0.lock().unwrap(), SWAP_WAITS.to_vec());
    assert!(blocked.is_dir(), "nothing was written in its place");
}

/// The real disk, with each step the shared save takes noted in order; a flush may be made to
/// fail (a full disk).
struct Noted {
    steps: std::rc::Rc<std::cell::RefCell<Vec<&'static str>>>,
    flush_fails: bool,
}

/// The temporary file of [`Noted`]: its writes are noted as one step.
struct NotedFile {
    file: fs::File,
    steps: std::rc::Rc<std::cell::RefCell<Vec<&'static str>>>,
}

impl Write for NotedFile {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let mut steps = self.steps.borrow_mut();
        if steps.last() != Some(&"write") {
            steps.push("write");
        }
        drop(steps);
        self.file.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

impl SaveDisk for Noted {
    type File = NotedFile;
    fn create(&self, path: &Path) -> io::Result<NotedFile> {
        self.steps.borrow_mut().push("create");
        Ok(NotedFile {
            file: Disk.create(path)?,
            steps: std::rc::Rc::clone(&self.steps),
        })
    }
    fn flush(&self, file: &NotedFile) -> io::Result<()> {
        self.steps.borrow_mut().push("flush");
        if self.flush_fails {
            return Err(io::Error::from_raw_os_error(112));
        }
        Disk.flush(&file.file)
    }
    fn swap(&self, from: &Path, to: &Path, clock: &dyn Clock) -> io::Result<()> {
        self.steps.borrow_mut().push("swap");
        Disk.swap(from, to, clock)
    }
}

impl AppendDisk for Noted {
    type File = NotedFile;
    fn open_append(&self, path: &Path) -> io::Result<NotedFile> {
        self.steps.borrow_mut().push("open");
        Ok(NotedFile {
            file: Disk.open_append(path)?,
            steps: std::rc::Rc::clone(&self.steps),
        })
    }
    fn flush_appended(&self, file: &NotedFile) -> io::Result<()> {
        self.steps.borrow_mut().push("flush");
        if self.flush_fails {
            return Err(io::Error::from_raw_os_error(112));
        }
        Disk.flush_appended(&file.file)
    }
}

/// 01 S242 ("for every data file", the user, 2026-12-24): History's guarded append flushes the
/// file to the disk after it adds the lines, so a power cut right after can't lose them; a
/// flush that fails is the append's failure. Fails on the old code: the append wrote and
/// stopped (open, write).
#[test]
fn a_guarded_append_is_flushed_after_the_write() {
    let temp = Temp::new("append-flushed");
    let path = temp.0.join("settings.jsonl");
    let clock = Waits(Mutex::new(Vec::new()));
    let disk = Noted {
        steps: std::rc::Rc::default(),
        flush_fails: false,
    };
    append_steps(&disk, &path, b"one\n", &clock).unwrap();
    assert_eq!(*disk.steps.borrow(), ["open", "write", "flush"]);
    assert_eq!(fs::read(&path).unwrap(), b"one\n");

    let failing = Noted {
        steps: std::rc::Rc::default(),
        flush_fails: true,
    };
    let error = append_steps(&failing, &path, b"two\n", &clock).unwrap_err();
    assert_eq!(*failing.steps.borrow(), ["open", "write", "flush"]);
    assert_eq!(error.error.raw_os_error(), Some(112));
    // The line was written in place before the flush failed; nothing was rewritten.
    assert_eq!(fs::read(&path).unwrap(), b"one\ntwo\n");
}

/// 01 S242 (changed 2026-12-24): the shared save flushes the temporary file to the disk before
/// it swaps it in, so a power cut right after a save can't leave an empty or damaged file; a
/// flush that fails is the save's failure, with the old file as it was and no temporary file
/// left. Fails on the old code: the save wrote the temporary file and swapped it in with no
/// flush (create, write, swap).
#[test]
fn the_shared_save_flushes_the_temporary_file_before_the_swap() {
    let temp = Temp::new("flushed-save");
    let path = temp.0.join("profile.xml");
    fs::write(&path, b"old").unwrap();
    let clock = Waits(Mutex::new(Vec::new()));
    let disk = Noted {
        steps: std::rc::Rc::default(),
        flush_fails: false,
    };
    save_steps(&disk, &path, b"new", &clock, "0123abcd").unwrap();
    assert_eq!(*disk.steps.borrow(), ["create", "write", "flush", "swap"]);
    assert_eq!(fs::read(&path).unwrap(), b"new");
    assert!(!temp.0.join("profile.xml.0123abcd.tmp").exists());

    let failing = Noted {
        steps: std::rc::Rc::default(),
        flush_fails: true,
    };
    let error = save_steps(&failing, &path, b"newer", &clock, "4567cdef").unwrap_err();
    assert_eq!(*failing.steps.borrow(), ["create", "write", "flush"]);
    assert_eq!(error.error.raw_os_error(), Some(112));
    assert_eq!(fs::read(&path).unwrap(), b"new", "the old file as it was");
    assert!(!temp.0.join("profile.xml.4567cdef.tmp").exists());
}

/// 16 S291 (box review E-2): the flush keeps the bytes as they are, makes no file and writes
/// nothing; a missing file is an error. A pin: on the old code it was `converter::flush_to_disk`.
#[test]
fn flush_to_disk_keeps_the_bytes_and_refuses_a_missing_file() {
    let temp = Temp::new("flush");
    let part = temp.0.join("good.xml.part");
    fs::write(&part, b"whole").unwrap();
    flush_to_disk(&part).unwrap();
    assert_eq!(fs::read(&part).unwrap(), b"whole");
    let missing = temp.0.join("gone.part");
    assert!(flush_to_disk(&missing).is_err());
    assert!(!missing.exists(), "the flush made no file");
}
