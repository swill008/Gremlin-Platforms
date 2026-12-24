// SPDX-License-Identifier: GPL-3.0-only

//! The dialog's file tree and privacy check over the zip owner (01 S239, S240, S251, S252).
//! None of these build on the code before the tour build: the backend had no `list` or `check`
//! (one `preview` worked out the file names and the whole check again on every tick).

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use gremlin_core::clock::VirtualClock;
use gremlin_os_win::diagnostics::{
    DiagError, Item, ProfileFacts, RunningSection, SHOTS_ROW, SHOT_ESTIMATE_BYTES,
};
use gremlin_os_win::event_extract::EventEntry;
use serde_json::{json, Value};

use super::*;

/// A program in a folder `<temp>/diagpv_<tag>_<pid>/Zed`, counting the reads that matter.
struct Facts {
    base: PathBuf,
    window_state_reads: AtomicUsize,
    shots_taken: AtomicUsize,
    exports_made: AtomicUsize,
    errors_read: AtomicUsize,
}

impl DiagSource for Facts {
    fn logs_dir(&self) -> Result<PathBuf, DiagError> {
        Ok(self.base.join("logs"))
    }
    fn settings_path(&self) -> Result<PathBuf, DiagError> {
        Ok(self.base.join("configuration.json"))
    }
    fn tester_dir(&self) -> Result<PathBuf, DiagError> {
        Ok(self.base.join("tester"))
    }
    fn devices(&self) -> Value {
        json!({"devices": []})
    }
    fn versions(&self) -> Value {
        json!({"program": "x"})
    }
    fn profile(&self) -> Option<ProfileFacts> {
        None
    }
    fn window_state(&self) -> Result<String, DiagError> {
        self.window_state_reads.fetch_add(1, Ordering::SeqCst);
        Ok("windows: 2".to_owned())
    }
    fn recent_lines(&self) -> Result<Vec<String>, DiagError> {
        Ok(Vec::new())
    }
    fn snapshot_text(&self) -> Result<String, DiagError> {
        Ok("state".to_owned())
    }
    fn log_exception(&self, _text: &str) {}
    fn window_count(&self) -> Option<usize> {
        Some(2)
    }
    fn window_screenshots(&self) -> Vec<Item> {
        self.shots_taken.fetch_add(1, Ordering::SeqCst);
        Vec::new()
    }
    fn device_exports(&self) -> Vec<Item> {
        self.exports_made.fetch_add(1, Ordering::SeqCst);
        vec![("Stick".to_owned(), Ok(vec![1, 2, 3]))]
    }
    fn running_now(&self) -> Vec<RunningSection> {
        vec![RunningSection {
            id: "memory",
            full: Ok("reported by ops@example.com".to_owned()),
            short: "memory".to_owned(),
        }]
    }
    fn windows_errors(&self, scrub: &dyn Fn(&str) -> String) -> Result<Vec<EventEntry>, String> {
        self.errors_read.fetch_add(1, Ordering::SeqCst);
        Ok(vec![EventEntry {
            time: "2026-12-20T10:00:00Z".to_owned(),
            source: "Display".to_owned(),
            id: 4101,
            level: "warning".to_owned(),
            text: scrub("Display driver stopped responding"),
        }])
    }
}

struct Pc;

impl DiagHost for Pc {
    fn username(&self) -> String {
        "Zed".to_owned()
    }
    fn userprofile(&self) -> String {
        r"C:\Users\Zed".to_owned()
    }
    fn desktop_location(&self) -> String {
        String::new()
    }
    fn home(&self) -> String {
        r"C:\Users\Zed".to_owned()
    }
}

struct NoTrace;

impl TraceControl for NoTrace {
    fn enabled(&self) -> bool {
        false
    }
    fn set_enabled(&self, _on: bool) {}
    fn ticked_devices(&self) -> Vec<String> {
        Vec::new()
    }
    fn all_devices(&self) -> Vec<String> {
        Vec::new()
    }
    fn tick_device(&self, _id: &str, _on: bool) {}
}

impl RowSwitch for NoTrace {
    fn row_on(&self, _key: &str) -> bool {
        false
    }
    fn set_row(&self, _key: &str, _on: bool) {}
}

fn setup(tag: &str) -> (Arc<Facts>, RustDiagnosticsBackend) {
    let base = std::env::temp_dir()
        .join(format!("diagpv_{tag}_{}", std::process::id()))
        .join("Zed");
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("logs")).expect("logs");
    std::fs::write(
        base.join("logs").join("system.log"),
        "started by Zed\nopened C:\\Users\\Zed\\Documents\\x.xml\n",
    )
    .expect("log");
    let facts = Arc::new(Facts {
        base,
        window_state_reads: AtomicUsize::new(0),
        shots_taken: AtomicUsize::new(0),
        exports_made: AtomicUsize::new(0),
        errors_read: AtomicUsize::new(0),
    });
    let clock: Arc<dyn Clock> = Arc::new(VirtualClock::new(
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000),
        Duration::ZERO,
    ));
    let backend = RustDiagnosticsBackend::new(
        Arc::clone(&facts) as Arc<dyn ProgramFacts>,
        Arc::new(Pc),
        clock,
        Arc::new(NoTrace),
    )
    .with_offset(Arc::new(|_| Some(0)));
    (facts, backend)
}

fn pair(part: &str, file: &str) -> (String, String) {
    (part.to_owned(), file.to_owned())
}

fn chosen(files: &[(String, String)], description: &str) -> Selection {
    Selection {
        files: files.to_vec(),
        description: description.to_owned(),
        ..Selection::default()
    }
}

/// 01 S251: every part's files come from one plan, made off the window's thread; the window
/// state is read when the job is made (the window's thread), never in it. The pictures are
/// never taken: the zip owner lists their part as one estimated row, which Suggested selects
/// (T19), and the tree shows its size as a guess.
#[test]
fn the_listing_lists_every_part_and_never_takes_the_pictures() {
    let (facts, backend) = setup("list");
    let job = backend.list();
    assert_eq!(facts.window_state_reads.load(Ordering::SeqCst), 1);
    let listing = job();
    assert_eq!(facts.window_state_reads.load(Ordering::SeqCst), 1);
    assert_eq!(facts.shots_taken.load(Ordering::SeqCst), 0);
    let logs = listing
        .parts
        .iter()
        .find(|p| p.id == "logs")
        .expect("the logs part");
    assert!(
        logs.files.iter().any(|f| f.name.ends_with("system.log")),
        "{logs:?}"
    );
    let shots = listing
        .parts
        .iter()
        .find(|p| p.id == "screenshots")
        .expect("the screenshots part");
    assert_eq!(shots.files.len(), 1);
    assert_eq!(shots.files[0].name, SHOTS_ROW);
    assert!(shots.files[0].estimated);
    assert_eq!(shots.files[0].bytes, 2 * SHOT_ESTIMATE_BYTES);
    assert!(listing.suggested.contains(&pair("screenshots", SHOTS_ROW)));
    assert_eq!(
        listing.parts.len(),
        diagnostics::PARTS.len() + 1,
        "every part"
    );
}

/// The zip owner takes the parts to collect and the zip names of the files to keep; the
/// screenshots' one row is a name like the others (it stands for every picture).
#[test]
fn the_selection_names_the_parts_and_the_zip_files() {
    let (parts, files) = preview::zip_selection(&[
        pair("logs", "logs/system.log"),
        pair("screenshots", SHOTS_ROW),
        pair("logs", "logs/trace.log"),
    ]);
    assert_eq!(parts, ["logs", "screenshots"]);
    assert_eq!(files, ["logs/system.log", SHOTS_ROW, "logs/trace.log"]);
}

/// 01 S240, S252: the check reads the selected files as the zip is written (the user's folder
/// replaced, so only the bare name is found) and tells its progress as it goes.
#[test]
fn the_check_reads_the_selected_files_and_tells_its_progress() {
    let (_facts, backend) = setup("check");
    let job = backend.check(
        &chosen(&[pair("logs", "logs/system.log")], ""),
        &Held::default(),
    );
    let told: Mutex<Vec<(u64, u64, String)>> = Mutex::new(Vec::new());
    let preview = job(&|done, total, file| {
        told.lock().unwrap().push((done, total, file.to_owned()));
    });
    assert_eq!(preview.lines, 1, "{preview:?}");
    assert_eq!(preview.first[0].place, "logs/system.log:1");
    assert_eq!(
        preview.counts.iter().find(|(k, _)| *k == "User name"),
        Some(&("User name", 1))
    );
    let told = told.into_inner().unwrap();
    assert!(!told.is_empty(), "the check told no progress");
    let (done, total, _) = told.last().cloned().unwrap();
    assert!(done <= total && total > 0, "{told:?}");
}

/// 01 S251, S233 (REVIEW-DIAG2 8): Suggested leaves the older log copies out after a clean run,
/// and takes them when the last run didn't end cleanly (`with_last_run`, the app's previous-run
/// record). Fails on the old code when the listing ignores `last_run_clean` (Suggested would
/// never take the older copies).
#[test]
fn an_unclean_last_run_makes_suggested_take_the_older_copies() {
    let (facts, clean) = setup("lastrun");
    std::fs::write(facts.base.join("logs").join("system.log.1"), "before\n").expect("copy");
    let older = pair("logs", "logs/system.log.1");
    let listed = clean.list()();
    assert!(
        listed.parts.iter().any(|p| p
            .files
            .iter()
            .any(|f| f.name == "logs/system.log.1" && f.older)),
        "listed as an older copy"
    );
    assert!(!listed.suggested.contains(&older), "{:?}", listed.suggested);
    assert!(listed.suggested.contains(&pair("logs", "logs/system.log")));
    let unclean = clean.clone().with_last_run(Arc::new(|| false));
    let listed = unclean.list()();
    assert!(listed.suggested.contains(&older), "{:?}", listed.suggested);
}

/// 01 S239: the Windows errors part is listed with its file (and so can be checked).
#[test]
fn the_windows_errors_part_is_listed() {
    let (_facts, backend) = setup("winerr");
    let listing = backend.list()();
    let errors = listing
        .parts
        .iter()
        .find(|p| p.id == "windows-errors")
        .expect("the Windows errors part");
    assert!(!errors.files.is_empty(), "{errors:?}");
}

/// 01 S240, S253, S254: the check reads what the zip writes: README.txt with the person's
/// description at its top, and Running now (its sections forwarded by the window-thread state,
/// [`preview::HeldState`]). Fails on the old code: the check's plan had no description and
/// typing never asked for one (README's top was never checked), and before DIAG-FIX the held
/// state didn't forward `running_now`, so the check skipped running-now.txt while the zip held
/// it.
#[test]
fn the_check_reads_the_description_and_the_running_now_file() {
    let (_facts, backend) = setup("described");
    let listing = backend.list()();
    let selection = chosen(
        &[pair("logs", "running-now.txt")],
        "It stops. Write to me at pilot@example.net",
    );
    let preview = backend.check(&selection, &listing.held)(&|_, _, _| {});
    let places: Vec<&str> = preview.first.iter().map(|f| f.place.as_str()).collect();
    assert!(
        places.iter().any(|p| p.starts_with("README.txt:")),
        "{preview:?}"
    );
    assert!(
        places.iter().any(|p| p.starts_with("running-now.txt:")),
        "{preview:?}"
    );
    // Without the listing's plan (made now) the same.
    let made_now = backend.check(&selection, &Held::default())(&|_, _, _| {});
    assert_eq!(made_now.lines, preview.lines, "{made_now:?}");
}

/// T1 (01 S252): a change of selection doesn't make the expensive parts again: the device
/// exports and the Event Log are read once, by the file list, and every check uses what it kept.
/// Fails on the old code: each check made the plan again, exporting every device and reading the
/// Event Log on every tick.
#[test]
fn a_change_of_selection_does_not_make_the_exports_again() {
    let (facts, backend) = setup("kept");
    let listing = backend.list()();
    assert_eq!(facts.exports_made.load(Ordering::SeqCst), 1);
    assert_eq!(facts.errors_read.load(Ordering::SeqCst), 1);
    for files in [
        vec![pair("exports", "exports/Stick.gmap")],
        vec![
            pair("exports", "exports/Stick.gmap"),
            pair("windows-errors", "windows-errors.txt"),
            pair("logs", "logs/system.log"),
        ],
    ] {
        let preview = backend.check(&chosen(&files, ""), &listing.held)(&|_, _, _| {});
        assert_eq!(preview.failure, None);
    }
    assert_eq!(facts.exports_made.load(Ordering::SeqCst), 1, "kept");
    assert_eq!(facts.errors_read.load(Ordering::SeqCst), 1, "kept");
}

/// T1 (01 S252): the progress moves with the file being read and scrubbed, not only while it is
/// checked: the log is named before its bytes count, then again when they do. Fails on the old
/// code: every file was read and scrubbed before the first progress (the bar sat at 0 with no
/// name), and each file was named once, after its check.
#[test]
fn the_progress_names_each_file_while_it_is_read() {
    let (_facts, backend) = setup("progress");
    let told: Mutex<Vec<(u64, u64, String)>> = Mutex::new(Vec::new());
    let job = backend.check(
        &chosen(&[pair("logs", "logs/system.log")], ""),
        &Held::default(),
    );
    job(&|done, total, file| {
        told.lock().unwrap().push((done, total, file.to_owned()));
    });
    let told = told.into_inner().unwrap();
    let log: Vec<u64> = told
        .iter()
        .filter(|(_, _, f)| f == "logs/system.log")
        .map(|(d, _, _)| *d)
        .collect();
    assert!(log.len() >= 2, "{told:?}");
    assert!(log[0] < *log.last().unwrap(), "{told:?}");
    let (done, total, _) = told.last().cloned().unwrap();
    assert_eq!(done, total, "{told:?}");
}

/// 01 S240: when the check's plan can't be made, the box says the check couldn't run and why,
/// never "0 lines". Fails on the old code: the result was an empty report, shown as "Privacy
/// check: 0 lines may hold private details".
#[test]
fn a_check_whose_plan_cannot_be_made_says_why() {
    let (_facts, backend) = setup("noplan");
    // No local time: the plan can't be made.
    let backend = backend.with_offset(Arc::new(|_| None));
    let preview = backend.check(
        &chosen(&[pair("logs", "logs/system.log")], ""),
        &Held::default(),
    )(&|_, _, _| {});
    assert_eq!(preview.failure.as_deref(), Some("the time cannot be shown"));
    assert_eq!(
        preview.check_title(),
        "The privacy check couldn't run: the time cannot be shown."
    );
}

/// 01 S251 (questions 20 and 23 a): the tree's rows carry a part's "couldn't be listed" reason
/// as its note and a cut log's `capped`. Fails on the old code: the reason failed the whole
/// listing, and `TreeFile` had no `capped`.
#[test]
fn a_part_problem_and_a_capped_row_reach_the_trees_rows() {
    use gremlin_os_win::diagnostics::{FileRow, PartFiles};
    let (_facts, b) = setup("note");
    let found = vec![
        PartFiles {
            id: "logs",
            label: "Logs",
            fixed: false,
            files: vec![FileRow {
                name: "logs/big.log".to_owned(),
                kind: "Log",
                modified: String::new(),
                bytes: 8 * 1024 * 1024,
                older: false,
                estimated: false,
                capped: true,
                at: None,
            }],
            problem: Some("the logs folder couldn't be read (access is denied)".to_owned()),
        },
        PartFiles {
            id: "settings",
            label: "Settings",
            fixed: false,
            files: Vec::new(),
            problem: None,
        },
    ];
    let (parts, _suggested) = preview::tree_parts(&b, &found);
    assert_eq!(
        parts[0].note.as_deref(),
        Some("the logs folder couldn't be read (access is denied)")
    );
    assert!(parts[0].files[0].capped);
    assert_eq!(parts[1].note, None);
}
