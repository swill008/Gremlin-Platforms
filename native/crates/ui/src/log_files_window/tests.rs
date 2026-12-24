// SPDX-License-Identifier: GPL-3.0-only

//! The Log Files window's rules (01 S250) over a fake program: the groups, Suggested / All /
//! None, the texts, the questions, Clear through the Recycle Bin, Empty through the log's
//! owner and the sort.

use std::collections::BTreeMap;
use std::sync::Mutex;

use super::*;

const LOGS: &str = "C:\\data\\logs";
const TESTER: &str = "C:\\data\\tester";

/// One folder's files: name, bytes, modified.
type FileRows = Vec<(String, u64, String)>;

#[derive(Default)]
struct Fake {
    /// Folder -> files (name, bytes, modified).
    files: Mutex<BTreeMap<String, FileRows>>,
    live: Vec<String>,
    records: Vec<String>,
    /// Log path -> its copies, newest first.
    copies: BTreeMap<String, Vec<String>>,
    recycled: Mutex<Vec<String>>,
    emptied: Mutex<Vec<String>>,
    shown: Mutex<Vec<String>>,
    /// Files the Recycle Bin refuses, with why.
    refuse: BTreeMap<String, String>,
}

fn at(folder: &str, name: &str) -> String {
    format!("{folder}\\{name}")
}

impl Fake {
    /// The picture's folder: five logs in use, older copies (some made by hand), crash.log and
    /// other logs, a dump, the records, and the Input Tester's log with one copy.
    fn picture() -> Fake {
        let mut files = BTreeMap::new();
        let logs = [
            ("system.log", 497_664, "2026-12-23 05:18"),
            ("trace.log", 2_097_152, "2026-12-23 05:17"),
            ("qt.log", 73_728, "2026-12-23 05:12"),
            ("device_helper.log", 121_856, "2026-12-23 02:09"),
            ("logs.txt", 2_048, "2026-12-23 05:18"),
            ("system.log.1", 1_048_576, "2026-12-22 03:48"),
            ("system.log.2", 1_048_000, "2026-12-21 19:33"),
            ("trace.log.1", 5_242_880, "2026-12-15 04:37"),
            ("qt.log.1", 1_048_576, "2026-12-22 04:02"),
            ("qt.log.2", 1_005_568, "2026-12-21 19:33"),
            ("crash.log", 10_240, "2026-12-20 10:00"),
            ("crash.log.1", 20_480, "2026-12-19 10:00"),
            ("dill_debug.log", 40_960, "2026-12-23 05:00"),
            ("vjoy_install.log", 20_480, "2026-11-20 12:00"),
            ("crash-20261220-100000.dmp", 3_145_728, "2026-12-20 10:00"),
            ("device-history.log", 4_096, "2026-12-23 05:11"),
            ("start-environments.jsonl", 2_048, "2026-12-23 05:10"),
            ("running.marker", 10, "2026-12-23 05:10"),
        ];
        files.insert(
            LOGS.to_owned(),
            logs.iter()
                .map(|(n, b, m)| ((*n).to_owned(), *b, (*m).to_owned()))
                .collect(),
        );
        files.insert(
            TESTER.to_owned(),
            vec![
                ("tester.log".into(), 482_304, "2026-12-23 04:00".into()),
                ("tester.log.1".into(), 1_048_576, "2026-12-22 04:00".into()),
                ("expected.json".into(), 512, "2026-12-23 04:00".into()),
            ],
        );
        let live = [
            "system.log",
            "trace.log",
            "qt.log",
            "device_helper.log",
            "logs.txt",
        ]
        .iter()
        .map(|n| at(LOGS, n))
        .collect();
        let records = [
            "device-history.log",
            "start-environments.jsonl",
            "running.marker",
        ]
        .iter()
        .map(|n| at(LOGS, n))
        .collect();
        let mut copies = BTreeMap::new();
        for (log, older) in [
            ("system.log", vec!["system.log.1", "system.log.2"]),
            ("trace.log", vec!["trace.log.1"]),
            ("qt.log", vec!["qt.log.1", "qt.log.2"]),
            ("crash.log", vec!["crash.log.1"]),
        ] {
            copies.insert(at(LOGS, log), older.iter().map(|n| at(LOGS, n)).collect());
        }
        copies.insert(at(TESTER, "tester.log"), vec![at(TESTER, "tester.log.1")]);
        Fake {
            files: Mutex::new(files),
            live,
            records,
            copies,
            ..Fake::default()
        }
    }
}

impl LogFilesEnv for Fake {
    fn logs_dir(&self) -> String {
        LOGS.to_owned()
    }
    fn tester_dir(&self) -> Option<String> {
        Some(TESTER.to_owned())
    }
    fn files_in(&self, folder: &str) -> Vec<Found> {
        self.files
            .lock()
            .unwrap()
            .get(folder)
            .map(|list| {
                list.iter()
                    .map(|(name, bytes, modified)| Found {
                        path: at(folder, name),
                        name: name.clone(),
                        bytes: *bytes,
                        modified: modified.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
    fn live_logs(&self) -> Vec<String> {
        self.live.clone()
    }
    fn records(&self) -> Vec<String> {
        self.records.clone()
    }
    fn copies(&self, log: &str) -> Vec<String> {
        self.copies.get(log).cloned().unwrap_or_default()
    }
    fn empty(&self, path: &str) -> Result<(), String> {
        self.emptied.lock().unwrap().push(path.to_owned());
        Ok(())
    }
    fn recycle(&self, path: &str) -> Result<(), String> {
        if let Some(why) = self.refuse.get(path) {
            return Err(why.clone());
        }
        self.recycled.lock().unwrap().push(path.to_owned());
        let mut files = self.files.lock().unwrap();
        for list in files.values_mut() {
            list.retain(|(name, _, _)| !path.ends_with(&format!("\\{name}")));
        }
        Ok(())
    }
    fn show(&self, path: &str) {
        self.shown.lock().unwrap().push(path.to_owned());
    }
    fn open_folder(&self, folder: &str) {
        self.shown.lock().unwrap().push(format!("folder {folder}"));
    }
}

fn names(list: &LogFiles, group: Group) -> Vec<String> {
    list.group_rows(group)
        .iter()
        .map(|r| r.file.name.clone())
        .collect()
}

fn sorted(mut v: Vec<String>) -> Vec<String> {
    v.sort();
    v
}

/// The window as it opens, with its first listing done as the worker does it.
fn listed(env: Arc<dyn LogFilesEnv>) -> LogFiles {
    let (mut list, job) = LogFiles::opened(Arc::clone(&env));
    list.apply(run(&*env, job));
    list
}

/// A planned job done as the worker does it; false when none was planned.
fn done(list: &mut LogFiles, job: Option<Job>) -> bool {
    let Some(job) = job else {
        return false;
    };
    let env = list.env();
    list.apply(run(&*env, job));
    true
}

/// 01 S250: every file goes in its group. Logs in use, their older copies (crash.log's too),
/// other logs, the Input Tester's log and copy (not its other files), the crash dumps and the
/// program records. Fails on the old code: there was no Log Files
/// window.
#[test]
fn every_file_goes_in_its_group() {
    let list = listed(Arc::new(Fake::picture()));
    assert_eq!(
        sorted(names(&list, Group::InUse)),
        [
            "device_helper.log",
            "logs.txt",
            "qt.log",
            "system.log",
            "trace.log"
        ]
    );
    assert_eq!(
        sorted(names(&list, Group::Older)),
        [
            "crash.log.1",
            "qt.log.1",
            "qt.log.2",
            "system.log.1",
            "system.log.2",
            "trace.log.1"
        ]
    );
    assert_eq!(
        sorted(names(&list, Group::Other)),
        ["crash.log", "dill_debug.log", "vjoy_install.log"]
    );
    assert_eq!(
        sorted(names(&list, Group::Tester)),
        ["tester.log", "tester.log.1"]
    );
    assert_eq!(names(&list, Group::Dumps), ["crash-20261220-100000.dmp"]);
    assert_eq!(
        sorted(names(&list, Group::Records)),
        [
            "device-history.log",
            "running.marker",
            "start-environments.jsonl"
        ]
    );
    let kind = |key: &str| list.rows().iter().find(|r| r.key == key).unwrap().kind;
    assert_eq!(kind("older/system.log.1"), "Older log");
    assert_eq!(kind("tester/tester.log.1"), "Older log");
    assert_eq!(kind("tester/tester.log"), "Log");
    assert_eq!(kind("inUse/logs.txt"), "Text");
    assert_eq!(kind("records/start-environments.jsonl"), "JSON lines");
    assert_eq!(kind("dumps/crash-20261220-100000.dmp"), "Crash dump");
}

/// 01 S250: the window opens on Suggested, the older copies; All selects every file that can
/// be cleared, None clears them; logs in use and program records can never be selected.
#[test]
fn suggested_all_and_none_set_the_checkboxes() {
    let mut list = listed(Arc::new(Fake::picture()));
    assert!(list.is_suggested());
    assert_eq!(list.selected_count(), 6);
    assert_eq!(list.group_check(Group::Older), "all");
    assert_eq!(list.group_check(Group::Other), "none");
    assert_eq!(list.group_check(Group::InUse), "");
    assert_eq!(list.group_check(Group::Records), "locked");

    list.select_all();
    assert!(!list.is_suggested());
    assert_eq!(list.selected_count(), 6 + 3 + 2 + 1);
    list.select_none();
    assert_eq!(list.selected_count(), 0);
    assert_eq!(list.clear_text(), "Clear Logs");

    assert!(!list.set_selected("inUse/system.log", true));
    assert!(!list.set_selected("records/running.marker", true));
    assert!(!list.set_group_selected(Group::InUse, true));
    assert!(!list.set_selected("older/no-such.log", true));
    assert_eq!(list.selected_count(), 0);

    assert!(list.set_selected("other/crash.log", true));
    assert_eq!(list.group_check(Group::Other), "some");
    assert!(list.set_group_selected(Group::Other, true));
    assert_eq!(list.group_check(Group::Other), "all");
    list.select_suggested();
    assert!(list.is_suggested());
}

/// 01 S250: the heading, the line under the list and the two Clear buttons say how many and
/// how much.
#[test]
fn the_texts_count_and_size_the_files() {
    let mut list = listed(Arc::new(Fake::picture()));
    assert!(list.heading_text().starts_with("Log files (20, "));
    // 1,048,576 + 1,048,000 + 5,242,880 + 1,048,576 + 1,005,568 + 20,480 = 9,414,080 bytes.
    assert_eq!(
        list.summary_text(),
        "6 selected, 9.0 MB. Cleared files go to the Recycle Bin."
    );
    assert_eq!(list.clear_text(), "Clear 6 Logs (9.0 MB)");
    assert!(list.clear_all_text().starts_with("Clear All Logs ("));
    list.select_none();
    list.set_selected("other/crash.log", true);
    assert_eq!(list.clear_text(), "Clear 1 Log (10 KB)");
    let ask = list.clear_question(false);
    assert_eq!(ask["title"], "Clear 1 log?");
    assert_eq!(ask["action"], "Clear Logs");
    assert_eq!(ask["note"], "You can restore them from the Recycle Bin.");
    assert_eq!(list.clear_question(true)["action"], "Clear All Logs");
    assert_eq!(
        list.empty_question("inUse/system.log").unwrap()["title"],
        "Empty system.log?"
    );
    assert!(list.empty_question("older/system.log.1").is_none());
}

/// The Recycle Bin sentence in the Clear question agrees with the count: one file "goes", more
/// "go".
#[test]
fn the_recycle_bin_sentence_agrees_with_the_count() {
    let mut list = listed(Arc::new(Fake::picture()));
    list.select_none();
    list.set_selected("other/crash.log", true);
    assert_eq!(
        list.clear_question(false)["text"],
        "The selected file (10 KB) goes to the Recycle Bin."
    );
    list.set_selected("older/system.log.1", true);
    let text = list.clear_question(false)["text"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(text.starts_with("The selected files ("), "{text}");
    assert!(text.ends_with(") go to the Recycle Bin."), "{text}");
}

/// 01 S250: Clear moves the selected files to the Recycle Bin, deletes nothing outright, lists
/// again and says what it did; a file the Recycle Bin refuses is named and stays selected.
#[test]
fn clear_moves_the_selected_files_to_the_recycle_bin() {
    let mut fake = Fake::picture();
    fake.refuse
        .insert(at(LOGS, "trace.log.1"), "the file is in use".into());
    let fake = Arc::new(fake);
    let mut list = listed(fake.clone());
    let job = list.clear_selected();
    assert!(done(&mut list, job));
    let recycled = sorted(fake.recycled.lock().unwrap().clone());
    assert_eq!(recycled.len(), 5);
    assert!(!recycled.contains(&at(LOGS, "trace.log.1")));
    assert_eq!(names(&list, Group::Older), ["trace.log.1"]);
    assert!(list.is_selected("older/trace.log.1"));
    let (message, failed) = list.message();
    assert!(failed);
    assert_eq!(
        message,
        "5 files went to the Recycle Bin. Not moved: trace.log.1 (the file is in use)."
    );
    // Clear All takes every file that can be cleared, never a log in use or a record.
    let job = list.clear_all();
    assert!(done(&mut list, job));
    let recycled = fake.recycled.lock().unwrap().clone();
    assert!(recycled.iter().all(|p| !fake.live.contains(p)));
    assert!(recycled.iter().all(|p| !fake.records.contains(p)));
    assert_eq!(names(&list, Group::Other), Vec::<String>::new());
    assert_eq!(names(&list, Group::Tester), Vec::<String>::new());
    assert_eq!(names(&list, Group::InUse).len(), 5);
    assert_eq!(names(&list, Group::Records).len(), 3);
}

/// 01 S250, S249: Empty empties a log in use through its owner and is refused for any other
/// row; Show opens File Explorer on the row's own file.
#[test]
fn empty_goes_through_the_owner_and_show_names_the_file() {
    let fake = Arc::new(Fake::picture());
    let mut list = listed(fake.clone());
    let job = list.empty("inUse/qt.log");
    assert!(done(&mut list, job));
    assert!(list.empty("older/qt.log.1").is_none());
    assert!(list.empty("records/running.marker").is_none());
    assert_eq!(*fake.emptied.lock().unwrap(), [at(LOGS, "qt.log")]);
    assert_eq!(list.message(), ("qt.log emptied.", false));
    assert!(list.show("tester/tester.log.1"));
    assert!(!list.show("older/nothing"));
    list.open_folder();
    assert_eq!(
        *fake.shown.lock().unwrap(),
        [at(TESTER, "tester.log.1"), format!("folder {LOGS}")]
    );
}

/// 01 S250: a click on a heading sorts each group's files by it; the same heading again turns
/// the order round. The window opens sorted by size, largest first.
#[test]
fn a_heading_sorts_the_files_inside_each_group() {
    let mut list = listed(Arc::new(Fake::picture()));
    assert_eq!(list.sort(), (Column::Size, true));
    assert_eq!(names(&list, Group::Older)[0], "trace.log.1");
    list.sort_by(Column::Name);
    assert_eq!(list.sort(), (Column::Name, false));
    assert_eq!(
        names(&list, Group::Other),
        ["crash.log", "dill_debug.log", "vjoy_install.log"]
    );
    list.sort_by(Column::Name);
    assert_eq!(
        names(&list, Group::Other),
        ["vjoy_install.log", "dill_debug.log", "crash.log"]
    );
    list.sort_by(Column::Date);
    assert_eq!(names(&list, Group::Other)[0], "dill_debug.log");
}

/// The list shows a row per group, then its files while it is open; the groups open as in
/// the picture (in use and older copies), and an empty group says "none".
#[test]
fn the_list_shows_open_groups_with_their_files() {
    let fake = Fake::picture();
    fake.files
        .lock()
        .unwrap()
        .get_mut(LOGS)
        .unwrap()
        .retain(|(n, _, _)| !n.ends_with(".dmp"));
    let mut list = listed(Arc::new(fake));
    let shown = list.list_json();
    let rows = shown.as_array().unwrap();
    let groups: Vec<&str> = rows
        .iter()
        .filter(|r| r["type"] == "group")
        .map(|r| r["name"].as_str().unwrap())
        .collect();
    assert_eq!(groups, Group::ALL.map(Group::title));
    // 6 group rows, 5 in use and 6 older copies open; the others folded.
    assert_eq!(rows.len(), 6 + 5 + 6);
    let dumps = rows.iter().find(|r| r["key"] == "dumps").unwrap();
    assert_eq!(dumps["size"], "none");
    assert_eq!(dumps["selectable"], false);
    list.toggle_open(Group::Tester);
    assert_eq!(list.list_json().as_array().unwrap().len(), 6 + 5 + 6 + 2);
    assert_eq!(Group::named("input tester"), Some(Group::Tester));
    assert_eq!(Group::named("older"), Some(Group::Older));
    let files = list.files_json();
    assert_eq!(files.as_array().unwrap().len(), list.rows().len());
}

/// 01 S248: the window lists as Crash dumps exactly the files "Crash dumps to keep" keeps and
/// prunes (one rule, `os_win`'s). Fails on the old code, which lower-cased the name and took
/// any `crash-*.dmp`: `CRASH-1.DMP` was listed as a dump the program never pruned, and the
/// person's own `crash-notes.dmp` as one it might.
#[test]
fn a_crash_dump_is_what_the_program_prunes() {
    assert!(is_dump("crash-20261220-100000.dmp"));
    assert!(is_dump("crash-20261220-100000-2.dmp"));
    assert!(!is_dump("CRASH-1.DMP"));
    assert!(!is_dump("crash-notes.dmp"));
}

/// The fake, noting the thread of every call that reads or changes files.
struct Watched {
    fake: Fake,
    threads: Mutex<Vec<std::thread::ThreadId>>,
}

impl Watched {
    fn note(&self) {
        self.threads
            .lock()
            .unwrap()
            .push(std::thread::current().id());
    }
}

impl LogFilesEnv for Watched {
    fn logs_dir(&self) -> String {
        self.fake.logs_dir()
    }
    fn tester_dir(&self) -> Option<String> {
        self.fake.tester_dir()
    }
    fn files_in(&self, folder: &str) -> Vec<Found> {
        self.note();
        self.fake.files_in(folder)
    }
    fn live_logs(&self) -> Vec<String> {
        self.note();
        self.fake.live_logs()
    }
    fn records(&self) -> Vec<String> {
        self.note();
        self.fake.records()
    }
    fn copies(&self, log: &str) -> Vec<String> {
        self.note();
        self.fake.copies(log)
    }
    fn empty(&self, path: &str) -> Result<(), String> {
        self.note();
        self.fake.empty(path)
    }
    fn recycle(&self, path: &str) -> Result<(), String> {
        self.note();
        self.fake.recycle(path)
    }
    fn show(&self, path: &str) {
        self.fake.show(path);
    }
    fn open_folder(&self, folder: &str) {
        self.fake.open_folder(folder);
    }
}

/// The program's thread rules (B2 of the logs review): the window's thread never reads, moves
/// or empties a file. The listing at open, Clear All and Empty are done on a worker and come
/// back; one job at a time. Fails on the old code: the window listed every folder when it was
/// made and moved each file to the Recycle Bin on the window's own thread.
#[test]
fn the_windows_thread_never_reads_moves_or_empties_a_file() {
    use std::sync::mpsc;
    use std::time::Duration;
    let env = Arc::new(Watched {
        fake: Fake::picture(),
        threads: Mutex::new(Vec::new()),
    });
    let here = std::thread::current().id();
    let (tx, rx) = mpsc::channel::<Done>();
    let worker = |list: &LogFiles, job: Job| {
        let tx = tx.clone();
        assert!(start(list.env(), job, move |d| {
            let _ = tx.send(d);
        })
        .is_ok());
        rx.recv_timeout(Duration::from_secs(10))
            .expect("the worker answered")
    };
    let (mut list, job) = LogFiles::opened(env.clone());
    assert!(list.busy());
    assert!(!list.can_clear_all(), "nothing to clear before the listing");
    let first = worker(&list, job);
    list.apply(first);
    assert_eq!(
        list.selected_count(),
        6,
        "the first listing selects Suggested"
    );
    list.select_all();
    let _ = (
        list.clear_question(true),
        list.list_json(),
        list.files_json(),
    );
    let job = list.clear_all().expect("Clear All has files");
    assert!(list.clear_selected().is_none(), "one job at a time");
    assert!(list.refresh().is_none());
    assert!(!list.can_clear() && !list.can_clear_all());
    let cleared = worker(&list, job);
    list.apply(cleared);
    assert!(!env.fake.recycled.lock().unwrap().is_empty());
    let job = list.empty("inUse/qt.log").expect("qt.log is in use");
    let emptied = worker(&list, job);
    list.apply(emptied);
    assert_eq!(*env.fake.emptied.lock().unwrap(), [at(LOGS, "qt.log")]);
    let threads = env.threads.lock().unwrap();
    assert!(!threads.is_empty());
    assert!(
        threads.iter().all(|t| *t != here),
        "a file was read or moved on the window's thread"
    );
}

/// S7 of the logs review: Clear moves a file only while it is still the one the list showed.
/// A log that rotated meanwhile (its `.1` is now a different file) is named and kept; the rest
/// go, and the list is read again. Fails on the old code: the stale row's path went to the
/// Recycle Bin, whatever file was there by then.
#[test]
fn clear_leaves_a_file_that_changed_since_the_list_was_shown() {
    let fake = Arc::new(Fake::picture());
    let mut list = listed(fake.clone());
    // system.log rotates: system.log.1 is now the log that was written a moment ago.
    for row in fake.files.lock().unwrap().get_mut(LOGS).unwrap().iter_mut() {
        if row.0 == "system.log.1" {
            *row = (row.0.clone(), 1_048_570, "2026-12-23 05:19".to_owned());
        }
    }
    let job = list.clear_selected();
    assert!(done(&mut list, job));
    let recycled = fake.recycled.lock().unwrap().clone();
    assert_eq!(recycled.len(), 5);
    assert!(!recycled.contains(&at(LOGS, "system.log.1")));
    let (message, failed) = list.message();
    assert!(failed);
    assert_eq!(
        message,
        "5 files went to the Recycle Bin. Not moved: system.log.1 (it changed since the list \
         was shown)."
    );
    // The list is the folder as it is now.
    let row = list
        .rows()
        .iter()
        .find(|r| r.key == "older/system.log.1")
        .unwrap();
    assert_eq!(row.file.bytes, 1_048_570);
}

/// 01 S250: only the older copies are selected at open, so a log made by hand with `-before-`
/// in its name is an other log and starts unselected. Fails on the old code: the name put it in
/// Older logs and it started selected, so Clear sent a backup the user made to the Recycle Bin.
#[test]
fn a_hand_made_before_copy_is_not_selected_at_open() {
    let fake = Fake::picture();
    fake.files.lock().unwrap().get_mut(LOGS).unwrap().push((
        "system-before-2026-12-22.log".to_owned(),
        1_005_568,
        "2026-12-21 19:33".to_owned(),
    ));
    let list = listed(Arc::new(fake));
    assert!(names(&list, Group::Other).contains(&"system-before-2026-12-22.log".to_owned()));
    assert!(!names(&list, Group::Older).contains(&"system-before-2026-12-22.log".to_owned()));
    assert!(!list.is_selected("other/system-before-2026-12-22.log"));
    assert_eq!(list.selected_count(), 6);
    assert!(list.is_suggested());
}

/// S5 of the logs review (01 S250: the window lists the program's log files): a file that
/// isn't a log (a saved zip, notes) is not listed, so Clear All never takes it; a `.log` and
/// its numbered copies are. Fails on the old code: every file of the logs folder was an
/// "Other log", and Clear All sent it to the Recycle Bin.
#[test]
fn a_file_that_isnt_a_log_is_not_listed_and_clear_all_leaves_it() {
    let fake = Fake::picture();
    fake.files.lock().unwrap().get_mut(LOGS).unwrap().extend([
        ("notes.txt".to_owned(), 100, "2026-12-01 10:00".to_owned()),
        (
            "support-2026-12-20.zip".to_owned(),
            900,
            "2026-12-20 10:00".to_owned(),
        ),
        (
            "notes-before-moving.zip".to_owned(),
            90,
            "2026-12-01 10:00".to_owned(),
        ),
        (
            "dill_debug.log.1".to_owned(),
            300,
            "2026-12-01 10:00".to_owned(),
        ),
    ]);
    let fake = Arc::new(fake);
    let mut list = listed(fake.clone());
    assert_eq!(
        sorted(names(&list, Group::Other)),
        [
            "crash.log",
            "dill_debug.log",
            "dill_debug.log.1",
            "vjoy_install.log"
        ]
    );
    assert!(!list.rows().iter().any(|r| r.file.name.ends_with(".zip")));
    assert!(!list.rows().iter().any(|r| r.file.name == "notes.txt"));
    let job = list.clear_all();
    assert!(done(&mut list, job));
    let recycled = fake.recycled.lock().unwrap().clone();
    assert!(recycled
        .iter()
        .all(|p| !p.ends_with(".zip") && !p.ends_with("notes.txt")));
}
